//! Local hints only. Compare complete tokens so a changed value stays visible.
//! Index the context around a single edit, including insertions and omissions.
//! A shared keyword alone is never sufficient evidence.
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Comparisons<'a> {
    exact: HashMap<(Option<&'a str>, &'a str), usize>,
    assignments: HashMap<(Option<&'a str>, &'a str), usize>,
    variants: HashMap<(Option<&'a str>, &'a str, &'a str), usize>,
}

impl<'a> Comparisons<'a> {
    pub(super) fn insert(&mut self, agent: Option<&'a str>, text: &'a str, index: usize) -> Option<usize> {
        if text.is_empty() {
            return None;
        }
        let first = *self.exact.entry((agent, text)).or_insert(index);
        if first != index {
            return Some(first);
        }
        // A named setting can disagree even when its value is multiple
        // words. Require an explicit delimiter and a non-empty key and value.
        let assignment = text.split_once(['=', ':']).and_then(|(name, value)| {
            let name = name.trim();
            let value = value.trim();
            if name.is_empty() || value.is_empty() || value.starts_with("//")
                || !name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
            {
                return None;
            }
            let other = *self.assignments.entry((agent, name)).or_insert(index);
            (other != index).then_some(other)
        });
        let mut best = assignment;
        let mut consider = |left: &'a str, right: &'a str| {
            let other = *self.variants.entry((agent, left, right)).or_insert(index);
            if other != index && best.is_none_or(|previous| other < previous) {
                best = Some(other);
            }
        };
        // words::key has folded whitespace to single spaces.
        if !text.contains(' ') {
            return best;
        }
        let mut start = 0;
        for token in text.split(' ') {
            let end = start + token.len();
            let left = text[..start].trim_end();
            let right = text[end..].trim_start();
            if !left.is_empty() && !right.is_empty() || left.contains(' ') || right.contains(' ') {
                consider(left, right);
            }
            consider(left, &text[start..]);
            start = end + 1;
        }
        consider(text, "");
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_values_and_qualifiers_only_within_the_same_reach() {
        let mut index = Comparisons::default();
        assert_eq!(index.insert(None, "export to /cache", 0), None);
        assert_eq!(index.insert(Some("local"), "export to /tmp", 1), None);
        assert_eq!(index.insert(None, "export to /tmp", 2), Some(0));
        assert_eq!(index.insert(None, "export only to /cache", 3), Some(0));
        assert_eq!(index.insert(None, "export elsewhere", 4), None);
        assert_eq!(index.insert(None, "export elsewhere", 5), Some(4));
        assert_eq!(index.insert(Some("remote"), "export to /tmp", 6), None);
        assert_eq!(index.insert(None, "", 7), None);
        assert_eq!(index.insert(None, "", 8), None);
        assert_eq!(index.insert(None, "регион=юг", 9), None);
        assert_eq!(index.insert(None, "регион: север и восток", 10), Some(9));
        assert_eq!(index.insert(None, "https://one.invalid", 11), None);
        assert_eq!(index.insert(None, "https://two.invalid", 12), None);
    }
}
