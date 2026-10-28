//! `Switch account` is offered on the line of a limit for a Thread that runs on this computer and for no other (`fix114`, q6): an account is
//! what an agent is given when it is started, and the accounts that Cursio keeps are the ones of the computer it runs on, so the press of a
//! Thread of another computer changed a store that its agent never reads and started it again as the same account. The line as the window
//! draws it is `chat_ui::window_tests::switch_account_computer`.

use super::ended::action_here;
use super::*;

const LIMIT: &str = "rate_limit_error: 5-hour limit reached \u{b7} resets in 2h";
const NOW: i64 = 1_760_000_000;

#[test]
fn switching_the_account_is_for_a_thread_that_runs_here_and_every_agent_of_another_computer_has_the_retry_that_every_line_has() {
    let switch = Action::SwitchAccount { profile: "work".into() };
    for who in ["Claude Code", "Codex", "omp", "pi", "OpenCode", "Cursor Agent", "Gemini CLI", "dsh", "Helper", "an agent that nobody knows"] {
        assert_eq!(action_here(switch.clone(), who, true), switch, "{who} here keeps the button");
        assert_eq!(action_here(switch.clone(), who, false), Action::TryAgain, "{who} on another computer has the retry");
    }
    assert_eq!(Action::TryAgain.label(), "Try again");
}

#[test]
fn a_limit_with_another_account_ready_says_switch_account_for_the_error_and_the_line_of_another_computer_turns_it_into_the_retry() {
    // The words of the error are the same wherever the Thread runs: what changes is the one thing that the line offers.
    let plain = plain_error_with(LIMIT, Some("work"), NOW);
    assert_eq!(plain.action, Some(Action::SwitchAccount { profile: "work".into() }));
    let here = plain.action.clone().map(|action| action_here(action, "Claude Code", true));
    let there = plain.action.map(|action| action_here(action, "Claude Code", false));
    assert_eq!(here, Some(Action::SwitchAccount { profile: "work".into() }));
    assert_eq!(there, Some(Action::TryAgain));
    // A limit with no other account ready was the retry already, here and there.
    let alone = plain_error_with(LIMIT, None, NOW);
    assert_eq!(alone.action, Some(Action::TryAgain));
    assert_eq!(alone.action.map(|action| action_here(action, "Claude Code", false)), Some(Action::TryAgain));
}
