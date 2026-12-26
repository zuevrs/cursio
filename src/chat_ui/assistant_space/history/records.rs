//! Build the caller index once per search, including work older than the Home preview.
use std::collections::HashMap;

pub(super) fn by_caller<'a, T: 'a>(
    tasks: impl Iterator<Item = &'a T>,
    caller: impl Fn(&'a T) -> Option<&'a str>,
) -> HashMap<&'a str, Vec<(usize, &'a T)>> {
    let mut groups = HashMap::<_, Vec<_>>::new();
    for (index, task) in tasks.enumerate() {
        if let Some(id) = caller(task).filter(|id| !id.is_empty()) {
            groups.entry(id).or_default().push((index, task));
        }
    }
    groups
}

/// A result belongs to one task. Never satisfy a query across unrelated reports.
pub(super) fn contains(words: &[String], fields: &[&str]) -> bool {
    if words.is_empty() {
        return true;
    }
    let mut matched = vec![false; words.len()];
    for field in fields.iter().filter(|field| !field.is_empty()) {
        let text = crate::fold::lower(field);
        for (seen, word) in matched.iter_mut().zip(words) {
            *seen |= text.contains(word);
        }
        if matched.iter().all(|seen| *seen) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_work_keeps_its_source_index_even_when_the_caller_is_missing() {
        let mut rows = vec![None; 4096];
        rows[0] = Some("");
        rows[23] = Some("b");
        rows[4095] = Some("a");
        let groups = by_caller(rows.iter(), |id| *id);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups["a"][0].0, 4095);
        assert_eq!(groups["b"][0].0, 23);
    }

    #[test]
    fn a_result_can_complete_its_own_title_only() {
        let words = ["parser".to_owned(), "delta".to_owned()];
        assert!(!contains(&words, &["parser", ""]));
        assert!(!contains(&words, &["other", "delta"]));
        assert!(contains(&words, &["Parser", "DELTA"]));
    }
}
