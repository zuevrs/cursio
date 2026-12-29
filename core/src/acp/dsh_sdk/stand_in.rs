//! The stand-in for dsh's server, and the rig that joins it to the bridge the way the program's two threads join them: a script says what the server answers, and nothing is run, no program and no
//! network.
//!
//! The rig keeps the two directions of the real pipe: what the engine says goes through the bridge's `hear_engine` and out to the server, what the server says goes through `hear_server`, and the lines that
//! the reader of the bridge says back to the server (an answer to what it asked, a refusal) go through the writer again, as they do in the program (`cli::start_agent_logged`: `Replies` feeds the same
//! channel that the engine's lines go by).

use super::*;
use std::collections::VecDeque;

/// What the server answers to a request of the bridge's.
pub(in crate::acp) enum Reply {
    Result(Value),
    Failure(i64, &'static str),
    /// Nothing at all: the request is never answered.
    Silence,
}

/// The stand-in server: it records every line the bridge writes and answers each request from the script (an empty result where the script has nothing).
#[derive(Default)]
pub(in crate::acp) struct Server {
    /// What the bridge wrote, parsed, in the order it wrote it.
    pub(in crate::acp) heard: Vec<Value>,
    /// Lines of the bridge that were not JSON.
    pub(in crate::acp) not_json: Vec<String>,
    answers: HashMap<String, VecDeque<Reply>>,
    receipts: u64,
}

impl Server {
    pub(in crate::acp) fn new() -> Server {
        Server::default()
    }

    /// What the next request of this method is answered with, in place of the usual answer.
    pub(in crate::acp) fn answer(mut self, method: &str, reply: Reply) -> Server {
        self.answers.entry(method.to_string()).or_default().push_back(reply);
        self
    }

    /// What the bridge wrote: the lines the server says in answer, in order.
    pub(in crate::acp) fn hears(&mut self, line: &str) -> Vec<String> {
        let Ok(frame) = serde_json::from_str::<Value>(line) else {
            self.not_json.push(line.to_string());
            return Vec::new();
        };
        self.heard.push(frame.clone());
        let (Some(id), Some(method)) = (frame.get("id"), frame.get("method").and_then(Value::as_str)) else { return Vec::new() };
        let mut said = Vec::new();
        let reply = self.answers.get_mut(method).and_then(VecDeque::pop_front).unwrap_or_else(|| self.usual(method));
        match reply {
            Reply::Result(result) => said.push(json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()),
            Reply::Failure(code, message) => said.push(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}).to_string()),
            Reply::Silence => {}
        }
        said
    }

    /// What the server answers where the script does not say: `{}`, and for a message a receipt that names it (`m1`, `m2`...). A query is answered `{}` too, which the bridge reads as a command that ended well: the
    /// answer that the pages give is `{kind, execution: {commandId, result}}` (`commands::ended`), and a test that cares says it by `answer`.
    fn usual(&mut self, method: &str) -> Reply {
        match method {
            "session/prompt" => {
                self.receipts += 1;
                Reply::Result(json!({"messageId": format!("m{}", self.receipts)}))
            }
            "initialize" | "session/resume" | "shutdown" | "session/working-directory/set" | "session/query" => Reply::Result(json!({})),
            _ => Reply::Failure(-32601, "method not found"),
        }
    }

    /// The methods that the bridge wrote, in order (an answer has none).
    pub(in crate::acp) fn methods(&self) -> Vec<String> {
        self.heard.iter().filter_map(|frame| frame.get("method").and_then(Value::as_str)).map(str::to_string).collect()
    }

    /// The parameters of every request of a method that the bridge wrote.
    pub(in crate::acp) fn params_of(&self, method: &str) -> Vec<Value> {
        self.heard.iter().filter(|frame| frame.get("method").and_then(Value::as_str) == Some(method)).map(|frame| frame.get("params").cloned().unwrap_or(Value::Null)).collect()
    }

    /// The answers that the bridge wrote to what the server asked it (`id` and `result` or `error`, no method).
    pub(in crate::acp) fn answers_heard(&self) -> Vec<Value> {
        self.heard.iter().filter(|frame| frame.get("method").is_none() && frame.get("id").is_some()).cloned().collect()
    }

    /// The lines that the bridge wrote as queries (`session/query`), in order: what the server was asked to run as a command of its own.
    pub(in crate::acp) fn queries(&self) -> Vec<String> {
        self.params_of(wire::QUERY).iter().map(|params| params.pointer("/contentBlocks/0/text").and_then(Value::as_str).unwrap_or_default().to_string()).collect()
    }

    /// The id of the request that carried the first query, for a test that answers it by hand.
    pub(in crate::acp) fn first_query_id(&self) -> Option<u64> {
        self.heard.iter().find(|frame| frame.get("method").and_then(Value::as_str) == Some(wire::QUERY)).and_then(|frame| frame.get("id")).and_then(Value::as_u64)
    }
}

/// The bridge, a stand-in server and what the engine was told, joined as the program joins them.
pub(in crate::acp) struct Rig {
    pub(in crate::acp) bridge: DshSdkBridge,
    pub(in crate::acp) server: Server,
    /// What the engine was told, in order.
    pub(in crate::acp) told: Vec<Message>,
}

impl Rig {
    pub(in crate::acp) fn new(server: Server) -> Rig {
        Rig { bridge: DshSdkBridge::new(), server, told: Vec::new() }
    }

    /// The engine says a line (a request or a notice of ACP).
    pub(in crate::acp) fn engine(&mut self, line: &str) -> &mut Rig {
        let (to_server, to_engine) = self.bridge.hear_engine(line);
        self.told.extend(to_engine);
        self.carry(to_server);
        self
    }

    /// The server says a line on its own (an event of a turn, a request of its own, a line that is none).
    pub(in crate::acp) fn server_says(&mut self, line: &str) -> &mut Rig {
        self.read(line);
        self
    }

    /// The input of the bridge is shut: what it says last goes to the server.
    pub(in crate::acp) fn close(&mut self) -> &mut Rig {
        let last = self.bridge.on_input_closed();
        self.carry(last);
        self
    }

    /// The reader of the bridge hears a line; what it says back goes through the writer, and what the server says to that is heard in turn.
    fn read(&mut self, line: &str) {
        let (replies, to_engine) = self.bridge.hear_server(line);
        self.told.extend(to_engine);
        for reply in replies {
            let (to_server, to_engine) = self.bridge.hear_engine(&reply);
            self.told.extend(to_engine);
            self.carry(to_server);
        }
    }

    /// Lines for the server are written to it; what it answers is heard, and so on until it has nothing more to say.
    fn carry(&mut self, lines: Vec<String>) {
        let mut queue: VecDeque<String> = lines.into();
        while let Some(line) = queue.pop_front() {
            for said in self.server.hears(&line) {
                let (replies, to_engine) = self.bridge.hear_server(&said);
                self.told.extend(to_engine);
                for reply in replies {
                    let (to_server, to_engine) = self.bridge.hear_engine(&reply);
                    self.told.extend(to_engine);
                    queue.extend(to_server);
                }
            }
        }
    }

    /// What the engine was told, but for the two notices of a second start (`RESTARTING`, `OPEN`): a bridge that was begun again after a Stop says that it starts and that its server is open, and neither is a
    /// part of the conversation, which is what a test of a begun-again bridge means when it says that nothing is told.
    pub(in crate::acp) fn told_but_restart(&self) -> Vec<&Message> {
        self.told.iter().filter(|message| !matches!(message, Message::Notice { method, .. } if method == RESTARTING || method == OPEN)).collect()
    }

    /// The `update` of each `session/update` that the engine was told, in order.
    pub(in crate::acp) fn updates(&self) -> Vec<Value> {
        self.told
            .iter()
            .filter_map(|message| match message {
                Message::Notice { method, params } if method == "session/update" => params.get("update").cloned(),
                _ => None,
            })
            .collect()
    }

    /// The updates of one kind (`agent_message_chunk`, `tool_call`...).
    pub(in crate::acp) fn updates_of(&self, kind: &str) -> Vec<Value> {
        self.updates().into_iter().filter(|update| update.get("sessionUpdate").and_then(Value::as_str) == Some(kind)).collect()
    }

    /// The answers to the engine's requests, by the id of the request: `Ok(result)` or `Err(message)`.
    pub(in crate::acp) fn responses(&self) -> Vec<(Value, Result<Value, String>)> {
        self.told
            .iter()
            .filter_map(|message| match message {
                Message::Response { id, result } => Some((id.clone(), result.clone().map_err(|failure| failure.message))),
                _ => None,
            })
            .collect()
    }

    /// The answer to the request that has this id, where the engine has one.
    pub(in crate::acp) fn response_to(&self, id: u64) -> Option<Result<Value, String>> {
        self.responses().into_iter().find(|(said, _)| said.as_u64() == Some(id)).map(|(_, result)| result)
    }

    /// The requests that the bridge made of the engine (a card to answer).
    pub(in crate::acp) fn asked_of_engine(&self) -> Vec<(Value, String, Value)> {
        self.told
            .iter()
            .filter_map(|message| match message {
                Message::Request { id, method, params } => Some((id.clone(), method.clone(), params.clone())),
                _ => None,
            })
            .collect()
    }

    /// The notices that the engine was told, by method.
    pub(in crate::acp) fn notices_of(&self, method: &str) -> Vec<Value> {
        self.told
            .iter()
            .filter_map(|message| match message {
                Message::Notice { method: said, params } if said == method => Some(params.clone()),
                _ => None,
            })
            .collect()
    }

    /// Forgets what the engine was told, to ask what comes next.
    pub(in crate::acp) fn forget(&mut self) {
        self.told.clear();
    }
}

// What the engine says, as lines of ACP.

pub(in crate::acp) fn engine_request(id: u64, method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

pub(in crate::acp) fn engine_notice(method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "method": method, "params": params}).to_string()
}

pub(in crate::acp) fn initialize_request(id: u64) -> String {
    engine_request(id, "initialize", json!({"protocolVersion": 1, "clientCapabilities": {}}))
}

pub(in crate::acp) fn new_session_request(id: u64, folder: &str) -> String {
    engine_request(id, "session/new", json!({"cwd": folder, "mcpServers": []}))
}

pub(in crate::acp) fn resume_request(id: u64, session: &str, folder: &str) -> String {
    engine_request(id, "session/resume", json!({"sessionId": session, "cwd": folder, "mcpServers": []}))
}

pub(in crate::acp) fn prompt_request(id: u64, session: &str, words: &str) -> String {
    engine_request(id, "session/prompt", json!({"sessionId": session, "prompt": [{"type": "text", "text": words}]}))
}

pub(in crate::acp) fn cancel_notice(session: &str) -> String {
    engine_notice("session/cancel", json!({"sessionId": session}))
}

// What the server says, as lines of its wire.

/// An event of a session of the runtime.
pub(in crate::acp) fn event(session: &str, kind: &str, data: Value) -> String {
    json!({"jsonrpc": "2.0", "method": "session.event", "params": {"sessionId": session, "event": {"type": kind, "data": data}}}).to_string()
}

/// A notice of the server.
pub(in crate::acp) fn server_notice(method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "method": method, "params": params}).to_string()
}

/// A request of the server's own to the client.
pub(in crate::acp) fn server_request(id: Value, method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

/// The end of a turn, with the kind that the server gives for its reason.
pub(in crate::acp) fn turn_end(session: &str, kind: &str) -> String {
    event(session, "turn/end", json!({"reason": {"kind": kind}}))
}

/// The message of the model: its words.
pub(in crate::acp) fn assistant_says(session: &str, id: &str, words: &str) -> String {
    event(session, "assistant/message", json!({"message": {"id": id, "role": "assistant", "content": [{"type": "text", "text": words}]}}))
}

/// The person's own message, entering a step.
pub(in crate::acp) fn user_message(session: &str, id: &str, words: &str) -> String {
    event(session, "user/message", json!({"id": id, "message": {"role": "user", "content": [{"type": "text", "text": words}], "source": {"kind": "user"}}}))
}

/// The review of a plan that `exit_plan_mode` asks for: a question with one question in it, whose intent says it is the review of a plan (`approve` is the label that approves it), and whose detail is the plan.
pub(in crate::acp) fn plan_review(id: Value, request: &str, call: &str, plan: &str, approve: &str, others: &[&str]) -> String {
    let mut options = vec![json!({"label": approve})];
    options.extend(others.iter().map(|label| json!({"label": label})));
    server_request(
        id,
        "user-question/ask",
        json!({
            "requestId": request,
            "questions": [{
                "id": "q-plan",
                "question": "Ready to leave plan mode?",
                "detail": plan,
                "options": options,
                "intent": {"kind": "plan-review", "approve": approve, "callId": call},
            }],
        }),
    )
}

/// The folder of the Thread in the tests, as the engine says it in `session/new`.
pub(in crate::acp) const FOLDER: &str = "/work/project";

/// A bridge that has opened a new session and is ready for a message: the id of the session that the engine was given, and the rig.
pub(in crate::acp) fn open_rig(server: Server) -> (Rig, String) {
    let mut rig = Rig::new(server);
    rig.engine(&initialize_request(1));
    rig.engine(&new_session_request(2, FOLDER));
    let session = rig.response_to(2).expect("the engine is given its session").expect("a session is made").get("sessionId").and_then(Value::as_str).expect("the session has an id").to_string();
    (rig, session)
}
