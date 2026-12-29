//! A Stop asks the agent to stop BEFORE it answers what the agent was waiting for (b1794). The protocol has the client send `session/cancel` and then answer the
//! requests that are still open with `cancelled`. An agent that ends its turn on the answer, as one does that reads a refusal and has nothing more to do, has not
//! heard that the turn was stopped when the answer comes first, and its `end_turn` was worded `fine` for a turn that the person stopped. No agent runs: the test
//! reads what the engine sent in the order it sent it, as the agent reads its input, and ends the turn the way that agent does.

use super::steer_claude::log_of;
use super::*;

/// The lines of the log that end a turn, as `ChatLog::describe` words them.
fn footers(log: &chat::ChatLog) -> Vec<String> {
    log.describe().into_iter().filter(|line| line.starts_with("footer")).collect()
}

/// What the agent was sent from `from` on, by method, where an answer has none.
fn methods_since(talk: &Talk, from: usize) -> Vec<String> {
    talk.sent[from..].iter().map(|line| line["method"].as_str().unwrap_or("(answer)").to_string()).collect()
}

/// An agent that ends its turn the moment the answer to its open request reaches it. It reads the lines from `from` on in order: a turn that ends before it has
/// read the word that stops it ends `end_turn`, and one that ends after it ends `cancelled`, as the protocol has an agent that was asked to stop end it.
fn ends_its_turn_on_the_answer(talk: &mut Talk, from: usize, request: u64) {
    let mut heard_stop = false;
    let mut ended = None;
    for line in talk.sent[from..].iter() {
        if line["method"] == "session/cancel" {
            heard_stop = true;
        } else if line["id"] == request && line.get("result").is_some() {
            ended = Some(if heard_stop { "cancelled" } else { "end_turn" });
            break;
        }
    }
    let reason = ended.expect("the request was answered");
    let prompt = talk.sent.iter().rev().find(|line| line["method"] == "session/prompt").and_then(|line| line["id"].as_u64()).expect("a prompt went");
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": reason}}));
}

#[test]
fn a_stop_asks_the_agent_to_stop_before_it_answers_what_the_agent_waits_for_so_that_an_agent_that_ends_its_turn_on_the_answer_ends_it_stopped() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.update(call("t1", "Long", "execute", "in_progress"));
    talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    let from = talk.sent.len();
    talk.says(chat::Input::Cancel);
    // The word that stops the turn is the first the agent reads of the Stop, and the answer to its request, `cancelled`, comes after it.
    assert_eq!(methods_since(&talk, from), ["session/cancel", "(answer)"], "{:?}", talk.sent_methods());
    let answer = talk.sent.iter().find(|line| line["id"] == 42 && line.get("result").is_some()).expect("the request was answered");
    assert_eq!(answer["result"]["outcome"]["outcome"], "cancelled");
    log_of(talk.heard(), &mut log);
    assert!(footers(&log).is_empty(), "the turn is not over until the agent ends it: {:?}", log.describe());

    // An agent that ends its turn the moment it reads the answer: it has read the stop before it, so its turn is a stopped one.
    ends_its_turn_on_the_answer(&mut talk, from, 42);
    log_of(talk.heard(), &mut log);
    let ends = footers(&log);
    assert_eq!(ends.len(), 1, "the turn ends once: {:?}", log.describe());
    assert!(ends[0].starts_with("footer stopped: cancelled"), "a turn that the person stopped is not worded fine: {ends:?}");
}
