#![allow(clippy::expect_used, reason = "fixture failures use fixed case names")]

use std::{
    cell::RefCell,
    env, fmt, fs,
    os::unix::fs::{DirBuilderExt, PermissionsExt, symlink},
    panic,
    path::{Path, PathBuf},
    process::Command,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use envy::{
    domain::{
        compare::{ConflictSummary, compare_conflict, compare_keys, duplicate_keys},
        document::{EnvDocument, NodeKind},
        edit::{ConversionPolicy, EditError},
        error::DomainError,
        history::{EditHistory, EditRequest},
        parser::parse,
        paste::{MAX_PASTE_BYTES, PasteDecision, PasteError, PastePlan},
        redact::Redacted,
    },
    infrastructure::{
        file_monitor::{FileMonitor, MonitorUnavailable},
        gio_storage::{GioStorage, MAX_FILE_SIZE},
    },
    services::{
        document_service::{
            DocumentSession, ExternalChange, SaveAsTarget, SaveOutcome, SessionError,
        },
        storage::{DocumentStorage, ResourceRef, StorageError},
    },
};
use gio::glib;

// The unit-test constant is private to the library.
const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";

const CHILD_MARKER: &str = "ENVY_SECRETS_AUDIT_CHILD";
const CHILD_TEST: &str = "secrets_audit_child";
const MONITOR_DEADLINE: Duration = Duration::from_secs(5);
const MONITOR_STEP: Duration = Duration::from_millis(10);

const PANIC_PROBE: &str = "envy audit panic probe";
const HANDLER_PROBE: &str = "envy audit handler probe";
const WRITER_PROBE: &str = "envy audit writer probe";
const STRUCTURED_PROBE: &str = "envy audit structured probe";
const PRINT_PROBE: &str = "envy audit print probe";
const PRINTERR_PROBE: &str = "envy audit printerr probe";

fn clean(text: &str, case: &str) {
    assert!(!text.contains(SENTINEL), "{case}");
    let compact: String = text.chars().filter(|ch| !ch.is_whitespace()).collect();
    let bytes = SENTINEL.as_bytes();
    let decimal = format!("{bytes:?}");
    let decimal = decimal.trim_matches(['[', ']']).replace(' ', "");
    let contiguous = |upper: bool| -> String {
        bytes
            .iter()
            .map(|byte| {
                if upper {
                    format!("{byte:02X}")
                } else {
                    format!("{byte:02x}")
                }
            })
            .collect()
    };
    let listed = |prefix: &str, upper: bool| -> String {
        bytes
            .iter()
            .map(|byte| {
                if upper {
                    format!("{prefix}{byte:02X}")
                } else {
                    format!("{prefix}{byte:02x}")
                }
            })
            .collect::<Vec<_>>()
            .join(",")
    };
    // Derived Debug of a byte buffer can expose the secret as decimal or hex
    // bytes, with or without separators and prefixes.
    for candidate in [
        decimal,
        contiguous(false),
        contiguous(true),
        listed("", false),
        listed("0x", false),
        listed("0X", true),
    ] {
        assert!(!compact.contains(&candidate), "{case}");
    }
}

fn debug(value: &impl fmt::Debug, case: &str) {
    clean(&format!("{value:?}"), case);
    clean(&format!("{value:#?}"), case);
    clean(&format!("{value:x?}"), case);
}

fn formatted(value: &(impl fmt::Debug + fmt::Display), case: &str) {
    debug(value, case);
    clean(&format!("{value}"), case);
}

fn rejected<T, E: fmt::Debug + fmt::Display>(result: Result<T, E>, case: &str) -> E {
    let Err(error) = result else { panic!("{case}") };
    formatted(&error, case);
    error
}

fn invalid_utf8() -> Vec<u8> {
    let mut bytes = format!("{SENTINEL}={SENTINEL}").into_bytes();
    bytes.push(0xff);
    bytes
}

fn insertion() -> EditRequest<'static> {
    EditRequest::InsertAssignment {
        key: Redacted::new(concat!("INSERT_", "ENVY_TEST_SENTINEL_9F2C")),
        value: Redacted::new(SENTINEL),
        policy: ConversionPolicy::ConvertToDouble,
    }
}

fn domain_outputs() {
    let input = format!(
        "{SENTINEL}={SENTINEL}\nS_{SENTINEL}='{SENTINEL}'\nD_{SENTINEL}=\"{SENTINEL}\"\nM_{SENTINEL}=\"{SENTINEL}\n{SENTINEL}\"\n# {SENTINEL}\n\ninvalid {SENTINEL}\n{SENTINEL}={SENTINEL}"
    );
    let doc = parse(input.into_bytes()).expect("parse");
    debug(&doc, "document");
    for node in doc.nodes() {
        debug(node, "node");
        debug(node.kind(), "node kind");
        debug(node.origin(), "node origin");
        if let NodeKind::Assignment(syntax) = node.kind() {
            debug(syntax, "assignment syntax");
            debug(&syntax.key, "redacted key");
        }
    }
    debug(
        &envy::domain::syntax::split_lines(doc.source(), doc.body_start()),
        "physical line metadata",
    );
    let error = rejected(parse(invalid_utf8()), "invalid UTF-8");
    assert!(
        matches!(error, DomainError::InvalidUtf8 { .. }),
        "UTF-8 error kind"
    );
    let malformed = EnvDocument::new(invalid_utf8());
    formatted(
        &malformed.check_invariants().expect_err("missing spans"),
        "invariant violation",
    );
    formatted(&MonitorUnavailable, "monitor error");

    let id = doc.nodes().first().expect("first assignment").id();
    let raw = doc
        .nodes()
        .iter()
        .find(|node| matches!(node.kind(), NodeKind::Raw))
        .expect("raw node")
        .id();
    let mut history = EditHistory::new(doc.clone()).expect("history");
    let changed = format!("{SENTINEL} changed");
    let request = EditRequest::SetValue {
        node_id: id,
        value: Redacted::new(&changed),
        policy: ConversionPolicy::ConvertToDouble,
    };
    debug(&request, "set request");
    let outcome = envy::domain::edit::set_value(
        &mut doc.clone(),
        id,
        &changed,
        ConversionPolicy::ConvertToDouble,
    )
    .expect("set outcome");
    debug(&outcome, "set value outcome");
    debug(&history.apply(request).expect("set value"), "set command");

    let newline = format!("{SENTINEL}\n{SENTINEL}");
    let error = rejected(
        envy::domain::edit::set_value(&mut doc.clone(), id, &newline, ConversionPolicy::Reject),
        "conversion rejection",
    );
    let EditError::NeedsConversion(conversion) = error else {
        panic!("conversion error kind")
    };
    formatted(&conversion, "codec error");
    formatted(&conversion.reason, "codec reason");
    let bad_key = format!("invalid {SENTINEL}");
    let error = rejected(
        envy::domain::edit::insert_assignment(
            &mut doc.clone(),
            &bad_key,
            SENTINEL,
            ConversionPolicy::ConvertToDouble,
        ),
        "invalid key",
    );
    assert!(
        matches!(error, EditError::InvalidKey),
        "invalid key error kind"
    );
    let error = rejected(
        history.apply(EditRequest::RemoveAssignment { node_id: raw }),
        "remove raw",
    );
    assert!(
        matches!(error, EditError::NotAnAssignment),
        "raw removal error kind"
    );
    debug(&insertion(), "insert request");
    let insert = history
        .apply(insertion())
        .expect("insert")
        .expect("insert command");
    debug(&insert, "insert command");
    let envy::domain::edit::EditCommand::InsertAssignment {
        neighbor: Some(neighbor),
        ..
    } = insert
    else {
        panic!("insert terminator change");
    };
    debug(&neighbor, "terminator change");
    debug(
        &history
            .apply(EditRequest::RemoveAssignment { node_id: id })
            .expect("remove"),
        "remove command",
    );
    assert!(history.undo().expect("undo"), "undo applied");
    debug(&history, "history after undo");
    assert!(history.redo().expect("redo"), "redo applied");
    debug(&history, "history after redo");

    let duplicates = duplicate_keys(&doc);
    assert!(!duplicates.is_empty(), "duplicate key fixture");
    debug(&duplicates, "duplicate keys");
    debug(
        &compare_keys(&doc, history.document()),
        "key comparison and presence",
    );
    let summary = compare_conflict(history.document(), &doc);
    assert!(
        matches!(summary, ConflictSummary::LinesOnly { .. }),
        "raw conflict summary kind"
    );
    debug(&summary, "raw conflict summary");

    let clipboard = format!("{SENTINEL}={SENTINEL}\ninvalid {SENTINEL}\n{SENTINEL}='{SENTINEL}'");
    let mut plan = PastePlan::new(history.document(), &clipboard).expect("paste plan");
    debug(&plan, "paste plan");
    assert!(!plan.invalid_lines().is_empty(), "invalid paste line");
    for entry in plan.entries() {
        assert!(entry.is_duplicate_in_paste, "duplicate paste key");
        debug(entry, "paste entry");
    }
    let error = rejected(plan.to_batch(), "partial paste");
    assert!(
        matches!(error, PasteError::PartialConfirmationRequired),
        "partial paste error kind"
    );
    plan.confirm_partial();
    let error = rejected(plan.to_batch(), "undecided paste");
    assert!(
        matches!(error, PasteError::Unresolved { .. }),
        "undecided error kind"
    );
    for line in [1, 3] {
        plan.decide(line, PasteDecision::Add)
            .expect("paste decision");
    }
    let staged = plan.finish().expect("staged paste");
    debug(&staged, "staged paste");
    debug(
        &history.commit_paste(staged).expect("commit paste"),
        "paste batch",
    );
    let oversized = SENTINEL.repeat(MAX_PASTE_BYTES / SENTINEL.len() + 1);
    let error = rejected(PastePlan::new(&doc, &oversized), "oversized paste");
    assert!(
        matches!(error, PasteError::TooLarge),
        "oversized paste error kind"
    );
}

fn audit_summary(summary: &ConflictSummary) {
    debug(summary, "conflict summary");
    let ConflictSummary::Structured { changes, .. } = summary else {
        panic!("structured conflict")
    };
    assert!(!changes.is_empty(), "conflict key fixture");
    for change in changes {
        debug(change, "key change");
    }
}

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let parent = PathBuf::from(env::var_os("HOME").expect("home")).join(".cache/envy-tests");
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&parent)
            .expect("private test cache");
        let path = parent.join(format!(
            "{SENTINEL}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let builder = {
            let mut builder = fs::DirBuilder::new();
            builder.mode(0o700);
            builder
        };
        if let Err(error) = builder.create(&path) {
            assert!(
                error.kind() == std::io::ErrorKind::AlreadyExists,
                "private test directory"
            );
            let _ = fs::remove_dir_all(&path);
            builder.create(&path).expect("private test directory retry");
        }
        Self(path)
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn resource(path: &Path) -> ResourceRef {
    use gio::prelude::FileExt;
    ResourceRef::from_uri(gio::File::for_path(path).uri())
}

fn storage_outputs() {
    let directory = TestDirectory::new();
    let source = directory.0.join(format!("{SENTINEL}.env"));
    let destination = directory.0.join(format!("{SENTINEL}-copy.env"));
    let link = directory.0.join(format!("{SENTINEL}-link.env"));
    let file = fs::File::create_new(&source).expect("create source");
    file.set_permissions(fs::Permissions::from_mode(0o600))
        .expect("private source");
    let bytes = format!("{SENTINEL}={SENTINEL}\n");
    fs::write(&source, &bytes).expect("write source");
    let reference = resource(&source);
    debug(&reference, "resource reference");
    debug(&GioStorage.capabilities(&reference), "storage capabilities");
    let snapshot = GioStorage.read(&reference).expect("read snapshot");
    debug(&snapshot, "read snapshot");
    let mut version = snapshot.version.clone();
    let mut hash = [0; 32];
    hash.iter_mut()
        .zip(SENTINEL.bytes())
        .for_each(|(byte, marker)| *byte = marker);
    version.hash = Redacted::new(hash);
    version.etag = Some(Redacted::new(SENTINEL.to_owned()));
    version
        .identity
        .as_mut()
        .expect("file identity")
        .selinux_label = Some(Some(Redacted::new(SENTINEL.as_bytes().to_vec())));
    debug(&version, "disk version");
    debug(&version.identity, "file identity");

    let mut session =
        DocumentSession::open(Arc::new(GioStorage), reference.clone()).expect("open session");
    debug(&session, "editable session");
    session.apply(insertion()).expect("edit session");
    let saved = session.save().expect("save");
    debug(&saved, "save outcome");
    assert!(matches!(saved, SaveOutcome::Saved), "save completed");
    let copy = resource(&destination);
    debug(
        &session
            .save_as(copy.clone(), SaveAsTarget::New)
            .expect("save as"),
        "save-as outcome",
    );
    let error = rejected(
        session.save_as(reference.clone(), SaveAsTarget::New),
        "existing destination",
    );
    assert!(
        matches!(error, SessionError::Storage(StorageError::AlreadyExists)),
        "already exists error kind"
    );
    symlink(&source, &link).expect("create symlink");
    let error = rejected(
        session.save_as(resource(&link), SaveAsTarget::New),
        "symlink destination",
    );
    assert!(
        matches!(error, SessionError::Storage(StorageError::Symlink)),
        "symlink error kind"
    );

    session.apply(insertion()).expect("edit copy");
    fs::write(&destination, format!("{SENTINEL}={SENTINEL}_external\n")).expect("external edit");
    let observed = session.refresh_external().expect("observe conflict");
    debug(&observed, "external change");
    assert!(
        matches!(observed, ExternalChange::Conflict),
        "external conflict observed"
    );
    debug(&session.external_snapshot(), "external snapshot");
    audit_summary(
        &session
            .conflict_summary()
            .expect("session conflict summary"),
    );
    assert!(
        matches!(
            rejected(session.save(), "conflicted save"),
            SessionError::Conflict
        ),
        "conflict error kind"
    );

    fs::set_permissions(&source, fs::Permissions::from_mode(0o400)).expect("read-only source");
    let error = rejected(
        GioStorage.replace_if_unchanged(&reference, &snapshot.version, bytes.as_bytes()),
        "read-only replace",
    );
    assert!(
        matches!(error, StorageError::ReadOnly),
        "read-only error kind"
    );
    fs::set_permissions(&source, fs::Permissions::from_mode(0o600)).expect("restore source mode");
    fs::write(&source, invalid_utf8()).expect("write protected bytes");
    let protected =
        DocumentSession::open(Arc::new(GioStorage), reference.clone()).expect("open protected");
    debug(&protected, "protected session");
    debug(
        protected.protected_bytes().expect("protected bytes"),
        "redacted protected bytes",
    );
    fs::OpenOptions::new()
        .write(true)
        .open(&source)
        .expect("open for extension")
        .set_len(MAX_FILE_SIZE + 1)
        .expect("extend oversized fixture");
    assert!(
        matches!(
            rejected(GioStorage.read(&reference), "oversized file"),
            StorageError::TooLarge
        ),
        "file size error kind"
    );
    fs::remove_file(&source).expect("unlink source");
    assert!(
        matches!(
            rejected(
                DocumentSession::open(Arc::new(GioStorage), reference.clone()),
                "open missing session"
            ),
            SessionError::Storage(StorageError::NotFound)
        ),
        "missing session error kind"
    );
    assert!(
        matches!(
            rejected(GioStorage.read(&reference), "missing file"),
            StorageError::NotFound
        ),
        "missing error kind"
    );
}

fn monitor_outputs() {
    let directory = TestDirectory::new();
    let path = directory.0.join(format!("{SENTINEL}.env"));
    fs::write(&path, format!("{SENTINEL}={SENTINEL}\n")).expect("write monitored fixture");
    let reference = resource(&path);
    let context = glib::MainContext::new();
    context
        .with_thread_default(|| {
            context.block_on(async {
                let triggers = Rc::new(RefCell::new(0_usize));
                let observed = Rc::clone(&triggers);
                let watcher = FileMonitor::new(&reference, false, move |_trigger| {
                    *observed.borrow_mut() += 1;
                })
                .expect("monitor sentinel file");
                fs::write(&path, format!("{SENTINEL}={SENTINEL} external\n"))
                    .expect("external write");
                let deadline = Instant::now() + MONITOR_DEADLINE;
                while *triggers.borrow() == 0 {
                    assert!(Instant::now() < deadline, "monitor trigger deadline");
                    glib::timeout_future(MONITOR_STEP).await;
                }
                watcher.poll_now();
                drop(watcher);
            });
        })
        .expect("monitor main context");
}

fn untrusted_resource_outputs() {
    for uri in [
        format!("sftp://host/{SENTINEL}/.env"),
        "file:///%ZZ".to_owned(),
        format!("relative/{SENTINEL}/.env"),
    ] {
        let reference = ResourceRef::from_uri(uri);
        debug(&reference, "untrusted resource reference");
        assert!(
            matches!(
                rejected(GioStorage.read(&reference), "untrusted read"),
                StorageError::Io {
                    kind: std::io::ErrorKind::Unsupported
                }
            ),
            "untrusted read rejection"
        );
        debug(
            &GioStorage.capabilities(&reference),
            "untrusted storage capabilities",
        );
        assert!(
            matches!(
                rejected(
                    DocumentSession::open(Arc::new(GioStorage), reference.clone()),
                    "untrusted session"
                ),
                SessionError::Storage(StorageError::Io {
                    kind: std::io::ErrorKind::Unsupported
                })
            ),
            "untrusted session rejection"
        );
        assert!(
            matches!(
                rejected(
                    FileMonitor::new(&reference, false, |_| {}),
                    "untrusted monitor"
                ),
                MonitorUnavailable
            ),
            "untrusted monitor rejection"
        );
    }
}

#[test]
fn sentinel_stays_out_of_core_diagnostics() {
    let marker_dir = TestDirectory::new();
    let marker = marker_dir.0.join("complete");
    let executable = env::current_exe().expect("test executable");
    let output = Command::new(executable)
        .args(["--exact", CHILD_TEST, "--ignored"])
        .env(CHILD_MARKER, &marker)
        .env("G_MESSAGES_DEBUG", "all")
        .env("RUST_BACKTRACE", "0")
        .output()
        .expect("run secrets audit child");
    assert!(output.status.success(), "secrets audit subprocess failed");
    assert!(
        marker.is_file(),
        "secrets audit subprocess did not complete"
    );
    let mut captured = output.stdout;
    captured.extend(output.stderr);
    let captured = String::from_utf8_lossy(&captured);
    clean(&captured, "subprocess diagnostics");
    // The writer forwards to GLib's default writer, so the raw capture must
    // include the probe. Otherwise the channel is silently unverified.
    assert!(
        captured.contains(STRUCTURED_PROBE),
        "subprocess raw capture probe"
    );
}

#[test]
#[ignore = "subprocess entry point"]
#[allow(
    clippy::disallowed_methods,
    reason = "install and restore the audit-only diagnostic handlers"
)]
#[allow(clippy::disallowed_macros, reason = "fixed probe text")]
fn secrets_audit_child() {
    let marker = env::var_os(CHILD_MARKER).expect("child marker is not configured");

    let panics = Arc::new(Mutex::new(Vec::new()));
    let panic_messages = Arc::clone(&panics);
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let message = info.payload_as_str().unwrap_or_default();
        panic_messages
            .lock()
            .expect("panic capture")
            .push(message.to_owned());
    }));

    // The default handler only sees messages while no writer is installed.
    let handler_logs = Arc::new(Mutex::new(Vec::new()));
    let handler_messages = Arc::clone(&handler_logs);
    glib::log_set_default_handler(move |domain, _, message| {
        handler_messages
            .lock()
            .expect("log capture")
            .push((domain.unwrap_or_default().to_owned(), message.to_owned()));
    });
    glib::g_message!("envy-audit", "envy audit handler probe");
    glib::log_unset_default_handler();

    // The writer takes over g_log, including structured messages. Forward to
    // GLib's default writer so the child's real stderr is captured as well.
    let writer_logs = Arc::new(Mutex::new(Vec::new()));
    let writer_records = Arc::clone(&writer_logs);
    glib::log_set_writer_func(move |level, fields| {
        let record = fields
            .iter()
            .map(|field| {
                let value = field
                    .value_bytes()
                    .map(String::from_utf8_lossy)
                    .unwrap_or_default();
                format!("{}={value}", field.key())
            })
            .collect::<Vec<_>>()
            .join(" ");
        writer_records
            .lock()
            .expect("structured log capture")
            .push(record);
        glib::log_writer_default(level, fields)
    });
    glib::g_message!("envy-audit", "envy audit writer probe");
    glib::log_structured!(
        "envy-audit",
        glib::LogLevel::Message,
        { "MESSAGE" => "envy audit structured probe"; }
    );

    let print_logs = Arc::new(Mutex::new(Vec::new()));
    let print_messages = Arc::clone(&print_logs);
    glib::set_print_handler(move |message| {
        print_messages
            .lock()
            .expect("print capture")
            .push(message.to_owned());
    });
    glib::g_print!("envy audit print probe");
    let printerr_logs = Arc::new(Mutex::new(Vec::new()));
    let printerr_messages = Arc::clone(&printerr_logs);
    glib::set_printerr_handler(move |message| {
        printerr_messages
            .lock()
            .expect("printerr capture")
            .push(message.to_owned());
    });
    glib::g_printerr!("envy audit printerr probe");

    let probe = panic::catch_unwind(|| panic!("envy audit panic probe"));
    let domain = panic::catch_unwind(domain_outputs);
    let storage = panic::catch_unwind(storage_outputs);
    let monitor = panic::catch_unwind(monitor_outputs);
    let untrusted = panic::catch_unwind(untrusted_resource_outputs);

    glib::unset_printerr_handler();
    glib::unset_print_handler();
    panic::set_hook(previous);

    let panics = panics.lock().expect("captured panics");
    for message in panics.iter() {
        clean(message, "child panic message");
    }
    assert!(probe.is_err(), "panic hook probe fired");
    assert!(
        panics.iter().any(|message| message == PANIC_PROBE),
        "panic hook probe"
    );

    let handler_logs = handler_logs.lock().expect("captured GLib logs");
    for (domain, message) in handler_logs.iter() {
        clean(domain, "GLib handler domain");
        clean(message, "GLib handler message");
    }
    assert!(
        handler_logs
            .iter()
            .any(|(_, message)| message == HANDLER_PROBE),
        "GLib handler probe"
    );

    let writer_logs = writer_logs.lock().expect("captured structured logs");
    for record in writer_logs.iter() {
        clean(record, "GLib writer fields");
    }
    assert!(
        writer_logs
            .iter()
            .any(|record| record.contains(WRITER_PROBE)),
        "GLib writer probe"
    );
    assert!(
        writer_logs
            .iter()
            .any(|record| record.contains(STRUCTURED_PROBE)),
        "GLib structured probe"
    );

    let print_logs = print_logs.lock().expect("captured print output");
    for message in print_logs.iter() {
        clean(message, "GLib print message");
    }
    assert!(
        print_logs.iter().any(|message| message == PRINT_PROBE),
        "GLib print probe"
    );

    let printerr_logs = printerr_logs.lock().expect("captured printerr output");
    for message in printerr_logs.iter() {
        clean(message, "GLib printerr message");
    }
    assert!(
        printerr_logs
            .iter()
            .any(|message| message == PRINTERR_PROBE),
        "GLib printerr probe"
    );

    assert!(domain.is_ok(), "domain audit operation panicked");
    assert!(storage.is_ok(), "storage audit operation panicked");
    assert!(monitor.is_ok(), "monitor audit operation panicked");
    assert!(untrusted.is_ok(), "untrusted resource audit panicked");

    fs::write(marker, []).expect("write completion marker");
}

#[test]
fn logging_dependencies_require_privacy_review() {
    assert!(
        !lockfile_declares_logging(include_str!("../Cargo.lock")),
        "Cargo.lock adds a logging crate; request a privacy review per D-36"
    );
    assert!(
        !manifest_declares_logging(include_str!("../Cargo.toml")),
        "Cargo.toml adds a logging crate or log feature; request a privacy review per D-36"
    );
}

fn is_logging_crate(name: &str) -> bool {
    name == "log"
        || name.starts_with("tracing")
        || name.starts_with("slog")
        || matches!(
            name,
            "env_logger" | "fern" | "log4rs" | "flexi_logger" | "simplelog"
        )
}

fn lockfile_declares_logging(lockfile: &str) -> bool {
    lockfile
        .lines()
        .map(str::trim)
        .filter_map(|line| line.strip_prefix("name = "))
        .any(|name| is_logging_crate(name.trim_matches('"')))
}

fn manifest_declares_logging(manifest: &str) -> bool {
    let mut in_dependencies = false;
    for line in manifest.lines().map(str::trim) {
        if let Some(header) = line
            .strip_prefix('[')
            .and_then(|line| line.strip_suffix(']'))
        {
            in_dependencies = header.ends_with("dependencies")
                || header.contains(".dependencies.")
                || header.starts_with("dependencies.");
            if let Some((_, name)) = header.rsplit_once("dependencies.")
                && is_logging_crate(name.trim_matches(['"', '\'']))
            {
                return true;
            }
            continue;
        }
        if !in_dependencies {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if is_logging_crate(key.strip_suffix(".workspace").unwrap_or(key))
            || (key == "package" && is_logging_crate(value.trim_matches('"')))
        {
            return true;
        }
        if let Some(package) = inline_field(value, "package")
            && is_logging_crate(package)
        {
            return true;
        }
        if features_include_logging(value) {
            return true;
        }
    }
    false
}

fn inline_field<'a>(value: &'a str, field: &str) -> Option<&'a str> {
    let (_, rest) = value.split_once(field)?;
    let (_, rest) = rest.split_once('=')?;
    rest.split('"').nth(1)
}

fn features_include_logging(value: &str) -> bool {
    value.split_once("features").is_some_and(|(_, rest)| {
        rest.split('"')
            .skip(1)
            .step_by(2)
            .any(|feature| matches!(feature, "log" | "log_macros"))
    })
}
