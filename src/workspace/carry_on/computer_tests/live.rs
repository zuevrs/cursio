//! A Computer whose session server was replaced while its window stayed open (`Workspace::carry_on_lost`): the Computer restarted, the link came up again with another server,
//! and every pane of the window went with the old one (`Terminal::lost`). Each pane is made again where it stood, and the agents that were in them come back by themselves, as they do
//! in a window that is opened after the restart (the tests above): no click on `Resume thread` and no line typed.
//! No agent runs: a pane is a stand-in, a Thread is one that has heard its `Hello`, a screen is one whose status names its agent and session, and the Computer is the far end of
//! the tests above, which says which of the programs of the chat list it has.

use super::*;
use crate::chat;
use crate::session::{Condition, News};
use crate::workspace::door_tests::tab_of;

/// The panes `ids` hear that their server is gone, as each does when the link comes up with another server (`Incoming::Lost`).
fn gone_with_the_server(cx: &mut TestAppContext, ws: &Entity<Workspace>, ids: &[PaneId]) {
    cx.update(|cx| {
        let terminals: Vec<Entity<Terminal>> = ids.iter().map(|id| ws.read(cx).panes[id].terminal.clone()).collect();
        for terminal in terminals {
            terminal.update(cx, |terminal, _| terminal.lost = true);
        }
    });
}

/// The panes of the first tab, in the order they stand.
fn leaves(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| ws.read(cx).tabs[0].root.leaves())
}

/// The window looks at its panes, as it does when the pause after the link came up has passed.
fn replaced(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.carry_on_lost(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The window is told `news`, as the session tells it.
fn news(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, news: News) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.on_news(news, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The time that the window waits for its panes to hear of the link, gone by.
fn pause_passes(cx: &mut TestAppContext) {
    cx.executor().advance_clock(LOST_SETTLE + Duration::from_millis(10));
    cx.run_until_parked();
}

/// Pane `id` shows the agent `agent` in its own screen, in `session`: what the agent says of itself through its hooks.
fn in_a_screen(cx: &mut TestAppContext, ws: &Entity<Workspace>, id: PaneId, agent: &str, session: &str) {
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&id].terminal.clone();
        terminal.update(cx, |terminal, _| {
            terminal.status = Some(PaneStatus {
                state: AgentState::Waiting,
                message: None,
                serial: 1,
                task: None,
                activity: None,
                agent: Some(agent.into()),
                subagents: Vec::new(),
                session: Some(session.into()),
                doing: None,
            });
            terminal.agent_says_session(session);
        });
    });
}

/// Pane `id` is the Thread of `agent`, in `session`: it has heard the agent's hello.
fn in_a_thread(cx: &mut TestAppContext, ws: &Entity<Workspace>, id: PaneId, agent: &str, session: &str) {
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&id].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[chat::Event::Reset, chat::Event::Hello { who: agent.into(), cwd: "/tmp".into(), ready: true, session: Some(session.into()) }], cx);
        });
    });
}

/// The Computer that the window asks, as it does when it opens: it says that these are the programs on it.
fn with_a_far_end(cx: &mut TestAppContext, ws: &Entity<Workspace>, programs: &[&str]) {
    let programs: Vec<String> = programs.iter().map(|word| word.to_string()).collect();
    cx.update(|cx| ws.update(cx, |ws, _| ws.far = Some(computer_that_has("build-box", &programs))));
}

/// What each pane of every tab was started with, in the order they stand: the line typed into it, or none for a shell that nothing was typed into.
fn started_everywhere(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<Option<String>> {
    cx.update(|cx| {
        let ws = ws.read(cx);
        ws.tabs.iter().flat_map(|tab| tab.root.leaves()).map(|id| ws.panes[&id].terminal.read(cx).initial_command().map(str::to_string)).collect()
    })
}

#[gpui_kit::test]
fn the_panes_of_a_computer_whose_server_was_replaced_come_back_as_shells_where_they_stood(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-live-shells");
    let (_guard, handle, ws) = restored(cx, layout(&[(10, None), (11, None)]), Given::default());
    let before = leaves(cx, &ws);
    // Since the layout was written the person has moved the first shell to another folder and named the pane, and has the second one zoomed, with the keyboard in it.
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.panes.get_mut(&before[0]).expect("the first pane").given_name = Some("build".to_string());
            ws.panes[&before[0]].terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/tmp/one")));
            ws.tabs[0].focused = before[1];
            ws.tabs[0].zoomed = Some(before[1]);
        })
    });
    gone_with_the_server(cx, &ws, &before);
    replaced(cx, handle, &ws);
    let after = leaves(cx, &ws);
    assert_eq!(after.len(), 2, "the tab keeps its two panes");
    assert!(after.iter().all(|id| !before.contains(id)), "each pane is made again: {before:?} became {after:?}");
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert!(before.iter().all(|id| !ws.panes.contains_key(id)), "the panes that went are let go of");
        let first = ws.panes[&after[0]].terminal.read(cx);
        assert_eq!(first.cwd.as_deref(), Some(Path::new("/tmp/one")), "the shell stands in the folder that the pane was last in");
        assert_eq!(first.revive, Some(before[0]), "and shows the screen that the pane had");
        assert!(!first.lost, "it is a pane of the server that is there now");
        assert_eq!(ws.panes[&after[0]].given_name.as_deref(), Some("build"), "the name that a person gave the pane goes on");
        let second = ws.panes[&after[1]].terminal.read(cx);
        assert_eq!(second.cwd.as_deref(), Some(Path::new("/tmp")), "a pane that did not move stands where the layout had it");
        assert_eq!(ws.tabs[0].focused, after[1], "the keyboard is where it was");
        assert_eq!(ws.tabs[0].zoomed, Some(after[1]), "and so is the zoom");
        assert!(ws.server_replaced, "the window knows that the list it met the server with is the old one's");
    });
    assert_eq!(started_with(cx, &ws), [None, None], "nothing was typed into a shell that held no agent");
}

#[gpui_kit::test]
fn the_agents_in_the_lost_panes_come_back_by_themselves_on_the_programs_the_computer_has(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-live-agents");
    let (_guard, handle, ws) = restored(cx, layout(&[(10, None), (11, None), (12, None)]), Given::default());
    let before = leaves(cx, &ws);
    // Claude Code in its own screen, Codex as a Thread, and a shell that never held an agent; the Computer says it has `claude` and `codex`.
    in_a_screen(cx, &ws, before[0], "Claude Code", "sess-screen-1");
    in_a_thread(cx, &ws, before[1], "Codex", "sess-chat-2");
    with_a_far_end(cx, &ws, &["claude", "codex"]);
    gone_with_the_server(cx, &ws, &before);
    replaced(cx, handle, &ws);
    let started = started_when(cx, &ws, |started| started.iter().filter(|line| line.is_some()).count() == 2);
    assert_eq!(
        started,
        // The Thread of this window only said hello, so what it is begun again with says that nothing was said in it.
        [Some(screen_line(Product::Claude, "sess-screen-1")), Some(unspoken_thread_line(Product::Codex, "sess-chat-2")), None],
        "each agent goes back to its own session in the pane it was in, with no click and no line typed by the person, and the shell is left as it is"
    );
    assert_eq!(
        said_in_front(cx, &ws),
        Some(("Resumed Claude Code and Codex on build-box".to_string(), false)),
        "one quiet line says what came back, as it does for a window that is opened after the restart"
    );
    assert_eq!(waiting(cx, &ws), 0, "nothing is left to be brought back");
}

#[gpui_kit::test]
fn a_window_that_is_not_to_carry_agents_on_still_gets_its_shells_and_keeps_what_was_in_them(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-live-kept");
    let state = layout(&[(10, Some(saved(Product::Claude, "Claude Code", Some("sess-screen-1"), false))), (11, Some(saved(Product::Codex, "Codex", Some("sess-chat-2"), true)))]);
    let (_guard, handle, ws) = restored(cx, state, Given { far: Some(&["claude", "codex"]), resume_agents: false, ..Given::default() });
    let before = leaves(cx, &ws);
    gone_with_the_server(cx, &ws, &before);
    replaced(cx, handle, &ws);
    let after = leaves(cx, &ws);
    assert!(after.iter().all(|id| !before.contains(id)), "the shells are made again: {before:?} became {after:?}");
    assert_eq!(started_with(cx, &ws), [None, None], "no agent is started where agents are not carried on by themselves");
    let kept: Vec<Option<String>> = cx.update(|cx| {
        let ws = ws.read(cx);
        after.iter().map(|id| ws.pending_carry_on.get(id).and_then(|saved| saved.session.clone())).collect()
    });
    assert_eq!(kept, [Some("sess-screen-1".to_string()), Some("sess-chat-2".to_string())], "what was in each pane waits under the pane that took its place");
    // `Resume agents of the last session` brings them back from there.
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.resume_last_session_agents(window, cx))).expect("the window is open");
    let started = started_when(cx, &ws, |started| started.iter().all(Option::is_some));
    assert_eq!(started, [Some(screen_line(Product::Claude, "sess-screen-1")), Some(thread_line(Product::Codex, "sess-chat-2"))], "each agent goes back to its session");
}

#[gpui_kit::test]
fn the_list_of_panes_the_window_met_the_old_server_with_does_not_keep_an_agent_from_coming_back(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-live-first-list");
    let (_guard, handle, ws) = restored(cx, layout(&[(10, None)]), Given::default());
    let before = leaves(cx, &ws);
    // The window met the server of the Computer while Claude Code ran in a pane there, in the session it is still in: that is the one list of panes the window has.
    cx.update(|cx| ws.update(cx, |ws, _| ws.session = Session::from_panes_for_test(4_242, vec![running_in(7, "sess-screen-1")])));
    in_a_screen(cx, &ws, before[0], "Claude Code", "sess-screen-1");
    gone_with_the_server(cx, &ws, &before);
    replaced(cx, handle, &ws);
    told(cx, handle, &ws, Some(&["claude"]));
    assert_eq!(
        started_with(cx, &ws),
        [Some(screen_line(Product::Claude, "sess-screen-1"))],
        "the pane of that list went with its server: it is no copy of the agent that is up, and the agent goes back to its session"
    );
}

#[gpui_kit::test]
fn an_agent_that_the_new_server_runs_already_is_not_started_a_second_time(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-live-already-up");
    let (_guard, handle, ws) = restored(cx, layout(&[(10, None)]), Given::default());
    let before = leaves(cx, &ws);
    in_a_screen(cx, &ws, before[0], "Claude Code", "sess-screen-1");
    // Another window of the person brought the same session back on the new server: its pane appeared in this window, in a tab of its own, and is not gone.
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| tab_of(ws, &[50], "other", window, cx))).expect("the window is open");
    in_a_screen(cx, &ws, 50, "Claude Code", "sess-screen-1");
    gone_with_the_server(cx, &ws, &before);
    replaced(cx, handle, &ws);
    told(cx, handle, &ws, Some(&["claude"]));
    assert_eq!(started_with(cx, &ws), [None], "a session is never in two panes of the Computer at once");
    assert_eq!(started_everywhere(cx, &ws), [None, None], "and the pane of the other window is as it was");
}

#[gpui_kit::test]
fn a_helper_stands_under_the_new_pane_of_its_manager(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-live-family");
    let (_guard, handle, ws) = restored(cx, layout(&[(10, None), (11, None)]), Given::default());
    let before = leaves(cx, &ws);
    let key = |id: PaneId| (Some("build-box".to_string()), id);
    rail::set_parent(&key(before[1]), Some(key(before[0])));
    gone_with_the_server(cx, &ws, &before);
    replaced(cx, handle, &ws);
    let after = leaves(cx, &ws);
    assert_eq!(rail::parent_of(&key(after[1])), Some(key(after[0])), "the helper is under the pane that its Manager is in now");
    assert_eq!(rail::parent_of(&key(before[1])), None, "and the old number is no helper of anyone");
}

#[gpui_kit::test]
fn panes_that_are_not_gone_are_left_as_they_are(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-live-same");
    let (_guard, handle, ws) = restored(cx, layout(&[(10, None), (11, None)]), Given::default());
    let before = leaves(cx, &ws);
    // The link came back to the very server it had: no pane heard that it is gone.
    replaced(cx, handle, &ws);
    assert_eq!(leaves(cx, &ws), before, "every pane is the pane it was");
    assert!(!cx.update(|cx| ws.read(cx).server_replaced), "and the list that the window met the server with is still the server's");
}

#[gpui_kit::test]
fn the_link_coming_up_makes_the_lost_panes_again_after_they_have_heard_of_it(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-live-link");
    let (_guard, handle, ws) = restored(cx, layout(&[(10, None)]), Given::default());
    let before = leaves(cx, &ws);
    gone_with_the_server(cx, &ws, &before);
    // A link that is being mended says nothing of a server: nothing is made, however long the window waits.
    news(cx, handle, &ws, News::Link(Condition::Mending { tries: 1 }));
    pause_passes(cx);
    assert_eq!(leaves(cx, &ws), before, "a link that is not up makes no pane");
    // A link that is up is looked at after the pause, when every pane has heard of it, and not before.
    news(cx, handle, &ws, News::Link(Condition::Up));
    assert_eq!(leaves(cx, &ws), before, "the panes are looked at after the pause and not in the same breath");
    pause_passes(cx);
    let after = leaves(cx, &ws);
    assert_eq!(after.len(), 1);
    assert!(!before.contains(&after[0]), "the pane is made again: {before:?} became {after:?}");
}

#[gpui_kit::test]
fn the_window_of_this_mac_makes_no_pane_again_when_a_link_comes_up(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-live-here");
    let (_guard, handle, ws) = restored(cx, layout(&[(10, None)]), Given::default());
    let before = leaves(cx, &ws);
    cx.update(|cx| ws.update(cx, |ws, _| ws.machine = None));
    gone_with_the_server(cx, &ws, &before);
    news(cx, handle, &ws, News::Link(Condition::Up));
    pause_passes(cx);
    assert_eq!(leaves(cx, &ws), before, "the panes of this Mac's own server are not the business of a Computer's link");
}
