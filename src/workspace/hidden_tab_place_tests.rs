//! A Thread that is read away from its end keeps its place over a trip to another tab (b227: T3 Code closed four bugs of this kind and MonoCode
//! three, a conversation that went back to its end, or to its start, once it was shown again).
//!
//! The trip to the agent's own screen is pinned in `chat_ui::window_tests::reading_place` (there the view is let go of and built again, so the
//! place is kept by the window by the session). A tab that is left is another thing: the pane keeps its Thread (`pane.chat` is let go of only
//! when the pane goes to the agent's own screen, `forms::chat_changed`), the Thread is not drawn while the tab is hidden, and what the agent says
//! in the meantime is told to it all the same. What is asked here is what the person sees: sixty items, read away from the end, another tab shown,
//! rows that arrive in the first, the first shown again: the item at the top of its list is the one that was there.
//!
//! A window of GPUI's test platform holds a workspace of two tabs whose panes are stand-ins (a closed session, nothing is spawned), and the
//! conversation is told by the test, as an agent tells it. The wheel is a real event of the window.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::chat::{Event, How};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// Unusual numbers: a pane's number is the key of stores that every test of the binary shares.
const THREAD: PaneId = 6210;
const OTHER: PaneId = 6211;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// `count` turns as a window hears them from the turn `from` on: a message of the person, a short answer and the end of the turn.
fn turns(from: usize, count: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in from..from + count {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {n}: what was found in the files, in a few words."), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// A window of two tabs: the first has the Thread (twenty turns, sixty items, at its end), the second a pane of its own. The first is in front.
fn scene(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[THREAD], "thread", window, cx);
        tab_of(&mut ws, &[OTHER], "other", window, cx);
        ws.active = 0;
        ws.panes[&THREAD].terminal.update(cx, |terminal, cx| {
            let mut told = vec![
                Event::Reset,
                Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: true, session: Some("hidden-tab".into()) },
            ];
            told.extend(turns(0, 20));
            terminal.hears(&told, cx);
        });
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(1280.0), px(700.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(cx, handle);
    (guard, handle, workspace)
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

/// Runs `run` on the workspace of the scene, in its window.
fn with<R>(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    workspace: &Entity<Workspace>,
    run: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R,
) -> R {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| run(ws, window, cx))).expect("the window is open")
}

/// A turn of the wheel over the Thread's list: `up` points towards the start of the conversation.
fn wheel(cx: &mut TestAppContext, handle: AnyWindowHandle, up: f32) {
    let list = spots(cx, handle, "chat-transcript")["chat-transcript"];
    cx.update_window(handle, |_, window, cx| {
        let wheel = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(list[0] + list[2] / 2.0), px(list[1] + list[3] / 2.0)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(up))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        window.dispatch_event(wheel, cx);
    })
    .unwrap();
    settle(cx, handle);
}

/// The item at the top of the Thread's list when it is read away from its end, and none when its end is in sight. The Thread is asked of the
/// pane each time (never a handle kept from before the trip): what the person sees is what the pane has now, whether it is the view it had or a new one.
fn place(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<usize> {
    cx.update(|cx| {
        let view = workspace.read(cx).panes[&THREAD].chat.clone().expect("the pane shows a Thread");
        view.read(cx).reading_place(cx)
    })
}

/// Is the Thread's list drawn in the window now?
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    !spots(cx, handle, "chat-transcript").is_empty()
}

/// Shows the tab `ix` and says so when the Thread is (or is not) in the window: a trip that did not hide the Thread proves nothing.
fn go_to_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, ix: usize) {
    with(cx, handle, workspace, |ws, window, cx| ws.select_tab_at(ix, window, cx));
    settle(cx, handle);
    assert_eq!(drawn(cx, handle), ix == 0, "the Thread is in the window when its tab is in front, and only then (tab {ix})");
}

fn tell(cx: &mut TestAppContext, workspace: &Entity<Workspace>, said: Vec<Event>) {
    cx.update(|cx| workspace.read(cx).panes[&THREAD].terminal.clone().update(cx, |terminal, cx| terminal.hears(&said, cx)));
}

/// Reads the Thread away from its end and says which item it is read at.
fn read_away(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> usize {
    assert!(drawn(cx, handle), "the Thread's tab is in front");
    assert_eq!(place(cx, workspace), None, "a Thread begins at its end");
    wheel(cx, handle, 900.0);
    let item = place(cx, workspace).expect("away from the end the Thread says where it is read");
    assert!(item > 0 && item < 55, "a way up from the end, and not at the start of the Thread: item {item}");
    item
}

#[gpui_kit::test]
fn a_thread_read_away_from_its_end_is_read_at_the_same_item_after_another_tab_was_shown_and_rows_came(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let item = read_away(cx, handle, &workspace);

    go_to_tab(cx, handle, &workspace, 1);
    // What the agent says while its tab is hidden: three turns.
    tell(cx, &workspace, turns(20, 3));
    settle(cx, handle);
    go_to_tab(cx, handle, &workspace, 0);

    assert_eq!(place(cx, &workspace), Some(item), "the Thread is read at the item it was read at, not at its end and not at its start");

    // The control: the place is not a number that cannot move, the same reader goes on to the end with the wheel (one turn of it goes only so
    // far, as in `chat_ui::window_tests::reading_place`).
    for _ in 0..6 {
        wheel(cx, handle, -3000.0);
    }
    assert_eq!(place(cx, &workspace), None, "the reader who goes down to the end is at the end");
}

#[gpui_kit::test]
fn a_thread_read_away_from_its_end_is_read_at_the_same_item_after_another_tab_was_shown_and_nothing_came(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let item = read_away(cx, handle, &workspace);

    go_to_tab(cx, handle, &workspace, 1);
    go_to_tab(cx, handle, &workspace, 0);

    assert_eq!(place(cx, &workspace), Some(item));
}

#[gpui_kit::test]
fn a_thread_read_away_from_its_end_is_read_at_the_same_item_after_several_trips_and_an_answer_that_streams(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let item = read_away(cx, handle, &workspace);

    // The agent is asked something from another window (the turn begins), answers in pieces while the tab is hidden, and ends it.
    go_to_tab(cx, handle, &workspace, 1);
    tell(cx, &workspace, vec![Event::User { text: "one more".into(), queued: false, files: Vec::new() }, Event::Started]);
    settle(cx, handle);
    go_to_tab(cx, handle, &workspace, 0);
    go_to_tab(cx, handle, &workspace, 1);
    tell(cx, &workspace, vec![Event::Said { text: "It is working on it, in pieces.".into(), fresh: true }]);
    tell(cx, &workspace, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]);
    settle(cx, handle);
    go_to_tab(cx, handle, &workspace, 0);

    assert_eq!(place(cx, &workspace), Some(item), "the reader who went away from the end is not taken to it by what came meanwhile");
}

#[gpui_kit::test]
fn a_thread_at_its_end_is_at_its_end_after_another_tab_was_shown_and_rows_came(cx: &mut TestAppContext) {
    // The other half of the same promise: a reader who was at the end of the Thread follows it, hidden or not.
    let (_guard, handle, workspace) = scene(cx);
    assert_eq!(place(cx, &workspace), None);

    go_to_tab(cx, handle, &workspace, 1);
    tell(cx, &workspace, turns(20, 3));
    settle(cx, handle);
    go_to_tab(cx, handle, &workspace, 0);

    assert_eq!(place(cx, &workspace), None, "read at the end, it is at the end of what came");
}
