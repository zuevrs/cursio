//! A saved Thread that has just loaded comes in over 150 ms (F05 of the study of the Thread's feel, b2019): the WHOLE list goes from clear to whole, once for each load, where it
//! used to be there in full in the frame that its session was ready. The quiet start (a quarter second in which nothing is shown while a session loads) stays as it was, and
//! nothing else fades: a Thread that opens with its rows, a live turn, a row that is added, a run that asks for no motion. What is pinned is what the window was given: the
//! strength of the fills that the list paints (the ground of a code block, one quad of wide size, has its colour's alpha scaled by the opacity of the list; a past message of
//! his has no box since build306, so it paints no fill to read), with the clock stepped by hand.

use super::glyph_field::{pass, without_motion};
use super::scroll_scan::{done, finished, said, user};
use super::*;
use std::time::Duration;

/// Whether a quad of the painted scene lies in a box of points (to the third of a point that the device pixels snap an edge by).
fn inside(bounds: gpui_kit::Bounds<gpui_kit::ScaledPixels>, scale: f32, (x, y, w, h): (f32, f32, f32, f32)) -> bool {
    let points = |value: gpui_kit::ScaledPixels| f64::from(value) as f32 / scale;
    let (left, top) = (points(bounds.origin.x), points(bounds.origin.y));
    let (right, bottom) = (points(bounds.origin.x + bounds.size.width), points(bounds.origin.y + bounds.size.height));
    left >= x - 0.34 && top >= y - 0.34 && right <= x + w + 0.34 && bottom <= y + h + 0.34
}

/// What a pane that was asked for a session hears while it reads it.
fn loading() -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: false, session: Some("s1".into()) }, Event::Loading { total: 40 }]
}

/// A turn whose answer holds a code block. A past message of his has no box since build306 and an answer has none, so the ground of the block is the one wide fill that the list
/// still paints at rest, and the strength of the list is read from it.
fn boxed() -> Vec<Event> {
    vec![user("Show it"), Event::Started, said("Here it is:\n\n```rust\nfn main() {}\n```\n".into(), true), done()]
}

/// What it hears when the session is read: the turns, and then the word that the agent is ready.
fn read() -> Vec<Event> {
    let mut told = finished(8);
    told.extend(boxed());
    told.push(Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) });
    told
}

/// The Thread is told, as a pane's window is when what the program said has been taken in.
fn hears(cx: &mut TestAppContext, terminal: &Entity<Terminal>, told: Vec<Event>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&told, cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
}

/// One frame at the clock where it is, and how strongly the list was drawn in it: the strongest of the fills of the quads as wide as a code block's ground that lie in the list
/// (a quad that the list paints at an opacity has its colour's alpha scaled by it).
fn strength(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> f32 {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        // While the session loads the list is not drawn at all: that frame has no strength to read.
        let Some(list) = boxes_drawn().get("chat-transcript").copied() else { return 0.0 };
        let scale = window.scale_factor();
        window
            .painted_quads()
            .iter()
            .filter(|quad| f64::from(quad.bounds.size.width) as f32 / scale >= 60.0 && inside(quad.bounds, scale, list))
            .filter_map(|quad| quad.background.as_solid().map(|fill| fill.a))
            .fold(0.0, f32::max)
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn a_saved_thread_that_has_just_loaded_comes_in_over_150_ms_whole_and_not_in_one_frame(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // A pane that already has something said in it, as one that is asked for another session has.
    let (_guard, handle, terminal, view) = chat_window(cx, true, finished(1));
    hears(cx, &terminal, loading());
    strength(cx, handle, &view);
    assert!(cx.update(|cx| view.read(cx).states.read(cx).hides_the_list(cx)), "while the session loads the Thread hides its list");

    // The turns come and the agent is ready: the list is in the very next frame, and it is clear in it.
    hears(cx, &terminal, read());
    assert!(!cx.update(|cx| view.read(cx).states.read(cx).hides_the_list(cx)), "the list is shown now");
    let first = strength(cx, handle, &view);
    let going = cx.update(|cx| view.read(cx).list_fade.is_going());
    assert!(going, "the arrival began in the frame that the list came (motion is wanted: {})", widgets::moves());
    pass(cx, Duration::from_millis(50));
    let early = strength(cx, handle, &view);
    pass(cx, Duration::from_millis(125));
    let end = strength(cx, handle, &view);
    pass(cx, Duration::from_millis(5_000));
    let whole = strength(cx, handle, &view);
    assert!(whole > 0.01, "a loaded Thread paints the ground of its code block: the strongest fill is {whole}");
    assert!(first <= whole * 0.2, "in the frame that the list comes it is clear: {first} against {whole}");
    assert!(early > first + 0.05 * whole && early < whole * 0.98, "50 ms in it is on its way, neither clear nor whole: {first} then {early} then {whole}");
    assert!((end - whole).abs() <= 0.005 * whole, "175 ms in it is whole: {end} against {whole}");
}

#[gpui_kit::test]
fn a_turn_that_is_alive_in_a_loaded_thread_fades_nothing(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    hears(cx, &terminal, loading());
    hears(cx, &terminal, read());
    pass(cx, Duration::from_millis(5_000));
    let whole = strength(cx, handle, &view);
    assert!(whole > 0.01, "a loaded Thread paints the ground of its code block: the strongest fill is {whole}");

    // A turn of its own, which an agent is at work on: the words come and no frame of the list is thinner than the list was.
    hears(cx, &terminal, vec![user("And one more thing"), Event::Started, Event::Working { doing: None, secs: 0 }]);
    assert!(strength(cx, handle, &view) >= whole - 1e-4, "a message that is added leaves the list as whole as it was in its frame");
    hears(cx, &terminal, vec![said("It is done.".into(), true)]);
    assert!(strength(cx, handle, &view) >= whole - 1e-4, "an answer that comes is drawn whole in its frame");
}

#[gpui_kit::test]
fn a_thread_that_opens_with_its_rows_draws_them_whole_in_its_first_frame(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let mut told = finished(8);
    told.extend(boxed());
    told.push(Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    let first = strength(cx, handle, &view);
    pass(cx, Duration::from_millis(5_000));
    let whole = strength(cx, handle, &view);
    assert!(whole > 0.01, "the strongest fill is {whole}");
    assert!((first - whole).abs() <= 0.005 * whole, "a Thread that was never waited for is whole in its first frame: {first} against {whole}");
}

#[gpui_kit::test]
fn with_motion_off_a_loaded_thread_is_whole_in_the_frame_that_it_is_ready(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    without_motion(cx, |cx| {
        hears(cx, &terminal, loading());
        strength(cx, handle, &view);
        hears(cx, &terminal, read());
        let first = strength(cx, handle, &view);
        pass(cx, Duration::from_millis(5_000));
        let whole = strength(cx, handle, &view);
        assert!(whole > 0.01, "the strongest fill is {whole}");
        assert!((first - whole).abs() <= 0.005 * whole, "no motion is wanted: the list is whole at once, {first} against {whole}");
    });
}
