//! What a plugin says over the window in a message (`ui.toast`) is a plugin's own words, so it is shown as the lines of a plugin's card are (`plugin_proto::shown`): none of the characters that turn a
//! line round is in the title, in the line under it or in the label of its button.

use super::*;

/// The nine characters that set a stretch of text to run the other way round, from `wire::is_turning`.
fn turning() -> Vec<char> {
    ('\u{2000}'..='\u{2fff}').filter(|ch| crate::wire::is_turning(*ch)).collect()
}

#[test]
fn the_title_the_line_under_it_and_the_button_of_a_message_have_none_of_the_characters_that_turn_the_text_round() {
    let turning = turning();
    assert_eq!(turning.len(), 9);
    for ch in turning {
        let mut toasts = Toasts::default();
        let action = ToastAction { label: format!("Un{ch}do"), command: "undo".to_string() };
        let id = toasts.offer("plug", "Plug", Level::Info, &format!("Saved{ch} it"), Some(&format!("3{ch} files")), Some(action), Instant::now()).expect("the message is let in");
        let toast = toasts.shown().iter().find(|toast| toast.id == id).expect("it stands");
        assert_eq!(toast.title, "Saved it", "{ch:?} in the title");
        assert_eq!(toast.sub.as_deref(), Some("3 files"), "{ch:?} in the line under it");
        assert_eq!(toast.action.as_ref().map(|action| action.label.as_str()), Some("Undo"), "{ch:?} in the label of the button");
        assert_eq!(toast.action.as_ref().map(|action| action.command.as_str()), Some("undo"), "the command is the plugin's, whole");
    }
}

#[test]
fn a_line_under_a_message_that_is_only_the_characters_that_turn_the_text_round_is_no_line() {
    let only: String = turning().into_iter().collect();
    let mut toasts = Toasts::default();
    let id = toasts.offer("plug", "Plug", Level::Info, "Saved", Some(&only), None, Instant::now()).expect("the message is let in");
    assert_eq!(toasts.shown().iter().find(|toast| toast.id == id).expect("it stands").sub, None);
}

#[test]
fn the_text_a_plugin_puts_over_the_window_is_cut_whole_as_it_was_where_nothing_turns_it_round() {
    assert_eq!(cut("  one \u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}  \nsecond line", 32), "one \u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}");
    // The count is of chars, and a joined emoji is three of them in one cluster: it is kept whole or left out, and never cut in two.
    assert_eq!(cut(&"\u{1f469}\u{200d}\u{1f4bb}".repeat(10), 4), "\u{1f469}\u{200d}\u{1f4bb}\u{2026}");
    assert_eq!(cut(&"\u{1f469}\u{200d}\u{1f4bb}".repeat(10), 3), "\u{2026}");
    assert_eq!(cut("", 10), "");
}
