//! A turn that a person interrupts, in Claude Code and in Codex: a tool permission or a question waits, a message with a file waits behind it, the person presses Stop, the agent
//! says the end of the stopped turn late, and the person sends what was given back. Each Thread is of the agent that its recording says, on the model and the effort that the
//! person picked before the turn. What is held: the agent is told to stop before its request is answered, a request is answered once and with nothing, a request that comes after
//! the Stop is answered the same way and put to nobody, the message that waited comes back to the field with its file and goes once when it is sent again, the late end of the
//! stopped turn ends no other turn, every line goes to the one session, the chips say what the person picked, and a Thread that is let go of and woken asks for the same model and
//! effort again. Stand-ins made of recorded answers; no real agent runs.

use super::super::ask_cells::{claude_asks, claude_question, codex_asks, codex_question};
use super::options::{full_list, listing, up, Agent, AGENTS};
use super::*;

/// What the agent asks while its turn waits for the person.
#[derive(Clone, Copy, Debug)]
enum Waits {
    Permission,
    Question,
}

impl Waits {
    /// What the agent is told when the request is given up: a permission is `cancelled`, a form is `cancel`.
    fn given_up(self) -> Value {
        match self {
            Waits::Permission => json!({"outcome": {"outcome": "cancelled"}}),
            Waits::Question => json!({"action": "cancel"}),
        }
    }
}

/// How each turn that the Thread was told about ended.
fn ended(told: &[chat::Event]) -> Vec<chat::How> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Done { how, .. } => Some(*how),
            _ => None,
        })
        .collect()
}

fn say(talk: &mut Talk, words: &str, files: &[&String]) {
    talk.says(chat::Input::Say { text: words.into(), files: files.iter().map(|file| file.to_string()).collect() });
}

fn options_of_question() -> Vec<(String, String)> {
    vec![("notes.txt".to_string(), String::new()), ("other.txt".to_string(), String::new())]
}

/// The request with which `agent` asks the person: the permission of Claude Code's recording (its three options, for both agents), or the form that the adapter of the agent makes of a
/// question.
fn asking(agent: &Agent, waits: Waits, id: u64) -> Value {
    match (waits, agent.name) {
        (Waits::Permission, _) => json!({"jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": {
            "sessionId": "s1",
            "toolCall": {"toolCallId": "c1", "title": "Edit notes.txt", "kind": "edit"},
            "options": [
                {"optionId": "allow-once", "name": "Yes", "kind": "allow_once"},
                {"optionId": "allow-with-updates", "name": "Yes, and do not ask again", "kind": "allow_always"},
                {"optionId": "reject", "name": "No", "kind": "reject_once"},
            ],
        }}),
        (Waits::Question, "Claude Code") => claude_asks(id, &[claude_question("Which file?", "File", options_of_question(), false)]),
        (Waits::Question, _) => codex_asks(id, &[codex_question("file", "File", "Which file?", false, options_of_question())]),
    }
}

/// What the program said back to the request `id`, each answer of it.
fn replies(talk: &Talk, id: u64) -> Vec<Value> {
    talk.sent.iter().filter(|line| line["id"] == id && line.get("method").is_none()).map(|line| line["result"].clone()).collect()
}

/// A file of the person's in a folder of this run's own, as the window says its path.
fn notes_of(folder: &str) -> String {
    let path = crate::testkit::scratch::fresh(folder).join("notes.txt");
    std::fs::write(&path, "line one\n").expect("a file");
    path.to_string_lossy().into_owned()
}

/// The person picks the other model and a lower effort, and the agent takes both as the adapter says it does: the model first, which moves the effort to a level that the model has.
fn picks(agent: &Agent, talk: &mut Talk) {
    let full = full_list(agent);
    set(talk, "model", agent.other);
    let call = last_id(talk);
    answer(talk, call, listing(&full, agent.other, agent.effort, "high", agent.narrow));
    set(talk, agent.effort, "low");
    let call = last_id(talk);
    answer(talk, call, listing(&full, agent.other, agent.effort, "low", agent.narrow));
}

/// The lines that went out after the `from`th, as the name of the request, or `answer N` for the answer to the agent's request number N.
fn steps_since(talk: &Talk, from: usize) -> Vec<String> {
    talk.sent[from..].iter().map(|line| line["method"].as_str().map(str::to_string).unwrap_or_else(|| format!("answer {}", line["id"]))).collect()
}

/// Everything up to the end of the turn that was stopped and the end of the one that the given-back message began: returns the Thread at rest, and the file.
fn interrupted(agent: &Agent, waits: Waits) -> (Talk, String) {
    let name = agent.name;
    let mut talk = up(agent);
    picks(agent, &mut talk);
    assert_eq!(chip(&mut talk, "model").0, agent.other, "{name}: the pick stands before the turn");
    assert_eq!(chip(&mut talk, agent.effort).0, "low", "{name}");
    let settled = talk.sent.len();
    let notes = notes_of("claude-codex-interrupted");

    // The first message begins the turn, and the agent asks.
    say(&mut talk, "first words", &[]);
    let first = last_prompt(&talk);
    talk.hears(asking(agent, waits, 40));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{name} {waits:?}: the request is put to the person");
    // What is said while the turn waits waits too, with its file.
    say(&mut talk, "then this", &[&notes]);
    assert_eq!(prompts_sent(&talk), ["first words"], "{name} {waits:?}: nothing goes to the agent while its turn waits: {:?}", talk.sent_methods());

    // The Stop: the agent is told first, its request is given up once, and what waited is given back to the field with its file.
    let from = talk.sent.len();
    talk.heard();
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    let steps = steps_since(&talk, from);
    let (stopped, answered) = (steps.iter().position(|step| step == "session/cancel"), steps.iter().position(|step| step == "answer 40"));
    assert!(stopped.is_some() && answered.is_some() && stopped < answered, "{name} {waits:?}: the agent is told to stop, and then its request is answered: {steps:?}");
    assert!(!steps.iter().any(|step| step == "session/prompt"), "{name} {waits:?}: a Stop begins no turn: {steps:?}");
    assert_eq!(replies(&talk, 40), [waits.given_up()], "{name} {waits:?}: the request is given up, once");
    let back: Vec<(Vec<String>, Vec<Vec<String>>)> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::QueueDropped { texts, files, .. } => Some((texts.clone(), files.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(back, [(vec!["then this".to_string()], vec![vec![notes.clone()]])], "{name} {waits:?}: the words and the file come back to the field: {told:?}");
    assert!(talk.engine.queued_words().is_empty(), "{name} {waits:?}: nothing waits for the turn any more");

    // What was in flight when the Stop was pressed: a late word, the end of its call, and a request again. The request is answered at once and put to nobody.
    talk.update(said("late words"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "failed"}));
    talk.heard();
    talk.hears(asking(agent, waits, 41));
    assert_eq!(replies(&talk, 41), [waits.given_up()], "{name} {waits:?}: a request that comes while the turn is stopped is given up, not asked");
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{name} {waits:?}: and no card is drawn for it");
    assert!(talk.asks_is_empty(), "{name} {waits:?}");

    // The agent ends the stopped turn, and says it again late.
    talk.hears(json!({"jsonrpc": "2.0", "id": first, "result": {"stopReason": "cancelled"}}));
    assert_eq!(ended(&talk.heard()), [chat::How::Stopped], "{name} {waits:?}: the stopped turn ends once, as a stopped one");
    assert!(talk.engine.is_at_rest(), "{name} {waits:?}");
    talk.hears(json!({"jsonrpc": "2.0", "id": first, "result": {"stopReason": "cancelled"}}));
    assert!(ended(&talk.heard()).is_empty(), "{name} {waits:?}: the same end said again ends nothing");
    assert_eq!(prompts_sent(&talk), ["first words"], "{name} {waits:?}: nothing was sent by itself");

    // The person sends what came back, once; the end of the stopped turn comes again while that turn is at work and ends nothing of it.
    let from = talk.sent.len();
    say(&mut talk, "then this", &[&notes]);
    let sent: Vec<&Value> = talk.sent[from..].iter().filter(|line| line["method"] == "session/prompt").collect();
    assert_eq!(sent.len(), 1, "{name} {waits:?}: one prompt: {:?}", steps_since(&talk, from));
    let blocks = &sent[0]["params"]["prompt"];
    assert_eq!(blocks[0], json!({"type": "text", "text": "then this"}), "{name} {waits:?}");
    assert_eq!((blocks[1]["type"].as_str(), blocks[1]["name"].as_str()), (Some("resource_link"), Some("notes.txt")), "{name} {waits:?}: the file goes as a link, once: {blocks}");
    assert_eq!(blocks.as_array().map(Vec::len), Some(2), "{name} {waits:?}: {blocks}");
    assert_eq!(sent[0]["params"]["sessionId"], "s1", "{name} {waits:?}: the same session");
    let second = last_prompt(&talk);
    assert_ne!(first, second, "{name} {waits:?}: a request of its own");
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": first, "result": {"stopReason": "cancelled"}}));
    assert!(ended(&talk.heard()).is_empty(), "{name} {waits:?}: the late end of the stopped turn does not end the turn that is at work");
    assert!(!talk.engine.is_at_rest(), "{name} {waits:?}: the new turn is still at work");
    talk.update(said("done"));
    talk.hears(json!({"jsonrpc": "2.0", "id": second, "result": {"stopReason": "end_turn"}}));
    assert_eq!(ended(&talk.heard()), [chat::How::Fine], "{name} {waits:?}: the new turn ends once, as its own");
    assert!(talk.engine.is_at_rest(), "{name} {waits:?}");

    // The same Thread all through: nothing began a session or asked for a setting again, every line names the one session, and the chips are the person's picks.
    let methods: Vec<String> = talk.sent[settled..].iter().filter_map(|line| line["method"].as_str().map(str::to_string)).collect();
    let never = ["initialize", "session/new", "session/load", "session/resume", "authenticate", "session/set_config_option", "session/set_mode", "session/set_model"];
    assert!(!methods.iter().any(|method| never.contains(&method.as_str())), "{name} {waits:?}: {methods:?}");
    assert!(
        talk.sent[settled..].iter().filter(|line| line["method"].is_string()).all(|line| line["params"]["sessionId"] == "s1"),
        "{name} {waits:?}: a line named another session: {:?}",
        &talk.sent[settled..]
    );
    assert_eq!(prompts_sent(&talk), ["first words", "then this"], "{name} {waits:?}: each message went once");
    assert_eq!(chip(&mut talk, "model").0, agent.other, "{name} {waits:?}");
    assert_eq!(chip(&mut talk, agent.effort), ("low".to_string(), levels(agent.narrow)), "{name} {waits:?}");
    (talk, notes)
}

#[test]
fn a_stop_of_a_turn_that_waits_for_a_permission_gives_it_up_once_gives_back_what_waited_and_the_thread_goes_on_as_it_was() {
    for agent in AGENTS {
        interrupted(&agent, Waits::Permission);
    }
}

#[test]
fn a_stop_of_a_turn_that_waits_for_a_question_gives_it_up_once_gives_back_what_waited_and_the_thread_goes_on_as_it_was() {
    for agent in AGENTS {
        interrupted(&agent, Waits::Question);
    }
}

#[test]
fn a_thread_that_was_stopped_and_is_let_go_of_comes_back_to_its_session_and_asks_for_the_model_and_the_effort_it_had() {
    for agent in AGENTS {
        let name = agent.name;
        let (mut talk, _) = interrupted(&agent, Waits::Permission);
        let had: Vec<(String, String)> = settings_now(&mut talk).into_iter().map(|setting| (setting.id, setting.current)).collect();
        talk.says(chat::Input::Sleep);
        assert_eq!(talk.sleeps, 1, "{name}: the Thread at rest is let go of");
        say(&mut talk, "woken", &[]);
        assert_eq!(talk.wakes, ["s1"], "{name}: the agent is begun again for the session it had");
        // The agent says who it is, and is asked for the session that it had, and nothing else; it brings it back as it keeps it, on its own model and effort.
        let heard = (agent.heard)();
        talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": heard.init.clone()}));
        let load = talk.sent.last().cloned().expect("a request");
        assert_eq!((load["method"].as_str(), load["params"]["sessionId"].as_str()), (Some("session/load"), Some("s1")), "{name}: {load}");
        let began = talk.sent.len();
        talk.hears(json!({"jsonrpc": "2.0", "id": load["id"].clone(), "result": heard.session.clone()}));
        let again = asked(&talk, began);
        for (id, value) in [("model", json!(agent.other)), (agent.effort, json!("low"))] {
            let times = again.iter().filter(|(_, own, got)| own == id && *got == value).count();
            assert_eq!(times, 1, "{name}: {id} is asked again, once, as {value}: {again:?}");
        }
        for (_, id, value) in &again {
            let held = had.iter().find(|(own, _)| own == id).map(|(_, held)| json!(held));
            assert_eq!(held.as_ref(), Some(value), "{name}: only what the Thread had is asked, as it had it: {again:?}");
        }
        for (call, _, _) in &again {
            talk.hears(json!({"jsonrpc": "2.0", "id": call, "result": {}}));
        }
        assert_eq!(prompts_sent(&talk), ["first words", "then this", "woken"], "{name}: the message that woke it goes once");
        assert_eq!(chip(&mut talk, "model").0, agent.other, "{name}");
        assert_eq!(chip(&mut talk, agent.effort).0, "low", "{name}");
        let prompt = talk.sent.iter().rev().find(|line| line["method"] == "session/prompt").expect("a prompt");
        assert_eq!(prompt["params"]["sessionId"], "s1", "{name}: the same Thread");
    }
}

#[test]
fn a_turn_that_the_agent_ends_well_after_the_request_that_met_the_stop_was_given_up_is_shown_as_stopped() {
    for agent in AGENTS {
        for waits in [Waits::Permission, Waits::Question] {
            let name = agent.name;
            let mut talk = up(&agent);
            say(&mut talk, "first words", &[]);
            let first = last_prompt(&talk);
            talk.heard();
            // Nothing waits when the Stop is pressed; the request that was on its way comes after it, and is given up.
            talk.says(chat::Input::Cancel);
            talk.hears(asking(&agent, waits, 41));
            assert_eq!(replies(&talk, 41), [waits.given_up()], "{name} {waits:?}");
            // What an agent says after a request of it was answered so is no answer: its turn is the person's Stop, as it is for a request that waited.
            talk.hears(json!({"jsonrpc": "2.0", "id": first, "result": {"stopReason": "end_turn"}}));
            assert_eq!(ended(&talk.heard()), [chat::How::Stopped], "{name} {waits:?}: the end of a turn that the person stopped");
        }
    }
}
