#![allow(
    clippy::expect_used,
    reason = "localization inputs report fixed failure messages"
)]
#![allow(
    clippy::indexing_slicing,
    reason = "token range boundaries come from enumeration"
)]

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

const VISIBLE_RUST_CALLS: &[(&str, usize)] = &[
    ("set_title", 0),
    ("set_subtitle", 0),
    ("set_label", 0),
    ("set_text", 0),
    ("set_tooltip_text", 0),
    ("set_tooltip_markup", 0),
    ("set_placeholder_text", 0),
    ("set_description", 0),
    ("set_name", 0),
    ("set_button_label", 0),
    ("set_heading", 0),
    ("set_body", 0),
    ("set_option_context_summary", 0),
    ("set_option_context_parameter_string", 0),
    ("set_option_context_description", 0),
    ("title", 0),
    ("subtitle", 0),
    ("label", 0),
    ("description", 0),
    ("tooltip_text", 0),
    ("placeholder_text", 0),
    ("heading", 0),
    ("body", 0),
    ("button_label", 0),
    ("with_label", 0),
    ("with_mnemonic", 0),
    ("Label::new", 0),
    ("field_label", 0),
    ("feedback", 2),
    ("Toast::new", 0),
    ("MenuItem::new", 0),
    ("NavigationPage::new", 1),
    ("AlertDialog::new", 0),
    ("AlertDialog::new", 1),
    ("Property::Label", 0),
    ("Property::Description", 0),
    ("add_response", 1),
    ("toast", 0),
    ("edit_toast", 0),
    ("copy_toast", 0),
    ("announce_status", 0),
    ("println", 0),
    ("eprintln", 0),
];

// These identify resources or wire up the UI. Their values are never displayed as text.
const INTERNAL_UI_PROPERTIES: &[&str] = &[
    "action",
    "action-name",
    "action-target",
    "icon-name",
    "menu-model",
    "name",
    "id",
];
const VISIBLE_UI_PROPERTIES: &[&str] = &[
    "label",
    "title",
    "subtitle",
    "text",
    "tooltip-text",
    "tooltip-markup",
    "placeholder-text",
    "description",
    "accessible-label",
    "accessible-description",
    "heading",
    "body",
    "button-label",
];

fn files_in(directory: &Path, extension: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory).expect("read source directory") {
        let path = entry.expect("read source entry").path();
        if path.is_dir() {
            files.extend(files_in(&path, extension));
        } else if path.extension().is_some_and(|value| value == extension) {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(Path::new(ROOT).join(path)).expect("read localization input")
}

fn is_test_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name.ends_with("_test.rs")
                || matches!(
                    name,
                    "tests.rs" | "test_support.rs" | "a11y_test_support.rs"
                )
        })
}

// Only tokenize what the guard needs. Keeping comments and complete quoted strings
// out of the token stream prevents accidental matches inside examples or copy.
fn tokens(mut source: &str) -> Vec<&str> {
    let mut result = Vec::new();
    while !source.is_empty() {
        source = source.trim_start();
        if source.is_empty() {
            break;
        }
        if let Some(comment) = source.strip_prefix("//") {
            source = comment.split_once('\n').map_or("", |(_, rest)| rest);
        } else if let Some(comment) = source.strip_prefix("/*") {
            source = comment.split_once("*/").map_or("", |(_, rest)| rest);
        } else {
            let ch = source.chars().next().expect("nonempty token");
            let end = if ch == '"' {
                let mut escaped = false;
                source
                    .char_indices()
                    .skip(1)
                    .find_map(|(offset, ch)| {
                        if escaped {
                            escaped = false;
                        } else if ch == '\\' {
                            escaped = true;
                        } else if ch == '"' {
                            return Some(offset + 1);
                        }
                        None
                    })
                    .unwrap_or(source.len())
            } else if source.starts_with("'\"'") {
                // A quote character literal should not begin a string token.
                3
            } else if ch.is_ascii_alphanumeric() || ch == '_' {
                source
                    .find(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
                    .unwrap_or(source.len())
            } else if source.starts_with("::") {
                2
            } else {
                ch.len_utf8()
            };
            let (token, tail) = source.split_at(end);
            result.push(token);
            source = tail;
        }
    }
    result
}

fn unquote(token: &str) -> Option<String> {
    let mut chars = token.strip_prefix('"')?.strip_suffix('"')?.chars();
    let mut text = String::new();
    while let Some(ch) = chars.next() {
        text.push(if ch == '\\' {
            match chars.next()? {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                '\\' => '\\',
                '"' => '"',
                other => panic!("unsupported escape in gettext input: {other}"),
            }
        } else {
            ch
        });
    }
    Some(text)
}

fn arguments<'a>(tokens: &'a [&'a str]) -> Vec<&'a [&'a str]> {
    let mut arguments = Vec::new();
    let mut start = 0;
    let mut depth = 0;
    for (i, token) in tokens.iter().enumerate() {
        match *token {
            ")" if depth == 0 => {
                arguments.push(&tokens[start..i]);
                break;
            }
            "," if depth == 0 => {
                arguments.push(&tokens[start..i]);
                start = i + 1;
            }
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth -= 1,
            _ => {}
        }
    }
    arguments
}

fn rust_messages(source: &str, path: &Path, messages: &mut BTreeSet<String>) {
    // Inline test modules are at the end of the source files.
    let source = source
        .split_once("\n#[cfg(test)]\nmod tests {")
        .map_or(source, |(code, _)| code);
    let tokens = tokens(source);
    for (i, token) in tokens.iter().enumerate() {
        let next = &tokens[i + 1..];
        let after_name = next.strip_prefix(&["!"]).unwrap_or(next);
        let Some(after_open) = after_name.strip_prefix(&["("]) else {
            continue;
        };
        let qualified = i.checked_sub(2).and_then(|start| tokens.get(start..i));
        let name = match qualified {
            Some([qualifier, "::"]) => format!("{qualifier}::{token}"),
            _ => (*token).to_owned(),
        };
        let translation_count = match *token {
            "gettext" => 1,
            "ngettext" if name != "gettextrs::ngettext" => 2,
            _ => 0,
        };
        let visible_arguments = VISIBLE_RUST_CALLS.iter().filter(|(call, _)| *call == name);
        if translation_count == 0 && visible_arguments.clone().next().is_none() {
            continue;
        }
        let args = arguments(after_open);
        // The wrapper's own function signature is not a call.
        if tokens.get(i.wrapping_sub(1)) == Some(&"fn") {
            continue;
        }
        for index in 0..translation_count {
            let Some([literal]) = args.get(index).copied() else {
                panic!("{path:?}: pass literal msgids to {token}");
            };
            messages.insert(unquote(literal).expect("literal gettext msgid"));
        }
        for (_, index) in visible_arguments {
            let Some(argument) = args.get(*index) else {
                continue;
            };
            let first = argument
                .iter()
                .find(|token| !matches!(**token, "&" | "(" | "Some" | "format" | "!"));
            if let Some(text) = first.and_then(|token| unquote(token)) {
                // Empty strings clear labels. Newlines can separate already translated rows.
                assert!(
                    text.trim().is_empty(),
                    "{path:?}: unmarked text passed to {name}"
                );
            }
        }
    }
}

fn ui_messages(source: &str, path: &Path, messages: &mut BTreeSet<String>) {
    let mut has_domain = false;
    for fragment in source.split('<') {
        let Some((tag, body)) = fragment.split_once('>') else {
            continue;
        };
        if tag.starts_with("interface ") {
            has_domain = tag.contains("domain=\"envy\"");
        }
        if !(tag.starts_with("property ") || tag.starts_with("attribute ")) {
            continue;
        }
        let Some((_, rest)) = tag.split_once("name=\"") else {
            continue;
        };
        let Some((name, _)) = rest.split_once('"') else {
            continue;
        };
        if INTERNAL_UI_PROPERTIES.contains(&name) || body.trim().is_empty() {
            continue;
        }
        if VISIBLE_UI_PROPERTIES.contains(&name) {
            assert!(
                tag.contains("translatable=\"yes\""),
                "{path:?}: unmarked {name}"
            );
        }
        if tag.contains("translatable=\"yes\"") {
            messages.insert(
                body.replace("&lt;", "<")
                    .replace("&gt;", ">")
                    .replace("&quot;", "\"")
                    .replace("&apos;", "'")
                    .replace("&amp;", "&"),
            );
        }
    }
    assert!(
        has_domain,
        "{path:?}: missing GtkBuilder translation domain"
    );
}

fn source_messages() -> BTreeSet<String> {
    let mut messages = BTreeSet::new();
    let inputs = read("po/POTFILES.in");
    let inputs: BTreeSet<_> = inputs.lines().collect();
    for (directory, extension) in [("src", "rs"), ("resources/ui", "ui")] {
        for path in files_in(&Path::new(ROOT).join(directory), extension) {
            if is_test_file(&path) {
                continue;
            }
            let source = read(&path);
            let mut local = BTreeSet::new();
            if extension == "rs" {
                rust_messages(&source, &path, &mut local);
            } else {
                ui_messages(&source, &path, &mut local);
            }
            if !local.is_empty() {
                let relative = path.strip_prefix(ROOT).expect("path inside repository");
                assert!(
                    relative.to_str().is_some_and(|name| inputs.contains(name)),
                    "{relative:?}: missing in POTFILES.in"
                );
            }
            messages.extend(local);
        }
    }
    messages
}

type Entry = BTreeMap<String, String>;

fn catalog(path: &str) -> Vec<Entry> {
    read(path)
        .split("\n\n")
        .filter_map(|block| {
            let mut fields = Entry::new();
            let mut key = "";
            let mut is_fuzzy = false;
            for line in block.lines().map(str::trim) {
                if line.starts_with("#,") {
                    is_fuzzy |= line.split([',', ' ']).any(|flag| flag == "fuzzy");
                } else if line.starts_with("msg") {
                    let (field, value) = line.split_once(' ').expect("PO field and value");
                    key = field;
                    fields.insert(field.to_owned(), unquote(value).expect("quoted PO value"));
                } else if let Some(continuation) = unquote(line) {
                    fields
                        .get_mut(key)
                        .expect("PO continuation field")
                        .push_str(&continuation);
                }
            }
            let has_message = fields.get("msgid").is_some_and(|id| !id.is_empty());
            assert!(
                !is_fuzzy || (!has_message && path.ends_with(".pot")),
                "{path}: fuzzy entry"
            );
            has_message.then_some(fields)
        })
        .collect()
}

fn placeholders(text: &str) -> Vec<&str> {
    let mut markers: Vec<_> = text
        .split('{')
        .skip(1)
        .map(|tail| tail.split_once('}').expect("closed placeholder").0)
        .collect();
    markers.sort_unstable();
    markers
}

fn message_ids(entries: &[Entry]) -> BTreeSet<String> {
    entries
        .iter()
        .flat_map(|entry| [entry.get("msgid"), entry.get("msgid_plural")])
        .flatten()
        .cloned()
        .collect()
}

#[test]
fn visible_strings_are_marked_and_extracted() {
    let marked = source_messages();
    let extracted = message_ids(&catalog("po/envy.pot"));
    let missing: Vec<_> = marked.difference(&extracted).collect();
    assert!(missing.is_empty(), "missing from po/envy.pot: {missing:?}");
}

#[test]
fn spanish_catalog_is_complete_and_preserves_placeholders() {
    let template = catalog("po/envy.pot");
    let spanish = catalog("po/es.po");
    assert!(
        message_ids(&template) == message_ids(&spanish),
        "Spanish catalog differs from template"
    );
    for entry in spanish {
        let singular = entry.get("msgid").expect("source message");
        let pairs = match entry.get("msgid_plural") {
            Some(plural) => [Some((singular, "msgstr[0]")), Some((plural, "msgstr[1]"))],
            None => [Some((singular, "msgstr")), None],
        };
        for (source, field) in pairs.into_iter().flatten() {
            let translation = entry.get(field).expect("Spanish translation field");
            assert!(
                !translation.trim().is_empty(),
                "empty Spanish translation for {source:?}"
            );
            assert!(
                placeholders(source) == placeholders(translation),
                "Spanish placeholders differ for {source:?}"
            );
        }
    }
}
