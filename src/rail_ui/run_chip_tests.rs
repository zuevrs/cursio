//! The chip of a run in the Automations card is a dot and a word. The dot is a MARK and takes `tone` (`waiting` and `done` are made to be seen at 3 to 1); the word is
//! READ and takes `word_tone` (`warn` and `ok`, at 4.5 to 1). They were one `tone`, so `Needs you` was said in the dot's orange. The chip is read here from the parts that
//! the card draws it with (`state_chip`, `state_dot`), for each state of a run as `run_row` gives it (the run's own look and words), so that a change of the ink that the chip
//! or its dot is given fails here. `look_rules` refuses a dot's colour to `text_color`.
//!
//! What the word is read at is what the chip's fill lets it be: the fill is the picked step of the well (`design::selected`), which is darker than the surfaces that
//! `warn`, `ok` and `danger` are made readable on. In every scheme but Cursio Light that is 5.3 to 1 or better; in Cursio Light it is 3.8 to 4.0 for all three words
//! (the dot's colours read 2.6 there), so the word is held to what it can be: better than its dot, and at least the 3 to 1 that a mark has.

use super::*;
use crate::runs::Status as RunStatus;
use crate::theme::{Appearance, contrast, schemes};
use gpui_kit::{Fill, StyleRefinement};

/// What a mark is seen at (WCAG 1.4.11): the least that the dot of the same state is held to.
const MARKS: f32 = 3.0;

/// Every state a run has.
const STATES: [RunStatus; 6] = [RunStatus::NeedsYou, RunStatus::Done, RunStatus::Failed, RunStatus::TimedOut, RunStatus::Running, RunStatus::Skipped];

/// What a part was told, to read it back.
fn told(mut part: gpui_kit::Div) -> StyleRefinement {
    part.style().clone()
}

/// A run in a state, as the card is given it.
fn run_of(status: RunStatus) -> Row {
    Row { machine: None, run: 1, title: "Nightly".to_string(), status, reason: String::new(), when: String::new(), seats: Vec::new() }
}

#[test]
fn the_word_of_a_chip_is_in_warn_for_a_run_that_needs_the_person_in_ok_for_one_that_is_done_and_in_the_colour_of_its_dot_for_the_rest() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let name = scheme.name;
        for (status, word) in [
            (RunStatus::NeedsYou, theme.warn),
            (RunStatus::Done, theme.ok),
            (RunStatus::Failed, theme.danger),
            (RunStatus::TimedOut, theme.danger),
            (RunStatus::Running, theme.working()),
            (RunStatus::Skipped, theme.working()),
        ] {
            let row = run_of(status);
            let chip = told(state_chip(row.look(), row.chip(), &theme));
            assert_eq!(chip.text.color, Some(word), "{name}: the word of the chip of a run that is {status:?}");
        }
        let waits = told(state_chip(run_of(RunStatus::NeedsYou).look(), "Needs you", &theme));
        assert_ne!(waits.text.color, Some(theme.waiting), "{name}: `waiting` is the colour of a dot and is not said in words");
    }
}

#[test]
fn the_dot_of_a_chip_is_a_mark_and_keeps_the_colours_of_a_dot() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let name = scheme.name;
        for (status, dot) in [
            (RunStatus::NeedsYou, theme.waiting),
            (RunStatus::Done, theme.done),
            (RunStatus::Failed, theme.danger),
            (RunStatus::TimedOut, theme.danger),
            (RunStatus::Running, theme.working()),
            (RunStatus::Skipped, theme.working()),
        ] {
            let style = told(state_dot(run_of(status).look(), &theme));
            assert_eq!(style.background, Some(Fill::from(dot)), "{name}: the dot of the chip of a run that is {status:?}");
        }
    }
}

#[test]
fn the_word_of_a_chip_reads_better_than_its_dot_would_and_at_least_as_a_mark_is_seen_on_the_fill_of_the_chip_in_every_scheme() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let ground = design::selected(&theme, Tone::Sunken);
        for status in STATES {
            let row = run_of(status);
            let chip = told(state_chip(row.look(), row.chip(), &theme));
            assert_eq!(chip.background, Some(Fill::from(ground)), "{}: the chip is the picked step of the well", scheme.name);
            let word = chip.text.color.expect("a chip has an ink");
            let (words, dots) = (contrast(word, ground), contrast(tone(row.look(), &theme), ground));
            assert!(words >= dots, "{}: the word of a run that is {status:?} reads {words:.2} to 1 and its dot's colour {dots:.2}", scheme.name);
            assert!(words >= MARKS, "{}: the word of a run that is {status:?} reads {words:.2} to 1, under the {MARKS} that a mark has", scheme.name);
        }
    }
}

#[test]
fn in_cursio_light_the_chip_of_a_run_that_needs_the_person_is_in_the_deeper_amber_and_reads_better_than_the_dots_orange_did() {
    let light = Theme::new(Appearance::Light);
    let ground = design::selected(&light, Tone::Sunken);
    let ink = told(state_chip(run_of(RunStatus::NeedsYou).look(), "Needs you", &light)).text.color.expect("a chip has an ink");
    assert!(ink.l < light.waiting.l, "deeper than the dot on a light ground: {} against {}", ink.l, light.waiting.l);
    let (words, dot) = (contrast(ink, ground), contrast(light.waiting, ground));
    assert!(words >= dot + 1.0, "the word reads {words:.2} to 1 on the chip and the dot's orange read {dot:.2}");
}
