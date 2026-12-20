//! A Thread of Claude Code or Codex that is taken back to before a message, or forked at an earlier turn, is forked in the agent's own session at its last answer before the cut (`--fork-point`):
//! the new session has the real history up to there, the rows before the cut stay on screen, and the edited words go to it with no brief before them. An agent that does not fork at a message, and one
//! that does not say it can fork at all, is started again from a brief as it always was. No agent runs: the Thread is a stand-in told what its agent would tell it, and what the window starts is read from
//! what was typed into the new pane.

use super::limit_continue_window_tests::settle;
use super::switch_unwritten_tests::{command_of, folder, homes_in, scene, session_of, with};
use super::*;
use crate::acp::ForkPoint;
use crate::chat::{Event, How, Item};
use crate::chat_restart::fork_at;
use crate::sessions::Product;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const PANE: PaneId = 775;

/// Three answered turns in the Thread of the pane, whose agent says whether it can fork: the words of the messages are `first`, `second` and `third`, and the answers `one`, `two` and `three`.
fn three_turns(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, forkable: bool) {
    let user = |text: &str| Event::User { text: text.into(), queued: false, files: Vec::new() };
    let done = || Event::Done { how: How::Fine, words: "done".into(), secs: 1 };
    let said = |text: &str| Event::Said { text: text.into(), fresh: true };
    let told = [
        Event::Forkable { can: forkable },
        user("first"),
        Event::Started,
        said("one"),
        done(),
        user("second"),
        Event::Started,
        said("two"),
        done(),
        user("third"),
        Event::Started,
        said("three"),
        done(),
    ];
    with(cx, handle, workspace, |ws, _, cx| ws.panes[&PANE].terminal.update(cx, |terminal, cx| terminal.hears(&told, cx)));
    settle(cx, handle);
}

/// The rows of the Thread of `pane`.
fn rows_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<Item> {
    cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).chat().expect("a Thread").items.clone())
}

fn point_of(words: &str, occurrence: usize) -> String {
    ForkPoint { fingerprint: fork_at::fingerprint(words), occurrence }.flag_word()
}

fn said_rows(rows: &[Item]) -> Vec<&str> {
    rows.iter().filter_map(|row| if let Item::Said(words) = row { Some(words.as_str()) } else { None }).collect()
}

/// Send of the box that edits the third message, in the Thread of `product` that says whether it can fork: what was typed into the shell of the pane that took the place, that pane, and its rows.
fn edit_the_third(cx: &mut TestAppContext, product: Product, name: &str, forkable: bool) -> (String, String, Vec<Item>, bool) {
    // The link of a stand-in takes nothing, so the first words that the window says would wait for it until they were given up.
    let _link = crate::terminal::pretend_link_up();
    let dir = folder(name);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (root, session) = (dir.join("project"), session_of(product));
    let (_guard, handle, workspace) = scene(cx, PANE, product, &session, &root);
    three_turns(cx, handle, &workspace, forkable);
    let keep = rows_of(cx, &workspace, PANE).iter().rposition(|item| matches!(item, Item::User { .. })).expect("the third message is a row");
    with(cx, handle, &workspace, |ws, window, cx| ws.restart_pane_from(PANE, keep, Some(("third, edited".to_string(), Vec::new())), Vec::new(), window, cx));
    let new_pane = cx.update(|cx| workspace.read(cx).tabs[0].focused);
    assert_ne!(new_pane, PANE, "the Thread goes on in a pane of its own");
    let typed = cx.update(|cx| command_of(workspace.read(cx), new_pane, cx));
    let waits = cx.update(|cx| workspace.read(cx).panes[&new_pane].terminal.read(cx).pointer_waits);
    let rows = rows_of(cx, &workspace, new_pane);
    let _ = std::fs::remove_dir_all(&dir);
    (typed, session, rows, waits)
}

#[gpui_kit::test]
fn an_edit_in_a_claude_thread_forks_the_session_at_the_answer_before_the_message(cx: &mut TestAppContext) {
    let (typed, session, rows, waits) = edit_the_third(cx, Product::Claude, "fork-at-claude", true);
    assert!(typed.contains(&format!(" --fork {session} --fork-point {}", point_of("two", 1))), "the new session is a fork at the second answer: {typed}");
    assert!(!typed.contains("--resume"), "{typed}");
    assert!(waits, "the edited words wait for the new agent to come up");
    // The rows before the cut stay as they were, and the note says how the Thread went back. Nothing of what came after the cut is there, and no brief stands in the Thread.
    assert_eq!(said_rows(&rows), ["one", "two"], "{rows:?}");
    assert!(matches!(rows.first(), Some(Item::User { text, .. }) if text == "first"), "{rows:?}");
    assert!(matches!(rows.last(), Some(Item::Note { text, bad: false }) if text == crate::chat_restart::FORK_NOTE), "{rows:?}");
    assert!(!rows.iter().any(|row| matches!(row, Item::User { text, .. } if text == "third" || text.contains("Context from earlier"))), "{rows:?}");
}

#[gpui_kit::test]
fn an_edit_in_a_codex_thread_forks_the_session_at_the_answer_before_the_message(cx: &mut TestAppContext) {
    let (typed, session, rows, _) = edit_the_third(cx, Product::Codex, "fork-at-codex", true);
    assert!(typed.contains(&format!(" --fork {session} --fork-point {}", point_of("two", 1))), "{typed}");
    assert_eq!(said_rows(&rows), ["one", "two"], "{rows:?}");
}

#[gpui_kit::test]
fn an_agent_that_does_not_say_it_can_fork_is_started_again_from_a_brief_as_before(cx: &mut TestAppContext) {
    let (typed, _, rows, _) = edit_the_third(cx, Product::Claude, "fork-at-cannot", false);
    assert!(!typed.contains("--fork") && !typed.contains("--resume"), "a new session, begun from a brief: {typed}");
    assert!(matches!(rows.last(), Some(Item::Note { text, .. }) if text == crate::chat_restart::RESTART_NOTE), "{rows:?}");
}

#[gpui_kit::test]
fn an_agent_whose_bridge_does_not_read_the_point_is_started_again_from_a_brief_though_it_forks(cx: &mut TestAppContext) {
    // OpenCode forks over ACP, and nothing says that its bridge keeps only what comes before one message: the whole session would be copied.
    assert!(!Product::OpenCode.spec().session.fork_at_a_message);
    let (typed, _, rows, _) = edit_the_third(cx, Product::OpenCode, "fork-at-opencode", true);
    assert!(!typed.contains("--fork"), "{typed}");
    assert!(matches!(rows.last(), Some(Item::Note { text, .. }) if text == crate::chat_restart::RESTART_NOTE), "{rows:?}");
}

#[gpui_kit::test]
fn the_first_message_taken_back_has_no_answer_to_fork_at_and_begins_a_new_session(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let dir = folder("fork-at-first");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Claude, &session, &root);
    three_turns(cx, handle, &workspace, true);
    with(cx, handle, &workspace, |ws, window, cx| ws.restart_pane_from(PANE, 0, Some(("first, edited".to_string(), Vec::new())), Vec::new(), window, cx));
    let new_pane = cx.update(|cx| workspace.read(cx).tabs[0].focused);
    let typed = cx.update(|cx| command_of(workspace.read(cx), new_pane, cx));
    assert!(!typed.contains("--fork"), "nothing was answered before the first message: {typed}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `Fork from here` under the answer in row `at` of the Thread: the new tab's pane, what was typed into it and its rows.
fn fork_at_row(cx: &mut TestAppContext, name: &str, pick: impl Fn(&[Item]) -> usize) -> (String, String, Vec<Item>, usize) {
    let _link = crate::terminal::pretend_link_up();
    let dir = folder(name);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Claude, &session, &root);
    three_turns(cx, handle, &workspace, true);
    let at = pick(&rows_of(cx, &workspace, PANE));
    with(cx, handle, &workspace, |ws, window, cx| ws.fork_pane_from(PANE, at, window, cx));
    let (new_pane, tabs) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.tabs[ws.active].focused, ws.tabs.len())
    });
    assert_ne!(new_pane, PANE, "the fork is a pane of its own, in a new tab");
    let typed = cx.update(|cx| command_of(workspace.read(cx), new_pane, cx));
    let rows = rows_of(cx, &workspace, new_pane);
    let _ = std::fs::remove_dir_all(&dir);
    (typed, session, rows, tabs)
}

#[gpui_kit::test]
fn fork_from_here_at_an_earlier_turn_is_a_fork_of_the_session_at_the_answer_of_that_turn(cx: &mut TestAppContext) {
    // The first turn's answer is the row 1: the fork keeps that turn and nothing after it.
    let (typed, session, rows, tabs) = fork_at_row(cx, "fork-at-from-here", |rows| rows.iter().position(|item| matches!(item, Item::Said(words) if words == "one")).expect("the first answer"));
    assert_eq!(tabs, 2, "a tab of its own");
    assert!(typed.contains(&format!(" --fork {session} --fork-point {}", point_of("one", 1))), "{typed}");
    assert_eq!(said_rows(&rows), ["one"], "the tab shows what the fork keeps and no more: {rows:?}");
    assert!(!rows.iter().any(|row| matches!(row, Item::User { text, .. } if text.contains("Context from earlier") || text.contains("hand-off"))), "no brief is put in the Thread: {rows:?}");
}

#[gpui_kit::test]
fn fork_from_here_at_the_last_turn_is_the_fork_of_the_whole_session_as_before(cx: &mut TestAppContext) {
    let (typed, session, _, tabs) = fork_at_row(cx, "fork-at-last", |rows| rows.iter().position(|item| matches!(item, Item::Said(words) if words == "three")).expect("the last answer"));
    assert_eq!(tabs, 2);
    assert!(typed.contains(&format!(" --fork {session}")) && !typed.contains("--fork-point"), "{typed}");
}

/// A Thread that went on after another agent: Codex answered the first two turns, then the agent of the pane (`product`) came up over them and says it forks its session, and answered a third turn of its own where
/// `own` says so.
fn after_codex(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, product: Product, session: &str, root: &std::path::Path, own: bool) {
    let cwd = root.to_string_lossy().into_owned();
    let user = |text: &str| Event::User { text: text.into(), queued: false, files: Vec::new() };
    let done = || Event::Done { how: How::Fine, words: "done".into(), secs: 1 };
    let said = |text: &str| Event::Said { text: text.into(), fresh: true };
    let mut told = vec![
        Event::Reset,
        Event::Hello { who: "Codex".into(), cwd: cwd.clone(), ready: true, session: Some("codex-session-0".into()) },
        user("first"),
        Event::Started,
        said("one"),
        done(),
        user("second"),
        Event::Started,
        said("two"),
        done(),
        Event::Hello { who: product.name().into(), cwd, ready: true, session: Some(session.into()) },
        Event::Forkable { can: true },
    ];
    if own {
        told.extend([user("third"), Event::Started, said("three"), done()]);
    }
    with(cx, handle, workspace, |ws, _, cx| ws.panes[&PANE].terminal.update(cx, |terminal, cx| terminal.hears(&told, cx)));
    settle(cx, handle);
}

/// `Fork from here` under the last answer of the Thread of Claude Code that went on after Codex: what was typed into the new pane.
fn fork_after_codex(cx: &mut TestAppContext, name: &str, own: bool) -> (String, String) {
    let _link = crate::terminal::pretend_link_up();
    let dir = folder(name);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Claude, &session, &root);
    after_codex(cx, handle, &workspace, Product::Claude, &session, &root, own);
    let at = rows_of(cx, &workspace, PANE).iter().rposition(|item| matches!(item, Item::Said(_))).expect("the last answer");
    with(cx, handle, &workspace, |ws, window, cx| ws.fork_pane_from(PANE, at, window, cx));
    let new_pane = cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    });
    assert_ne!(new_pane, PANE, "the fork is a pane of its own, in a new tab");
    let typed = cx.update(|cx| command_of(workspace.read(cx), new_pane, cx));
    let _ = std::fs::remove_dir_all(&dir);
    (typed, session)
}

#[gpui_kit::test]
fn fork_from_here_under_an_answer_of_the_agent_the_thread_left_is_from_a_summary_and_not_a_fork_of_the_session(cx: &mut TestAppContext) {
    // The last answer is Codex's: the session of Claude Code was told it in a brief, and a fork of that session is not the history that the rows show.
    let (typed, _) = fork_after_codex(cx, "fork-at-after-codex", false);
    assert!(!typed.contains("--fork") && !typed.contains("--resume"), "a new session, begun from a brief: {typed}");
}

#[gpui_kit::test]
fn fork_from_here_under_the_last_answer_of_the_agent_the_thread_is_with_is_a_fork_of_its_session_after_a_switch_as_well(cx: &mut TestAppContext) {
    // Claude Code answered the third turn itself: that answer is in its session, so the fork of the session is its own.
    let (typed, session) = fork_after_codex(cx, "fork-at-after-codex-own", true);
    assert!(typed.contains(&format!(" --fork {session}")) && !typed.contains("--fork-point"), "{typed}");
}

#[gpui_kit::test]
fn fork_from_here_under_the_last_answer_after_the_account_moved_is_from_a_summary_by_the_store_as_it_is_at_the_press(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let dir = folder("fork-at-account-moved");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    // Two accounts of Claude Code that are made up, in a store of the test's own: the Thread was begun on the first, which is in use.
    let store = crate::testkit::scratch::fresh("fork-at-account-moved");
    let _in_use = crate::testkit::accounts::accounts_dir_for_test(&store);
    let now = crate::limits::now();
    for account in ["first", "second"] {
        crate::accounts::add_in(&store, Product::Claude, account, now).unwrap();
    }
    crate::accounts::use_profile_in(&store, Product::Claude, "first", now).unwrap();
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Claude, &session, &root);
    three_turns(cx, handle, &workspace, true);
    with(cx, handle, &workspace, |ws, _, cx| ws.panes[&PANE].terminal.update(cx, |terminal, cx| terminal.hears(&[super::limit_near_window_tests::declared_on("first")], cx)));
    let at = rows_of(cx, &workspace, PANE).iter().rposition(|item| matches!(item, Item::Said(_))).expect("the last answer");
    let press = |cx: &mut TestAppContext| {
        with(cx, handle, &workspace, |ws, window, cx| ws.fork_pane_from(PANE, at, window, cx));
        let new_pane = cx.update(|cx| {
            let ws = workspace.read(cx);
            ws.tabs[ws.active].focused
        });
        assert_ne!(new_pane, PANE, "the fork is a pane of its own, in a new tab");
        cx.update(|cx| command_of(workspace.read(cx), new_pane, cx))
    };
    let own = press(cx);
    assert!(own.contains(&format!(" --fork {session}")), "the account it began on is in use: the fork is of its session: {own}");
    // The person turns to the second account: the next message begins the agent again in a new session, and a fork of the one it has would be asked under the other account.
    crate::accounts::use_profile_in(&store, Product::Claude, "second", now).unwrap();
    let moved = press(cx);
    assert!(!moved.contains("--fork") && !moved.contains("--resume"), "a new session, begun from a brief: {moved}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_fork_tab_does_not_take_what_another_agent_said_for_words_that_its_own_session_holds(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let dir = folder("fork-at-carried-voices");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Claude, &session, &root);
    // Codex answered the first two turns, Claude Code came up over them and answered the third and a fourth, so that a fork under the third is under an answer that is not the last.
    after_codex(cx, handle, &workspace, Product::Claude, &session, &root, true);
    let user = |text: &str| Event::User { text: text.into(), queued: false, files: Vec::new() };
    let said = |text: &str| Event::Said { text: text.into(), fresh: true };
    let done = || Event::Done { how: How::Fine, words: "done".into(), secs: 1 };
    with(cx, handle, &workspace, |ws, _, cx| ws.panes[&PANE].terminal.update(cx, |terminal, cx| terminal.hears(&[user("fourth"), Event::Started, said("four"), done()], cx)));
    settle(cx, handle);
    let rows = rows_of(cx, &workspace, PANE);
    let place = |words: &str| rows.iter().position(|item| matches!(item, Item::Said(said) if said == words)).expect("the answer is a row");
    let (at_two, at_three) = (place("two"), place("three"));
    // `Fork from here` under the answer at `at`, and the agent of the tab that it opens comes up: the pane of the tab, and what was typed into it.
    let tab = |cx: &mut TestAppContext, at: usize| -> (PaneId, String) {
        with(cx, handle, &workspace, |ws, window, cx| ws.fork_pane_from(PANE, at, window, cx));
        let pane = cx.update(|cx| {
            let ws = workspace.read(cx);
            ws.tabs[ws.active].focused
        });
        assert_ne!(pane, PANE, "the fork is a pane of its own, in a new tab");
        let typed = cx.update(|cx| command_of(workspace.read(cx), pane, cx));
        // A program begins with its `Hello` that says it is not ready (`chat::Hearing`): the pane takes nothing else as its first word.
        let cwd = root.to_string_lossy().into_owned();
        let begins = Event::Hello { who: Product::Claude.name().into(), cwd: cwd.clone(), ready: false, session: None };
        let up = Event::Hello { who: Product::Claude.name().into(), cwd, ready: true, session: Some("claude-fork-session".into()) };
        with(cx, handle, &workspace, |ws, _, cx| ws.panes[&pane].terminal.update(cx, |terminal, cx| terminal.hears(&[begins, up], cx)));
        settle(cx, handle);
        (pane, typed)
    };
    // Whether a fork at the answer `two` would be a fork of the session that the tab is in, whether one at the last answer would be, and whether the tab shows words of another agent.
    let ways = |cx: &mut TestAppContext, pane: PaneId| -> (bool, bool, bool) {
        cx.update(|cx| {
            let log = workspace.read(cx).panes[&pane].terminal.read(cx).chat().expect("a Thread");
            let two = log.items.iter().position(|item| matches!(item, Item::Said(said) if said == "two")).expect("the answer is a row");
            (fork_at::has_point(log, two + 1), fork_at::has_point(log, log.items.len()), fork_at::went_on_after_another(log))
        })
    };

    // Under the answer that Claude Code gave itself the tab is a fork of its session at that message, and shows the answers of Codex as the answers of Codex.
    let (fork, typed) = tab(cx, at_three);
    assert!(typed.contains(" --fork-point "), "a fork of the session at a message: {typed}");
    let (own_at_two, own_at_last, went_on) = ways(cx, fork);
    assert!(!own_at_two, "the answer of Codex is not in the session of Claude Code, which was told it in a brief: no fork is offered at it");
    assert!(own_at_last, "the answer that Claude Code gave itself is");
    assert!(went_on, "and the tab says that it went on after another agent");

    // Under the answer of Codex there is no message of the agent's own to fork at: the tab begins from a brief, and shows the answers as the answers of Codex all the same.
    let (summary, typed) = tab(cx, at_two);
    assert!(!typed.contains("--fork"), "a new session, begun from a brief: {typed}");
    let (own_at_two, _, went_on) = ways(cx, summary);
    assert!(!own_at_two, "what Codex said was told to the new session in a brief: no fork is offered at it");
    assert!(went_on, "and the tab says that its rows are another agent's");
    let _ = std::fs::remove_dir_all(&dir);
}
