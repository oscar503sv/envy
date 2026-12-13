//! GTK timing probe for the ENV-T074 performance baseline.
//!
//! This example compiles the real presentation modules from `src/ui/` into its
//! own crate, so it exercises the actual `EditorView`, row model, filter model
//! and `filtered_position` path without touching production code. The stub
//! window under `examples/ui/` only satisfies the type references; no
//! measurement runs through it.
//!
//! Output is a table of durations and counts. It never prints keys, values,
//! file contents or paths.

use std::{
    cell::RefCell,
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use envy::{
    domain::document::{EnvDocument, NodeKind},
    infrastructure::gio_storage::GioStorage,
    services::{
        document_service::DocumentSession,
        storage::{DocumentStorage, ResourceRef},
    },
};
use gio::prelude::FileExt;
use gtk::gio;

#[cfg(test)]
#[allow(
    dead_code,
    reason = "only the shared sentinel is needed in the example"
)]
#[path = "../src/test_support.rs"]
mod test_support;

#[path = "../src/i18n.rs"]
mod i18n;

#[allow(
    dead_code,
    reason = "the probe compiles the real UI modules but only calls a few of them"
)]
mod ui {
    #[path = "../../src/ui/add_variable.rs"]
    pub(crate) mod add_variable;
    #[path = "../../src/ui/assignment_row.rs"]
    pub(crate) mod assignment_row;
    #[path = "../../src/ui/copy.rs"]
    pub(crate) mod copy;
    #[path = "../../src/ui/delete_variable.rs"]
    pub(crate) mod delete_variable;
    #[path = "../../src/ui/document_status.rs"]
    pub(crate) mod document_status;
    #[path = "../../src/ui/editor.rs"]
    pub(crate) mod editor;
    #[path = "perf_ui_harness.rs"]
    pub(crate) mod harness;
    #[path = "../../src/ui/key_search.rs"]
    pub(crate) mod key_search;
    #[path = "../../src/ui/multiline_row.rs"]
    pub(crate) mod multiline_row;
    #[path = "../../src/ui/value_edit.rs"]
    pub(crate) mod value_edit;
    #[path = "perf_ui_window_stub.rs"]
    pub(crate) mod window;
}

const DEFAULT_RUNS: usize = 10;
const DEFAULT_KEYSTROKES: usize = 8;

struct Config {
    runs: usize,
    keystrokes: usize,
    files: Vec<PathBuf>,
}

#[derive(Default)]
struct Series {
    samples: Vec<Duration>,
}

impl Series {
    fn record(&mut self, duration: Duration) {
        self.samples.push(duration);
    }

    fn median(&self) -> Duration {
        let mut sorted = self.samples.clone();
        sorted.sort();
        let Some(middle) = sorted.len().checked_div(2) else {
            return Duration::ZERO;
        };
        if sorted.len().is_multiple_of(2) {
            let lower = sorted
                .get(middle.saturating_sub(1))
                .copied()
                .unwrap_or_default();
            let upper = sorted.get(middle).copied().unwrap_or_default();
            lower + (upper.saturating_sub(lower)) / 2
        } else {
            sorted.get(middle).copied().unwrap_or_default()
        }
    }

    fn p95(&self) -> Duration {
        let mut sorted = self.samples.clone();
        sorted.sort();
        let rank = sorted.len().saturating_mul(95).div_ceil(100);
        sorted
            .get(rank.saturating_sub(1))
            .copied()
            .unwrap_or_default()
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "the example reports the timings the user requested"
)]
#[allow(
    unsafe_code,
    reason = "initializes the locale before GTK or other threads"
)]
fn main() -> ExitCode {
    // SAFETY: No GTK initialization or threads have been started.
    unsafe { i18n::init() };
    let stdout = io::stdout();
    let mut output = stdout.lock();
    let status = run(&mut output)
        .and_then(|status| {
            output.flush()?;
            Ok(status)
        })
        .unwrap_or(2);
    ExitCode::from(status)
}

fn run(output: &mut impl Write) -> io::Result<u8> {
    let config = match parse_config() {
        Ok(Some(config)) => config,
        Ok(None) => {
            writeln!(
                output,
                "Usage: GDK_BACKEND=x11 cargo run --release --locked --example perf_ui -- \
                 [--runs N] [--keystrokes N] <file> [<file>...]"
            )?;
            return Ok(2);
        }
        Err(message) => {
            writeln!(output, "error: {message}")?;
            return Ok(2);
        }
    };

    if adw::init().is_err() {
        writeln!(output, "error: GTK could not initialize")?;
        return Ok(2);
    }
    if gio::resources_register_include!("envy.gresource").is_err() {
        writeln!(output, "error: resources could not be registered")?;
        return Ok(2);
    }

    let scratch = match config.files.first() {
        Some(first) => scratch_directory(first),
        None => return Ok(2),
    };
    fs::create_dir_all(&scratch)?;
    for (index, path) in config.files.iter().enumerate() {
        let label = format!("case_{}", index.saturating_add(1));
        if let Err(error) = measure_file(output, &config, &label, path, &scratch) {
            writeln!(
                output,
                "error: case {} failed ({:?})",
                index + 1,
                error.kind()
            )?;
            let _ = fs::remove_dir_all(&scratch);
            return Ok(2);
        }
    }
    let _ = fs::remove_dir_all(&scratch);
    Ok(0)
}

fn parse_config() -> Result<Option<Config>, String> {
    let mut runs = DEFAULT_RUNS;
    let mut keystrokes = DEFAULT_KEYSTROKES;
    let mut files = Vec::new();
    let mut arguments = env::args_os().skip(1);
    while let Some(argument) = arguments.next() {
        let text = argument.to_string_lossy();
        if text == "--runs" {
            let value = arguments.next().ok_or("--runs needs a value")?;
            runs = value
                .to_string_lossy()
                .parse()
                .map_err(|_| "--runs expects a positive integer".to_owned())?;
            if runs == 0 {
                return Err("--runs must be positive".to_owned());
            }
        } else if text == "--keystrokes" {
            let value = arguments.next().ok_or("--keystrokes needs a value")?;
            keystrokes = value
                .to_string_lossy()
                .parse()
                .map_err(|_| "--keystrokes expects a positive integer".to_owned())?;
            if keystrokes == 0 {
                return Err("--keystrokes must be positive".to_owned());
            }
        } else if text.starts_with("--") {
            return Err(format!("unknown option {text}"));
        } else {
            files.push(PathBuf::from(argument));
        }
    }
    if files.is_empty() {
        return Ok(None);
    }
    Ok(Some(Config {
        runs,
        keystrokes,
        files,
    }))
}

fn measure_file(
    output: &mut impl Write,
    config: &Config,
    label: &str,
    path: &Path,
    scratch: &Path,
) -> io::Result<()> {
    let bytes = fs::read(path)?;
    let copy = scratch.join("ui-case.env");
    fs::write(&copy, &bytes)?;

    let resource = ResourceRef::from_uri(file_uri(&copy)?);
    let storage: Arc<dyn DocumentStorage> = Arc::new(GioStorage);
    let session = Rc::new(RefCell::new(
        DocumentSession::open(storage, resource)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "open failed"))?,
    ));
    let (node_count, assignment_count) = {
        let session = session.borrow();
        let document = session
            .document()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no document"))?;
        count_nodes(document)
    };
    writeln!(
        output,
        "{label}: bytes={} nodes={node_count} assignments={assignment_count}",
        bytes.len()
    )?;

    let mut populate = Series::default();
    let mut populated = None;
    for _ in 0..config.runs {
        let view = ui::harness::populate(Rc::clone(&session));
        populate.record(view.duration());
        populated = Some(view);
    }
    let Some(populated) = populated else {
        return Ok(());
    };
    table_row(output, "populate_rows", &populate)?;

    let mut keystrokes = Series::default();
    for duration in ui::harness::keystrokes(&populated, &session, config.keystrokes) {
        keystrokes.record(duration);
    }
    table_row(output, "search_keystroke", &keystrokes)?;

    let mut filter_only = Series::default();
    for duration in
        ui::harness::keystrokes_without_selection(&populated, &session, config.keystrokes)
    {
        filter_only.record(duration);
    }
    table_row(output, "search_filter_only", &filter_only)?;

    let mut modified = bytes.clone();
    modified.extend_from_slice(b"# perf reload\n");
    fs::write(&copy, &modified)?;
    ui::harness::clear_search(&populated);
    match ui::harness::reload(&populated, &session) {
        Some(timings) => {
            let mut observe = Series::default();
            observe.record(timings.observe);
            let mut install = Series::default();
            install.record(timings.install);
            let mut render = Series::default();
            render.record(timings.ui);
            table_row(output, "reload_observe", &observe)?;
            table_row(output, "reload_install", &install)?;
            table_row(output, "reload_ui", &render)?;
        }
        None => writeln!(output, "  reload          unavailable")?,
    }

    writeln!(output)?;
    Ok(())
}

fn count_nodes(document: &EnvDocument) -> (usize, usize) {
    let mut nodes = 0;
    let mut assignments = 0;
    for node in document.nodes() {
        if node.is_removed() {
            continue;
        }
        nodes += 1;
        if matches!(node.kind(), NodeKind::Assignment(_)) {
            assignments += 1;
        }
    }
    (nodes, assignments)
}

fn file_uri(path: &Path) -> io::Result<String> {
    let canonical = fs::canonicalize(path)?;
    let text = canonical
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "path is not valid Unicode"))?;
    Ok(gio::File::for_path(text).uri().to_string())
}

fn scratch_directory(input: &Path) -> PathBuf {
    input
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("perf-ui-scratch")
}

fn table_row(output: &mut impl Write, name: &str, series: &Series) -> io::Result<()> {
    writeln!(
        output,
        "  {name:<16} median_ms={:<8.3} p95_ms={:<8.3} samples={}",
        millis(series.median()),
        millis(series.p95()),
        series.samples.len()
    )
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1_000.0
}
