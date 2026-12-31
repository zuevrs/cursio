//! Asking the unified Cursor Agent for the usage limit of its plan: who is asked and where, what is run, what a press leaves on the card, and what is said when the answer is not a figure. No program is started: a build
//! for a test answers what the test said (`answer_in_test`), and the shapes of a report are read by plain functions of its text (`antigravity_ask::answer_of`).

use super::*;
use crate::limits::Window;
use crate::vendors::cursor::kind::{ProgramKind, forced};

fn told(used: f32) -> Limits {
    let now = super::super::now();
    Limits { pools: Vec::new(), five_hour: Some(Window { used, resets_at: now + 3600 }), week: None, month: None, seen_at: now, plan: None }
}

#[test]
fn only_cursor_agent_is_asked_by_either_name_the_window_calls_it() {
    for name in ["Cursor Agent", "cursor-agent"] {
        assert!(can_ask(name), "{name}");
    }
    for name in ["Codex", "Antigravity", "Claude Code", "Grok Build", "OpenCode", "Devin", "Gemini CLI", "omp", "", "No Such Agent"] {
        assert!(!can_ask(name), "{name:?} is no Cursor Agent");
    }
}

#[test]
fn the_sign_is_for_the_unified_program_that_is_here_and_for_no_other() {
    assert!(!installed() && !crate::limits::can_ask_here("Cursor Agent"), "a test is told which program is here, and says none until it does");
    {
        let _here = present_in_test();
        assert!(installed() && crate::limits::can_ask_here("Cursor Agent"));
        assert!(!crate::limits::can_ask_here("Codex") && !crate::limits::can_ask_here("Grok Build"), "the other agents are asked, or not, by their own way");
        // The program that is here and is not the unified one has no `usage` to ask: nothing is started for it.
        let _older = forced(ProgramKind::Legacy);
        assert!(!installed() && !ask_now("Cursor Agent"));
        let _unknown = forced(ProgramKind::Unknown);
        assert!(!installed() && !ask_now("Cursor Agent"), "a program that has not said what it is yet is read as the older one until it does");
    }
    assert!(!installed(), "what a test said does not outlive it");
}

#[test]
fn the_question_is_the_programs_own_command_that_prints_the_usage_limit() {
    let launch = asking(PathBuf::from("/home/person/.local/bin/cursor-agent"));
    assert_eq!(launch.program, PathBuf::from("/home/person/.local/bin/cursor-agent"));
    assert_eq!(launch.args, ["usage"], "the command, and nothing of a Thread, a model or a prompt");
}

#[test]
fn a_press_leaves_what_the_program_said_on_the_card_and_the_sign_as_it_was() {
    let _here = present_in_test();
    assert_eq!(ask_state(), Ask::Idle);
    assert!(asked(super::super::now()).is_none(), "nothing is known until it is asked");
    {
        let _answering = answer_in_test(Ok(told(42.0)));
        assert!(ask_now("Cursor Agent"), "a question was out");
        assert_eq!(ask_state(), Ask::Idle, "and it was answered where it stood");
        let said = asked(super::super::now()).expect("what it said");
        assert_eq!(said.five_hour.map(|window| window.used), Some(42.0));
        // The window's `shown` puts it beside the feed, and the card finds it by the agent's own name and by no other.
        let shown = crate::limits::shown();
        assert_eq!(shown.of("Cursor Agent").and_then(|told| told.five_hour.as_ref()).map(|window| window.used), Some(42.0));
        assert!(shown.of("Antigravity").is_none() && shown.of("Codex").is_none(), "{shown:?}");
    }
    assert!(asked(super::super::now()).is_none(), "what a test asked does not outlive it");
}

#[test]
fn what_went_wrong_is_kept_for_the_head_of_the_card_and_names_no_other_agent() {
    let _here = present_in_test();
    // Each way an answer can fail is kept as words for the head; where the program said something, a piece of it is there too (masked and cut: `said_of`).
    for (failure, kept) in [
        (Failure::SignIn, None),
        (Failure::Silent, None),
        (Failure::NotInstalled, None),
        (Failure::Refused("boom".to_string()), Some("boom")),
        (Failure::Refused(String::new()), None),
        (Failure::NoQuotas(String::new()), None),
        (Failure::NoQuotas("Plan: Pro".to_string()), Some("Plan: Pro")),
        (Failure::NothingUsed, None),
    ] {
        let _answering = answer_in_test(Err(failure.clone()));
        assert!(ask_now("Cursor Agent"), "{failure:?}");
        let Ask::Failed(said) = ask_state() else { panic!("{failure:?}: a failure is kept for the card") };
        assert!(!said.trim().is_empty() && !said.contains("Antigravity"), "{failure:?}: {said:?}");
        if let Some(kept) = kept {
            assert!(said.contains(kept), "{failure:?}: what the program said is on the card: {said:?}");
        }
    }
    assert_eq!(ask_state(), Ask::Idle, "the last answer was taken back with its guard");
    assert!(ask_now("Cursor Agent") && matches!(ask_state(), Ask::Failed(_)), "with nothing said by a test, there is no program to start: it is not installed");
}

#[test]
fn the_limits_door_asks_cursor_agent_by_its_name_and_says_where_its_own_question_stands() {
    let _here = present_in_test();
    assert!(crate::limits::can_ask("Cursor Agent") && crate::limits::can_ask_here("Cursor Agent"));
    let _answering = answer_in_test(Err(Failure::Silent));
    assert!(crate::limits::ask_now("Cursor Agent"));
    assert!(matches!(crate::limits::ask_state_for("Cursor Agent"), Ask::Failed(why) if !why.is_empty()), "its own question went wrong, and the head says it");
    assert_eq!(crate::limits::ask_state_for("Antigravity"), Ask::Idle, "the question of one agent is not the head of another's card");
    assert_eq!(crate::limits::ask_state_for("Codex"), Ask::Idle);
}

#[test]
fn a_report_in_words_that_are_not_read_is_told_as_it_is_and_no_figure_is_made_of_it() {
    // The program's own report was never seen: this is a guess at what it might say, not a record of it. What the reader does not know is the first line the program said, masked, and never a number.
    let now = 1_800_000_000;
    let outcome = super::super::antigravity_ask::answer_of("Plan: Pro\nIncluded usage: $12.40 of $20.00\n", Some(true), now);
    assert_eq!(outcome.as_ref().err(), Some(&Failure::NoQuotas("Plan: Pro".to_string())));
    assert!(words(&outcome.unwrap_err()).contains("Plan: Pro"), "the first line it said is what the head shows of it");
    // A program that ended with an error says it in its own words, masked; one that wants a sign-in is told so.
    let refused = super::super::antigravity_ask::answer_of("usage: no such session\n", Some(false), now);
    assert_eq!(refused.as_ref().err(), Some(&Failure::Refused("usage: no such session".to_string())));
    let signed_out = super::super::antigravity_ask::answer_of("You are not logged in. Run `cursor-agent login`.\n", Some(false), now);
    assert_eq!(signed_out.as_ref().err(), Some(&Failure::SignIn));
}

#[test]
fn a_report_worded_as_sentences_is_read_into_the_windows_as_antigravitys_is() {
    let now = 1_800_000_000;
    let report = "5-hour limit: 42% used, resets in 3h 12m\nWeekly limit: 61% used, resets in 4 days\n";
    let read = super::super::antigravity_ask::answer_of(report, Some(true), now).expect("the windows");
    assert_eq!(read.five_hour.map(|window| (window.used, window.resets_at)), Some((42.0, now + 11_520)));
    assert_eq!(read.week.map(|window| (window.used, window.resets_at)), Some((61.0, now + 4 * 86_400)));
    assert!(read.month.is_none() && read.plan.is_none());
}
