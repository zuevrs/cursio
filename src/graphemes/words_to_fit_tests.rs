//! The cut at the end of a word (`words_to_fit`) that a line of words gets where it has less room than it needs: whole words and the mark, or nothing at all.
use super::*;

const MARK: &str = "\u{2026}";

/// A room of `room` letters, each one cell wide: the stand-in for a measure of the drawn text.
fn room(room: usize) -> impl Fn(&str) -> bool {
    move |text: &str| text.chars().count() <= room
}

#[test]
fn a_line_that_fits_is_kept_whole_and_one_that_does_not_ends_at_a_word() {
    let words = "Don't prompt for permissions, deny if not pre-approved";
    assert_eq!(words_to_fit(words, room(60)).as_deref(), Some(words));
    // The room holds `Don't prompt for permissions, deny if not pre-appro`: the cut goes back to the word before the one that was torn, and no word is left half.
    assert_eq!(words_to_fit(words, room(50)).as_deref(), Some(format!("Don't prompt for permissions, deny if not{MARK}").as_str()));
    assert_eq!(words_to_fit("Propose a plan before changing anything.", room(30)).as_deref(), Some(format!("Propose a plan before{MARK}").as_str()));
    assert_eq!(words_to_fit("Propose a plan before changing anything.", room(22)).as_deref(), Some(format!("Propose a plan before{MARK}").as_str()), "as long as the mark fits with it");
    assert_eq!(words_to_fit("Propose a plan before changing anything.", room(21)).as_deref(), Some(format!("Propose a plan{MARK}").as_str()), "and one word less where it does not");
}

#[test]
fn the_comma_that_ended_the_last_word_is_not_left_before_the_mark() {
    assert_eq!(words_to_fit("Don't prompt for permissions, deny if not", room(30)).as_deref(), Some(format!("Don't prompt for permissions{MARK}").as_str()));
    assert_eq!(words_to_fit("Edits first: then the rest", room(14)).as_deref(), Some(format!("Edits first{MARK}").as_str()));
    assert_eq!(words_to_fit("Run it \u{2014} now", room(9)).as_deref(), Some(format!("Run it{MARK}").as_str()));
}

#[test]
fn a_first_word_that_is_wider_than_the_room_and_a_text_of_one_word_have_no_cut_at_a_word() {
    assert_eq!(words_to_fit("Supercalifragilistic words", room(10)), None, "the caller keeps the cut of its layout");
    assert_eq!(words_to_fit("Supercalifragilistic", room(10)), None);
    assert_eq!(words_to_fit("", room(0)).as_deref(), Some(""), "nothing fits anywhere");
    assert_eq!(words_to_fit("  leading", room(3)), None, "space before the first word is no word to end at");
}

#[test]
fn a_measure_that_is_not_a_count_decides_where_the_words_end() {
    // `i` and `l` are narrow, `m` and `w` wide: the same count of letters is another width, and the cut follows the width.
    let width = |text: &str| text.chars().map(|letter| if "il".contains(letter) { 1.0 } else if "mw".contains(letter) { 3.0 } else { 2.0 }).sum::<f32>();
    let fits = |text: &str| width(text) <= 30.0;
    let narrow = words_to_fit("lilli lilli lilli lilli lilli", fits).expect("a cut");
    let wide = words_to_fit("mmmm mmmm mmmm mmmm mmmm", fits).expect("a cut");
    assert_eq!((narrow.as_str(), wide.as_str()), (format!("lilli lilli lilli lilli{MARK}").as_str(), format!("mmmm mmmm{MARK}").as_str()));
}

#[test]
fn every_cut_of_the_hostile_corpus_is_whole_clusters() {
    // A word that is a cluster and the letters before it, then more words: the cut is at the end of a word, so no cluster is torn at any room, and a room that holds the first word whole keeps it.
    crate::testkit::hostile::each_cluster_at_the_cut(12, " and more words", |what, line, _kept| {
        let first = line.split(' ').next().expect("a word");
        for room_for in [1usize, 3, 8, 12, 20, 40] {
            let cut = words_to_fit(line, room(room_for));
            if let Some(cut) = &cut {
                let body = cut.strip_suffix(MARK).unwrap_or(cut);
                assert!(line.starts_with(body), "{what}: {cut:?} is a start of {line:?}");
                assert!(is_edge(line, body.len()), "{what}: {cut:?} does not tear a cluster of {line:?}");
            }
            if first.chars().count() + 1 <= room_for && room_for < line.chars().count() {
                assert!(cut.is_some_and(|cut| cut.starts_with(first)), "{what}: a room of {room_for} holds the first word {first:?} whole");
            }
        }
    });
}
