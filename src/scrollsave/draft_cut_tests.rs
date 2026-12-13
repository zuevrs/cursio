//! A draft that is longer than the cap is cut to it between whole clusters (`graphemes::head_bytes`): a family of emoji, a flag or a letter with its
//! accents that the cap falls inside is left out whole and not kept in half, which is what a person would find at the end of what they wrote.

use super::*;

const FAMILY: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";

#[test]
fn a_draft_is_cut_to_its_cap_before_the_cluster_that_the_cap_falls_inside() {
    // The family begins five bytes before the cap and goes on past it.
    let text = format!("{}{FAMILY}after", "a".repeat(DRAFT_MAX_BYTES - 5));
    let kept = cap_draft_str(&text, DRAFT_MAX_BYTES);
    assert_eq!(kept.len(), DRAFT_MAX_BYTES - 5, "the letters before the family");
    assert!(!kept.contains('\u{1f468}'), "the family is kept whole or not at all");
    // A flag of which one letter is before the cap and one past it, and a letter with accents of which the first is before it and the others past it.
    for (cluster, before) in [("\u{1f1e9}\u{1f1ea}", 5), ("e\u{301}\u{302}\u{303}", 3)] {
        let text = format!("{}{cluster}", "a".repeat(DRAFT_MAX_BYTES - before));
        let kept = cap_draft_str(&text, DRAFT_MAX_BYTES);
        assert_eq!(kept, "a".repeat(DRAFT_MAX_BYTES - before), "{cluster:?}");
    }
}

#[test]
fn a_draft_that_the_cap_does_not_fall_inside_a_cluster_of_is_cut_where_it_was() {
    let text = format!("{}{FAMILY}", "a".repeat(DRAFT_MAX_BYTES - FAMILY.len()));
    assert_eq!(cap_draft_str(&text, DRAFT_MAX_BYTES), text, "the family ends where the cap is: all of it is kept");
    let more = format!("{text}b");
    assert_eq!(cap_draft_str(&more, DRAFT_MAX_BYTES), text, "and the letter after it is what is cut");
    assert_eq!(cap_draft_str("short", DRAFT_MAX_BYTES), "short");
    assert_eq!(cap_draft_str("", DRAFT_MAX_BYTES), "");
    assert_eq!(cap_draft_str("abc", 0), "");
    // A letter of three bytes that the cap falls inside is left out, as it was.
    let wide = "\u{2026}".repeat(DRAFT_MAX_BYTES);
    assert_eq!(cap_draft_str(&wide, DRAFT_MAX_BYTES).len(), DRAFT_MAX_BYTES - DRAFT_MAX_BYTES % 3);
}

#[test]
fn a_draft_that_begins_with_a_cluster_longer_than_the_cap_is_kept_as_far_as_it_goes_and_is_not_lost() {
    // One letter with more marks on it than the cap holds is one cluster; a draft of it is cut at a char, as it was, so that what was written is not all given up. (Mended to the new fact: the cap is a
    // megabyte now, and a hundred thousand marks are less than that.)
    let text = format!("e{}", "\u{301}".repeat(DRAFT_MAX_BYTES));
    let kept = cap_draft_str(&text, DRAFT_MAX_BYTES);
    assert!(kept.len() <= DRAFT_MAX_BYTES && kept.len() + 2 >= DRAFT_MAX_BYTES, "{} bytes", kept.len());
    assert!(text.starts_with(kept));
}
