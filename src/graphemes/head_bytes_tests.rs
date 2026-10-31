//! `head_bytes` and `is_edge`: the cut of a text by its size in bytes, which a row of the Thread is cut by (b476). They keep what `head` keeps for a
//! count of chars: no cut inside a cluster, and (for `head_bytes`) the longest start that the size allows.

use super::*;
use crate::testkit::hostile;

const FAMILY: &str = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";

#[test]
fn a_text_that_is_not_longer_than_the_size_is_kept_whole() {
    for text in ["", "abc", "e\u{301}", FAMILY, "\u{1F1F7}\u{1F1FA}"] {
        assert_eq!(head_bytes(text, text.len()), text, "{text:?}");
        assert_eq!(head_bytes(text, usize::MAX), text, "{text:?}");
    }
}

#[test]
fn a_family_a_flag_and_a_letter_with_accents_are_kept_whole_or_not_at_all() {
    assert_eq!(FAMILY.len(), 25);
    let text = format!("{FAMILY} home");
    assert_eq!(head_bytes(&text, 25), FAMILY);
    assert_eq!(head_bytes(&text, 24), "", "half a family is not kept");
    assert_eq!(head_bytes(&text, 10), "");
    let flags = "\u{1F1F7}\u{1F1FA}\u{1F1FA}\u{1F1F8}\u{1F1EF}\u{1F1F5}";
    assert_eq!(head_bytes(flags, 16), "\u{1F1F7}\u{1F1FA}\u{1F1FA}\u{1F1F8}");
    assert_eq!(head_bytes(flags, 12), "\u{1F1F7}\u{1F1FA}", "a third letter would be the first of another flag");
    assert_eq!(head_bytes(flags, 7), "");
    assert_eq!(head_bytes("e\u{301}e\u{301}e\u{301}", 5), "e\u{301}", "the accent goes with its letter");
    assert_eq!(head_bytes("e\u{301}e\u{301}", 2), "", "and a letter that has an accent is not given without it");
    assert_eq!(head_bytes("a\r\nb", 2), "a", "a line break of two bytes is one");
}

/// The whole table, at every size: what is kept is a start of the text that ends where a cluster does, is no longer than asked, and is as long
/// as it can be: the next cluster would have been too much.
#[test]
fn every_hostile_text_is_cut_by_bytes_at_a_whole_cluster_and_as_late_as_the_size_allows() {
    for (name, text) in hostile::texts() {
        let edges: Vec<usize> = text.grapheme_indices(true).map(|(at, _)| at).chain(std::iter::once(text.len())).collect();
        for most in (0..=text.len().min(200)).chain([usize::MAX]) {
            let kept = head_bytes(&text, most);
            assert!(text.starts_with(kept) && edges.contains(&kept.len()), "`{name}` at {most}: {kept:?} does not end where a cluster does");
            assert!(kept.len() <= most, "`{name}` at {most}: {} bytes", kept.len());
            if let Some(next) = text[kept.len()..].graphemes(true).next() {
                assert!(kept.len() + next.len() > most, "`{name}` at {most}: {kept:?} left room for {next:?}");
            }
        }
    }
}

#[test]
fn an_edge_is_where_a_cluster_ends_and_never_inside_one() {
    let text = format!("a{FAMILY}e\u{301}\r\nz");
    assert_eq!(text.len(), 32);
    // `a` ends at 1, the family at 26, the letter with its accent at 29, the line break of two bytes at 31 and the text at 32.
    for edge in [0, 1, 26, 29, 31, 32] {
        assert!(is_edge(&text, edge), "{edge} is an edge");
    }
    for inside in [2, 5, 8, 12, 15, 19, 22, 25, 27, 30] {
        assert!(!is_edge(&text, inside), "{inside} is inside a cluster");
    }
    assert!(!is_edge(&text, 3), "the middle of a character is no edge at all");
    assert!(!is_edge(&text, 33), "and neither is a place past the end");
    assert!(is_edge("", 0));
}

#[test]
fn the_edges_agree_with_head_bytes() {
    // Whatever size `head_bytes` is given, what it keeps ends at an edge, and an edge that the size allows is never passed over.
    let text = format!("one {FAMILY} two e\u{301}e\u{301} \u{1F1F7}\u{1F1FA}\u{1F1FA}\u{1F1F8} end\r\nz");
    for most in 0..=text.len() + 2 {
        let kept = head_bytes(&text, most).len();
        assert!(is_edge(&text, kept), "{most}: kept {kept}");
        assert!((kept + 1..=most.min(text.len())).all(|at| !is_edge(&text, at)), "{most}: an edge after {kept} that the size allows was passed over");
    }
}
