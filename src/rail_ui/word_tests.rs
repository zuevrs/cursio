//! How an agent stands is told in a colour twice. `tone` is the colour of a DOT, a ring and a fill: `waiting` and `done` are made to be seen at 3 to 1
//! on what they lie on. A state word of a row, a card or a tip is READ, at 4.5 to 1, and says it in the words' own two, `warn` and `ok`
//! (`word_tone`). In Cursio Light the dots read 3.4 to 3.8 on the pane and the sidebar, and the words in them were hard to read. The three other looks are
//! one colour for both. `look_rules` refuses a dot's colour to `text_color`, so a new line of words is right by taking `word_tone`.

use super::*;
use crate::theme::{Appearance, contrast, over, schemes, to_hsla};

/// What a word is read at (WCAG 1.4.3): the least of the floors for text, and the size of a state word does not lower it.
const WORDS: f32 = 4.5;

/// Every scheme there is, as it is named in the picker.
fn looks() -> Vec<(&'static str, Theme)> {
    schemes::all().iter().map(|scheme| (scheme.name, Theme::from_scheme(scheme))).collect()
}

#[test]
fn what_waits_and_what_is_done_are_said_in_warn_and_ok_in_words_and_in_waiting_and_done_in_a_mark_and_the_rest_in_one_colour() {
    for (name, theme) in looks() {
        assert_eq!(word_tone(Look::Waiting, &theme), theme.warn, "{name}: an agent that asks is in `warn` in words");
        assert_eq!(word_tone(Look::Done, &theme), theme.ok, "{name}: an agent that is done is in `ok` in words");
        assert_eq!(tone(Look::Waiting, &theme), theme.waiting, "{name}: and in `waiting` in its dot");
        assert_eq!(tone(Look::Done, &theme), theme.done, "{name}: and in `done` in its dot");
        for look in [Look::Working, Look::Error, Look::Idle] {
            assert_eq!(word_tone(look, &theme), tone(look, &theme), "{name}: {look:?} is the one colour for a word and for a mark");
        }
    }
}

#[test]
fn the_words_of_a_state_are_read_on_the_grounds_that_a_card_a_row_and_a_tip_stand_on_in_every_scheme() {
    for (name, theme) in looks() {
        let pane = to_hsla(theme.term.bg);
        for (ground_name, ground) in [("the pane", pane), ("the sidebar", theme.sidebar), ("the sheet", theme.overlay), ("a card", over(theme.card, pane))] {
            for look in [Look::Waiting, Look::Done, Look::Error] {
                let seen = contrast(over(word_tone(look, &theme), ground), ground);
                assert!(seen >= WORDS, "{name}: the words of {look:?} on {ground_name} read {seen:.2} to 1 and words need {WORDS}");
            }
        }
    }
}

#[test]
fn in_cursio_light_the_state_word_of_an_agent_that_asks_is_the_deeper_amber_and_its_dot_is_still_the_orange() {
    let light = Theme::new(Appearance::Light);
    let (word, dot) = (word_tone(Look::Waiting, &light), tone(Look::Waiting, &light));
    assert_ne!(word, dot, "a word and a dot are two colours for what waits");
    assert!(word.l < dot.l, "the word is the deeper of the two on the light ground: {} against {}", word.l, dot.l);
    let ground = to_hsla(light.term.bg);
    assert!(contrast(word, ground) >= WORDS, "the word reads on the pane: {}", contrast(word, ground));
}

/// The heads over the parts of a card are sentence case, as the heads of every other card of the window are: `Asked`,
/// `Needs you · 2 of 5`. They were shouted in capitals (`ASKED`, `SUBAGENTS · 2 at work`, `WAITING FOR YOU`), and an agent that does its
/// turn was at work here and working everywhere else.
#[test]
fn the_heads_are_sentence_case_and_say_working() {
    let source = std::fs::read_to_string(crate::words_test::root().join("src/rail_ui.rs")).expect("the source of the rail's own card");
    let shouted: Vec<String> = crate::words_test::literals(&crate::words_test::without_test_items(&source))
        .into_iter()
        .filter(|lit| {
            // A head is capitals and then a space or the end (`ASKED`, `WAITING FOR YOU . 2`); `CURSIO_RAIL_PANELS` is the name of a variable.
            let capitals = lit.text.chars().take_while(|c| c.is_ascii_uppercase()).count();
            let after: String = lit.text.chars().skip(capitals).take(1).collect();
            capitals >= 4 && (after.is_empty() || after == " ")
        })
        .map(|lit| format!("line {}: {}", lit.line, lit.text))
        .collect();
    assert!(shouted.is_empty(), "a head of the card is in capitals: {shouted:?}");
    // MENDED to the new fact (his A991g): the head `Agents · 2 working` over the helpers' block is gone; the one row over the helpers says `3 helpers done`, and it is
    // pinned by `rail::kids_words` in `src/rail/helpers_row_tests.rs`.
    // The head says `Needs you`, as the rest of the window names an agent that waits for the person; it was `Waiting for you`.
    assert_eq!(waiting_head(Some((2, 5)), 4), "Needs you \u{b7} 2 of 5");
    assert_eq!(waiting_head(None, 3), "Needs you \u{b7} 3");
}
