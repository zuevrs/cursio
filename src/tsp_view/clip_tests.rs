//! Where the text of a card is clipped when a program sent more than a card lays out (`clip`, `clip_lines`: the words, the markdown, a line). The clip is where a whole
//! cluster ends, so a flag, a family of emoji, a letter with its accent or a key cap that stands at the end is left out whole and never torn (`clip` took the last place
//! that is between two `char`s).

use super::*;

/// The clusters that a cut between `char`s tears.
const CLUSTERS: [(&str, &str); 4] = [
    ("a flag", "\u{1F1F7}\u{1F1FA}"),
    ("a family", "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}"),
    ("a letter with its accent", "e\u{301}"),
    ("a key cap", "1\u{fe0f}\u{20e3}"),
];

/// Runs `work(what, text, kept)` over texts of more than `most` bytes that have a cluster at the end of the count: `most` bytes of `x` with one of the clusters put so that
/// the count ends after one, two, ... all but one of its bytes (a cut at a `char` tears it) and once after all of them (a cut at a `char` is right), then more text. `kept` is
/// what a clip between whole clusters keeps of the text within the count.
fn each_cluster_at_the_end(most: usize, mut work: impl FnMut(&str, &str, &str)) {
    for (what, cluster) in CLUSTERS {
        for inside in 1..=cluster.len() {
            let fill = "x".repeat(most - inside);
            let text = format!("{fill}{cluster}tail");
            let kept = if inside == cluster.len() { format!("{fill}{cluster}") } else { fill };
            work(what, &text, &kept);
        }
    }
}

#[test]
fn a_text_that_is_clipped_ends_where_a_whole_cluster_ends() {
    each_cluster_at_the_end(100, |what, text, kept| {
        assert_eq!(clip(text, 100), kept, "{what} at the end of the clip");
        // No end of a line near: the lines clip is the same clip.
        assert_eq!(clip_lines(text, 100), kept, "{what} at the end of the clip of lines");
    });
}

#[test]
fn a_text_that_fits_is_not_clipped_and_a_clip_near_a_line_end_still_goes_back_to_it() {
    assert_eq!(clip("a short text", 100), "a short text");
    let lined = format!("{}\n{}", "a line of words", "\u{1F468}\u{200d}\u{1F469}".repeat(10));
    let end = "a line of words".len();
    assert_eq!(clip_lines(&lined, end + 9), "a line of words", "the clip goes back to the end of the line before the half of the second");
}
