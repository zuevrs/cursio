//! How long a finished turn took is the title of the stamp under its answer (b2499): the lines of the work say what the agent did (`closed_line_words.rs`), and the time of
//! the whole turn, which the closed line `Worked for 6m 34s` used to say, is said where a person looks for the time of an answer. The stamp is the clock under the answer (`msg-time-N`,
//! `time_once.rs`); a rest of the pointer on it brings the title up, and a rest on the time in the corner of his own message brings up the date that it was sent. No agent runs: the Thread is told by hand.

use super::message_time::{at, boxes, middle, move_to, pass, said, size_to, tell, user};
use super::*;
use crate::chat::{Event, How};

/// A Thread past its first moments in which he said a thing and the agent answered it, and the turn ended after `secs` seconds.
fn finished_thread(cx: &mut TestAppContext, secs: u64) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, 1_700.0);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("fix the build"), said("It is fixed, and the tests pass."), Event::Done { how: How::Fine, words: "done".into(), secs }]);
    // The rows that came a moment ago rise into their places.
    pass(cx, handle, &view, 1_000);
    (guard, handle, terminal, view)
}

/// The pointer rests on the middle of the box of this name as a hand rests, and the answer is whether a tooltip came up.
fn tip_comes_up(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> bool {
    let (x, y) = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"))
        })
        .expect("the window is open");
    let point_to = |cx: &mut TestAppContext, (x, y): (f32, f32)| {
        cx.update_window(handle, |_, window, cx| {
            let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
            window.dispatch_event(
                gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
                cx,
            );
            window.render_frame(cx);
        })
        .expect("the window is open");
    };
    point_to(cx, (x, y));
    let time = std::time::Duration::from_millis(1500);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    let came_up = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            crate::probe::forget_named("tooltip");
            window.render_frame(cx);
            crate::probe::drawn_of("tooltip").is_some()
        })
        .expect("the window is open");
    point_to(cx, (1.0, 1.0));
    cx.run_until_parked();
    came_up
}

#[gpui_kit::test]
fn a_rest_on_the_stamp_under_the_answer_of_a_finished_turn_brings_up_a_title(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = finished_thread(cx, 394);
    // The pointer is on the answer: the buttons under it come in, and the stamp with them.
    let (x, y) = middle(at(&boxes(cx, handle), "chat-said-1"));
    move_to(cx, handle, x, y);
    pass(cx, handle, &view, 400);
    assert!(boxes(cx, handle).contains_key("msg-time-1"), "the stamp stands under the answer: {:?}", boxes(cx, handle).keys().collect::<Vec<_>>());
    assert!(tip_comes_up(cx, handle, "msg-time-1"), "a rest on the stamp brings up its title, which says how long the turn took");
}

#[gpui_kit::test]
fn the_stamp_in_the_corner_of_his_message_brings_up_the_date_it_was_sent(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = finished_thread(cx, 394);
    let (x, y) = middle(at(&boxes(cx, handle), "msg-box-0"));
    move_to(cx, handle, x, y);
    pass(cx, handle, &view, 400);
    assert!(boxes(cx, handle).contains_key("msg-time-0"), "the stamp stands in the corner of his box");
    // Mended to the new fact: it had no title, for he did not work and the time of the turn belongs to the answer's stamp. A rest on it says the whole date now (`when::dated_words`),
    // as the stamp under an answer does, and still not how long the turn took.
    assert!(tip_comes_up(cx, handle, "msg-time-0"), "a rest on the time of his message brings up the date that it was sent");
}
