//! Cursio's own question tool for an agent that has none (`ask_user_question`, build88 h4): a call at the Thread's door is a card, as the questions of
//! other agents are, the answer goes back to the call and never to the agent as a line of its own, and a card that is taken away answers the call.
//! The whole way is walked: a real door, a client that speaks to it, and the engine, on one thread of the test that takes the events of the door.

use super::tools_door::{dsh, key_of, knock, servers_of, takes_an_address, url_of};
use super::*;
use std::sync::mpsc::{self, Receiver};
use std::thread::JoinHandle;

/// A Thread of dsh whose door is open and which is listened to: the engine is told what the door's calls send (`Ev::ToolAsk`).
pub(super) struct Thread {
    pub(super) talk: Talk,
    pub(super) events: Receiver<Ev>,
    pub(super) url: String,
    pub(super) key: String,
}

pub(super) fn thread_with(options: Options) -> Thread {
    let (tx, events) = mpsc::channel();
    let mut talk = Talk::new(options);
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, takes_an_address());
    let server = servers_of(&talk).remove(0);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    Thread { talk, events, url: url_of(&server), key: key_of(&server) }
}

pub(super) fn thread() -> Thread {
    thread_with(dsh())
}

impl Thread {
    /// Begins a turn, as the person's message does: the agent is at work, and what it calls is called in a turn.
    pub(super) fn at_work(&mut self) {
        self.talk.says(chat::Input::Say { text: "ask me something".into(), files: Vec::new() });
        assert_eq!(self.talk.sent_methods().last().map(String::as_str), Some("session/prompt"));
        self.talk.heard();
    }

    /// A call of the tool, made on a thread of its own as the agent's client makes it, which waits for the answer.
    pub(super) fn calls(&self, arguments: Value) -> JoinHandle<(u16, String)> {
        let (url, key) = (self.url.clone(), self.key.clone());
        let message = json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": {"name": "ask_user_question", "arguments": arguments}});
        std::thread::spawn(move || knock(&url, Some(&key), &message))
    }

    /// Gives the engine what the door sent it, and says what the window was told.
    pub(super) fn takes(&mut self) -> Vec<chat::Event> {
        let first = self.events.recv_timeout(crate::testkit::slack_for(Duration::from_secs(10))).expect("the door sent the engine something");
        self.talk.ev(first);
        while let Ok(more) = self.events.try_recv() {
            self.talk.ev(more);
        }
        self.talk.heard()
    }

    /// What the call was answered with: the text of its result, as JSON, and whether it was an error.
    pub(super) fn result_of(call: JoinHandle<(u16, String)>) -> (bool, Value) {
        let (status, body) = call.join().expect("the call ends");
        assert_eq!(status, 200, "{body}");
        let said: Value = serde_json::from_str(&body).expect("JSON");
        let text = said["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string();
        let value = serde_json::from_str(&text).unwrap_or(Value::String(text));
        (said["result"]["isError"].as_bool().unwrap_or(true), value)
    }
}

pub(super) fn the_ask(told: &[chat::Event]) -> (u64, chat::Shape, Vec<String>) {
    told.iter()
        .find_map(|event| match event {
            chat::Event::Ask { id, what: chat::AskKind::Question, shape, offers, .. } => Some((*id, shape.clone(), offers.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no question was asked: {told:?}"))
}

pub(super) fn colour() -> Value {
    json!({"questions": [{
        "id": "colour", "header": "Colour", "question": "Which colour should the button be?",
        "options": [{"label": "Green", "description": "the calm one"}, {"label": "Red", "description": "the loud one"}]
    }]})
}

#[test]
fn a_call_of_the_tool_is_the_card_that_other_agents_questions_are_and_its_answer_goes_to_the_call() {
    let mut thread = thread();
    thread.at_work();
    let sent_before = thread.talk.sent.len();
    let call = thread.calls(colour());
    let told = thread.takes();
    let (ask, shape, offers) = the_ask(&told);
    // Whose question it is, in the card's head, then the agent's own header; the rows are the agent's labels, each with what it means.
    assert_eq!(shape.head.as_deref(), Some("dsh asks \u{b7} Colour"));
    assert_eq!(offers, ["Green: the calm one", "Red: the loud one"]);
    assert!(!shape.multi && shape.step.is_none() && shape.free.is_some(), "{shape:?}");
    let title = told.iter().find_map(|event| match event {
        chat::Event::Ask { title, .. } => Some(title.clone()),
        _ => None,
    });
    assert_eq!(title.as_deref(), Some("Which colour should the button be?"));
    // The agent is shown as waiting for the person, as it is for any question.
    assert!(thread.talk.told.iter().any(|told| told.message.as_deref().is_some_and(|message| message.starts_with("Question: "))), "{:?}", thread.talk.told);
    thread.talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let (failed, said) = Thread::result_of(call);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "colour", "selected": ["Red"]}]}));
    // Nothing of it went to the agent as a line of its own: the call was the tool's, and the answer is the tool's result.
    let sent = &thread.talk.sent[sent_before..];
    assert!(sent.iter().all(|line| !line.to_string().contains("cursio-ask")), "{sent:?}");
    assert!(thread.talk.chat.iter().any(|event| matches!(event, chat::Event::Answered { id, label: Some(label), ok: true } if *id == ask && label.contains("Red"))));
}

#[test]
fn a_set_of_questions_is_paged_and_answered_as_one_set_with_the_persons_own_words() {
    let mut thread = thread();
    thread.at_work();
    let call = thread.calls(json!({"questions": [
        {"id": "extras", "question": "Which extras?", "multiSelect": true, "options": [{"label": "A"}, {"label": "B"}, {"label": "C"}]},
        {"id": "ship", "question": "Ship it?", "options": [{"label": "Yes"}, {"label": "No"}]},
    ]}));
    let told = thread.takes();
    let (ask, shape, _) = the_ask(&told);
    assert!(shape.multi);
    assert_eq!(shape.step, Some((0, 2)));
    thread.talk.says(chat::Input::Pick { ask, chosen: vec![0, 2], text: Some("and D".into()) });
    let told = thread.talk.heard();
    let (again, shape, _) = the_ask(&told);
    assert_eq!((again, shape.step), (ask, Some((1, 2))), "the second question is the same ask, told again");
    thread.talk.says(chat::Input::Pick { ask, chosen: vec![], text: Some("not before Monday".into()) });
    let (failed, said) = Thread::result_of(call);
    assert!(!failed, "{said}");
    assert_eq!(
        said,
        json!({"answers": [
            {"id": "extras", "selected": ["A", "C"], "custom": "and D"},
            {"id": "ship", "selected": [], "custom": "not before Monday"},
        ]})
    );
}

#[test]
fn a_person_who_goes_by_the_question_gives_a_result_that_says_skipped_and_not_an_error() {
    let mut thread = thread();
    thread.at_work();
    let call = thread.calls(colour());
    let (ask, ..) = the_ask(&thread.takes());
    thread.talk.says(chat::Input::Answer { ask, choice: None });
    let (failed, said) = Thread::result_of(call);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [], "skipped": true}));
}

#[test]
fn stopping_the_turn_takes_the_card_away_and_the_call_returns_cancelled() {
    let mut thread = thread();
    thread.at_work();
    let call = thread.calls(colour());
    let (ask, ..) = the_ask(&thread.takes());
    thread.talk.says(chat::Input::Cancel);
    let told = thread.talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id, label: None, ok: false } if *id == ask)), "{told:?}");
    let (failed, said) = Thread::result_of(call);
    assert!(failed, "{said}");
    assert_eq!(said, Value::String("ask_user_question: cancelled (the turn was stopped before the person answered)".into()));
    // The stop is the agent's to be told once, as ever: the question that was never its request is not answered to it.
    let sent: Vec<String> = thread.talk.sent.iter().map(|line| line.to_string()).collect();
    assert!(sent.iter().all(|line| !line.contains("cursio-ask")), "{sent:?}");
}

#[test]
fn a_stop_tells_the_agent_to_stop_before_the_call_of_a_question_is_ended() {
    let mut thread = thread();
    thread.at_work();
    let call = thread.calls(colour());
    the_ask(&thread.takes());
    // The program applies what the engine returns one item after the other; here the Stop is worked out and nothing of it is applied yet. The call must not
    // have been ended by now: an agent that reads the end of its call before `session/cancel` can end its turn as one that went well, and the Stop is told as `fine`.
    let input = serde_json::to_string(&chat::Input::Cancel).expect("JSON");
    thread.talk.now += Duration::from_millis(50);
    let outs = thread.talk.engine.on(Ev::Key(Key::Chat(input)), thread.talk.now);
    assert!(outs.iter().any(|out| matches!(out, Out::Agent(line) if line.contains("session/cancel"))), "the Stop tells the agent: {outs:?}");
    let patience = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_millis(400));
    while !call.is_finished() && std::time::Instant::now() < patience {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!call.is_finished(), "the call was ended while the Stop was still being worked out, before the agent was told to stop");
    thread.talk.absorb(outs);
    let (failed, said) = Thread::result_of(call);
    assert!(failed, "{said}");
    assert_eq!(said, Value::String("ask_user_question: cancelled (the turn was stopped before the person answered)".into()));
}

#[test]
fn a_call_that_the_client_takes_back_takes_its_card_away_too() {
    let mut thread = thread();
    thread.at_work();
    let address = thread.url.strip_prefix("http://").and_then(|rest| rest.split('/').next()).unwrap().to_string();
    let message = json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": {"name": "ask_user_question", "arguments": colour()}}).to_string();
    let mut stream = std::net::TcpStream::connect(&address).unwrap();
    let head = format!(
        "POST /mcp HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{message}",
        thread.key,
        message.len()
    );
    std::io::Write::write_all(&mut stream, head.as_bytes()).unwrap();
    let (ask, ..) = the_ask(&thread.takes());
    // The client's own time ran out: it hangs up. The card is no longer asked, and the person is told that the agent stopped waiting.
    drop(stream);
    let mut told = Vec::new();
    let began = std::time::Instant::now();
    while began.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)) && !told.iter().any(|event| matches!(event, chat::Event::Answered { .. })) {
        if let Ok(event) = thread.events.recv_timeout(Duration::from_millis(100)) {
            thread.talk.ev(event);
        }
        told.extend(thread.talk.heard());
    }
    assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id, label: None, ok: false } if *id == ask)), "{told:?}");
    assert!(thread.talk.plain().contains("the agent stopped waiting"), "{}", thread.talk.plain());
    // Nothing is left asked: a later key of the person answers nothing.
    thread.talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert!(thread.talk.heard().iter().all(|event| !matches!(event, chat::Event::Answered { .. })));
}

#[test]
fn where_nobody_is_to_answer_the_call_gets_an_error_in_words_and_no_card_is_made() {
    let mut thread = thread_with(Options { interactive: false, ..dsh() });
    thread.at_work();
    let call = thread.calls(colour());
    let told = thread.takes();
    assert!(told.iter().all(|event| !matches!(event, chat::Event::Ask { .. })), "{told:?}");
    let (failed, said) = Thread::result_of(call);
    assert!(failed, "{said}");
    let words = said.as_str().unwrap_or_default().to_string();
    assert!(words.starts_with("ask_user_question: nobody is here to answer"), "{words}");
    assert!(!words.contains("selected"), "an empty answer is never given for no answer: {words}");
}

#[test]
fn a_call_that_comes_while_the_turn_is_being_stopped_is_cancelled_and_asks_nobody() {
    let mut thread = thread();
    thread.at_work();
    thread.talk.says(chat::Input::Cancel);
    thread.talk.heard();
    let call = thread.calls(colour());
    let told = thread.takes();
    assert!(told.iter().all(|event| !matches!(event, chat::Event::Ask { .. })), "{told:?}");
    let (failed, said) = Thread::result_of(call);
    assert!(failed, "{said}");
    assert!(said.as_str().unwrap_or_default().contains("cancelled"), "{said}");
}

#[test]
fn a_call_that_is_not_well_formed_never_reaches_the_person() {
    let mut thread = thread();
    thread.at_work();
    let (failed, said) = Thread::result_of(thread.calls(json!({"questions": [{"id": "a", "question": "?", "options": []}]})));
    assert!(failed, "{said}");
    assert!(said.as_str().unwrap_or_default().contains("no options to choose from"), "{said}");
    assert!(thread.events.try_recv().is_err(), "the engine was told of a question that is not one");
}

#[test]
fn the_tool_is_listed_by_the_door_of_a_card_that_lacks_one_and_by_the_door_of_no_other_agent() {
    // dsh: the door lists it, after the tools of the level.
    let thread = thread();
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let (_, body) = knock(&thread.url, Some(&thread.key), &list);
    let said: Value = serde_json::from_str(&body).expect("JSON");
    let names: Vec<&str> = said["result"]["tools"].as_array().unwrap().iter().filter_map(|tool| tool["name"].as_str()).collect();
    // MENDED to the new fact (b2752): the question tool was the last; the tool that asks for a secret (`request_secret`) comes after it.
    assert_eq!(names[names.len() - 2..], ["ask_user_question", "request_secret"], "{names:?}");
    // An agent with no card that was moved to the door by what it said is asked once more that way, and has no question tool of the card's
    // to lack: the tool is not given to an agent that nobody knows has none.
    let (tx, _events) = mpsc::channel();
    let mut talk = Talk::new(Options { name: None, ..dsh() });
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, takes_an_address());
    talk.hears(refuses_servers(2));
    let again = talk.sent.last().unwrap()["params"]["mcpServers"][0].clone();
    let (url, key) = (url_of(&again), key_of(&again));
    let (_, body) = knock(&url, Some(&key), &list);
    let said: Value = serde_json::from_str(&body).expect("JSON");
    let names: Vec<&str> = said["result"]["tools"].as_array().unwrap().iter().filter_map(|tool| tool["name"].as_str()).collect();
    assert!(!names.contains(&"ask_user_question"), "{names:?}");
    // The tool that asks for a secret is the same door's, so that agent is not given it either.
    assert!(!names.contains(&"request_secret"), "{names:?}");
    assert!(names.contains(&"pane_list"), "{names:?}");
}
