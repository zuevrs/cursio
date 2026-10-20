//! A card of the footer that is open while the look of the window changes (the card of `Undo off`, the popover of the Tools chip). The
//! ground of a menu follows the look at once, so words that kept the look of the moment the card opened were white on a white card.

use super::super::cursor::tools_row;
use super::super::view_strips::quiet_row;
use super::*;
use crate::chat::{Event, How, Quiet, QuietKey};

/// What the engine says when the folder is too big for undo to keep it, as the card of `Undo off` says it.
fn undo_off() -> Quiet {
    Quiet {
        word: "Undo off".into(),
        reason: "This folder has more than 50000 files, which is too many for undo to keep.".into(),
        what_to_do: "Open the Thread in a smaller folder.".into(),
        details: "To keep more, raise checkpoints_max_files in the config file.".into(),
    }
}

/// A short turn, with `Undo off` said before it.
fn a_turn_with_undo_off() -> Vec<Event> {
    vec![
        Event::Quiet { key: QuietKey::Undo, quiet: Some(undo_off()) },
        Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done, nothing was left over.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// A row of a card that was built in one look is drawn in the look that the window has by the next frame: the row is the one the menu keeps and
/// asks again for, so it must read the look afresh each time it is asked and not keep the one it was built in. The ink of the card, the colour
/// that its words take where they name none, is the plain one of the look.
#[gpui_kit::test]
fn a_row_of_a_card_that_was_opened_in_one_look_is_drawn_in_the_next_one_when_the_look_changes(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_with_undo_off());
    let (dark, light) = (Theme::new(Appearance::Dark), Theme::new(Appearance::Light));
    assert_ne!(dark.text, light.text, "the two looks have two plain inks, or this proves nothing");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.set_theme(dark, cx));
        let live = view.read(cx).card_theme.clone();
        let (quiet, tools) = (quiet_row(undo_off(), "chat-footer-undo".into(), live.clone()), tools_row(vec!["cursio".into()], live));
        assert_eq!(quiet(window, cx).style().text.color, Some(dark.text), "the card of a quiet word, opened in Dark");
        assert_eq!(tools(window, cx).style().text.color, Some(dark.text), "the Tools popover, opened in Dark");
        view.update(cx, |view, cx| view.set_theme(light, cx));
        assert_eq!(quiet(window, cx).style().text.color, Some(light.text), "the same row, asked again after the look changed to Light");
        assert_eq!(tools(window, cx).style().text.color, Some(light.text), "the same popover row, asked again after the look changed to Light");
        view.update(cx, |view, cx| view.set_theme(dark, cx));
        assert_eq!(quiet(window, cx).style().text.color, Some(dark.text), "and back to Dark");
    })
    .unwrap();
}

/// A card that is open when the look changes stays open, says the same words, and the view has the new look for it to read.
#[gpui_kit::test]
fn the_card_that_is_open_when_the_look_changes_stays_open_with_its_words_and_the_view_keeps_the_look_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_with_undo_off());
    let light = Theme::new(Appearance::Light);
    handle
        .update(cx, |_, window, cx| {
            click_on(window, cx, "chat-footer-undo");
            let boxes = drawn_boxes(window, cx);
            assert!(boxes.contains_key("chat-footer-undo-reason"), "the card is open: {:?}", boxes.keys().collect::<Vec<_>>());
            view.update(cx, |view, cx| view.set_theme(light, cx));
            let after = drawn_boxes(window, cx);
            for part in ["chat-footer-undo-reason", "chat-footer-undo-todo", "chat-footer-undo-details"] {
                assert!(after.contains_key(part), "{part} is still drawn after the look changed: {:?}", after.keys().collect::<Vec<_>>());
            }
            assert_eq!(view.read(cx).card_theme.get(), light, "the look the card reads on each frame is the new one");
        })
        .unwrap();
}
