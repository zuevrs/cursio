//! A fork that the agent would not make. The tab that was started for it says so in the band that every Thread that did not start has, and its `Try again` asks for the same fork of the same session, at the
//! same message where it was one (with the rows that the window put in the first, which the agent does not tell again, and whose they were where another agent said them), and never begins a new session in its place. What
//! is written in the field of the tab goes on with it, with the words of an edit that the agent never took, and nothing is sent in the person's place. The Thread that the fork was made of is as it was, its field too, and where the agent has no method for the fork it is no longer
//! offered the agent's own fork: a summary is what is left, and the strip says so before the press. No agent runs: each Thread is a stand-in told what its program would tell it, and what the window starts is
//! read from what was typed into the new pane.

use super::switch_unwritten_tests::{command_of, folder, homes_in, scene, session_of, with};
use super::*;
use crate::chat::{Event, How, Item};
use crate::chat_states::{Why, ended_details_in};
use crate::sessions::Product;
use crate::testkit::steps::settle;
use crate::vendors::session_actions::{Action, Fork, Said};
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The pane that shows the Thread that is forked.
const PANE: PaneId = 777;

/// The agents that can be started here: Claude Code, as the window has it in its list, so that a fork that begins from a brief has a program to begin with.
fn started_here(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    let command = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude";
    with(cx, handle, workspace, |ws, _, _| ws.candidates = vec![Agent { name: "Claude Code".to_string(), command: command.to_string(), listed: true, twin: None }]);
}

/// The words of the engine for a fork whose agent has no such method, as `session_failed` writes them.
const NO_METHOD: &str = "no session: Method not found: the agent has no way to fork a session";
/// The words of an agent that has the method and fails in words of its own.
const OWN_WORDS: &str = "no session: ACP session cannot be forked before it is persisted: claude-session-1";

/// Two answered turns, and a third that was asked and answered, in the Thread of the pane, whose agent says that it forks its session.
fn three_turns(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    let user = |text: &str| Event::User { text: text.into(), queued: false, files: Vec::new() };
    let said = |text: &str| Event::Said { text: text.into(), fresh: true };
    let done = || Event::Done { how: How::Fine, words: "done".into(), secs: 1 };
    let told = [
        Event::Forkable { can: true },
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

/// What the program of the pane tells its window. A program that has not spoken yet begins with its `Hello` that says it is not ready, as every program does: a pane takes nothing else as the first word of one
/// (`chat::Hearing`), it asks the program to say all of it again and lets go of what comes before that, as it does of a program that was there before the window.
fn hear(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, events: &[Event]) {
    let mut told = cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.read(cx);
        if terminal.program_spoke() {
            return Vec::new();
        }
        let cwd = terminal.cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
        vec![Event::Hello { who: Product::Claude.name().into(), cwd, ready: false, session: None }]
    });
    told.extend(events.iter().cloned());
    with(cx, handle, workspace, |ws, _, cx| ws.panes[&pane].terminal.update(cx, |terminal, cx| terminal.hears(&told, cx)));
    settle(cx, handle);
}

/// The pane in front.
fn focused(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// Whether the Thread of `pane` has the note that says it went back by forking the session of the agent (`FORK_NOTE`).
fn fork_note_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.read(cx);
        terminal.chat().is_some_and(|log| log.items.iter().any(|item| matches!(item, Item::Note { text, bad: false } if text == crate::chat_restart::FORK_NOTE)))
    })
}

/// How the band of the Thread in `pane` says that it ended, and the words that stand behind its `Details`: judged as for a computer where the program of the Thread is there, which is no part of what
/// is asked here.
fn band_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> (Why, Vec<String>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.read(cx);
        let log = terminal.chat().expect("a Thread");
        let command = terminal.chat_command();
        let program = command.and_then(crate::agents::acp_command_of).and_then(crate::os_exec::program_of).unwrap_or_default().to_string();
        let there: std::collections::HashSet<String> = [program].into_iter().collect();
        (crate::chat_states::ended_from_log_among(log, command, &there).why, ended_details_in(log))
    })
}

/// What the Thread of a pane has said and been asked, in order, and what waits in it for the agent (`queued`).
fn spoken(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    cx.update(|cx| {
        let rows = workspace.read(cx).panes[&pane].terminal.read(cx).chat().map(|log| log.items.clone()).unwrap_or_default();
        rows.iter()
            .filter_map(|row| match row {
                Item::User { text, queued: false, .. } => Some(format!("asked: {text}")),
                Item::User { text, queued: true, .. } => Some(format!("waiting: {text}")),
                Item::Said(words) => Some(format!("said: {words}")),
                _ => None,
            })
            .collect()
    })
}

/// What a program that was asked to fork says when its agent refuses: it said what it can do (`declared`, with the fork refused where the agent has no method for it), no session was made, and
/// the program is over. A program that begins is told nothing of the rows that the window put in its pane (no `Reset`): they are the Thread's own, and stay.
fn refused(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, no_method: bool) {
    let mut said = Said { run: 1, spoke: true, agent: "claude".into(), fork: Fork::Session, ..Said::default() };
    if no_method {
        said.refuse(Action::Fork);
    }
    let words = if no_method { NO_METHOD } else { OWN_WORDS };
    hear(cx, handle, workspace, pane, &[Event::Declared { said }, Event::Note { text: words.into(), bad: true }, Event::Over]);
}

/// What the strip and the menu of the Thread in `pane` say of its fork: whether the agent's own fork is not the way (`carry_forks_by_summary`), and what the facts of the window say of it.
fn fork_is_by_summary(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> (bool, bool) {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.carry_forks_by_summary(pane, cx), ws.branch_facts(pane, cx).is_some_and(|facts| facts.fork_refused))
    })
}

/// The press on `Fork this session` in the menu of the pane: the pane of the tab that took the fork, which is in front.
fn fork_the_session(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> PaneId {
    with(cx, handle, workspace, |ws, window, cx| ws.fork_pane(PANE, window, cx));
    settle(cx, handle);
    let fork = focused(cx, workspace);
    assert_ne!(fork, PANE, "the fork is a pane of its own, in a new tab");
    fork
}

/// `Try again` in the band of the Thread in `pane`, which is what `Resume thread` does for a Thread that never had a session of its own. The pane that takes its place.
fn try_again(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> PaneId {
    with(cx, handle, workspace, |ws, window, cx| ws.resume_ended_thread(pane, None, window, cx));
    settle(cx, handle);
    let again = focused(cx, workspace);
    assert_ne!(again, pane, "the Thread begins again in a pane that takes the place of the old one");
    again
}

#[gpui_kit::test]
fn a_fork_that_the_agent_has_no_method_for_is_told_in_the_band_and_leaves_the_thread_it_was_made_of_as_it_was(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let dir = folder("fork-refused-source");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Claude, &session, &root);
    three_turns(cx, handle, &workspace);
    started_here(cx, handle, &workspace);
    assert!(with(cx, handle, &workspace, |ws, window, cx| ws.chat_bench_draft("half a thought", None, window, cx)), "the Thread has a field to write in");
    let before = spoken(cx, &workspace, PANE);
    assert_eq!(before.len(), 6, "{before:?}");
    assert_eq!(fork_is_by_summary(cx, &workspace, PANE), (false, false), "the agent says that it forks, and has not been asked");

    let fork = fork_the_session(cx, handle, &workspace);
    let typed = cx.update(|cx| command_of(workspace.read(cx), fork, cx));
    assert_eq!(crate::agents::fork_asked_by(&typed), Some((session.as_str(), None)), "the tab asks the agent to fork that session: {typed}");
    assert!(!typed.contains("--resume"), "{typed}");
    // Up, and said what it can do: nothing is refused yet.
    let up = Said { run: 1, spoke: true, agent: "claude".into(), fork: Fork::Session, ..Said::default() };
    hear(cx, handle, &workspace, fork, &[Event::Declared { said: up }]);
    assert_eq!(fork_is_by_summary(cx, &workspace, PANE), (false, false), "an agent that is asked has not refused");

    refused(cx, handle, &workspace, fork, true);
    // The tab says what happened, in the band that a Thread that never came up has: the agent's words, and the press that asks again.
    assert!(cx.update(|cx| workspace.read(cx).panes[&fork].terminal.read(cx).ended().is_some()), "the tab is over: it says so in its band");
    let (why, details) = band_of(cx, &workspace, fork);
    assert_eq!(why, Why::Refused, "the band is the one of a start that the agent refused");
    assert!(details.iter().any(|line| line.contains("the agent has no way to fork a session")), "and what was asked is behind Details: {details:?}");
    assert!(!details.iter().any(|line| line.contains("Continue from session")), "{details:?}");
    assert_eq!(spoken(cx, &workspace, fork), Vec::<String>::new(), "nothing was said in the tab, to the agent or by it");

    // The Thread that was forked is as it was: its rows, its session, its field, and it is not over.
    assert_eq!(spoken(cx, &workspace, PANE), before, "nothing is added to the Thread, and nothing of it is taken");
    let (ended, kept, said_to_agent) = cx.update(|cx| {
        let ws = workspace.read(cx);
        let terminal = ws.panes[&PANE].terminal.read(cx);
        (terminal.ended().is_some(), ws.panes[&PANE].chat.as_ref().map(|chat| chat.read(cx).draft(cx)), terminal.session().map(str::to_string))
    });
    assert!(!ended, "the Thread that was forked goes on");
    assert_eq!(kept.as_deref(), Some("half a thought"), "what the person was writing is still in the field");
    assert_eq!(said_to_agent.as_deref(), Some(session.as_str()));

    // The agent has no method for it: the fork of this Thread is a summary of it, said before the press, and the menu still has its line.
    assert_eq!(fork_is_by_summary(cx, &workspace, PANE), (true, true), "a summary is what is left");
    let lines = cx.update(|cx| workspace.read(cx).carry_lines(PANE, cx).into_iter().map(|(words, key, _)| (words, key)).collect::<Vec<_>>());
    assert_eq!(lines, [("Fork this session".to_string(), "fork".to_string())], "Fork is still the line, and begins from a brief");
    let by_summary = fork_the_session(cx, handle, &workspace);
    let again = cx.update(|cx| command_of(workspace.read(cx), by_summary, cx));
    assert!(!again.contains("--fork") && !again.contains("--resume"), "the new tab is a new session that begins from a brief, not the fork that was refused: {again}");
    assert!(spoken(cx, &workspace, by_summary).iter().any(|row| row == "asked: second"), "it holds what was said: {:?}", spoken(cx, &workspace, by_summary));
    // The new session is told those rows in a brief and holds none of them: no fork of it is made at one of them, though the agent that said them is the one it is with.
    let (point_at_last, whole) = cx.update(|cx| {
        let log = workspace.read(cx).panes[&by_summary].terminal.read(cx).chat().expect("a Thread");
        (crate::chat_restart::fork_at::has_point(log, log.items.len()), crate::chat_restart::fork_at::is_own_history(log, log.items.len()))
    });
    assert!(!point_at_last && !whole, "what the brief carried is no word of the session that was told it");
    assert_eq!(spoken(cx, &workspace, PANE), before, "and the Thread is still as it was");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_fork_that_failed_in_the_agents_own_words_is_no_word_about_the_agent_and_the_thread_still_forks_as_before(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let dir = folder("fork-refused-own-words");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Claude, &session, &root);
    three_turns(cx, handle, &workspace);
    let fork = fork_the_session(cx, handle, &workspace);
    refused(cx, handle, &workspace, fork, false);
    assert_eq!(band_of(cx, &workspace, fork).0, Why::Refused, "the tab says that it did not start");
    assert_eq!(fork_is_by_summary(cx, &workspace, PANE), (false, false), "the agent has the method, and this one failed: it may well be made the next time");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A fork of the whole session whose agent refused it (with `no_method` where it has no method for a fork) and is asked for again by `Try again`, twice: each time the same fork of the same session, nothing said to the agent
/// that asks, and the session that is forked as it was.
fn asked_again_for_the_same_fork(cx: &mut TestAppContext, no_method: bool, name: &str) {
    let _link = crate::terminal::pretend_link_up();
    let dir = folder(name);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Claude, &session, &root);
    three_turns(cx, handle, &workspace);
    let before = spoken(cx, &workspace, PANE);
    let fork = fork_the_session(cx, handle, &workspace);
    let asked = cx.update(|cx| command_of(workspace.read(cx), fork, cx));
    assert_eq!(crate::agents::fork_asked_by(&asked), Some((session.as_str(), None)), "{asked}");
    refused(cx, handle, &workspace, fork, no_method);
    assert_eq!(fork_is_by_summary(cx, &workspace, PANE).0, no_method, "a refusal of the method is told to the Thread it was made of, and no other");

    let again = try_again(cx, handle, &workspace, fork);
    let typed = cx.update(|cx| command_of(workspace.read(cx), again, cx));
    assert_eq!(crate::agents::fork_asked_by(&typed), Some((session.as_str(), None)), "the same fork of the same session: {typed}");
    assert!(!typed.contains("--resume"), "it is no way back to a session of its own: {typed}");
    assert_eq!(spoken(cx, &workspace, again), Vec::<String>::new(), "nothing was said to the agent that asks again");
    assert_eq!(spoken(cx, &workspace, PANE), before, "the session that is forked is as it was");
    // The tab that said that the agent had no method is gone: until the one that takes its place says the same, the fork is the agent's own.
    assert_eq!(fork_is_by_summary(cx, &workspace, PANE), (false, false));
    // And the agent refuses again: the press does not hide it, and says so in its band as before.
    refused(cx, handle, &workspace, again, no_method);
    assert_eq!(fork_is_by_summary(cx, &workspace, PANE).0, no_method);
    let third = try_again(cx, handle, &workspace, again);
    let typed = cx.update(|cx| command_of(workspace.read(cx), third, cx));
    assert_eq!(crate::agents::fork_asked_by(&typed), Some((session.as_str(), None)), "asked again as it was the first time: {typed}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn try_again_in_the_tab_of_a_fork_that_the_agent_has_no_method_for_asks_for_the_same_fork_of_the_same_session(cx: &mut TestAppContext) {
    asked_again_for_the_same_fork(cx, true, "fork-again-no-method");
}

#[gpui_kit::test]
fn try_again_in_the_tab_of_a_fork_that_failed_in_the_agents_own_words_asks_for_the_same_fork_of_the_same_session(cx: &mut TestAppContext) {
    asked_again_for_the_same_fork(cx, false, "fork-again-own-words");
}

#[gpui_kit::test]
fn try_again_in_the_tab_of_a_fork_at_a_message_asks_for_the_fork_at_the_same_message_and_shows_the_rows_it_showed(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let dir = folder("fork-again-at");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Claude, &session, &root);
    three_turns(cx, handle, &workspace);
    let third = cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.panes[&PANE].terminal.read(cx).chat().and_then(|log| log.items.iter().rposition(|item| matches!(item, Item::User { .. }))).expect("the third message is a row")
    });
    // The edit of the third message: the Thread goes on in the agent's own session at the answer before it, in a pane that takes its place, with the rows up to there.
    with(cx, handle, &workspace, |ws, window, cx| ws.restart_pane_from(PANE, third, Some(("third, edited".to_string(), Vec::new())), Vec::new(), window, cx));
    settle(cx, handle);
    let fork = focused(cx, &workspace);
    assert_ne!(fork, PANE, "the Thread goes on in a pane of its own");
    let asked = cx.update(|cx| command_of(workspace.read(cx), fork, cx));
    let (source, point) = crate::agents::fork_asked_by(&asked).expect("a fork");
    assert_eq!(source, session, "{asked}");
    let point = point.expect("at a message").to_string();
    let shown = spoken(cx, &workspace, fork);
    assert!(shown.iter().any(|row| row == "asked: second") && !shown.iter().any(|row| row.contains("third")), "the rows up to the message: {shown:?}");
    assert!(fork_note_in(cx, &workspace, fork), "and how the Thread went back");

    refused(cx, handle, &workspace, fork, true);
    assert_eq!(spoken(cx, &workspace, fork), shown, "the agent said nothing: the rows are the window's, and they stay");

    // Asked again, it is the same session at the same message, and the Thread shows what it showed: an agent is told no history of a fork at a message, so these rows are all there is of it.
    let again = try_again(cx, handle, &workspace, fork);
    let typed = cx.update(|cx| command_of(workspace.read(cx), again, cx));
    assert_eq!(crate::agents::fork_asked_by(&typed), Some((session.as_str(), Some(point.as_str()))), "the same session at the same message: {typed}");
    assert!(!typed.contains("--resume"), "{typed}");
    assert_eq!(spoken(cx, &workspace, again), shown, "the same rows, and no word of the edit said to an agent that is not up");
    assert!(fork_note_in(cx, &workspace, again), "and how the Thread went back");

    // Refused in the agent's own words the second time, and asked for a third: the rows go along again.
    refused(cx, handle, &workspace, again, false);
    let third_try = try_again(cx, handle, &workspace, again);
    let typed = cx.update(|cx| command_of(workspace.read(cx), third_try, cx));
    assert_eq!(crate::agents::fork_asked_by(&typed), Some((session.as_str(), Some(point.as_str()))), "asked a third time as it was the first: {typed}");
    assert_eq!(spoken(cx, &workspace, third_try), shown);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What is in the field of the Thread in `pane`: the words, and the files that go along with them.
fn field_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> (String, Vec<String>) {
    cx.update(|cx| {
        let chat = workspace.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread");
        (chat.read(cx).draft(cx), chat.read(cx).attached())
    })
}

/// The messages that the window said to the program of `pane` as the person's own, as the program reads them, in the order they went.
fn said_to_the_program(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    let opening = format!("\x1b]{};", crate::chat::INPUT_CODE);
    cx.update(|cx| {
        workspace.read(cx).panes[&pane]
            .terminal
            .read(cx)
            .written_bytes()
            .iter()
            .filter_map(|bytes| {
                let text = String::from_utf8_lossy(bytes).into_owned();
                match crate::chat::input_of(text.strip_prefix(opening.as_str())?.strip_suffix('\x07')?)? {
                    crate::chat::Input::Say { text, .. } => Some(text),
                    _ => None,
                }
            })
            .collect()
    })
}

/// Whether the words that the window has for the agent of `pane` still wait for it to come up (`Terminal::pointer_waits`).
fn waits_for_the_agent(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).pointer_waits)
}

/// What the choices under the rows of the Thread in `pane` come to, as its log decides them (`fork_at`): whether a fork at the answer `words` would be a fork of the session that the Thread is in, whether one at its last answer
/// would be, and whether the Thread went on after another agent.
fn forks_in_the_session(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, words: &str) -> (bool, bool, bool) {
    cx.update(|cx| {
        let log = workspace.read(cx).panes[&pane].terminal.read(cx).chat().expect("a Thread");
        let at = log.items.iter().position(|item| matches!(item, Item::Said(said) if said == words)).expect("the answer is a row");
        (
            crate::chat_restart::fork_at::has_point(log, at + 1),
            crate::chat_restart::fork_at::has_point(log, log.items.len()),
            crate::chat_restart::fork_at::went_on_after_another(log),
        )
    })
}

/// The agent of `pane` comes up, as a program that begins says it: its name, the folder, and that it can be talked to, in the session that it holds.
fn comes_up(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, root: &std::path::Path) {
    let up = Event::Hello { who: Product::Claude.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some("claude-fork-session".into()) };
    hear(cx, handle, workspace, pane, &[up]);
}

/// Send of the box that edits the third message, with `words`, in the Thread of the pane that says its agent forks: the Thread goes on in a pane that takes its place, in a fork of the session at the
/// answer before the message. That pane.
fn edit_the_third(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, words: &str) -> PaneId {
    let third = cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.panes[&PANE].terminal.read(cx).chat().and_then(|log| log.items.iter().rposition(|item| matches!(item, Item::User { .. }))).expect("the third message is a row")
    });
    let words = words.to_string();
    with(cx, handle, workspace, move |ws, window, cx| ws.restart_pane_from(PANE, third, Some((words, Vec::new())), Vec::new(), window, cx));
    settle(cx, handle);
    let fork = focused(cx, workspace);
    assert_ne!(fork, PANE, "the Thread goes on in a pane of its own");
    fork
}

#[gpui_kit::test]
fn the_words_of_an_edit_that_a_refused_fork_never_took_wait_in_the_field_after_what_was_written_and_go_on_with_try_again(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let dir = folder("fork-again-edit-words");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Claude, &session, &root);
    three_turns(cx, handle, &workspace);
    let fork = edit_the_third(cx, handle, &workspace, "third, edited");
    let shown = spoken(cx, &workspace, fork);
    assert!(waits_for_the_agent(cx, &workspace, fork), "the edited words wait for the agent to come up");
    // What the person writes meanwhile is theirs: it is in the field, where they put it.
    assert!(with(cx, handle, &workspace, |ws, window, cx| ws.chat_bench_draft("and this later", None, window, cx)), "the Thread has a field to write in");

    refused(cx, handle, &workspace, fork, true);
    let both = ("and this later\n\nthird, edited".to_string(), Vec::<String>::new());
    assert_eq!(field_of(cx, &workspace, fork), both, "the words that the agent never took stand after what was written, which is not touched");
    assert!(!waits_for_the_agent(cx, &workspace, fork), "and nothing waits for the agent any more");
    assert_eq!(said_to_the_program(cx, &workspace, fork), Vec::<String>::new(), "no word of them was said to anyone");

    // The Thread that takes its place has the field whole, and shows the rows it showed.
    let again = try_again(cx, handle, &workspace, fork);
    assert_eq!(field_of(cx, &workspace, again), both, "what was written and the words of the edit go on with the Thread");
    assert_eq!(spoken(cx, &workspace, again), shown, "and no word of the edit is among its rows");
    // Its agent is up: what is in the field is the person's to say, and nobody's to say for them.
    comes_up(cx, handle, &workspace, again, &root);
    settle(cx, handle);
    assert_eq!(said_to_the_program(cx, &workspace, again), Vec::<String>::new(), "nothing was sent in the person's place");
    assert_eq!(field_of(cx, &workspace, again), both, "and the field is as it was");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_words_of_an_edit_go_to_the_fork_once_its_agent_is_up_and_are_not_left_in_the_field_as_well(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let dir = folder("fork-edit-words-sent");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Claude, &session, &root);
    three_turns(cx, handle, &workspace);
    let fork = edit_the_third(cx, handle, &workspace, "third, edited");
    assert_eq!(said_to_the_program(cx, &workspace, fork), Vec::<String>::new(), "nothing is said while the agent is not up");
    comes_up(cx, handle, &workspace, fork, &root);
    assert_eq!(said_to_the_program(cx, &workspace, fork), ["third, edited"], "the edited words are the first message of the fork, said once");
    assert_eq!(field_of(cx, &workspace, fork), (String::new(), Vec::<String>::new()), "and they are not in the field as well");
    assert!(!waits_for_the_agent(cx, &workspace, fork), "what is said meanwhile waits no more");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Codex answered the first two turns of the Thread of the pane, Claude Code came up over them and answered two of its own, and says that it forks its session: the answers are two agents', and the session
/// of Claude Code was told the first two in a brief.
fn went_on_after_codex(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, session: &str, root: &std::path::Path) {
    let cwd = root.to_string_lossy().into_owned();
    let user = |text: &str| Event::User { text: text.into(), queued: false, files: Vec::new() };
    let said = |text: &str| Event::Said { text: text.into(), fresh: true };
    let done = || Event::Done { how: How::Fine, words: "done".into(), secs: 1 };
    let told = [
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
        Event::Hello { who: Product::Claude.name().into(), cwd, ready: true, session: Some(session.into()) },
        Event::Forkable { can: true },
        user("third"),
        Event::Started,
        said("three"),
        done(),
        user("fourth"),
        Event::Started,
        said("four"),
        done(),
    ];
    hear(cx, handle, workspace, PANE, &told);
}

#[gpui_kit::test]
fn a_fork_at_an_answer_does_not_take_what_another_agent_said_for_its_own_and_try_again_keeps_it_so_with_what_was_written(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let dir = folder("fork-again-carried-rows");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Claude, &session, &root);
    went_on_after_codex(cx, handle, &workspace, &session, &root);
    // The Thread that is forked: no fork of its session at the answer of Codex, one at the last answer, and it went on after another agent.
    let choices = (false, true, true);
    assert_eq!(forks_in_the_session(cx, &workspace, PANE, "two"), choices, "the Thread that the fork is made of");
    // The fork is under the answer of the third turn, which Claude Code gave itself.
    let at = cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.panes[&PANE].terminal.read(cx).chat().and_then(|log| log.items.iter().position(|item| matches!(item, Item::Said(words) if words == "three"))).expect("the third answer is a row")
    });
    with(cx, handle, &workspace, |ws, window, cx| ws.fork_pane_from(PANE, at, window, cx));
    settle(cx, handle);
    let fork = focused(cx, &workspace);
    assert_ne!(fork, PANE, "the fork is a pane of its own, in a new tab");
    let asked = cx.update(|cx| command_of(workspace.read(cx), fork, cx));
    assert!(crate::agents::fork_asked_by(&asked).is_some_and(|(_, point)| point.is_some()), "the fork is at a message of the session of the agent: {asked}");
    assert_eq!(forks_in_the_session(cx, &workspace, fork, "two"), choices, "the tab does not take the answers of Codex for words of the session that it is a fork of");
    assert!(with(cx, handle, &workspace, |ws, window, cx| ws.chat_bench_draft("kept words", None, window, cx)), "the Thread has a field to write in");

    refused(cx, handle, &workspace, fork, true);
    assert_eq!(forks_in_the_session(cx, &workspace, fork, "two"), choices, "the agent said nothing: the answers are the window's, and they stay as they were");
    let again = try_again(cx, handle, &workspace, fork);
    assert_eq!(forks_in_the_session(cx, &workspace, again, "two"), choices, "put again, the answers of Codex are still another agent's");
    assert_eq!(field_of(cx, &workspace, again), ("kept words".to_string(), Vec::<String>::new()), "what was written goes on with the Thread");
    assert_eq!(said_to_the_program(cx, &workspace, again), Vec::<String>::new(), "and nothing is said to the agent that is asked again");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_fork_at_an_answer_of_a_thread_that_one_agent_said_carries_no_author_and_decides_as_before(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let dir = folder("fork-carried-one-agent");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    let (_guard, handle, workspace) = scene(cx, PANE, Product::Claude, &session, &root);
    three_turns(cx, handle, &workspace);
    let at = cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.panes[&PANE].terminal.read(cx).chat().and_then(|log| log.items.iter().position(|item| matches!(item, Item::Said(words) if words == "two"))).expect("the second answer is a row")
    });
    with(cx, handle, &workspace, |ws, window, cx| ws.fork_pane_from(PANE, at, window, cx));
    settle(cx, handle);
    let fork = focused(cx, &workspace);
    assert_ne!(fork, PANE, "the fork is a pane of its own, in a new tab");
    let asked = cx.update(|cx| command_of(workspace.read(cx), fork, cx));
    assert!(crate::agents::fork_asked_by(&asked).is_some_and(|(_, point)| point.is_some()), "the fork is at a message of the session of the agent: {asked}");
    let (rows, voices, marked, told) = cx.update(|cx| {
        let log = workspace.read(cx).panes[&fork].terminal.read(cx).chat().expect("a Thread");
        (log.items.len(), log.voices.clone(), log.carried_by_fork, log.brief_rows)
    });
    assert!(rows > 0, "the tab shows the rows up to the answer");
    assert!(voices.is_empty() && !marked && told == 0, "nobody else said them, and the session holds them: the Thread keeps no author and no brief for any row, as before: {voices:?}");
    assert_eq!(forks_in_the_session(cx, &workspace, fork, "one"), (true, true, false), "every answer is the agent's own");
    let _ = std::fs::remove_dir_all(&dir);
}
