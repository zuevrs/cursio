//! What a Thread whose agent was let go of says to the agent when it is back (`asleep.rs`), once the person has pressed Stop and goes on, or a helper of the Thread reports: both wait in the queue for the
//! session to load, and both go to the agent when it is up, once. The Thread here has the options of a session (`omps_options`: a mode, a model and a flag), and the agent that is woken says them again
//! when it loads the session, as the agent keeps them; the Thread is then what it was, with nothing to wait for the person for, and nothing is drawn as waiting when the turn is over. What a Thread does
//! when the agent says nothing of its access at the load, or another one than it had, is `access_scope.rs`'s: the stand-in of `interactions_sweep.rs` answers a load with these options for that reason.

use super::asleep::{claude, comes_back};
use super::*;
use crate::testkit::small::log_of;

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
}

fn ends_turn(talk: &mut Talk) {
    let id = last_prompt(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

/// A Thread of Claude Code in the session `s1` that has the options of a session and has had one turn: its agent is let go of, and the Thread waits for the next message.
fn thread_that_sleeps() -> Talk {
    let mut talk = Talk::new(claude());
    up_with(&mut talk, comes_back());
    let mut session = omps_options();
    session["sessionId"] = json!("s1");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session}));
    say(&mut talk, "hi");
    talk.update(said("hello"));
    ends_turn(&mut talk);
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1, "the agent is let go of");
    talk
}

/// The agent that was begun again says who it is, and loads the session that it was asked for with the options that it keeps.
fn loads_with_its_options(talk: &mut Talk) {
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(talk), "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": comes_back(),
        "authMethods": [],
    }}));
    let load = talk.sent.last().expect("something was asked").clone();
    assert_eq!((load["method"].as_str(), load["params"]["sessionId"].as_str()), (Some("session/load"), Some("s1")), "{load}");
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": omps_options()}));
}

/// A helper of the Thread says that it is done: what it reports is told to the Thread as a message of its own.
fn helper_done() -> chat::Input {
    chat::Input::SubagentWake(crate::wire::SubagentWake {
        background: 0,
        parent_pane: 1,
        child_pane: 5,
        child_name: Some("helper-5".into()),
        state: AgentState::Done,
        message: Some("answer 5".into()),
        ask: None,
        report: Some("[cursio] pane 5 (helper-5) finished in 3s. Its last answer: \"answer 5\"".into()),
        waited: false,
    })
}

/// How many prompts went to the agent with the report of the helper in them.
fn reports_told(talk: &Talk) -> usize {
    talk.sent.iter().filter(|value| value["method"] == "session/prompt" && value.to_string().contains("pane 5")).count()
}

/// A while goes by with the Thread up and at rest.
fn time_passes(talk: &mut Talk) {
    talk.later(std::time::Duration::from_secs(61));
    talk.ev(Ev::Tick);
}

/// How many messages the window of what it was told draws as waiting.
fn waiting_rows(told: Vec<chat::Event>) -> usize {
    log_of(told).items.iter().filter(|item| matches!(item, chat::Item::User { queued: true, .. })).count()
}

#[test]
fn a_message_sent_after_a_stop_to_a_thread_that_sleeps_goes_to_the_agent_once_when_it_is_back() {
    let mut talk = thread_that_sleeps();
    let mut told = talk.heard();
    talk.says(chat::Input::Cancel);
    assert!(talk.wakes.is_empty(), "a Stop of a Thread that sleeps has nothing to stop, and wakes nothing");
    say(&mut talk, "after the stop");
    assert_eq!(talk.wakes, ["s1"], "the message brings the agent back for the session it had");
    assert_eq!(prompts_sent(&talk), ["hi"], "nothing goes while the agent is not up");
    loads_with_its_options(&mut talk);
    assert_eq!(prompts_sent(&talk), ["hi", "after the stop"], "what waited goes to the agent when it is up");
    ends_turn(&mut talk);
    time_passes(&mut talk);
    assert_eq!(prompts_sent(&talk), ["hi", "after the stop"], "and it goes once");
    told.extend(talk.heard());
    assert_eq!(waiting_rows(told), 0, "no message is drawn as waiting once the turn has gone");
}

#[test]
fn a_message_sent_after_a_stop_while_the_agent_wakes_goes_to_it_once_the_session_is_loaded() {
    let mut talk = thread_that_sleeps();
    let mut told = talk.heard();
    talk.says(chat::Input::Wake);
    assert_eq!(talk.wakes, ["s1"], "the chip brings the agent back for the session it had");
    talk.says(chat::Input::Cancel);
    say(&mut talk, "after the stop");
    assert_eq!(prompts_sent(&talk), ["hi"], "nothing goes while the agent is not up");
    loads_with_its_options(&mut talk);
    assert_eq!(prompts_sent(&talk), ["hi", "after the stop"], "what waited goes to the agent when it is up");
    ends_turn(&mut talk);
    time_passes(&mut talk);
    assert_eq!(prompts_sent(&talk), ["hi", "after the stop"], "and it goes once");
    told.extend(talk.heard());
    assert_eq!(waiting_rows(told), 0, "no message is drawn as waiting once the turn has gone");
}

#[test]
fn the_report_of_a_helper_that_comes_after_a_stop_to_a_thread_that_sleeps_is_told_to_the_agent_once_when_it_is_back() {
    let mut talk = thread_that_sleeps();
    let mut told = talk.heard();
    talk.says(chat::Input::Cancel);
    talk.says(helper_done());
    assert_eq!(talk.wakes, ["s1"], "what a helper reports brings the agent back for the session it had");
    assert_eq!(reports_told(&talk), 0, "nothing goes while the agent is not up");
    loads_with_its_options(&mut talk);
    assert_eq!(reports_told(&talk), 1, "the report goes to the agent when it is up");
    ends_turn(&mut talk);
    time_passes(&mut talk);
    assert_eq!(reports_told(&talk), 1, "and it goes once");
    told.extend(talk.heard());
    assert_eq!(waiting_rows(told), 0, "nothing is drawn as waiting once the turn has gone");
}

#[test]
fn the_report_of_a_helper_that_comes_while_the_agent_wakes_is_told_to_it_once_the_session_is_loaded() {
    let mut talk = thread_that_sleeps();
    talk.heard();
    talk.says(chat::Input::Wake);
    assert_eq!(talk.wakes, ["s1"], "the chip brings the agent back for the session it had");
    talk.says(chat::Input::Cancel);
    talk.says(helper_done());
    assert_eq!(talk.wakes, ["s1"], "a Thread that wakes is not woken twice");
    assert_eq!(reports_told(&talk), 0, "nothing goes while the agent is not up");
    loads_with_its_options(&mut talk);
    assert_eq!(reports_told(&talk), 1, "the report goes to the agent when it is up");
    ends_turn(&mut talk);
    time_passes(&mut talk);
    assert_eq!(reports_told(&talk), 1, "and it goes once");
}
