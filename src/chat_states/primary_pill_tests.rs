//! The one bright pill of the card of a Thread that did not open (`Try again`) reads at rest, as the one way on of every other card does: what is painted under its label is the primary
//! fill, whole, and the primary's ink is read on it at 4.5 to 1 or better, in both of Cursio's looks. No agent runs: what the program would tell is told by hand.

use super::window_tests::{room_of, spots};
use super::*;
use crate::chat::Event;
use crate::theme::{Appearance, contrast, over};
use gpui_kit::{AppContext as _, Hsla, ScaledPixels, TestAppContext};

/// The program says it is going back to the session and cannot: the card of a Thread that did not open, with its first way on, `Try again`.
fn did_not_open() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: Some("00000000-0000-4000-8000-00000000c015".into()) },
        Event::Note { text: "no session: Resource not found".into(), bad: true },
        Event::Over,
    ]
}

/// What the window paints at the middle of the box `at`: the solid fills of the quads that hold that point, laid one over the next in the order they were painted.
fn seen_at(window: &Window, at: [f32; 4]) -> Hsla {
    let scale = window.scale_factor();
    let points = |value: ScaledPixels| f64::from(value) as f32 / scale;
    let (x, y) = (at[0] + at[2] / 2.0, at[1] + at[3] / 2.0);
    window.painted_quads().iter().fold(gpui_kit::hsla(0.0, 0.0, 0.0, 1.0), |below, quad| {
        let (left, top) = (points(quad.bounds.origin.x), points(quad.bounds.origin.y));
        let (width, height) = (points(quad.bounds.size.width), points(quad.bounds.size.height));
        match quad.background.as_solid() {
            Some(fill) if left <= x && x <= left + width && top <= y && y <= top + height => over(fill, below),
            _ => below,
        }
    })
}

#[gpui_kit::test]
fn the_one_bright_pill_of_a_thread_that_did_not_open_reads_at_rest_in_both_looks(cx: &mut TestAppContext) {
    let room = room_of(cx, true, did_not_open());
    let mut unread = Vec::new();
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        cx.update(|cx| {
            room.states.update(cx, |states, cx| {
                states.set_look(Look { theme, dim: gpui_kit::hsla(0.0, 0.0, 0.6, 1.0), red: gpui_kit::hsla(0.0, 0.8, 0.6, 1.0) }, cx);
            });
        });
        let retry = *spots(cx, room.handle).get("chat-state-retry").unwrap_or_else(|| panic!("{appearance:?}: Try again is drawn"));
        let ink = design::primary(&theme).ink;
        let ratio = cx.update_window(room.handle, |_, window, _| contrast(ink, seen_at(window, retry))).expect("the window is open");
        if ratio < 4.5 {
            unread.push(format!("{appearance:?}: the label of Try again reads {ratio:.2} to 1 on what is painted under it at rest"));
        }
    }
    assert!(unread.is_empty(), "{unread:?}");
}
