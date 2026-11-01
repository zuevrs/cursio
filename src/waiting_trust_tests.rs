//! The question of trust that an agent asks in a folder it has not met, which is where a Worktree begins (`fix164`, A7; failure class 19 of the study:
//! Orca keeps a `preflightTrust` for it). A Manager that starts a helper in a new Worktree with a first prompt (`agent start --prompt`,
//! `worktree new --prompt`) types that prompt as soon as the helper's screen has stood still for a moment, and a trust question is a screen that
//! stands still: if the prompt were typed into it the first words would answer a question that nobody asked, and the rest would be lost. What
//! holds a prompt back is the typing guard of the server: a menu on the helper's screen is a wait for the person (`Server::target_input_state`), an
//! agent's input at such a pane is refused (`Server::gate_input`), and a trust question's `Yes` is a permission, which an agent never allows for
//! a helper (the owner's rule of 2026-10-24).
//!
//! The screens are what the agents draw, as far as their SHAPE goes (the question, the folder, the offers): they are stand-ins written from the
//! shape, never copied from a real run, and no real agent was started. Whether `claude`, `codex` and `cursor-agent` ask at all in a fresh Worktree,
//! and in which words, is a check that the orchestrator owes (`.par/ref/real_checks_owed.md`).

use crate::server::{HeldInput, InputDecision, Server};
use std::sync::Arc;
use std::time::Instant;

/// The Manager that sends the prompt, and the helper whose screen shows the question. The numbers are unusual so that no other test of the binary
/// reads what this one leaves in the stores that every test shares (`asked::record_subagent_wake`).
const MANAGER: u32 = 2310;
const HELPER: u32 = 2320;

/// Claude Code's question: the cursor on the first of two numbered offers.
const CLAUDE_TRUST: &str = "\
 Do you trust the files in this folder?

 /work/app-task-1

 Claude Code may read files in this folder. Reading untrusted files may lead Claude Code to behave in unexpected ways.

 ❯ 1. Yes, proceed
   2. No, exit

 Enter to confirm · Esc to cancel
";

/// Codex's question, with its own marks (`›` for the cursor, `Yes, continue`).
const CODEX_TRUST: &str = "\
> You are running Codex in /work/app-task-1

  Do you trust the contents of this directory? Working with untrusted contents comes with higher risk of prompt injection.

› 1. Yes, continue
  2. No, quit

  Press enter to continue
";

/// Gemini CLI's question, with three numbered offers.
const GEMINI_TRUST: &str = "\
 Do you trust this folder?

 ● 1. Trust folder (app-task-1)
   2. Trust parent folder (work)
   3. Don't trust

 Use Enter to select
";

/// Cursor Agent's question, drawn with a letter in brackets in front of each offer and not a number.
const CURSOR_TRUST: &str = "\
 Workspace Trust Required

 Cursor Agent can execute code and access files in this directory.

 [a] Trust this workspace
 [q] Quit
";

/// What an agent shows once it is ready for its first prompt.
const READY: &str = "\
 Welcome to the agent

 > ";

const PROMPT: &str = "fix the failing build";

fn seat(screen: &str) -> Arc<Server> {
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(MANAGER, None, "claude", None);
    let _helper = server.add_test_pane(HELPER, None, "claude", None);
    show(&server, screen);
    server
}

fn show(server: &Server, screen: &str) {
    server.feed_test_pane(HELPER, &format!("\x1b[2J\x1b[H{}", screen.replace('\n', "\r\n")));
}

/// What the typing guard decides for the Manager's first prompt, as `agent start --prompt` sends it (`prompt_agent_with`: no `--when idle`, no force).
fn first_prompt(server: &Server) -> InputDecision {
    server.gate_input(HELPER, Some(MANAGER), false, false, HeldInput::Say { text: PROMPT.into(), enter: true }, Instant::now())
}

fn is_refused(decision: &InputDecision) -> bool {
    matches!(decision, InputDecision::Refuse(words) if words.starts_with("refused: "))
}

#[test]
fn a_first_prompt_is_held_back_while_a_question_of_trust_with_numbered_offers_is_on_the_screen() {
    for (agent, screen) in [("Claude Code", CLAUDE_TRUST), ("Codex", CODEX_TRUST), ("Gemini CLI", GEMINI_TRUST)] {
        let server = seat(screen);
        let held = first_prompt(&server);
        assert!(is_refused(&held), "{agent}: the prompt was not held back: {held:?}");
        // The question is a permission: it is not the Manager's to answer, so the words say whose it is (the person, on the Board or in the pane).
        assert!(matches!(&held, InputDecision::Refuse(words) if words.contains("the user's to allow")), "{agent}: {held:?}");
    }
}

#[test]
fn the_same_prompt_goes_once_the_question_is_answered_and_the_agent_is_ready() {
    for (agent, screen) in [("Claude Code", CLAUDE_TRUST), ("Codex", CODEX_TRUST), ("Gemini CLI", GEMINI_TRUST)] {
        let server = seat(screen);
        assert!(is_refused(&first_prompt(&server)), "{agent}");
        show(&server, READY);
        assert_eq!(first_prompt(&server), InputDecision::Send, "{agent}: the question was answered and the prompt is still held");
    }
}

#[test]
fn a_prompt_to_a_pane_that_asks_nothing_goes_at_once() {
    let server = seat(READY);
    assert_eq!(first_prompt(&server), InputDecision::Send);
}

/// Cursor Agent's question is drawn here with a letter in brackets in front of each offer, and nothing in `menu::find` reads that as offers: it knows
/// numbers, a mark with the keys that move it, a row of buttons and a yes-or-no. So the guard sees no menu, and the first prompt WOULD be typed into
/// the question, where its first `a` is the offer `Trust this workspace`. This pins what IS, not what should be: the shape is a stand-in (whether the
/// real screen is drawn so is a real check that is owed), and when `menu::find` learns such offers this test is mended to the new fact: held back,
/// as the three above are, and Cursor goes into their list.
#[test]
fn known_gap_offers_chosen_by_a_letter_in_brackets_are_no_menu_to_the_guard_and_the_first_prompt_goes() {
    let server = seat(CURSOR_TRUST);
    assert_eq!(first_prompt(&server), InputDecision::Send, "the guard now holds this question: move Cursor into the first test above");
}
