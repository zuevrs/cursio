//! The sound of each state (`notifications.working_tone` and the three like it, b3507): the one that the state always had unless the file says another of the eight, a word that is not one of the
//! eight is a mistake of the file, one key in the `[notifications]` table when the setting writes it, and documented in the reference and in the template with the same defaults.

use super::*;
use crate::config::grid::{STATES, State};
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// The pick of Settings that writes the key of this state.
fn pick_of(state: State, tone: SoundTone) -> Pick {
    match state {
        State::Working => Pick::WorkingTone(tone),
        State::Needs => Pick::NeedsTone(tone),
        State::Error => Pick::ErrorTone(tone),
        State::Done => Pick::DoneTone(tone),
    }
}

#[test]
fn each_state_has_the_tone_that_it_always_had_unless_the_file_says_another() {
    assert_eq!(Config::default().notifications.tones(), [SoundTone::Tick, SoundTone::Rise, SoundTone::Fall, SoundTone::Bell], "working, needs, error and done");
    for state in STATES {
        assert_eq!(Config::default().notifications.tone_of(state), SoundTone::default_of(state), "{state:?}");
        assert_eq!(Config::parse("").unwrap().notifications.tone_of(state), SoundTone::default_of(state), "{state:?}: no file");
        assert_eq!(Config::parse("[notifications]\nbell = false\n").unwrap().notifications.tone_of(state), SoundTone::default_of(state), "{state:?}: a table that does not say it keeps the default");
    }
}

#[test]
fn every_word_is_read_for_every_state_and_moves_that_state_only() {
    for state in STATES {
        for tone in SoundTone::ALL {
            let config = Config::parse(&format!("[notifications]\n{} = \"{}\"\n", grid::tone_key(state), tone.word())).unwrap();
            assert_eq!(config.notifications.tone_of(state), tone, "{state:?} {tone:?}");
            for other in STATES.into_iter().filter(|other| *other != state) {
                assert_eq!(config.notifications.tone_of(other), SoundTone::default_of(other), "{other:?} keeps its own when {state:?} says {tone:?}");
            }
        }
    }
}

#[test]
fn a_word_that_is_not_one_of_the_eight_is_a_mistake_of_the_file() {
    for state in STATES {
        let key = grid::tone_key(state);
        for word in ["ding", "Bell", "BELL", "", "beep", "11", "none"] {
            assert!(Config::parse(&format!("[notifications]\n{key} = \"{word}\"\n")).is_err(), "{key} = {word:?}");
        }
        assert!(Config::parse(&format!("[notifications]\n{key} = true\n")).is_err());
        assert!(Config::parse(&format!("[notifications]\n{key} = 1\n")).is_err());
    }
}

#[test]
fn the_key_of_a_state_is_its_word_and_tone_and_the_eight_words_are_all_different() {
    for state in STATES {
        assert_eq!(grid::tone_key(state), format!("{}_tone", state.word()));
    }
    let mut words: Vec<&str> = SoundTone::ALL.iter().map(|tone| tone.word()).collect();
    words.sort_unstable();
    words.dedup();
    assert_eq!(words.len(), 8, "{words:?}");
}

/// How many lines of the file are this key itself (a line of the template that is commented out is not).
fn keys(text: &str, key: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with(key)).count()
}

#[test]
fn the_setting_writes_one_key_in_the_notifications_table_and_nothing_else_moves() {
    for state in STATES {
        let key = grid::tone_key(state);
        for start in [TEMPLATE, "theme = \"dark\"\n\n[notifications]\nbell = false\ndone_sound = true\n\n[terminal]\nscrollback = 5000\n"] {
            let before = Config::parse(start).unwrap();
            let text = apply(start, &pick_of(state, SoundTone::Knock).changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            assert_eq!(config.notifications.tone_of(state), SoundTone::Knock, "{state:?}");
            for other in STATES.into_iter().filter(|other| *other != state) {
                assert_eq!(config.notifications.tone_of(other), before.notifications.tone_of(other), "{other:?} is as it was");
            }
            assert_eq!(config.notifications.bell, before.notifications.bell, "the other keys of the table are as they were");
            assert_eq!(config.notifications.done_sound, before.notifications.done_sound, "a tone that is on stays on and one that is off stays off");
            assert_eq!(config.notifications.sound_volume, before.notifications.sound_volume, "and so is the volume");
            assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
            assert_eq!(keys(&text, key), 1, "one key is written, never two:\n{text}");
            let back = apply(&text, &pick_of(state, SoundTone::Trill).changes()).unwrap();
            assert_eq!(Config::parse(&back).unwrap().notifications.tone_of(state), SoundTone::Trill);
            assert_eq!(keys(&back, key), 1, "the same key is changed in place");
        }
    }
}

#[test]
fn the_reference_and_the_template_say_the_keys_with_the_same_defaults() {
    for state in STATES {
        let key = grid::tone_key(state);
        assert!(REFERENCE.contains(&format!("`{key}`")), "docs/REFERENCE.md names {key}");
        let line = format!("# {key} = \"{}\"", SoundTone::default_of(state).word());
        assert!(TEMPLATE.contains(&line), "the template has the key, commented out, with today's word: {line}");
    }
    for tone in SoundTone::ALL {
        assert!(REFERENCE.contains(&format!("\"{}\"", tone.word())), "the reference names the word {}", tone.word());
    }
}
