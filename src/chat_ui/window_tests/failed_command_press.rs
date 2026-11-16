//! The failed command under the closed line of a turn (b2036, the study `research105a`, R09): one press on `last command failed` opens the run straight on
//! the command that failed, with its output open and in view, instead of making the person look for it through a list of rows; a second press shuts the run.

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

/// The first of the two commands that failed, and the second.
pub(super) const FAILED: usize = 3;

pub(super) const SECOND: usize = 4;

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

pub(super) fn inside(inner: (f32, f32, f32, f32), list: (f32, f32, f32, f32)) -> bool {
    inner.1 >= list.1 - 0.5 && inner.1 + inner.3 <= list.1 + list.3 + 0.5
}

#[gpui_kit::test]
fn one_press_on_last_command_failed_opens_the_run_on_the_first_failed_command_with_its_output_open_and_a_second_press_shuts_the_run(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = grouped_window(cx, true, two_commands_failed());
    super::effort_card_frames::bring_to_front(cx, handle);
    let shut = settled(cx, handle, &view, 900.0);
    let note = format!("chat-last-failed-{FIRST}");
    assert!(shut.contains_key(&note), "the closed line has its note: {:?}", shut.keys().collect::<Vec<_>>());
    assert!(!shut.contains_key(&format!("chat-tool-out-{FAILED}")), "and no command is open");

    press(cx, handle, &note);
    let open = settled(cx, handle, &view, 900.0);
    let (list, failed) = (open["chat-transcript"], open.get(&format!("chat-tool-out-{FAILED}")).copied());
    let failed = failed.unwrap_or_else(|| panic!("the first command that failed is open, with its output: {:?}", open.keys().collect::<Vec<_>>()));
    assert!(!open.contains_key(&format!("chat-tool-out-{SECOND}")), "the second command that failed stays as it was: shut");
    assert!(!open.contains_key("chat-tool-out-2"), "and so does the build that went well");
    assert!(inside(failed, list), "the command is in view: {failed:?} in {list:?}");
    assert!(cx.update(|cx| view.read(cx).is_open(&format!("tool-{FAILED}"), false)), "it is open as a press on its own row opens it");

    // A second press, on the same note, shuts the run as a press on the line does.
    press(cx, handle, &note);
    let again = settled(cx, handle, &view, 900.0);
    assert!(!again.contains_key(&format!("chat-tool-out-{FAILED}")), "a second press shuts the group: {:?}", again.keys().filter(|name| name.starts_with("chat-tool")).collect::<Vec<_>>());
    assert!(again.contains_key(&format!("chat-fold-{FIRST}")), "and the line is there");
}

/// A Thread whose failed run is far above its end: sixteen short turns come after it.
fn a_failed_run_far_above_the_end() -> Vec<Event> {
    let mut said = two_commands_failed();
    for n in 0..16 {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {n}: what was found in the files, in a few words."), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

#[gpui_kit::test]
fn the_press_brings_a_failed_command_that_is_out_of_view_into_view_in_one_cut(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = grouped_window(cx, true, a_failed_run_far_above_the_end());
    super::effort_card_frames::bring_to_front(cx, handle);
    let before = settled(cx, handle, &view, 500.0);
    assert!(!before.contains_key(&format!("chat-last-failed-{FIRST}")), "the failed run is far above what the pane shows at the end of the Thread: {:?}", before.keys().collect::<Vec<_>>());

    view.update(cx, |view, cx| view.open_failed_command(FIRST, COUNT, cx));
    // One cut: the frame after the press has the command where it will stay, and the frames after it do not move it.
    let first = cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open");
    let after = settled(cx, handle, &view, 500.0);
    let (list, failed) = (after["chat-transcript"], after.get(&format!("chat-tool-out-{FAILED}")).copied());
    let failed = failed.unwrap_or_else(|| panic!("the command is drawn: {:?}", after.keys().collect::<Vec<_>>()));
    assert!(inside(failed, list), "and it is in view: {failed:?} in {list:?}");
    if let Some(early) = first.get(&format!("chat-tool-out-{FAILED}")) {
        assert!((early.1 - failed.1).abs() < 1.5, "it came where it stays in the first frame, with no glide: {early:?} then {failed:?}");
    }
}
