//! A stand-in for `pi --mode rpc`, in the test process: it answers the commands that the bridge writes with the records that pi's documentation of its RPC mode gives for them
//! (`response` with the command, `success`, `data` or `error`, and the `id` of the command), and says the events of a run only when a test plays them, one record after another,
//! as the frames of a script. No real pi runs, no network is used, and nothing is read from pi's folders.
//!
//! `Rig` joins the stand-in, the bridge and a real engine of a Thread (`Talk`) as `cursio acp` joins them with pipes: what the engine sends goes through the bridge, what the bridge
//! writes for pi is read by the stand-in, and what pi says (an answer, a frame of the script) goes through the bridge to the engine.

use super::*;
use crate::acp::tests::{Talk, chatty};
use std::collections::{HashMap, HashSet};

/// The model that the stand-in has on at first.
pub(super) fn model(provider: &str, id: &str, name: &str, reasoning: bool) -> Value {
    json!({"provider": provider, "id": id, "name": name, "reasoning": reasoning, "contextWindow": 200000, "maxTokens": 8192})
}

/// The id of the session that the stand-in is in after a `clone`: pi makes one of its own.
pub(super) const CLONED: &str = "c10e0000-1111-4222-8333-444444444444";

/// The id of the session that the stand-in is in after a `fork`: not the one that `clone` makes, so that a test sees which of the two pi was asked.
pub(super) const FORKED: &str = "f0e50000-1111-4222-8333-444444444444";

/// The `entryId` that `get_fork_messages` gives the message of the person that stands `at`-th in its list (from 0): eight hex digits as pi's are, and told apart by their place.
pub(super) fn entry_of(at: usize) -> String {
    format!("{:08x}", 0xa8815d42_u32 + at as u32)
}

/// What a `get_commands` of pi answers: an extension's command, a prompt template and a skill.
pub(super) fn commands() -> Vec<Value> {
    vec![
        json!({"name": "review", "description": "Review the staged changes", "source": "prompt", "location": "user"}),
        json!({"name": "skill:deploy", "description": "Deploy the project", "source": "skill", "location": "project"}),
        json!({"name": "stats", "source": "extension", "location": "user"}),
    ]
}

pub(super) struct StandIn {
    /// Every command that it was written, in order, as JSON.
    pub received: Vec<Value>,
    pub session: String,
    pub model: Value,
    pub models: Vec<Value>,
    pub thinking: String,
    pub commands: Vec<Value>,
    /// What it says to a `prompt`: `started`, `queued` or `handled`; none leaves `data` out, as an older pi does.
    pub disposition: Option<&'static str>,
    /// What `get_state` says of a run: at work, compacting, how many messages wait.
    pub streaming: bool,
    pub compacting: bool,
    pub pending: u64,
    /// The commands that it answers with a failure, and the words of it.
    pub refuses: HashMap<String, String>,
    /// The commands that it never answers.
    pub ignores: HashSet<String>,
    /// The name of the session that `get_state` gives.
    pub name: Option<String>,
    /// What `get_messages` gives: the messages of the session, as pi keeps them.
    pub history: Vec<Value>,
    /// The messages that were steered and that pi has not taken in: `clear_queue` gives them back.
    pub held: Vec<String>,
    /// What `get_state` says of how many messages the session holds, and of whether it compacts by itself.
    pub message_count: u64,
    pub auto_compaction: bool,
    /// What `get_session_stats` gives where a test sets it; else a full answer.
    pub stats: Option<Value>,
    /// The messages of the person that pi compacted away: they are no longer in `get_messages` and are still on the branch, so `get_fork_messages` lists them before the others.
    pub compacted_away: Vec<String>,
    /// The commands that an extension cancels: pi answers them with `cancelled: true` and does nothing.
    pub cancels: HashSet<String>,
}

impl StandIn {
    pub(super) fn new() -> StandIn {
        let on = model("anthropic", "claude-sonnet-4-5", "Claude Sonnet 4.5", true);
        StandIn {
            received: Vec::new(),
            session: "11111111-2222-3333-4444-555555555555".to_string(),
            models: vec![on.clone(), model("openai", "gpt-5.2", "GPT-5.2", true), model("openrouter", "vendor/plain", "Plain", false)],
            model: on,
            thinking: "medium".to_string(),
            commands: commands(),
            disposition: Some("started"),
            streaming: false,
            compacting: false,
            pending: 0,
            refuses: HashMap::new(),
            ignores: HashSet::new(),
            name: None,
            history: Vec::new(),
            held: Vec::new(),
            message_count: 0,
            auto_compaction: true,
            stats: None,
            compacted_away: Vec::new(),
            cancels: HashSet::new(),
        }
    }

    /// The messages of the person on the branch that `get_fork_messages` lists, in order: those that were compacted away, then those of the history that have words, each with its place in the
    /// history where it has one.
    fn people(&self) -> Vec<(Option<usize>, String)> {
        let away = self.compacted_away.iter().map(|text| (None, text.clone()));
        let kept = self.history.iter().enumerate().filter_map(|(at, message)| people_words(message).map(|text| (Some(at), text)));
        away.chain(kept).collect()
    }

    fn state(&self) -> Value {
        let mut state = json!({
            "model": self.model,
            "thinkingLevel": self.thinking,
            "isStreaming": self.streaming,
            "isCompacting": self.compacting,
            "steeringMode": "one-at-a-time",
            "followUpMode": "one-at-a-time",
            "sessionFile": format!("/pi/sessions/--work--/2026-12-06T10-00-00_{}.jsonl", self.session),
            "sessionId": self.session,
            "autoCompactionEnabled": self.auto_compaction,
            "messageCount": self.message_count,
            "pendingMessageCount": self.pending,
        });
        if let Some(name) = &self.name {
            state["sessionName"] = json!(name);
        }
        state
    }

    /// The records that it writes in answer to a command.
    pub(super) fn answer(&mut self, command: &Value) -> Vec<Value> {
        self.received.push(command.clone());
        let kind = command["type"].as_str().unwrap_or_default().to_string();
        // The answer of a person to a dialog is a command that pi does not answer in its turn: the run goes on.
        if self.ignores.contains(&kind) || kind == "extension_ui_response" {
            return Vec::new();
        }
        let mut response = json!({"type": "response", "command": kind, "success": true});
        if let Some(id) = command.get("id") {
            response["id"] = id.clone();
        }
        if let Some(why) = self.refuses.get(&kind) {
            response["success"] = json!(false);
            response["error"] = json!(why);
            return vec![response];
        }
        let data = match kind.as_str() {
            "get_state" => Some(self.state()),
            "get_available_models" => Some(json!({"models": self.models})),
            "get_commands" => Some(json!({"commands": self.commands})),
            // The levels that the model on takes, in pi's own words: fewer than the six that `--thinking` names, so that a test sees the bridge take pi's list and not its own.
            "get_available_thinking_levels" => Some(json!({"levels": if self.model["reasoning"] == true { json!(["off", "low", "medium", "high"]) } else { json!(["off"]) }})),
            "get_messages" => Some(json!({"messages": self.history})),
            "get_session_stats" => Some(self.stats.clone().unwrap_or_else(|| {
                json!({
                    "sessionFile": "/pi/sessions/s.jsonl",
                    "sessionId": self.session,
                    "userMessages": 1,
                    "assistantMessages": 1,
                    "toolCalls": 0,
                    "totalMessages": 2,
                    "tokens": {"input": 1200, "output": 300, "cacheRead": 0, "cacheWrite": 0, "total": 1500},
                    "cost": 0.0123,
                    "contextUsage": {"tokens": 1500, "contextWindow": 200000, "percent": 0.75},
                })
            })),
            "prompt" => self.disposition.map(|disposition| json!({"disposition": disposition})),
            "set_model" => {
                // pi finds the model by the provider and the id exactly as its list gave them: a model that the list gives no provider is found by naming none.
                let (provider, id) = (command.get("provider"), command["modelId"].as_str().unwrap_or_default());
                match self.models.iter().find(|model| model.get("provider") == provider && model["id"] == id).cloned() {
                    Some(found) => {
                        self.model = found.clone();
                        Some(found)
                    }
                    None => {
                        response["success"] = json!(false);
                        response["error"] = json!(format!("Model not found: {}/{id}", provider.and_then(Value::as_str).unwrap_or_default()));
                        None
                    }
                }
            }
            "set_thinking_level" => {
                // A model that does not reason is left at off, as pi brings a level to what the model can do.
                let asked = command["level"].as_str().unwrap_or_default().to_string();
                self.thinking = if self.model["reasoning"] == true { asked } else { "off".to_string() };
                None
            }
            "clear_queue" => {
                self.pending = 0;
                Some(json!({"steering": std::mem::take(&mut self.held), "followUp": []}))
            }
            "compact" => Some(json!({"summary": "Earlier work, in short.", "firstKeptEntryId": "e9", "tokensBefore": 61234})),
            "new_session" | "switch_session" => {
                if kind == "new_session" {
                    self.session = "99999999-8888-7777-6666-555555555555".to_string();
                } else if let Some(file) = command["sessionPath"].as_str() {
                    let stem = file.rsplit('/').next().unwrap_or(file).trim_end_matches(".jsonl");
                    self.session = stem.rsplit('_').next().unwrap_or(stem).to_string();
                }
                Some(json!({"cancelled": false}))
            }
            // `clone` makes a session of the one pi is in and goes to it: the id is the new session's, and the old file is left as it was.
            "clone" => {
                self.session = CLONED.to_string();
                Some(json!({"cancelled": false}))
            }
            // The messages of the person on the branch, each with the id that `fork` takes and its exact words.
            "get_fork_messages" => {
                let people: Vec<Value> = self.people().into_iter().enumerate().map(|(at, (_, text))| json!({"entryId": entry_of(at), "text": text})).collect();
                Some(json!({"messages": people}))
            }
            // `fork` goes before a message of the person: pi makes a session of what came before that message and goes to it (a new id, the old file kept) and gives the words of the message back,
            // for the person to say again or change. An id that names no message is refused, and an extension may cancel it.
            "fork" => {
                let entry = command["entryId"].as_str().unwrap_or_default().to_string();
                match self.people().into_iter().enumerate().find(|(at, _)| entry_of(*at) == entry) {
                    None => {
                        response["success"] = json!(false);
                        response["error"] = json!("Invalid entry ID for forking");
                        None
                    }
                    Some(_) if self.cancels.contains("fork") => Some(json!({"cancelled": true})),
                    Some((_, (place, text))) => {
                        self.history.truncate(place.unwrap_or(0));
                        self.session = FORKED.to_string();
                        Some(json!({"cancelled": false, "text": text}))
                    }
                }
            }
            "steer" => {
                self.held.push(command["message"].as_str().unwrap_or_default().to_string());
                None
            }
            "set_session_name" => {
                self.name = command["name"].as_str().map(str::to_string);
                None
            }
            // pi writes the file where it was told to, and says where; with no place given it chooses its own.
            "export_html" => Some(json!({"path": command["outputPath"].as_str().unwrap_or("/pi/exports/pi-session-default.html")})),
            "set_auto_compaction" => {
                self.auto_compaction = command["enabled"].as_bool().unwrap_or(true);
                None
            }
            "follow_up" | "abort" | "abort_compaction" | "abort_retry" => None,
            other => {
                response["success"] = json!(false);
                response["error"] = json!(format!("Unknown command: {other}"));
                None
            }
        };
        if let Some(data) = data {
            response["data"] = data;
        }
        vec![response]
    }

    /// What pi is doing, from the records it has said: `get_state` tells it.
    fn note(&mut self, record: &Value) {
        match record["type"].as_str() {
            Some("agent_start") => self.streaming = true,
            // pi is not at work when it says that the run ended, whether or not it goes on to say that it settled.
            Some("agent_end" | "agent_settled") => self.streaming = false,
            Some("compaction_start" | "auto_compaction_start") => self.compacting = true,
            Some("compaction_end" | "auto_compaction_end") => self.compacting = false,
            _ => {}
        }
    }
}

/// A Thread of pi on the road of its own protocol, with the stand-in at the other end of the bridge.
pub(super) struct Rig {
    pub talk: Talk,
    pub bridge: PiRpcBridge,
    pub pi: StandIn,
    /// The line that the program is started with.
    pub command: Vec<String>,
    /// How many of the lines that the engine sent the bridge has been given.
    served: usize,
    /// What the bridge wrote to pi, in order, as JSON.
    pub wrote: Vec<Value>,
    /// What pi said, in order: the answers of the stand-in and the frames that a test played.
    pub said: Vec<Value>,
}

impl Rig {
    /// A Thread that is begun with `prompt` (none begins with nothing to say), over `pi --mode rpc`.
    pub(super) fn new(prompt: Option<&str>) -> Rig {
        let command: Vec<String> = ["pi", "--mode", "rpc"].iter().map(|word| word.to_string()).collect();
        let talk = Talk::new(Options { command: command.clone(), prompt: prompt.map(str::to_string), ..chatty() });
        Rig { talk, bridge: PiRpcBridge::for_command(&command), pi: StandIn::new(), command, served: 0, wrote: Vec::new(), said: Vec::new() }
    }

    /// A Thread that is begun as a fork of the session `source` (`--fork`), over `pi --mode rpc`.
    pub(super) fn forking(source: &str) -> Rig {
        let command: Vec<String> = ["pi", "--mode", "rpc"].iter().map(|word| word.to_string()).collect();
        let talk = Talk::new(Options { command: command.clone(), fork: Some(source.to_string()), ..chatty() });
        Rig { talk, bridge: PiRpcBridge::for_command(&command), pi: StandIn::new(), command, served: 0, wrote: Vec::new(), said: Vec::new() }
    }

    /// A Thread that is begun as a fork of the session `source` at the answer that `point` names (`--fork-point`), over `pi --mode rpc`.
    pub(super) fn forking_at(source: &str, point: ForkPoint) -> Rig {
        let command: Vec<String> = ["pi", "--mode", "rpc"].iter().map(|word| word.to_string()).collect();
        let talk = Talk::new(Options { command: command.clone(), fork: Some(source.to_string()), fork_at: Some(point), ..chatty() });
        Rig { talk, bridge: PiRpcBridge::for_command(&command), pi: StandIn::new(), command, served: 0, wrote: Vec::new(), said: Vec::new() }
    }

    /// A side, held to the mode that only reads (`--side mode=plan`), over the line `command` of pi: begun as a fork of the session `source`, or (none) in a session of its own, as a review is.
    pub(super) fn side(source: Option<&str>, command: &[&str]) -> Rig {
        let command: Vec<String> = command.iter().map(|word| word.to_string()).collect();
        let talk = Talk::new(Options { command: command.clone(), fork: source.map(str::to_string), side: Some(("mode".to_string(), "plan".to_string())), ..chatty() });
        Rig { talk, bridge: PiRpcBridge::for_command(&command), pi: StandIn::new(), command, served: 0, wrote: Vec::new(), said: Vec::new() }
    }

    /// The program is begun again (a sign-in ended, the Thread woke): a new bridge and a new pi, as every spawn has.
    pub(super) fn begin_again(&mut self) {
        self.bridge = PiRpcBridge::for_command(&self.command);
        self.pi = StandIn::new();
    }

    /// Up to the point where the session is open and the Thread can be asked something (and, with a prompt, the prompt is on its way).
    pub(super) fn up(&mut self) {
        self.talk.ev(Ev::Start);
        self.serve();
    }

    /// Hands the bridge what the engine has sent since the last time, and what that brings, until nothing more is said.
    pub(super) fn serve(&mut self) {
        while self.served < self.talk.sent.len() {
            let line = self.talk.sent[self.served].to_string();
            self.served += 1;
            self.engine_says(&line);
        }
    }

    /// One line from the engine, as the writer of the program hands it to the bridge.
    pub(super) fn engine_says(&mut self, line: &str) {
        let (for_pi, for_engine) = self.bridge.from_engine(line);
        for message in for_engine {
            self.talk.ev(Ev::Agent(message));
        }
        for command in for_pi {
            self.pi_hears(&command);
        }
    }

    /// One line that the bridge wrote for pi: the stand-in answers it.
    pub(super) fn pi_hears(&mut self, command: &str) {
        let value: Value = serde_json::from_str(command).unwrap_or_else(|why| panic!("a command of pi's is a line of JSON ({why}): {command}"));
        assert!(value.get("jsonrpc").is_none(), "a line of the engine reached pi as it was: {command}");
        self.wrote.push(value.clone());
        for record in self.pi.answer(&value) {
            self.record(record);
        }
    }

    /// One record that pi writes, as the reader of the program hands it to the bridge (and what the bridge wants written for pi goes back the way a reply does).
    pub(super) fn record(&mut self, record: Value) {
        self.pi.note(&record);
        self.said.push(record.clone());
        self.line(&record.to_string());
    }

    /// A line that pi writes, whatever it is.
    pub(super) fn line(&mut self, line: &str) {
        if let Some((replies, messages)) = self.bridge.from_pi(line) {
            for reply in replies {
                self.engine_says(&reply);
            }
            for message in messages {
                self.talk.ev(Ev::Agent(message));
            }
        } else {
            self.talk.ev(Ev::Noise(line.to_string()));
        }
        self.serve();
    }

    /// The frames of a script, one after another.
    pub(super) fn play(&mut self, records: &[Value]) {
        for record in records {
            self.record(record.clone());
        }
    }

    /// The commands that were written for pi, of one kind.
    pub(super) fn commands_of(&self, kind: &str) -> Vec<Value> {
        self.wrote.iter().filter(|command| command["type"] == kind).cloned().collect()
    }

    /// The kinds of the commands that were written for pi, in order.
    pub(super) fn kinds(&self) -> Vec<String> {
        self.wrote.iter().map(|command| command["type"].as_str().unwrap_or_default().to_string()).collect()
    }
}

/// The bridge and the stand-in, with no engine: what the engine says is written by the test (`asks`), and what the bridge says to the engine is kept to be looked at (`heard`).
pub(super) struct Wire {
    pub bridge: PiRpcBridge,
    pub pi: StandIn,
    /// What the bridge wrote for pi, in order.
    pub wrote: Vec<Value>,
    /// What the bridge said to the engine since it was last taken.
    pub heard: Vec<Message>,
    /// Everything that the bridge said to the engine, never taken.
    pub kept: Vec<Message>,
}

impl Wire {
    pub(super) fn new() -> Wire {
        Wire { bridge: PiRpcBridge::new(), pi: StandIn::new(), wrote: Vec::new(), heard: Vec::new(), kept: Vec::new() }
    }

    /// A wire whose program was started in a session (`--session ID`), as a Thread that goes back to a session starts it: a request to go to that session is no switch.
    pub(super) fn started_in(session: &str) -> Wire {
        let mut wire = Wire::new();
        wire.bridge = PiRpcBridge::for_command(&["pi", "--mode", "rpc", "--session", session].map(String::from));
        wire
    }

    /// A bridge whose session is open (request 2), with nothing left unread.
    pub(super) fn open() -> Wire {
        let mut wire = Wire::new();
        wire.asks(1, "initialize", json!({"protocolVersion": 1}));
        wire.asks(2, "session/new", json!({"cwd": "/work", "mcpServers": []}));
        assert!(answer_to(&wire.heard, 2).is_some_and(|result| result.is_ok()), "the session opens: {:?}", wire.heard);
        wire.heard.clear();
        wire.wrote.clear();
        wire.pi.received.clear();
        wire
    }

    /// A request of the engine's.
    pub(super) fn asks(&mut self, id: u64, method: &str, params: Value) {
        let line = engine_request(id, method, params);
        self.engine_line(&line);
    }

    /// The engine's request for a prompt, with these words.
    pub(super) fn prompts(&mut self, id: u64, words: &str) {
        self.asks(id, "session/prompt", json!({"sessionId": "s", "prompt": [{"type": "text", "text": words}]}));
    }

    pub(super) fn engine_line(&mut self, line: &str) {
        let (to_pi, to_engine) = self.bridge.from_engine(line);
        self.kept.extend(to_engine.iter().cloned());
        self.heard.extend(to_engine);
        for command in to_pi {
            self.pi_hears(&command);
        }
    }

    fn pi_hears(&mut self, command: &str) {
        let value: Value = serde_json::from_str(command).unwrap_or_else(|why| panic!("a command of pi's is a line of JSON ({why}): {command}"));
        self.wrote.push(value.clone());
        for record in self.pi.answer(&value) {
            self.pi_says(record);
        }
    }

    /// A record that pi writes.
    pub(super) fn pi_says(&mut self, record: Value) {
        self.pi.note(&record);
        self.line(&record.to_string());
    }

    /// A line that pi writes, whatever it is; true where the bridge took it for a record.
    pub(super) fn line(&mut self, line: &str) -> bool {
        match self.bridge.from_pi(line) {
            Some((replies, messages)) => {
                self.kept.extend(messages.iter().cloned());
                self.heard.extend(messages);
                for reply in replies {
                    self.engine_line(&reply);
                }
                true
            }
            None => false,
        }
    }

    pub(super) fn play(&mut self, records: &[Value]) {
        for record in records {
            self.pi_says(record.clone());
        }
    }

    /// pi answers now the last command of this kind that it was not answering (`pi.ignores`), and answers every command of that kind from here on, as it does the records it says on its own.
    pub(super) fn answer_late(&mut self, kind: &str) {
        self.pi.ignores.remove(kind);
        let command = self.wrote.iter().rev().find(|command| command["type"] == kind).cloned().unwrap_or_else(|| panic!("a {kind} was written"));
        for record in self.pi.answer(&command) {
            self.pi_says(record);
        }
    }

    /// What the bridge said to the engine, taken.
    pub(super) fn take(&mut self) -> Vec<Message> {
        std::mem::take(&mut self.heard)
    }

    /// The updates of the session that the bridge said, taken.
    pub(super) fn updates(&mut self) -> Vec<Value> {
        updates(&self.take())
    }

    /// The kinds of the commands that were written for pi, in order.
    pub(super) fn kinds(&self) -> Vec<String> {
        self.wrote.iter().map(|command| command["type"].as_str().unwrap_or_default().to_string()).collect()
    }

    /// The answer that the engine was given to its request `id` (the first), whenever it came.
    pub(super) fn answer(&self, id: u64) -> Option<Result<Value, Failure>> {
        answer_to(&self.kept, id)
    }

    /// How many times the engine was answered its request `id`.
    pub(super) fn answers(&self, id: u64) -> usize {
        answers_to(&self.kept, id)
    }

    /// The commands of one kind that were written for pi.
    pub(super) fn commands_of(&self, kind: &str) -> Vec<Value> {
        self.wrote.iter().filter(|command| command["type"] == kind).cloned().collect()
    }
}

/// The `sessionUpdate` word of each update.
pub(super) fn kinds_of(updates: &[Value]) -> Vec<String> {
    updates.iter().map(|update| update["sessionUpdate"].as_str().unwrap_or_default().to_string()).collect()
}

// ---- the frames of a script

pub(super) fn agent_start() -> Value {
    json!({"type": "agent_start"})
}

pub(super) fn text_delta(text: &str) -> Value {
    json!({"type": "message_update", "message": {"role": "assistant"}, "assistantMessageEvent": {"type": "text_delta", "contentIndex": 0, "delta": text}})
}

pub(super) fn thinking_delta(text: &str) -> Value {
    json!({"type": "message_update", "message": {"role": "assistant"}, "assistantMessageEvent": {"type": "thinking_delta", "contentIndex": 0, "delta": text}})
}

/// The end of a run, as pi says it: `agent_end` with its messages, the last one the assistant's with how its call ended.
pub(super) fn agent_end(stop: &str, error: Option<&str>) -> Value {
    let mut last = json!({"role": "assistant", "stopReason": stop, "content": []});
    if let Some(error) = error {
        last["errorMessage"] = json!(error);
    }
    json!({"type": "agent_end", "messages": [{"role": "user", "content": "go"}, last]})
}

pub(super) fn agent_settled() -> Value {
    json!({"type": "agent_settled"})
}

/// A run, from its start to its settle, that says `words` and ends well.
pub(super) fn a_run_saying(words: &str) -> Vec<Value> {
    vec![agent_start(), text_delta(words), agent_end("stop", None), agent_settled()]
}

pub(super) fn tool_start(id: &str, name: &str, args: Value) -> Value {
    json!({"type": "tool_execution_start", "toolCallId": id, "toolName": name, "args": args})
}

pub(super) fn tool_end(id: &str, name: &str, text: &str, is_error: bool) -> Value {
    json!({"type": "tool_execution_end", "toolCallId": id, "toolName": name, "result": {"content": [{"type": "text", "text": text}]}, "isError": is_error})
}

pub(super) fn queue_update(steering: &[&str], follow_up: &[&str]) -> Value {
    json!({"type": "queue_update", "steering": steering, "followUp": follow_up})
}

/// The updates of the session that were in messages for the engine.
pub(super) fn updates(messages: &[Message]) -> Vec<Value> {
    messages
        .iter()
        .filter_map(|message| match message {
            Message::Notice { method, params } if method == "session/update" => Some(params["update"].clone()),
            _ => None,
        })
        .collect()
}

/// What the bridge says to the engine and writes for pi when pi says `record`.
pub(super) fn from_pi(bridge: &mut PiRpcBridge, record: &Value) -> (Vec<Value>, Vec<Message>) {
    let (to_pi, to_engine) = bridge.from_pi(&record.to_string()).expect("a record");
    (to_pi.iter().map(|line| serde_json::from_str(line).expect("JSON")).collect(), to_engine)
}

/// A request of the engine's, as a line. It is built here and not by the engine's own builder (`wire::request`), which holds every line to the schema of the protocol: a Stop is a notice
/// there and a request here (the bridge takes both), and `_session/steering` is no method of the schema.
pub(super) fn engine_request(id: u64, method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

/// What the bridge says to the engine and writes for pi when the engine says `line`.
pub(super) fn from_engine(bridge: &mut PiRpcBridge, line: &str) -> (Vec<Value>, Vec<Message>) {
    let (to_pi, to_engine) = bridge.from_engine(line);
    (to_pi.iter().map(|line| serde_json::from_str(line).expect("JSON")).collect(), to_engine)
}

/// The answer to the request `id`, in the messages for the engine: its result, or its failure.
pub(super) fn answer_to(messages: &[Message], id: u64) -> Option<Result<Value, Failure>> {
    messages.iter().find_map(|message| match message {
        Message::Response { id: said, result } if said == &json!(id) => Some(result.clone()),
        _ => None,
    })
}

/// How many times the request `id` was answered: a request is answered once.
pub(super) fn answers_to(messages: &[Message], id: u64) -> usize {
    messages.iter().filter(|message| matches!(message, Message::Response { id: said, .. } if said == &json!(id))).count()
}
