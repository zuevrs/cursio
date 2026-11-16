//! The field of a Thread whose session is looked up stands where it ends (`b207`). An agent that loads a session and tells nothing of it
//! (`Event::Resumed { loaded: true, told: 0 }`) is the plain room or the room that says the agent keeps what was said (`State::Silent`), and
//! which of the two it is only the files of the agent say, by a lookup that `States::find_out` makes once, on another thread. Until it answered,
//! the room was the plain one and its field stood in the middle, and then it went down to the foot by itself where the session had something in
//! it: a twitch of the field that the person did not cause. Both rooms have the field at the foot (`b51`: a Thread that was asked to go back to
//! a session holds its field where the wait had it, also where the session turns out to be empty, `field_wants_middle`); the plain room used to
//! send it up to the middle once the files had answered.
//!
//! Each test tells the window what the program of the pane tells it (no agent runs) and says what the files hold (`files_hold_in_test`).
//! The lookup is pending until the test pumps its executor, so the frames before it are the frames of the lookup, and every frame is written
//! down, for a failure to say where the field stood and when.

use super::omp_field_stays::{AT_THE_FOOT, Begins, hello, omp_window};
use super::*;
use crate::chat_states::files_hold_in_test;
use crate::widgets;
use std::time::Duration;

const WIDTH: f32 = 900.0;
const HEIGHT: f32 = 600.0;

/// How near is the same place: the middle has a point of its own at times (`newroom::pad_for`), and a move is tens of points.
const SAME: f32 = 1.0;

/// What one frame drew of the field and of the room.
#[derive(Clone, Debug)]
struct Seen {
    /// The milliseconds of the clock since the first frame.
    at: u64,
    /// What stood at that moment: the wait for the session, the agent up with the files being looked into, or the answer of the lookup.
    when: &'static str,
    /// The top and the bottom of the card of the field.
    top: f32,
    bottom: f32,
    /// Whether the row over the field is drawn, which it is only where the field stands in the middle.
    middle: bool,
    /// Whether the field is on a move between its two stands.
    moving: bool,
    /// Whether the room drew the wait for the session, and whether it drew what the agent keeps.
    loading: bool,
    silent: bool,
    /// Whether the lookup had answered.
    answered: bool,
}

impl Seen {
    fn line(&self) -> String {
        format!(
            "{:>5} ms | field {:>5.1}..{:>5.1} | {} moving {:<5} | loading {:<5} silent {:<5} | {}{}",
            self.at,
            self.top,
            self.bottom,
            if self.middle { "MIDDLE" } else { "foot  " },
            self.moving,
            self.loading,
            self.silent,
            self.when,
            if self.answered { " (answered)" } else { "" }
        )
    }
}

fn timeline(seen: &[Seen]) -> String {
    seen.iter().map(Seen::line).collect::<Vec<_>>().join("\n")
}

/// The window drawn once, `ms` of the clock after the last frame, and what it drew.
fn draw(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, at: u64, ms: u64, when: &'static str, answered: bool) -> Seen {
    widgets::advance_clock(Duration::from_millis(ms));
    crate::probe::forget();
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
    let (top, height) = crate::probe::drawn_of("chat-field").map(|(_, top, _, height, ..)| (top, height)).expect("the field is drawn");
    Seen {
        at,
        when,
        top,
        bottom: top + height,
        middle: crate::probe::drawn_of("chat-new-folder").is_some(),
        moving: view.read(cx).placing.slide.borrow().moving(),
        loading: crate::probe::drawn_of("chat-state-loading").is_some(),
        silent: crate::probe::drawn_of("chat-state-silent").is_some(),
        answered,
    }
}

/// The frames of a Thread that was started to go back to a session and whose agent loaded it and told nothing: the wait for the session, the
/// agent up (its hello, and that it went back with nothing told), frames while the files are looked into, then the lookup answers (`held`:
/// what the files hold) and frames after it, the last of them long after any glide of 200 ms.
fn go_back(cx: &mut TestAppContext, held: bool) -> Vec<Seen> {
    let _clock = widgets::step_clock_in_test();
    let _files = files_hold_in_test(held);
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("old-1"), vec![Event::Reset, hello(false, Some("old-1"))]);
    // The folder of the pane is told by the server once the program runs, and the stand-in server tells none: the lookup needs one.
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(std::path::PathBuf::from("/w"))));
    let mut seen: Vec<Seen> = Vec::new();
    let mut at = 0;
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(WIDTH), px(HEIGHT)));
        window.bounds_changed(cx);
        for when in [0, 300] {
            seen.push(draw(&view, window, cx, when, when - at, "waiting for the session", false));
            at = when;
        }
    })
    .unwrap();
    // What the program says is heard in an update of its own, and the pane's observers are told when it ends, before the next frame is
    // drawn: the window's pump does the same after it has heard the program (`hears` is the test's way in, and does not tell them).
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[hello(true, Some("old-1")), Event::Resumed { loaded: true, told: 0 }], cx);
            cx.notify();
        });
        view.update(cx, |view, cx| view.sync(cx));
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        for when in [1000, 1030, 1100, 1300] {
            seen.push(draw(&view, window, cx, when, when - at, "agent up, the files looked into", false));
            at = when;
        }
    })
    .unwrap();
    // The lookup answers: it is a task of the background executor and a task of the view that takes its answer.
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        for when in [1300, 1330, 1400, 1500, 1700, 2000, 5000] {
            seen.push(draw(&view, window, cx, when, when - at, "after the answer", true));
            at = when;
        }
    })
    .unwrap();
    seen
}

#[gpui_kit::test]
fn the_field_of_a_session_that_has_something_in_it_but_tells_nothing_never_leaves_the_foot(cx: &mut TestAppContext) {
    // The session was asked for, and until the agent is up the room is the wait, with the field at the foot. The agent loads it and tells
    // nothing, and its file has something in it: the room says what the agent keeps, with the field at the foot. The field stands at the
    // foot from the first frame to the last, also in the frames in which the file is still being looked into: it is not in the middle for
    // those and down at the foot after them.
    let seen = go_back(cx, true);
    let first = &seen[0];
    assert!(!first.middle && HEIGHT - first.bottom < AT_THE_FOOT, "the wait for the session has the field at the foot:\n{}", timeline(&seen));
    for frame in &seen {
        assert!(
            (frame.top - first.top).abs() <= SAME && !frame.middle && !frame.moving,
            "the field moved by itself at {} ms ({}); it stood at {:.1}..{:.1} in the first frame:\n{}",
            frame.at,
            frame.when,
            first.top,
            first.bottom,
            timeline(&seen)
        );
    }
    let last = seen.last().unwrap();
    assert!(last.silent && !last.loading, "the room says what the agent keeps once the answer is there:\n{}", timeline(&seen));
    let looking: Vec<&Seen> = seen.iter().filter(|frame| !frame.answered && frame.at >= 1000).collect();
    assert!(!looking.is_empty() && looking.iter().all(|frame| !frame.silent), "the room does not say it before the files answered:\n{}", timeline(&seen));
}

#[gpui_kit::test]
fn the_field_of_a_session_with_nothing_in_it_stays_at_the_foot_when_the_files_have_answered(cx: &mut TestAppContext) {
    // MENDED to the new fact (b51): the files say that the session is an empty one, so the room is the plain one, and this Thread was asked to go
    // back to a session, so its field stays at the foot where it stood in the wait: while the files are looked into, when they have answered and
    // after. It went up to the middle once, when they had answered, and a person who asked for a session that is there saw the field jump for
    // nothing (`omp_field_stays::a_session_that_was_asked_for_and_loads_with_nothing_in_it_keeps_its_field_at_the_foot_...`).
    let seen = go_back(cx, false);
    let first = &seen[0];
    assert!(!first.middle && HEIGHT - first.bottom < AT_THE_FOOT, "the wait for the session has the field at the foot:\n{}", timeline(&seen));
    for frame in &seen {
        assert!(
            (frame.top - first.top).abs() <= SAME && !frame.middle && !frame.moving,
            "the field moved by itself at {} ms ({}); it stood at {:.1}..{:.1} in the first frame:\n{}",
            frame.at,
            frame.when,
            first.top,
            first.bottom,
            timeline(&seen)
        );
    }
    let last = seen.last().unwrap();
    assert!(!last.silent && !last.loading, "the room is the plain one: it says neither the wait nor what the agent keeps:\n{}", timeline(&seen));
}
