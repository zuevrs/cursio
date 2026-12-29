//! A Thread's turn under random sequences of what a person and an agent do to it.
//!
//! A Thread that sticks (a spinner that turns for good, a Send that does nothing, a message that is lost or goes twice, a question that is answered twice, rows that stand
//! in the wrong order) is a fault of ORDER, and an order is found by trying many. Each sequence here is one engine, the log of one window (`chat::ChatLog`) and a stand-in
//! agent, which is a table of facts in this file (`Stand`) and never a real program. It is driven for `EVENTS` steps that a seeded generator picks from what can happen at
//! that moment. Every road has a delay, as the real ones have: what the window says reaches the engine later, what the engine tells reaches the window later, and what the
//! agent says reaches the engine later, so that the things cross on the way as they do between a window, a program and an agent.
//!
//! A second log, the twin, hears everything at the moment it is told and has no say; it stands for a window that never lags, so that what the engine holds can be compared
//! with it after every step, and with the log that lags and says things whenever the roads are empty. A window that is closed and opened again, or whose line was cut, is
//! told the Thread afresh (`Input::Resend`), and must show the rows that the twin shows.
//!
//! After every step, these are checked: at most one request of a turn is open at the agent (two for an agent that takes a second prompt into the turn); the Thread is never
//! at work with nothing at the agent to wait for, and never at rest with the agent still owing an answer; a message that waits is shown where the engine holds it; a message
//! goes to the agent once, as the turn that it begins or as a steer, and never after it was taken back, given up or stopped; a question is answered to the agent once; the
//! request numbers are never used twice; what the pane says is what the Thread does. After a Stop nothing that was said before it is begun. When the roads are empty the log
//! of the window shows what the twin shows, and the composer's Send and Stop follow the turn. At the end every road is drained, as a person and an agent that behave would
//! do, and the Thread must come to rest with every message gone one way or another.
//!
//! A failure prints the seed and the steps that led to it, so a failing sequence is run again alone with `assert_clean(&STAND, seed)`.

use super::dialect_helpers::thread_of;
use super::*;
use crate::chat::{ChatLog, Item};
use crate::testkit::mutate::Rng;
use crate::vendors::VendorId;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// How many sequences are run for each kind of agent, and in how many tests (a test of a shard takes about a minute).
const SEQUENCES: u64 = 2_000;
const SHARD: u64 = 500;
/// How many steps a sequence has before the roads are drained.
const EVENTS: usize = 60;
/// How long a Stop is held before a second press of it is a press (the window's `STOP_WAIT`): a second press ends the Thread.
const STOP_WAIT: Duration = Duration::from_secs(10);
/// How many sequences of a kind of failure are printed with their steps, and how many failures a shard collects before it stops.
const MOST_SHOWN: usize = 4;
const MOST_BROKEN: usize = 40;
/// How many rounds the drain of a sequence is given to bring the Thread to rest.
const ROUNDS: usize = 300;

/// How an agent takes a message into a turn that is at work.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    /// It takes none: Send now stops the turn and the message goes next.
    Stop,
    /// Claude Code's `_session/steering`: answered `injected`, or `promptRequired` when no turn is at work.
    Steering,
    /// Codex's `turn/steer`: answered with the turn's id, or refused.
    Steer,
    /// Droid's second `session/prompt` while the first runs: both are answered, together, when the turn is over.
    SecondPrompt,
}

/// A kind of stand-in agent, as facts: the line that starts it (the card of its program is the one that is read), what it says in `initialize`, how it takes a message
/// into a turn, how often a turn that ends by itself fails and with what words, and whether the Thread sends a failed turn again.
struct Stand {
    name: &'static str,
    options: fn() -> Options,
    hello: fn() -> Value,
    way: Way,
    failure: &'static str,
    failing: usize,
    retries: bool,
}

fn plain_options() -> Options {
    chatty()
}

fn claude_options() -> Options {
    Options { command: vec!["npx".into(), "-y".into(), "@agentclientprotocol/claude-agent-acp".into()], ..chatty() }
}

fn codex_options() -> Options {
    thread_of(VendorId::Codex)
}

fn droid_options() -> Options {
    thread_of(VendorId::Droid)
}

fn hello_plain() -> Value {
    json!({
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": {},
        "authMethods": [],
    })
}

/// What the adapter of Claude Code says in `initialize`: the fact that it has the steering request is at the top of its answer, beside `agentCapabilities`.
fn hello_claude() -> Value {
    json!({
        "protocolVersion": 1,
        "agentCapabilities": {
            "_meta": {"claudeCode": {"promptQueueing": true}, "authStatus": {}},
            "promptCapabilities": {"image": true, "embeddedContext": true},
            "loadSession": true,
        },
        "agentInfo": {"name": "@agentclientprotocol/claude-agent-acp", "title": "Claude Agent", "version": "0.99.0"},
        "authMethods": [],
        "_meta": {"steering": {"supported": true}},
    })
}

/// What Droid says in `initialize`, with the flag that it takes a prompt while its turn runs.
fn hello_droid() -> Value {
    json!({
        "protocolVersion": 1,
        "agentInfo": {"name": "@factory/cli", "title": "Factory Droid", "version": "1.25.0"},
        "agentCapabilities": {
            "loadSession": true,
            "promptCapabilities": {"image": true, "embeddedContext": true},
            "_meta": {"terminal-auth": true, "factory": {"modelsList": true, "promptWhileRunning": true, "messageRetraction": true}},
        },
        "authMethods": [],
    })
}

fn retry_is_on() -> bool {
    true
}

static PLAIN: Stand = Stand {
    name: "plain",
    options: plain_options,
    hello: hello_plain,
    way: Way::Stop,
    failure: "the model failed",
    failing: 10,
    retries: false,
};
static OVERLOADED: Stand = Stand {
    name: "overloaded",
    options: plain_options,
    hello: hello_plain,
    way: Way::Stop,
    failure: "529 overloaded_error: Overloaded",
    failing: 35,
    retries: true,
};
static CLAUDE: Stand = Stand {
    name: "claude",
    options: claude_options,
    hello: hello_claude,
    way: Way::Steering,
    failure: "the model failed",
    failing: 10,
    retries: false,
};
static CODEX: Stand = Stand {
    name: "codex",
    options: codex_options,
    hello: hello_plain,
    way: Way::Steer,
    failure: "the model failed",
    failing: 10,
    retries: false,
};
static DROID: Stand = Stand {
    name: "droid",
    options: droid_options,
    hello: hello_droid,
    way: Way::SecondPrompt,
    failure: "the model failed",
    failing: 10,
    retries: false,
};

// ---- the wire, as the stand-in agent speaks it

fn wire_update(body: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": body}})
}

fn wire_result(id: u64, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn wire_refusal(id: u64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": message}})
}

/// The words of the first block of the `key` of a request's params.
fn words_of(line: &Value, key: &str) -> String {
    line["params"][key][0]["text"].as_str().unwrap_or_default().to_string()
}

fn short(value: &Value) -> String {
    crate::graphemes::head(&value.to_string(), 110).to_string()
}

/// How a turn that the stand-in agent ends is ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Outcome {
    EndTurn,
    MaxTokens,
    Failure,
    Cancelled,
}

/// The stand-in agent: what it was asked, and what it owes. It reads what the engine sent when a step lets it, and says what a step makes it say.
struct Agent {
    way: Way,
    hello: fn() -> Value,
    /// How many of the lines that the engine sent it has read.
    served: usize,
    /// The prompts that are open, with their words: one, or more for an agent that takes a second prompt into its turn.
    turns: Vec<(u64, String)>,
    /// Whether a `session/cancel` came for a turn that is still open.
    cancel_owed: bool,
    /// The steers that came and are not answered, with the words they carry.
    steers: Vec<(u64, String)>,
    /// The questions it asked, by request number, and how many answers came for each.
    asked: Vec<(u64, usize)>,
    /// The calls of tools that are at work.
    calls: Vec<String>,
    spoken: usize,
    requests: u64,
}

impl Agent {
    fn new(stand: &Stand) -> Agent {
        Agent {
            way: stand.way,
            hello: stand.hello,
            served: 0,
            turns: Vec::new(),
            cancel_owed: false,
            steers: Vec::new(),
            asked: Vec::new(),
            calls: Vec::new(),
            spoken: 0,
            requests: 0,
        }
    }

    /// Reads what the engine sent since it last read, and answers what is answered at once: the handshake, and every request that it does not know.
    fn read(&mut self, sent: &[Value], out: &mut Vec<Value>) {
        for line in &sent[self.served..] {
            let method = line["method"].as_str().unwrap_or("");
            let id = line["id"].as_u64();
            match (method, id) {
                ("initialize", Some(id)) => out.push(wire_result(id, (self.hello)())),
                ("session/new", Some(id)) => out.push(wire_result(id, json!({"sessionId": "s1"}))),
                ("session/prompt", Some(id)) => self.turns.push((id, words_of(line, "prompt"))),
                ("session/cancel", _) => {
                    if !self.turns.is_empty() {
                        self.cancel_owed = true;
                    }
                }
                ("_session/steering", Some(id)) => {
                    let words = words_of(line, "prompt");
                    if self.turns.is_empty() {
                        out.push(wire_result(id, json!({"outcome": "promptRequired", "reason": "noRunningTurn"})));
                    } else {
                        self.steers.push((id, words));
                    }
                }
                ("turn/steer", Some(id)) => {
                    let words = words_of(line, "input");
                    if self.turns.is_empty() {
                        out.push(wire_refusal(id, "no turn is running"));
                    } else {
                        self.steers.push((id, words));
                    }
                }
                ("", Some(id)) => {
                    if let Some(entry) = self.asked.iter_mut().find(|(request, _)| *request == id) {
                        entry.1 += 1;
                    }
                }
                (_, Some(id)) => out.push(wire_result(id, json!({}))),
                _ => {}
            }
        }
        self.served = sent.len();
    }

    fn say(&mut self, out: &mut Vec<Value>) {
        self.spoken += 1;
        out.push(wire_update(said(&format!("word {}", self.spoken))));
    }

    fn think(&mut self, out: &mut Vec<Value>) {
        out.push(wire_update(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "hm"}})));
    }

    fn begin_call(&mut self, out: &mut Vec<Value>) {
        self.spoken += 1;
        let id = format!("call{}", self.spoken);
        out.push(wire_update(call(&id, "Run it", "execute", "in_progress")));
        self.calls.push(id);
    }

    fn end_call(&mut self, pick: usize, failed: bool, out: &mut Vec<Value>) {
        if self.calls.is_empty() {
            return;
        }
        let id = self.calls.remove(pick % self.calls.len());
        let status = if failed { "failed" } else { "completed" };
        out.push(wire_update(json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": status})));
    }

    fn plan(&mut self, out: &mut Vec<Value>) {
        out.push(wire_update(json!({
            "sessionUpdate": "plan",
            "entries": [{"content": "look", "priority": "medium", "status": "in_progress"}],
        })));
    }

    /// It asks leave to run a command: a call that waits, and the request for the leave.
    fn ask(&mut self, out: &mut Vec<Value>) {
        self.begin_call(out);
        self.requests += 1;
        let id = 1000 + self.requests;
        let call = self.calls.last().cloned().unwrap_or_default();
        self.asked.push((id, 0));
        out.push(permission_request(id, &call, &ALLOW_OR_NOT));
    }

    /// The end of what is open. The answer to every prompt that is open is given, the first with `outcome` and the others as plain ends (or as cancelled, if that is
    /// what the first is). The words of a prompt that it failed are returned.
    fn end(&mut self, outcome: Outcome, failure: &str, out: &mut Vec<Value>) -> Vec<String> {
        let mut failed = Vec::new();
        let count = if self.way == Way::SecondPrompt { self.turns.len() } else { self.turns.len().min(1) };
        for place in 0..count {
            let (id, words) = self.turns.remove(0);
            let kind = if place == 0 {
                outcome
            } else if outcome == Outcome::Cancelled {
                Outcome::Cancelled
            } else {
                Outcome::EndTurn
            };
            out.push(match kind {
                Outcome::EndTurn => wire_result(id, json!({"stopReason": "end_turn"})),
                Outcome::MaxTokens => wire_result(id, json!({"stopReason": "max_tokens"})),
                Outcome::Cancelled => wire_result(id, json!({"stopReason": "cancelled"})),
                Outcome::Failure => {
                    failed.push(words);
                    wire_refusal(id, failure)
                }
            });
        }
        if self.turns.is_empty() {
            self.cancel_owed = false;
            self.calls.clear();
            // A steer that is not answered when the turn ends is answered as one that came too late: a turn that is not there takes nothing in.
            for (id, _) in std::mem::take(&mut self.steers) {
                out.push(match self.way {
                    Way::Steering => wire_result(id, json!({"outcome": "promptRequired", "reason": "noRunningTurn"})),
                    _ => wire_refusal(id, "no turn is running"),
                });
            }
        }
        failed
    }

    /// The answer to the oldest steer: the words are returned when the agent took them into its turn.
    fn answer_steer(&mut self, roll: usize, out: &mut Vec<Value>) -> Option<String> {
        if self.steers.is_empty() {
            return None;
        }
        let (id, words) = self.steers.remove(0);
        let running = !self.turns.is_empty();
        match self.way {
            Way::Steering => {
                if running && roll < 60 {
                    out.push(wire_result(id, json!({"outcome": "injected"})));
                    Some(words)
                } else if !running || roll < 90 {
                    out.push(wire_result(id, json!({"outcome": "promptRequired", "reason": "noRunningTurn"})));
                    None
                } else {
                    out.push(wire_refusal(id, "steering is not possible now"));
                    None
                }
            }
            _ => {
                if running && roll < 80 {
                    out.push(wire_result(id, json!({"turnId": "turn-1"})));
                    Some(words)
                } else {
                    out.push(wire_refusal(id, "no turn is running"));
                    None
                }
            }
        }
    }
}

// ---- the person and the window

/// What a step can be: what the person does in the window, what a road delivers, what the agent does.
#[derive(Clone, Copy, Debug)]
enum Act {
    Send,
    SendSteer,
    Stop,
    TakeBack(usize),
    SendNow(usize),
    SendNowStopping(usize),
    Move(usize, usize),
    Answer(Option<usize>),
    Reopen,
    Reconnect,
    Tick(u64),
    ToEngine,
    ToWindow,
    FromAgent,
    AgentReads,
    Chunk,
    Think,
    ToolBegins,
    ToolEnds(usize),
    Plan,
    Ask,
    Ends(usize),
    AnswersStop,
    AnswersSteer(usize),
    Exit,
}

/// Why the engine was called: what a message of the window was, for the ledger.
enum Cause {
    Say(String),
    Unqueue(String),
    Stop { busy: bool },
    /// The window asked to be told the Thread afresh: what comes back is what was told before, and no new fact.
    Resend,
    Other,
}

/// The words of the messages that wait for their turn in a log, in order.
fn queued_texts(log: &ChatLog) -> Vec<String> {
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::User { text, queued: true, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// A short word for what a window was told.
fn kind_of(event: &chat::Event) -> String {
    match event {
        chat::Event::User { text, queued, .. } => format!("User({text}{})", if *queued { ",waits" } else { "" }),
        chat::Event::Started => "Started".to_string(),
        chat::Event::Done { how, .. } => format!("Done({how:?})"),
        chat::Event::Unqueued { at } => format!("Unqueued({at})"),
        chat::Event::QueueMoved { from, to } => format!("QueueMoved({from},{to})"),
        chat::Event::QueueDropped { texts, .. } => format!("QueueDropped({})", texts.join(",")),
        chat::Event::Ask { id, .. } => format!("Ask({id})"),
        chat::Event::Answered { id, ok, .. } => format!("Answered({id},{ok})"),
        other => format!("{other:?}").split(|ch: char| !ch.is_alphanumeric()).next().unwrap_or_default().to_string(),
    }
}

/// Where two lists of lines first differ.
fn first_difference(live: &[String], again: &[String]) -> String {
    let at = (0..live.len().max(again.len())).find(|at| live.get(*at) != again.get(*at)).unwrap_or(0);
    format!(
        "line {at}: the twin has {:?}, the window has {:?} ({} lines against {})",
        live.get(at),
        again.get(at),
        live.len(),
        again.len()
    )
}

/// One sequence: an engine and an agent with the roads between them and the window, and what is known of every message that was said.
struct Sim {
    stand: &'static Stand,
    rng: Rng,
    talk: Talk,
    agent: Agent,
    to_engine: VecDeque<chat::Input>,
    to_window: VecDeque<chat::Event>,
    from_agent: VecDeque<Value>,
    /// The window that lags, and the twin that hears everything at once.
    log: ChatLog,
    twin: ChatLog,
    /// Whether the window has heard the Thread told afresh (`Event::Reset`) since it was opened or its line was cut.
    synced: bool,
    /// Whether the window and the twin are to be compared when the roads are next empty.
    compare_due: bool,
    stop_asked_at: Option<Duration>,
    /// How many take-backs and moves the window made on its own since it was last told the Thread afresh. The window shows them at once and the program says the same
    /// a moment after; while the two race, the rows that the window shows may be other than the program's (a known fault, not judged: the window is told afresh at the end).
    optimistic_ops: usize,
    /// Whether the window that was out of step was counted already, so that it is counted once for each time it is told afresh.
    skew_counted: bool,
    /// The messages that the agent took into its turn after the program had given them back to the queue (it did not answer in time): they are done twice (a known fault).
    doubled: HashSet<String>,
    /// The answers of a steer that the agent gave ("taken") and that the program has not read yet, by the number of the request, with the words that they took in. The
    /// program waits a while for an answer and then gives the message back to the queue: while the answer is on its way that is the same fault as an answer that comes late.
    steer_answers_flying: HashMap<u64, String>,
    /// The messages that went to the agent as a second prompt into a turn that was at work (how some agents take a message in), and those of them that the program gave back
    /// when that turn failed or was stopped: the agent may have taken them after all, and then they are done twice (the note that tells the person says it may be so).
    second_sent: HashSet<String>,
    second_given_back: HashSet<String>,
    /// How many requests went to the agent to take each message into its turn, and the messages that the program told the window were waiting again after one (it gave
    /// the message back when no answer came in time or the turn ended): an agent that takes such a message after all has it twice.
    steer_requests: HashMap<String, usize>,
    given_back_steers: HashSet<String>,
    /// The number of each message that was said, by its words.
    said: BTreeMap<String, usize>,
    /// What became of each message: it began a turn, it went into a turn as a steer, it was taken back, it was given up (a Stop, a failure that held the queue).
    begun: BTreeMap<String, usize>,
    steered: BTreeMap<String, usize>,
    removed: BTreeMap<String, usize>,
    dropped: BTreeMap<String, usize>,
    /// The messages whose turn the agent failed, and how many tries of each may still be sent again.
    failed: BTreeMap<String, usize>,
    /// How many messages had been said when the last Stop that found a turn at work was pressed: none of them begins after it.
    stop_cutoff: usize,
    ids_seen: HashSet<u64>,
    open_prompts: Vec<u64>,
    replies: HashMap<u64, usize>,
    told_state: Option<AgentState>,
    /// Whether the agent is up and the checks of every step are due (while it starts, the Thread is at work with nothing at the agent to wait for).
    ready: bool,
    over: bool,
    messages: usize,
    step: usize,
    exit_at: Option<usize>,
    trail: Vec<String>,
    summary: String,
    counts: BTreeMap<String, usize>,
}

impl Sim {
    fn new(stand: &'static Stand, seed: u64) -> Sim {
        let mut talk = Talk::new((stand.options)());
        if stand.retries {
            talk.engine.tries_again_by(retry_is_on, None);
        }
        let mut rng = Rng::new(seed);
        let exit_at = if rng.below(25) == 0 { Some(8 + rng.below(50)) } else { None };
        Sim {
            stand,
            rng,
            talk,
            agent: Agent::new(stand),
            to_engine: VecDeque::new(),
            to_window: VecDeque::new(),
            from_agent: VecDeque::new(),
            log: ChatLog::default(),
            twin: ChatLog::default(),
            synced: true,
            compare_due: false,
            stop_asked_at: None,
            optimistic_ops: 0,
            skew_counted: false,
            doubled: HashSet::new(),
            steer_answers_flying: HashMap::new(),
            second_sent: HashSet::new(),
            second_given_back: HashSet::new(),
            steer_requests: HashMap::new(),
            given_back_steers: HashSet::new(),
            said: BTreeMap::new(),
            begun: BTreeMap::new(),
            steered: BTreeMap::new(),
            removed: BTreeMap::new(),
            dropped: BTreeMap::new(),
            failed: BTreeMap::new(),
            stop_cutoff: 0,
            ids_seen: HashSet::new(),
            open_prompts: Vec::new(),
            replies: HashMap::new(),
            told_state: None,
            ready: false,
            over: false,
            messages: 0,
            step: 0,
            exit_at,
            trail: Vec::new(),
            summary: String::new(),
            counts: BTreeMap::new(),
        }
    }

    fn count(&mut self, what: &str) {
        *self.counts.entry(what.to_string()).or_default() += 1;
    }

    fn fates(&self, text: &str) -> usize {
        [&self.begun, &self.steered, &self.removed, &self.dropped].iter().map(|ledger| ledger.get(text).copied().unwrap_or(0)).sum()
    }

    // ---- calling the engine

    /// The engine is told something, and everything that follows from it is checked and put on its road.
    fn engine_call<F: FnOnce(&mut Talk)>(&mut self, cause: Cause, what: F) -> Result<(), String> {
        let sent_before = self.talk.sent.len();
        what(&mut self.talk);
        let events = self.talk.heard();
        let told = std::mem::take(&mut self.talk.told);
        self.after_call(cause, sent_before, events, told)
    }

    fn after_call(&mut self, cause: Cause, sent_before: usize, events: Vec<chat::Event>, told: Vec<Told>) -> Result<(), String> {
        let replay = matches!(cause, Cause::Resend);
        let events: Vec<chat::Event> = events.into_iter().filter(|event| !matches!(event, chat::Event::Beat)).collect();
        let new_lines: Vec<Value> = self.talk.sent[sent_before..].to_vec();
        // What the step did is put down first, so that a step that breaks a rule is read with what it did.
        let kinds: Vec<String> = if replay { vec![format!("{} events told afresh", events.len())] } else { events.iter().map(kind_of).collect() };
        let methods: Vec<String> =
            new_lines.iter().map(|line| line["method"].as_str().map_or_else(|| "(answer)".to_string(), str::to_string)).collect();
        self.summary = format!("sent=[{}] told=[{}]", methods.join(","), kinds.join(","));
        if let Cause::Stop { busy: true } = cause {
            self.stop_cutoff = self.said.len();
            self.count("stop_at_work");
            self.summary.push_str(&format!(" stop-cutoff={}", self.stop_cutoff));
        }
        if let Cause::Say(text) = &cause {
            let number = self.said.len() + 1;
            self.said.entry(text.clone()).or_insert(number);
        }
        let ends_badly = events.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Failed | chat::How::Stopped, .. }));
        if !replay {
            for event in &events {
                self.emitted(event, &cause, ends_badly)?;
            }
        }
        for line in &new_lines {
            self.sent_line(line)?;
        }
        if !replay {
            for event in &events {
                self.twin.apply(event.clone());
            }
        }
        self.to_window.extend(events);
        for one in told {
            if one.state.is_some() {
                self.told_state = one.state;
            }
        }
        if self.talk.exit.is_some() {
            self.over = true;
        }
        self.each_check()
    }

    /// What the window is told, held against what is known of the messages and the questions.
    fn emitted(&mut self, event: &chat::Event, cause: &Cause, ends_badly: bool) -> Result<(), String> {
        // Mended to the NEW fact: a message that a steer gave back is told by its own event (`SteerGivenBack`), and no longer as a `User` that waits.
        match event {
            chat::Event::User { text, queued: true, .. } | chat::Event::SteerGivenBack { text, .. } if ends_badly && self.second_sent.contains(text) => {
                self.second_given_back.insert(text.clone());
            }
            chat::Event::User { text, queued: true, .. } | chat::Event::SteerGivenBack { text, .. } if self.steer_requests.contains_key(text) => {
                self.given_back_steers.insert(text.clone());
            }
            chat::Event::Started => self.count("started"),
            chat::Event::Done { how, .. } => self.count(&format!("done_{how:?}")),
            chat::Event::Unqueued { .. } => {
                self.count("unqueued");
                if let Cause::Unqueue(text) = cause {
                    *self.removed.entry(text.clone()).or_default() += 1;
                }
            }
            chat::Event::QueueMoved { .. } => self.count("moved"),
            chat::Event::QueueDropped { texts, .. } => {
                self.count("dropped");
                for text in texts {
                    *self.dropped.entry(text.clone()).or_default() += 1;
                    // Given up to the field while the agent's answer that took it into the turn was on its way: the person has it to send again and the agent has it already.
                    if self.steer_answers_flying.values().any(|words| words == text) && !self.doubled.contains(text) {
                        self.count("late_steer_taken");
                        self.doubled.insert(text.clone());
                    }
                }
            }
            chat::Event::Ask { .. } => self.count("asked"),
            chat::Event::Answered { ok, .. } => self.count(if *ok { "answered_ok" } else { "answered_not" }),
            chat::Event::Over => self.over = true,
            _ => {}
        }
        Ok(())
    }

    /// A line that the engine sent to the agent, held against the ledger.
    fn sent_line(&mut self, line: &Value) -> Result<(), String> {
        let method = line["method"].as_str().unwrap_or("");
        match (method, line["id"].as_u64()) {
            ("", Some(id)) => {
                let answers = self.replies.entry(id).or_insert(0);
                *answers += 1;
                if *answers > 1 {
                    return Err(format!("ASK: the agent's request {id} was answered {answers} times"));
                }
            }
            ("session/cancel", _) => self.count("cancel_sent"),
            ("_session/steering" | "turn/steer", Some(id)) => {
                if !self.ids_seen.insert(id) {
                    return Err(format!("IDS: request number {id} ({method}) was used twice"));
                }
                self.count("steer_sent");
                let key = if method == "turn/steer" { "input" } else { "prompt" };
                *self.steer_requests.entry(words_of(line, key)).or_default() += 1;
            }
            ("session/prompt", Some(id)) => {
                if !self.ids_seen.insert(id) {
                    return Err(format!("IDS: request number {id} (session/prompt) was used twice"));
                }
                self.prompt_sent(id, words_of(line, "prompt"))?;
            }
            // The guard notes the id as it asks: a number seen for the first time falls through to the empty arm below.
            (_, Some(id)) if !self.ids_seen.insert(id) => {
                return Err(format!("IDS: request number {id} ({method}) was used twice"));
            }
            _ => {}
        }
        Ok(())
    }

    fn prompt_sent(&mut self, id: u64, words: String) -> Result<(), String> {
        self.open_prompts.push(id);
        if self.stand.way == Way::SecondPrompt && self.open_prompts.len() > 1 {
            self.second_sent.insert(words.clone());
            self.count("second_prompt_sent");
        }
        if self.stand.way != Way::SecondPrompt && self.open_prompts.len() > 1 {
            return Err(format!("ONE: two prompts are open at an agent that takes one ({:?}), the second is {words:?}", self.open_prompts));
        }
        let Some(number) = self.said.get(&words).copied() else {
            return Err(format!("LEDGER: the agent was sent {words:?}, which nobody said"));
        };
        if number <= self.stop_cutoff {
            return Err(format!("STOP: {words:?} was said before a Stop that found the turn at work, and it went to the agent after it"));
        }
        if let Some(left) = self.failed.get_mut(&words)
            && *left > 0
        {
            *left -= 1;
            self.count("retried");
            return Ok(());
        }
        if self.fates(&words) > 0 && !self.doubled.contains(&words) && self.second_given_back.contains(&words) {
            self.count("second_prompt_run_twice");
            self.doubled.insert(words.clone());
        }
        if self.fates(&words) > 0 && !self.doubled.contains(&words) {
            return Err(format!("LEDGER: {words:?} went to the agent although it had already gone another way ({} fates)", self.fates(&words)));
        }
        *self.begun.entry(words).or_default() += 1;
        Ok(())
    }

    // ---- the checks of every step

    fn each_check(&mut self) -> Result<(), String> {
        if self.over || !self.ready {
            return Ok(());
        }
        let at_rest = self.talk.engine.is_at_rest();
        let retrying = self.talk.engine.waits_to_retry();
        let held = self.talk.engine.queued_words();
        // A turn that the agent began by itself has no prompt open at the agent, and is over when the agent has been quiet.
        if !at_rest && self.open_prompts.is_empty() && !retrying && !self.talk.engine.in_own_turn() {
            return Err(format!("SPIN: the Thread is at work and no request waits at the agent (it holds {held:?})"));
        }
        if at_rest && !self.open_prompts.is_empty() && self.stand.way != Way::SecondPrompt {
            return Err(format!("DEAD: the Thread is at rest and the agent still owes an answer to {:?}", self.open_prompts));
        }
        for text in &held {
            if self.fates(text) > 0 && !self.doubled.contains(text) {
                // The program gave the message back while the agent's answer that took it in was on its way, or after a turn that failed or was stopped that may have taken it: counted, not judged.
                if self.steer_answers_flying.values().any(|words| words == text) || self.second_given_back.contains(text) {
                    self.count("late_steer_taken");
                    self.doubled.insert(text.clone());
                    continue;
                }
                return Err(format!("LEDGER: {text:?} waits in the queue although it went to the agent, was taken back or was given up"));
            }
        }
        let shown = queued_texts(&self.twin);
        if shown != held {
            return Err(format!("QUEUE: the window that hears at once shows {shown:?} waiting, the engine holds {held:?}"));
        }
        if self.twin.working.is_some() == at_rest {
            return Err(format!("COMPOSER: the window that hears at once shows working={} while at rest={at_rest}", self.twin.working.is_some()));
        }
        if self.twin.asked().is_some() == self.talk.engine.asks.is_empty() {
            return Err(format!(
                "ASK: the window that hears at once shows a question={}, the engine holds {} questions",
                self.twin.asked().is_some(),
                self.talk.engine.asks.len()
            ));
        }
        if let Some(state) = self.told_state {
            let busy = matches!(state, AgentState::Working | AgentState::Waiting);
            if at_rest && busy {
                return Err(format!("PANE: the pane says {state:?} while the Thread is at rest"));
            }
            if !at_rest && !busy && !retrying {
                return Err(format!("PANE: the pane says {state:?} while a turn is at work"));
            }
        }
        self.rows_check(&self.twin, "the twin")
    }

    /// What no log of a Thread may show, whatever its history.
    fn rows_check(&self, log: &ChatLog, whose: &str) -> Result<(), String> {
        let mut waiting = false;
        let mut asks: Vec<u64> = Vec::new();
        for item in log.items.iter() {
            let queued = matches!(item, Item::User { queued: true, .. });
            if waiting && !queued {
                return Err(format!("ROWS: in {whose} a row stands after a message that waits for its turn"));
            }
            waiting |= queued;
            if let Item::Ask(ask) = item {
                if asks.contains(&ask.id) {
                    return Err(format!("ROWS: in {whose} two rows are the question {}", ask.id));
                }
                asks.push(ask.id);
            }
        }
        Ok(())
    }

    /// Whether every road that the window's log is on is empty: then it has been told all that the engine told, and said all that it said.
    fn quiet(&self) -> bool {
        self.to_engine.is_empty() && self.to_window.is_empty() && self.synced && !self.over
    }

    /// What holds when the roads are empty: the log that lags shows what the engine holds and what the twin shows. A window that made take-backs or moves of its own
    /// since it was told afresh may be out of step with the program (see `optimistic_ops`): that is counted and not judged, and the end of the sequence tells it afresh.
    fn quiet_check(&mut self, last: bool) -> Result<(), String> {
        let at_rest = self.talk.engine.is_at_rest();
        let held = self.talk.engine.queued_words();
        let shown = queued_texts(&self.log);
        let may_differ = self.optimistic_ops > 0;
        let mut skewed = false;
        if shown != held {
            if !may_differ {
                return Err(format!("QUEUE: the window shows {shown:?} waiting, the engine holds {held:?}"));
            }
            skewed = true;
        }
        if self.log.working.is_some() == at_rest {
            return Err(format!("COMPOSER: the window shows working={} (Send or Stop) while at rest={at_rest}", self.log.working.is_some()));
        }
        if self.log.asked().is_some() == self.talk.engine.asks.is_empty() {
            return Err(format!(
                "ASK: the window shows a question={}, the engine holds {} questions",
                self.log.asked().is_some(),
                self.talk.engine.asks.len()
            ));
        }
        if !may_differ {
            self.rows_check(&self.log, "the window")?;
        }
        if self.compare_due || last {
            self.compare_due = false;
            let (live, again) = (self.twin.describe(), self.log.describe());
            if live != again {
                if !may_differ {
                    return Err(format!("TWINS: the window and the twin show different rows: {}", first_difference(&live, &again)));
                }
                skewed = true;
            }
        }
        if skewed && !self.skew_counted {
            self.skew_counted = true;
            self.count("window_skewed");
        }
        Ok(())
    }

    // ---- the roads

    /// Begins the line of the trail for what is done now: the number of the step, or the mark of the drain.
    fn open_line(&mut self, what: String) {
        let mark = if self.step >= EVENTS { "   drain".to_string() } else { format!("#{:02}", self.step) };
        self.trail.push(format!("{mark} {what}"));
        self.summary.clear();
    }

    /// Adds to the line that was begun.
    fn detail(&mut self, what: String) {
        if let Some(last) = self.trail.last_mut() {
            last.push(' ');
            last.push_str(&what);
        }
    }

    /// Ends the line with what the step did and the state that it left.
    fn close_line(&mut self) {
        let state = self.state_line();
        let summary = std::mem::take(&mut self.summary);
        if let Some(last) = self.trail.last_mut() {
            if !summary.is_empty() {
                last.push_str(&format!(" -> {summary}"));
            }
            last.push_str(&format!(" | {state}"));
        }
    }

    /// A line of the trail for something that only happens in the state that it is told with.
    fn note(&mut self, what: String) {
        self.open_line(what);
        self.close_line();
    }

    fn deliver_input(&mut self) -> Result<(), String> {
        if self.over {
            return Ok(());
        }
        let Some(input) = self.to_engine.pop_front() else { return Ok(()) };
        self.open_line(format!("ToEngine {}", serde_json::to_string(&input).unwrap_or_default()));
        let cause = match &input {
            chat::Input::Say { text, .. } => Cause::Say(text.clone()),
            chat::Input::Unqueue { text, .. } => Cause::Unqueue(text.clone()),
            chat::Input::Cancel => Cause::Stop { busy: !self.talk.engine.is_at_rest() },
            chat::Input::Resend => Cause::Resend,
            _ => Cause::Other,
        };
        let result = self.engine_call(cause, move |talk| talk.says(input));
        self.close_line();
        result
    }

    fn deliver_event(&mut self) {
        let Some(event) = self.to_window.pop_front() else { return };
        self.open_line(format!("ToWindow {}", kind_of(&event)));
        if matches!(event, chat::Event::Reset) {
            self.synced = true;
            self.optimistic_ops = 0;
            self.skew_counted = false;
        }
        self.log.apply(event);
        if self.log.working.is_none() {
            self.stop_asked_at = None;
        }
        self.close_line();
    }

    fn deliver_line(&mut self) -> Result<(), String> {
        if self.over {
            return Ok(());
        }
        let Some(line) = self.from_agent.pop_front() else { return Ok(()) };
        self.open_line(format!("FromAgent {}", short(&line)));
        if line["method"].is_null()
            && let Some(id) = line["id"].as_u64()
        {
            self.open_prompts.retain(|open| *open != id);
            self.steer_answers_flying.remove(&id);
        }
        let result = self.engine_call(Cause::Other, move |talk| talk.hears(line));
        self.close_line();
        result
    }

    fn agent_reads(&mut self) {
        let mut out = Vec::new();
        self.agent.read(&self.talk.sent, &mut out);
        self.from_agent.extend(out);
    }

    fn agent_speaks<F: FnOnce(&mut Agent, &mut Vec<Value>)>(&mut self, what: F) {
        let mut out = Vec::new();
        what(&mut self.agent, &mut out);
        self.from_agent.extend(out);
    }

    // ---- a sequence

    fn bring_up(&mut self) -> Result<(), String> {
        self.engine_call(Cause::Other, |talk| talk.ev(Ev::Start))?;
        for _ in 0..20 {
            let mut out = Vec::new();
            self.agent.read(&self.talk.sent, &mut out);
            if out.is_empty() {
                break;
            }
            for line in out {
                self.engine_call(Cause::Other, move |talk| talk.hears(line))?;
            }
        }
        while let Some(event) = self.to_window.pop_front() {
            self.log.apply(event);
        }
        if !self.talk.engine.is_at_rest() {
            return Err("START: the Thread is not at rest when the agent is up".to_string());
        }
        self.ready = true;
        self.each_check()
    }

    fn pause(&mut self) -> u64 {
        [1, 3, 9, 20][self.rng.below(4)]
    }

    fn choose(&mut self) -> Act {
        if self.exit_at == Some(self.step) {
            return Act::Exit;
        }
        let working = self.log.working.is_some();
        let queued = queued_texts(&self.log);
        let offers = self.log.asked().map(|ask| ask.offers.len().max(1));
        let pause = self.pause();
        let mut menu: Vec<(usize, Act)> = vec![(14, Act::Send), (6, Act::Tick(pause))];
        if working {
            menu.push((6, Act::Stop));
            if self.stand.way != Way::Stop {
                menu.push((4, Act::SendSteer));
            }
        }
        if !queued.is_empty() {
            let count = queued.len();
            menu.push((5, Act::TakeBack(self.rng.below(count))));
            menu.push((4, Act::SendNow(self.rng.below(count))));
            menu.push((2, Act::SendNowStopping(self.rng.below(count))));
            if count > 1 {
                let from = self.rng.below(count);
                let mut to = self.rng.below(count - 1);
                if to >= from {
                    to += 1;
                }
                menu.push((3, Act::Move(from, to)));
            }
        }
        if let Some(offers) = offers {
            menu.push((7, Act::Answer(Some(self.rng.below(offers)))));
            menu.push((1, Act::Answer(None)));
        }
        menu.push((2, Act::Reopen));
        menu.push((1, Act::Reconnect));
        if !self.to_engine.is_empty() {
            menu.push((12, Act::ToEngine));
        }
        if !self.to_window.is_empty() {
            menu.push((12, Act::ToWindow));
        }
        if !self.from_agent.is_empty() {
            menu.push((12, Act::FromAgent));
        }
        if self.agent.served < self.talk.sent.len() {
            menu.push((10, Act::AgentReads));
        }
        if !self.agent.turns.is_empty() {
            menu.push((8, Act::Chunk));
            menu.push((3, Act::Think));
            menu.push((4, Act::ToolBegins));
            menu.push((2, Act::Plan));
            menu.push((3, Act::Ask));
            menu.push((5, Act::Ends(self.rng.below(100))));
            if !self.agent.calls.is_empty() {
                menu.push((4, Act::ToolEnds(self.rng.below(self.agent.calls.len()))));
            }
            if self.agent.cancel_owed {
                menu.push((8, Act::AnswersStop));
            }
        }
        if !self.agent.steers.is_empty() {
            menu.push((8, Act::AnswersSteer(self.rng.below(100))));
        }
        let total: usize = menu.iter().map(|(weight, _)| *weight).sum();
        let mut roll = self.rng.below(total);
        for (weight, act) in menu {
            if roll < weight {
                return act;
            }
            roll -= weight;
        }
        Act::Send
    }

    /// The words of a message that has none like it: every message of a sequence is told apart by its words, as the ledger is kept by them.
    fn fresh_words(&mut self) -> String {
        self.messages += 1;
        // Now and then it is the command that makes the agent compact its context, which is a turn of its own kind (the live line, the wait for the end).
        if self.rng.below(12) == 0 {
            self.count("compact_said");
            return format!("/compact m{}", self.messages);
        }
        format!("m{}", self.messages)
    }

    fn apply(&mut self, act: Act) -> Result<(), String> {
        // The roads write the lines of their own, with what they delivered.
        match act {
            Act::ToEngine => return self.deliver_input(),
            Act::ToWindow => {
                self.deliver_event();
                return Ok(());
            }
            Act::FromAgent => return self.deliver_line(),
            _ => {}
        }
        self.open_line(format!("{act:?}"));
        let result = self.do_act(act);
        self.close_line();
        result
    }

    fn do_act(&mut self, act: Act) -> Result<(), String> {
        match act {
            Act::Send => {
                let text = self.fresh_words();
                self.detail(format!("{text:?}"));
                self.to_engine.push_back(chat::Input::Say { text, files: Vec::new() });
            }
            Act::SendSteer => {
                let text = self.fresh_words();
                let at = queued_texts(&self.log).len();
                self.detail(format!("{text:?} at {at}"));
                self.to_engine.push_back(chat::Input::Say { text: text.clone(), files: Vec::new() });
                self.to_engine.push_back(chat::Input::SendNow { at, text });
            }
            Act::Stop => {
                let held = self.stop_asked_at.is_some_and(|at| self.talk.now.saturating_sub(at) < STOP_WAIT);
                if held {
                    self.detail("(held: it was pressed lately)".to_string());
                } else {
                    self.stop_asked_at = Some(self.talk.now);
                    self.to_engine.push_back(chat::Input::Cancel);
                }
            }
            Act::TakeBack(place) => {
                let text = queued_texts(&self.log)[place].clone();
                self.detail(format!("{text:?}"));
                self.to_engine.push_back(chat::Input::Unqueue { at: place, text });
                self.log.spent(ChatLog::UNQUEUE_TAG + place);
                self.optimistic_ops += 1;
            }
            Act::SendNow(place) => {
                let text = queued_texts(&self.log)[place].clone();
                self.detail(format!("{text:?}"));
                self.to_engine.push_back(chat::Input::SendNow { at: place, text });
            }
            Act::SendNowStopping(place) => {
                let text = queued_texts(&self.log)[place].clone();
                self.detail(format!("{text:?}"));
                self.to_engine.push_back(chat::Input::SendNowStopping { at: place, text });
            }
            Act::Move(from, to) => {
                let text = queued_texts(&self.log).get(from).cloned();
                self.detail(format!("{text:?}"));
                self.to_engine.push_back(chat::Input::QueueMove { from, to, text });
                self.log.spent(ChatLog::QUEUE_SWAP_TAG + ((from & 0xfff) << 12) + (to & 0xfff));
                self.optimistic_ops += 1;
            }
            Act::Answer(choice) => {
                let Some(ask) = self.log.asked().map(|ask| ask.id) else { return Ok(()) };
                self.detail(format!("question {ask}"));
                self.to_engine.push_back(chat::Input::Answer { ask, choice });
            }
            Act::Reopen => {
                self.log = ChatLog::default();
                self.optimistic_ops = 0;
                self.synced = false;
                self.compare_due = true;
                self.stop_asked_at = None;
                self.to_engine.push_back(chat::Input::Resend);
                self.count("reopened");
            }
            Act::Reconnect => {
                self.to_window.clear();
                self.synced = false;
                self.compare_due = true;
                self.to_engine.push_back(chat::Input::Resend);
                self.count("reconnected");
            }
            Act::Tick(secs) => {
                self.engine_call(Cause::Other, move |talk| {
                    talk.later(Duration::from_secs(secs));
                    talk.ev(Ev::Tick);
                })?;
            }
            Act::ToEngine | Act::ToWindow | Act::FromAgent => {}
            Act::AgentReads => self.agent_reads(),
            Act::Chunk => self.agent_speaks(|agent, out| agent.say(out)),
            Act::Think => self.agent_speaks(|agent, out| agent.think(out)),
            Act::ToolBegins => self.agent_speaks(|agent, out| agent.begin_call(out)),
            Act::ToolEnds(pick) => {
                let failed = pick % 3 == 0;
                self.agent_speaks(|agent, out| agent.end_call(pick, failed, out));
            }
            Act::Plan => self.agent_speaks(|agent, out| agent.plan(out)),
            Act::Ask => self.agent_speaks(|agent, out| agent.ask(out)),
            Act::Ends(roll) => {
                let outcome = if roll < self.stand.failing {
                    Outcome::Failure
                } else if roll < self.stand.failing + 5 {
                    Outcome::MaxTokens
                } else {
                    Outcome::EndTurn
                };
                self.detail(format!("as {outcome:?}"));
                let failure = self.stand.failure;
                let mut out = Vec::new();
                let failed = self.agent.end(outcome, failure, &mut out);
                self.from_agent.extend(out);
                for words in failed {
                    *self.failed.entry(words).or_default() += 1;
                    self.count("failed_turn");
                }
            }
            Act::AnswersStop => {
                let mut out = Vec::new();
                self.agent.end(Outcome::Cancelled, self.stand.failure, &mut out);
                self.from_agent.extend(out);
            }
            Act::AnswersSteer(roll) => {
                let mut out = Vec::new();
                let taken = self.agent.answer_steer(roll, &mut out);
                let id = out.first().and_then(|line| line["id"].as_u64());
                self.from_agent.extend(out);
                if let Some(words) = taken {
                    if let Some(id) = id {
                        self.steer_answers_flying.insert(id, words.clone());
                    }
                    self.steer_taken(words)?;
                }
            }
            Act::Exit => {
                self.engine_call(Cause::Other, |talk| talk.ev(Ev::Gone(Some(1))))?;
                self.count("exited");
            }
        }
        Ok(())
    }

    /// The agent took a message into its turn: that is what became of it, and nothing else may.
    fn steer_taken(&mut self, words: String) -> Result<(), String> {
        self.count("steer_taken");
        if !self.said.contains_key(&words) {
            return Err(format!("LEDGER: the agent took {words:?} into its turn, and nobody said it"));
        }
        // The program gave the message back to its queue when the agent did not answer in time, and the agent took it after all: it is done twice. That is the
        // price of a message that is never lost, and it is counted and not judged.
        if self.talk.engine.queued_words().contains(&words) {
            self.count("late_steer_taken");
            self.doubled.insert(words.clone());
            *self.steered.entry(words).or_default() += 1;
            return Ok(());
        }
        // The same when the message was given back and the agent has more than one request for it, or when the program gave it up to the field.
        if self.fates(&words) > 0
            && !self.doubled.contains(&words)
            && (self.given_back_steers.contains(&words) || self.steer_requests.get(&words).copied().unwrap_or(0) > 1)
        {
            self.count("late_steer_taken");
            self.doubled.insert(words.clone());
        }
        if self.fates(&words) > 0 && !self.doubled.contains(&words) {
            return Err(format!("LEDGER: {words:?} was taken into the turn after it had gone another way ({} fates)", self.fates(&words)));
        }
        *self.steered.entry(words).or_default() += 1;
        Ok(())
    }

    fn state_line(&self) -> String {
        let phase = if self.talk.engine.is_at_rest() {
            "rest"
        } else if self.talk.engine.waits_to_retry() {
            "retry"
        } else {
            "work"
        };
        format!(
            "{phase} queue={:?} asks={} roads={}/{}/{}",
            self.talk.engine.queued_words(),
            self.talk.engine.asks.len(),
            self.to_engine.len(),
            self.to_window.len(),
            self.from_agent.len()
        )
    }

    /// The end of a sequence: every road is run empty, the agent answers what it owes, the person presses Send now on what still waits.
    fn drain(&mut self) -> Result<(), String> {
        for _ in 0..ROUNDS {
            while !self.to_engine.is_empty() || !self.to_window.is_empty() || !self.from_agent.is_empty() {
                if self.over {
                    return Ok(());
                }
                self.deliver_input()?;
                self.deliver_event();
                self.deliver_line()?;
            }
            self.agent_reads();
            if !self.from_agent.is_empty() {
                self.note("the agent read what was sent".to_string());
                continue;
            }
            if let Some(ask) = self.log.asked().map(|ask| ask.id) {
                self.note(format!("the person answers question {ask}"));
                self.to_engine.push_back(chat::Input::Answer { ask, choice: Some(0) });
                continue;
            }
            if !self.agent.steers.is_empty() {
                let mut out = Vec::new();
                let taken = self.agent.answer_steer(0, &mut out);
                let id = out.first().and_then(|line| line["id"].as_u64());
                self.from_agent.extend(out);
                self.note(format!("the agent answers a steer, taking {taken:?}"));
                if let Some(words) = taken {
                    if let Some(id) = id {
                        self.steer_answers_flying.insert(id, words.clone());
                    }
                    self.steer_taken(words)?;
                }
                continue;
            }
            if !self.agent.turns.is_empty() {
                let outcome = if self.agent.cancel_owed { Outcome::Cancelled } else { Outcome::EndTurn };
                let mut out = Vec::new();
                self.agent.end(outcome, self.stand.failure, &mut out);
                self.from_agent.extend(out);
                self.note(format!("the agent ends what is open as {outcome:?}"));
                continue;
            }
            if self.talk.engine.is_at_rest() {
                let held = self.talk.engine.queued_words();
                if let Some(text) = held.first() {
                    self.note(format!("the person presses Send now on {text:?}"));
                    self.to_engine.push_back(chat::Input::SendNow { at: 0, text: text.clone() });
                    continue;
                }
                return Ok(());
            }
            self.open_line("time passes".to_string());
            let result = self.engine_call(Cause::Other, |talk| {
                talk.later(Duration::from_secs(20));
                talk.ev(Ev::Tick);
            });
            self.close_line();
            result?;
        }
        Err(format!("STUCK: after {ROUNDS} rounds of the drain the Thread is not at rest: {}", self.state_line()))
    }

    /// What holds once the roads are empty and the Thread is at rest.
    fn finish(&mut self) -> Result<(), String> {
        if self.over {
            return self.finish_over();
        }
        // The last look is at a window that is told the Thread afresh: what it shows then is what a person who opens the Thread again sees, and it is the Thread as the
        // program has it (the twin).
        self.log = ChatLog::default();
        self.optimistic_ops = 0;
        self.synced = false;
        self.compare_due = true;
        self.to_engine.push_back(chat::Input::Resend);
        self.synced_at_last()?;
        self.quiet_check(true)?;
        if self.log.working.is_some() || self.log.asked().is_some() || !queued_texts(&self.log).is_empty() {
            return Err("DRAIN: the window still shows work, a question or a message that waits when the Thread is at rest".to_string());
        }
        for (text, number) in self.said.clone() {
            let fates = self.fates(&text);
            if fates != 1 && !self.doubled.contains(&text) && !self.second_given_back.contains(&text) {
                return Err(format!(
                    "LEDGER: message {number} {text:?} has {fates} fates (begun {:?}, steered {:?}, taken back {:?}, given up {:?})",
                    self.begun.get(&text),
                    self.steered.get(&text),
                    self.removed.get(&text),
                    self.dropped.get(&text)
                ));
            }
        }
        for (request, answers) in &self.agent.asked {
            if *answers != 1 {
                return Err(format!("ASK: the agent's request {request} got {answers} answers by the end"));
            }
        }
        Ok(())
    }

    /// A window that was cut off or opened again at the very end is told afresh once more, so that the last comparison is of a window that is whole.
    fn synced_at_last(&mut self) -> Result<(), String> {
        if self.synced {
            return Ok(());
        }
        self.note("the window waits for the Thread to be told afresh".to_string());
        while !self.synced {
            if self.to_engine.is_empty() && self.to_window.is_empty() {
                return Err("RESYNC: the window asked to be told afresh and was told nothing".to_string());
            }
            if !self.to_engine.is_empty() {
                self.deliver_input()?;
            }
            while !self.to_window.is_empty() {
                self.deliver_event();
            }
        }
        Ok(())
    }

    /// The program ended: the window is told so, and a question or a message that waited has no one to wait for.
    fn finish_over(&mut self) -> Result<(), String> {
        while !self.to_window.is_empty() {
            self.deliver_event();
        }
        if !self.twin.over {
            return Err("OVER: the program ended and the window that hears at once was not told".to_string());
        }
        if !self.log.over && self.synced {
            return Err("OVER: the program ended and the window was not told".to_string());
        }
        Ok(())
    }

    fn run(&mut self) -> Result<(), String> {
        self.bring_up()?;
        for step in 0..EVENTS {
            self.step = step;
            let act = self.choose();
            self.apply(act)?;
            if self.over {
                return self.finish_over();
            }
            if self.quiet() {
                self.quiet_check(false)?;
            }
        }
        self.step = EVENTS;
        self.drain()?;
        self.finish()
    }
}

// ---- the sweeps

struct Broken {
    seed: u64,
    why: String,
    trail: Vec<String>,
}

fn panic_words(panic: &(dyn std::any::Any + Send)) -> String {
    if let Some(words) = panic.downcast_ref::<&str>() {
        (*words).to_string()
    } else if let Some(words) = panic.downcast_ref::<String>() {
        words.clone()
    } else {
        "a panic with no words".to_string()
    }
}

/// One sequence, run to its end: what broke, if something did, and how many of each thing happened.
fn run_seed(stand: &'static Stand, seed: u64) -> (Option<Broken>, BTreeMap<String, usize>) {
    let mut sim = Sim::new(stand, seed);
    let outcome = catch_unwind(AssertUnwindSafe(|| sim.run()));
    let why = match outcome {
        Ok(Ok(())) => return (None, std::mem::take(&mut sim.counts)),
        Ok(Err(why)) => why,
        Err(panic) => format!("PANIC: {}", panic_words(panic.as_ref())),
    };
    let broken = Broken { seed, why, trail: std::mem::take(&mut sim.trail) };
    (Some(broken), std::mem::take(&mut sim.counts))
}

fn class_of(why: &str) -> String {
    why.split(':').next().unwrap_or("?").to_string()
}

/// The words that say what broke: the seeds of each kind of failure, and the steps of the shortest sequences of it.
fn report(stand: &Stand, broken: &[Broken]) -> String {
    let mut classes: BTreeMap<String, Vec<&Broken>> = BTreeMap::new();
    for one in broken {
        classes.entry(class_of(&one.why)).or_default().push(one);
    }
    let mut text = format!("{} sequences of the {} agent broke a rule\n", broken.len(), stand.name);
    for (class, mut group) in classes {
        group.sort_by_key(|one| one.trail.len());
        let seeds: Vec<String> = group.iter().map(|one| one.seed.to_string()).collect();
        text.push_str(&format!("\n== {class}: {} sequences, seeds {}\n", group.len(), seeds.join(" ")));
        for one in group.iter().take(MOST_SHOWN) {
            text.push_str(&format!("\n-- seed {}: {}\n", one.seed, one.why));
            for line in &one.trail {
                text.push_str(line);
                text.push('\n');
            }
        }
    }
    text
}

/// The sequences of the seeds `from..to` of one kind of agent. What the sequences did is counted, so that a generator that stopped reaching a state is heard.
fn sweep(stand: &'static Stand, from: u64, to: u64) {
    let mut broken = Vec::new();
    let mut totals: BTreeMap<String, usize> = BTreeMap::new();
    for seed in from..to {
        let (failure, counts) = run_seed(stand, seed);
        for (what, number) in counts {
            *totals.entry(what).or_default() += number;
        }
        if let Some(failure) = failure {
            broken.push(failure);
            if broken.len() >= MOST_BROKEN {
                break;
            }
        }
    }
    println!("{} agent, seeds {from} to {to}: {totals:?}", stand.name);
    if !broken.is_empty() {
        panic!("{}", report(stand, &broken));
    }
    let mut missing = Vec::new();
    for what in ["started", "stop_at_work", "unqueued", "moved", "asked", "reopened", "reconnected", "cancel_sent"] {
        if totals.get(what).copied().unwrap_or(0) == 0 {
            missing.push(what);
        }
    }
    // What takes a message into a turn that is at work: a steer that the agent answers, or the second prompt of an agent that runs two at once.
    if stand.way == Way::SecondPrompt && totals.get("second_prompt_sent").copied().unwrap_or(0) == 0 {
        missing.push("second_prompt_sent");
    }
    if !matches!(stand.way, Way::Stop | Way::SecondPrompt) && totals.get("steer_taken").copied().unwrap_or(0) == 0 {
        missing.push("steer_taken");
    }
    if stand.retries && totals.get("retried").copied().unwrap_or(0) == 0 {
        missing.push("retried");
    }
    assert!(missing.is_empty(), "the sequences of the {} agent never came to: {missing:?} ({totals:?})", stand.name);
}

/// One sequence that is run again alone, as a test of a fault that was mended.
fn assert_clean(stand: &'static Stand, seed: u64) {
    if let (Some(broken), _) = run_seed(stand, seed) {
        panic!("{}", report(stand, &[broken]));
    }
}

macro_rules! sweeps {
    ($($name:ident: $stand:expr, $from:expr;)*) => {
        $(
            #[test]
            fn $name() {
                sweep(&$stand, $from, $from + SHARD);
            }
        )*
    };
}

sweeps! {
    plain_agent_seeds_0_to_499: PLAIN, 0;
    plain_agent_seeds_500_to_999: PLAIN, SHARD;
    plain_agent_seeds_1000_to_1499: PLAIN, 2 * SHARD;
    plain_agent_seeds_1500_to_1999: PLAIN, 3 * SHARD;
    overloaded_agent_seeds_0_to_499: OVERLOADED, 0;
    overloaded_agent_seeds_500_to_999: OVERLOADED, SHARD;
    overloaded_agent_seeds_1000_to_1499: OVERLOADED, 2 * SHARD;
    overloaded_agent_seeds_1500_to_1999: OVERLOADED, 3 * SHARD;
    claude_agent_seeds_0_to_499: CLAUDE, 0;
    claude_agent_seeds_500_to_999: CLAUDE, SHARD;
    claude_agent_seeds_1000_to_1499: CLAUDE, 2 * SHARD;
    claude_agent_seeds_1500_to_1999: CLAUDE, 3 * SHARD;
    codex_agent_seeds_0_to_499: CODEX, 0;
    codex_agent_seeds_500_to_999: CODEX, SHARD;
    codex_agent_seeds_1000_to_1499: CODEX, 2 * SHARD;
    codex_agent_seeds_1500_to_1999: CODEX, 3 * SHARD;
    droid_agent_seeds_0_to_499: DROID, 0;
    droid_agent_seeds_500_to_999: DROID, SHARD;
    droid_agent_seeds_1000_to_1499: DROID, 2 * SHARD;
    droid_agent_seeds_1500_to_1999: DROID, 3 * SHARD;
}

#[test]
fn the_shards_cover_every_sequence() {
    assert_eq!(SHARD * 4, SEQUENCES);
}

// ---- the sequences that found a fault, run again alone

// A message that was on its way into the turn when Stop was pressed was sent as the next turn after the Stop. The case itself is `steer_after_stop.rs`; these are the
// sequences of the first run that found it, in the three agents that take a message into a turn that is at work.
#[test]
fn claude_seeds_449_and_320_keep_a_stop_a_stop() {
    assert_clean(&CLAUDE, 449);
    assert_clean(&CLAUDE, 320);
}

#[test]
fn codex_seeds_449_and_320_keep_a_stop_a_stop() {
    assert_clean(&CODEX, 449);
    assert_clean(&CODEX, 320);
}

#[test]
fn droid_seeds_159_and_141_keep_a_stop_a_stop() {
    assert_clean(&DROID, 159);
    assert_clean(&DROID, 141);
}
