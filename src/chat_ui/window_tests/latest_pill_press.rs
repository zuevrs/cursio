//! The way back to the latest is a button that stands over the list, and a press on it is its own (`fix251_latest_pill_click_through`, found by `fix246`
//! while it mended `bars_over_field`): in a pane of 520 points the pill can stand over the box of a message of the person's own, and the press that took him
//! to the end of the Thread also reached that box, which opened the message for editing and took the keyboard from the field. The pill keeps the pointer from
//! what lies under it and leaves the wheel to the list (`render.rs`, the pill's renderer).

use super::scroll_scan::*;
use super::*;
use crate::probe;

/// The pane of the report: 520 points wide, where the box of his words runs under the middle of the pill.
const PANE: (f32, f32) = (520.0, 700.0);

/// The reader goes up in steps of ten points until the middle of the pill is inside the box of one of his messages: the name of that box, or none
/// within `most` steps. Each step reads the frame after it draws again from nothing, so a box that has gone out of the list is not believed.
fn up_until_the_pill_is_over_his_words(opened: &Opened, cx: &mut TestAppContext, most: usize) -> Option<String> {
    for _ in 0..most {
        opened.wheel(cx, Wheel::Pixels(10.0));
        opened.frame(cx);
        let boxes = cx.update_window(opened.handle, |_, window, cx| frames_of(window, cx)).expect("the window is open");
        let Some(pill) = boxes.get("chat-latest") else { continue };
        let (x, y) = (pill.0 + pill.2 / 2.0, pill.1 + pill.3 / 2.0);
        let under = boxes.iter().find(|(name, at)| name.starts_with("msg-box-") && x >= at.0 && x <= at.0 + at.2 && y >= at.1 && y <= at.1 + at.3);
        if let Some((name, _)) = under {
            return Some(name.clone());
        }
    }
    None
}

#[gpui_kit::test]
fn a_press_on_the_latest_pill_over_one_of_his_messages_takes_him_to_the_end_and_opens_no_edit(cx: &mut TestAppContext) {
    // Eight short turns: every message of his is a box of one line, and the Thread is taller than the pane.
    let scene = Scene { name: "latest_over_his_words", history: finished(8), later: Vec::new(), front: true, find: false };
    let opened = scene.open(cx, PANE);
    // Up a little, where the way back to the latest comes.
    opened.put(cx, Start::Above(60.0));
    // A wheel turned over the pill itself goes on to the list under it: the pill keeps the pointer from the rows, and not the wheel (`occlude` would).
    let before = opened.read(cx);
    let (x, y) = probe::centre("chat-latest").expect("the way back to the latest is drawn");
    cx.update_window(opened.handle, |_, window, cx| window.dispatch_event(Wheel::Pixels(10.0).event((x, y)), cx)).expect("the window is open");
    let moved = before.step_to(&opened.frame(cx)).scroll;
    assert!((moved - 10.0).abs() <= 1.0, "a wheel turned over the pill goes on to the list: the rows went {moved} points for the ten that the hand gave");
    // Then up on, a step at a time, until the pill stands over one of his boxes.
    let under = up_until_the_pill_is_over_his_words(&opened, cx, 60).expect("on the way up the pill stands over the box of one of his messages");
    // The keyboard is in the field to write in, as it is when a Thread opens and after a message was sent.
    cx.update_window(opened.handle, |_, window, cx| {
        let field = opened.view.read(cx).focus.clone();
        window.focus(&field, cx);
        window.render_frame(cx);
        assert!(opened.view.read(cx).focus.is_focused(window), "the keyboard is in the field before the press");
    })
    .expect("the window is open");

    opened.press(cx, "chat-latest");
    opened.settle(cx, 600);

    let drawn = cx.update_window(opened.handle, |_, window, cx| frames_of(window, cx)).expect("the window is open");
    let edits: Vec<&String> = drawn.keys().filter(|name| name.starts_with("msg-edit-box-")).collect();
    assert!(edits.is_empty(), "the press was the pill's: {under} lay under it and was not pressed, so no message is open for editing: {edits:?}");
    assert_eq!(cx.update(|cx| the_edit_of(&opened.view, cx)), None, "and the view has no edit open");
    cx.update_window(opened.handle, |_, window, cx| assert!(opened.view.read(cx).focus.is_focused(window), "the keyboard stays in the field")).expect("the window is open");
    let end = opened.read(cx);
    assert!(!end.up && !end.pill, "the list went to its end and the way back is gone (scrolled up {}, the way back drawn {})", end.up, end.pill);
}
