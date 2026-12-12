//! Where an agent opens on a Computer (`start_there`): the form its person chose, judged by the programs that the Computer has. Claude Code is the agent of the table, as the one whose Thread goes
//! through an adapter that needs `npx`. The first three tests are pure (no window and no Computer); the last two start Claude Code in the window of a Computer that is a far end in the same
//! process, which says it has the programs the test gives it (`start_there_tests`), and no agent runs.

use super::*;
use crate::config::Config;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::workspace::agent_door_tests::window_of;
use crate::workspace::start_there_tests::{computer_that_has, said_in_front};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// Claude Code as the list of agents has it with nothing set: its own screen, and its Thread as the twin.
fn claude() -> Agent {
    agents::candidates(&Config::default()).into_iter().find(|agent| agent.name == "Claude Code").expect("Claude Code is a card")
}

/// The agent as a Computer that has these programs can start it.
fn on_a_computer_with(programs: &[&str]) -> Option<Agent> {
    let found: HashSet<String> = programs.iter().map(|program| program.to_string()).collect();
    agents::available(&[claude()], &found, false).into_iter().next()
}

#[test]
fn a_computer_that_has_the_adapter_starts_the_form_that_was_chosen() {
    let here = on_a_computer_with(&["claude", "npx"]);
    assert_eq!(start_there(None, Form::Chat, here.as_ref()), There::Thread);
    assert_eq!(start_there(None, Form::Terminal, here.as_ref()), There::Screen { line: "claude".to_string(), instead: false });
}

#[test]
fn a_computer_that_has_the_agent_and_no_adapter_opens_its_screen_by_itself_and_says_so() {
    let here = on_a_computer_with(&["claude"]);
    assert_eq!(start_there(None, Form::Chat, here.as_ref()), There::Screen { line: "claude".to_string(), instead: true });
    // The Terminal that was chosen is no fall back, and a door that names the Thread keeps it: its Thread is tried as it always was.
    assert_eq!(start_there(None, Form::Terminal, here.as_ref()), There::Screen { line: "claude".to_string(), instead: false });
    assert_eq!(start_there(Some(Form::Chat), Form::Chat, here.as_ref()), There::Thread);
}

#[test]
fn a_computer_that_has_neither_form_is_left_to_the_start_that_refuses() {
    assert_eq!(on_a_computer_with(&["npx"]), None, "an adapter is no sign that its agent is there");
    assert_eq!(start_there(None, Form::Chat, None), There::Thread);
    assert_eq!(start_there(None, Form::Terminal, None), There::Thread);
}

/// The window of a Computer that has `programs`, with one tab of its own.
fn window_of_a_computer_that_has(cx: &mut TestAppContext, home: &TestHome, programs: &[&str]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, ws) = window_of(cx, home, &[(61, "zsh")], true);
    let programs: Vec<String> = programs.iter().map(|program| program.to_string()).collect();
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some("build-box".to_string());
            ws.far = Some(computer_that_has("build-box", &programs));
        })
    });
    (guard, handle, ws)
}

/// What came of choosing the tile of Claude Code for the window to start (as the shell brings a choice made on this Mac's page): a tab was made or not, whether its pane is a Thread, the
/// line it types into its shell, and what the window says. The answer of the Computer comes on a thread of its own, so it is waited for in real time.
fn start_claude(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> (bool, bool, String, Option<(String, bool)>) {
    let before = cx.update(|cx| ws.read(cx).tabs.len());
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.start_choice("claude-code", None, "", window, cx))).expect("the window is open");
    cx.run_until_parked();
    for _ in 0..200 * crate::testkit::slack() {
        if cx.update(|cx| ws.read(cx).tabs.len()) != before || said_in_front(cx, ws).is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        cx.run_until_parked();
    }
    let (made, thread, line) = cx.update(|cx| {
        let ws = ws.read(cx);
        let made = ws.tabs.len() == before + 1;
        let front = ws.tabs.get(ws.active).map(|tab| tab.focused).unwrap_or_default();
        let held = ws.panes.get(&front);
        let thread = held.is_some_and(|held| held.terminal.read(cx).chat().is_some());
        let line = held.and_then(|held| held.terminal.read(cx).initial_command().map(str::to_string)).unwrap_or_default();
        (made, thread, line)
    });
    (made, thread, line, said_in_front(cx, ws))
}

#[gpui_kit::test]
fn a_computer_that_has_claude_code_and_no_adapter_opens_its_screen_by_itself_and_says_why_in_one_line(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("start-there-no-adapter");
    let home = TestHome::new("start-there-no-adapter");
    let (_guard, handle, ws) = window_of_a_computer_that_has(cx, &home, &["claude"]);
    let (made, thread, line, said) = start_claude(cx, handle, &ws);
    assert!(made, "a tab was made");
    assert!(!thread, "its pane is the agent's own screen and no Thread");
    assert!(line.contains("claude") && !line.contains("acp"), "its own program is typed into the shell of the Computer, and no adapter: {line}");
    let (words, bad) = said.expect("one line says why");
    assert!(!bad && words.contains("build-box") && words.contains("Claude Code"), "it names the Computer and the agent, and is no fault: {words}");
}

#[gpui_kit::test]
fn a_computer_that_has_the_adapter_starts_the_thread_and_the_terminal_that_was_chosen_opens_its_screen_with_no_line(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("start-there-adapter");
    let home = TestHome::new("start-there-adapter");
    let (_guard, handle, ws) = window_of_a_computer_that_has(cx, &home, &["claude", "npx"]);
    let (made, thread, _, said) = start_claude(cx, handle, &ws);
    assert!(made && thread && said.is_none(), "a Thread, as it always was, and nothing is said: made {made}, thread {thread}, said {said:?}");
    // The person chose the Terminal for Claude Code: the same choice as on this Mac, and it is no fall back, so nothing is said.
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.own_screen_agents = vec!["Claude Code".to_string()]));
    let (made, thread, line, said) = start_claude(cx, handle, &ws);
    assert!(made && !thread && said.is_none(), "the screen, and nothing is said: made {made}, thread {thread}, said {said:?}");
    assert!(line.contains("claude") && !line.contains("acp"), "its own program is typed into the shell of the Computer: {line}");
}
