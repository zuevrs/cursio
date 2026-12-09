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
//!
//! `None` from `place` is two things, the end in sight and a list that has nothing to say (no row laid out yet), so a `None` is never taken alone
//! (b5040): `end_in_sight` asks the rows the window draws, and the test that proves a place kept says that the end is NOT in sight, the ones that
//! prove an end followed say that it is. The question is shown to bite both ways in `read_away`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::chat::{Event, How};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use crate::testkit::steps::with;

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

/// `count` answers of the agent as a window hears them from the turn `from` on, with no message of the person: a short answer and the end of its turn.
fn answers(from: usize, count: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in from..from + count {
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

/// The box of the last answer of the Thread (the Thread ends with the end of a turn, and the item before it is the answer) as the window draws it now,
/// and none when that row is not drawn. Asked of the window's rows and of the pane's log, never of the view's own idea of its place.
fn last_answer(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> Option<[f32; 4]> {
    let items = cx
        .update(|cx| workspace.read(cx).panes[&THREAD].terminal.read(cx).chat().map(|log| log.items.len()))
        .expect("the pane has a Thread");
    spots(cx, handle, "chat-said-").get(&format!("chat-said-{}", items - 2)).copied()
}

/// Is the end of the Thread in the window: the last answer is drawn, and at least a part of it lies inside the box of the list.
fn end_in_sight(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> bool {
    let list = spots(cx, handle, "chat-transcript")["chat-transcript"];
    last_answer(cx, handle, workspace).is_some_and(|[_, top, _, height]| top < list[1] + list[3] && top + height > list[1])
}

/// Shows the tab `ix` and says so when the Thread is (or is not) in the window: a trip that did not hide the Thread proves nothing.
fn go_to_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, ix: usize) {
    with(cx, handle, workspace, |ws, window, cx| ws.select_tab_at(ix, window, cx));
    settle(cx, handle);
    assert_eq!(drawn(cx, handle), ix == 0, "the Thread is in the window when its tab is in front, and only then (tab {ix})");
}

/// What the agent says while the Thread is not drawn, as the pane takes it in: the batch is heard and the pane says once that it has news (`Terminal::handle_events` does), which is what
/// the Thread's list is told by. A batch that is heard and never said (what `Terminal::hears` does alone) leaves the list as it was: the rows that came are not in it, whether the tab
/// is hidden or not, and a test that told it so asked nothing of the follow (b5040).
fn tell(cx: &mut TestAppContext, workspace: &Entity<Workspace>, said: Vec<Event>) {
    cx.update(|cx| {
        workspace.read(cx).panes[&THREAD].terminal.clone().update(cx, |terminal, cx| {
            terminal.hears(&said, cx);
            cx.notify();
        })
    });
}

/// Reads the Thread away from its end and says which item it is read at.
fn read_away(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> usize {
    assert!(drawn(cx, handle), "the Thread's tab is in front");
    assert_eq!(place(cx, workspace), None, "a Thread begins at its end");
    assert!(end_in_sight(cx, handle, workspace), "a Thread begins at its end: its last answer is in the window");
    wheel(cx, handle, 900.0);
    let item = place(cx, workspace).expect("away from the end the Thread says where it is read");
    assert!(item > 0 && item < 55, "a way up from the end, and not at the start of the Thread: item {item}");
    assert!(!end_in_sight(cx, handle, workspace), "read away from its end, the last answer is not in the window (else `end_in_sight` could not tell)");
    item
}

#[gpui_kit::test]
fn a_thread_read_away_from_its_end_is_read_at_the_same_item_after_another_tab_was_shown_and_rows_came(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let item = read_away(cx, handle, &workspace);

    go_to_tab(cx, handle, &workspace, 1);
    // What the agent says while its tab is hidden: three answers, each with the end of its turn. (A message of the person among them is a turn of his own, which takes the reader to the end:
    // the test below.)
    tell(cx, &workspace, answers(20, 3));
    settle(cx, handle);
    go_to_tab(cx, handle, &workspace, 0);

    assert_eq!(place(cx, &workspace), Some(item), "the Thread is read at the item it was read at, not at its end and not at its start");
    assert!(!end_in_sight(cx, handle, &workspace), "the three answers that came while the tab was hidden are below the reader: the list was not taken to its end");

    // The control: the place is not a number that cannot move, the same reader goes on to the end with the wheel (one turn of it goes only so
    // far, as in `chat_ui::window_tests::reading_place`), and the end is drawn when it says so: its last answer is the newest one.
    for _ in 0..6 {
        wheel(cx, handle, -3000.0);
    }
    assert_eq!(place(cx, &workspace), None, "the reader who goes down to the end is at the end");
    // The question that was held back (b5040): the reader who goes down to the end sees the newest answer. It was held back because the window drew the answer that was the last before the trip and
    // none of the three that came while the tab was hidden; `tell` did not say that the pane had news, so the list was never given the rows (the fault was the test's, not the Thread's).
    assert!(end_in_sight(cx, handle, &workspace), "the reader who went down to the end is shown the newest answer, which came while the tab was hidden");
}

#[gpui_kit::test]
fn a_thread_read_away_from_its_end_is_read_at_the_same_item_after_another_tab_was_shown_and_nothing_came(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let item = read_away(cx, handle, &workspace);

    go_to_tab(cx, handle, &workspace, 1);
    go_to_tab(cx, handle, &workspace, 0);

    assert_eq!(place(cx, &workspace), Some(item));
    assert!(!end_in_sight(cx, handle, &workspace), "a place that is kept is not the end of the Thread");
}

#[gpui_kit::test]
fn a_thread_read_away_from_its_end_is_read_at_the_same_item_after_several_trips_and_an_answer_that_streams(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let item = read_away(cx, handle, &workspace);

    // A turn begins on its own (what woke the agent is no message of the person), the agent answers in pieces while the tab is hidden, and ends it.
    go_to_tab(cx, handle, &workspace, 1);
    tell(cx, &workspace, vec![Event::Started]);
    settle(cx, handle);
    go_to_tab(cx, handle, &workspace, 0);
    go_to_tab(cx, handle, &workspace, 1);
    tell(cx, &workspace, vec![Event::Said { text: "It is working on it, in pieces.".into(), fresh: true }]);
    tell(cx, &workspace, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]);
    settle(cx, handle);
    go_to_tab(cx, handle, &workspace, 0);

    assert_eq!(place(cx, &workspace), Some(item), "the reader who went away from the end is not taken to it by what came meanwhile");
    assert!(!end_in_sight(cx, handle, &workspace), "the answer that ended while the tab was hidden is not in the window: the list was not taken to its end");
}

#[gpui_kit::test]
fn a_thread_at_its_end_is_at_its_end_after_another_tab_was_shown_and_rows_came(cx: &mut TestAppContext) {
    // The other half of the same promise: a reader who was at the end of the Thread follows it, hidden or not.
    let (_guard, handle, workspace) = scene(cx);
    assert_eq!(place(cx, &workspace), None);
    assert!(end_in_sight(cx, handle, &workspace), "a Thread begins at its end: its last answer is in the window");

    go_to_tab(cx, handle, &workspace, 1);
    tell(cx, &workspace, answers(20, 3));
    settle(cx, handle);
    go_to_tab(cx, handle, &workspace, 0);

    assert_eq!(place(cx, &workspace), None, "read at the end, it is at the end of what came");
    // `None` is also what a list says that has laid out nothing, so the rows that the window draws are asked too (b5040): the newest answer, which came while the tab was hidden, is in the window.
    assert!(end_in_sight(cx, handle, &workspace), "a reader at the end of the Thread is shown its newest answer when the tab comes back");
}

#[gpui_kit::test]
fn a_message_of_the_person_that_came_while_the_tab_was_hidden_is_a_turn_of_his_own_and_takes_the_reader_to_the_end(cx: &mut TestAppContext) {
    // The rule of `motion::goes_to_end`: what the agent does leaves a reader where he reads, a turn that the person sent (`Came::You`) is one he wants to see go, wherever he was. The window
    // cannot tell that a message came from another window, so a Thread that is shown again with such a message in it is at its end.
    let (_guard, handle, workspace) = scene(cx);
    read_away(cx, handle, &workspace);

    go_to_tab(cx, handle, &workspace, 1);
    tell(cx, &workspace, turns(20, 1));
    settle(cx, handle);
    go_to_tab(cx, handle, &workspace, 0);

    assert_eq!(place(cx, &workspace), None, "a turn of the person is followed to its end");
    assert!(end_in_sight(cx, handle, &workspace), "and its answer is in the window");
}
