//! The window's look at its Threads (`asleep_watch.rs`, g_asleep): which Threads are to be let go of when the clock says so, and which never
//! are. The rule itself, one test for each reason to stay, is `workspace::asleep`; what the engine does is `acp::tests::asleep`. Time here is the
//! window's own clock (`widgets::advance_clock`), so no test waits: a look is made by hand (`threads_to_let_go`) as the timer makes it. The window
//! is GPUI's test platform; `notify::pretend_active` says whether it is the one in front.
use crate::chat::Event;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use crate::workspace::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// A window with one tab of the panes `ids` side by side (stand-ins: nothing runs in them), the keyboard in the first.
pub(super) fn thread_window(cx: &mut TestAppContext, ids: &[PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let ids = ids.to_vec();
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &ids, "asleep-watch", window, cx);
        ws.focus_current(window, cx);
        ws
    })
}

/// What the agent of the Claude Thread in `pane` says when a turn is behind it and it waits: a session that it can go back to.
pub(super) fn a_thread(pane: PaneId) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("watch-{pane}")) },
        Event::Wakeable { can: true },
        Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "src/main.rs calls it twice.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

pub(super) fn hear(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, events: &[Event]) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
    });
    cx.run_until_parked();
}

/// The panes that the window would ask to let their agents go now, as the timer's look finds them.
fn due(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let mut ids = ws.threads_to_let_go(window, cx);
            ids.sort();
            ids
        })
    })
    .expect("the window is open")
}

pub(super) fn minutes(count: u64) {
    widgets::advance_clock(Duration::from_secs(count * 60));
}

#[gpui_kit::test]
fn a_thread_that_was_quiet_for_half_an_hour_is_to_be_let_go_and_what_it_is_told_begins_the_time_again(cx: &mut TestAppContext) {
    crate::notify::pretend_active(Some(false));
    let (_guard, handle, workspace) = thread_window(cx, &[91]);
    hear(cx, &workspace, 91, &a_thread(91));
    assert_eq!(due(cx, handle, &workspace), Vec::<PaneId>::new(), "the first look only learns what the Thread is");
    minutes(29);
    assert!(due(cx, handle, &workspace).is_empty(), "29 minutes are not 30");
    minutes(2);
    assert_eq!(due(cx, handle, &workspace), [91], "31 minutes of quiet, and nothing in the way");
    // Something is said in it: the quiet time begins again at the look that sees it.
    hear(cx, &workspace, 91, &[Event::Said { text: "One more thing.".into(), fresh: true }]);
    assert!(due(cx, handle, &workspace).is_empty());
    minutes(29);
    assert!(due(cx, handle, &workspace).is_empty());
    minutes(2);
    assert_eq!(due(cx, handle, &workspace), [91]);
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn only_the_pane_that_has_the_keyboard_of_a_window_in_front_is_kept_awake(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = thread_window(cx, &[91, 92]);
    hear(cx, &workspace, 91, &a_thread(91));
    hear(cx, &workspace, 92, &a_thread(92));
    crate::notify::pretend_active(Some(true));
    assert!(due(cx, handle, &workspace).is_empty());
    minutes(31);
    // The first pane has the keyboard: the person is there. The other Thread is in view and sleeps like one that is hidden.
    assert_eq!(due(cx, handle, &workspace), [92]);
    // The window goes to the back: the person is not there at all.
    crate::notify::pretend_active(Some(false));
    assert_eq!(due(cx, handle, &workspace), [91, 92]);
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_thread_whose_agent_keeps_a_command_running_is_not_let_go_of_until_it_ends(cx: &mut TestAppContext) {
    crate::notify::pretend_active(Some(false));
    let (_guard, handle, workspace) = thread_window(cx, &[91]);
    let server = |ended: bool| -> Vec<Event> {
        let began = Event::ToolBegan { id: "srv".into(), title: "Run the dev server".into(), kind: "execute".into(), parent: None, agent: None, args: None };
        let mut events = vec![Event::Started, began, Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 }];
        if ended {
            events.push(Event::ToolEnded { id: "srv".into(), title: "Run the dev server".into(), ok: true, details: Vec::new(), stopped: false });
        }
        events
    };
    let mut events = a_thread(91);
    events.extend(server(false));
    hear(cx, &workspace, 91, &events);
    assert!(due(cx, handle, &workspace).is_empty());
    minutes(40);
    assert!(due(cx, handle, &workspace).is_empty(), "something runs for the agent: its end would cut it short");
    hear(cx, &workspace, 91, &[Event::ToolEnded { id: "srv".into(), title: "Run the dev server".into(), ok: true, details: Vec::new(), stopped: false }]);
    assert!(due(cx, handle, &workspace).is_empty(), "the end is something that happened: the time begins again");
    minutes(31);
    assert_eq!(due(cx, handle, &workspace), [91]);
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_thread_that_is_asleep_a_pane_that_is_no_thread_and_one_that_closed_are_not_looked_at_again(cx: &mut TestAppContext) {
    crate::notify::pretend_active(Some(false));
    let (_guard, handle, workspace) = thread_window(cx, &[91, 92]);
    hear(cx, &workspace, 91, &a_thread(91));
    assert!(due(cx, handle, &workspace).is_empty());
    minutes(31);
    assert_eq!(due(cx, handle, &workspace), [91], "pane 92 is a plain shell and is never asked");
    // It was told that it sleeps: it is not asked again, and the time is kept for when it wakes.
    hear(cx, &workspace, 91, &[Event::Asleep { on: true }]);
    assert!(due(cx, handle, &workspace).is_empty());
    minutes(31);
    assert!(due(cx, handle, &workspace).is_empty(), "a Thread that sleeps is not asked to sleep");
    // Woken (a message, a press): the first minute is a grace, and then the time is counted from the wake.
    hear(cx, &workspace, 91, &[Event::Asleep { on: false }, Event::Hello { who: "Claude".into(), cwd: "/w/91".into(), ready: true, session: Some("watch-91".into()) }]);
    assert!(due(cx, handle, &workspace).is_empty());
    minutes(29);
    assert!(due(cx, handle, &workspace).is_empty(), "the time begins again at the wake");
    minutes(2);
    assert_eq!(due(cx, handle, &workspace), [91]);
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn the_time_is_the_one_the_setting_says_and_off_never_lets_a_thread_go(cx: &mut TestAppContext) {
    crate::notify::pretend_active(Some(false));
    let (_guard, handle, workspace) = thread_window(cx, &[91]);
    let say = |cx: &mut TestAppContext, word: &str| {
        let config = Config::parse(&format!("thread_sleep = \"{word}\"")).unwrap();
        cx.update(|cx| workspace.update(cx, |ws, _| ws.config = config));
    };
    hear(cx, &workspace, 91, &a_thread(91));
    // Off is the way it was before this existed: the Thread keeps its agent for as long as it is open, however long it is quiet.
    say(cx, "off");
    assert!(due(cx, handle, &workspace).is_empty());
    minutes(600);
    assert!(due(cx, handle, &workspace).is_empty(), "off lets no Thread go");
    // The Thread was quiet all that time: said again as ten minutes, the next look lets it go.
    say(cx, "10m");
    assert_eq!(due(cx, handle, &workspace), [91]);
    // Something is said in it, and ten minutes are counted from there.
    hear(cx, &workspace, 91, &[Event::Said { text: "One more thing.".into(), fresh: true }]);
    assert!(due(cx, handle, &workspace).is_empty());
    minutes(9);
    assert!(due(cx, handle, &workspace).is_empty(), "9 minutes are not 10");
    minutes(2);
    assert_eq!(due(cx, handle, &workspace), [91]);
    // Half an hour again: the 11 minutes that were enough are not.
    say(cx, "30m");
    assert!(due(cx, handle, &workspace).is_empty());
    minutes(20);
    assert_eq!(due(cx, handle, &workspace), [91]);
    crate::notify::pretend_active(None);
}
