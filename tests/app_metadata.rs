//! Guards that packaged metadata and the application ID never drift apart.

use std::{fs, path::Path};

const APP_ID: &str = "io.github.oscar503sv.Envy";
const MIME_TYPE: &str = "application/x-dotenv";

fn read(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => panic!("cannot read {relative}"),
    }
}

fn desktop_value<'a>(entry: &'a str, key: &str) -> &'a str {
    let prefix = format!("{key}=");
    entry
        .lines()
        .find_map(|line| line.strip_prefix(&prefix))
        .map(str::trim)
        .unwrap_or_else(|| panic!("desktop entry has no {key} key"))
}

fn assert_contains(text: &str, needle: &str, file: &str) {
    assert!(text.contains(needle), "{file} lacks {needle}");
}

fn assert_icon_exists(relative: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    assert!(path.is_file(), "missing icon at {relative}");
}

#[test]
fn app_id_matches_every_metadata_file() {
    let application = read("src/application.rs");
    let declaration = application
        .split("const APP_ID: &str = \"")
        .nth(1)
        .unwrap_or_else(|| panic!("missing APP_ID declaration"));
    let application_id = declaration
        .split('"')
        .next()
        .unwrap_or_else(|| panic!("missing APP_ID value"));
    assert!(application_id == APP_ID);

    let desktop = read(&format!("data/{APP_ID}.desktop"));
    assert!(desktop_value(&desktop, "Name") == "Envy");
    assert!(desktop_value(&desktop, "Icon") == APP_ID);
    assert!(desktop_value(&desktop, "Exec") == "envy %U");
    assert!(desktop_value(&desktop, "Terminal") == "false");
    assert!(desktop_value(&desktop, "MimeType") == format!("{MIME_TYPE};"));
    assert!(!desktop.to_ascii_lowercase().contains("text/plain"));

    let metainfo = read(&format!("data/{APP_ID}.metainfo.xml"));
    assert_contains(&metainfo, &format!("<id>{APP_ID}</id>"), "metainfo");
    assert_contains(
        &metainfo,
        &format!("<launchable type=\"desktop-id\">{APP_ID}.desktop</launchable>"),
        "metainfo",
    );
    assert_contains(&metainfo, "<binary>envy</binary>", "metainfo");
    assert_contains(
        &metainfo,
        &format!("<mediatype>{MIME_TYPE}</mediatype>"),
        "metainfo",
    );

    let manifest = read("packaging/flatpak/io.github.oscar503sv.Envy.json");
    assert_contains(&manifest, &format!("\"app-id\": \"{APP_ID}\""), "manifest");
    assert_contains(
        &manifest,
        &format!("/app/share/applications/{APP_ID}.desktop"),
        "manifest",
    );
    assert_contains(
        &manifest,
        &format!("/app/share/metainfo/{APP_ID}.metainfo.xml"),
        "manifest",
    );
    assert_contains(
        &manifest,
        &format!("/app/share/mime/packages/{APP_ID}.xml"),
        "manifest",
    );
    assert_contains(
        &manifest,
        &format!("/app/share/icons/hicolor/scalable/apps/{APP_ID}.svg"),
        "manifest",
    );
    assert_contains(
        &manifest,
        &format!("/app/share/icons/hicolor/symbolic/apps/{APP_ID}-symbolic.svg"),
        "manifest",
    );

    assert_icon_exists(&format!("data/icons/hicolor/scalable/apps/{APP_ID}.svg"));
    assert_icon_exists(&format!(
        "data/icons/hicolor/symbolic/apps/{APP_ID}-symbolic.svg"
    ));
}

#[test]
fn mime_globs_match_the_agreed_patterns() {
    let mime = read(&format!("data/{APP_ID}.mime.xml"));
    assert_contains(
        &mime,
        &format!("<mime-type type=\"{MIME_TYPE}\">"),
        "mime package",
    );
    assert_contains(&mime, "<sub-class-of type=\"text/plain\"/>", "mime package");

    let mut globs: Vec<&str> = mime
        .lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("<glob pattern=\"")?;
            rest.split('"').next()
        })
        .collect();
    globs.sort_unstable();
    let mut expected = [".env", ".env.*", "*.env"];
    expected.sort_unstable();
    assert!(globs == expected);
}

#[test]
fn version_matches_metainfo_and_changelog() {
    let version = env!("CARGO_PKG_VERSION");

    let metainfo = read("data/io.github.oscar503sv.Envy.metainfo.xml");
    let newest_release = metainfo
        .split("<release version=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_else(|| panic!("metainfo has no release entry"));
    assert!(
        newest_release == version,
        "the newest metainfo release is {newest_release}, Cargo.toml says {version}"
    );

    let changelog = read("CHANGELOG.md");
    let newest_entry = changelog
        .lines()
        .filter_map(|line| line.strip_prefix("## ["))
        .filter_map(|rest| rest.split(']').next())
        .find(|entry| *entry != "Unreleased")
        .unwrap_or_else(|| panic!("CHANGELOG.md has no version entry"));
    assert!(
        newest_entry == version,
        "the newest CHANGELOG.md entry is {newest_entry}, Cargo.toml says {version}"
    );
}

#[test]
fn flatpak_keeps_translations_inside_the_app() {
    // `flatpak build-bundle` exports only the app, so translations split into a
    // `.Locale` extension would be missing from the release bundle (D-006).
    let manifest = read("packaging/flatpak/io.github.oscar503sv.Envy.json");
    assert_contains(
        &manifest,
        "\"separate-locales\": false",
        "packaging/flatpak/io.github.oscar503sv.Envy.json",
    );
}
