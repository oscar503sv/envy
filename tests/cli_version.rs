use std::{
    io::Read,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

// A regression that lets the application start would block on the missing
// display or bus instead of failing, so every run is bounded.
const TIMEOUT: Duration = Duration::from_secs(10);

struct Output {
    is_success: bool,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn run_headless(args: &[&str]) -> Output {
    let child = Command::new(env!("CARGO_BIN_EXE_envy"))
        .args(args)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
        .env("LC_ALL", "C.UTF-8")
        .env_remove("LANGUAGE")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let Ok(mut child) = child else {
        panic!("could not run Envy");
    };
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < TIMEOUT => thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("Envy did not exit in time");
            }
        }
    };
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    if let Some(mut pipe) = child.stdout.take() {
        assert!(pipe.read_to_end(&mut stdout).is_ok());
    }
    if let Some(mut pipe) = child.stderr.take() {
        assert!(pipe.read_to_end(&mut stderr).is_ok());
    }
    Output {
        is_success: status.success(),
        stdout,
        stderr,
    }
}

fn assert_prints_version(args: &[&str]) {
    let output = run_headless(args);
    let expected = format!("Envy {}\n", env!("CARGO_PKG_VERSION"));
    assert!(output.is_success);
    assert!(output.stdout == expected.as_bytes());
    assert!(output.stderr.is_empty());
}

#[test]
fn version_exits_without_display_or_session_bus() {
    assert_prints_version(&["--version"]);
}

#[test]
fn version_wins_over_file_arguments() {
    assert_prints_version(&["--version", "ENVY_TEST_SENTINEL_9F2C.env"]);
}

#[test]
fn help_lists_version_option() {
    let output = run_headless(&["--help"]);
    assert!(output.is_success);
    assert!(String::from_utf8_lossy(&output.stdout).contains("--version"));
}
