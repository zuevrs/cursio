//! The table of `Presses`, which keeps what a press of a button of the Agents page is doing and what it came to (the owner's A741): what a second press does, which presses hold
//! each other up, how long an ending is kept and when the facts of the page take its place. The clock is a value that the test moves, so nothing here waits.

use crate::settings_ui::agents_page::press::{Begin, Course, Press, Presses, KEPT};
use crate::welcome::Agent;
use std::time::{Duration, Instant};

const MINUTE: Duration = Duration::from_secs(60);

fn begun(presses: &mut Presses, agent: Agent, press: Press, at: Instant) -> Begin {
    presses.begin(agent, press, None, at)
}

#[test]
fn a_second_press_of_a_button_that_is_at_work_joins_it_and_so_does_another_button_of_the_same_files() {
    let (mut presses, t) = (Presses::default(), Instant::now());
    assert_eq!(begun(&mut presses, Agent::OpenCode, Press::Hooks, t), Begin::Started);
    assert_eq!(begun(&mut presses, Agent::OpenCode, Press::Hooks, t), Begin::Joined);
    assert_eq!(begun(&mut presses, Agent::OpenCode, Press::SetUp, t), Begin::Joined, "Set up changes the same files");
    assert_eq!(begun(&mut presses, Agent::OpenCode, Press::TakeOut, t), Begin::Joined);
    assert_eq!(presses.began(), 1);
    assert_eq!(presses.files_going_of(Agent::OpenCode), Some(Press::Hooks));
    // The files of another agent wait for them: the press is not heard.
    assert_eq!(begun(&mut presses, Agent::Claude, Press::Hooks, t), Begin::Held);
    assert_eq!(presses.files_going_of(Agent::Claude), None);
    // When it ends, the next press begins.
    presses.end(Agent::OpenCode, Press::Hooks, Course::Done(None), t);
    assert_eq!(presses.files_going(), None);
    assert_eq!(begun(&mut presses, Agent::Claude, Press::Hooks, t), Begin::Started);
    assert_eq!(presses.began(), 2);
}

#[test]
fn a_move_is_another_lane_that_waits_for_no_files_and_holds_none_up() {
    let (mut presses, t) = (Presses::default(), Instant::now());
    assert_eq!(presses.begin(Agent::Codex, Press::Move, Some("0.4.2".into()), t), Begin::Started);
    assert_eq!(presses.begin(Agent::Codex, Press::Move, Some("0.4.2".into()), t), Begin::Joined);
    assert_eq!(begun(&mut presses, Agent::Claude, Press::Hooks, t), Begin::Started, "files are not held up by an adapter that moves");
    assert_eq!(presses.begin(Agent::Gemini, Press::Move, Some("1.0.0".into()), t), Begin::Started, "each agent moves its own adapter");
    assert_eq!(presses.files_going_of(Agent::Codex), None, "a move is no work on the files, the head says nothing of it");
    assert_eq!(presses.began(), 3);
}

#[test]
fn an_ending_is_kept_for_ten_minutes_from_its_end_and_a_job_that_goes_on_is_never_let_go() {
    let (mut presses, t) = (Presses::default(), Instant::now());
    assert_eq!(begun(&mut presses, Agent::OpenCode, Press::Hooks, t), Begin::Started);
    // Ten minutes on, it still goes on.
    presses.forget(t + 30 * MINUTE);
    assert!(presses.told(Agent::OpenCode, t + 30 * MINUTE).is_some_and(|record| matches!(record.course, Course::Going(_))));
    assert_eq!(presses.files_going_of(Agent::OpenCode), Some(Press::Hooks));
    // It ends, and what it came to is kept from its end and not from its beginning.
    let ended = t + 30 * MINUTE;
    presses.end(Agent::OpenCode, Press::Hooks, Course::Done(None), ended);
    assert!(presses.told(Agent::OpenCode, ended + KEPT - Duration::from_secs(1)).is_some());
    assert!(presses.told(Agent::OpenCode, ended + KEPT).is_none(), "ten minutes after its end it is let go");
    presses.forget(ended + KEPT);
    assert!(presses.told(Agent::OpenCode, ended).is_none(), "and forgotten for good");
    // A failure is kept the same time, and the page's words are what it said.
    let lines = vec!["Cursio could not set up OpenCode".to_string(), "OpenCode: the file is not writable".to_string()];
    presses.end(Agent::OpenCode, Press::SetUp, Course::Failed(lines.clone()), ended);
    assert_eq!(presses.said(Agent::OpenCode, ended + 9 * MINUTE), lines.as_slice());
    assert!(presses.said(Agent::OpenCode, ended + 10 * MINUTE).is_empty());
    assert!(presses.said(Agent::Claude, ended).is_empty(), "it is the agent's own");
}

#[test]
fn a_new_try_of_an_agent_lets_go_of_what_another_button_of_it_said_went_wrong() {
    let (mut presses, t) = (Presses::default(), Instant::now());
    presses.end(Agent::Codex, Press::Hooks, Course::Failed(vec!["Cursio could not install the hooks".into(), "Codex: no".into()]), t);
    presses.end(Agent::Claude, Press::Hooks, Course::Failed(vec!["Claude: no".into()]), t);
    assert_eq!(presses.said(Agent::Codex, t).len(), 2);
    // A move of Codex begins: the words of its failed hooks are the last try's and not this one's. Another agent's words are its own.
    assert_eq!(presses.begin(Agent::Codex, Press::Move, Some("0.4.2".into()), t), Begin::Started);
    assert!(presses.said(Agent::Codex, t).is_empty());
    assert_eq!(presses.said(Agent::Claude, t), ["Claude: no".to_string()].as_slice());
    // What was held or joined is no try: it lets go of nothing.
    presses.end(Agent::Codex, Press::Move, Course::Failed(vec!["Codex: npm is down".into()]), t);
    assert_eq!(begun(&mut presses, Agent::Claude, Press::SetUp, t), Begin::Started);
    assert_eq!(begun(&mut presses, Agent::Codex, Press::Hooks, t), Begin::Held);
    assert_eq!(presses.said(Agent::Codex, t), ["Codex: npm is down".to_string()].as_slice());
}

#[test]
fn the_press_that_the_line_tells_of_is_the_one_that_goes_on_or_else_the_one_that_ended_last() {
    let (mut presses, t) = (Presses::default(), Instant::now());
    presses.end(Agent::Codex, Press::Move, Course::Done(Some("0.4.2".into())), t);
    presses.end(Agent::Codex, Press::Hooks, Course::Done(None), t + MINUTE);
    assert_eq!(presses.told(Agent::Codex, t + 2 * MINUTE).map(|record| record.press), Some(Press::Hooks));
    // A move that begins now goes before an ending.
    assert_eq!(presses.begin(Agent::Codex, Press::Move, Some("0.4.3".into()), t + 3 * MINUTE), Begin::Started);
    assert_eq!(presses.told(Agent::Codex, t + 3 * MINUTE).map(|record| record.press), Some(Press::Move));
    // The card's buttons have no line; a failure is told by `said`, not by `told`.
    presses.end(Agent::Claude, Press::SetUp, Course::Done(None), t);
    presses.end(Agent::Claude, Press::TakeOut, Course::Failed(vec!["no".into()]), t);
    assert!(presses.told(Agent::Claude, t).is_none());
}

#[test]
fn what_the_facts_say_takes_the_place_of_an_ending_as_soon_as_they_are_read_again() {
    let (mut presses, t) = (Presses::default(), Instant::now());
    presses.end(Agent::Codex, Press::Move, Course::Done(Some("0.4.2".into())), t);
    assert!(presses.told(Agent::Codex, t).is_some_and(|record| record.fresh), "the page has not read the facts since: its word is the freshest");
    presses.facts_read();
    assert!(presses.told(Agent::Codex, t).is_some_and(|record| !record.fresh), "kept, but a fault the facts show is now said before it");
    // A job that goes on is no ending: reading the facts does not make it stale.
    assert_eq!(presses.begin(Agent::Codex, Press::Move, Some("0.4.3".into()), t), Begin::Started);
    presses.facts_read();
    assert!(presses.told(Agent::Codex, t).is_some_and(|record| record.fresh));
}
