//! What a reviewer wrote is cut to a length before it is put before an agent, and the cut is where a whole cluster ends: a flag, a family of emoji or
//! a letter with its accent is never left as the part of it that came first.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_note_that_is_cut_is_cut_where_a_whole_cluster_ends() {
    hostile::each_cluster_at_the_cut(MOST_NOTE_CHARS, " and the words that follow it", |what, line, kept| {
        assert_eq!(said(Some(line)), format!("{kept}\u{2026}"), "{what}");
    });
}

#[test]
fn a_note_that_fits_is_kept_whole_with_its_clusters() {
    let family = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
    let fits = format!("{}{family}", "x".repeat(MOST_NOTE_CHARS - family.chars().count()));
    assert_eq!(said(Some(&fits)), fits);
}
