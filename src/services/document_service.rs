//! Per-resource editing and phased save orchestration.

use std::{fmt, sync::Arc};

use crate::domain::{
    compare::{ConflictSummary, compare_conflict, count_differing_lines},
    document::EnvDocument,
    edit::{EditCommand, EditError},
    error::DomainError,
    history::{EditHistory, EditRequest},
    parser::{check_line_limit, parse_file},
    paste::StagedPaste,
    redact::Redacted,
};

use super::storage::{
    DiskVersion, DocumentStorage, PostWriteFailure, ReadSnapshot, ResourceRef, StorageCapabilities,
    StorageError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SessionError {
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error("structured editing is unavailable")]
    Protected,
    #[error("document is read-only")]
    ReadOnly,
    #[error("document has too many lines")]
    TooManyLines,
    #[error("document edit was rejected")]
    EditRejected,
    #[error(transparent)]
    Edit(#[from] EditError),
    #[error("document validation failed")]
    InvalidDocument,
    #[error("a save is in progress")]
    Saving,
    #[error("the save did not finish")]
    SaveInterrupted,
    #[error("the disk version must be reviewed before overwriting")]
    Conflict,
    #[error("the disk version could not be recovered after writing")]
    BaselineUnavailable,
    #[error("the post-write warning must be acknowledged before saving")]
    PostWriteWarningUnacknowledged,
    #[error("save as is required: {reason}")]
    SaveAsRequired { reason: StorageError },
    #[error("save-as destination refers to the current document")]
    InvalidSaveAs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveAsTarget {
    New,
    /// The file chooser confirmed replacing this destination.
    ReplaceExisting,
    /// The existing directory entry found by the first probe after the
    /// chooser returned. A file created in the short gap between the chooser
    /// and that probe is indistinguishable from one the chooser confirmed.
    ReplaceObserved((u64, u64)),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalChange {
    Unchanged,
    MetadataOnly,
    ReloadAvailable,
    Conflict,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveOutcome {
    Unchanged,
    Reloaded,
    Saved,
    WrittenWithWarning {
        reason: PostWriteFailure,
        baseline_recovered: bool,
        recovery_error: Option<StorageError>,
    },
}

/// Owns its storage handle so it can move to a worker. Saves take exclusive
/// access for the entire operation, so edits cannot interleave with a save.
pub struct DocumentSession {
    storage: Arc<dyn DocumentStorage>,
    resource: ResourceRef,
    content: SessionContent,
    generation: u64,
    revision: u64,
    baseline: DiskVersion,
    capabilities: StorageCapabilities,
    external: Option<ReadSnapshot>,
    is_conflicted: bool,
    is_missing: bool,
    is_saving: bool,
    needs_baseline_recovery: bool,
    permission_warning: Option<PostWriteFailure>,
    has_unverified_permissions: bool,
    last_observation_error: Option<StorageError>,
}

type Observation = (Result<ReadSnapshot, StorageError>, StorageCapabilities);

#[must_use]
pub struct ObservationJob {
    storage: Arc<dyn DocumentStorage>,
    resource: ResourceRef,
}

#[must_use]
pub struct ObservationReport(Observation);

impl ObservationJob {
    pub fn run(self) -> ObservationReport {
        let result = self.storage.read(&self.resource);
        ObservationReport((result, self.storage.capabilities(&self.resource)))
    }
}

#[must_use]
pub struct ConflictSummaryJob {
    local: SummaryContent,
    disk: Redacted<Vec<u8>>,
}

enum SummaryContent {
    Editable(EnvDocument),
    Protected(Redacted<Vec<u8>>),
}

impl ConflictSummaryJob {
    pub fn run(self) -> ConflictSummary {
        let disk = self.disk.expose();
        match self.local {
            SummaryContent::Editable(local) => match parse_file(disk.clone()) {
                Ok(disk) => compare_conflict(&local, &disk),
                Err(_) => ConflictSummary::LinesOnly {
                    differing_lines: count_differing_lines(&local.serialize(), disk),
                },
            },
            SummaryContent::Protected(local) => ConflictSummary::LinesOnly {
                differing_lines: count_differing_lines(local.expose(), disk),
            },
        }
    }
}

#[must_use]
pub struct SaveJob {
    storage: Arc<dyn DocumentStorage>,
    resource: ResourceRef,
    operation: SaveOperation,
}

enum SaveOperation {
    Save {
        baseline: DiskVersion,
        is_conflicted: bool,
        has_external_content_change: bool,
        has_history: bool,
        needs_baseline_recovery: bool,
        bytes: Option<Result<Vec<u8>, SessionError>>,
    },
    Replace {
        expected: DiskVersion,
        bytes: Vec<u8>,
    },
    SaveAs {
        destination: ResourceRef,
        target: SaveAsTarget,
        baseline: DiskVersion,
        bytes: Vec<u8>,
    },
}

#[must_use]
pub struct SaveReport {
    preflight: Option<StorageCapabilities>,
    preflight_observation: Option<Observation>,
    result: SaveResult,
}

enum SaveResult {
    Rejected(SessionError),
    Clean {
        observation: Observation,
        reread: Option<Result<ReadSnapshot, StorageError>>,
        reload_capabilities: Option<StorageCapabilities>,
    },
    Saved {
        destination: ResourceRef,
        version: DiskVersion,
        capabilities: StorageCapabilities,
    },
    WrittenWithWarning {
        destination: ResourceRef,
        reason: PostWriteFailure,
        recovery: Observation,
        baseline_recovered: bool,
    },
    Conflict(Observation),
    Failed(StorageError, StorageCapabilities),
}

impl SaveJob {
    pub fn run(self) -> SaveReport {
        let mut preflight = None;
        let mut preflight_observation = None;
        let result = match &self.operation {
            SaveOperation::Save {
                baseline,
                is_conflicted,
                has_external_content_change,
                has_history,
                needs_baseline_recovery,
                bytes,
            } => {
                let mut capabilities = self.storage.capabilities(&self.resource);
                preflight = Some(capabilities);
                let mut is_conflicted = *is_conflicted;
                let mut rejection = None;
                if !capabilities.is_writable {
                    // Preflight cannot distinguish a missing file from a read-only one.
                    let observation = self.observe(&self.resource);
                    capabilities = observation.1;
                    match &observation.0 {
                        Err(StorageError::NotFound) => rejection = Some(StorageError::NotFound),
                        Err(StorageError::ReadOnly | StorageError::PermissionDenied) => {
                            capabilities.is_writable = false;
                        }
                        Ok(snapshot)
                            if snapshot.version == *baseline && !*needs_baseline_recovery =>
                        {
                            is_conflicted = false;
                        }
                        Ok(snapshot) => {
                            is_conflicted |= *needs_baseline_recovery
                                || (bytes.is_some() && snapshot.version.hash != baseline.hash);
                        }
                        Err(_) => {}
                    }
                    preflight_observation = Some(observation);
                } else if bytes.is_some() {
                    is_conflicted |= *has_external_content_change;
                }
                if let Some(error) = rejection {
                    SaveResult::Rejected(error.into())
                } else if !capabilities.is_writable {
                    SaveResult::Rejected(StorageError::ReadOnly.into())
                } else if *needs_baseline_recovery {
                    SaveResult::Rejected(SessionError::BaselineUnavailable)
                } else if let Some(bytes) = bytes {
                    if is_conflicted {
                        SaveResult::Rejected(SessionError::Conflict)
                    } else {
                        self.replace(baseline, capabilities, bytes)
                    }
                } else {
                    self.check_clean(baseline, is_conflicted || *has_history)
                }
            }
            SaveOperation::Replace { expected, bytes } => self.replace_file(expected, bytes),
            SaveOperation::SaveAs {
                destination,
                target,
                baseline,
                bytes,
            } => match self.write_copy(destination, *target, baseline, bytes) {
                Ok(Ok(version)) => self.saved(destination, version),
                Ok(Err(StorageError::PostWriteVerificationFailed { reason })) => {
                    self.recover(destination, bytes, reason)
                }
                Ok(Err(error)) => SaveResult::Rejected(error.into()),
                Err(error) => SaveResult::Rejected(error),
            },
        };
        SaveReport {
            preflight,
            preflight_observation,
            result,
        }
    }

    fn observe(&self, resource: &ResourceRef) -> Observation {
        let snapshot = self.storage.read(resource);
        (snapshot, self.storage.capabilities(resource))
    }

    fn check_clean(&self, baseline: &DiskVersion, should_preserve_content: bool) -> SaveResult {
        let observation = self.observe(&self.resource);
        let reread = if !should_preserve_content
            && observation
                .0
                .as_ref()
                .is_ok_and(|snapshot| snapshot.version.hash != baseline.hash)
        {
            Some(self.storage.read(&self.resource))
        } else {
            None
        };
        let reload_capabilities = reread.as_ref().and_then(|result| {
            result
                .as_ref()
                .ok()
                .map(|_| self.storage.capabilities(&self.resource))
        });
        SaveResult::Clean {
            observation,
            reread,
            reload_capabilities,
        }
    }

    fn replace(
        &self,
        expected: &DiskVersion,
        capabilities: StorageCapabilities,
        bytes: &Result<Vec<u8>, SessionError>,
    ) -> SaveResult {
        match replacement_requirement(capabilities).and(bytes.as_deref().map_err(|error| *error)) {
            Ok(bytes) => self.replace_file(expected, bytes),
            Err(error) => SaveResult::Rejected(error),
        }
    }

    fn replace_file(&self, expected: &DiskVersion, bytes: &[u8]) -> SaveResult {
        match self
            .storage
            .replace_if_unchanged(&self.resource, expected, bytes)
        {
            Ok(version) => self.saved(&self.resource, version),
            Err(StorageError::PostWriteVerificationFailed { reason }) => {
                self.recover(&self.resource, bytes, reason)
            }
            Err(StorageError::Conflict) => SaveResult::Conflict(self.observe(&self.resource)),
            Err(
                reason @ (StorageError::ConditionalReplaceUnsupported
                | StorageError::AtomicReplaceUnsupported
                | StorageError::PermissionsNotPreserved),
            ) => SaveResult::Rejected(SessionError::SaveAsRequired { reason }),
            Err(error) => SaveResult::Failed(error, self.storage.capabilities(&self.resource)),
        }
    }

    fn write_copy(
        &self,
        destination: &ResourceRef,
        target: SaveAsTarget,
        baseline: &DiskVersion,
        bytes: &[u8],
    ) -> Result<Result<DiskVersion, StorageError>, SessionError> {
        if target == SaveAsTarget::New {
            return Ok(self.storage.create_new(destination, bytes));
        }
        let version = match self.storage.read(destination) {
            Err(StorageError::NotFound) if matches!(target, SaveAsTarget::ReplaceObserved(_)) => {
                return Err(StorageError::Conflict.into());
            }
            result => result?.version,
        };
        let inode = |version: &DiskVersion| {
            version
                .identity
                .as_ref()
                .and_then(|identity| identity.device_and_inode)
        };
        // An unknown identity could alias the original and bypass its conflict detection.
        let Some(destination_inode) = inode(&version) else {
            return Err(SessionError::InvalidSaveAs);
        };
        if let SaveAsTarget::ReplaceObserved(expected) = target
            && expected != destination_inode
        {
            return Err(StorageError::Conflict.into());
        }
        if inode(baseline) == Some(destination_inode)
            || self
                .storage
                .read(&self.resource)
                .ok()
                .is_some_and(|snapshot| inode(&snapshot.version) == Some(destination_inode))
        {
            return Err(SessionError::InvalidSaveAs);
        }
        Ok(self
            .storage
            .replace_if_unchanged(destination, &version, bytes))
    }

    fn saved(&self, destination: &ResourceRef, version: DiskVersion) -> SaveResult {
        SaveResult::Saved {
            destination: destination.clone(),
            version,
            capabilities: self.storage.capabilities(destination),
        }
    }

    fn recover(
        &self,
        destination: &ResourceRef,
        bytes: &[u8],
        reason: PostWriteFailure,
    ) -> SaveResult {
        let recovery = self.observe(destination);
        let baseline_recovered = reason != PostWriteFailure::Identity
            && recovery
                .0
                .as_ref()
                .is_ok_and(|snapshot| snapshot.bytes.expose() == bytes);
        SaveResult::WrittenWithWarning {
            destination: destination.clone(),
            reason,
            recovery,
            baseline_recovered,
        }
    }
}

fn replacement_requirement(capabilities: StorageCapabilities) -> Result<(), SessionError> {
    let reason = if !capabilities.supports_conditional_replace {
        StorageError::ConditionalReplaceUnsupported
    } else if !capabilities.supports_atomic_replace {
        StorageError::AtomicReplaceUnsupported
    } else if !capabilities.can_preserve_permissions {
        StorageError::PermissionsNotPreserved
    } else {
        return Ok(());
    };
    Err(SessionError::SaveAsRequired { reason })
}

enum SessionContent {
    Editable(EditHistory),
    Protected(Redacted<Vec<u8>>),
}

impl SessionContent {
    fn history(&self) -> Option<&EditHistory> {
        match self {
            Self::Editable(history) => Some(history),
            Self::Protected(_) => None,
        }
    }
}

impl fmt::Debug for DocumentSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DocumentSession").finish_non_exhaustive()
    }
}

impl DocumentSession {
    pub fn open(
        storage: Arc<dyn DocumentStorage>,
        resource: ResourceRef,
    ) -> Result<Self, SessionError> {
        let snapshot = storage.read(&resource)?;
        storage.remove_stale_staging(&resource);
        let capabilities = storage.capabilities(&resource);
        let content = Self::load_content(snapshot.bytes)?;
        Ok(Self {
            storage,
            resource,
            content,
            generation: 0,
            revision: 0,
            baseline: snapshot.version,
            capabilities,
            external: None,
            is_conflicted: false,
            is_missing: false,
            is_saving: false,
            needs_baseline_recovery: false,
            permission_warning: None,
            has_unverified_permissions: false,
            last_observation_error: None,
        })
    }

    fn load_content(bytes: Redacted<Vec<u8>>) -> Result<SessionContent, SessionError> {
        // Validate UTF-8 before moving the bytes into the parser so protected
        // content can be retained without cloning every editable document.
        if std::str::from_utf8(bytes.expose()).is_err() {
            check_line_limit(bytes.expose()).map_err(|_| SessionError::TooManyLines)?;
            return Ok(SessionContent::Protected(bytes));
        }
        let document = parse_file(bytes.into_inner()).map_err(|error| match error {
            DomainError::TooManyLines => SessionError::TooManyLines,
            _ => SessionError::InvalidDocument,
        })?;
        let history = EditHistory::new(document).map_err(|_| SessionError::InvalidDocument)?;
        Ok(SessionContent::Editable(history))
    }

    pub fn resource(&self) -> &ResourceRef {
        &self.resource
    }

    pub fn baseline(&self) -> &DiskVersion {
        &self.baseline
    }

    /// Identity of the file now at the session's path, as last observed.
    ///
    /// The window registry keys on it, so it follows external replacements and
    /// drops to `None` (URI key) when the file is gone: a freed inode that the
    /// filesystem reuses for another file must not resolve to this window.
    pub fn device_and_inode(&self) -> Option<(u64, u64)> {
        if self.is_missing {
            return None;
        }
        let version = match self.external_snapshot() {
            Some(snapshot) => &snapshot.version,
            None if self.needs_baseline_recovery => return None,
            None => self.baseline(),
        };
        version.identity.as_ref()?.device_and_inode
    }

    pub fn document(&self) -> Option<&EnvDocument> {
        self.content.history().map(EditHistory::document)
    }

    pub fn protected_bytes(&self) -> Option<&Redacted<Vec<u8>>> {
        match &self.content {
            SessionContent::Editable(_) => None,
            SessionContent::Protected(bytes) => Some(bytes),
        }
    }

    pub fn capabilities(&self) -> StorageCapabilities {
        self.capabilities
    }

    pub fn external_snapshot(&self) -> Option<&ReadSnapshot> {
        self.external.as_ref()
    }

    /// Reviews the last observed disk snapshot while a conflict or reload is
    /// pending. Protected content or a disk snapshot with raw nodes permits
    /// only a byte-level line count.
    pub fn conflict_summary(&self) -> Option<ConflictSummary> {
        self.prepare_conflict_summary().map(ConflictSummaryJob::run)
    }

    pub fn prepare_conflict_summary(&self) -> Option<ConflictSummaryJob> {
        let snapshot = self.external_snapshot()?;
        if !self.is_conflicted() && snapshot.version.hash == self.baseline.hash {
            return None;
        }
        let local = match &self.content {
            SessionContent::Editable(history) => {
                SummaryContent::Editable(history.document().clone())
            }
            SessionContent::Protected(bytes) => SummaryContent::Protected(bytes.clone()),
        };
        Some(ConflictSummaryJob {
            local,
            disk: snapshot.bytes.clone(),
        })
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn external_change(&self) -> ExternalChange {
        if self.is_missing() {
            ExternalChange::Missing
        } else if self.is_conflicted() {
            ExternalChange::Conflict
        } else if let Some(snapshot) = self.external_snapshot() {
            if snapshot.version.hash == self.baseline.hash {
                ExternalChange::MetadataOnly
            } else {
                ExternalChange::ReloadAvailable
            }
        } else {
            ExternalChange::Unchanged
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.content.history().is_some_and(EditHistory::is_dirty)
    }

    pub fn is_conflicted(&self) -> bool {
        self.is_conflicted
            || (self.is_dirty()
                && self
                    .external
                    .as_ref()
                    .is_some_and(|snapshot| snapshot.version.hash != self.baseline.hash))
    }

    pub fn permission_warning(&self) -> Option<PostWriteFailure> {
        self.permission_warning
    }

    pub fn has_unverified_permissions(&self) -> bool {
        self.has_unverified_permissions
    }

    /// Record that the user saw the warning. Reloading the file leaves the
    /// warning pending because the permissions or identity may still differ.
    pub fn acknowledge_post_write_warning(&mut self) {
        if !self.is_saving {
            self.permission_warning = None;
        }
    }

    pub fn last_observation_error(&self) -> Option<StorageError> {
        self.last_observation_error
    }

    /// A missing file also reports as read-only. UI should prioritize missing.
    pub fn is_read_only(&self) -> bool {
        self.is_missing || !self.capabilities.is_writable
    }

    pub fn is_protected(&self) -> bool {
        matches!(self.content, SessionContent::Protected(_))
    }

    pub fn is_missing(&self) -> bool {
        self.is_missing
    }

    pub fn is_saving(&self) -> bool {
        self.is_saving
    }

    pub fn can_undo(&self) -> bool {
        self.content.history().is_some_and(EditHistory::can_undo)
    }

    pub fn can_redo(&self) -> bool {
        self.content.history().is_some_and(EditHistory::can_redo)
    }

    pub fn apply(&mut self, request: EditRequest<'_>) -> Result<Option<EditCommand>, SessionError> {
        let result = self
            .editable_history()?
            .apply(request)
            .map_err(SessionError::Edit)?;
        self.record_edit(result.is_some());
        Ok(result)
    }

    pub fn apply_batch<'a>(
        &mut self,
        requests: impl IntoIterator<Item = EditRequest<'a>>,
    ) -> Result<Option<EditCommand>, SessionError> {
        let result = self
            .editable_history()?
            .apply_batch(requests)
            .map_err(|_| SessionError::EditRejected)?;
        self.record_edit(result.is_some());
        Ok(result)
    }

    pub fn apply_paste(&mut self, paste: StagedPaste) -> Result<Option<EditCommand>, SessionError> {
        let result = self
            .editable_history()?
            .commit_paste(paste)
            .map_err(|_| SessionError::EditRejected)?;
        self.record_edit(result.is_some());
        Ok(result)
    }

    pub fn undo(&mut self) -> Result<bool, SessionError> {
        let result = self
            .editable_history()?
            .undo()
            .map_err(|_| SessionError::EditRejected)?;
        self.record_edit(result);
        Ok(result)
    }

    pub fn redo(&mut self) -> Result<bool, SessionError> {
        let result = self
            .editable_history()?
            .redo()
            .map_err(|_| SessionError::EditRejected)?;
        self.record_edit(result);
        Ok(result)
    }

    fn record_edit(&mut self, changed: bool) {
        if changed {
            self.revision += 1;
            self.is_conflicted = self.is_conflicted();
        }
    }

    fn editable_history(&mut self) -> Result<&mut EditHistory, SessionError> {
        if self.is_read_only() {
            return Err(SessionError::ReadOnly);
        }
        self.history()
    }

    // Recording a finished save must not depend on the destination's current
    // permissions: the bytes are already on disk.
    fn history(&mut self) -> Result<&mut EditHistory, SessionError> {
        self.ensure_idle()?;
        match &mut self.content {
            SessionContent::Editable(history) => Ok(history),
            SessionContent::Protected(_) => Err(SessionError::Protected),
        }
    }

    fn ensure_idle(&self) -> Result<(), SessionError> {
        if self.is_saving {
            return Err(SessionError::Saving);
        }
        Ok(())
    }

    pub fn prepare_observation(&self) -> Result<ObservationJob, SessionError> {
        self.ensure_idle()?;
        Ok(ObservationJob {
            storage: Arc::clone(&self.storage),
            resource: self.resource.clone(),
        })
    }

    /// Apply a report from this resource in read order. The caller keeps
    /// observation jobs and saves mutually exclusive.
    pub fn observe_external_report(
        &mut self,
        report: ObservationReport,
    ) -> Result<ExternalChange, SessionError> {
        self.ensure_idle()?;
        Ok(self.apply_observation(report.0)?)
    }

    /// Read the current resource and update the session's external state.
    pub fn refresh_external(&mut self) -> Result<ExternalChange, SessionError> {
        let report = self.prepare_observation()?.run();
        self.observe_external_report(report)
    }

    /// Record a fresh result for this resource. Callers must supply observations
    /// in read order. Use a phased observation job for polling and monitor events.
    pub fn observe_external(
        &mut self,
        result: Result<ReadSnapshot, StorageError>,
    ) -> Result<ExternalChange, SessionError> {
        self.ensure_idle()?;
        Ok(self.record_observation(result)?)
    }

    fn record_observation(
        &mut self,
        result: Result<ReadSnapshot, StorageError>,
    ) -> Result<ExternalChange, StorageError> {
        let capabilities = self.storage.capabilities(&self.resource);
        self.apply_observation((result, capabilities))
    }

    fn apply_observation(
        &mut self,
        (result, capabilities): Observation,
    ) -> Result<ExternalChange, StorageError> {
        self.capabilities = capabilities;
        self.last_observation_error = result.as_ref().err().copied();
        let snapshot = match result {
            Ok(snapshot) => snapshot,
            Err(StorageError::NotFound) => {
                self.is_missing = true;
                self.external = None;
                return Ok(ExternalChange::Missing);
            }
            Err(error) => {
                self.external = None;
                return Err(self.record_storage_error(error));
            }
        };
        self.is_missing = false;
        if snapshot.version == self.baseline && !self.needs_baseline_recovery {
            self.external = None;
            self.is_conflicted = false;
            return Ok(ExternalChange::Unchanged);
        }
        let same_content = snapshot.version.hash == self.baseline.hash;
        let metadata_only = same_content && !self.needs_baseline_recovery;
        self.is_conflicted = self.is_conflicted
            || self.needs_baseline_recovery
            || (self.is_dirty() && !metadata_only);
        self.external = Some(snapshot);
        Ok(if self.is_conflicted {
            ExternalChange::Conflict
        } else if metadata_only {
            ExternalChange::MetadataOnly
        } else {
            ExternalChange::ReloadAvailable
        })
    }

    /// Perform the clean reload indicated by an observation. Recheck dirty
    /// state so an edit made after observation takes precedence. A reload
    /// replaces edit history, including undo and redo for already-saved edits.
    /// Callers must apply the D-37 history rule themselves. The UI does so in
    /// its `decide` policy.
    pub fn reload_if_clean(&mut self) -> Result<bool, SessionError> {
        self.ensure_idle()?;
        if !self.can_reload_observed() {
            return Ok(false);
        }
        // Re-read so a delayed notification never installs a stale snapshot.
        if self.observe_external_report(self.prepare_observation()?.run())?
            == ExternalChange::Missing
        {
            return Err(StorageError::NotFound.into());
        }
        self.reload_observed_if_clean()
    }

    /// Callers must apply the D-37 history rule themselves. The UI does so in
    /// its `decide` policy.
    fn can_reload_observed(&self) -> bool {
        self.external_change() == ExternalChange::ReloadAvailable
            && !self.is_dirty()
            && self.permission_warning.is_none()
    }

    /// Installs the snapshot just applied by the caller's observation job.
    pub fn reload_observed_if_clean(&mut self) -> Result<bool, SessionError> {
        self.ensure_idle()?;
        if !self.can_reload_observed() {
            return Ok(false);
        }
        // Keep the observed version available for review when it cannot be reloaded.
        if let Some(snapshot) = &self.external {
            check_line_limit(snapshot.bytes.expose()).map_err(|_| SessionError::TooManyLines)?;
        }
        let Some(snapshot) = self.external.take() else {
            return Ok(false);
        };
        self.install_reload(snapshot, self.capabilities)?;
        Ok(true)
    }

    /// Caller confirms discard before invoking this operation.
    pub fn reload_and_discard(&mut self) -> Result<(), SessionError> {
        let report = self.prepare_observation()?.run();
        self.reload_and_discard_report(report)
    }

    pub fn reload_and_discard_report(
        &mut self,
        ObservationReport((result, capabilities)): ObservationReport,
    ) -> Result<(), SessionError> {
        self.ensure_idle()?;
        match result {
            Ok(snapshot) => self.install_reload(snapshot, capabilities),
            Err(error) => {
                let _ = self.apply_observation((Err(error), capabilities));
                Err(error.into())
            }
        }
    }

    /// Accepts metadata from a fresh read without writing or replacing history.
    pub fn accept_metadata_change(
        &mut self,
        report: ObservationReport,
    ) -> Result<ExternalChange, SessionError> {
        let change = self.observe_external_report(report)?;
        if change == ExternalChange::ReloadAvailable {
            self.is_conflicted = true;
            return Ok(ExternalChange::Conflict);
        }
        if change == ExternalChange::MetadataOnly {
            self.accept_observed_metadata()?;
            return Ok(self.external_change());
        }
        Ok(change)
    }

    /// Use immediately after a metadata-only observation on a pristine session.
    pub fn accept_observed_metadata(&mut self) -> Result<(), SessionError> {
        self.ensure_idle()?;
        if !self.needs_baseline_recovery
            && self.permission_warning.is_none()
            && self.external_change() == ExternalChange::MetadataOnly
            && let Some(snapshot) = self.external.take()
        {
            self.accept_version(snapshot.version, self.capabilities);
        }
        Ok(())
    }

    fn install_reload(
        &mut self,
        snapshot: ReadSnapshot,
        capabilities: StorageCapabilities,
    ) -> Result<(), SessionError> {
        self.content = Self::load_content(snapshot.bytes)?;
        self.generation += 1;
        self.revision += 1;
        self.accept_version(snapshot.version, capabilities);
        Ok(())
    }

    fn accept_version(&mut self, version: DiskVersion, capabilities: StorageCapabilities) {
        self.baseline = version;
        self.capabilities = capabilities;
        self.external = None;
        self.is_conflicted = false;
        self.is_missing = false;
        self.needs_baseline_recovery = false;
        self.last_observation_error = None;
    }

    fn ensure_save_allowed(&self) -> Result<(), SessionError> {
        self.ensure_idle()?;
        if self.permission_warning.is_some() {
            return Err(SessionError::PostWriteWarningUnacknowledged);
        }
        if self.is_missing {
            return Err(StorageError::NotFound.into());
        }
        Ok(())
    }

    fn ensure_overwrite_allowed(&mut self) -> Result<(), SessionError> {
        self.ensure_save_allowed()?;
        self.capabilities = self.storage.capabilities(&self.resource);
        // Capabilities cannot tell a deleted file from a read-only one, and
        // Missing leads the user to Save As instead of a permission fix.
        if !self.capabilities.is_writable
            && matches!(self.refresh_external(), Ok(ExternalChange::Missing))
        {
            return Err(StorageError::NotFound.into());
        }
        if self.is_read_only() {
            return Err(StorageError::ReadOnly.into());
        }
        Ok(())
    }

    /// Saving a clean session may reload it and replace its edit history,
    /// including undo and redo for already-saved edits.
    pub fn save(&mut self) -> Result<SaveOutcome, SessionError> {
        let job = self.prepare_save()?;
        self.run_save(job)
    }

    pub fn prepare_save(&mut self) -> Result<SaveJob, SessionError> {
        self.ensure_save_allowed()?;
        let is_conflicted = self.is_conflicted;
        let has_external_content_change = self
            .external
            .as_ref()
            .is_some_and(|snapshot| snapshot.version.hash != self.baseline.hash);
        let needs_baseline_recovery = self.needs_baseline_recovery;
        let bytes = self.is_dirty().then(|| self.serialize_for_save());
        Ok(self.begin_save(SaveOperation::Save {
            baseline: self.baseline.clone(),
            is_conflicted,
            has_external_content_change,
            has_history: self.can_undo() || self.can_redo(),
            needs_baseline_recovery,
            bytes,
        }))
    }

    fn begin_save(&mut self, operation: SaveOperation) -> SaveJob {
        self.is_saving = true;
        SaveJob {
            storage: Arc::clone(&self.storage),
            resource: self.resource.clone(),
            operation,
        }
    }

    fn serialize_for_save(&self) -> Result<Vec<u8>, SessionError> {
        let document = self.document().ok_or(SessionError::Protected)?;
        document
            .check_invariants()
            .map_err(|_| SessionError::InvalidDocument)?;
        Ok(document.serialize())
    }

    fn run_save(&mut self, job: SaveJob) -> Result<SaveOutcome, SessionError> {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job.run())) {
            Ok(report) => self.finish_save(Some(report)),
            Err(payload) => {
                let _ = self.finish_save(None);
                std::panic::resume_unwind(payload);
            }
        }
    }

    /// Caller confirms overwrite of the reviewed version. Revalidate that
    /// version before writing and pass it to the port's conditional replace.
    pub fn overwrite_confirmed(
        &mut self,
        reviewed: &DiskVersion,
    ) -> Result<SaveOutcome, SessionError> {
        self.ensure_overwrite_allowed()?;
        if !self.is_conflicted()
            || self
                .external
                .as_ref()
                .is_none_or(|s| &s.version != reviewed)
        {
            return Err(SessionError::Conflict);
        }
        let current = self
            .storage
            .read(&self.resource)
            .map_err(|e| self.record_storage_error(e))?;
        if &current.version != reviewed {
            self.record_observation(Ok(current))?;
            return Err(SessionError::Conflict);
        }
        replacement_requirement(self.capabilities)?;
        let bytes = self.serialize_for_save()?;
        let job = self.begin_save(SaveOperation::Replace {
            expected: current.version,
            bytes,
        });
        self.run_save(job)
    }

    /// Complete the job prepared by this session. Pass None when the worker
    /// terminates without a report. The session stays busy until completion.
    pub fn finish_save(&mut self, report: Option<SaveReport>) -> Result<SaveOutcome, SessionError> {
        self.is_saving = false;
        let report = report.ok_or(SessionError::SaveInterrupted)?;
        if let Some(capabilities) = report.preflight {
            self.capabilities = capabilities;
        }
        if let Some(observation) = report.preflight_observation {
            let _ = self.apply_observation(observation);
        }
        match report.result {
            SaveResult::Rejected(error) => Err(error),
            SaveResult::Clean {
                observation,
                reread,
                reload_capabilities,
            } => {
                if self.apply_observation(observation)? == ExternalChange::Missing {
                    return Err(StorageError::NotFound.into());
                }
                let Some(reread) = reread else {
                    return Ok(SaveOutcome::Unchanged);
                };
                let snapshot = reread.map_err(|error| self.record_storage_error(error))?;
                if let Some(capabilities) = reload_capabilities {
                    if snapshot.version.hash == self.baseline.hash {
                        self.apply_observation((Ok(snapshot), capabilities))?;
                    } else {
                        self.install_reload(snapshot, capabilities)?;
                        return Ok(SaveOutcome::Reloaded);
                    }
                }
                Ok(SaveOutcome::Unchanged)
            }
            SaveResult::Saved {
                destination,
                version,
                capabilities,
            } => {
                self.resource = destination;
                self.permission_warning = None;
                self.has_unverified_permissions = false;
                self.accept_version(version, capabilities);
                self.history()?.mark_saved();
                Ok(SaveOutcome::Saved)
            }
            SaveResult::WrittenWithWarning {
                destination,
                reason,
                recovery,
                baseline_recovered,
            } => {
                if self.resource != destination {
                    self.resource = destination;
                    self.permission_warning = None;
                    self.is_missing = false;
                    self.last_observation_error = None;
                }
                if reason != PostWriteFailure::Content {
                    self.permission_warning = Some(reason);
                    self.has_unverified_permissions = true;
                }
                self.needs_baseline_recovery = true;
                self.is_conflicted = true;
                self.external = None;
                let (snapshot, capabilities) = recovery;
                let recovery_error = match snapshot {
                    Ok(snapshot) if baseline_recovered => {
                        self.accept_version(snapshot.version, capabilities);
                        None
                    }
                    result => match self.apply_observation((result, capabilities)) {
                        Ok(_) => self.last_observation_error,
                        Err(error) => Some(error),
                    },
                };
                // Keep history and the dirty checkpoint until a verified save.
                Ok(SaveOutcome::WrittenWithWarning {
                    reason,
                    baseline_recovered,
                    recovery_error,
                })
            }
            SaveResult::Conflict(observation) => {
                let _ = self.apply_observation(observation);
                Err(StorageError::Conflict.into())
            }
            SaveResult::Failed(error, capabilities) => {
                self.capabilities = capabilities;
                Err(self.record_storage_error(error).into())
            }
        }
    }

    fn record_storage_error(&mut self, error: StorageError) -> StorageError {
        #[allow(
            unreachable_patterns,
            reason = "handle future storage errors without changing session state"
        )]
        match error {
            StorageError::NotFound => {
                self.is_missing = true;
                self.external = None;
            }
            StorageError::ReadOnly | StorageError::PermissionDenied => {
                self.capabilities.is_writable = false;
            }
            _ => {}
        }
        error
    }

    pub fn save_as(
        &mut self,
        destination: ResourceRef,
        target: SaveAsTarget,
    ) -> Result<SaveOutcome, SessionError> {
        let job = self.prepare_save_as(destination, target)?;
        self.run_save(job)
    }

    pub fn prepare_save_as(
        &mut self,
        destination: ResourceRef,
        target: SaveAsTarget,
    ) -> Result<SaveJob, SessionError> {
        self.ensure_idle()?;
        let bytes = self.serialize_for_save()?;
        if destination == self.resource {
            return Err(SessionError::InvalidSaveAs);
        }
        Ok(self.begin_save(SaveOperation::SaveAs {
            destination,
            target,
            baseline: self.baseline.clone(),
            bytes,
        }))
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod save_phases;
