// Session ids are opaque. Only a task child uses the parent's call as a prefix.
pub(crate) fn matches_child(call: &str, id: &str, parent: Option<&str>) -> bool {
    if call == id {
        return true;
    }
    if id.is_empty() || call.contains(":subagent:") {
        return false;
    }
    call.strip_suffix(id)
        .and_then(|prefix| prefix.strip_suffix(':'))
        .is_some_and(|prefix| parent.is_none_or(|parent| parent == prefix))
}

pub(crate) fn repeated(title: &str, detail: &str) -> bool {
    let detail = detail.trim();
    let title = title.trim();
    if detail.is_empty() || title.eq_ignore_ascii_case(detail) {
        return true;
    }
    let boundary = |c: char| c.is_whitespace() || "()[],/".contains(c);
    title.char_indices().any(|(start, _)| {
        let end = start + detail.len();
        title.get(start..end).is_some_and(|part| part.eq_ignore_ascii_case(detail))
            && title[..start].chars().next_back().is_none_or(boundary)
            && title[end..].chars().next().is_none_or(boundary)
    })
}

/// A roster-only helper may use the transcript of a uniquely owned spawn,
/// never a parallel call or the first sibling under a shared parent.
pub(crate) fn unique_parent<'a>(rows: impl Iterator<Item = (&'a str, Option<&'a str>)> + Clone, key: &str) -> Option<&'a str> {
    let parent = rows.clone().find(|(id, _)| *id == key)?.1?;
    let mut children = rows.filter(|(_, call)| *call == Some(parent));
    children.next()?;
    children.next().is_none().then_some(parent)
}

pub(crate) fn next_key<'a>(keys: impl Iterator<Item = &'a str>, current: &str) -> Option<&'a str> {
    let mut keys = keys.peekable();
    let first = keys.peek().copied()?;
    keys.find(|key| *key == current)?;
    keys.next().or(Some(first)).filter(|key| *key != current)
}

// Glance::facts_words separates the individual readings with a middle dot.
/// Only the readings that are not already visible in the header.
pub(crate) fn extra_facts(facts: &str, model: Option<&str>, status: &str) -> String {
    let model = model.and_then(|id| id.rsplit('/').next());
    facts.split(" · ").filter(|word| Some(*word) != model && *word != status).collect::<Vec<_>>().join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_child_removes_the_shared_transcript_until_it_has_an_owner_again() {
        let one = [("a", Some("run")), ("other", Some("another"))];
        let both = [one[0], ("b", Some("run"))];
        for _ in 0..2 {
            assert_eq!(unique_parent(one.into_iter(), "a"), Some("run"));
            assert_eq!(unique_parent(both.into_iter(), "a"), None);
            assert_eq!(unique_parent(both.into_iter(), "b"), None);
            assert_eq!(unique_parent(one.into_iter(), "b"), None);
        }
    }

    #[test]
    fn a_task_can_include_a_multiword_label_without_hiding_another_variant() {
        assert!(repeated("scan (Alpha 4.1)", "alpha 4.1"));
        assert!(!repeated("scan (Alpha 4.10)", "alpha 4.1"));
        assert!(repeated("試験 [環境]", "環境"));
    }

    #[test]
    fn only_deduplicate_the_current_workers_own_readings() {
        let facts = "step · family-v2 · 32%";
        assert_eq!(extra_facts(facts, Some("provider/family-v2"), "step"), "32%");
        assert_eq!(extra_facts(facts, None, ""), facts);
        assert_eq!(extra_facts(facts, Some("provider/family"), "step"), "family-v2 · 32%");
    }

    #[test]
    fn sessions_and_parallel_calls_do_not_share_a_child_by_suffix() {
        assert!(matches_child("a:subagent:x", "a:subagent:x", None));
        assert!(!matches_child("a:subagent:x", "x", None));
        assert!(!matches_child("a:subagent:x", "b:subagent:x", None));
        assert!(matches_child("call:1:x", "x", Some("call:1")));
        assert!(!matches_child("call:2:x", "x", Some("call:1")));
    }

    #[test]
    fn next_tracks_identity_after_failure_and_recovery() {
        for order in [["live", "failed", "done"], ["failed", "live", "done"]] {
            for i in 0..order.len() {
                assert_eq!(next_key(order.into_iter(), order[i]), Some(order[(i + 1) % order.len()]));
            }
            assert_eq!(next_key(order.into_iter(), "removed"), None);
        }
        assert_eq!(next_key(["only"].into_iter(), "only"), None);
    }

    #[test]
    fn a_model_variant_is_distinct_from_its_family() {
        assert!(repeated("Review (MODEL-1)", "model-1"));
        assert!(!repeated("Review model-1-mini", "model-1"));
    }
}
