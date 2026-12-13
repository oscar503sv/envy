#![cfg(target_os = "linux")]

#[allow(
    dead_code,
    reason = "this test uses the constructor with an explicit cache base"
)]
#[path = "common/project_temp_dir.rs"]
mod project_temp_dir;

use std::{
    env, fs,
    os::unix::{ffi::OsStrExt, fs::PermissionsExt},
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};

use project_temp_dir::TempDir;

const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";

struct RunningApp(Child);

impl Drop for RunningApp {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "requires a graphical display (run under xvfb-run in CI)"]
fn opens_read_only_file_without_an_accessibility_context() {
    assert!(
        ["DISPLAY", "WAYLAND_DISPLAY"]
            .iter()
            .any(|name| env::var_os(name).is_some_and(|display| !display.is_empty())),
        "GTK smoke test requires DISPLAY or WAYLAND_DISPLAY"
    );

    let Some(home) = env::var_os("HOME") else {
        panic!("GTK smoke test requires HOME");
    };
    let cache = PathBuf::from(home).join(".cache");
    assert!(fs::create_dir_all(&cache).is_ok());
    let temp = TempDir::in_base(&cache);
    let file = temp.path(".env");
    assert!(fs::write(&file, format!("FEATURE={SENTINEL}\n")).is_ok());
    assert!(fs::set_permissions(&file, fs::Permissions::from_mode(0o400)).is_ok());

    let log = temp.path("stderr");
    let Ok(stderr) = fs::File::create(&log) else {
        panic!("cannot capture GTK smoke test output");
    };
    let Ok(child) = Command::new(env!("CARGO_BIN_EXE_envy"))
        .arg(&file)
        .env("GTK_A11Y", "none")
        // An explicit, invalid address prevents discovery or autolaunch of the user's bus.
        .env("DBUS_SESSION_BUS_ADDRESS", "envy-test-disabled:")
        .env("XDG_CONFIG_HOME", temp.path("config"))
        .env("XDG_DATA_HOME", temp.path("data"))
        .env("XDG_STATE_HOME", temp.path("state"))
        .env("XDG_CACHE_HOME", temp.path("cache"))
        .env("GSETTINGS_BACKEND", "memory")
        .stdout(Stdio::null())
        .stderr(stderr)
        .spawn()
    else {
        panic!("cannot start Envy for the GTK smoke test");
    };
    let mut app = RunningApp(child);
    thread::sleep(Duration::from_secs(3));
    let is_running = matches!(app.0.try_wait(), Ok(None));
    drop(app);

    let Ok(output) = fs::read(log) else {
        panic!("cannot read GTK smoke test output");
    };
    let path = file.as_os_str().as_bytes();
    assert!(!output.windows(path.len()).any(|bytes| bytes == path));
    assert!(
        !output
            .windows(SENTINEL.len())
            .any(|bytes| bytes == SENTINEL.as_bytes())
    );
    assert!(is_running, "Envy exited during the GTK smoke test");
}
