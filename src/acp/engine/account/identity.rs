use std::path::Path;

/// A retry belongs to the original launch folder. An absent profile is the
/// default login only when the original launch also had no managed profile.
pub(crate) fn same_profile(expected: Option<&Path>, actual: Option<&Path>) -> bool {
    expected == actual
}

/// A label may be shortened for display. A routing key must round-trip exactly
/// through the bridge, including its length limit and whitespace handling.
pub(crate) fn provider_id(id: &str, limit: usize) -> Option<&str> {
    if id.is_empty() || id.chars().count() > limit || id.chars().any(|c| {
        c.is_control() || c.is_whitespace() || matches!(c, '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
    }) {
        return None;
    }
    Some(id)
}

/// Two rows with the same wire key can describe different capabilities.
pub(crate) fn unique<'a, T: 'a>(rows: impl Iterator<Item = &'a T>, key: &str, id: impl Fn(&T) -> &str) -> Option<&'a T> {
    if key.trim().is_empty() {
        return None;
    }
    let mut matching = rows.filter(|row| id(row) == key);
    let first = matching.next()?;
    matching.next().is_none().then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relaunch_preserves_the_root_and_the_default_login() {
        let work = Some(Path::new("one/work"));
        assert!(same_profile(work, work));
        assert!(same_profile(None, None));
        assert!(!same_profile(work, Some(Path::new("other/work"))));
        assert!(!same_profile(None, work));
        assert!(!same_profile(work, None));
    }

    #[test]
    fn provider_keys_are_never_rewritten() {
        for raw in ["", " a", "a\n", "a b", "a\u{202e}b", "a\u{200b}", "abcd"] {
            assert_eq!(provider_id(raw, 3), None);
        }
        assert_eq!(provider_id("a-b", 3), Some("a-b"));
    }

    #[test]
    fn conflicting_capabilities_have_no_implicit_winner() {
        let rows = [("a", true), ("b", false), ("a", false), ("", true)];
        let find = |key: &str| unique(rows.iter(), key, |row| row.0);
        assert!(find("a").is_none());
        assert!(find("").is_none());
        assert!(find("c").is_none());
        assert_eq!(find("b"), Some(&rows[1]));
    }
}
