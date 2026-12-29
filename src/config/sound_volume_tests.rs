//! `notifications.sound_volume` (b2025): normal unless the file says another step, a word that is not one of the three is a mistake of the file, one key in the
//! `[notifications]` table when the setting writes it, and documented in the reference and in the template with the same default. The tones that are off in the
//! grid stay off at every volume: the volume is how loud a tone is, not whether it plays.

use super::*;
use crate::config_edit::{Pick, apply};

#[test]
fn it_is_normal_unless_the_file_says_quiet_or_loud() {
    assert_eq!(Config::default().notifications.sound_volume, SoundVolume::Normal);
    assert_eq!(Config::parse("").unwrap().notifications.sound_volume, SoundVolume::Normal);
    assert_eq!(Config::parse("[notifications]\nbell = false\n").unwrap().notifications.sound_volume, SoundVolume::Normal, "a table that does not say it keeps the default");
    for volume in SoundVolume::ALL {
        let read = Config::parse(&format!("[notifications]\nsound_volume = \"{}\"\n", volume.word())).unwrap().notifications.sound_volume;
        assert_eq!(read, volume);
    }
}

#[test]
fn a_word_that_is_not_one_of_the_three_is_a_mistake_of_the_file() {
    for word in ["silent", "Loud", "LOUD", "", "louder", "11", "mute"] {
        assert!(Config::parse(&format!("[notifications]\nsound_volume = \"{word}\"\n")).is_err(), "{word:?}");
    }
    assert!(Config::parse("[notifications]\nsound_volume = true\n").is_err());
    assert!(Config::parse("[notifications]\nsound_volume = 0.5\n").is_err());
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("sound_volume")).count()
}

#[test]
fn the_setting_writes_one_key_in_the_notifications_table_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\n\n[notifications]\nbell = false\ndone_sound = true\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::SoundVolume(SoundVolume::Loud).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.notifications.sound_volume, SoundVolume::Loud);
        assert_eq!(config.notifications.bell, before.notifications.bell, "the other keys of the table are as they were");
        assert_eq!(config.notifications.done_sound, before.notifications.done_sound, "a tone that is on stays on and one that is off stays off");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        let back = apply(&text, &Pick::SoundVolume(SoundVolume::Quiet).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().notifications.sound_volume, SoundVolume::Quiet);
        assert_eq!(keys(&back), 1, "the same key is changed in place");
    }
}

#[test]
fn the_three_steps_are_in_order_and_normal_is_the_tone_that_there_always_was() {
    let gains = SoundVolume::ALL.map(SoundVolume::gain);
    assert!(gains[0] < gains[1] && gains[1] < gains[2], "quiet, normal, loud: {gains:?}");
    assert_eq!(SoundVolume::Normal.gain(), 1.0, "the default is the tone as it was, to the last sample");
    assert_eq!(SoundVolume::default(), SoundVolume::Normal);
}

#[test]
fn a_tone_that_is_off_in_the_grid_stays_off_at_every_volume() {
    use grid::{State, Way};
    for volume in SoundVolume::ALL {
        let mut config = Config::default();
        config.notifications.sound_volume = volume;
        for state in [State::Working, State::Needs, State::Error, State::Done] {
            assert!(!grid::fires(state, Way::Sound, &config), "{state:?} at {volume:?}: every tone is off until the grid says so");
        }
        config.notifications.done_sound = true;
        assert!(grid::fires(State::Done, Way::Sound, &config), "and the one that is on plays at {volume:?}");
    }
}

#[test]
fn the_reference_and_the_template_say_the_key() {
    // b2336 put `focus_mute` between the two keys in the row; the fact the pin holds is that the row names `sound_volume`.
    assert!(crate::testkit::tree::read("docs/REFERENCE.md").contains("`done_sound`, `focus_mute`, `sound_volume`"), "docs/REFERENCE.md names the key in the row of [notifications]");
    assert!(crate::testkit::tree::read("docs/REFERENCE.md").contains("`sound_volume` is \"quiet\", \"normal\" or \"loud\""), "and says what its words are");
    assert!(!crate::testkit::tree::read("docs/REFERENCE.md").contains("there is no volume"), "the page no longer says that the tone has no volume");
    assert!(TEMPLATE.contains("# sound_volume = \"normal\""), "the template has the key, commented out, with today's word");
}
