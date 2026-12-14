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
    // MENDED to the new fact: the good end of a turn stops a call that nobody said the end of (`ChatLog::settle_plain_calls`), so what the agent keeps running after its turn is a job that the
    // roster says runs apart.
    let job = |status| crate::acp::plan::Subagent {
        id: "srv".into(),
        index: 0,
        agent: "shell".into(),
        description: "Run the dev server".into(),
        status,
        parent_call: Some("srv".into()),
        detached: true,
        ..Default::default()
    };
    let mut events = a_thread(91);
    events.extend([
        Event::Started,
        Event::Subagents { items: vec![job(crate::acp::plan::AgentStatus::Running)] },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]);
    hear(cx, &workspace, 91, &events);
    assert!(due(cx, handle, &workspace).is_empty());
    minutes(40);
    assert!(due(cx, handle, &workspace).is_empty(), "something runs for the agent: its end would cut it short");
    hear(cx, &workspace, 91, &[Event::Subagents { items: vec![job(crate::acp::plan::AgentStatus::Completed)] }]);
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

/// A window with a Manager (the Thread of pane 91, with a turn behind it) and a helper that it started (pane 92, which the test makes a Thread or leaves as a terminal).
fn manager_and_helper(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = thread_window(cx, &[91, 92]);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.session.note_parent_pane(92, 91)));
    hear(cx, &workspace, 91, &a_thread(91));
    (guard, handle, workspace)
}

/// What the server says of the agent in pane `pane`.
fn server_says(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, state: Option<crate::wire::AgentState>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.status = state.map(crate::testkit::small::status));
    });
}

#[gpui_kit::test]
fn a_manager_whose_one_helper_has_finished_is_let_go_of_like_any_thread(cx: &mut TestAppContext) {
    use crate::wire::AgentState;
    crate::notify::pretend_active(Some(false));
    let (_guard, handle, workspace) = manager_and_helper(cx);
    hear(cx, &workspace, 92, &a_thread(92));
    server_says(cx, &workspace, 92, Some(AgentState::Done));
    assert!(due(cx, handle, &workspace).is_empty(), "the first look only learns what the Threads are");
    minutes(3);
    assert_eq!(due(cx, handle, &workspace), [92], "the helper that finished goes after two minutes, and the Manager that started it is not asked");
    minutes(26);
    assert_eq!(due(cx, handle, &workspace), [92], "29 minutes are not 30 for the Manager");
    minutes(2);
    assert_eq!(due(cx, handle, &workspace), [91, 92], "the Manager's tab and the helper's, both quiet for 31 minutes: a helper that has finished is not a reason to keep its Manager");
    // The helper failed instead: its report is told, and nothing of it is left to wait for.
    server_says(cx, &workspace, 92, Some(AgentState::Error));
    assert_eq!(due(cx, handle, &workspace), [91, 92], "a failed helper is a finished one");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_manager_that_waits_for_a_helper_that_works_asks_or_runs_a_command_stays_awake(cx: &mut TestAppContext) {
    use crate::wire::AgentState;
    crate::notify::pretend_active(Some(false));
    let (_guard, handle, workspace) = manager_and_helper(cx);
    hear(cx, &workspace, 92, &a_thread(92));
    assert!(due(cx, handle, &workspace).is_empty());
    minutes(40);
    // At work: a turn of the helper's own Thread is begun.
    hear(cx, &workspace, 92, &[Event::Working { doing: Some("Thinking".into()), secs: 1 }]);
    server_says(cx, &workspace, 92, Some(AgentState::Working));
    assert!(!due(cx, handle, &workspace).contains(&91), "its helper works: the Manager waits for it");
    // It asks the person something.
    hear(cx, &workspace, 92, &[Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 }]);
    let ask = Event::Ask { id: 1, what: crate::chat::AskKind::Permission, title: "Run the tests?".into(), details: Vec::new(), offers: vec!["Allow".into(), "Deny".into()], shape: Default::default() };
    hear(cx, &workspace, 92, &[ask]);
    server_says(cx, &workspace, 92, Some(AgentState::Waiting));
    assert!(!due(cx, handle, &workspace).contains(&91), "its helper asks: the Manager waits for the answer");
    hear(cx, &workspace, 92, &[Event::Answered { id: 1, label: Some("Allow".into()), ok: true }]);
    // It has finished, but a command that it started still runs.
    let server = Event::ToolBegan { id: "srv".into(), title: "Run the dev server".into(), kind: "execute".into(), parent: None, agent: None, args: None };
    hear(cx, &workspace, 92, &[server]);
    server_says(cx, &workspace, 92, Some(AgentState::Done));
    assert!(!due(cx, handle, &workspace).contains(&91), "its helper runs a command: the Manager waits for it");
    // The command ends: nothing is left, and the Manager has been quiet all that time.
    hear(cx, &workspace, 92, &[Event::ToolEnded { id: "srv".into(), title: "Run the dev server".into(), ok: true, details: Vec::new(), stopped: false }]);
    assert!(due(cx, handle, &workspace).contains(&91), "all that waited is over");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_helper_in_a_terminal_counts_while_it_works_or_asks_or_says_nothing_and_not_when_it_finished(cx: &mut TestAppContext) {
    use crate::wire::AgentState;
    crate::notify::pretend_active(Some(false));
    let (_guard, handle, workspace) = manager_and_helper(cx);
    assert!(due(cx, handle, &workspace).is_empty());
    minutes(40);
    // Nothing is known of it yet: it may be starting, so its Manager waits as it did before.
    assert_eq!(due(cx, handle, &workspace), Vec::<PaneId>::new(), "a helper that has said nothing");
    for (state, word) in [(AgentState::Working, "works"), (AgentState::Waiting, "asks")] {
        server_says(cx, &workspace, 92, Some(state));
        assert_eq!(due(cx, handle, &workspace), Vec::<PaneId>::new(), "a helper that {word}");
    }
    server_says(cx, &workspace, 92, Some(AgentState::Done));
    assert_eq!(due(cx, handle, &workspace), [91], "a helper that has finished");
    crate::notify::pretend_active(None);
}

// ---- the count, the helper that finished, and the person's own word ------------------------------------------------------------------------

use crate::workspace::asleep::Cause;

/// A window with a Thread, with a turn behind it, in each of the panes `ids`, side by side, the keyboard in the first.
fn threads(cx: &mut TestAppContext, ids: &[PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = thread_window(cx, ids);
    for id in ids {
        hear(cx, &workspace, *id, &a_thread(*id));
    }
    (guard, handle, workspace)
}

/// What the window said last on the pane's foot line.
fn said_on(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| workspace.read(cx).panes[&pane].note.as_ref().map(|note| note.text.clone()))
}

/// What the window asked the Thread in `pane` to sleep for, where it asked.
fn slept_for(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<Cause> {
    cx.update(|cx| workspace.read(cx).slept_for(pane))
}

/// The person says `Sleep` of the Thread in `pane`.
fn person_says_sleep(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.sleep_thread(pane, window, cx))).expect("the window is open");
}

/// The person runs a command of the palette.
fn person_runs(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
}

/// Whether the palette lists the command now.
fn listed(cx: &mut TestAppContext, workspace: &Entity<Workspace>, command: Command) -> bool {
    cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(command)))
}

/// What a Thread says when its agent says nothing of how it comes back: its card is not known, so it never sleeps by the clock or the count.
fn a_thread_that_cannot_come_back(pane: PaneId) -> Vec<Event> {
    let mut events = a_thread(pane);
    events[1] = Event::Hello { who: "Nobody".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("watch-{pane}")) };
    events
}

#[gpui_kit::test]
fn when_more_threads_stand_idle_than_the_window_keeps_the_ones_quiet_the_longest_go_after_two_minutes_and_the_rest_by_the_time(cx: &mut TestAppContext) {
    crate::notify::pretend_active(Some(false));
    let (_guard, handle, workspace) = threads(cx, &[91, 92, 93, 94, 95, 96, 97]);
    assert!(due(cx, handle, &workspace).is_empty(), "the first look only learns what the Threads are");
    minutes(1);
    // Six of the seven are told something now: the first is the one that has been quiet the longest.
    for pane in [92, 93, 94, 95, 96, 97] {
        hear(cx, &workspace, pane, &[Event::Said { text: "One more thing.".into(), fresh: true }]);
    }
    assert!(due(cx, handle, &workspace).is_empty(), "seven stand idle and the window keeps six, but the first has been quiet for a minute and not for two");
    minutes(1);
    assert_eq!(due(cx, handle, &workspace), [91], "the one that was quiet the longest goes, and only that one: it is one over what the window keeps");
    // It sleeps (the engine tells the window): six stand idle, which is what the window keeps.
    hear(cx, &workspace, 91, &[Event::Asleep { on: true }]);
    minutes(10);
    assert!(due(cx, handle, &workspace).is_empty(), "six idle Threads are not too many, and ten minutes are not thirty");
    minutes(21);
    assert_eq!(due(cx, handle, &workspace), [92, 93, 94, 95, 96, 97], "the rest go by the time that the setting says");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn the_count_has_only_the_threads_that_are_idle_and_out_of_front_and_one_whose_agent_cannot_come_back_counts_but_does_not_go(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = threads(cx, &[91, 92, 93, 94, 95, 96, 97]);
    // The window is in front and the first pane has the keyboard: the person is at that Thread, so six are idle and out of front.
    crate::notify::pretend_active(Some(true));
    assert!(due(cx, handle, &workspace).is_empty());
    minutes(3);
    assert!(due(cx, handle, &workspace).is_empty(), "the Thread that has the keyboard is not counted: six are what the window keeps");
    // The window goes to the back: the person is at none of them, and the one that has been quiet the longest is over the six.
    crate::notify::pretend_active(Some(false));
    assert_eq!(due(cx, handle, &workspace), [91]);
    // One of the others is at work: it is not idle, and the Threads that are idle are six again.
    hear(cx, &workspace, 92, &[Event::Started]);
    assert!(due(cx, handle, &workspace).is_empty(), "a Thread that works is not counted");
    // Its turn ends: it is idle, but it was told something just now, so the one that goes is still the one that was quiet the longest.
    hear(cx, &workspace, 92, &[Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 }]);
    assert_eq!(due(cx, handle, &workspace), [91]);
    // The first Thread is one whose agent says nothing of how it comes back: it counts for the six, and the next one is let go in its place.
    hear(cx, &workspace, 91, &a_thread_that_cannot_come_back(91));
    minutes(3);
    assert_eq!(due(cx, handle, &workspace), [93], "the agent that cannot come back is not asked, and the longest quiet that can is");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_helper_that_finished_and_was_read_goes_after_two_minutes_and_one_that_was_not_read_waits_for_the_time(cx: &mut TestAppContext) {
    use crate::wire::AgentState;
    crate::notify::pretend_active(Some(false));
    let (_guard, handle, workspace) = manager_and_helper(cx);
    hear(cx, &workspace, 92, &a_thread(92));
    server_says(cx, &workspace, 92, Some(AgentState::Done));
    assert!(due(cx, handle, &workspace).is_empty(), "the first look only learns what the Threads are");
    minutes(1);
    assert!(due(cx, handle, &workspace).is_empty(), "a minute is not two");
    minutes(1);
    assert_eq!(due(cx, handle, &workspace), [92], "the helper finished and its tab was seen: it goes after two minutes, and the Manager that started it waits for the time like any Thread");
    // Nobody has looked at its tab since it finished: its report is not read, and it keeps its agent for the time.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.panes.get_mut(&92).expect("the pane is open").attention = true));
    minutes(5);
    assert!(due(cx, handle, &workspace).is_empty(), "a helper that finished and was not read is kept");
    minutes(25);
    assert_eq!(due(cx, handle, &workspace), [91, 92], "30 minutes of quiet is the time for every Thread, and the Manager has no helper at work any more");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_helper_that_finished_goes_after_two_minutes_only_where_every_other_fact_of_the_thread_lets_it_go(cx: &mut TestAppContext) {
    use crate::wire::AgentState;
    crate::notify::pretend_active(Some(false));
    let (_guard, handle, workspace) = manager_and_helper(cx);
    // The helper finished, but a command that it started still runs: it is cut short by its end, as any Thread's.
    let mut events = a_thread(92);
    events.push(Event::ToolBegan { id: "srv".into(), title: "Run the dev server".into(), kind: "execute".into(), parent: None, agent: None, args: None });
    hear(cx, &workspace, 92, &events);
    server_says(cx, &workspace, 92, Some(AgentState::Done));
    assert!(due(cx, handle, &workspace).is_empty());
    minutes(3);
    assert!(due(cx, handle, &workspace).is_empty(), "a command that runs keeps it, and its Manager waits for it");
    // A helper that works is no finished helper: its Manager waits, and it keeps to the time.
    hear(cx, &workspace, 92, &[Event::ToolEnded { id: "srv".into(), title: "Run the dev server".into(), ok: true, details: Vec::new(), stopped: false }]);
    server_says(cx, &workspace, 92, Some(AgentState::Working));
    minutes(3);
    assert!(due(cx, handle, &workspace).is_empty(), "a helper that works: not after two minutes");
    server_says(cx, &workspace, 92, Some(AgentState::Done));
    assert!(due(cx, handle, &workspace).is_empty(), "it finished just now: the two minutes are counted from the look that saw it quiet");
    minutes(2);
    assert_eq!(due(cx, handle, &workspace), [92], "it finished, and two minutes of quiet are enough");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn off_turns_off_the_time_the_count_and_the_helper_rule_and_the_persons_own_sleep_still_works(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    crate::notify::pretend_active(Some(false));
    let (_guard, handle, workspace) = threads(cx, &[91, 92, 93, 94, 95, 96, 97]);
    // The second Thread is a helper of the first that finished and was read.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.session.note_parent_pane(92, 91)));
    server_says(cx, &workspace, 92, Some(crate::wire::AgentState::Done));
    let config = Config::parse("thread_sleep = \"off\"").expect("a file that the config reads");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config = config));
    assert!(due(cx, handle, &workspace).is_empty());
    minutes(600);
    assert!(due(cx, handle, &workspace).is_empty(), "Off lets none go: not by the time, nor by the count of seven, nor a helper that finished");
    person_says_sleep(cx, handle, &workspace, 93);
    assert_eq!(slept_for(cx, &workspace, 93), Some(Cause::Person), "the person's own word still works");
    assert_eq!(said_on(cx, &workspace, 93), None, "and says nothing: the chip says the rest");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn the_persons_own_sleep_goes_at_once_though_the_pane_is_in_front_and_where_a_fact_holds_it_one_line_says_which(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace) = threads(cx, &[91, 92, 93, 94, 95, 96]);
    // 92 is at work, 93 asks, 94's agent says nothing of how it comes back, 95 is a Manager whose helper (96) is at work.
    hear(cx, &workspace, 92, &[Event::Started]);
    let ask = Event::Ask { id: 1, what: crate::chat::AskKind::Permission, title: "Run the tests?".into(), details: Vec::new(), offers: vec!["Allow".into(), "Deny".into()], shape: Default::default() };
    hear(cx, &workspace, 93, &[ask]);
    hear(cx, &workspace, 94, &a_thread_that_cannot_come_back(94));
    cx.update(|cx| workspace.update(cx, |ws, _| ws.session.note_parent_pane(96, 95)));
    server_says(cx, &workspace, 96, Some(crate::wire::AgentState::Working));
    // The first Thread has the keyboard of the window in front, and nothing has been quiet for any time: the person says Sleep, and it goes.
    person_says_sleep(cx, handle, &workspace, 91);
    assert_eq!(slept_for(cx, &workspace, 91), Some(Cause::Person), "no wait, and being in front is no reason");
    assert_eq!(said_on(cx, &workspace, 91), None, "where it goes nothing is said: the chip says the rest");
    let held = [
        (92, "Not now: it is working"),
        (93, "Not now: it waits for your answer"),
        (94, "It cannot sleep: its agent may not come back with what was said"),
        (95, "Not now: something it started is still running"),
    ];
    for (pane, words) in held {
        person_says_sleep(cx, handle, &workspace, pane);
        assert_eq!(said_on(cx, &workspace, pane).as_deref(), Some(words), "pane {pane}");
        assert_eq!(slept_for(cx, &workspace, pane), None, "pane {pane}: it stays awake");
    }
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn sleep_idle_tabs_asks_every_thread_that_may_go_but_the_one_with_the_keyboard_and_says_how_many(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace) = threads(cx, &[91, 92, 93, 94]);
    hear(cx, &workspace, 93, &[Event::Started]);
    person_runs(cx, handle, &workspace, Command::SleepIdleTabs);
    for (pane, cause) in [(91, None), (92, Some(Cause::Person)), (93, None), (94, Some(Cause::Person))] {
        assert_eq!(slept_for(cx, &workspace, pane), cause, "pane {pane}: the one with the keyboard is `Sleep`'s, and one at work stays");
    }
    assert_eq!(said_on(cx, &workspace, 91).as_deref(), Some("2 idle tabs put to sleep"), "said where the person is");
    // They sleep (the engine tells the window): what is left is the Thread at work, which stays.
    hear(cx, &workspace, 92, &[Event::Asleep { on: true }]);
    hear(cx, &workspace, 94, &[Event::Asleep { on: true }]);
    person_runs(cx, handle, &workspace, Command::SleepIdleTabs);
    assert_eq!(said_on(cx, &workspace, 91).as_deref(), Some("No idle tab could sleep now"));
    assert_eq!(slept_for(cx, &workspace, 93), None);
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn the_palette_lists_sleep_for_a_thread_whose_agent_is_up_and_sleep_idle_tabs_where_another_one_is(cx: &mut TestAppContext) {
    crate::notify::pretend_active(Some(false));
    let (_guard, _handle, workspace) = thread_window(cx, &[91, 92]);
    assert!(!listed(cx, &workspace, Command::SleepThread) && !listed(cx, &workspace, Command::SleepIdleTabs), "plain shells have no agent to let go of");
    hear(cx, &workspace, 91, &a_thread(91));
    assert!(listed(cx, &workspace, Command::SleepThread), "the pane with the keyboard is a Thread whose agent is up");
    assert!(!listed(cx, &workspace, Command::SleepIdleTabs), "no other pane is a Thread");
    hear(cx, &workspace, 92, &a_thread(92));
    assert!(listed(cx, &workspace, Command::SleepIdleTabs), "another Thread has an agent that is up");
    hear(cx, &workspace, 91, &[Event::Asleep { on: true }]);
    assert!(!listed(cx, &workspace, Command::SleepThread), "a Thread that sleeps has nothing to let go of");
    assert!(listed(cx, &workspace, Command::SleepIdleTabs));
    hear(cx, &workspace, 92, &[Event::Asleep { on: true }]);
    assert!(!listed(cx, &workspace, Command::SleepIdleTabs), "every Thread sleeps");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_pane_that_is_closed_takes_its_watch_with_it_though_no_look_of_the_timer_has_come(cx: &mut TestAppContext) {
    crate::notify::pretend_active(Some(false));
    let (_guard, handle, workspace) = threads(cx, &[91, 92]);
    // The person's own `Sleep` is a look at the Threads, as the timer's is, and gives each of them its watch.
    person_says_sleep(cx, handle, &workspace, 92);
    let watched = |cx: &mut TestAppContext| {
        let mut ids = cx.update(|cx| workspace.read(cx).idle.panes_kept().into_iter().flat_map(|(_, ids)| ids).collect::<Vec<_>>());
        ids.sort();
        ids
    };
    assert_eq!(watched(cx), [91, 92], "the look gave each Thread pane its watch");
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_pane_by_id(92, window, cx))).expect("the window is open");
    assert_eq!(watched(cx), [91], "the watch of a pane that is closed goes at the close: the timer's look is rarer while every Thread is quiet, and the walk of the window's model finds a table that keeps it");
    assert_eq!(slept_for(cx, &workspace, 92), None, "what put it to sleep is nobody's once the pane is gone");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn the_look_writes_down_what_it_found_for_a_thread_where_that_changes_and_not_at_each_look(cx: &mut TestAppContext) {
    use crate::workspace::asleep::{Verdict, Why};
    crate::notify::pretend_active(Some(false));
    let (_guard, handle, workspace) = thread_window(cx, &[91]);
    hear(cx, &workspace, 91, &a_thread(91));
    let noted = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).idle.noted(91));
    assert_eq!(noted(cx), None, "nothing was looked at yet");
    due(cx, handle, &workspace);
    assert_eq!(noted(cx), Some(Verdict::Stay(Why::NotQuietYet)), "the first look finds a Thread that has not been quiet yet");
    minutes(5);
    due(cx, handle, &workspace);
    assert_eq!(noted(cx), Some(Verdict::Stay(Why::NotQuietYet)), "the same finding is not written again");
    minutes(27);
    due(cx, handle, &workspace);
    assert_eq!(noted(cx), Some(Verdict::Sleep), "a Thread that was quiet for as long as Settings says is found to go");
    crate::notify::pretend_active(None);
}
