//! A plain shell that an agent typed into is that agent's hands until a person types in it (`night_manager_helpers_hostile`). Two rules of the owner hold for
//! an agent and are kept at the door of the server: it never allows what a helper asks to be allowed (`Server::gate_input`), and a helper it starts has no more
//! power than it has (`Server::check_power`). Both took a plain shell for a PERSON's ("a person typed it there"), so an agent that typed
//! `cursio answer 5 1` or `cursio agent start -- claude --dangerously-skip-permissions` into a shell of its own, one `pane_send` away, was a person: the helper's
//! ask was allowed by the agent and the helper started with all the power. The shell that an agent typed into last, and no person since, is the agent's.
//!
//! The panes are the server's test panes (no program, no terminal): the helper's screen is what Claude Code draws at its ask.

use super::*;
use super::power_cap::set_test_words;

/// The Manager (an agent), the plain shell, and the helper whose ask is on its screen. The numbers are unusual and the helper has no parent: a child
/// that says it waits wakes its parent through a store that every test of the binary shares (`asked::record_subagent_wake`).
const MANAGER: u32 = 2110;
const SHELL: u32 = 2111;
const HELPER: u32 = 2120;

/// A Manager of Claude Code in plan mode (what it may do is `Safe`).
const SAFE_WORDS: &[&str] = &["claude", "--permission-mode", "plan"];

/// Claude Code's ask to run a command, as `menu`'s own tests have it.
const CLAUDE_ASK: &str = "\
 Bash command

   cargo test --release
   Run the unit tests

 Do you want to proceed?
 ❯ 1. Yes
   2. Yes, and don't ask again for: cargo test:*
   3. No, and tell Claude what to do differently (esc)

 Esc to cancel
";

fn seat() -> (Arc<Server>, [mpsc::Receiver<Vec<u8>>; 3]) {
    let server = Server::new_test_server();
    let manager = server.add_test_pane(MANAGER, None, "claude", None);
    let shell = server.add_test_shell(SHELL);
    let helper = server.add_test_pane(HELPER, None, "claude", None);
    server.feed_test_pane(HELPER, &format!("\x1b[2J\x1b[H{}", CLAUDE_ASK.replace('\n', "\r\n")));
    set_test_words(MANAGER, SAFE_WORDS);
    (server, [manager, shell, helper])
}

/// What the server decides for the keys of a Yes that `from` presses at the helper's ask, as `cursio answer` presses them.
fn allows(server: &Server, from: Option<u32>) -> InputDecision {
    server.gate_input(HELPER, from, false, true, HeldInput::Keys { keys: vec!["enter".into()] }, Instant::now())
}

/// The Manager types a line into the shell.
fn manager_types(server: &Server, line: &str) -> InputDecision {
    server.gate_input(SHELL, Some(MANAGER), false, false, HeldInput::Say { text: line.into(), enter: true }, Instant::now())
}

fn is_the_guards_refusal(decision: &InputDecision) -> bool {
    matches!(decision, InputDecision::Refuse(message)
        if message.starts_with("refused: ") && message.contains("what a helper asks to be allowed is the user's to allow") && message.contains(&format!("pane {HELPER}")))
}

/// A helper that the shell starts, as `cursio agent start` run in it asks the server (`CURSIO_PANE` of the shell is the claim).
fn start_from_the_shell(server: &Server, line: &str) -> Result<(), String> {
    server.check_power(&Request::Launch(Launch { cwd: None, name: Some("helper".into()), input: Some(format!("{line}\r")), parent_pane: Some(SHELL), idem: None, tab: false }))
}

#[test]
fn what_a_person_presses_through_a_shell_is_still_allowed_and_what_the_manager_presses_through_it_is_not() {
    let (server, _keyboards) = seat();
    // A person typed `cursio answer` in the shell: the claim of a plain shell's pane is a person's, as it always was.
    assert_eq!(allows(&server, Some(SHELL)), InputDecision::Send, "a person at the shell");
    // The Manager types a line into that shell (a `pane_send`): from now on the shell is the Manager's hands.
    assert_eq!(manager_types(&server, "cursio answer 2120 1"), InputDecision::Send);
    let decision = allows(&server, Some(SHELL));
    assert!(is_the_guards_refusal(&decision), "the agent allowed a helper's ask through a shell it typed into: {decision:?}");
    // The Manager's own press is refused as it was, and a person at the window is still let through.
    assert!(is_the_guards_refusal(&allows(&server, Some(MANAGER))));
    assert_eq!(allows(&server, None), InputDecision::Send, "a person at a command line with no pane");
}

#[test]
fn a_person_who_types_in_the_shell_takes_it_back() {
    let (server, _keyboards) = seat();
    assert_eq!(manager_types(&server, "echo hi"), InputDecision::Send);
    assert!(is_the_guards_refusal(&allows(&server, Some(SHELL))));
    // The person's key, as the window sends it (`window_typed`): the cooldown of an agent's prompt begins and the shell is the person's again.
    server.window_typed(SHELL, b"l".to_vec());
    assert_eq!(allows(&server, Some(SHELL)), InputDecision::Send, "the person is at the shell now");
}

#[test]
fn a_helper_that_a_manager_has_a_shell_start_has_no_more_power_than_the_manager() {
    let (server, _keyboards) = seat();
    let full = "claude --dangerously-skip-permissions";
    // Nobody typed in the shell: a start from it is a person's, whatever it asks.
    assert_eq!(start_from_the_shell(&server, full), Ok(()), "a person at the shell");
    // The Manager (plan mode) types the start into it: the shell is its hands, so the helper is judged by the Manager.
    assert_eq!(manager_types(&server, &format!("cursio agent start --terminal -- {full}")), InputDecision::Send);
    let refused = start_from_the_shell(&server, full).expect_err("the Manager's helper asked for more than the Manager has");
    assert!(refused.starts_with("refused: a helper does not get more power than its Manager: it asked for full access"), "{refused}");
    assert!(refused.contains(&format!("pane {MANAGER}")) || refused.contains("has less"), "{refused}");
    // What the Manager has it may give: a plain start of a helper that asks nothing is let through.
    assert_eq!(start_from_the_shell(&server, "codex"), Ok(()), "a start that asks for nothing is never refused");
    // A person who types in the shell takes it back.
    server.window_typed(SHELL, b"l".to_vec());
    assert_eq!(start_from_the_shell(&server, full), Ok(()), "a person at the shell again");
}
