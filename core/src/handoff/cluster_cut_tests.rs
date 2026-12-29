//! What a brief says of the person's words and of the agent's is cut between whole clusters, whether a part of it is cut to its place or the
//! whole of it does not fit (b133: `cut` and `fit` took `chars().take(n)`).

use super::*;
use crate::testkit::hostile;

#[test]
fn a_part_of_the_brief_is_cut_between_whole_clusters_and_says_it_was_cut() {
    for most in [10, 80, 200] {
        hostile::each_cluster_at_the_cut(most - 1, "tail", |what, line, kept| {
            assert_eq!(cut(line, most), (format!("{kept}\u{2026}"), true), "{what} at the cut of {most}");
        });
    }
    assert_eq!(cut("short", 10), ("short".to_string(), false));
}

#[test]
fn the_head_of_a_brief_that_does_not_fit_even_at_its_least_is_cut_between_whole_clusters() {
    let limit = 200;
    let mark = format!("\n\n[cut: the rest of the brief did not fit in {limit} characters]");
    let room = limit - mark.chars().count();
    // The text is longer than the limit at every level, so what is left is its head and the mark.
    let tail = "t".repeat(limit);
    hostile::each_cluster_at_the_cut(room, &tail, |what, line, kept| {
        let text = fit(limit, |_| line.to_string());
        assert_eq!(text, format!("{kept}{mark}"), "{what}");
        assert!(text.chars().count() <= limit, "{what}: {} letters", text.chars().count());
    });
}
