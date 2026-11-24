//! Claude Code takes a message INTO the turn that runs (`fix137`, items i1 and i2).
//!
//! The adapter (`@agentclientprotocol/claude-agent-acp` 0.99.0) says in `initialize`, at the TOP of its answer, `_meta.steering.supported`, and
//! has the request `_session/steering`. With a turn at work it answers `injected`: the message goes into that turn, a command that was running
//! is moved to the background and goes on, and the turn's one `session/prompt` is answered once, later. With no turn at work it answers
//! `promptRequired` when the request carries `_meta.steering.idleBehavior: promptRequired`, and WITHOUT that opt-in it begins a turn of its own
//! that nobody can follow (`startedNewTurn`). `Adapter` below is as strict as that code (`acp-agent.js` lines 240-300 and 2618-2720 of the copy
//! that was read for `fix137`), so a request that the real one would refuse is refused here too, and the `RECORDED_*` lines
//! are the ones of the session that was recorded with the real adapter (`claude-0.99.0-steer.jsonl`, lines 31, 32, 172 and 173).

use super::*;

/// Line 172 of the recorded session: a steer with no turn at work, asking to be given the message back.
const RECORDED_IDLE_STEER: &str = r#"{"jsonrpc":"2.0","id":6,"method":"_session/steering","params":{"sessionId":"S1","prompt":[{"type":"text","text":"Say NO."}],"_meta":{"steering":{"idleBehavior":"promptRequired"}}}}"#;
/// Line 31: the steer of a turn that was at work (the check that recorded it sent no `_meta`).
const RECORDED_RUNNING_STEER: &str = r#"{"jsonrpc":"2.0","id":4,"method":"_session/steering","params":{"sessionId":"S1","prompt":[{"type":"text","text":"New instruction: say BETA now, and nothing else."}]}}"#;
/// Lines 32 and 173: the two answers.
const RECORDED_INJECTED: &str = r#"{"jsonrpc":"2.0","id":4,"result":{"outcome":"injected"}}"#;
const RECORDED_PROMPT_REQUIRED: &str = r#"{"jsonrpc":"2.0","id":6,"result":{"outcome":"promptRequired","reason":"noRunningTurn"}}"#;

/// The program of the agent, as a Thread starts it.
fn claude_command() -> Vec<String> {
    vec!["npx".into(), "-y".into(), "@agentclientprotocol/claude-agent-acp".into()]
}

/// What `initialize` answers (line 2 of the recorded session, the sign-in methods left out): the fact is a sibling of `agentCapabilities`.
fn initialize_result(top_meta: Option<Value>, capabilities_meta: Option<Value>) -> Value {
    let mut capabilities = json!({
        "_meta": {"claudeCode": {"promptQueueing": true}, "authStatus": {}},
        "promptCapabilities": {"image": true, "embeddedContext": true},
        "mcpCapabilities": {"http": true, "sse": true},
        "loadSession": true,
        "sessionCapabilities": {"close": {}, "delete": {}, "fork": {}, "list": {}, "resume": {}},
    });
    if let Some(meta) = capabilities_meta {
        capabilities["_meta"]["steering"] = meta;
    }
    let mut result = json!({
        "protocolVersion": 1,
        "agentCapabilities": capabilities,
        "agentInfo": {"name": "@agentclientprotocol/claude-agent-acp", "title": "Claude Agent", "version": "0.99.0"},
        "authMethods": [],
    });
    if let Some(meta) = top_meta {
        result["_meta"] = meta;
    }
    result
}

/// The answer of an agent that is not Claude Code's adapter, with the fact said at the top as the adapter says it: the card that the Thread
/// has is the one of its command, and a name that the agent gives itself is not Claude's.
fn another_agents_initialize(top_meta: Option<Value>) -> Value {
    let mut result = initialize_result(top_meta, None);
    result["agentInfo"] = json!({"name": "fake", "title": "Fake Agent", "version": "1.2"});
    result
}

pub(super) fn says_it_steers() -> Option<Value> {
    Some(json!({"steering": {"supported": true}}))
}

/// A Thread with Claude Code that was begun and said `first`; `top_meta` is the `_meta` at the top of its `initialize` answer.
pub(super) fn at_work(top_meta: Option<Value>) -> Talk {
    let mut talk = Talk::new(Options { command: claude_command(), prompt: Some("first".into()), ..chatty() });
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": initialize_result(top_meta, None)}));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert_eq!(prompts_sent(&talk), ["first"]);
    talk
}

/// The adapter's side of the wire, as strict as `acp-agent.js` 0.99.0 is: what it reads of `_session/steering`, what it answers, and that the
/// one `session/prompt` of a turn is answered once.
struct Adapter {
    /// How many of the lines that the engine sent have been read.
    served: usize,
    /// The id of the `session/prompt` at work.
    turn: Option<Value>,
    /// The id of a turn that ended on the adapter's side and was not answered yet.
    ended: Option<Value>,
    /// The ids that were answered, to be sure that none is answered twice.
    answered: Vec<Value>,
    /// What was taken into the turn.
    injected: Vec<Value>,
    /// Turns that the adapter began by itself, which nobody can follow (`startedNewTurn`).
    detached: usize,
    /// `session/cancel` as it was heard.
    cancelled: usize,
    /// Every line it wrote for a steering request.
    answers: Vec<Value>,
    /// What it says to a request that is valid, when it is broken (a session that ended).
    broken: Option<(i64, &'static str)>,
}

impl Adapter {
    fn new() -> Adapter {
        Adapter { served: 0, turn: None, ended: None, answered: Vec::new(), injected: Vec::new(), detached: 0, cancelled: 0, answers: Vec::new(), broken: None }
    }

    /// Reads what the engine sent since last time, and answers a steering request as the adapter does.
    fn serve(&mut self, talk: &mut Talk) {
        while self.served < talk.sent.len() {
            let line = talk.sent[self.served].clone();
            self.served += 1;
            match line["method"].as_str() {
                Some("session/prompt") => {
                    assert!(self.turn.is_none() && self.ended.is_none(), "the engine sends a prompt only after the turn is answered: {line}");
                    self.turn = Some(line["id"].clone());
                }
                Some("session/cancel") => self.cancelled += 1,
                Some("_session/steering") => {
                    let answer = match self.steering(&line["params"]) {
                        Ok(result) => json!({"jsonrpc": "2.0", "id": line["id"], "result": result}),
                        Err((code, message)) => json!({"jsonrpc": "2.0", "id": line["id"], "error": {"code": code, "message": message}}),
                    };
                    self.answers.push(answer.clone());
                    talk.hears(answer);
                }
                _ => {}
            }
        }
    }

    /// `parseSteerRequest` and `steer`: what is refused, and the three outcomes.
    fn steering(&mut self, params: &Value) -> Result<Value, (i64, String)> {
        let invalid = |words: &str| Err((-32602, format!("Invalid params: {words}")));
        let Some(params) = params.as_object() else { return invalid("steer params must be an object") };
        let session = params.get("sessionId").and_then(Value::as_str).unwrap_or("");
        if session.is_empty() {
            return invalid("steer params require a non-empty sessionId");
        }
        let prompt = params.get("prompt").and_then(Value::as_array).cloned().unwrap_or_default();
        if prompt.is_empty() {
            return invalid("steer params require a non-empty prompt array");
        }
        let opted_in = match params.get("_meta").and_then(|meta| meta.get("steering")).and_then(|steering| steering.get("idleBehavior")) {
            None => false,
            Some(word) if word == "promptRequired" => true,
            Some(_) => return invalid("unsupported steering idleBehavior"),
        };
        // The blocks are the ones of a prompt: `promptToClaude` takes a block of a type that it does not know, but not a block without one.
        for block in &prompt {
            if block.get("type").and_then(Value::as_str).is_none() {
                return invalid("a block of the prompt has no type");
            }
        }
        if let Some((code, message)) = self.broken {
            return Err((code, message.to_string()));
        }
        if self.turn.is_some() {
            self.injected.extend(prompt);
            return Ok(json!({"outcome": "injected"}));
        }
        if opted_in {
            return Ok(json!({"outcome": "promptRequired", "reason": "noRunningTurn"}));
        }
        self.detached += 1;
        Ok(json!({"outcome": "startedNewTurn"}))
    }

    /// The turn ends on the adapter's side. What it answers to the requests that come now is said as if no turn were at work.
    fn settle(&mut self) {
        assert!(self.ended.is_none(), "one turn at a time");
        self.ended = self.turn.take();
    }

    /// The turn's one `session/prompt` is answered, `end_turn`.
    fn finish(&mut self, talk: &mut Talk) {
        let id = self.ended.take().expect("a turn that ended");
        assert!(!self.answered.contains(&id), "a prompt is answered once: {id}");
        self.answered.push(id.clone());
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    }

    /// The turn ends and is answered, the way a turn that nothing steered ends.
    fn end(&mut self, talk: &mut Talk) {
        self.settle();
        self.finish(talk);
    }
}

pub(super) fn cancels(talk: &Talk) -> usize {
    talk.sent_methods().iter().filter(|method| *method == "session/cancel").count()
}

pub(super) fn steers(talk: &Talk) -> Vec<Value> {
    talk.sent.iter().filter(|line| line["method"] == "_session/steering").cloned().collect()
}

pub(super) fn notes_of(events: &[chat::Event]) -> Vec<(String, bool)> {
    events
        .iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad } => Some((text.clone(), *bad)),
            _ => None,
        })
        .collect()
}

pub(super) fn users_in(log: &chat::ChatLog, queued: bool) -> Vec<String> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { text, queued: is, .. } if *is == queued => Some(text.clone()),
            _ => None,
        })
        .collect()
}

pub(super) fn log_of(events: Vec<chat::Event>, log: &mut chat::ChatLog) {
    for event in events {
        log.apply(event);
    }
}

/// What the adapter says when a message that arrived while a command ran moved the command to the background (line 33 of the recorded session,
/// the folder of its output shortened): the command's row ends `completed` with these words, and the command goes on.
fn moved_to_the_background(call: &str) -> Value {
    let words = "Command was moved to the background (ID: b5x7dnp52) so that a message that arrived while it was running can reach you; it was not interrupted. Output is being written to: /tmp/work/tasks/b5x7dnp52.output. You will be notified when it completes. If it is still running after 30m in the background, it will be stopped and you will be notified. It is running now: do not start a second copy while it runs. If it is no longer needed, stop it with TaskStop. To check interim output, use Read on that file path.";
    json!({"sessionUpdate": "tool_call_update", "toolCallId": call, "status": "completed", "rawOutput": words, "content": [{"type": "content", "content": {"type": "text", "text": format!("```console\n{words}\n```")}}]})
}

/// Every path of keys of a message, with the items of a list as `[]`: its shape, with no value in it.
fn shape(value: &Value) -> Vec<String> {
    fn walk(value: &Value, at: &str, into: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                for (key, inner) in map {
                    let path = if at.is_empty() { key.clone() } else { format!("{at}.{key}") };
                    walk(inner, &path, into);
                }
            }
            Value::Array(items) => items.iter().for_each(|item| walk(item, &format!("{at}[]"), into)),
            _ => into.push(at.to_string()),
        }
    }
    let mut into = Vec::new();
    walk(value, "", &mut into);
    into.sort();
    into.dedup();
    into
}

fn recorded(line: &str) -> Value {
    serde_json::from_str(line).expect("a recorded line")
}

#[test]
fn the_steering_request_is_the_recorded_one_key_by_key_and_the_adapter_takes_it() {
    let mut talk = at_work(says_it_steers());
    let mut adapter = Adapter::new();
    adapter.serve(&mut talk);
    talk.says(chat::Input::Say { text: "Say NO.".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "Say NO.".into() });
    let sent = steers(&talk);
    assert_eq!(sent.len(), 1, "{:?}", talk.sent_methods());
    let ours = &sent[0];
    // The line of the idle steer of the recorded session: the same keys, the same method, the same opt-in.
    let idle = recorded(RECORDED_IDLE_STEER);
    assert_eq!(shape(ours), shape(&idle));
    assert_eq!(ours["method"], idle["method"]);
    assert_eq!(ours["params"]["_meta"], idle["params"]["_meta"]);
    assert_eq!(ours["params"]["prompt"], idle["params"]["prompt"]);
    assert_eq!(ours["jsonrpc"], idle["jsonrpc"]);
    // And the line of the steer with a turn at work, which carried no `_meta`: nothing else differs from it.
    let running = recorded(RECORDED_RUNNING_STEER);
    let mut without_meta = ours.clone();
    without_meta["params"].as_object_mut().unwrap().remove("_meta");
    assert_eq!(shape(&without_meta), shape(&running));
    // The request that was sent is a request, and its id is one that the engine hands out (a number that was not used).
    assert!(ours["id"].as_u64().is_some_and(|id| id > 3), "{ours}");
    assert_eq!(ours["params"]["sessionId"], "s1");
    // The adapter takes it, and answers as it was recorded to answer: `injected`, and nothing else in the answer.
    adapter.serve(&mut talk);
    assert_eq!(adapter.answers.len(), 1);
    let mut answer = adapter.answers[0].clone();
    let want = recorded(RECORDED_INJECTED);
    assert_eq!(shape(&answer), shape(&want));
    answer["id"] = want["id"].clone();
    assert_eq!(answer, want);
    assert_eq!(adapter.injected, [json!({"type": "text", "text": "Say NO."})]);
    // The answer that comes when no turn is at work has the shape that was recorded as well.
    let idle_answer = recorded(RECORDED_PROMPT_REQUIRED);
    assert_eq!(idle_answer["result"], json!({"outcome": "promptRequired", "reason": "noRunningTurn"}));
}

#[test]
fn the_stand_in_is_as_strict_as_the_adapter_so_a_test_can_trust_its_yes() {
    let mut adapter = Adapter::new();
    adapter.turn = Some(json!(3));
    let blocks = json!([{"type": "text", "text": "x"}]);
    let refused = |adapter: &mut Adapter, params: Value| adapter.steering(&params).expect_err("refused").0;
    assert_eq!(refused(&mut adapter, json!("not an object")), -32602);
    assert_eq!(refused(&mut adapter, json!({"prompt": blocks})), -32602, "no sessionId");
    assert_eq!(refused(&mut adapter, json!({"sessionId": "", "prompt": blocks})), -32602, "an empty sessionId");
    assert_eq!(refused(&mut adapter, json!({"sessionId": "s1"})), -32602, "no prompt");
    assert_eq!(refused(&mut adapter, json!({"sessionId": "s1", "prompt": []})), -32602, "an empty prompt");
    assert_eq!(refused(&mut adapter, json!({"sessionId": "s1", "prompt": "words"})), -32602, "a prompt that is no list");
    assert_eq!(refused(&mut adapter, json!({"sessionId": "s1", "prompt": [{"text": "x"}]})), -32602, "a block with no type");
    let other = json!({"steering": {"idleBehavior": "now"}});
    assert_eq!(refused(&mut adapter, json!({"sessionId": "s1", "prompt": blocks, "_meta": other})), -32602, "an idle behaviour it does not know");
    // A valid request with a turn at work is `injected`, whatever the opt-in says.
    let with_opt_in = json!({"sessionId": "s1", "prompt": blocks, "_meta": {"steering": {"idleBehavior": "promptRequired"}}});
    assert_eq!(adapter.steering(&with_opt_in), Ok(json!({"outcome": "injected"})));
    assert_eq!(adapter.steering(&json!({"sessionId": "s1", "prompt": blocks})), Ok(json!({"outcome": "injected"})));
    // With no turn at work, the opt-in is `promptRequired`, and WITHOUT it the adapter begins a turn that nobody follows.
    adapter.settle();
    assert_eq!(adapter.steering(&with_opt_in), Ok(json!({"outcome": "promptRequired", "reason": "noRunningTurn"})));
    assert_eq!(adapter.detached, 0);
    assert_eq!(adapter.steering(&json!({"sessionId": "s1", "prompt": blocks})), Ok(json!({"outcome": "startedNewTurn"})));
    assert_eq!(adapter.detached, 1);
}

#[test]
fn send_now_puts_the_message_into_the_turn_of_an_agent_that_says_it_takes_it_and_ends_no_command() {
    let mut talk = at_work(says_it_steers());
    let mut adapter = Adapter::new();
    adapter.serve(&mut talk);
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);

    // A command is at work when the person puts two messages in the strip and presses Send now on the second.
    talk.update(call("t1", "sleep 30", "execute", "in_progress"));
    talk.says(chat::Input::Say { text: "later".into(), files: vec![] });
    talk.says(chat::Input::Say { text: "also check Cargo.toml".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 1, text: "also check Cargo.toml".into() });
    log_of(talk.heard(), &mut log);
    adapter.serve(&mut talk);

    // The adapter was asked to take it into the turn: no `session/cancel`, which would end the command.
    assert_eq!(cancels(&talk), 0, "{:?}", talk.sent_methods());
    assert_eq!(adapter.cancelled, 0);
    let sent = steers(&talk);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["params"]["sessionId"], "s1");
    assert_eq!(sent[0]["params"]["prompt"], json!([{"type": "text", "text": "also check Cargo.toml"}]));
    assert_eq!(sent[0]["params"]["_meta"], json!({"steering": {"idleBehavior": "promptRequired"}}));
    assert_eq!(adapter.answers.len(), 1);
    assert_eq!(adapter.answers[0]["result"], json!({"outcome": "injected"}));
    assert_eq!(adapter.injected, [json!({"type": "text", "text": "also check Cargo.toml"})]);

    // Only that message left the strip, and it stands in the turn as begun, once. The others wait.
    assert_eq!(talk.engine.waiting(), ["later"]);
    assert_eq!(users_in(&log, true), ["later"]);
    assert_eq!(users_in(&log, false), ["first", "also check Cargo.toml"]);
    // A message that the adapter took is no fault: no note, red or quiet.
    assert!(log.items.iter().all(|item| !matches!(item, chat::Item::Note { .. })), "{:?}", log.items);

    // The command's row is not ended by the Send now. The adapter moves the command to the background and says so in the row, which ends
    // `completed` in the adapter's own words; the answer goes on in the same turn.
    let tool = |log: &chat::ChatLog| log.items.iter().find_map(|item| match item {
        chat::Item::Tool(tool) if tool.id == "t1" => Some(tool.clone()),
        _ => None,
    });
    assert_eq!(tool(&log).expect("the command's row").state, chat::ToolState::Running);
    talk.update(moved_to_the_background("t1"));
    talk.update(said("BETA"));
    log_of(talk.heard(), &mut log);
    let row = tool(&log).expect("the command's row");
    assert_eq!(row.state, chat::ToolState::Done);
    let printed: Vec<&str> = row.details.iter().filter_map(|detail| if let chat::Detail::Output(line) = detail { Some(line.as_str()) } else { None }).collect();
    assert!(printed.iter().any(|line| line.contains("moved to the background")), "{row:?}");

    // The turn's one `session/prompt` is answered once, and the message that waited begins the next turn. The one that was steered does not.
    adapter.end(&mut talk);
    adapter.serve(&mut talk);
    assert_eq!(prompts_sent(&talk), ["first", "later"]);
    assert_eq!(adapter.answered, [json!(3)]);
    assert_eq!(adapter.detached, 0);
}

#[test]
fn an_agent_that_does_not_say_it_steers_is_still_asked_to_stop_and_the_message_is_sent_after() {
    // What the adapter's answer says, and where: the fact is at the top of `initialize`, `true` and nothing else.
    let says = |top: Option<Value>, in_capabilities: Option<Value>| {
        let mut talk = Talk::new(Options { command: claude_command(), prompt: Some("first".into()), ..chatty() });
        talk.ev(Ev::Start);
        talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": initialize_result(top, in_capabilities)}));
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
        talk.says(chat::Input::Say { text: "queued".into(), files: vec![] });
        talk.heard();
        talk.says(chat::Input::SendNow { at: 0, text: "queued".into() });
        talk
    };
    let cases = [
        ("no word of it (an adapter before 0.99)", None, None),
        ("false", Some(json!({"steering": {"supported": false}})), None),
        ("a word that is no boolean", Some(json!({"steering": {"supported": "true"}})), None),
        ("a number", Some(json!({"steering": {"supported": 1}})), None),
        ("the key without its value", Some(json!({"steering": {}})), None),
        ("another key of `_meta`", Some(json!({"other": {"supported": true}})), None),
        ("in `agentCapabilities`, where it is not said", None, Some(json!({"supported": true}))),
    ];
    for (what, top, in_capabilities) in cases {
        let talk = says(top, in_capabilities);
        assert_eq!(cancels(&talk), 1, "{what}: it is asked to stop, as it was: {:?}", talk.sent_methods());
        assert!(steers(&talk).is_empty(), "{what}: {:?}", talk.sent_methods());
        assert_eq!(talk.engine.waiting(), ["queued"], "{what}: the message waits for the end of the turn");
    }
    // And the message goes after the stop, as before, as a turn of its own.
    let mut talk = says(None, None);
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    assert_eq!(prompts_sent(&talk), ["first", "queued"]);
    // The one that says it is taken at its word.
    let talk = says(says_it_steers(), None);
    assert_eq!(cancels(&talk), 0);
    assert_eq!(steers(&talk).len(), 1);
}

#[test]
fn a_word_of_steering_from_an_agent_whose_card_has_no_such_request_changes_nothing() {
    // `initialize` carries the fact for any agent; what the agent's own card does with it is its card's: Cursor Agent has no request of this kind.
    let mut talk = Talk::new(Options { command: vec!["cursor-agent".into(), "acp".into()], prompt: Some("first".into()), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": another_agents_initialize(says_it_steers())}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.says(chat::Input::Say { text: "queued".into(), files: vec![] });
    talk.heard();
    talk.says(chat::Input::SendNow { at: 0, text: "queued".into() });
    assert_eq!(cancels(&talk), 1, "{:?}", talk.sent_methods());
    assert!(steers(&talk).is_empty());

    // Codex keeps its own request, and never asks the other one.
    let mut codex = Talk::new(Options { command: vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()], prompt: Some("first".into()), ..chatty() });
    codex.ev(Ev::Start);
    codex.hears(json!({"jsonrpc": "2.0", "id": 1, "result": another_agents_initialize(says_it_steers())}));
    codex.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    codex.says(chat::Input::Say { text: "queued".into(), files: vec![] });
    codex.heard();
    codex.says(chat::Input::SendNow { at: 0, text: "queued".into() });
    assert!(steers(&codex).is_empty(), "{:?}", codex.sent_methods());
    assert_eq!(codex.sent.iter().filter(|line| line["method"] == "turn/steer").count(), 1);
    assert_eq!(cancels(&codex), 0);
}

#[test]
fn only_the_cards_of_claude_and_opencode_have_the_request_and_a_blank_one_is_never_made() {
    let blocks = json!([{"type": "text", "text": "x"}]);
    for id in crate::vendors::all().iter().copied() {
        let made = id.spec().acp_quirks.steer_into_turn_request("s1", &blocks);
        // Mended to the new fact: OpenCode's card has the request too (`steer_opencode.rs`); no other card does.
        let has_it = id == crate::vendors::VendorId::Claude || id == crate::vendors::VendorId::OpenCode;
        assert_eq!(made.is_some(), has_it, "{}", id.spec().key);
    }
    let card = crate::vendors::VendorId::Claude.spec().acp_quirks;
    assert!(card.steer_into_turn_request("", &blocks).is_none(), "no session");
    assert!(card.steer_into_turn_request("  ", &blocks).is_none(), "a blank session");
    assert!(card.steer_into_turn_request("s1", &json!([])).is_none(), "nothing to say");
    assert!(card.steer_into_turn_request("s1", &json!("words")).is_none(), "a prompt that is no list");
    let (method, params) = card.steer_into_turn_request("s1", &blocks).unwrap();
    assert_eq!(method, "_session/steering");
    assert_eq!(params, json!({"sessionId": "s1", "prompt": blocks, "_meta": {"steering": {"idleBehavior": "promptRequired"}}}));
}

#[test]
fn what_one_connection_said_is_not_said_by_the_next_one() {
    let mut talk = at_work(says_it_steers());
    // The program is begun again (a direct start that ended before it answered, or the fallback): the handshake is sent anew.
    talk.heard();
    let outs = talk.engine.restart_start();
    for out in outs {
        match out {
            Out::Agent(line) => talk.sent.push(serde_json::from_str(&line).expect("a line of JSON")),
            Out::Chat(event) => talk.chat.push(event),
            _ => {}
        }
    }
    assert_eq!(talk.sent.last().unwrap()["method"], "initialize");
    // The window is told at once that this program is no longer known to take a message into the turn.
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::TakesInTurn { can: false })), "{told:?}");
    // The new one says nothing of steering: the Thread asks it to stop, as it asks any agent that does not say so.
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": initialize_result(None, None)}));
    talk.hears(json!({"jsonrpc": "2.0", "id": id + 1, "result": {"sessionId": "s2"}}));
    // A turn is at work in the new session, and a message waits behind it.
    talk.says(chat::Input::Say { text: "second".into(), files: vec![] });
    talk.says(chat::Input::Say { text: "queued".into(), files: vec![] });
    talk.heard();
    assert_eq!(talk.engine.waiting(), ["queued"], "{:?}", talk.sent_methods());
    talk.says(chat::Input::SendNow { at: 0, text: "queued".into() });
    assert_eq!(steers(&talk).len(), 0, "{:?}", talk.sent_methods());
    assert_eq!(cancels(&talk), 1);
}

#[test]
fn a_turn_that_ended_when_the_steer_was_read_gives_the_message_back_quietly_whichever_answer_comes_first() {
    // The turn's answer is written first: the engine knows the turn is over while the steer waits for its answer.
    let mut talk = at_work(says_it_steers());
    let mut adapter = Adapter::new();
    adapter.serve(&mut talk);
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    talk.says(chat::Input::Say { text: "one more thing".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "one more thing".into() });
    adapter.settle();
    adapter.finish(&mut talk);
    // The message is the next turn at once, the first in line, with no note: the turn ended by itself, which is no fault of the person's or the agent's.
    assert_eq!(prompts_sent(&talk), ["first", "one more thing"]);
    let told = talk.heard();
    assert!(notes_of(&told).is_empty(), "{told:?}");
    log_of(told, &mut log);
    // The steering is read behind it: no turn is at work, the opt-in says so, and the engine does not send the message again.
    adapter.serve(&mut talk);
    assert_eq!(adapter.answers.len(), 1);
    assert_eq!(adapter.answers[0]["result"], json!({"outcome": "promptRequired", "reason": "noRunningTurn"}));
    assert_eq!(adapter.detached, 0, "the opt-in was sent: the adapter begins no turn that nobody can follow");
    assert_eq!(prompts_sent(&talk), ["first", "one more thing"], "never twice");
    assert_eq!(users_in(&log, false), ["first", "one more thing"]);
    assert!(users_in(&log, true).is_empty());
    assert!(talk.engine.waiting().is_empty());
    assert!(notes_of(&talk.heard()).is_empty());

    // The steer's answer is written first: the engine gets the message back while the turn is still its own, and the turn's end begins it.
    let mut talk = at_work(says_it_steers());
    let mut adapter = Adapter::new();
    adapter.serve(&mut talk);
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    talk.says(chat::Input::Say { text: "one more thing".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "one more thing".into() });
    adapter.settle();
    adapter.serve(&mut talk);
    assert_eq!(adapter.answers[0]["result"]["outcome"], "promptRequired");
    let told = talk.heard();
    assert!(notes_of(&told).is_empty(), "{told:?}");
    log_of(told, &mut log);
    assert_eq!(talk.engine.waiting(), ["one more thing"], "back at the front of the strip, waiting");
    assert_eq!(users_in(&log, true), ["one more thing"]);
    assert_eq!(prompts_sent(&talk), ["first"]);
    adapter.finish(&mut talk);
    adapter.serve(&mut talk);
    assert_eq!(prompts_sent(&talk), ["first", "one more thing"]);
    log_of(talk.heard(), &mut log);
    assert_eq!(users_in(&log, false), ["first", "one more thing"]);
    assert_eq!(adapter.detached, 0);
}

#[test]
fn a_steer_that_the_agent_refuses_gives_the_message_back_with_a_note_and_the_next_turn_sends_it_once() {
    let mut talk = at_work(says_it_steers());
    let mut adapter = Adapter::new();
    adapter.broken = Some((-32603, "Internal error: the session ended"));
    adapter.serve(&mut talk);
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    talk.says(chat::Input::Say { text: "later".into(), files: vec![] });
    talk.says(chat::Input::Say { text: "also check Cargo.toml".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 1, text: "also check Cargo.toml".into() });
    adapter.serve(&mut talk);
    let told = talk.heard();
    let notes = notes_of(&told);
    assert_eq!(notes.len(), 1, "{told:?}");
    assert!(notes[0].1, "a fault is red: {notes:?}");
    assert!(notes[0].0.contains("did not take it while it works") && notes[0].0.contains("the session ended") && notes[0].0.starts_with("Your message is back in the queue."), "{notes:?}");
    log_of(told, &mut log);
    // It is first in the strip again, in the turn no more, and the turn is not stopped for it.
    assert_eq!(talk.engine.waiting(), ["also check Cargo.toml", "later"]);
    assert_eq!(users_in(&log, true), ["also check Cargo.toml", "later"]);
    assert_eq!(users_in(&log, false), ["first"]);
    assert_eq!(cancels(&talk), 0);
    // When the turn ends, the message is the next one, once.
    adapter.end(&mut talk);
    adapter.serve(&mut talk);
    assert_eq!(prompts_sent(&talk), ["first", "also check Cargo.toml"]);
    assert_eq!(talk.engine.waiting(), ["later"]);
}

#[test]
fn a_steer_that_nobody_answers_in_time_gives_the_message_back_with_a_note() {
    let mut talk = at_work(says_it_steers());
    talk.says(chat::Input::Say { text: "steered".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "steered".into() });
    talk.heard();
    talk.later(Duration::from_secs(11));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert_eq!(talk.engine.waiting(), ["steered"]);
    assert!(
        notes_of(&told).iter().any(|(text, bad)| *bad && text.contains("no answer in time") && text.contains("back in the queue")),
        "{told:?}"
    );
}

#[test]
fn a_turn_that_the_agent_begins_by_itself_for_the_message_is_told_and_the_message_is_never_sent_again() {
    // An adapter that read the opt-in never says `startedNewTurn`; one that did not could, and the message is then its own already.
    let mut talk = at_work(says_it_steers());
    talk.says(chat::Input::Say { text: "steered".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "steered".into() });
    talk.heard();
    let id = steers(&talk)[0]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": "startedNewTurn"}}));
    let told = talk.heard();
    let notes = notes_of(&told);
    assert_eq!(notes.len(), 1, "{told:?}");
    assert!(!notes[0].1 && notes[0].0.contains("began your message as a new turn of its own"), "{notes:?}");
    assert!(talk.engine.waiting().is_empty());
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert_eq!(prompts_sent(&talk), ["first"], "the message is not sent a second time");
}

#[test]
fn the_request_always_carries_the_opt_in_so_that_the_adapter_never_begins_a_turn_that_nobody_follows() {
    // The turn is over on the adapter's side before it reads the steer; without the opt-in it would say `startedNewTurn` and begin a turn.
    let mut talk = at_work(says_it_steers());
    let mut adapter = Adapter::new();
    adapter.serve(&mut talk);
    talk.says(chat::Input::Say { text: "late".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "late".into() });
    adapter.settle();
    adapter.serve(&mut talk);
    assert_eq!(steers(&talk)[0]["params"]["_meta"]["steering"]["idleBehavior"], "promptRequired");
    assert_eq!(adapter.detached, 0);
    assert_eq!(adapter.answers[0]["result"]["outcome"], "promptRequired");
}

#[test]
fn two_send_nows_go_in_order_each_is_answered_and_a_turn_that_ends_between_them_keeps_that_order() {
    let mut talk = at_work(says_it_steers());
    let mut adapter = Adapter::new();
    adapter.serve(&mut talk);
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    for words in ["a", "b", "c"] {
        talk.says(chat::Input::Say { text: words.into(), files: vec![] });
    }
    talk.says(chat::Input::SendNow { at: 1, text: "b".into() });
    talk.says(chat::Input::SendNow { at: 0, text: "a".into() });
    adapter.serve(&mut talk);
    let sent = steers(&talk);
    assert_eq!(sent.len(), 2);
    assert_ne!(sent[0]["id"], sent[1]["id"]);
    assert_eq!(sent[0]["params"]["prompt"][0]["text"], "b");
    assert_eq!(sent[1]["params"]["prompt"][0]["text"], "a");
    assert_eq!(adapter.injected, [json!({"type": "text", "text": "b"}), json!({"type": "text", "text": "a"})]);
    assert_eq!(talk.engine.waiting(), ["c"]);
    adapter.end(&mut talk);
    adapter.serve(&mut talk);
    assert_eq!(prompts_sent(&talk), ["first", "c"]);
    assert_eq!(adapter.answered, [json!(3)]);

    // The turn ended before either was read: both come back in the order they were sent, and nothing is lost or said twice.
    let mut talk = at_work(says_it_steers());
    let mut adapter = Adapter::new();
    adapter.serve(&mut talk);
    for words in ["a", "b", "c"] {
        talk.says(chat::Input::Say { text: words.into(), files: vec![] });
    }
    talk.says(chat::Input::SendNow { at: 1, text: "b".into() });
    talk.says(chat::Input::SendNow { at: 0, text: "a".into() });
    adapter.settle();
    adapter.finish(&mut talk);
    adapter.serve(&mut talk);
    assert_eq!(prompts_sent(&talk), ["first", "b"], "the first that was sent is the first in line");
    assert_eq!(talk.engine.waiting(), ["a", "c"]);
    assert!(adapter.answers.iter().all(|answer| answer["result"]["outcome"] == "promptRequired"), "{:?}", adapter.answers);
    assert_eq!(adapter.detached, 0);
    assert!(notes_of(&talk.heard()).is_empty());
}

#[test]
fn a_message_with_a_picture_is_steered_with_the_same_blocks_as_a_prompt_of_it_would_carry() {
    let dir = crate::testkit::scratch::fresh("steer-claude-picture");
    let picture = dir.join("shot one.png");
    std::fs::write(&picture, [0x89, b'P', b'N', b'G']).unwrap();
    let files = vec![picture.to_string_lossy().into_owned()];

    // What a prompt of the message carries, said to the same agent when no turn is at work.
    let mut plain = Talk::new(Options { command: claude_command(), ..chatty() });
    plain.ev(Ev::Start);
    plain.hears(json!({"jsonrpc": "2.0", "id": 1, "result": initialize_result(says_it_steers(), None)}));
    plain.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    plain.says(chat::Input::Say { text: "what is this".into(), files: files.clone() });
    let prompt = plain.sent.iter().rev().find(|line| line["method"] == "session/prompt").expect("a prompt")["params"]["prompt"].clone();
    assert_eq!(prompt.as_array().map(Vec::len), Some(2), "{prompt}");
    assert_eq!(prompt[1]["type"], "image");

    // The same message, steered into a turn that runs.
    let mut talk = at_work(says_it_steers());
    let mut adapter = Adapter::new();
    adapter.serve(&mut talk);
    talk.says(chat::Input::Say { text: "what is this".into(), files: files.clone() });
    talk.says(chat::Input::SendNow { at: 0, text: "what is this".into() });
    adapter.serve(&mut talk);
    let sent = steers(&talk);
    assert_eq!(sent.len(), 1, "{:?}", talk.sent_methods());
    assert_eq!(sent[0]["params"]["prompt"], prompt);
    assert_eq!(adapter.answers[0]["result"]["outcome"], "injected");
    // The window is told the message and its picture as begun, as for any message.
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    assert!(
        log.items.iter().any(|item| matches!(item, chat::Item::User { text, queued: false, files: sent, .. } if text == "what is this" && sent == &files)),
        "{:?}",
        log.items
    );
}

#[test]
fn a_stop_after_a_steer_is_the_agents_cancel_and_the_thread_says_in_one_line_that_the_command_that_went_to_the_background_goes_on() {
    // What the adapter does with `session/cancel` while a command runs in the background is its own: the turn ends `cancelled` and the command
    // goes on (`cancel` interrupts the turn's query, and a task that was moved to the background is not the turn's; seen with the real adapter,
    // C52). Until `fix143` (b426) the Thread said nothing of it; Claude Code's card now says what Codex's does, in one dim line under the Stop,
    // because the command's row ended with the adapter's words for a command that was moved.
    //
    // Since `build230` the note is said when the end of the commands the turn started (`engine/command_end.rs`) has looked, a second and a half after the
    // Stop, and not at the Stop: a command that the end ended is told as ended (`stop_ends_commands.rs`), and these words are what is left when it found
    // none, as here.
    let mut talk = at_work(says_it_steers());
    let mut adapter = Adapter::new();
    adapter.serve(&mut talk);
    talk.update(call("t1", "sleep 30", "execute", "in_progress"));
    talk.says(chat::Input::Say { text: "also check Cargo.toml".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "also check Cargo.toml".into() });
    adapter.serve(&mut talk);
    talk.update(moved_to_the_background("t1"));
    talk.heard();
    talk.says(chat::Input::Cancel);
    adapter.serve(&mut talk);
    assert_eq!(adapter.cancelled, 1, "the Stop is the agent's own cancel, and the command is ended later, by the end, not by the cancel");
    assert!(notes_of(&talk.heard()).is_empty(), "the note waits for what the end finds");
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    assert!(notes_of(&talk.heard()).is_empty(), "and the end of the turn does not say it either");
    talk.later(Duration::from_millis(1600));
    talk.ev(Ev::Tick);
    talk.ev(Ev::CommandsEnded { found: 0 });
    let words = "The command goes on. It was moved to the background. Ask Claude Code to end it, or close this Thread.";
    assert_eq!(notes_of(&talk.heard()), [(words.to_string(), false)], "the end found nothing, so the card's words are said, once");
}

#[test]
fn the_window_is_told_whether_the_agent_takes_a_message_into_the_turn_and_its_send_now_tip_follows() {
    let hello = || chat::Event::Hello { who: "Claude Code".into(), cwd: "/work/project".into(), ready: true, session: Some("s1".into()) };
    // An agent that says it does is told to the window once it is up, and the strip's Send now has no tip that says it starts a new turn.
    let mut talk = at_work(says_it_steers());
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::TakesInTurn { can: true })), "{told:?}");
    let mut log = chat::ChatLog::default();
    log_of(told, &mut log);
    log.apply(hello());
    assert!(log.takes_in_turn);
    assert_eq!(log.send_now_tip(), None);
    // What the agent can do is no part of what was said: a session that is told again from its beginning does not take it back.
    log.apply(chat::Event::Reset);
    assert!(log.takes_in_turn);
    assert_eq!(log.send_now_tip(), None);
    // A window that comes later is told it again.
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert!(again.iter().any(|event| matches!(event, chat::Event::TakesInTurn { can: true })), "{again:?}");

    // An agent that does not say so keeps the honest line: Send now stops the turn and starts the message as a new one.
    let mut other = at_work(None);
    let told = other.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::TakesInTurn { .. })), "an agent that says nothing is told as saying nothing: {told:?}");
    let mut log = chat::ChatLog::default();
    log_of(told, &mut log);
    log.apply(hello());
    assert!(!log.takes_in_turn);
    assert_eq!(log.send_now_tip(), Some(crate::vendors::SEND_NOW_NEW_TURN_TIP));
    // And a log that was told nothing is as it was: the tip comes from the name, as for Codex and omp.
    let mut plain = chat::ChatLog::default();
    plain.apply(hello());
    assert_eq!(plain.send_now_tip(), Some(crate::vendors::SEND_NOW_NEW_TURN_TIP));
    let mut codex = chat::ChatLog::default();
    codex.apply(chat::Event::Hello { who: "Codex 0.157.0".into(), cwd: "/work/project".into(), ready: true, session: None });
    assert_eq!(codex.send_now_tip(), None);
}

/// The hidden one-off session of a question that Cursio asks for itself is offered no built-in tool (`src/acp/write/`, C48), and the Thread never
/// is told that: it is the person's own session, with its tools and the person's rules, hooks, plugins and sign-in.
#[test]
fn the_threads_own_session_asks_for_all_of_the_persons_settings_and_says_nothing_of_them() {
    for top_meta in [None, says_it_steers()] {
        let talk = at_work(top_meta);
        let new: Vec<&Value> = talk.sent.iter().filter(|line| line["method"] == "session/new").collect();
        assert_eq!(new.len(), 1, "{:?}", talk.sent);
        assert!(new[0]["params"].get("_meta").is_none(), "{}", new[0]);
        assert!(!new[0].to_string().contains("settingSources"), "{}", new[0]);
        assert!(!new[0].to_string().contains("claudeCode"), "{}", new[0]);
    }
}
