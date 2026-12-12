pub(crate) fn gettext(message: &str) -> &str {
    message
}

pub(crate) fn ngettext<'a>(singular: &'a str, plural: &'a str, count: usize) -> &'a str {
    if count == 1 { singular } else { plural }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plural_form_follows_the_english_rule() {
        assert!(ngettext("one item", "{count} items", 0) == "{count} items");
        assert!(ngettext("one item", "{count} items", 1) == "one item");
        assert!(ngettext("one item", "{count} items", 2) == "{count} items");
    }
}
