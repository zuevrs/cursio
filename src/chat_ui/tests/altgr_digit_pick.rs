//! The digit keys pick a row of the question that waits from the field (`Control-1` to `Control-9`, and `Option-1` to `Option-9`): the digit key under AltGr of a PC keyboard types `{`, `[`, `]` or `#`
//! on the layouts that have those there, and that press is text, no row's (`field_keys::picks_row`). A Mac reads Control with Option and the digit as it always did.

use crate::chat_ui::field_keys::picks_row;
use gpui_kit::Keystroke;

fn press(text: &str) -> Keystroke {
    crate::testkit::keys::parse(text).expect("a key")
}

/// The press of the digit `key` under AltGr that types `typed`, as Windows tells it.
fn altgr(key: &str, typed: &str) -> Keystroke {
    let mut keys = press(&format!("ctrl-alt-{key}"));
    keys.key_char = Some(typed.to_string());
    keys
}

#[test]
fn the_digit_under_altgr_picks_no_row_of_the_question_that_waits_on_a_pc() {
    for pc in [true, false] {
        assert_eq!(picks_row(pc, &press("ctrl-3")), Some(2), "Control-3 is the third row (pc {pc})");
        assert_eq!(picks_row(pc, &press("alt-1")), Some(0), "Option-1 is the first row (pc {pc})");
        assert_eq!(picks_row(pc, &press("ctrl-shift-3")), None, "Shift is no part of it (pc {pc})");
        assert_eq!(picks_row(pc, &press("cmd-3")), None, "Command is no part of it (pc {pc})");
        assert_eq!(picks_row(pc, &press("ctrl-0")), None, "there is no tenth row (pc {pc})");
        assert_eq!(picks_row(pc, &press("ctrl-a")), None, "a letter is no row (pc {pc})");
    }
    // The 7 key under AltGr types `{` on a German keyboard: on a PC that is the brace and no row's; a Mac reads Control with Option and the digit as it always did.
    assert_eq!(picks_row(true, &altgr("7", "{")), None);
    assert_eq!(picks_row(false, &altgr("7", "{")), Some(6));
    // Control with Alt that type nothing are the chord, on both.
    assert_eq!(picks_row(true, &press("ctrl-alt-2")), Some(1));
    assert_eq!(picks_row(false, &press("ctrl-alt-2")), Some(1));
}
