//! What the empty field says by what the Thread is doing (`cards::field_words`, his A964d: the follow-up input of Cursor says how the next message goes): the first message keeps
//! the words of what the field is for, and after it the field says `Send follow-up`, or `Steer without interrupting` while the agent works and the message is taken into the turn.
//! The words stay whole at every width, as `hint_words` keeps them: the short forms are for a field that has no room for the whole ones. Pure: what a window says is in
//! `window_tests/field_words_window.rs`.

use crate::chat_ui::cards::{field_words, hint_words};
use crate::chat_ui::narrow::{class_of_thread, margin, Class};

/// How wide the new words are in the system font at the Thread's size (`PROSE`, 15 points), measured with CoreText (`NSFont.systemFont(ofSize: 15)`), as the table of
/// `narrow_rules.rs` measures the words of the first message. The test platform of the window tests measures every letter alike, so the table is here and the test is a pure one.
const WIDTHS: [(&str, f32); 4] = [("Send follow-up", 103.6), ("Steer without interrupting", 175.7), ("Steer", 36.6), ("Follow up", 65.3)];

/// The room that the words have in a Thread `width` points wide (the card less the margin of the column at each side, the words 12 from its left edge and 8 from its right).
fn room(width: f32) -> f32 {
    width - 2.0 * margin(class_of_thread(width)) - 20.0
}

#[test]
fn the_field_says_how_the_next_message_goes() {
    // (history, working, steers) -> the words in a class that has room for them whole.
    let first = "Ask anything, @ for files, / for commands";
    let table = [
        // The first message of a Thread: what the field is for, as it always said.
        (false, false, false, first),
        // A Thread that has history, with no turn at work: a follow-up.
        (true, false, false, "Send follow-up"),
        // A turn at work, and the key that steers takes the message into it.
        (true, true, true, "Steer without interrupting"),
        // A turn at work, and the message would only wait for the turn to end.
        (true, true, false, "Send follow-up"),
    ];
    for (history, working, steers, words) in table {
        assert_eq!(field_words(history, working, steers, true, true, Class::Wide), words, "history {history}, working {working}, steers {steers}");
    }
}

#[test]
fn the_words_of_a_turn_at_work_do_not_wait_for_a_message_to_be_in_the_thread() {
    // The agent can be at work before a word of the person's is in the Thread (a session that was opened at work): the field says how a message goes all the same.
    assert_eq!(field_words(false, true, true, false, false, Class::Wide), "Steer without interrupting");
    assert_eq!(field_words(false, true, false, false, false, Class::Wide), "Send follow-up");
}

#[test]
fn a_steer_is_only_said_where_the_agent_works() {
    // `steers` is what the key does with a turn at work (`send_ways::ways`); with no turn there is nothing to steer, whatever it says.
    for class in [Class::Wide, Class::Medium, Class::Small, Class::Tiny] {
        assert_ne!(field_words(true, false, true, true, true, class), "Steer without interrupting", "{class:?}");
        assert_ne!(field_words(true, false, true, true, true, class), "Steer", "{class:?}");
    }
}

#[test]
fn a_field_with_no_room_for_the_whole_words_says_the_short_ones() {
    // The words are whole or short and never cut: Medium and Wide have room for the whole ones (the field of a Medium pane is 254 points and more), a Small and a Tiny pane
    // say `Steer` and `Follow up`.
    for class in [Class::Wide, Class::Medium] {
        assert_eq!(field_words(true, true, true, true, true, class), "Steer without interrupting", "{class:?}");
        assert_eq!(field_words(true, false, false, true, true, class), "Send follow-up", "{class:?}");
    }
    for class in [Class::Small, Class::Tiny] {
        assert_eq!(field_words(true, true, true, true, true, class), "Steer", "{class:?}");
        assert_eq!(field_words(true, true, false, true, true, class), "Follow up", "{class:?}");
        assert_eq!(field_words(true, false, false, true, true, class), "Follow up", "{class:?}");
    }
}

#[test]
fn the_first_message_has_the_words_it_always_had_in_every_class() {
    for class in [Class::Wide, Class::Medium, Class::Small, Class::Tiny] {
        for (commands, files) in [(false, false), (true, false), (false, true), (true, true)] {
            assert_eq!(field_words(false, false, false, commands, files, class), hint_words(commands, files, class), "{class:?}, commands {commands}, files {files}");
        }
    }
}

#[test]
fn the_new_words_are_never_cut_mid_letter() {
    // From the narrowest Thread whose field has room for the fewest words to one far wider than the column, whatever the Thread is doing: what the field says fits what it has.
    for (history, working, steers) in [(true, false, false), (true, true, true), (true, true, false)] {
        for width in (141..=1200).map(|n| n as f32) {
            let words = field_words(history, working, steers, true, true, class_of_thread(width));
            let wide = WIDTHS
                .iter()
                .find(|(known, _)| *known == words)
                .map(|(_, wide)| *wide)
                .unwrap_or_else(|| panic!("the field says `{words}`, which has no measured width: measure it and add it to WIDTHS"));
            assert!(
                wide <= room(width),
                "a Thread of {width} points (working {working}, steers {steers}) says `{words}`, {wide} points, where the field has room for {}",
                room(width)
            );
        }
    }
}
