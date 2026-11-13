//! Three corners of a Thread that no test held: a Stop that comes as a turn begins, a steer that cuts a reply that is still being written, and
//! the answers typed for a set of questions that a Stop cancels. Each is met as a person meets it: the Thread is brought to the corner, the
//! event happens, and what the agent was sent, what the window was told (put in a `ChatLog` as the window puts it) and what the Thread does
//! next are read. No agent runs: `Talk` speaks for it, as `steer_claude.rs` has it for Claude Code.

use super::steer_claude::{cancels, log_of, steers, users_in};
use super::*;

/// A Claude Code Thread whose session is open and that has said nothing yet. Its adapter says in `initialize` that it takes a message into a
/// turn that is at work. `prompt` is what the Thread says first, the moment the session is open.
fn claude(prompt: Option<&str>) -> Talk {
    let command = vec!["npx".to_string(), "-y".to_string(), "@agentclientprotocol/claude-agent-acp".to_string()];
    let mut talk = Talk::new(Options { command, prompt: prompt.map(str::to_string), ..chatty() });
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentCapabilities": {"loadSession": true, "promptCapabilities": {"image": true, "embeddedContext": true}},
        "agentInfo": {"name": "@agentclientprotocol/claude-agent-acp", "title": "Claude Agent", "version": "0.99.0"},
        "authMethods": [],
        "_meta": {"steering": {"supported": true}},
    }}));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: vec![] });
}

/// The id of the prompt that went last: the agent ends its turn by answering it.
fn last_prompt(talk: &Talk) -> u64 {
    talk.sent.iter().rev().find(|line| line["method"] == "session/prompt").and_then(|line| line["id"].as_u64()).expect("a prompt went")
}

/// The agent answers the prompt that went last, the way a turn ends (`end_turn`) or the way a stopped turn does (`cancelled`).
fn the_turn_ends(talk: &mut Talk, reason: &str) {
    let id = last_prompt(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": reason}}));
}

/// The lines of the log that end a turn, as `ChatLog::describe` words them.
fn footers(log: &chat::ChatLog) -> Vec<String> {
    log.describe().into_iter().filter(|line| line.starts_with("footer")).collect()
}

/// Where the first line of the agent that is `method` stands among what was sent.
fn place_of(talk: &Talk, method: &str) -> Option<usize> {
    talk.sent_methods().iter().position(|sent| sent == method)
}

/// The Thread goes on from where a Stop left it: the next message begins a turn of its own, which the Stop before it does not touch, and that
/// turn ends well. `went` is every prompt that went to the agent so far.
fn goes_on(talk: &mut Talk, log: &mut chat::ChatLog, went: &[&str]) {
    let stops = cancels(talk);
    say(talk, "after");
    let mut want = went.to_vec();
    want.push("after");
    assert_eq!(prompts_sent(talk), want, "the next message goes once, as a turn of its own");
    assert_eq!(cancels(talk), stops, "the Stop of the turn before is not the Stop of this one");
    the_turn_ends(talk, "end_turn");
    log_of(talk.heard(), log);
    assert!(footers(log).last().is_some_and(|line| line.starts_with("footer fine")), "{:?}", log.describe());
    assert!(log.working.is_none(), "nothing is shown at work once the turn is over");
    assert_eq!(talk.told.iter().rev().find_map(|told| told.state), Some(AgentState::Done));
    assert!(talk.engine.waiting().is_empty());
    assert_eq!(talk.exit, None);
}

// ---- a Stop that comes as a turn begins

#[test]
fn a_stop_in_the_same_breath_as_the_message_that_begins_a_turn_is_asked_after_the_prompt_once_and_the_thread_goes_on() {
    let mut talk = claude(None);
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    say(&mut talk, "first");
    // The agent has not said a word of the turn when the Stop comes.
    talk.says(chat::Input::Cancel);
    let (prompt, cancel) = (place_of(&talk, "session/prompt"), place_of(&talk, "session/cancel"));
    assert!(prompt.is_some() && cancel.is_some() && prompt < cancel, "the prompt is sent, and the agent is asked to stop after it: {:?}", talk.sent_methods());
    assert_eq!(cancels(&talk), 1);
    assert_eq!(prompts_sent(&talk), ["first"]);
    log_of(talk.heard(), &mut log);
    assert!(log.working.is_some(), "the turn is not over until the agent ends it: the Thread says it is stopping");
    assert!(footers(&log).is_empty(), "{:?}", log.describe());

    the_turn_ends(&mut talk, "cancelled");
    log_of(talk.heard(), &mut log);
    let ends = footers(&log);
    assert_eq!(ends.len(), 1, "the turn ends once: {:?}", log.describe());
    assert!(ends[0].starts_with("footer stopped: cancelled"), "{ends:?}");
    assert!(log.working.is_none());
    assert_eq!(users_in(&log, false), ["first"]);
    assert_eq!(talk.told.iter().rev().find_map(|told| told.state), Some(AgentState::Done));
    assert_eq!(cancels(&talk), 1, "the end of a stopped turn asks nothing more of the agent");
    goes_on(&mut talk, &mut log, &["first"]);
}

#[test]
fn a_stop_as_the_first_message_goes_out_when_the_session_opens_is_asked_after_it_once_and_the_thread_goes_on() {
    // The Thread says its first message by itself the moment the session is open, and the Stop is the next thing it hears.
    let mut talk = claude(Some("first"));
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    assert_eq!(prompts_sent(&talk), ["first"]);
    talk.says(chat::Input::Cancel);
    let (prompt, cancel) = (place_of(&talk, "session/prompt"), place_of(&talk, "session/cancel"));
    assert!(prompt.is_some() && cancel.is_some() && prompt < cancel, "{:?}", talk.sent_methods());
    assert_eq!(cancels(&talk), 1);
    the_turn_ends(&mut talk, "cancelled");
    log_of(talk.heard(), &mut log);
    let ends = footers(&log);
    assert_eq!(ends.len(), 1, "{:?}", log.describe());
    assert!(ends[0].starts_with("footer stopped: cancelled"), "{ends:?}");
    assert!(log.working.is_none());
    assert_eq!(prompts_sent(&talk), ["first"], "what was said is not said again");
    goes_on(&mut talk, &mut log, &["first"]);
}

#[test]
fn a_stop_as_a_waiting_message_becomes_the_turn_stops_that_turn_and_gives_back_the_ones_behind_it() {
    let mut talk = claude(Some("first"));
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    say(&mut talk, "second");
    say(&mut talk, "third");
    assert_eq!(talk.engine.waiting(), ["second", "third"]);
    // The first turn ends by itself, and the message that waited begins at once: the Stop comes as that turn begins.
    the_turn_ends(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["first", "second"]);
    talk.heard();
    talk.says(chat::Input::Cancel);
    assert_eq!(cancels(&talk), 1, "the turn that has just begun is the one that is stopped");
    let told = talk.heard();
    let given_back: Vec<&Vec<String>> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::QueueDropped { texts, .. } => Some(texts),
            _ => None,
        })
        .collect();
    assert_eq!(given_back, [&vec!["third".to_string()]], "what waited behind it goes back to the person: {told:?}");
    assert!(talk.engine.waiting().is_empty());
    log_of(told, &mut log);
    assert!(users_in(&log, true).is_empty(), "no message is left drawn as waiting: {:?}", log.describe());

    the_turn_ends(&mut talk, "cancelled");
    log_of(talk.heard(), &mut log);
    assert!(footers(&log).last().is_some_and(|line| line.starts_with("footer stopped: cancelled")), "{:?}", log.describe());
    assert!(log.working.is_none());
    assert_eq!(prompts_sent(&talk), ["first", "second"], "the message that was given back never goes");
    goes_on(&mut talk, &mut log, &["first", "second"]);
}

#[test]
fn a_stop_and_the_end_of_the_turn_that_cross_ask_once_and_send_nothing_that_waited() {
    let mut talk = claude(Some("first"));
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    say(&mut talk, "second");
    // The Stop is heard first, and the agent, which ended the turn before it read the Stop, ends it well.
    talk.says(chat::Input::Cancel);
    assert_eq!(cancels(&talk), 1);
    assert!(talk.engine.waiting().is_empty(), "what waited is given back at the Stop");
    talk.update(said("Nearly done."));
    the_turn_ends(&mut talk, "end_turn");
    log_of(talk.heard(), &mut log);
    let ends = footers(&log);
    assert_eq!(ends.len(), 1, "{:?}", log.describe());
    assert!(ends[0].starts_with("footer fine"), "the agent ended it well, and that is what is said: {ends:?}");
    assert!(log.working.is_none());
    assert_eq!(prompts_sent(&talk), ["first"], "the message that waited is not sent behind a turn that was stopped");
    assert_eq!(cancels(&talk), 1);
    assert!(users_in(&log, true).is_empty(), "{:?}", log.describe());
    goes_on(&mut talk, &mut log, &["first"]);
}

// ---- a steer that cuts a reply that is still being written

/// A piece of what the agent says, in a message that it names.
fn said_in(message: &str, words: &str) -> Value {
    json!({"sessionUpdate": "agent_message_chunk", "messageId": message, "content": {"type": "text", "text": words}})
}

/// A Claude Code Thread at work on `first`, with a reply that has begun and a message steered into the turn: the words of the reply so far, and
/// the request that took the message.
fn steered_in_the_middle_of_a_reply(first_half: &[Value]) -> (Talk, chat::ChatLog, Value) {
    let mut talk = claude(Some("first"));
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    for piece in first_half {
        talk.update(piece.clone());
    }
    say(&mut talk, "also check Cargo.toml");
    talk.says(chat::Input::SendNow { at: 0, text: "also check Cargo.toml".into() });
    let sent = steers(&talk);
    assert_eq!(sent.len(), 1, "{:?}", talk.sent_methods());
    assert_eq!(cancels(&talk), 0, "a steer does not stop the turn");
    log_of(talk.heard(), &mut log);
    (talk, log, sent[0].clone())
}

#[test]
fn a_steer_that_cuts_a_reply_leaves_the_words_said_so_far_and_the_rest_comes_in_a_row_after_the_message() {
    let (mut talk, mut log, steer) = steered_in_the_middle_of_a_reply(&[
        said_in("m1", "The first half of a long answer, "),
        said_in("m1", "and a little more of it"),
    ]);
    // The adapter takes the message, says it again as a message of the person's, and begins the reply to it.
    talk.hears(json!({"jsonrpc": "2.0", "id": steer["id"], "result": {"outcome": "injected"}}));
    talk.update(user_said("u2", "also check Cargo.toml"));
    talk.update(said_in("m2", "Cargo.toml has "));
    talk.update(said_in("m2", "two members"));
    log_of(talk.heard(), &mut log);
    assert_eq!(
        log.describe(),
        [
            "user: first",
            "said: The first half of a long answer, and a little more of it",
            "user: also check Cargo.toml",
            "said: Cargo.toml has two members",
            "working: -",
        ],
        "the words said before the message stay in their row, the message stands where it was taken in, the rest is a row after it, and the turn is still at work"
    );
    // The screen has the same order, and says the message once: the adapter's echo of it is not a second line.
    let screen = talk.plain();
    let at = |words: &str| screen.find(words).unwrap_or_else(|| panic!("{words:?} is on the screen: {screen:?}"));
    let (before, message, after) = (at("long answer"), at("also check Cargo.toml"), at("two members"));
    assert!(before < message && message < after, "{screen:?}");
    assert_eq!(screen.matches("also check Cargo.toml").count(), 1, "{screen:?}");
    assert!(screen[..message].ends_with("\n\u{203a} "), "the message stands on a line of its own, as the person's: {screen:?}");

    // The turn's one prompt is answered once, and that is the end: nothing is sent again, and the answer that is told is the one to the message.
    the_turn_ends(&mut talk, "end_turn");
    log_of(talk.heard(), &mut log);
    assert_eq!(prompts_sent(&talk), ["first"]);
    assert_eq!(cancels(&talk), 0);
    assert_eq!(users_in(&log, false), ["first", "also check Cargo.toml"]);
    assert!(users_in(&log, true).is_empty());
    assert!(footers(&log).last().is_some_and(|line| line.starts_with("footer fine")), "{:?}", log.describe());
    let told = talk.told.iter().rev().find(|told| told.state == Some(AgentState::Done)).expect("the end is told");
    assert_eq!(told.message.as_deref(), Some("Cargo.toml has two members"), "the answer of the turn is what was said to the message");
}

#[test]
fn a_steer_that_cuts_a_reply_of_an_agent_that_names_no_message_tells_the_end_of_the_turn_by_the_answer_to_the_message_alone() {
    // An agent that gives its pieces no message id has nothing but the order to tell the halves apart: the message that was taken in is the cut,
    // and what the rail keeps of the turn is the answer to that message, as it is for an agent that names its messages.
    let (mut talk, mut log, steer) = steered_in_the_middle_of_a_reply(&[said("The first half of a long answer, "), said("and a little more of it")]);
    talk.hears(json!({"jsonrpc": "2.0", "id": steer["id"], "result": {"outcome": "injected"}}));
    talk.update(said("Cargo.toml has "));
    talk.update(said("two members"));
    log_of(talk.heard(), &mut log);
    assert_eq!(
        log.describe(),
        [
            "user: first",
            "said: The first half of a long answer, and a little more of it",
            "user: also check Cargo.toml",
            "said: Cargo.toml has two members",
            "working: -",
        ]
    );
    the_turn_ends(&mut talk, "end_turn");
    log_of(talk.heard(), &mut log);
    let told = talk.told.iter().rev().find(|told| told.state == Some(AgentState::Done)).expect("the end is told");
    assert_eq!(told.message.as_deref(), Some("Cargo.toml has two members"), "the words that were cut are not the front of the answer to the message");
}

#[test]
fn a_steer_that_the_agent_refuses_after_the_reply_went_on_loses_no_word_of_it_and_the_message_goes_next_once() {
    let (mut talk, mut log, steer) = steered_in_the_middle_of_a_reply(&[said_in("m1", "The first half, ")]);
    // The reply goes on while the request waits for its answer, and then the agent refuses it.
    talk.update(said_in("m1", "and the rest of it."));
    talk.hears(json!({"jsonrpc": "2.0", "id": steer["id"], "error": {"code": -32603, "message": "Internal error: the session ended"}}));
    log_of(talk.heard(), &mut log);
    let rows: Vec<String> = log
        .items
        .iter()
        .filter_map(|item| match item {
            chat::Item::Said(words) => Some(words.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(rows.concat(), "The first half, and the rest of it.", "{:?}", log.describe());
    assert_eq!(users_in(&log, false), ["first"], "the message is not drawn as taken in: {:?}", log.describe());
    assert_eq!(users_in(&log, true), ["also check Cargo.toml"]);
    assert_eq!(talk.engine.waiting(), ["also check Cargo.toml"]);
    assert_eq!(cancels(&talk), 0);

    the_turn_ends(&mut talk, "end_turn");
    log_of(talk.heard(), &mut log);
    assert_eq!(prompts_sent(&talk), ["first", "also check Cargo.toml"], "the message begins the next turn, once");
    assert_eq!(users_in(&log, false), ["first", "also check Cargo.toml"]);
    assert!(users_in(&log, true).is_empty());
}

// ---- the answers typed for a set of questions that a Stop cancels

/// Files in a folder of this test's own: `(name, size)`, each made of that many bytes.
fn files_of(names: &[(&str, u64)]) -> Vec<String> {
    let dir = crate::testkit::scratch::fresh("thread-corners");
    names
        .iter()
        .map(|(name, size)| {
            let path = dir.join(name);
            let file = std::fs::File::create(&path).expect("a file");
            file.set_len(*size).expect("its size");
            path.to_string_lossy().into_owned()
        })
        .collect()
}

/// What the agent was answered to its request `rpc`.
fn the_answer(talk: &Talk, rpc: u64) -> Option<&Value> {
    talk.sent.iter().rev().find(|value| value["id"] == rpc && value.get("result").is_some())
}

/// The question that the window was last told of: its words and its shape.
fn told_question(told: &[chat::Event]) -> (String, chat::Shape) {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Ask { title, shape, .. } => Some((title.clone(), shape.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a question in {told:?}"))
}

#[test]
fn a_stop_that_cancels_a_set_of_questions_takes_what_was_typed_for_them_and_the_agent_hears_only_that_it_was_cancelled() {
    let (words_one, words_two) = ("because the cache is cold", "only the quick ones");
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    talk.hears(cursor_asks(81, two_questions()));
    let told = talk.heard();
    let (id, ..) = ask_of(&told);
    log_of(told, &mut log);

    // The first question is answered with a row and words of the person's own. The second is given a row, words and a file, and the person
    // goes back to the first: the set holds what was typed for both when the Stop comes, and nothing has gone to the agent.
    let files = files_of(&[("trace.log", 5)]);
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0], text: Some(words_one.into()) });
    talk.says(chat::Input::Attach { ask: id, files: files.clone() });
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![1], text: Some(words_two.into()) });
    let told = talk.heard();
    let (title, shape) = told_question(&told);
    assert_eq!((title.as_str(), shape.step, shape.typed.as_deref()), ("Which mode?", Some((0, 2)), Some(words_one)), "{told:?}");
    log_of(told, &mut log);
    assert!(log.asked().is_some());
    assert!(the_answer(&talk, 81).is_none(), "nothing goes to the agent before the last answer");

    // The Stop: the agent is asked to stop, and the request that it waits on is answered once, as cancelled, with nothing of what was typed.
    talk.says(chat::Input::Cancel);
    assert_eq!(cancels(&talk), 1);
    let replies: Vec<&Value> = talk.sent.iter().filter(|line| line["id"] == 81 && line.get("method").is_none()).collect();
    assert_eq!(replies.len(), 1, "the request is answered once: {:?}", talk.sent);
    assert_eq!(replies[0]["result"], json!({"outcome": {"outcome": "cancelled"}}));
    let wire = serde_json::to_string(&talk.sent).expect("JSON");
    for typed in [words_one, words_two, "trace.log"] {
        assert!(!wire.contains(typed), "{typed:?} was typed for a set that was cancelled, and the agent was sent it: {wire}");
    }
    // The window is told once that nobody answered, and asks nothing again; the card is gone from the log.
    let told = talk.heard();
    let answered = chat::Event::Answered { id, label: None, ok: false };
    assert_eq!(told.iter().filter(|event| **event == answered).count(), 1, "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{told:?}");
    log_of(told, &mut log);
    assert!(log.asked().is_none(), "{:?}", log.describe());
    assert!(talk.asks_is_empty());

    // A press that was on its way when the Stop came is for a set that is not there: nothing goes to the agent, and nothing is told.
    let sent = talk.sent.len();
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0], text: Some(words_one.into()) });
    talk.says(chat::Input::Reply { ask: id, text: words_two.into() });
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![1], text: Some(words_two.into()) });
    talk.says(chat::Input::Attach { ask: id, files: files.clone() });
    talk.says(chat::Input::Answer { ask: id, choice: Some(0) });
    assert_eq!(talk.sent.len(), sent, "nothing more goes to the agent for a set that was cancelled");
    assert!(talk.heard().is_empty());

    // A window that comes later is told the set and that it was not answered: no card is up for it either.
    talk.says(chat::Input::Resend);
    let mut later = chat::ChatLog::default();
    log_of(talk.heard(), &mut later);
    assert!(later.asked().is_none(), "{:?}", later.describe());

    // The turn ends, the Thread goes on, and the agent asks the same questions again: it is a new set, which comes as it is, with nothing of
    // the words, the rows or the file that were kept for the one that was cancelled.
    the_turn_ends(&mut talk, "cancelled");
    talk.heard();
    say(&mut talk, "again");
    talk.heard();
    talk.hears(cursor_asks(82, two_questions()));
    let told = talk.heard();
    let (next, ..) = ask_of(&told);
    assert_ne!(next, id);
    let (title, shape) = told_question(&told);
    assert_eq!((title.as_str(), shape.picked.is_empty(), shape.typed.is_none(), shape.files.is_empty()), ("Which mode?", true, true, true), "{shape:?}");
    talk.says(chat::Input::Step { ask: next, to: 1, chosen: vec![0], text: None });
    let (title, shape) = told_question(&talk.heard());
    assert_eq!((title.as_str(), shape.picked.is_empty(), shape.typed.is_none(), shape.files.is_empty()), ("Run the tests?", true, true, true), "{shape:?}");
    talk.says(chat::Input::Pick { ask: next, chosen: vec![1], text: None });
    assert_eq!(
        the_answer(&talk, 82).expect("the new set was answered")["result"]["outcome"]["answers"],
        json!([
            {"questionId": "mode", "selectedOptionIds": ["agent"]},
            {"questionId": "tests", "selectedOptionIds": ["no"]},
        ]),
        "the answer has the rows that were picked now, and no words or file of the set that was cancelled"
    );
    assert!(talk.asks_is_empty());
}
