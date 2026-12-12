//! Real filesystem checks for loading `.env.example` (ENV-T065).
//!
//! Failure messages carry only the assertion, never file names, paths or
//! contents (PRD §8.2). The fixture directory is never touched.

#![allow(
    clippy::expect_used,
    reason = "integration tests may panic with content-free context"
)]

use std::{
    fs,
    io::Write,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
};

use envy::{
    infrastructure::gio_storage::{GioStorage, MAX_FILE_SIZE},
    services::{
        example_comparison::{ExampleError, load_example_keys},
        storage::ResourceRef,
    },
};
use gio::prelude::FileExt;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "envy-example-comparison-{}-{id}",
            std::process::id()
        ));
        fs::create_dir(&root).expect("create test directory");
        Self(root)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn resource(path: &Path) -> ResourceRef {
    ResourceRef::from_uri(gio::File::for_path(path).uri())
}

fn load(path: &Path) -> Result<envy::domain::compare::ReferenceKeys, ExampleError> {
    let storage = GioStorage;
    load_example_keys(&storage, &resource(path))
}

#[test]
fn a_missing_example_is_reported_as_missing() {
    let temp = TempDir::new();
    assert!(load(&temp.path().join(".env.example")) == Err(ExampleError::Missing));
}

#[test]
fn a_symlink_example_is_never_followed() {
    let temp = TempDir::new();
    let target = temp.path().join("target.env");
    assert!(fs::write(&target, b"A=1\n").is_ok());
    let link = temp.path().join(".env.example");
    assert!(symlink(&target, &link).is_ok());
    assert!(load(&link) == Err(ExampleError::Symlink));
}

#[test]
fn a_directory_named_like_the_example_is_not_a_regular_file() {
    let temp = TempDir::new();
    let directory = temp.path().join(".env.example");
    assert!(fs::create_dir(&directory).is_ok());
    assert!(load(&directory) == Err(ExampleError::NotRegularFile));
}

#[test]
fn an_oversized_example_is_rejected_before_reading() {
    let temp = TempDir::new();
    let path = temp.path().join(".env.example");
    let file = fs::File::create(&path).expect("create sparse file");
    assert!(file.set_len(MAX_FILE_SIZE + 1).is_ok());
    assert!(load(&path) == Err(ExampleError::TooLarge));
}

#[test]
fn an_unreadable_example_is_reported_without_paths() {
    let temp = TempDir::new();
    let path = temp.path().join(".env.example");
    assert!(fs::write(&path, b"A=1\n").is_ok());
    assert!(fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).is_ok());
    let result = load(&path);
    assert!(fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).is_ok());
    assert!(result == Err(ExampleError::PermissionDenied));
    let message = result.expect_err("permission error").to_string();
    let folder = temp.path().to_string_lossy();
    assert!(!message.contains(folder.as_ref()));
}

#[test]
fn invalid_utf8_is_reported_as_unavailable() {
    let temp = TempDir::new();
    let path = temp.path().join(".env.example");
    let mut file = fs::File::create(&path).expect("create example");
    assert!(file.write_all(b"KEY=\xff\n").is_ok());
    assert!(load(&path) == Err(ExampleError::InvalidUtf8));
}

#[test]
fn a_readable_example_yields_only_its_keys() {
    let temp = TempDir::new();
    let path = temp.path().join(".env.example");
    assert!(fs::write(&path, b"B=one\nA=two\nB=three\n").is_ok());
    let keys = load(&path).expect("example loads");
    let names: Vec<&str> = keys.keys().map(|key| key.expose().as_str()).collect();
    assert!(names == ["B", "A"]);
    assert!(keys.occurrence_count("B") == Some(2));
    assert!(!format!("{keys:?}").contains("one"));
}

#[test]
fn edge_case_examples_contribute_only_ascii_assignment_keys() {
    let temp = TempDir::new();
    let path = temp.path().join(".env.example");
    // BOM, export prefix, CRLF, comments, blanks, invalid lines, a multi-line
    // quoted value and non-ASCII/bidi key attempts all reduce to ASCII keys.
    let source = "\u{feff}export PREFIXED=one\r\n# comment KEY=two\r\nPLAIN=two\r\n\r\nnot an assignment\r\nMULTI=\"one\ntwo\"\r\nUNICODE_Ñ=x\r\nA\u{202E}B=x\r\n";
    assert!(fs::write(&path, source.as_bytes()).is_ok());
    let keys = load(&path).expect("example loads");
    let names: Vec<&str> = keys.keys().map(|key| key.expose().as_str()).collect();
    assert!(names == ["PREFIXED", "PLAIN", "MULTI"]);
    assert!(keys.len() == 3 && !keys.is_empty());
    assert!(!format!("{keys:?} {keys:#?}").contains("one"));
    assert!(!format!("{keys:?}").contains("two"));
}

#[test]
fn duplicate_keys_count_across_export_and_plain_forms() {
    let temp = TempDir::new();
    let path = temp.path().join(".env.example");
    assert!(fs::write(&path, b"DUP=one\nexport DUP=two\nOTHER=three\n").is_ok());
    let keys = load(&path).expect("example loads");
    let names: Vec<&str> = keys.keys().map(|key| key.expose().as_str()).collect();
    assert!(names == ["DUP", "OTHER"]);
    assert!(keys.occurrence_count("DUP") == Some(2));
    assert!(keys.occurrence_count("OTHER") == Some(1));
    assert!(keys.occurrence_count("ABSENT").is_none());
}

#[test]
fn an_empty_example_is_an_empty_key_set() {
    let temp = TempDir::new();
    let path = temp.path().join(".env.example");
    assert!(fs::write(&path, b"").is_ok());
    let keys = load(&path).expect("empty example loads");
    assert!(keys.is_empty());
}

#[test]
fn a_special_file_named_like_the_example_is_not_read() {
    let temp = TempDir::new();
    let path = temp.path().join(".env.example");
    let _socket = std::os::unix::net::UnixListener::bind(&path).expect("bind socket");
    assert!(load(&path) == Err(ExampleError::NotRegularFile));
}
