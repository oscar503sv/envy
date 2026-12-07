//! Characters that can make one displayed name look like another.
//!
//! Project, service and file names come from a hand-editable catalog or from
//! the filesystem, so the sidebar and the rename dialogs share one rule.

/// Control characters, bidi controls and invisible characters. ZWJ and ZWNJ
/// stay allowed because several scripts and emoji sequences need them.
pub fn is_spoofing_char(ch: char) -> bool {
    ch.is_control()
        || matches!(
            ch,
            '\u{00AD}'
                | '\u{180E}'
                | '\u{200B}'
                | '\u{200E}'
                | '\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{2060}'..='\u{2064}'
                | '\u{2066}'..='\u{2069}'
                | '\u{FEFF}'
        )
}

#[cfg(test)]
mod tests {
    use super::is_spoofing_char;

    #[test]
    fn flags_invisible_and_direction_characters() {
        for ch in [
            '\0', '\n', '\u{00AD}', '\u{180E}', '\u{200B}', '\u{200F}', '\u{202E}', '\u{2029}',
            '\u{2060}', '\u{2064}', '\u{2066}', '\u{2069}', '\u{FEFF}',
        ] {
            assert!(is_spoofing_char(ch));
        }
    }

    #[test]
    fn keeps_joiners_and_ordinary_text() {
        for ch in ['a', 'ñ', '.', ' ', '\u{200C}', '\u{200D}', '漢'] {
            assert!(!is_spoofing_char(ch));
        }
    }
}
