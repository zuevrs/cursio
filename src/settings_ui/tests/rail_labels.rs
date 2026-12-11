//! The cut of the label of a page in the list of pages (`rail_label::words_to_fit`): for any room, in the words of each language, the label is whole where it fits, and where it does not it is
//! its longest start of whole words with an ellipsis after it. What a font makes of a label (how many points it is) is the window's to say; here the room is a count of letters, so that the
//! cut is asked what it does for every room there is.

use super::*;
use crate::graphemes;
use crate::i18n::Lang;
use crate::settings_ui::rail_label::words_to_fit;

/// The room as a count of letters: the stand-in for a width that is the same for any text.
fn letters(room: usize) -> impl Fn(&str) -> bool {
    move |text| text.chars().count() <= room
}

/// The starts of `title` that are whole words, the longest first, each with the ellipsis after it.
fn starts_of_whole_words(title: &str) -> Vec<String> {
    let mut starts: Vec<String> = title.match_indices(char::is_whitespace).map(|(at, _)| format!("{}\u{2026}", title[..at].trim_end())).filter(|start| start.chars().count() > 1).collect();
    starts.reverse();
    starts
}

#[test]
fn a_title_that_fits_is_whole_and_one_that_does_not_ends_at_a_whole_word_for_every_room_and_every_page_in_both_languages() {
    for language in [None, Some(Lang::Ru)] {
        let _speaking = language.map(crate::testkit::i18n::forced::speak);
        for page in Page::ALL {
            let title = page.title();
            let starts = starts_of_whole_words(title);
            for room in 0..=title.chars().count() + 1 {
                let cut = words_to_fit(title, letters(room));
                let what = format!("{language:?} {} ({title:?}) in {room} letters: {cut:?}", page.name());
                if title.chars().count() <= room {
                    assert_eq!(cut, title, "{what}: a title that fits is not touched");
                    continue;
                }
                match starts.iter().find(|start| start.chars().count() <= room) {
                    Some(longest) => assert_eq!(&cut, longest, "{what}: the longest start of whole words that fits"),
                    None => {
                        // Not even the first word and the ellipsis fit: its start by whole clusters, or the ellipsis alone.
                        let body = cut.strip_suffix('\u{2026}').unwrap_or_else(|| panic!("{what}: a cut ends in an ellipsis"));
                        assert!(title.starts_with(body) && graphemes::is_edge(title, body.len()), "{what}: the start of the first word, torn nowhere");
                        assert!(cut.chars().count() <= room.max(1), "{what}: and it fits, but for the ellipsis alone");
                    }
                }
            }
        }
    }
}

#[test]
fn a_word_that_is_wider_than_the_room_is_cut_between_whole_clusters_and_never_through_a_letter_and_its_accents() {
    // Four letters of two chars each (a letter and its accent): a cut between chars would leave an accent with no letter.
    let word = "e\u{301}e\u{301}e\u{301}e\u{301}";
    for room in 0..=word.chars().count() {
        let cut = words_to_fit(word, letters(room));
        let body = cut.strip_suffix('\u{2026}').unwrap_or(&cut);
        assert!(graphemes::is_edge(word, body.len()) && word.starts_with(body), "room {room}: {cut:?} is a start that tears no cluster");
        assert!(cut == word || cut.chars().count() <= room.max(1), "room {room}: {cut:?} fits");
    }
    assert_eq!(words_to_fit(word, letters(5)), "e\u{301}e\u{301}\u{2026}", "two whole letters and the ellipsis are what five chars hold");
}

#[test]
fn the_cut_is_the_one_that_every_line_of_words_has_so_a_comma_that_ended_the_last_word_is_not_left_before_the_ellipsis() {
    assert_eq!(words_to_fit("Keys, bindings and more", letters(12)), "Keys\u{2026}", "the comma goes with the cut");
    assert_eq!(words_to_fit("Keys, bindings and more", letters(15)), "Keys, bindings\u{2026}", "a comma inside what is kept stays");
}
