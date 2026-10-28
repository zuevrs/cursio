//! The question tool at the hold of the door (build90 q1): the words of the call that waited for the hold and the person has not answered, the key
//! by which a second call is the first asked again, what the server gives its asker, and that `cursio mcp` over stdio, which has no hold and no one to
//! ask, is as it was.

use super::ask::{self, Asker, Opt, Question, Said};
use super::*;

/// An asker that is shown the hold it is given and gives what it was told to.
#[derive(Debug)]
struct Holds {
    seen: Mutex<Vec<Option<Duration>>>,
    gives: Result<Said, String>,
}

impl Holds {
    fn giving(gives: Result<Said, String>) -> Arc<Holds> {
        Arc::new(Holds { seen: Mutex::new(Vec::new()), gives })
    }
}

impl Asker for Holds {
    fn ask(&self, _: &[Question], _: &Cancel, hold: Option<Duration>) -> Result<Said, String> {
        self.seen.lock().unwrap().push(hold);
        self.gives.clone()
    }
}

fn colour() -> Value {
    json!({"questions": [{"id": "colour", "header": "Colour", "question": "Which colour?", "options": [{"label": "Green", "description": "calm"}, {"label": "Red"}]}]})
}

fn call(server: &Server, name: &str, arguments: Value) -> Value {
    server
        .answer(&json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": name, "arguments": arguments}}), &Cancel::default())
        .expect("an answer")
}

fn text(answer: &Value) -> String {
    answer["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

#[test]
fn the_words_of_a_call_that_waited_for_the_hold_are_these_and_ask_the_agent_to_call_again_with_the_same_arguments() {
    // The exact words (the task's): a tool result that says nothing was answered, that the agent is to call again, and not to ask anything else.
    assert_eq!(
        ask::PENDING,
        "{\"answers\":[],\"pending\":true,\"call_again\":true,\"note\":\"The person has not answered yet. Call ask_user_question again with the same arguments to go on waiting; do not ask anything else meanwhile.\"}"
    );
    let said: Value = serde_json::from_str(ask::PENDING).expect("JSON");
    assert_eq!(said["answers"], json!([]));
    assert_eq!((said["pending"].clone(), said["call_again"].clone()), (json!(true), json!(true)));
    assert!(said.get("skipped").is_none(), "a person who has not answered has not gone by the question: {said}");
}

#[test]
fn a_pending_call_is_a_result_and_not_an_error() {
    let server = Server::new(&Options::default(), Box::new(NoRunner)).with_asker(Some(Holds::giving(Ok(Said::Pending))));
    let answer = call(&server, "ask_user_question", colour());
    assert_eq!(answer["result"]["isError"], false, "{answer}");
    assert_eq!(text(&answer), ask::PENDING);
}

#[test]
fn the_server_gives_its_asker_the_hold_it_was_given_and_a_server_without_one_gives_none() {
    let with = Holds::giving(Ok(Said::Skipped));
    let held = Server::new(&Options::default(), Box::new(NoRunner)).with_asker(Some(with.clone())).with_hold(Some(Duration::from_secs(7)));
    call(&held, "ask_user_question", colour());
    let without = Holds::giving(Ok(Said::Skipped));
    let stdio = Server::new(&Options::default(), Box::new(NoRunner)).with_asker(Some(without.clone()));
    call(&stdio, "ask_user_question", colour());
    assert_eq!(*with.seen.lock().unwrap(), [Some(Duration::from_secs(7))]);
    assert_eq!(*without.seen.lock().unwrap(), [None], "a call that is not at a door waits for as long as the turn runs, as it always did");
}

fn question(id: &str, words: &str, labels: &[&str], multi: bool) -> Question {
    Question {
        id: id.into(),
        header: "head".into(),
        question: words.into(),
        options: labels.iter().map(|label| Opt { label: label.to_string(), about: "about".into() }).collect(),
        multi,
    }
}

#[test]
fn two_calls_are_one_question_when_their_ids_words_labels_and_choice_are_the_same_and_the_header_and_the_notes_may_differ() {
    let first = [question("colour", "Which colour?", &["Green", "Red"], false)];
    let mut again = first.clone();
    // A model that words the header and the notes a little otherwise the second time means the same question.
    again[0].header = "Colour".into();
    again[0].options[0].about = "the calm one".into();
    again[0].options[1].about = String::new();
    assert_eq!(ask::held_key(&first), ask::held_key(&again));
    // Anything that the person reads or chooses by makes another question.
    for other in [
        [question("shade", "Which colour?", &["Green", "Red"], false)],
        [question("colour", "Which colour, please?", &["Green", "Red"], false)],
        [question("colour", "Which colour?", &["Green", "Blue"], false)],
        [question("colour", "Which colour?", &["Red", "Green"], false)],
        [question("colour", "Which colour?", &["Green", "Red", "Blue"], false)],
        [question("colour", "Which colour?", &["Green", "Red"], true)],
    ] {
        assert_ne!(ask::held_key(&first), ask::held_key(&other), "{other:?}");
    }
    // A set of questions is one key, in the order that they were put.
    let (a, b) = (question("a", "A?", &["x"], false), question("b", "B?", &["y"], false));
    assert_ne!(ask::held_key(&[a.clone(), b.clone()]), ask::held_key(&[b, a]));
}

#[test]
fn the_key_is_made_of_the_questions_as_the_tool_read_them() {
    // What a stray control sign or a space at an end would change is cleaned before the key is made (`questions_of`), so the same question
    // asked with and without it is one.
    let plain = ask::questions_of(&colour()).unwrap();
    let mut noisy = colour();
    noisy["questions"][0]["question"] = json!("  Which colour?\u{7}");
    noisy["questions"][0]["header"] = json!("Another head");
    assert_eq!(ask::held_key(&plain), ask::held_key(&ask::questions_of(&noisy).unwrap()));
}

/// A runner that is shown the limit of each command and ends it, as the real runner's stop does.
struct TimesOut {
    limits: Arc<Mutex<Vec<Duration>>>,
}

impl Runner for TimesOut {
    fn run(&self, call: &Call, _: &Cancel) -> Outcome {
        self.limits.lock().unwrap().push(call.limit);
        Outcome { code: -1, out: String::new(), err: String::new(), end: End::TimedOut }
    }
}

#[test]
fn cursio_mcp_over_stdio_has_no_hold_and_a_command_that_takes_too_long_is_the_error_it_always_was() {
    let limits = Arc::new(Mutex::new(Vec::new()));
    let stdio = Server::new(&Options::default(), Box::new(TimesOut { limits: limits.clone() })).in_pane(None);
    let answer = call(&stdio, "pane_wait", json!({"pane": "3", "timeout": 100}));
    assert_eq!(*limits.lock().unwrap(), [Duration::from_secs(115)], "the limit is the tool's own");
    assert_eq!(answer["result"]["isError"], true, "{answer}");
    assert_eq!(text(&answer), "it took more than 115 seconds, and was stopped");
    // No one to ask: the question tool is not a tool of this server, so there is nothing to hold.
    let listed = stdio.answer(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}), &Cancel::default()).unwrap();
    assert!(listed["result"]["tools"].as_array().unwrap().iter().all(|tool| tool["name"] != "ask_user_question"));
    // The same server given a hold stops the command there, and says it in a result.
    let held = Server::new(&Options::default(), Box::new(TimesOut { limits: limits.clone() })).in_pane(None).with_hold(Some(Duration::from_secs(50)));
    let answer = call(&held, "pane_wait", json!({"pane": "3", "timeout": 100}));
    assert_eq!(limits.lock().unwrap()[1], Duration::from_secs(50));
    assert_eq!(answer["result"]["isError"], false, "{answer}");
    assert!(text(&answer).starts_with("pane_wait is still running after 50 seconds"), "{}", text(&answer));
}
