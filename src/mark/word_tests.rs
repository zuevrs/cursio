//! A status has two colours, as everything that says how an agent stands has: the colour of its DOT (`colour`: `waiting` and `done` are made to be seen
//! at 3 to 1 on what they lie on) and the colour of the WORDS that say the same (`word_colour`: `warn` and `ok`, read at 4.5 to 1). The second line of a
//! vertical tab was in the first, and in Cursio Light that read 3.4 to 1 on the sidebar. A failure's red and the colour of work are made to be read
//! already, so for them the two are one. `look_rules` refuses `colour` to `text_color`, so a new line of words is right by taking `word_colour`.

use super::*;
use crate::theme::{Appearance, Theme, contrast, over, schemes, to_hsla};

/// What a word is read at (WCAG 1.4.3): the least of the floors for text, and the size of a state word does not lower it.
const WORDS: f32 = 4.5;

/// Every kind of status there is (`Limit`, the amber of a failure that ends by itself, was added with `fix186` t1: its words are `warn`, as those of waiting).
const ALL: [Status; 5] = [Status::Needs, Status::Failed, Status::Limit, Status::Unseen, Status::Working];

#[test]
fn what_asks_and_what_finished_unseen_are_in_warn_and_ok_in_words_and_in_waiting_and_done_in_a_dot_and_a_failure_and_work_in_one_colour() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let name = scheme.name;
        assert_eq!(Status::Needs.word_colour(theme), theme.warn, "{name}: what asks is in `warn` in words");
        assert_eq!(Status::Unseen.word_colour(theme), theme.ok, "{name}: what finished while the person was away is in `ok` in words");
        assert_eq!(Status::Needs.colour(theme), theme.waiting, "{name}: and in `waiting` in its dot");
        assert_eq!(Status::Unseen.colour(theme), theme.done, "{name}: and in `done` in its dot");
        assert_eq!(Status::Failed.word_colour(theme), theme.danger, "{name}: a failure is in `danger` in words");
        assert_eq!(Status::Failed.colour(theme), theme.failed_mark(), "{name}: and its dot is the vivid red of a mark, which is read at 3 : 1, where the words are the pale red read at 4.5 : 1");
        assert_eq!(Status::Working.word_colour(theme), Status::Working.colour(theme), "{name}: work is the one colour for a word and for a mark");
        for status in [Status::Needs, Status::Unseen] {
            assert_ne!(status.word_colour(theme), status.colour(theme), "{name}: {status:?} has a colour of its own for words");
        }
    }
}

#[test]
fn the_words_of_every_status_are_read_on_the_pane_the_sidebar_the_sheet_and_a_card_in_every_scheme() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let pane = to_hsla(theme.term.bg);
        for (ground_name, ground) in [("the pane", pane), ("the sidebar", theme.sidebar), ("the sheet", theme.overlay), ("a card", over(theme.card, pane))] {
            for status in ALL {
                let seen = contrast(over(status.word_colour(theme), ground), ground);
                assert!(seen >= WORDS, "{}: the words of {status:?} on {ground_name} read {seen:.2} to 1 and words need {WORDS}", scheme.name);
            }
        }
    }
}

#[test]
fn in_cursio_light_the_words_of_what_asks_are_the_deeper_amber_and_read_on_the_sidebar_where_the_dots_orange_does_not() {
    let light = Theme::new(Appearance::Light);
    let (word, dot) = (Status::Needs.word_colour(light), Status::Needs.colour(light));
    assert!(word.l < dot.l, "the words are the deeper of the two on the light ground: {} against {}", word.l, dot.l);
    let (words, dots) = (contrast(word, light.sidebar), contrast(dot, light.sidebar));
    assert!(words >= WORDS, "the words read on the sidebar: {words:.2} to 1");
    assert!(dots < WORDS, "the dot's orange is a mark, made to be seen at 3 to 1 and not to be read: {dots:.2} to 1");
}
