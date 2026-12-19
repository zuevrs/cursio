//! What the agent of a run used is asked of the host once, as the run ends, and is kept in the run and in its line of the history: not asked of a run that goes on, nor of a run of a program, and what the
//! host does not know stays none, which is not zero. The host is a stand-in that says what it is told to say; no real agent and no file of one.

use super::thread_tests::{Files, Quiet, entry};
use super::*;
use crate::runs::Spent;

/// Any time will do for an Automation that goes on every ten minutes.
const T0: Unix = 1_760_000_000;

/// An Automation called `review` that starts an agent every ten minutes, with `more` lines in its entry.
fn agent_entry(more: &str) -> String {
    format!("[[schedule]]\nname = \"review\"\nwhen = \"every 10m\"\ntz = \"UTC\"\nagent = \"claude\"\nprompt = \"look at the diff\"\nproject = \"/tmp\"\n{more}\n")
}

const KNOWN: Spent = Spent { tokens: Some(1_200), cost_nanos: Some(310_000_000) };

#[test]
fn what_the_agent_used_is_asked_once_as_its_run_ends_and_is_kept_with_the_run_and_its_line() {
    let files = Files::new("spent-once", &agent_entry(""));
    let mut host = Quiet { spent: Some(KNOWN), ..Quiet::default() };
    let mut thread = files.begin(T0);
    thread.turn(T0 + 600, &mut host);
    thread.turn(T0 + 610, &mut host);
    // It stops to ask the person a question, which changes how it stands and is not its end.
    host.look = Some(Look::Waiting("which branch?".into()));
    thread.turn(T0 + 615, &mut host);
    assert_eq!(thread.engine.runs()[0].status, Status::NeedsYou);
    assert!(host.asked.is_empty(), "a run that goes on has not used what it will: {:?}", host.asked);
    assert_eq!(thread.engine.runs()[0].spent, None);
    host.look = Some(Look::Done);
    thread.turn(T0 + 620, &mut host);
    thread.turn(T0 + 640, &mut host);
    let run = &thread.engine.runs()[0];
    assert_eq!((run.status, run.spent), (Status::Done, Some(KNOWN)));
    assert_eq!(host.asked, [("claude".to_string(), 1)], "once, of the agent that the Automation starts, with the one seat of the run");
    // The line of the history holds it, so that a start of the server after it has it too.
    assert_eq!(files.runs()[0].spent, Some(KNOWN));
    let restarted = files.begin(T0 + 700);
    assert_eq!(restarted.engine.runs()[0].spent, Some(KNOWN));
}

#[test]
fn a_program_has_no_agent_to_ask_of_and_what_the_host_does_not_know_is_none_and_a_zero_it_says_is_a_zero() {
    let program = Files::new("spent-program", &entry("build", "every 10m", ""));
    let mut host = Quiet { spent: Some(KNOWN), look: Some(Look::Done), ..Quiet::default() };
    let mut thread = program.begin(T0);
    thread.turn(T0 + 600, &mut host);
    thread.turn(T0 + 620, &mut host);
    assert_eq!((thread.engine.runs()[0].status, thread.engine.runs()[0].spent), (Status::Done, None));
    assert!(host.asked.is_empty(), "a run of a program has no session to read: {:?}", host.asked);

    let unknown = Files::new("spent-unknown", &agent_entry(""));
    let mut host = Quiet { look: Some(Look::Done), ..Quiet::default() };
    let mut thread = unknown.begin(T0);
    thread.turn(T0 + 600, &mut host);
    thread.turn(T0 + 620, &mut host);
    assert_eq!((thread.engine.runs()[0].status, thread.engine.runs()[0].spent), (Status::Done, None), "asked, and the host did not know");
    assert_eq!(host.asked.len(), 1);

    let zero = Files::new("spent-zero", &agent_entry(""));
    let said = Spent { tokens: Some(0), cost_nanos: Some(0) };
    let mut host = Quiet { spent: Some(said), look: Some(Look::Done), ..Quiet::default() };
    let mut thread = zero.begin(T0);
    thread.turn(T0 + 600, &mut host);
    thread.turn(T0 + 620, &mut host);
    assert_eq!(thread.engine.runs()[0].spent, Some(said), "a zero that the agent recorded is told as a zero");
}

#[test]
fn a_run_that_failed_keeps_what_its_agent_used_and_one_that_ran_out_of_time_is_not_told_while_its_agent_goes_on() {
    let files = Files::new("spent-failed", &agent_entry(""));
    let mut host = Quiet { spent: Some(KNOWN), look: Some(Look::Failed("claude ended with code 2".into())), ..Quiet::default() };
    let mut thread = files.begin(T0);
    thread.turn(T0 + 600, &mut host);
    thread.turn(T0 + 620, &mut host);
    let run = &thread.engine.runs()[0];
    assert_eq!((run.status, run.spent), (Status::Failed, Some(KNOWN)));

    // At its time limit the run is over, but its agent is not: it is at work until its panes are closed, at twice the time, and what it used by now is not what it uses.
    let slow = Files::new("spent-timed-out", &agent_entry("max_minutes = 1"));
    let mut host = Quiet { spent: Some(KNOWN), ..Quiet::default() };
    let mut thread = slow.begin(T0);
    thread.turn(T0 + 600, &mut host);
    thread.turn(T0 + 640, &mut host);
    assert!(host.asked.is_empty(), "forty seconds into a limit of a minute it goes on");
    thread.turn(T0 + 700, &mut host);
    let run = &thread.engine.runs()[0];
    assert_eq!((run.status, run.spent), (Status::TimedOut, None));
    assert!(host.asked.is_empty(), "{:?}", host.asked);
}

#[test]
fn an_automation_taken_out_of_the_config_while_its_run_goes_on_has_no_agent_to_ask_of() {
    let files = Files::new("spent-taken-out", &agent_entry(""));
    let mut host = Quiet { spent: Some(KNOWN), ..Quiet::default() };
    let mut thread = files.begin(T0);
    thread.turn(T0 + 600, &mut host);
    files.put(&entry("other", "every 1h", ""));
    thread.turn(T0 + 610, &mut host);
    host.look = Some(Look::Done);
    thread.turn(T0 + 630, &mut host);
    let run = &thread.engine.runs()[0];
    assert_eq!((run.status, run.spent), (Status::Done, None), "which agent it started is the config's word, and the config no longer says");
    assert!(host.asked.is_empty());
}

#[test]
fn what_the_agent_used_waits_with_its_line_for_the_disk_and_is_asked_of_the_host_only_once() {
    let files = Files::new("spent-disk", &agent_entry(""));
    let mut host = Quiet { spent: Some(KNOWN), ..Quiet::default() };
    let mut thread = files.begin(T0);
    thread.turn(T0 + 600, &mut host);
    // The disk cannot be written when the run ends: what its agent used is kept with the run, and the line is written when the folder is back.
    files.take_history_away();
    host.look = Some(Look::Done);
    thread.turn(T0 + 620, &mut host);
    assert_eq!(thread.engine.runs()[0].spent, Some(KNOWN));
    assert_eq!(thread.unsaved.runs.keys().copied().collect::<Vec<u64>>(), [1]);
    files.give_history_back();
    thread.turn(T0 + 620 + RETRY_EVERY, &mut host);
    assert!(thread.unsaved.runs.is_empty());
    assert_eq!(files.runs()[0].spent, Some(KNOWN), "the line that was written late holds it");
    assert_eq!(host.asked.len(), 1, "the try that wrote it did not ask the host again");
}

#[test]
fn a_run_that_the_server_left_going_is_ended_by_the_next_start_with_nothing_made_up_of_what_its_agent_used() {
    let files = Files::new("spent-left-going", &agent_entry(""));
    let mut host = Quiet { spent: Some(KNOWN), ..Quiet::default() };
    let mut thread = files.begin(T0);
    thread.turn(T0 + 600, &mut host);
    assert_eq!(thread.engine.runs()[0].status, Status::Running);
    // The server stops with the run going, and the start after it ends the run: its pane and its note of the session went with the server, and the host is not asked.
    let mut restarted = files.begin(T0 + 700);
    restarted.turn(T0 + 701, &mut host);
    let run = &restarted.engine.runs()[0];
    assert!(run.status.over(), "{:?}", run.status);
    assert_eq!(run.spent, None);
    assert!(host.asked.is_empty(), "{:?}", host.asked);
}
