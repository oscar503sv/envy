//! Pure rules for recognised dotenv file names and their natural order.
//!
//! Discovery never reads a file, so these helpers work on bare names only.
//! Matching is case-sensitive: a name such as `.ENV` is not a dotenv file.

use std::cmp::Ordering;

/// Trailing extensions excluded by D-29 because they denote other formats.
const EXCLUDED_EXTENSIONS: &[&str] = &["txt", "md", "bak", "orig", "swp"];

/// The conventional template file used for key comparison (ENV-018).
pub const EXAMPLE_FILE_NAME: &str = ".env.example";

/// Returns whether `name` is the exact example template expected by comparison.
pub fn is_example_name(name: &str) -> bool {
    name == EXAMPLE_FILE_NAME
}

/// Returns whether `name` is a dotenv file name.
///
/// Accepted shapes are `.env`, `*.env` with a non-empty stem, and
/// `.env.<suffix>` with a non-empty suffix. The last extension of the suffix
/// must not be one of the short formats excluded by D-29, so `.env.example.txt`
/// and `.env.swp` are rejected while `.env.production.local` is accepted.
///
/// # Examples
///
/// ```
/// use envy::domain::dotenv_name::is_dotenv_name;
///
/// assert!(is_dotenv_name(".env"));
/// assert!(is_dotenv_name("service.env"));
/// assert!(is_dotenv_name(".env.local"));
/// assert!(!is_dotenv_name(".envrc"));
/// assert!(!is_dotenv_name(".env.example.txt"));
/// ```
pub fn is_dotenv_name(name: &str) -> bool {
    if let Some(suffix) = name.strip_prefix(".env.") {
        if suffix.is_empty() {
            return false;
        }
        return match suffix.rsplit_once('.') {
            Some((_, extension)) => !EXCLUDED_EXTENSIONS.contains(&extension),
            None => !EXCLUDED_EXTENSIONS.contains(&suffix),
        };
    }

    if name == ".env" {
        return true;
    }

    name.strip_suffix(".env")
        .is_some_and(|stem| !stem.is_empty())
}

/// Orders recognised dotenv names for the Workspace listing.
///
/// `.env` always comes first. The rest use natural order: digit runs compare
/// numerically, so `.env.2` precedes `.env.10`. Remaining ties fall back to a
/// byte comparison, which makes the order total and deterministic.
///
/// # Examples
///
/// ```
/// use std::cmp::Ordering;
/// use envy::domain::dotenv_name::compare_dotenv_names;
///
/// assert!(compare_dotenv_names(".env", ".env.local") == Ordering::Less);
/// assert!(compare_dotenv_names(".env.2", ".env.10") == Ordering::Less);
/// ```
pub fn compare_dotenv_names(left: &str, right: &str) -> Ordering {
    match (left == ".env", right == ".env") {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Less,
        (false, true) => return Ordering::Greater,
        (false, false) => {}
    }
    natural_compare(left, right).then_with(|| left.as_bytes().cmp(right.as_bytes()))
}

fn natural_compare(left: &str, right: &str) -> Ordering {
    let left = left.as_bytes();
    let right = right.as_bytes();
    let mut left_index = 0;
    let mut right_index = 0;

    loop {
        match (left.get(left_index), right.get(right_index)) {
            (Some(left_byte), Some(right_byte)) => {
                if left_byte.is_ascii_digit() && right_byte.is_ascii_digit() {
                    let left_end = digit_run_end(left, left_index);
                    let right_end = digit_run_end(right, right_index);
                    let ordering = compare_digit_runs(
                        left.get(left_index..left_end).unwrap_or_default(),
                        right.get(right_index..right_end).unwrap_or_default(),
                    );
                    if ordering != Ordering::Equal {
                        return ordering;
                    }
                    left_index = left_end;
                    right_index = right_end;
                } else if left_byte != right_byte {
                    return left_byte.cmp(right_byte);
                } else {
                    left_index += 1;
                    right_index += 1;
                }
            }
            (None, None) => return Ordering::Equal,
            (Some(_), None) => return Ordering::Greater,
            (None, Some(_)) => return Ordering::Less,
        }
    }
}

fn digit_run_end(bytes: &[u8], start: usize) -> usize {
    let mut end = start;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    end
}

fn compare_digit_runs(left: &[u8], right: &[u8]) -> Ordering {
    let left = trim_leading_zeros(left);
    let right = trim_leading_zeros(right);
    left.len().cmp(&right.len()).then_with(|| left.cmp(right))
}

fn trim_leading_zeros(bytes: &[u8]) -> &[u8] {
    match bytes.iter().position(|byte| *byte != b'0') {
        Some(index) => bytes.get(index..).unwrap_or_default(),
        None => &[],
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::{compare_dotenv_names, is_dotenv_name, is_example_name};

    #[test]
    fn accepts_the_documented_dotenv_shapes() {
        for name in [
            ".env",
            "service.env",
            "a.b.env",
            "prod.env",
            ".env.local",
            ".env.example",
            ".env.production.local",
            ".env.env",
            ".env.0",
        ] {
            assert!(is_dotenv_name(name));
        }
    }

    #[test]
    fn rejects_names_outside_the_documented_shapes() {
        for name in [
            "",
            "env",
            ".envrc",
            ".ENV",
            ".Env.local",
            "SERVICE.ENV",
            ".env.",
            ".env.example.txt",
            ".env.notes.md",
            ".env.bak",
            ".env.orig",
            ".env.swp",
            "my.env.txt",
            "env.",
        ] {
            assert!(!is_dotenv_name(name));
        }
    }

    #[test]
    fn suffix_with_excluded_last_extension_is_rejected() {
        for extension in ["txt", "md", "bak", "orig", "swp"] {
            let name = format!(".env.example.{extension}");
            assert!(!is_dotenv_name(&name));
        }
        assert!(is_dotenv_name(".env.example.local"));
        assert!(is_dotenv_name(".env.txt.local"));
    }

    #[test]
    fn only_the_exact_example_name_is_the_template() {
        assert!(is_example_name(".env.example"));
        assert!(!is_example_name(".env"));
        assert!(!is_example_name(".env.example.local"));
        assert!(!is_example_name(".env.example.txt"));
        assert!(!is_example_name("example.env"));
    }

    #[test]
    fn dotenv_always_sorts_first() {
        assert!(compare_dotenv_names(".env", ".env.local") == Ordering::Less);
        assert!(compare_dotenv_names(".env", "service.env") == Ordering::Less);
        assert!(compare_dotenv_names(".env.local", ".env") == Ordering::Greater);
        assert!(compare_dotenv_names(".env", ".env") == Ordering::Equal);
    }

    #[test]
    fn digit_runs_compare_numerically() {
        assert!(compare_dotenv_names(".env.2", ".env.10") == Ordering::Less);
        assert!(compare_dotenv_names(".env.10", ".env.2") == Ordering::Greater);
        assert!(compare_dotenv_names(".env.9", ".env.10") == Ordering::Less);
        assert!(compare_dotenv_names(".env.100", ".env.99") == Ordering::Greater);
    }

    #[test]
    fn numerically_equal_runs_fall_back_to_bytes() {
        assert!(compare_dotenv_names(".env.02", ".env.2") == Ordering::Less);
        assert!(compare_dotenv_names(".env.2", ".env.02") == Ordering::Greater);
    }

    #[test]
    fn non_digit_characters_compare_by_byte() {
        assert!(compare_dotenv_names(".env.dev", ".env.local") == Ordering::Less);
        assert!(compare_dotenv_names(".env.local", "service.env") == Ordering::Less);
    }

    #[test]
    fn order_is_total_and_deterministic() {
        let mut names = vec![
            "service.env",
            ".env.10",
            ".env.local",
            ".env",
            ".env.2",
            ".env.02",
            "a.b.env",
            ".env.dangling",
        ];
        names.sort_by(|left, right| compare_dotenv_names(left, right));
        assert!(
            names
                == [
                    ".env",
                    ".env.02",
                    ".env.2",
                    ".env.10",
                    ".env.dangling",
                    ".env.local",
                    "a.b.env",
                    "service.env",
                ]
        );

        for left in &names {
            for right in &names {
                let forward = compare_dotenv_names(left, right);
                let backward = compare_dotenv_names(right, left);
                assert!(forward == backward.reverse());
            }
        }
    }
}
