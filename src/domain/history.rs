//! Document-owned undo and redo for confirmed edits.

use std::collections::{BTreeSet, VecDeque};

const MAX_UNDO_STEPS: usize = 1_000;

use super::{
    document::{EnvDocument, EnvNode, InvariantViolation, NodeId},
    edit::{
        ConversionPolicy, EditCommand, EditError, SetValueOutcome, insert_assignment,
        remove_assignment, set_value,
    },
    paste::StagedPaste,
    redact::Redacted,
};

/// An edit request. Applying it produces a command only if it changes the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditRequest<'a> {
    SetValue {
        node_id: NodeId,
        value: Redacted<&'a str>,
        policy: ConversionPolicy,
    },
    InsertAssignment {
        key: Redacted<&'a str>,
        value: Redacted<&'a str>,
        policy: ConversionPolicy,
    },
    RemoveAssignment {
        node_id: NodeId,
    },
}

impl EditRequest<'_> {
    fn apply(self, document: &mut EnvDocument) -> Result<Option<EditCommand>, EditError> {
        match self {
            Self::SetValue {
                node_id,
                value,
                policy,
            } => match set_value(document, node_id, value.into_inner(), policy)? {
                SetValueOutcome::Unchanged => Ok(None),
                SetValueOutcome::Applied(command) => Ok(Some(command)),
            },
            Self::InsertAssignment { key, value, policy } => {
                insert_assignment(document, key.into_inner(), value.into_inner(), policy).map(Some)
            }
            Self::RemoveAssignment { node_id } => remove_assignment(document, node_id).map(Some),
        }
    }
}

// Full node states also preserve parsed syntax, terminators and retired blanks.
#[derive(Debug)]
struct NodeChange {
    before: EnvNode,
    after: EnvNode,
}

#[derive(Debug)]
struct Entry {
    changes: Vec<NodeChange>,
}

impl Entry {
    fn replay(&self, document: &mut EnvDocument, is_redo: bool) -> Result<(), EditError> {
        if let [change] = self.changes.as_slice() {
            let snapshot = if is_redo {
                &change.after
            } else {
                &change.before
            };
            let node = document
                .node_mut(snapshot.id())
                .ok_or(EditError::NodeNotFound)?;
            let previous = std::mem::replace(node, snapshot.clone());
            if let Err(error) = document.check_invariants() {
                *document
                    .node_mut(snapshot.id())
                    .ok_or(EditError::NodeNotFound)? = previous;
                return Err(EditError::Invariant(error));
            }
            return Ok(());
        }
        let mut staged = document.clone();
        let positions = staged.node_positions();
        for change in &self.changes {
            let snapshot = if is_redo {
                &change.after
            } else {
                &change.before
            };
            let index = positions
                .get(&snapshot.id())
                .copied()
                .ok_or(EditError::NodeNotFound)?;
            *staged.node_at_mut(index).ok_or(EditError::NodeNotFound)? = snapshot.clone();
        }
        staged.check_invariants().map_err(EditError::Invariant)?;
        *document = staged;
        Ok(())
    }
}

/// The immutable source supplies both unchanged ends of the saved byte stream.
/// Only the span between the first and last changed nodes needs its own bytes.
#[derive(Debug)]
struct Checkpoint {
    prefix_len: usize,
    suffix_start: usize,
    middle: Redacted<Vec<u8>>,
}

impl Checkpoint {
    fn capture(document: &EnvDocument) -> Self {
        let mut remaining = document.source();
        let mut chunks = document.serialized_chunks();
        while let Some(chunk) = chunks.clone().next() {
            let Some(rest) = remaining.strip_prefix(chunk) else {
                break;
            };
            remaining = rest;
            chunks.next();
        }
        let prefix_len = document.source().len() - remaining.len();
        while let Some(chunk) = chunks.clone().next_back() {
            let Some(rest) = remaining.strip_suffix(chunk) else {
                break;
            };
            remaining = rest;
            chunks.next_back();
        }
        let mut middle = Vec::with_capacity(chunks.clone().map(<[u8]>::len).sum());
        for chunk in chunks {
            middle.extend_from_slice(chunk);
        }
        Self {
            prefix_len,
            suffix_start: prefix_len + remaining.len(),
            middle: Redacted::new(middle),
        }
    }

    fn matches(&self, document: &EnvDocument) -> bool {
        let source = document.source();
        let (Some(prefix), Some(suffix)) = (
            source.get(..self.prefix_len),
            source.get(self.suffix_start..),
        ) else {
            return false;
        };
        // Undo and reinsertion can produce identical bytes with different node boundaries.
        let mut saved = [prefix, self.middle.expose().as_slice(), suffix]
            .into_iter()
            .filter(|part| !part.is_empty());
        let mut remaining: &[u8] = &[];
        for mut chunk in document.serialized_chunks() {
            while !chunk.is_empty() {
                if remaining.is_empty() {
                    let Some(next) = saved.next() else {
                        return false;
                    };
                    remaining = next;
                }
                let len = remaining.len().min(chunk.len());
                let (head, tail) = chunk.split_at(len);
                let Some(rest) = remaining.strip_prefix(head) else {
                    return false;
                };
                remaining = rest;
                chunk = tail;
            }
        }
        remaining.is_empty() && saved.next().is_none()
    }
}

/// Owns one document and exposes it through a shared reference so that every
/// mutation passes through its history and replay cannot target another document.
#[derive(Debug)]
pub struct EditHistory {
    document: EnvDocument,
    saved: Checkpoint,
    undo: VecDeque<Entry>,
    redo: VecDeque<Entry>,
}

impl EditHistory {
    /// Starts with the document's current bytes as the confirmed snapshot.
    pub fn new(document: EnvDocument) -> Result<Self, InvariantViolation> {
        document.check_invariants()?;
        Ok(Self {
            saved: Checkpoint::capture(&document),
            document,
            undo: VecDeque::new(),
            redo: VecDeque::new(),
        })
    }

    pub fn document(&self) -> &EnvDocument {
        &self.document
    }

    pub fn is_dirty(&self) -> bool {
        !self.saved.matches(&self.document)
    }

    /// Records the current bytes after the caller confirms a successful save.
    pub fn mark_saved(&mut self) {
        self.saved = Checkpoint::capture(&self.document);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn apply(&mut self, request: EditRequest<'_>) -> Result<Option<EditCommand>, EditError> {
        // set_value validates and rolls back on failure, and never touches a neighbor.
        let EditRequest::SetValue { node_id, .. } = &request else {
            return self.apply_requests([request], false);
        };
        let node_id = *node_id;
        let before = self
            .document
            .node(node_id)
            .ok_or(EditError::NodeNotFound)?
            .clone();
        let Some(command) = request.apply(&mut self.document)? else {
            return Ok(None);
        };
        let after = self
            .document
            .node(node_id)
            .ok_or(EditError::NodeNotFound)?
            .clone();
        self.record(vec![NodeChange { before, after }]);
        Ok(Some(command))
    }

    /// Applies requests in order on a staged document, committing one history
    /// entry only if all requests succeed and at least one changes a node.
    pub fn apply_batch<'a>(
        &mut self,
        requests: impl IntoIterator<Item = EditRequest<'a>>,
    ) -> Result<Option<EditCommand>, EditError> {
        self.apply_requests(requests, true)
    }

    pub fn commit_paste(&mut self, paste: StagedPaste) -> Result<Option<EditCommand>, EditError> {
        let (base, staged, commands) = paste.into_parts();
        // Include IDs and tombstones because byte-identical documents can
        // have different occurrence targets or reserved IDs.
        if self.document != base {
            return Err(EditError::StalePaste);
        }
        self.commit(staged, commands, true)
    }

    fn apply_requests<'a>(
        &mut self,
        requests: impl IntoIterator<Item = EditRequest<'a>>,
        is_batch: bool,
    ) -> Result<Option<EditCommand>, EditError> {
        let mut staged = self.document.clone();
        let mut commands = Vec::new();
        for request in requests {
            if let Some(command) = request.apply(&mut staged)? {
                commands.push(command);
            }
        }
        self.commit(staged, commands, is_batch)
    }

    fn commit(
        &mut self,
        staged: EnvDocument,
        mut commands: Vec<EditCommand>,
        is_batch: bool,
    ) -> Result<Option<EditCommand>, EditError> {
        if commands.is_empty() {
            return Ok(None);
        }
        staged.check_invariants().map_err(EditError::Invariant)?;
        let mut ids = BTreeSet::new();
        for command in &commands {
            record_affected_ids(command, &mut ids);
        }
        let staged_positions = staged.node_positions();
        let base_positions = self.document.node_positions();
        let changes = ids
            .into_iter()
            .map(|id| {
                let after = staged_positions
                    .get(&id)
                    .and_then(|&index| staged.nodes().get(index))
                    .ok_or(EditError::NodeNotFound)?
                    .clone();
                // Retain a tombstone for each undone insert. Its ID stays reserved
                // even when another edit discards the redo stack.
                let before = base_positions
                    .get(&id)
                    .and_then(|&index| self.document.nodes().get(index))
                    .cloned()
                    .unwrap_or_else(|| {
                        let mut inserted = after.clone();
                        inserted.set_removed(true);
                        inserted
                    });
                Ok(NodeChange { before, after })
            })
            .collect::<Result<_, EditError>>()?;
        self.document = staged;
        self.record(changes);
        Ok(if is_batch {
            Some(EditCommand::Batch(commands))
        } else {
            commands.pop()
        })
    }

    fn record(&mut self, changes: Vec<NodeChange>) {
        if self.undo.len() == MAX_UNDO_STEPS {
            self.undo.pop_front();
        }
        self.undo.push_back(Entry { changes });
        self.redo.clear();
    }

    /// Returns whether a history entry was undone.
    pub fn undo(&mut self) -> Result<bool, EditError> {
        replay(&mut self.document, &mut self.undo, &mut self.redo, false)
    }

    /// Returns whether a history entry was redone.
    pub fn redo(&mut self) -> Result<bool, EditError> {
        replay(&mut self.document, &mut self.redo, &mut self.undo, true)
    }
}

fn record_affected_ids(command: &EditCommand, ids: &mut BTreeSet<NodeId>) {
    let (id, neighbor) = match command {
        EditCommand::SetValue { node_id, .. } => (*node_id, None),
        EditCommand::InsertAssignment {
            created_id,
            neighbor,
            ..
        } => (*created_id, neighbor.as_ref()),
        EditCommand::RemoveAssignment {
            node_id, neighbor, ..
        } => (*node_id, neighbor.as_ref()),
        EditCommand::Batch(commands) => {
            for command in commands {
                record_affected_ids(command, ids);
            }
            return;
        }
    };
    ids.insert(id);
    if let Some(neighbor) = neighbor {
        ids.insert(neighbor.node_id);
    }
}

fn replay(
    document: &mut EnvDocument,
    from: &mut VecDeque<Entry>,
    to: &mut VecDeque<Entry>,
    is_redo: bool,
) -> Result<bool, EditError> {
    let Some(entry) = from.back() else {
        return Ok(false);
    };
    entry.replay(document, is_redo)?;
    to.extend(from.pop_back());
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::parser::parse, test_support::SENTINEL};

    const POLICY: ConversionPolicy = ConversionPolicy::ConvertToDouble;

    fn history(bytes: &[u8]) -> EditHistory {
        EditHistory::new(parse(bytes.to_vec()).unwrap()).unwrap()
    }

    fn insert(key: &str) -> EditRequest<'_> {
        EditRequest::InsertAssignment {
            key: Redacted::new(key),
            value: Redacted::new("2"),
            policy: POLICY,
        }
    }

    #[test]
    fn set_value_restores_kind_and_tracks_saved_bytes() {
        let mut history = history(b"A='one'");
        let before = history.document().nodes().first().unwrap().clone();
        assert!(!history.is_dirty());
        history
            .apply(EditRequest::SetValue {
                node_id: before.id(),
                value: Redacted::new("it's changed"),
                policy: POLICY,
            })
            .unwrap();
        let after = history.document().nodes().first().unwrap().clone();
        assert!(before.kind() != after.kind());
        assert!(history.is_dirty());
        assert!(history.undo().unwrap());
        assert!(!history.is_dirty());
        assert!(history.document().node(before.id()) == Some(&before));
        assert!(history.redo().unwrap());
        history.mark_saved();
        assert!(!history.is_dirty());
        assert!(history.undo().unwrap());
        assert!(history.is_dirty());
        assert!(history.redo().unwrap());
        assert!(!history.is_dirty());
        assert!(history.document().node(after.id()) == Some(&after));
    }

    #[test]
    fn insert_reuses_id_and_restores_raw_neighbor() {
        let mut history = history(b"A=1\r\nraw line");
        let command = history.apply(insert("B")).unwrap().unwrap();
        let EditCommand::InsertAssignment {
            created_id,
            neighbor: Some(_),
            ..
        } = command
        else {
            panic!("expected insertion with a boundary change");
        };
        for _ in 0..3 {
            assert!(history.undo().unwrap());
            assert!(history.document().serialize() == b"A=1\r\nraw line");
            assert!(history.document().node(created_id).unwrap().is_removed());
            assert!(history.redo().unwrap());
            assert!(history.document().serialize() == b"A=1\r\nraw line\r\nB=2");
            assert!(!history.document().node(created_id).unwrap().is_removed());
        }
    }

    #[test]
    fn removal_restores_neighbors_including_retired_blank() {
        for (input, expected) in [
            (b"A=1\r\nB=2".as_slice(), b"A=1".as_slice()),
            (b"A=1\r\n\r\nB=2", b"A=1\r\n"),
            (b"raw line\r\nB=2", b"raw line"),
        ] {
            let mut history = history(input);
            let before = history.document().clone();
            let node_id = before.nodes().last().unwrap().id();
            history
                .apply(EditRequest::RemoveAssignment { node_id })
                .unwrap();
            assert!(history.document().serialize() == expected);
            assert!(history.undo().unwrap());
            assert!(history.document() == &before);
            assert!(history.redo().unwrap());
            assert!(history.document().serialize() == expected);
        }
    }

    #[test]
    fn batch_replays_once_and_new_apply_clears_redo() {
        let mut history = history(b"A=1");
        let node_id = history.document().nodes().first().unwrap().id();
        let command = history
            .apply_batch([
                insert("B"),
                EditRequest::RemoveAssignment { node_id },
                insert("C"),
            ])
            .unwrap();
        assert!(matches!(command, Some(EditCommand::Batch(commands)) if commands.len() == 3));
        assert!(history.document().serialize() == b"B=2\nC=2");
        let after = history.document().clone();
        history.apply(insert("D")).unwrap();
        assert!(history.undo().unwrap());
        assert!(history.undo().unwrap());
        assert!(history.document().serialize() == b"A=1");
        assert!(!history.undo().unwrap());
        assert!(history.redo().unwrap());
        assert!(history.document().serialize() == after.serialize());
        assert!(history.redo().unwrap());
        assert!(history.document().serialize() == b"B=2\nC=2\nD=2");
        assert!(history.undo().unwrap());
        history.apply(insert("E")).unwrap();
        assert!(!history.redo().unwrap());
    }

    #[test]
    fn failed_batch_preserves_document_and_both_stacks() {
        let mut history = history(b"A=1");
        history.apply(insert("B")).unwrap();
        history.apply(insert("C")).unwrap();
        assert!(history.undo().unwrap());
        let before = history.document().clone();
        assert!(matches!(
            history.apply_batch([insert("VALID"), insert("invalid-key")]),
            Err(EditError::InvalidKey)
        ));
        assert!(history.document() == &before);
        assert!(history.can_undo() && history.can_redo());
        assert!(history.undo().unwrap());
        assert!(history.document().serialize() == b"A=1");
        assert!(history.redo().unwrap());
        assert!(history.document() == &before);
        assert!(history.redo().unwrap());
        assert!(history.document().serialize() == b"A=1\nB=2\nC=2");
    }

    #[test]
    fn dirty_depends_on_bytes_and_noop_preserves_redo() {
        let mut history = history(b"A=1");
        let node_id = history.document().nodes().first().unwrap().id();
        let set = |value| EditRequest::SetValue {
            node_id,
            value: Redacted::new(value),
            policy: POLICY,
        };
        history.apply(set("2")).unwrap();
        history.apply(set("1")).unwrap();
        assert!(history.can_undo());
        assert!(!history.is_dirty());
        assert!(history.undo().unwrap());
        assert!(history.apply(set("2")).unwrap().is_none());
        assert!(history.can_redo());
        assert!(history.redo().unwrap());
        assert!(!history.is_dirty());
    }

    #[test]
    fn saving_a_middle_edit_only_keeps_the_changed_line() {
        let mut history = history(b"\xef\xbb\xbfA=1\r\nB=2\r\nC=3");
        let Some(node) = history.document().nodes().get(1) else {
            panic!("missing assignment");
        };
        let node_id = node.id();
        history
            .apply(EditRequest::SetValue {
                node_id,
                value: Redacted::new(SENTINEL),
                policy: POLICY,
            })
            .unwrap();
        history.mark_saved();
        assert!(history.saved.middle.expose() == format!("B={SENTINEL}\r\n").as_bytes());
        assert!(!history.is_dirty());
        assert!(history.undo().unwrap() && history.is_dirty());
        assert!(history.redo().unwrap() && !history.is_dirty());
        history
            .apply(EditRequest::RemoveAssignment { node_id })
            .unwrap();
        history.mark_saved();
        assert!(history.saved.middle.expose().is_empty());
        assert!(!history.is_dirty());
        assert!(history.undo().unwrap() && history.is_dirty());
        assert!(history.redo().unwrap() && !history.is_dirty());
    }

    #[test]
    fn checkpoint_compares_bytes_across_different_chunk_boundaries() {
        let history = history(b"A=1\r\nB=2");
        let checkpoint = Checkpoint {
            prefix_len: 2,
            suffix_start: 7,
            middle: Redacted::new(b"1\r\nB=".to_vec()),
        };
        assert!(checkpoint.matches(history.document()));
        let shorter = Checkpoint {
            middle: Redacted::new(b"1\nB=".to_vec()),
            ..checkpoint
        };
        assert!(!shorter.matches(history.document()));
    }

    #[test]
    fn checkpoint_tracks_preedited_bytes_and_prefix_changes() {
        let mut original = history(b"\xef\xbb\xbfA=1\r\nB=2");
        original.apply(insert("C")).unwrap();
        let mut edited = EditHistory::new(original.document().clone()).unwrap();
        assert!(!edited.is_dirty());
        let Some(last) = edited.document().nodes().last() else {
            panic!("expected an inserted node");
        };
        edited
            .apply(EditRequest::RemoveAssignment { node_id: last.id() })
            .unwrap();
        assert!(edited.is_dirty());
        edited.mark_saved();
        assert!(!edited.is_dirty());
        assert!(edited.undo().unwrap());
        assert!(edited.is_dirty());
        assert!(edited.redo().unwrap());
        assert!(!edited.is_dirty());
    }

    #[test]
    fn rejected_value_preserves_redo_and_checkpoint() {
        let mut history = history(b"A=1\r\n");
        let Some(first) = history.document().nodes().first() else {
            panic!("expected an assignment");
        };
        let node_id = first.id();
        let set = |value| EditRequest::SetValue {
            node_id,
            value: Redacted::new(value),
            policy: POLICY,
        };
        history.apply(set(SENTINEL)).unwrap();
        assert!(history.undo().unwrap());
        assert!(matches!(
            history.apply(set("\0")),
            Err(EditError::Unrepresentable)
        ));
        assert!(!history.is_dirty());
        assert!(!history.can_undo());
        assert!(history.redo().unwrap());
        assert!(history.is_dirty());
    }

    #[test]
    fn undo_retains_only_the_newest_steps_and_tracks_saved_bytes() {
        const { assert!(MAX_UNDO_STEPS == 1_000) };
        let source = format!("{SENTINEL}=0");
        let mut history = history(source.as_bytes());
        let node_id = history.document().nodes().first().map(EnvNode::id);
        assert!(node_id.is_some());
        let Some(node_id) = node_id else { return };
        let discarded_steps = 5;
        for step in 1..=MAX_UNDO_STEPS + discarded_steps {
            let value = format!("{SENTINEL}{step}");
            assert!(
                history
                    .apply(EditRequest::SetValue {
                        node_id,
                        value: Redacted::new(value.as_str()),
                        policy: POLICY,
                    })
                    .is_ok_and(|command| command.is_some())
            );
        }
        assert!(history.is_dirty());
        for _ in 0..MAX_UNDO_STEPS {
            assert!(history.undo() == Ok(true));
        }
        assert!(history.undo() == Ok(false));
        assert!(history.is_dirty());
        let oldest = format!("{SENTINEL}={SENTINEL}{discarded_steps}");
        assert!(history.document().serialize() == oldest.as_bytes());

        history.mark_saved();
        assert!(!history.is_dirty());
        for _ in 0..MAX_UNDO_STEPS {
            assert!(history.redo() == Ok(true));
        }
        assert!(history.redo() == Ok(false));
        assert!(history.is_dirty());
        for _ in 0..MAX_UNDO_STEPS {
            assert!(history.undo() == Ok(true));
        }
        assert!(!history.is_dirty());
    }

    #[test]
    fn history_request_and_batch_debug_hide_secrets() {
        let mut history = history(SENTINEL.as_bytes());
        let request = EditRequest::InsertAssignment {
            key: Redacted::new(SENTINEL),
            value: Redacted::new(SENTINEL),
            policy: POLICY,
        };
        assert!(!format!("{request:#?}").contains(SENTINEL));
        let command = history.apply_batch([request]).unwrap();
        history.mark_saved();
        history.undo().unwrap();
        assert!(!format!("{history:#?} {command:#?}").contains(SENTINEL));
    }
}
