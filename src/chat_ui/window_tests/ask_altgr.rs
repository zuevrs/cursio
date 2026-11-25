//! The AltGr key of a PC keyboard under a question that waits (`field_keys::altgr_types`): the character that it types (`#` under the 2 key of a French keyboard, `{` under the 7 of a German one)
//! is the person's words and ticks no row, where Control and the digit tick one.

use super::ask_attach::asked;
use super::*;
use crate::keymap::windows::as_a_pc;

/// A question of three rows to tick, and a row for words.
fn parts() -> Event {
    Event::Ask {
        id: 53,
        what: AskKind::Question,
        title: "Which of these do you want?".into(),
        details: vec![],
        offers: vec!["ALPHA".into(), "BRAVO".into(), "CHARLIE".into()],
        shape: chat::Shape { multi: true, free: Some("Other (type your own)".into()), ..chat::Shape::default() },
    }
}

#[gpui_kit::test]
fn a_character_that_altgr_types_ticks_no_row_and_goes_to_the_words_of_the_message_on_a_pc(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, parts());
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        as_a_pc(|| window.press("ctrl-alt-2->#", cx));
        window.render_frame(cx);
        assert!(view.read(cx).ask.draft.picks.is_empty(), "the 2 key under AltGr types `#`: it does not tick the second row: {:?}", view.read(cx).ask.draft.picks);
        assert_eq!(view.read(cx).composer.read(cx).value().as_ref(), "#", "the character is the first of a message");
        assert!(said_so().is_empty(), "and nothing was answered: {:?}", said_so());
    })
    .unwrap();
}

#[gpui_kit::test]
fn control_and_a_digit_still_tick_that_row_on_a_pc(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, parts());
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        as_a_pc(|| window.press("ctrl-2", cx));
        window.render_frame(cx);
        assert_eq!(view.read(cx).ask.draft.picks, [1], "Control-2 ticks the second row");
        assert_eq!(view.read(cx).composer.read(cx).value().as_ref(), "", "and writes nothing");
    })
    .unwrap();
}
