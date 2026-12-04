//! The look that the window makes at its panes every second (`tune_history`) also looks at the rows of the Threads that are out of sight: a Thread that nobody has read for a while gives its
//! rows to a file (`chat::Rows`), at once where the system is short of memory, and the Thread in front keeps its own. The window is GPUI's test platform and the panes are stand-ins.

use super::asleep_watch_tests::hear;
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat::Event;
use crate::chat::filed_rows::{MIN_ROWS, QUIET_LOOKS};
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A Thread that has been told `turns` turns of three rows each (the question, the answer and the footer).
fn a_thread_of(turns: usize) -> Vec<Event> {
    let mut events = vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("rows-filed".into()) },
    ];
    for turn in 0..turns {
        events.push(Event::User { text: format!("Question {turn}"), queued: false, files: Vec::new() });
        events.push(Event::Said { text: format!("Answer {turn}."), fresh: true });
        events.push(Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 });
    }
    events
}

/// A window of two tabs: the Thread `91` in the first, the Thread `92` in the second, which is in front.
fn two_threads(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[91], "behind", window, cx);
        tab_of(&mut ws, &[92], "front", window, cx);
        ws.active = 1;
        ws.focus_current(window, cx);
        ws
    })
}

/// A window of four tabs: the Threads `91`, `92` and `93` behind, and the Thread `94` in front.
fn four_threads(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (pane, name) in [(91, "first"), (92, "second"), (93, "third"), (94, "front")] {
            tab_of(&mut ws, &[pane], name, window, cx);
        }
        ws.active = 3;
        ws.focus_current(window, cx);
        ws
    })
}

fn is_filed(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).chat().is_some_and(|log| log.items.is_filed()))
}

/// How many quiet looks the rows of the Thread in `pane` have counted (for the words of an assert about the looks).
fn quiet_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> u32 {
    cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).chat().map_or(0, |log| log.items.quiet_looks()))
}

fn look(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, after: Duration) {
    cx.update_window(handle, |_, _, cx| workspace.update(cx, |ws, cx| ws.tune_history_after(after, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn a_thread_out_of_sight_gives_its_rows_to_a_file_after_enough_quiet_looks_and_the_thread_in_front_keeps_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_threads(cx);
    let turns = MIN_ROWS / 3 + 5;
    hear(cx, &workspace, 91, &a_thread_of(turns));
    hear(cx, &workspace, 92, &a_thread_of(turns));
    // What was told is a touch: the first look only sees it, and the quiet looks are counted from the next.
    look(cx, handle, &workspace, Duration::from_secs(5));
    for look_at in 1..QUIET_LOOKS {
        look(cx, handle, &workspace, Duration::from_secs(5));
        assert!(!is_filed(cx, &workspace, 91), "look {look_at} is not enough: {} quiet looks are counted", quiet_of(cx, &workspace, 91));
    }
    look(cx, handle, &workspace, Duration::from_secs(5));
    assert!(is_filed(cx, &workspace, 91), "the Thread behind has its rows in the file after {QUIET_LOOKS} quiet looks");
    assert!(!is_filed(cx, &workspace, 92), "the Thread in front is never looked at for it");
    // What reads a row brings all of them back, and the count of them never moved.
    let rows = cx.update(|cx| workspace.read(cx).panes[&91].terminal.read(cx).chat().map_or(0, |log| log.items.len()));
    assert_eq!(rows, 3 * turns);
    let last = cx.update(|cx| workspace.read(cx).panes[&91].terminal.read(cx).chat().and_then(|log| log.items.last().cloned()));
    assert!(matches!(last, Some(crate::chat::Item::Footer { .. })), "the last row is the footer of the last turn: {last:?}");
    assert!(!is_filed(cx, &workspace, 91));
}

#[gpui_kit::test]
fn a_change_of_focus_is_not_a_quiet_look_and_only_the_windows_own_looks_are_counted(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_threads(cx);
    hear(cx, &workspace, 91, &a_thread_of(MIN_ROWS / 3 + 5));
    look(cx, handle, &workspace, Duration::from_secs(5));
    // The Thread behind is left alone through more changes of focus than it needs quiet looks, as a person moves between tabs and panes within a minute: none of them is a second of quiet.
    for _ in 0..QUIET_LOOKS * 2 {
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    }
    assert!(!is_filed(cx, &workspace, 91), "changes of focus are no looks of the window's own: {} quiet looks are counted", quiet_of(cx, &workspace, 91));
    for _ in 0..QUIET_LOOKS - 1 {
        look(cx, handle, &workspace, Duration::from_secs(5));
        assert!(!is_filed(cx, &workspace, 91));
    }
    look(cx, handle, &workspace, Duration::from_secs(5));
    assert!(is_filed(cx, &workspace, 91), "the window's own looks are counted as they were");
}

#[gpui_kit::test]
fn a_thread_that_is_read_between_the_looks_begins_its_quiet_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_threads(cx);
    hear(cx, &workspace, 91, &a_thread_of(MIN_ROWS / 3 + 5));
    look(cx, handle, &workspace, Duration::from_secs(5));
    for _ in 0..QUIET_LOOKS - 1 {
        look(cx, handle, &workspace, Duration::from_secs(5));
    }
    // One look short of the file. A row is read (the person looked at the Thread's card, a notice read its words): the count begins again at the next look.
    let first = cx.update(|cx| workspace.read(cx).panes[&91].terminal.read(cx).chat().and_then(|log| log.items.first().cloned()));
    assert!(first.is_some());
    look(cx, handle, &workspace, Duration::from_secs(5));
    for _ in 0..QUIET_LOOKS - 1 {
        look(cx, handle, &workspace, Duration::from_secs(5));
        assert!(!is_filed(cx, &workspace, 91));
    }
    look(cx, handle, &workspace, Duration::from_secs(5));
    assert!(is_filed(cx, &workspace, 91));
}

#[gpui_kit::test]
fn a_system_short_of_memory_has_the_rows_of_a_thread_out_of_sight_filed_at_once(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_threads(cx);
    hear(cx, &workspace, 91, &a_thread_of(MIN_ROWS / 3 + 5));
    hear(cx, &workspace, 92, &a_thread_of(MIN_ROWS / 3 + 5));
    look(cx, handle, &workspace, Duration::ZERO);
    assert!(is_filed(cx, &workspace, 91));
    assert!(!is_filed(cx, &workspace, 92), "the Thread in front is not touched");
}

#[gpui_kit::test]
fn a_short_thread_out_of_sight_is_left_as_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_threads(cx);
    hear(cx, &workspace, 91, &a_thread_of(MIN_ROWS / 3 - 5));
    for _ in 0..QUIET_LOOKS * 2 {
        look(cx, handle, &workspace, Duration::from_secs(5));
    }
    look(cx, handle, &workspace, Duration::ZERO);
    assert!(!is_filed(cx, &workspace, 91));
}

#[gpui_kit::test]
fn threads_that_went_quiet_together_are_filed_one_to_each_look(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = four_threads(cx);
    let turns = MIN_ROWS / 3 + 5;
    for pane in [91, 92, 93, 94] {
        hear(cx, &workspace, pane, &a_thread_of(turns));
    }
    let behind = |cx: &mut TestAppContext| [91, 92, 93].into_iter().filter(|pane| is_filed(cx, &workspace, *pane)).count();
    look(cx, handle, &workspace, Duration::from_secs(5));
    for _ in 0..QUIET_LOOKS - 1 {
        look(cx, handle, &workspace, Duration::from_secs(5));
    }
    let counted = [91, 92, 93].map(|pane| quiet_of(cx, &workspace, pane));
    assert_eq!(behind(cx), 0, "one look short of the quiet that they wait for: {counted:?} quiet looks are counted");
    for filed in 1..=3 {
        look(cx, handle, &workspace, Duration::from_secs(5));
        assert_eq!(behind(cx), filed, "the look files one Thread's rows and leaves the others due");
    }
    assert!(!is_filed(cx, &workspace, 94), "the Thread in front is never filed");
}
