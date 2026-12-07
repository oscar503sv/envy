//! Non-GTK timing probe for the ENV-T074 performance baseline.
//!
//! Every measurement goes through the same public APIs the application uses:
//! `parse` plus `DocumentSession` over `GioStorage` for opening, a real save
//! for writing, and `EditHistory` through the session for edits and history.
//! The output is a table of durations and sizes. It never includes keys,
//! values, file contents or paths; the save scratch files live under the input
//! directory (the caller is expected to point it at a `$HOME/.cache` folder).

use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
    time::{Duration, Instant},
};

use gio::prelude::FileExt;

use envy::{
    domain::{
        document::{EnvDocument, NodeId, NodeKind},
        edit::ConversionPolicy,
        history::EditRequest,
        parser::parse,
        redact::Redacted,
    },
    infrastructure::gio_storage::GioStorage,
    services::{
        document_service::{DocumentSession, SessionError},
        storage::{DocumentStorage, ResourceRef},
    },
};

const DEFAULT_RUNS: usize = 10;
const DEFAULT_EDITS: [usize; 3] = [1, 100, 1000];

struct Config {
    runs: usize,
    edit_counts: Vec<usize>,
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
fn main() -> ExitCode {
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
                "Usage: cargo run --release --locked --example perf_baseline -- \
                 [--runs N] [--edits 1,100,1000] <file> [<file>...]"
            )?;
            return Ok(2);
        }
        Err(message) => {
            writeln!(output, "error: {message}")?;
            return Ok(2);
        }
    };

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
    let mut edit_counts = DEFAULT_EDITS.to_vec();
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
        } else if text == "--edits" {
            let value = arguments.next().ok_or("--edits needs a value")?;
            edit_counts = value
                .to_string_lossy()
                .split(',')
                .map(|item| item.parse::<usize>())
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| "--edits expects a comma-separated list".to_owned())?;
            if edit_counts.contains(&0) {
                return Err("--edits values must be positive".to_owned());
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
        edit_counts,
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
    let (node_count, assignment_count) = match parse(bytes.clone()) {
        Ok(document) => count_nodes(&document),
        Err(_) => return Err(io::Error::new(io::ErrorKind::InvalidData, "unparsable")),
    };
    writeln!(
        output,
        "{label}: bytes={} nodes={node_count} assignments={assignment_count}",
        bytes.len()
    )?;

    let parse_series = time_runs(config.runs, || {
        let input = bytes.clone();
        let start = Instant::now();
        let succeeded = parse(input).is_ok();
        (start.elapsed(), succeeded)
    });
    let resource = ResourceRef::from_uri(file_uri(path)?);
    let open_series = time_runs(config.runs, || {
        let storage: Arc<dyn DocumentStorage> = Arc::new(GioStorage);
        let start = Instant::now();
        let succeeded = DocumentSession::open(storage, resource.clone()).is_ok();
        (start.elapsed(), succeeded)
    });

    let document = match parse(bytes.clone()) {
        Ok(document) => document,
        Err(_) => return Err(io::Error::new(io::ErrorKind::InvalidData, "unparsable")),
    };
    let serialize_series = time_runs(config.runs, || {
        let start = Instant::now();
        let serialized = document.serialize();
        (
            start.elapsed(),
            !serialized.is_empty() || document.source().is_empty(),
        )
    });

    let query = default_query(&document);
    let search_series = time_runs(config.runs, || {
        let start = Instant::now();
        let matches = search_keys(&document, &query);
        (start.elapsed(), matches <= document.nodes().len())
    });

    let save_series = measure_save(config, &bytes, scratch)?;

    table_row(output, "parse", &parse_series)?;
    table_row(output, "session_open", &open_series)?;
    table_row(output, "serialize", &serialize_series)?;
    table_row(output, "key_search", &search_series)?;
    table_row(output, "save", &save_series)?;

    writeln!(output)?;
    for count in &config.edit_counts {
        let history = measure_history(&bytes, scratch, *count)?;
        writeln!(
            output,
            "{label} history edits={count}: apply_ms={:.3} undo_ms={:.3} redo_ms={:.3} apply_us_per_edit={:.1}",
            millis(history.apply),
            millis(history.undo),
            millis(history.redo),
            micros(history.apply) / *count as f64
        )?;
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

/// Collects `runs` samples of `operation` after one warm-up sample.
fn time_runs(runs: usize, mut operation: impl FnMut() -> (Duration, bool)) -> Series {
    let mut series = Series::default();
    let (_warm_up, _) = operation();
    for _ in 0..runs {
        let (duration, succeeded) = operation();
        if !succeeded {
            break;
        }
        series.record(duration);
    }
    series
}

fn file_uri(path: &Path) -> io::Result<String> {
    let canonical = fs::canonicalize(path)?;
    let text = canonical
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "path is not valid Unicode"))?;
    Ok(gio::File::for_path(text).uri().to_string())
}

/// First three ASCII characters of the first assignment key. This keeps the
/// probe independent of hardcoded synthetic keys without revealing the key.
fn default_query(document: &EnvDocument) -> String {
    for node in document.nodes() {
        if let NodeKind::Assignment(syntax) = node.kind() {
            return syntax.key.expose().chars().take(3).collect();
        }
    }
    String::new()
}

fn search_keys(document: &EnvDocument, query: &str) -> usize {
    let needle = query.as_bytes();
    if needle.is_empty() {
        return 0;
    }
    let mut matches = 0;
    for node in document.nodes() {
        if let NodeKind::Assignment(syntax) = node.kind()
            && contains_ignore_ascii_case(syntax.key.expose().as_bytes(), needle)
        {
            matches += 1;
        }
    }
    matches
}

fn contains_ignore_ascii_case(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window.eq_ignore_ascii_case(needle))
}

fn measure_save(config: &Config, bytes: &[u8], scratch: &Path) -> io::Result<Series> {
    let copy = scratch.join("save-case.env");
    fs::write(&copy, bytes)?;
    let resource = ResourceRef::from_uri(file_uri(&copy)?);
    let storage: Arc<dyn DocumentStorage> = Arc::new(GioStorage);
    let mut session = DocumentSession::open(storage, resource)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "open failed"))?;
    let node = first_assignment(&session)?;
    let mut series = Series::default();

    // Warm up the save path once, outside the reported samples.
    apply_value(&mut session, node, "perf-warmup")?;
    session.save().map_err(save_error)?;

    let mut use_first = true;
    for _ in 0..config.runs {
        let value = if use_first { "perf-a" } else { "perf-b" };
        use_first = !use_first;
        apply_value(&mut session, node, value)?;
        let start = Instant::now();
        let result = session.save();
        let elapsed = start.elapsed();
        if result.is_err() {
            break;
        }
        series.record(elapsed);
    }
    Ok(series)
}

struct HistoryTimings {
    apply: Duration,
    undo: Duration,
    redo: Duration,
}

fn measure_history(bytes: &[u8], scratch: &Path, count: usize) -> io::Result<HistoryTimings> {
    let copy = scratch.join("history-case.env");
    fs::write(&copy, bytes)?;
    let resource = ResourceRef::from_uri(file_uri(&copy)?);
    let storage: Arc<dyn DocumentStorage> = Arc::new(GioStorage);
    let mut session = DocumentSession::open(storage, resource)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "open failed"))?;
    let node = first_assignment(&session)?;

    let mut use_first = true;
    let apply_start = Instant::now();
    for _ in 0..count {
        let value = if use_first { "perf-a" } else { "perf-b" };
        use_first = !use_first;
        apply_value(&mut session, node, value)?;
    }
    let apply = apply_start.elapsed();

    let undo_start = Instant::now();
    for _ in 0..count {
        if !session.undo().map_err(edit_error)? {
            break;
        }
    }
    let undo = undo_start.elapsed();

    let redo_start = Instant::now();
    for _ in 0..count {
        if !session.redo().map_err(edit_error)? {
            break;
        }
    }
    let redo = redo_start.elapsed();

    Ok(HistoryTimings { apply, undo, redo })
}

fn first_assignment(session: &DocumentSession) -> io::Result<NodeId> {
    let document = session
        .document()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no document"))?;
    let node = document
        .nodes()
        .iter()
        .find(|node| !node.is_removed() && matches!(node.kind(), NodeKind::Assignment(_)))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no assignment"))?;
    Ok(node.id())
}

fn apply_value(session: &mut DocumentSession, node: NodeId, value: &str) -> io::Result<()> {
    session
        .apply(EditRequest::SetValue {
            node_id: node,
            value: Redacted::new(value),
            policy: ConversionPolicy::Reject,
        })
        .map_err(edit_error)?;
    Ok(())
}

fn edit_error(_: SessionError) -> io::Error {
    io::Error::other("edit failed")
}

fn save_error(_: SessionError) -> io::Error {
    io::Error::other("save failed")
}

fn scratch_directory(input: &Path) -> PathBuf {
    input
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("perf-baseline-scratch")
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1_000.0
}

fn micros(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1_000_000.0
}

fn table_row(output: &mut impl Write, name: &str, series: &Series) -> io::Result<()> {
    writeln!(
        output,
        "  {name:<14} median_ms={:<8.3} p95_ms={:<8.3} samples={}",
        millis(series.median()),
        millis(series.p95()),
        series.samples.len()
    )
}
