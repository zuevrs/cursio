//! The card that opens over the row of chips (`Files 2`, `Queue 2`, `Agents 2`, `Plan 3/7`) is a surface of its own, and a press on it is its own (b3889). It floats over the end
//! of the Thread, and a press on a part of it that has no control of its own (the room round its rows) went on to what lay under it: where that was a message of his, the press
//! also opened the message for editing and took the keyboard from the field. The card takes the press as the cards beside it do.

use super::edit_and_revert::{click_named, the_edit_of};
use super::scroll_scan::*;
use super::small_hands::press;
use super::*;
use gpui_kit::MouseButton;

const FILES: &str = "chat-foot-chip-files";
const PANE: (f32, f32) = (860.0, 700.0);

/// The reader goes up in steps of ten points until a message of his lies under the top edge of the card, which is the room round its rows and holds no control: the point
/// of the card's edge that is over that message and the name of its box, or none within `most` steps. Each step reads the frame that it draws.
fn up_until_the_card_is_over_his_words(opened: &Opened, cx: &mut TestAppContext, most: usize) -> Option<((f32, f32), String)> {
    for _ in 0..most {
        let boxes = cx.update_window(opened.handle, |_, window, cx| frames_of(window, cx)).expect("the window is open");
        let card = *boxes.get("chat-foot-card").expect("the card is drawn");
        let y = card.1 + 2.0;
        for (name, at) in boxes.iter().filter(|(name, at)| name.starts_with("msg-box-") && y >= at.1 && y <= at.1 + at.3) {
            let x = (at.0 + at.2 / 2.0).clamp(card.0 + 4.0, card.0 + card.2 - 4.0);
            if x >= at.0 && x <= at.0 + at.2 {
                return Some(((x, y), name.clone()));
            }
        }
        opened.wheel(cx, Wheel::Pixels(10.0));
        opened.frame(cx);
    }
    None
}

#[gpui_kit::test]
fn a_press_on_the_card_over_the_row_is_the_cards_own_and_opens_no_message_that_lies_under_it(cx: &mut TestAppContext) {
    // Eight short turns that are over, so that the Thread is taller than the pane and every message of his can be opened.
    let scene = Scene { name: "foot_card_over_his_words", history: finished(8), later: Vec::new(), front: true, find: false };
    let opened = scene.open(cx, PANE);
    // Two files are offered, which is a chip over the field, and a press on it opens the card over the end of the Thread.
    let files: Vec<String> = ["offer_a.rs", "offer_b.rs"].iter().map(|name| a_file(name).to_string_lossy().into_owned()).collect();
    cx.update(|cx| opened.view.update(cx, |view, cx| view.set_suggested_files(files, cx)));
    opened.settle(cx, 600);
    cx.update_window(opened.handle, |_, window, cx| click_named(window, cx, FILES)).expect("the window is open");
    opened.settle(cx, 600);
    assert_eq!(cx.update(|cx| opened.view.read(cx).foot_open()), Some(FILES), "the card of the files is open");

    let ((x, y), under) = up_until_the_card_is_over_his_words(&opened, cx, 120).expect("on the way up a message of his lies under the top edge of the card");
    press(cx, opened.handle, x, y, MouseButton::Left, 1);
    opened.settle(cx, 600);
    let drawn = cx.update_window(opened.handle, |_, window, cx| frames_of(window, cx)).expect("the window is open");
    let edits: Vec<&String> = drawn.keys().filter(|name| name.starts_with("msg-edit-box-")).collect();
    assert!(edits.is_empty(), "the press was the card's: {under} lay under it and was not pressed, so no message is open for editing: {edits:?}");
    assert_eq!(cx.update(|cx| the_edit_of(&opened.view, cx)), None, "and the view has no edit open");

    // The same press with the card shut is a press on that message: what the one above did not do is what it would have done.
    cx.update_window(opened.handle, |_, window, cx| click_named(window, cx, FILES)).expect("the window is open");
    opened.settle(cx, 600);
    assert_eq!(cx.update(|cx| opened.view.read(cx).foot_open()), None, "the card is shut");
    press(cx, opened.handle, x, y, MouseButton::Left, 1);
    opened.settle(cx, 600);
    assert!(cx.update(|cx| the_edit_of(&opened.view, cx)).is_some(), "with no card over it, the same press opens {under} for editing");
}
