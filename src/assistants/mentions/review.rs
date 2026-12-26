//! Approval follows one draft. Completed addresses are byte offsets in the original,
//! even when Threads start in a different order or a changed recipient needs review.
use std::ops::Range;

pub fn pending(original: &str, current: &str, removed: &[Range<usize>], address: Range<usize>) -> bool {
    if original.get(address.clone()).is_none_or(str::is_empty) {
        return false;
    }
    let mut spans = removed.to_vec();
    spans.sort_unstable_by_key(|span| span.start);
    let mut rest = current;
    let mut start = 0;
    for span in spans {
        if span.start < address.end && address.start < span.end {
            return false;
        }
        let Some(prefix) = original.get(start..span.start) else { return false };
        let Some(next) = rest.strip_prefix(prefix) else { return false };
        rest = next;
        start = span.end;
    }
    original.get(start..) == Some(rest)
}

/// Never downgrade to text only when a target rejects, converts or reorders a file.
pub fn complete(expected: &[String], attached: &[String], projected: &str, approved: &str) -> bool {
    expected == attached && projected == approved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_outstanding_recipient_survives_reopening() {
        let draft = "@猫 @Ada @猫 fix";
        let removed = [10..15, 0..5];
        assert!(pending(draft, "@Ada fix", &removed, 5..9));
        assert!(!pending(draft, "@Ada fix", &removed, 10..14));
        assert!(!pending(draft, "@Ada fix", &removed, 0..4));
        assert!(!pending(draft, "@Ada changed", &removed, 5..9));
        assert!(!pending(draft, draft, &removed, 5..9));
    }

    #[test]
    fn partial_or_reordered_files_and_extra_context_require_review() {
        let files = ["a/code".to_owned(), "b/code".to_owned()];
        assert!(complete(&files, &files, "ask", "ask"));
        assert!(!complete(&files, &files[..1], "ask", "ask"));
        assert!(!complete(&files, &[files[1].clone(), files[0].clone()], "ask", "ask"));
        assert!(!complete(&files, &files, "old ask", "ask"));
    }
}
