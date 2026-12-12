//! Key-only matching for the editor's in-memory variable search.
//!
//! The query is compared only against assignment keys. Values, comments and
//! raw lines are never searched, so a secret value cannot be discovered with
//! the search box (PRD §8.2) and no index is ever built from the document.

use super::editor::{RowKind, RowModel};
use crate::i18n::{gettext, ngettext};

/// A parsed search query.
///
/// # Semantics
///
/// - Only [`RowKind::Assignment`] rows can match, and only through their key.
/// - Matching is a case-insensitive substring test. Keys are ASCII by syntax
///   (`docs/SYNTAX.md` §2), so ASCII case folding covers every real key.
/// - Surrounding whitespace is ignored: it can never be part of an identifier.
/// - A blank query matches every row, which is how the view shows the document
///   unfiltered.
#[derive(Default)]
pub(crate) struct KeyQuery {
    needle: Option<String>,
}

impl KeyQuery {
    pub(crate) fn new(query: &str) -> Self {
        let trimmed = query.trim();
        Self {
            needle: (!trimmed.is_empty()).then(|| trimmed.to_owned()),
        }
    }

    pub(crate) fn is_active(&self) -> bool {
        self.needle.is_some()
    }

    pub(crate) fn matches(&self, row: &RowModel) -> bool {
        let Some(needle) = self.needle.as_deref() else {
            return true;
        };
        let RowKind::Assignment(assignment) = &row.kind else {
            return false;
        };
        contains_ignore_ascii_case(assignment.key.expose(), needle)
    }
}

/// The query is text typed by the user about the document: keep it out of
/// Debug output like every other piece of document content.
impl std::fmt::Debug for KeyQuery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyQuery")
            .field("active", &self.is_active())
            .finish()
    }
}

fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    let haystack = haystack.as_bytes();
    let needle = needle.as_bytes();
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window.eq_ignore_ascii_case(needle))
}

/// Formats the visible match counter placed inside the search bar.
pub(crate) fn match_summary(matches: usize) -> String {
    match matches {
        0 => gettext("No matches").to_owned(),
        count => ngettext("{count} match", "{count} matches", count)
            .replace("{count}", &count.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use envy::domain::parser::parse;

    use super::*;
    use crate::ui::editor::rows;

    const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";

    fn fixture(name: &str) -> Vec<RowModel> {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join(name);
        let bytes = fs::read(path).expect("fixture is readable");
        let document = parse(bytes).expect("fixture is valid UTF-8");
        rows(&document)
    }

    fn source_rows(source: &str) -> Vec<RowModel> {
        let document = parse(source.as_bytes().to_vec()).expect("test source is valid UTF-8");
        rows(&document)
    }

    fn matched_keys(models: &[RowModel], query: &str) -> Vec<String> {
        let query = KeyQuery::new(query);
        models
            .iter()
            .filter(|row| query.matches(row))
            .filter_map(|row| match &row.kind {
                RowKind::Assignment(assignment) => Some(assignment.key.expose().clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn matches_keys_containing_the_term_ignoring_ascii_case() {
        let models = source_rows("DATABASE_URL=one\nDATABASE_NAME=two\nDB_USER=three\nDEBUG=1\n");
        let mut matched = matched_keys(&models, "DATABASE");
        matched.sort();
        assert!(matched == vec!["DATABASE_NAME", "DATABASE_URL"]);
        assert!(matched_keys(&models, "database").len() == 2);
        assert!(matched_keys(&models, "DaTaBaSe_name") == vec!["DATABASE_NAME"]);
        assert!(matched_keys(&models, "base").len() == 2);
        assert!(matched_keys(&models, "NOT_A_KEY").is_empty());
    }

    #[test]
    fn terms_that_only_appear_in_comments_values_or_raw_lines_never_match() {
        // The unclosed quote at the end turns the rest of the file into one Raw
        // node holding the sentinel, and the comment holds it too.
        let models = source_rows(&format!(
            "# {SENTINEL}\nPLAIN={SENTINEL}\nUNCLOSED=\"{SENTINEL}\n"
        ));
        assert!(matched_keys(&models, SENTINEL).is_empty());
        assert!(matched_keys(&models, "UNCLOSED").is_empty());
        assert!(matched_keys(&models, "PLAIN") == vec!["PLAIN"]);
    }

    #[test]
    fn assignment_rows_match_by_key_even_when_the_value_is_empty() {
        let models = source_rows("EMPTY=\n");
        assert!(matched_keys(&models, "EMPTY") == vec!["EMPTY"]);
    }

    #[test]
    fn blank_queries_show_every_row() {
        let models = fixture("duplicate-keys.env");
        for query in ["", "   ", "\t\n"] {
            let query = KeyQuery::new(query);
            assert!(!query.is_active());
            assert!(models.iter().all(|row| query.matches(row)));
        }
    }

    #[test]
    fn surrounding_whitespace_is_ignored() {
        let models = source_rows("DATABASE_URL=one\n");
        assert!(matched_keys(&models, "  database_url  ") == vec!["DATABASE_URL"]);
    }

    #[test]
    fn duplicate_keys_all_match() {
        let models = fixture("duplicate-keys.env");
        let matched = matched_keys(&models, "a");
        assert!(matched.len() == 3);
        assert!(matched.iter().all(|key| key == "A"));
    }

    #[test]
    fn a_query_that_is_only_in_a_value_yields_no_matches() {
        let models = source_rows(&format!("API_KEY={SENTINEL}\n# {SENTINEL}\n"));
        assert!(matched_keys(&models, SENTINEL).is_empty());
        assert!(matched_keys(&models, "API_KEY") == vec!["API_KEY"]);
    }

    #[test]
    fn debug_output_hides_the_query() {
        let query = KeyQuery::new(SENTINEL);
        assert!(!format!("{query:?}").contains(SENTINEL));
    }

    #[test]
    fn match_summary_has_singular_and_plural_wording() {
        assert!(match_summary(0) == "No matches");
        assert!(match_summary(1) == "1 match");
        assert!(match_summary(3) == "3 matches");
    }
}
