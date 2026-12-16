//! A synthetic Codex server for one Thread, built from what the public protocol says and from nothing that a real one was asked. It speaks the shapes strictly, and it keeps, to be read afterwards,
//! everything it was asked and everything that a real server would have done in silence: the keys it would have dropped, the call that would have signed in with an API key, who it told a request of its own to.

use super::wire;
use serde_json::{json, Value};
use std::collections::VecDeque;

/// What the server does with a start that it is given.
#[derive(Clone, Debug, PartialEq)]
pub enum StartMode {
    /// Takes the request, answers the offer and says the call started.
    Accepts,
    /// Refuses the request outright (a policy of the Thread, an option that is not allowed).
    Refuses(&'static str),
    /// Takes the request, and then fails to make the call (the answer to a start is made when the request is taken, and not when the call is up).
    FailsAfterAccepting(&'static str),
}

/// What the server does with a stop: the answer to the request and the word that the call closed are two things, and either may come first, or never.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopMode {
    AnswerThenClosed,
    ClosedThenAnswer,
    AnswerOnly,
    ClosedOnly,
    /// Neither: the request is taken and nothing is said of it.
    Silent,
}

#[derive(Clone, Debug)]
pub struct Profile {
    /// What `initialize` answers as `userAgent`: the originator, the version of Codex that is running, the system and the terminal.
    pub user_agent: String,
    pub platform_os: &'static str,
    /// The answer to `account/read`.
    pub account: Value,
    /// The answer to `thread/realtime/listVoices`; none where the server has no such method.
    pub voices: Option<Value>,
    /// The answer to `config/read`; none where the server cannot say.
    pub config: Option<Value>,
    /// The answer to `configRequirements/read`; none where the server has no such method.
    pub requirements: Option<Value>,
    pub start: StartMode,
    pub stop: StopMode,
    /// Whether an API key is in the environment of the server, which a start that names no transport would be signed in with.
    pub api_key_in_environment: bool,
}

/// The version that the synthetic server says it is: no real release has this number, so that nothing that was checked of a real one is taken to be checked of this.
pub const VERSION: &str = "9.9.9-standin";

impl Profile {
    /// A server that is what a call needs: it says it is what the adapter named it, on a Mac, with a ChatGPT sign-in and the voices that a build has.
    pub fn good() -> Profile {
        Profile {
            user_agent: format!("cursio/{VERSION} (Mac OS 26.5.1; arm64) Cursio-standin (cursio; 0.1.0)"),
            platform_os: "macos",
            account: json!({"account": {"type": "chatgpt", "email": "person@example.invalid", "planType": "plus"}, "requiresOpenaiAuth": true}),
            voices: Some(json!({"voices": {"v1": ["juniper", "cove"], "v2": ["alloy", "marin"], "v3": ["juniper", "marin", "cove"], "defaultV1": "cove", "defaultV2": "marin"}})),
            config: Some(json!({"config": {"model": "synthetic", "model_provider": "openai", "forced_login_method": null}, "origins": {}})),
            requirements: Some(json!({"requirements": null})),
            start: StartMode::Accepts,
            stop: StopMode::AnswerThenClosed,
            api_key_in_environment: false,
        }
    }
}

/// The folder that the Thread was started in, as the adapter says it when it resumes the Thread.
pub const CWD: &str = if cfg!(windows) { "C:\\work\\project" } else { "/work/project" };

/// The connection of the adapter, which is the relay's, and the one of another client.
pub const ADAPTER: u32 = 1;
pub const ANOTHER: u32 = 2;

pub struct StandIn {
    pub profile: Profile,
    /// The Thread that the server holds, loaded.
    pub thread: String,
    /// The connections that opted in to the experimental protocol when they initialized.
    opted: Vec<u32>,
    /// The connections that listen to the Thread: a request that the server makes of its clients goes to each of them.
    pub listeners: Vec<u32>,
    /// The session of the call that is running, if one is.
    pub session: Option<String>,
    /// What it says next, in order; a test takes one at a time, so that a late word can come between two.
    pub outbox: VecDeque<Value>,
    /// What it was asked, by method, in order.
    pub asked: Vec<String>,
    /// A call that would be signed in with an API key: the transport was a WebSocket, or none was named, which the server takes for one.
    pub paid_path: bool,
    /// The keys of a start that the server would have dropped in silence.
    pub dropped: Vec<String>,
    /// Whether the voice session was told Codex's own startup context of the Thread: it is, unless the start says `false` (omitted or null includes it).
    pub context_told: bool,
    /// The turn that runs on the Thread, if one does.
    pub turn: Option<String>,
    pub turns: u32,
    pub starts: u32,
    pub stops: u32,
    /// How many times a turn was interrupted: a call never does it.
    pub interrupts: u32,
    /// Every request line that it was given, as it was given.
    pub received: Vec<Value>,
    /// The numbers of the requests of its own (a permission) that no one has answered yet.
    pub pending_requests: Vec<u64>,
    /// The answers to them, and the connection that gave each.
    pub answers: Vec<(u32, Value)>,
}

impl StandIn {
    pub fn new(profile: Profile, thread: &str) -> StandIn {
        StandIn {
            profile,
            thread: thread.to_string(),
            opted: Vec::new(),
            listeners: Vec::new(),
            session: None,
            outbox: VecDeque::new(),
            asked: Vec::new(),
            paid_path: false,
            dropped: Vec::new(),
            context_told: false,
            turn: None,
            turns: 0,
            starts: 0,
            stops: 0,
            interrupts: 0,
            received: Vec::new(),
            pending_requests: Vec::new(),
            answers: Vec::new(),
        }
    }

    /// A connection initializes, and says whether it opts in to the experimental protocol.
    pub fn initialize(&mut self, connection: u32, experimental: bool) -> Value {
        if experimental && !self.opted.contains(&connection) {
            self.opted.push(connection);
        }
        json!({"userAgent": self.profile.user_agent, "codexHome": "/synthetic/home", "platformFamily": "unix", "platformOs": self.profile.platform_os})
    }

    /// A connection resumes the Thread, which makes it a listener of it.
    pub fn resume(&mut self, connection: u32) {
        if !self.listeners.contains(&connection) {
            self.listeners.push(connection);
        }
    }

    /// The connections that a request which the server makes of its clients (a permission, a question) is told to.
    pub fn told_a_request(&self) -> Vec<u32> {
        self.listeners.clone()
    }

    fn reply(&mut self, request: &Value, result: Value) {
        self.outbox.push_back(json!({"id": request["id"], "result": result}));
    }

    fn refuse(&mut self, request: &Value, code: i64, message: &str) {
        self.outbox.push_back(json!({"id": request["id"], "error": {"code": code, "message": message}}));
    }

    fn note(&mut self, method: &str, params: Value) {
        self.outbox.push_back(json!({"method": method, "params": params}));
    }

    /// A request from a connection. What the server says to it is put in the outbox.
    pub fn handle(&mut self, connection: u32, request: &Value) {
        let method = request["method"].as_str().unwrap_or_default().to_string();
        self.asked.push(method.clone());
        self.received.push(request.clone());
        if method.starts_with("thread/realtime/") && !self.opted.contains(&connection) {
            return self.refuse(request, -32600, &format!("{method} requires experimentalApi capability"));
        }
        match method.as_str() {
            "account/read" => self.reply(request, self.profile.account.clone()),
            wire::LIST_VOICES => match self.profile.voices.clone() {
                Some(voices) => self.reply(request, voices),
                None => self.refuse(request, -32601, "method not found"),
            },
            wire::CONFIG_READ => match self.profile.config.clone() {
                Some(config) => self.reply(request, config),
                None => self.refuse(request, -32603, "the settings could not be read"),
            },
            wire::REQUIREMENTS_READ => match self.profile.requirements.clone() {
                Some(requirements) => self.reply(request, requirements),
                None => self.refuse(request, -32601, "method not found"),
            },
            wire::START => self.start(connection, request),
            wire::STOP => self.stop(request),
            "turn/start" => {
                self.turns += 1;
                let turn = format!("turn-{}", self.turns);
                self.reply(request, json!({"turn": {"id": turn, "status": "inProgress", "items": []}}));
                self.say_turn_started(&turn);
            }
            "turn/steer" => match (self.turn.clone(), request["params"]["expectedTurnId"].as_str()) {
                (Some(running), Some(expected)) if running == expected => self.reply(request, json!({"turnId": running})),
                _ => self.refuse(request, -32600, "no active turn to steer"),
            },
            "turn/interrupt" => {
                self.interrupts += 1;
                self.reply(request, json!({}));
                self.say_turn_completed("interrupted");
            }
            _ => self.refuse(request, -32601, "method not found"),
        }
    }

    fn start(&mut self, connection: u32, request: &Value) {
        let params = &request["params"];
        self.dropped.extend(wire::dropped_keys(params));
        for key in ["threadId", "outputModality"] {
            if params.get(key).is_none() {
                return self.refuse(request, -32602, &format!("missing field `{key}`"));
            }
        }
        if params["threadId"] != self.thread.as_str() {
            return self.refuse(request, -32600, "thread not found");
        }
        let transport = params["transport"]["type"].as_str();
        if transport.is_none() || transport == Some("websocket") {
            self.paid_path = true;
        } else if transport == Some("webrtc") && params["transport"]["sdp"].as_str().is_none_or(str::is_empty) {
            return self.refuse(request, -32602, "missing field `sdp`");
        }
        if let StartMode::Refuses(why) = self.profile.start.clone() {
            return self.refuse(request, -32600, why);
        }
        // The request is taken: the connection that asked is made a listener of the Thread, and the answer is `{}` whatever comes of the call.
        self.resume(connection);
        self.starts += 1;
        self.context_told = params.get("includeStartupContext") != Some(&Value::Bool(false));
        let session = params["realtimeSessionId"].as_str().unwrap_or("server-made-session").to_string();
        self.reply(request, json!({}));
        if self.paid_path && !self.profile.api_key_in_environment {
            self.note("thread/realtime/error", json!({"threadId": self.thread, "message": "realtime conversation requires API key auth"}));
            return self.note("thread/realtime/closed", json!({"threadId": self.thread, "reason": "error"}));
        }
        match self.profile.start.clone() {
            StartMode::FailsAfterAccepting(why) => {
                self.note("thread/realtime/error", json!({"threadId": self.thread, "message": why}));
                self.note("thread/realtime/closed", json!({"threadId": self.thread, "reason": "error"}));
            }
            _ => {
                self.note("thread/realtime/sdp", json!({"threadId": self.thread, "sdp": "v=0 a synthetic answer"}));
                self.note("thread/realtime/started", json!({"threadId": self.thread, "realtimeSessionId": session, "version": "v3"}));
                self.session = Some(session);
            }
        }
    }

    fn stop(&mut self, request: &Value) {
        self.stops += 1;
        let running = self.session.take().is_some();
        let closed = json!({"method": "thread/realtime/closed", "params": {"threadId": self.thread, "reason": "requested"}});
        let answer = json!({"id": request["id"], "result": {}});
        let order: Vec<Value> = match (running, self.profile.stop) {
            (false, _) | (_, StopMode::AnswerOnly) => vec![answer],
            (true, StopMode::AnswerThenClosed) => vec![answer, closed],
            (true, StopMode::ClosedThenAnswer) => vec![closed, answer],
            (true, StopMode::ClosedOnly) => vec![closed],
            (true, StopMode::Silent) => vec![],
        };
        self.outbox.extend(order);
    }

    // What the server says of its own accord.

    pub fn say_audio(&mut self, chunk: &str) {
        self.note("thread/realtime/outputAudio/delta", json!({"threadId": self.thread, "audio": {"data": chunk, "sampleRate": 24000, "numChannels": 1, "samplesPerChannel": 480}}));
    }

    pub fn say_item(&mut self, kind: &str) {
        self.note("thread/realtime/itemAdded", json!({"threadId": self.thread, "item": {"type": kind}}));
    }

    pub fn say_closed(&mut self, reason: Option<&str>) {
        self.session = None;
        self.note("thread/realtime/closed", json!({"threadId": self.thread, "reason": reason}));
    }

    pub fn say_error(&mut self, message: &str) {
        self.note("thread/realtime/error", json!({"threadId": self.thread, "message": message}));
    }

    pub fn say_account_updated(&mut self, mode: Option<&str>, plan: Option<&str>) {
        self.note("account/updated", json!({"authMode": mode, "planType": plan}));
    }

    pub fn say_turn_started(&mut self, turn: &str) {
        self.turn = Some(turn.to_string());
        self.note("turn/started", json!({"threadId": self.thread, "turn": {"id": turn, "status": "inProgress", "items": []}}));
    }

    pub fn say_turn_completed(&mut self, status: &str) {
        let turn = self.turn.take().unwrap_or_default();
        self.note("turn/completed", json!({"threadId": self.thread, "turn": {"id": turn, "status": status, "items": []}}));
    }

    /// A line from a connection that answers a request that the server made (a permission): it is kept with the connection that gave it.
    pub fn answered(&mut self, connection: u32, line: &Value) {
        let id = line["id"].as_u64();
        if id.is_some_and(|id| self.pending_requests.contains(&id)) {
            self.pending_requests.retain(|pending| Some(*pending) != id);
            self.answers.push((connection, line.clone()));
        }
    }

    pub fn say_permission_request(&mut self, id: u64) {
        self.pending_requests.push(id);
        self.outbox.push_back(json!({"id": id, "method": "item/commandExecution/requestApproval", "params": {"threadId": self.thread, "turnId": self.turn, "itemId": "cmd-1", "command": "cargo test"}}));
    }
}

#[test]
fn a_request_that_the_server_makes_goes_to_every_connection_that_listens_to_the_thread() {
    // The fact that a call on this Thread rests on (the app-server of Codex attaches the asking connection as a listener at `start`, and sends its own requests to all of them): a call placed through
    // another connection would make that connection a second owner of the permissions of the Thread.
    let mut server = StandIn::new(Profile::good(), "t1");
    for connection in [ADAPTER, ANOTHER] {
        server.initialize(connection, true);
    }
    server.resume(ADAPTER);
    assert_eq!(server.told_a_request(), [ADAPTER]);
    let offer = wire::start_request(1, "t1", "s1", "v=0 an offer").unwrap();
    server.handle(ANOTHER, &offer);
    assert_eq!(server.told_a_request(), [ADAPTER, ANOTHER], "the connection that placed the call now hears, and may answer, what the Thread asks");
}

#[test]
fn the_synthetic_server_is_as_strict_as_the_public_protocol_and_says_what_a_real_one_would_not() {
    let mut server = StandIn::new(Profile::good(), "t1");
    server.initialize(ADAPTER, true);
    // A key that is not read is recorded, and a start with no transport is a WebSocket that signs in with an API key.
    server.handle(ADAPTER, &json!({"id": 1, "method": wire::START, "params": {"threadId": "t1", "outputModality": "audio", "voice": "marin"}}));
    assert_eq!(server.dropped, ["voice"]);
    assert!(server.paid_path);
    // Without an API key in its environment it answers `{}` and then says that it cannot make the call.
    let said: Vec<String> = server.outbox.iter().map(|line| line["method"].as_str().or(line["result"].as_object().map(|_| "result")).unwrap_or("?").to_string()).collect();
    assert_eq!(said, ["result", "thread/realtime/error", "thread/realtime/closed"]);
    // A start that does not say whether to include the startup context of the Thread has it included (the server's own, which the person has not been asked about); only an explicit `false` leaves it out.
    assert!(server.context_told);
    server.handle(ADAPTER, &json!({"id": 4, "method": wire::START, "params": {"threadId": "t1", "outputModality": "audio", "includeStartupContext": false}}));
    assert!(!server.context_told);
    server.handle(ADAPTER, &json!({"id": 5, "method": wire::START, "params": {"threadId": "t1", "outputModality": "audio", "includeStartupContext": null}}));
    assert!(server.context_told);
    // A connection that did not opt in is refused, and a Thread that it does not hold is not found.
    let mut closed = StandIn::new(Profile::good(), "t1");
    closed.initialize(ADAPTER, false);
    closed.handle(ADAPTER, &json!({"id": 2, "method": wire::LIST_VOICES, "params": {}}));
    assert_eq!(closed.outbox.pop_front().unwrap()["error"]["code"], -32600);
    let mut other = StandIn::new(Profile::good(), "t1");
    other.initialize(ADAPTER, true);
    other.handle(ADAPTER, &wire::start_request(3, "another-thread", "s", "v=0").unwrap());
    assert_eq!(other.outbox.pop_front().unwrap()["error"]["message"], "thread not found");
    assert_eq!(other.starts, 0);
}
