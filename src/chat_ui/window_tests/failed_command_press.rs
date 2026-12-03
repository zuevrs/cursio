//! The turn of two commands that failed, which the tests of the closed line (`closed_line_words.rs`) and of the card of a computer draw. The two tests that were here
//! (b2036: one press on `last command failed` opened the run on the command that failed) went with the note in b4866: the closed line says nothing of a failure now.

use super::follow_and_line::{Boxes, began};
use super::follow_idle::moment;
use super::*;
use crate::chat::{Detail, Event, How};

pub(super) fn ended(id: &str, title: &str, ok: bool, details: Vec<Detail>) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok, details, stopped: false }
}

/// A turn that read a file, ran a build that went well and then ran two tests that failed, and said what it found: his message is item 0, the work is the
/// items 1 to 4 (one run, `FIRST` and `COUNT`: a read, the build, the first failed test and the second), the answer is 5 and the footer 6.
pub(super) fn two_commands_failed() -> Vec<Event> {
    let out = |text: &str| Detail::Output(text.into());
    vec![
        Event::User { text: "check the parser".into(), queued: false, files: Vec::new() },
        Event::Started,
        began("a", "Read src/lib.rs", "read"),
        ended("a", "Read src/lib.rs", true, Vec::new()),
        began("b", "Run cargo build", "execute"),
        ended("b", "Run cargo build", true, vec![out("Finished")]),
        began("c", "Run cargo test parser", "execute"),
        ended("c", "Run cargo test parser", false, vec![out("test parser ... FAILED"), Detail::Exit(101)]),
        began("d", "Run cargo test lexer", "execute"),
        ended("d", "Run cargo test lexer", false, vec![out("test lexer ... FAILED"), Detail::Exit(101)]),
        Event::Said { text: "Two tests fail.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

pub(super) const FIRST: usize = 1;

pub(super) const COUNT: usize = 4;

/// The first of the two commands that failed.
pub(super) const FAILED: usize = 3;

/// The boxes of a window 860 points wide and `height` tall, after the moves that a press starts have ended.
pub(super) fn settled(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, height: f32) -> Boxes {
    for _ in 0..10 {
        moment(cx, 100);
        cx.update_window(handle, |_, window, cx| {
            if window.viewport_size() != gpui_kit::size(px(860.0), px(height)) {
                window.resize(gpui_kit::size(px(860.0), px(height)));
                window.bounds_changed(cx);
            }
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        })
        .expect("the window is open");
    }
    cx.update_window(handle, |_, window, cx| {
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| click_on(window, cx, name)).expect("the window is open");
}
