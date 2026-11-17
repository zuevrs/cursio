//! The corner buttons of a past message, the buttons in the corner of what the person said and the x on the corner of a thumbnail, come with the pointer as the buttons under an answer
//! do (`cards::Pointed`): in over 100 ms, an ease-out, and out over the same when the pointer goes, where the library's hover put them in and took them out in one frame. What is read
//! is the opacity that the window recorded for a button (`probe::drawn_of`), with both clocks that the window lives by stepped by hand, as `strip_fade` reads the buttons of an
//! answer. A run that asks for no motion has them there or not in the frame that the pointer comes or goes.

use super::glyph_field::{pass as step, without_motion};
use super::message_time::{at, boxes, middle, move_to, said, settle, size_to, tell, user};
use super::*;
use crate::chat::{Event, How};
use std::time::Duration;

/// How clear the button of this name is drawn: the opacity that the window recorded for it in its last frame.
fn clear(name: &str) -> f32 {
    crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn")).4
}

/// Whether the button of this name is as clear (0.0) or as whole (1.0) as it can be, to what the eye cannot tell.
fn is(name: &str, level: f32) -> bool {
    (clear(name) - level).abs() < 1e-3
}

/// Time goes by on both clocks, and the Thread is drawn again at it.
fn later(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, ms: u64) {
    step(cx, Duration::from_millis(ms));
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    settle(cx, handle);
}

/// Two turns that are over: 0 and 3 are what the person said, 1 and 4 the answers, 2 and 5 the ends.
fn two_turns() -> Vec<Event> {
    let end = || Event::Done { how: How::Fine, words: "done".into(), secs: 1 };
    vec![user("fix the build"), said("It is fixed."), end(), user("and the tests"), said("They pass."), end()]
}

/// The smallest picture there is: a 1 x 1 PNG.
const TINY_PNG: [u8; 67] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06,
    0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D,
    0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// A picture that goes along with a message, in a folder of this run's own.
fn a_picture(name: &str) -> PathBuf {
    let path = a_file(name);
    std::fs::write(&path, TINY_PNG).unwrap();
    path
}

/// What a corner button that is `button` does when the pointer comes onto what it is the corner of (`over`) and when it goes: clear before, on its way at 50 ms and whole at 110 ms, then on
/// its way out at 50 ms and gone at 110 ms; the buttons in `others` are not moved by it.
fn comes_and_goes(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, what: &str, button: &str, over: &str, others: &[&str]) {
    // The recorded opacity is the fade's: a button that only said `opacity(0)` of itself records none.
    assert!(is(button, 0.0), "{what} is clear while the pointer is elsewhere: {}", clear(button));
    let (x, y) = middle(at(&boxes(cx, handle), over));
    move_to(cx, handle, x, y);
    let begun = clear(button);
    assert!(begun < 0.05, "{what}: the pointer has just come, it is still clear and not whole in one frame: {begun}");
    later(cx, handle, view, 50);
    let half = clear(button);
    assert!(half > 0.6 && half < 0.99, "{what}: 50 ms in it is on its way (an ease-out, most of the way at the half), neither clear nor whole: {half}");
    later(cx, handle, view, 60);
    assert!(is(button, 1.0), "{what}: 110 ms in it is whole: {}", clear(button));
    for other in others {
        assert!(is(other, 0.0), "{what}: {other} is as it was, clear: the pointer is not on that one: {}", clear(other));
    }
    move_to(cx, handle, 4.0, 4.0);
    let left = clear(button);
    assert!(left > 0.95, "{what}: the pointer has just gone, it is still there and not gone in one frame: {left}");
    later(cx, handle, view, 50);
    let fading = clear(button);
    assert!(fading > 0.01 && fading < 0.4, "{what}: 50 ms in it is on its way out: {fading}");
    later(cx, handle, view, 60);
    assert!(is(button, 0.0), "{what}: 110 ms in it is gone: {}", clear(button));
}

#[gpui_kit::test]
fn the_corner_buttons_of_a_past_message_fade_in_over_100_ms_with_the_pointer_and_out_when_it_goes_and_with_motion_off_they_do_not_fade(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (one, two) = (a_picture("fade-one.png"), a_picture("fade-two.png"));
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    size_to(cx, handle, 860.0, 1_700.0);
    later(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, two_turns());
    cx.update(|cx| view.update(cx, |view, cx| view.attach(&[one.clone(), two.clone()], cx)));
    later(cx, handle, &view, 1_000);

    // The buttons in the corner of what the person said, on the first message and then on the one that began the last turn.
    comes_and_goes(cx, handle, &view, "the corner of the first message", "msg-copy-0", "msg-box-0", &["msg-copy-3"]);
    comes_and_goes(cx, handle, &view, "the corner of the second message", "msg-copy-3", "msg-box-3", &["msg-copy-0"]);
    // The x on each picture of the field.
    comes_and_goes(cx, handle, &view, "the x on the first picture", "chat-file-0-remove", "chat-file-0", &["chat-file-1-remove"]);

    // Where the window moves less there is no fade: the button is whole in the frame that the pointer comes and gone in the frame that it goes.
    without_motion(cx, |cx| {
        for (button, over) in [("msg-copy-3", "msg-box-3"), ("chat-file-1-remove", "chat-file-1")] {
            let (x, y) = middle(at(&boxes(cx, handle), over));
            move_to(cx, handle, x, y);
            assert!(is(button, 1.0), "no motion is wanted: {button} is whole in the frame that the pointer comes: {}", clear(button));
            move_to(cx, handle, 4.0, 4.0);
            assert!(is(button, 0.0), "and {button} is gone in the frame that it goes: {}", clear(button));
        }
    });
}
