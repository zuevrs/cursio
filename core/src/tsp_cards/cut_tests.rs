//! Where the text of a card is cut: a field that a program sent has at most so many bytes (`clean_field`, `truncate_utf8`: a name 512, a node's text
//! `MAX_NODE_TEXT`), and the first line that a card shows of a body has 48 letters (`preview_first_line`). A cut is where a whole cluster ends, so a flag, a family
//! of emoji, a letter with its accent or a key cap that stands at the cut is left out whole and never torn (both took the last place that is between two `char`s).

use super::*;
use crate::testkit::hostile;

/// The clusters that a cut between `char`s tears.
const CLUSTERS: [(&str, &str); 4] = [
    ("a flag", "\u{1F1F7}\u{1F1FA}"),
    ("a family", "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}"),
    ("a letter with its accent", "e\u{301}"),
    ("a key cap", "1\u{fe0f}\u{20e3}"),
];

/// Runs `work(what, sent, kept)` over fields of more than `most` bytes that have a cluster at the cut: `most` bytes of `x` with one of the clusters put so that the
/// count ends after one, two, ... all but one of its bytes (a cut at a `char` tears it) and once after all of them (a cut at a `char` is right), then more text. `kept` is
/// what a cut between whole clusters keeps of the field within the count.
fn each_cluster_at_the_byte_cut(most: usize, mut work: impl FnMut(&str, &str, &str)) {
    for (what, cluster) in CLUSTERS {
        for inside in 1..=cluster.len() {
            let fill = "x".repeat(most - inside);
            let sent = format!("{fill}{cluster}tail");
            let kept = if inside == cluster.len() { format!("{fill}{cluster}") } else { fill };
            work(what, &sent, &kept);
        }
    }
}

#[test]
fn a_field_that_is_over_its_bytes_is_cut_where_a_whole_cluster_ends() {
    each_cluster_at_the_byte_cut(40, |what, sent, kept| {
        assert_eq!(clean_field(sent, 40), kept, "{what} at the cut of a field");
        assert_eq!(truncate_utf8(sent.to_string(), 40), kept, "{what} at the cut of a text that is cleaned already");
    });
}

#[test]
fn a_field_that_fits_is_not_cut_and_one_that_is_all_of_one_cluster_is_not_made_empty() {
    assert_eq!(clean_field("a short name", 40), "a short name");
    // A cluster that is longer than the whole count by itself (a letter with a hundred marks over it): the field is cut inside it, as it was, and is not left empty.
    let stack = format!("e{}", "\u{301}".repeat(100));
    let cut = clean_field(&stack, 40);
    assert!(!cut.is_empty() && cut.len() <= 40, "{} bytes are kept of a cluster of {}", cut.len(), stack.len());
}

#[test]
fn the_first_line_that_a_card_shows_of_a_body_is_cut_where_a_whole_cluster_ends() {
    hostile::each_cluster_at_the_cut(48, "yy", |what, line, kept| {
        assert_eq!(preview_first_line(line), Some(format!("{kept}\u{2026}")), "{what} at the 48th letter");
    });
    assert_eq!(preview_first_line("\n  a short line \nthe second"), Some("a short line".to_string()), "a line that fits is shown as it is");
}
