//! dsh over its SDK: a second bridge for the agent, beside the one that ACP gives it, chosen by the card (`SdkRoute`) and never by a name.
//!
//! `dsh --profile sdk` runs the runtime that dsh's own programs are built on and speaks JSON-RPC 2.0 over its input and output, one message to a line. What it says is not ACP: a session
//! is told as the durable facts of its log (`session.event`, `session.status`), a message sent while a turn runs is queued at the server and read by the turn at its next step, there is
//! no cancel and no close, and the server asks the client for a decision on an operation (`approval/request`) and for the answer to a question of the agent's (`user-question/ask`).
//! This bridge sits between that and the engine, as omp's does for its own protocol (`omp_rpc`): the engine speaks ACP to it, and it speaks the SDK's wire to the program.
//!
//! The parts, one file each: `wire` (the names and the lines for the server), `events` (every kind of event and what it becomes), `ask` (decisions and questions), `helpers` (the agent's
//! helpers), `signals` (what the program says to the agent for a helper or a job that settled), `commands` (its modes and its own commands, which the server runs on a query and not on a prompt), and here the state of the
//! connection and of the turn.
//!
//! What the Thread needs of the agent is told in ACP's words: the words of the agent and its thoughts (`agent_message_chunk`, `agent_thought_chunk`), a call with its result and its kind
//! (`tool_call`, `tool_call_update`), the plan of the model's own tasks (`plan`), the use of the context (`usage_update`, once the size of the window is known: no cost is on the wire), and the end of
//! a turn with its reason (the answer to the prompt).
//!
//! A message that comes while a turn runs goes to the server at once, as the second `session/prompt` that it is: the server keeps it durably and the turn reads it at its next step. The answer
//! to that prompt comes with the end of the turn that read it, which is what the engine waits for; one that the turn ended before reading stays at the server for the next turn, and the Thread is told so.
//!
//! A Stop is the end of the process, since the server has nothing that cancels: the bridge answers the turn `cancelled` at once and says (`STOPPED`) that the process is to be ended and begun again,
//! which the loop that runs the agent does (`cli::resume_after_stop`); the new bridge is told, as its first line (`RESUME`), what the old one knew, opens the server again and asks it to take the session back
//! (`session/resume`, with the id that the session has been known by from the start), and what the person typed meanwhile waits and is sent when it is open. A Stop that finds nothing at the server
//! (the new process is not open yet) ends nothing: a second Stop never begins a second process. The new bridge tells the engine that it starts (`RESTARTING`) and that its server is open, or was given up on (`OPEN`):
//! the Thread says that dsh starts again and that what is typed waits, and says so once more where the server takes longer than a first start of dsh is given (`engine/second_start.rs`).

mod ask;
mod commands;
mod events;
mod helpers;
mod signals;
mod wire;

#[cfg(test)]
pub(in crate::acp) mod stand_in;
#[cfg(test)]
mod tests;

use self::events::{Mark, Over};
use super::*;
use crate::vendors::AgentRoute;
use std::collections::HashSet;
use std::time::SystemTime;

/// The notice by which a bridge that was stopped asks the loop that runs the agent to end the process and begin another (`Stopped`).
pub(super) const STOPPED: &str = "_cursio/dsh_sdk_stopped";

/// The notice that is the first line of the bridge of a process that was begun again after a Stop: what the one before it knew.
const RESUME: &str = "_cursio/dsh_sdk_resume";

/// The notices by which the bridge of a process that was begun again after a Stop tells the engine that it starts again (`RESTARTING`, said with the first line it hears) and that the server is
/// open again, or was given up on (`OPEN`): the engine says the one and counts the time until the other (`engine/second_start.rs`).
pub(super) const RESTARTING: &str = "_cursio/dsh_sdk_restarting";
pub(super) const OPEN: &str = "_cursio/dsh_sdk_open";

/// The key of the answer to a prompt that a command ended well with no word of its own, by which the bridge says that the effect of the command comes as updates and may come after this answer, and which kinds of update
/// they are (`commands::effect_updates`). The engine does not say that the agent answered nothing to the command until they have had a moment to come (`engine/late_state.rs`); an answer without the key is read as it always was.
pub(super) const STATE_FOLLOWS: &str = "stateFollows";

/// The notice that carries one line for the server through the channel that the engine's lines go by. What the reader of the bridge has to say to the server (the request that opens a session, the
/// answer to a decision, a refusal) is said to the writer, which is the thread that holds the server's input, and every line that the writer is given is first read as one of the engine's: a request
/// that the bridge makes of the server (`initialize`, `session/resume`) would be read as the engine's own, so each is carried in this notice and the writer sends what is in it as it is.
const SEND: &str = "_cursio/dsh_sdk_send";

/// A line for the server, carried as a line that the writer reads as the bridge's own (`SEND`).
fn carried(line: &str) -> String {
    json!({"jsonrpc": "2.0", "method": SEND, "params": {"line": line}}).to_string()
}

/// Where in its answer to `initialize` the bridge says that it takes a message into the turn that runs (the card reads it: `VendorAcpQuirks::prompt_in_turn_flag`).
pub(crate) const PROMPT_WHILE_RUNNING: &str = "/agentCapabilities/_meta/dsh/promptWhileRunning";

/// Where it says that the agent begins turns of its own, with no prompt of the Thread's open (the rounds of a goal, the fire of a reminder, a message that a turn ended before it read and the server runs next): the card
/// reads it (`VendorAcpQuirks::starts_own_turns`), and the engine then follows such a turn as one of the Thread's, Working with its Stop.
pub(crate) const STARTS_OWN_TURNS: &str = "/agentCapabilities/_meta/dsh/startsOwnTurns";

/// The last generation that a bridge was given: each bridge has the next, so that the loop that runs the agent knows a request of a bridge that is not the newest for a stale one.
static LATEST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Whether this is the generation of the newest bridge.
pub(super) fn is_latest(generation: u64) -> bool {
    LATEST.load(std::sync::atomic::Ordering::Acquire) == generation
}

/// The code of a request whose parameters are not what it needs (JSON-RPC's "invalid params").
const INVALID_PARAMS: i64 = -32602;

/// The most messages that wait for the server to open: past it a message is refused, so that a server that never opens does not fill the memory.
const MOST_HELD: usize = 64;

/// The most ids of answered commands that are kept (`DshSdkBridge::answered`): a bound, so that a Thread that runs for weeks does not grow without end.
const MOST_ANSWERED: usize = 64;

/// Whether this start line is the one of an agent whose card has an SDK route and says that it is on it (`dsh --profile sdk`).
pub(crate) fn is_sdk_command(command: &[String]) -> bool {
    crate::vendors::acp_vendor(command, "", false).and_then(|card| card.acp_quirks.sdk_route()).is_some_and(|route| route.is_on(command))
}

/// The line that a Thread of an agent with a second way in is started with, on the route that is chosen for it (`[agent_route]` and the environment's word, `config::route_for_line`): where it is the
/// SDK's, the card's own flag is moved to the SDK's value. Any other line is returned as it was, and a line that already says the SDK's value is never moved back: it is what the person wrote.
pub(super) fn routed(command: &[String]) -> Vec<String> {
    let Some(route) = crate::vendors::acp_vendor(command, "", false).and_then(|card| card.acp_quirks.sdk_route()) else {
        return command.to_vec();
    };
    match crate::config::route_for_line(command) {
        AgentRoute::Sdk => route.put_on(command, AgentRoute::Sdk),
        AgentRoute::Acp => command.to_vec(),
    }
}

/// What a Stop asks of the loop that runs the agent: end the process and begin another, say what the new bridge is to know, and give the engine its answers.
pub(super) struct Stopped {
    /// Which bridge asked: a request of a bridge that is not the one that runs is stale and ends nothing.
    pub(super) generation: u64,
    /// The first line of the new bridge.
    pub(super) resume: String,
    /// What the engine waits for: the answers of the prompts that were cut off. They go to the engine before the process is ended, so that a Thread shows `Stopped` at once.
    pub(super) answers: Vec<Message>,
}

/// The request that a notice is, if it is that of a bridge that was stopped.
pub(super) fn stopped_of(message: &Message) -> Option<Stopped> {
    let Message::Notice { method, params } = message else { return None };
    if method != STOPPED {
        return None;
    }
    let answers = params
        .get("answers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|answer| Some(Message::Response { id: answer.get("id")?.clone(), result: Ok(answer.get("result")?.clone()) }))
        .collect();
    Some(Stopped { generation: params.get("generation").and_then(Value::as_u64)?, resume: text(params, "resume")?.to_string(), answers })
}

/// Where the connection to the server is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Link {
    /// Nothing was written to the server.
    Fresh,
    /// `initialize` was written.
    Starting,
    /// `session/resume` was written.
    Resuming,
    /// The session is open: a message goes to the server as it comes.
    Ready,
    /// The server was begun again after a Stop and would not take the session back: the next message tries once more.
    Unresumed,
    /// A Stop ended the process (or it could not start): nothing it says is heard and nothing is said to it.
    Stopped,
}

/// What opens the session, and who waits for it.
enum Opening {
    /// `session/new`, by the id of the engine's request.
    New(Value),
    /// `session/resume` or `session/load`, by the id of the engine's request.
    Resume(Value),
    /// The process was begun again after a Stop: no request of the engine waits.
    Restart,
}

/// What a request that was made of the server is waiting to do with the answer.
enum Pending {
    Initialize,
    Resume,
    /// The receipt of a message, for the prompt of this id of the engine's.
    Prompt(Value),
    /// The answer to a `session/query`, and what it was asked for.
    Query(Query),
    Shutdown,
}

/// What a `session/query` was asked for, so that whoever waits for its end is answered by it.
enum Query {
    /// A command that the person typed: the prompt of this id of the engine's is over when it ends.
    Command { engine_id: Value, name: &'static str },
    /// A change of the mode that the engine asked for, by the id of its request: whether the mode asked for is plan, whether the Thread showed plan before it (to put it back where it fails), and whether the answer holds
    /// the options (a change of an option) or is empty (`session/set_mode`).
    Mode { engine_id: Value, plan: bool, was: bool, options: bool },
    /// A change of the permission preset that the engine asked for, by the id of its request: the preset asked for, which is the one the Thread shows once the command is done, and the answer holds the options.
    Preset { engine_id: Value, preset: String },
    /// A press on a button of the goal's line, by the id of the engine's request: `/goal pause`, `/goal resume` or `/goal clear`. The answer is empty; what the line shows comes from the server's own `goal/change`.
    Goal { engine_id: Value },
    /// `/plan` said again to a process that was begun again after a Stop: nobody waits for it, and a refusal puts the Mode control right.
    Again,
}

impl Query {
    /// The command's name, for what is said of it.
    fn name(&self) -> &'static str {
        match self {
            Query::Command { name, .. } => name,
            Query::Mode { .. } | Query::Again => "plan",
            Query::Preset { .. } => "permission",
            Query::Goal { .. } => "goal",
        }
    }
}

/// The last query that was answered as done, kept until what the server says of its end comes or the next query is asked: a notice that says it failed after all (a server that answers when it TOOK the command and
/// says its end after) is not lost.
struct Last {
    name: &'static str,
    /// For a change of the mode, whether the Thread showed plan before it, to put it back.
    was_plan: Option<bool>,
    /// For a change of the permission preset, the preset that the Thread showed before it (none where it showed none), to put it back.
    was_preset: Option<Option<String>>,
    /// The id that the server gave to the command (`commands::command_id`), where its answer or the notice of its end said it: what the server says later of another command is not news about this one (`query_over`).
    command: Option<String>,
}

/// How a query ended, as the failure that the engine is answered with where it failed.
fn outcome_of(ended: commands::Ended, query: &Query) -> Result<Option<String>, Failure> {
    match ended {
        commands::Ended::Done(words) => Ok(words),
        commands::Ended::Failed(why) => Err(Failure { code: INTERNAL_ERROR, message: failure_words(query, &why), data: None }),
    }
}

/// The words of a failed query that the engine is answered with: dsh's own reason after the name of the command (`dsh did not take /plan: ...`), but for a press on the goal's line the reason alone, for the
/// engine's own sentence about a press that was refused already names the agent and the action.
fn failure_words(query: &Query, why: &str) -> String {
    if matches!(query, Query::Goal { .. }) { why.to_string() } else { commands::refused_words(query.name(), why) }
}

/// A message that the engine sent as a prompt, as the bridge keeps it until the turn that reads it is over.
struct Prompt {
    /// The id of the engine's `session/prompt`, which is answered when the turn that read it is over.
    engine_id: Value,
    /// The first words of the message, to know it among the messages that the stream says were read, where its receipt is not here yet.
    said: Option<String>,
    /// The id that the server queued it under (`messageId`).
    receipt: Option<String>,
    /// Whether the stream said that a step took it.
    read: bool,
    /// Whether it was sent while a turn ran.
    steer: bool,
}

/// What a line said to the bridge came to: lines for the server, and messages for the engine.
#[derive(Default)]
struct Said {
    to_server: Vec<String>,
    to_engine: Vec<Message>,
}

impl Said {
    fn server(&mut self, line: String) {
        self.to_server.push(line);
    }

    fn engine(&mut self, message: Message) {
        self.to_engine.push(message);
    }

    /// An update of the session, as ACP's `session/update`.
    fn update(&mut self, session: &str, update: Value) {
        self.to_engine.push(Message::Notice { method: "session/update".to_string(), params: json!({"sessionId": session, "update": update}) });
    }

    /// A quiet note in the Thread, in the words of the agent.
    fn note(&mut self, session: &str, words: String) {
        self.update(session, json!({"sessionUpdate": "notice", "level": "info", "message": words}));
    }

    fn done(self) -> (Vec<String>, Vec<Message>) {
        (self.to_server, self.to_engine)
    }
}

fn refused(id: Value, code: i64, message: String) -> Message {
    Message::Response { id, result: Err(Failure { code, message, data: None }) }
}

/// The answer to `initialize` that the engine is given at once: no word of it is the server's, which is asked when a session is opened. It says the one thing that makes the engine send a
/// message into a turn that runs as the prompt that it is (`PROMPT_WHILE_RUNNING`), that the agent begins turns of its own (`STARTS_OWN_TURNS`), that sessions can be taken back (`resume`) and none can
/// be loaded: what a session said is read from its own file by the card (`local_history`). It also says, the way the agents that keep their goal as the state of the session do (`air`), that the goal is
/// acted on by `_session/goal` for the three actions that `/goal` has a form of (`commands::goal_actions`).
fn initialized() -> Value {
    json!({
        "protocolVersion": PROTOCOL,
        "agentInfo": {"name": "dsh", "title": "dsh", "version": "sdk"},
        "agentCapabilities": {
            "loadSession": false,
            "promptCapabilities": {"image": true, "embeddedContext": true},
            "sessionCapabilities": {"resume": {}},
            "_meta": {"dsh": {"promptWhileRunning": true, "startsOwnTurns": true}},
        },
        // The session's goal is acted on by `_session/goal`, for the actions that dsh has a form of `/goal` for: the engine keeps such a goal as the state of the session and draws a button for each action listed.
        "_meta": {"jetbrains": {"air": {"version": super::air::VERSION, "capabilities": [], "goal": {"controlMethod": super::air::GOAL_METHOD, "actions": commands::goal_actions()}}}},
        "authMethods": [],
    })
}

/// The first words of the first text block of a message, as the stream will say them when the message is read.
fn first_words(blocks: &[Value]) -> Option<String> {
    blocks.iter().filter(|block| text(block, "type") == Some("text")).find_map(|block| text(block, "text")).and_then(|words| words.lines().map(str::trim).find(|line| !line.is_empty()).map(str::to_string))
}

/// What the server refused when it was asked to take a session back, told by the words it used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refusal {
    /// Another process has the session open (the first process is still alive).
    Occupied,
    /// There is no such session.
    Missing,
    /// Its log cannot be read, or was written by a version that this one does not read.
    Unreadable,
    Other,
}

fn refusal_of(failure: &Failure) -> Refusal {
    let said = failure.said().to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| said.contains(word));
    if has(&["occupied", "already owned", "in use", "active write"]) {
        Refusal::Occupied
    } else if has(&["not found", "no such", "does not exist", "missing", "unknown session"]) {
        Refusal::Missing
    } else if has(&["unreadable", "corrupt", "incompatible", "unsupported", "version"]) {
        Refusal::Unreadable
    } else {
        Refusal::Other
    }
}

/// What the person is told when dsh would not take a session back after it was stopped, in plain words and with the way on: where another dsh has the session open, that it is open there and what
/// to do; where it is gone or cannot be read, that a new Thread is the way on.
fn resume_failed_words(failure: &Failure) -> String {
    use crate::io_words::with_next;
    match refusal_of(failure) {
        Refusal::Occupied => with_next(tr!("This session is open in another dsh"), tr!("Close it there, or wait for it to end, and send your message again")),
        Refusal::Missing => with_next(tr!("dsh has no record of this session any more"), tr!("Start a new Thread to go on")),
        Refusal::Unreadable => with_next(tr!("dsh could not read the history of this session"), tr!("Start a new Thread to go on")),
        Refusal::Other => with_next(&tr_f!("dsh could not take the session back: {why}", why = cut(failure.said().lines().next().unwrap_or_default(), 200)), tr!("Send your message again to try once more")),
    }
}

/// What the person is told when dsh's SDK could not start at all (`initialize` was refused).
fn start_failed_words(failure: &Failure) -> String {
    crate::io_words::with_next(&tr_f!("dsh could not start over its SDK: {why}", why = cut(failure.said().lines().next().unwrap_or_default(), 200)), tr!("To use dsh the usual way again, set dsh = \"acp\" under [agent_route] in the settings file"))
}

/// The failure that the engine is given for a session that could not be taken back. Where another process has it, the engine reads the words of a held session (`HELD_SESSION_PHRASES`) and waits
/// for the other to let go, so the words of the failure are English and say so whatever the language of the window: they are the wire's, as an agent's own are.
fn resume_failure(failure: Failure) -> Failure {
    if refusal_of(&failure) != Refusal::Occupied || HELD_SESSION_PHRASES.iter().any(|phrase| failure.said().to_lowercase().contains(phrase)) {
        return failure;
    }
    Failure { message: format!("{} (the session is already in use by another dsh)", failure.message), ..failure }
}

/// The folder that a request names, where it names one that is not empty.
fn folder_of(params: &Value, other: &Path) -> PathBuf {
    text(params, "cwd").map(str::trim).filter(|folder| !folder.is_empty()).map_or_else(|| other.to_path_buf(), PathBuf::from)
}

/// The stateful bridge: the engine's ACP in, dsh's SDK out, and the other way round.
pub(crate) struct DshSdkBridge {
    /// Which process this bridge serves, by the order the bridges were made in (`LATEST`).
    generation: u64,
    link: Link,
    opening: Option<Opening>,
    next_id: u64,
    pending: HashMap<u64, Pending>,
    cwd: PathBuf,
    /// The id of the session, which is the one the Thread keeps and the server's log is under.
    session: Option<String>,
    /// What the engine said while the server was not open, in the order it said it.
    held: Vec<String>,
    prompts: VecDeque<Prompt>,
    tracker: events::Tracker,
    helpers: helpers::Helpers,
    asks: ask::Asks,
    /// The background jobs of the agent that began and did not settle.
    jobs: HashSet<String>,
    /// The last query that was answered as done (`Last`).
    last_query: Option<Last>,
    /// The ids that the server gave to the commands that are over, the newest last (`MOST_ANSWERED`). A command may end its activity long after its answer (a goal ends after its rounds): the notice that says so names the
    /// command, and is not the end of a query that waits now.
    answered: VecDeque<String>,
    /// This bridge was begun again after a Stop and has not told the engine that its server is open, or given up on (`OPEN`).
    restarted: bool,
}

impl DshSdkBridge {
    pub(crate) fn new() -> DshSdkBridge {
        DshSdkBridge {
            generation: LATEST.fetch_add(1, std::sync::atomic::Ordering::AcqRel) + 1,
            link: Link::Fresh,
            opening: None,
            next_id: 0,
            pending: HashMap::new(),
            cwd: PathBuf::new(),
            session: None,
            held: Vec::new(),
            prompts: VecDeque::new(),
            tracker: events::Tracker::default(),
            helpers: helpers::Helpers::default(),
            asks: ask::Asks::default(),
            jobs: HashSet::new(),
            last_query: None,
            answered: VecDeque::new(),
            restarted: false,
        }
    }

    /// The id of the next request that is made of the server, and what is to be done with its answer.
    fn ask_server(&mut self, what: Pending) -> u64 {
        self.next_id += 1;
        self.pending.insert(self.next_id, what);
        self.next_id
    }

    /// What the engine said, as lines for the server and messages for the engine.
    pub(crate) fn hear_engine(&mut self, line: &str) -> (Vec<String>, Vec<Message>) {
        let mut said = Said::default();
        if self.link == Link::Stopped {
            return said.done();
        }
        match parse(line) {
            Some(Message::Request { id, method, params }) => self.engine_asks(id, &method, &params, line, &mut said),
            Some(Message::Notice { method, params }) => self.engine_says(&method, &params, &mut said),
            Some(Message::Response { id, result }) => {
                if let Some(answer) = self.asks.answered(&id, &result) {
                    said.server(answer);
                }
            }
            None => {}
        }
        said.done()
    }

    fn engine_asks(&mut self, id: Value, method: &str, params: &Value, line: &str, said: &mut Said) {
        match method {
            "initialize" => said.engine(Message::Response { id, result: Ok(initialized()) }),
            "session/new" => {
                self.cwd = folder_of(params, &self.cwd);
                self.begin_session(super::omp_copy::new_id(SystemTime::now()), Opening::New(id), said);
            }
            "session/resume" | "session/load" => match text(params, "sessionId").map(str::trim).filter(|session| !session.is_empty()) {
                Some(session) => {
                    self.cwd = folder_of(params, &self.cwd);
                    self.begin_session(session.to_string(), Opening::Resume(id), said);
                }
                None => said.engine(refused(id, INVALID_REQUEST, format!("{method} names no session"))),
            },
            "session/prompt" => self.prompt(id, params, line, said),
            "session/set_config_option" => match text(params, "configId") {
                Some(option) if commands::is_mode_option(option) => self.change_mode(id, text(params, "value"), true, line, said),
                Some(option) if commands::is_permission_option(option) => self.change_preset(id, text(params, "value"), line, said),
                other => said.engine(refused(id, INVALID_PARAMS, format!("dsh over its SDK has no option `{}`", other.unwrap_or_default()))),
            },
            "session/set_mode" => self.change_mode(id, text(params, "modeId"), false, line, said),
            super::air::GOAL_METHOD => self.press_goal(id, text(params, "action"), line, said),
            other => said.engine(refused(id, NO_SUCH_METHOD, format!("dsh over its SDK takes no `{other}`"))),
        }
    }

    fn engine_says(&mut self, method: &str, params: &Value, said: &mut Said) {
        match method {
            "session/cancel" => self.stop(said),
            RESUME => self.take_over(params, said),
            SEND => {
                if let Some(line) = text(params, "line") {
                    said.server(line.to_string());
                }
            }
            _ => {}
        }
    }

    /// A session is asked for: the server is opened first, or the session is taken at once where it is open already.
    fn begin_session(&mut self, session: String, opening: Opening, said: &mut Said) {
        // A session of another id is a new start of what the bridge knows of the session, as a Thread that opens another one in the same process has.
        if self.session.as_deref() != Some(&session) {
            self.tracker = events::Tracker::default();
            self.helpers = helpers::Helpers::default();
            self.prompts.clear();
        }
        self.session = Some(session);
        self.opening = Some(opening);
        match self.link {
            Link::Fresh => {
                let id = self.ask_server(Pending::Initialize);
                said.server(wire::request_line(id, wire::INITIALIZE, wire::initialize_params(&self.cwd, wire::PROVIDER, wire::MODEL)));
                self.link = Link::Starting;
            }
            Link::Ready | Link::Unresumed => self.open_session(said),
            Link::Starting | Link::Resuming | Link::Stopped => {}
        }
    }

    /// The server is up: a new session is told to the engine (the server makes it with the first message, by the id that was chosen), and a session that exists is taken back.
    fn open_session(&mut self, said: &mut Said) {
        match self.opening.take() {
            Some(Opening::New(id)) => {
                let session = self.session.clone().unwrap_or_default();
                said.engine(Message::Response { id, result: Ok(json!({"sessionId": session})) });
                self.announce(said);
                self.opened(said);
            }
            Some(opening @ (Opening::Resume(_) | Opening::Restart)) => {
                self.opening = Some(opening);
                self.resume(said);
            }
            None => self.opened(said),
        }
    }

    fn resume(&mut self, said: &mut Said) {
        let session = self.session.clone().unwrap_or_default();
        let id = self.ask_server(Pending::Resume);
        said.server(wire::request_line(id, wire::RESUME, json!({"sessionId": session})));
        self.link = Link::Resuming;
    }

    /// The session is open: what waited is sent, in the order it was said.
    fn opened(&mut self, said: &mut Said) {
        self.link = Link::Ready;
        self.settle_restart(said);
        for held in std::mem::take(&mut self.held) {
            let (to_server, to_engine) = self.hear_engine(&held);
            said.to_server.extend(to_server);
            said.to_engine.extend(to_engine);
        }
    }

    /// What the server answered.
    fn server_answered(&mut self, id: u64, result: Result<Value, Failure>, said: &mut Said) {
        let Some(what) = self.pending.remove(&id) else { return };
        match (what, result) {
            (Pending::Initialize, Ok(_)) => self.open_session(said),
            (Pending::Initialize, Err(failure)) => {
                self.settle_restart(said);
                let words = start_failed_words(&failure);
                match self.opening.take() {
                    Some(Opening::New(id) | Opening::Resume(id)) => said.engine(refused(id, failure.code, words.clone())),
                    Some(Opening::Restart) | None => {
                        // A message that waited is answered with the words; with none that waited, a note says them.
                        if self.give_up_held(Some(&words), said) == 0
                            && let Some(session) = self.session.clone()
                        {
                            said.update(&session, json!({"sessionUpdate": "notice", "level": "error", "message": words.clone()}));
                        }
                    }
                }
                self.give_up_held(Some(&words), said);
                self.link = Link::Stopped;
            }
            (Pending::Resume, Ok(_)) => {
                match self.opening.take() {
                    Some(Opening::Resume(id)) => {
                        said.engine(Message::Response { id, result: Ok(json!({})) });
                        self.announce(said);
                    }
                    Some(Opening::Restart) => self.plan_again(said),
                    Some(Opening::New(_)) | None => {}
                }
                self.opened(said);
            }
            (Pending::Resume, Err(failure)) => {
                self.link = Link::Unresumed;
                self.settle_restart(said);
                match self.opening.take() {
                    Some(Opening::Resume(id)) => said.engine(Message::Response { id, result: Err(resume_failure(failure)) }),
                    Some(Opening::Restart) | Some(Opening::New(_)) | None => {
                        let words = resume_failed_words(&failure);
                        // A message that waited is answered with the words; with none that waited, a note says them.
                        if self.give_up_held(Some(&words), said) == 0
                            && let Some(session) = self.session.clone()
                        {
                            said.update(&session, json!({"sessionUpdate": "notice", "level": "error", "message": words}));
                        }
                    }
                }
            }
            (Pending::Prompt(engine_id), Ok(receipt)) => {
                if let Some(prompt) = self.prompts.iter_mut().find(|prompt| prompt.engine_id == engine_id) {
                    prompt.receipt = text(&receipt, "messageId").map(str::to_string);
                }
            }
            (Pending::Prompt(engine_id), Err(failure)) => {
                // The server did not take the message: the prompt is over with the refusal, and what the engine did for a message that goes into a turn (`fail_pending_steer`) gives it back.
                self.prompts.retain(|prompt| prompt.engine_id != engine_id);
                said.engine(Message::Response { id: engine_id, result: Err(failure) });
            }
            (Pending::Query(query), result) => {
                let command = result.as_ref().ok().and_then(commands::command_id);
                let outcome = match result {
                    Ok(answer) => outcome_of(commands::ended(&answer), &query),
                    // A server that has no such method (an older dsh) or that refuses it says so in its own words, after the command's name.
                    Err(failure) => Err(Failure { message: failure_words(&query, &failure.said()), ..failure }),
                };
                self.finish_query(query, outcome, command, said);
            }
            (Pending::Shutdown, _) => {}
        }
    }

    /// What the Thread is told of the session once it is open: its mode and its commands, as the updates that any agent's options and commands come as, so that the answers to `session/new` and to `session/resume` are
    /// what they were and the engine reads these as it reads the options of every agent.
    fn announce(&mut self, said: &mut Said) {
        let Some(session) = self.session.clone() else { return };
        said.update(&session, commands::options_update(self.tracker.plan, self.tracker.preset.as_deref()));
        said.update(&session, commands::commands_update());
    }

    /// The process was begun again after a Stop and has taken the session back: where the Thread shows plan mode the server is asked for it once more, for nothing says that a session that was taken back is in the mode
    /// it was in, and a Mode control that says `plan` over a session that edits is worse than one that asks twice.
    fn plan_again(&mut self, said: &mut Said) {
        if !self.tracker.plan {
            return;
        }
        let Some(session) = self.session.clone() else { return };
        let request = self.ask_server(Pending::Query(Query::Again));
        said.server(wire::request_line(request, wire::QUERY, wire::query_params(&session, commands::plan_line(true))));
    }

    /// A change of the mode that the Mode control asked for: dsh's own `/plan` or `/plan off`, as a query. `options` is whether the engine asked it as a change of an option (the answer then holds the options) or as
    /// `session/set_mode`. A mode that the session is in already asks nothing.
    fn change_mode(&mut self, id: Value, mode: Option<&str>, options: bool, line: &str, said: &mut Said) {
        let Some(plan) = mode.and_then(commands::plan_named) else {
            said.engine(refused(id, INVALID_PARAMS, format!("dsh over its SDK has no mode `{}`", mode.unwrap_or_default())));
            return;
        };
        if self.wait_for_open(&id, line, said) {
            return;
        }
        let Some(session) = self.session.clone() else {
            said.engine(refused(id, INVALID_REQUEST, "no session is open".to_string()));
            return;
        };
        if plan == self.tracker.plan {
            said.engine(Message::Response { id, result: Ok(if options { commands::options_answer(plan, self.tracker.preset.as_deref()) } else { json!({}) }) });
            return;
        }
        self.last_query = None;
        let request = self.ask_server(Pending::Query(Query::Mode { engine_id: id, plan, was: self.tracker.plan, options }));
        said.server(wire::request_line(request, wire::QUERY, wire::query_params(&session, commands::plan_line(plan))));
    }

    /// A change of the permission preset that the Permissions control asked for: dsh's own `/permission <preset>`, as a query. The preset is the word of the option's row, which has to be one word that can stand in a line
    /// (`commands::preset_named`); one that the session is in already asks nothing.
    fn change_preset(&mut self, id: Value, value: Option<&str>, line: &str, said: &mut Said) {
        let Some(preset) = value.and_then(commands::preset_named) else {
            said.engine(refused(id, INVALID_PARAMS, format!("dsh over its SDK has no permission preset `{}`", value.unwrap_or_default())));
            return;
        };
        if self.wait_for_open(&id, line, said) {
            return;
        }
        let Some(session) = self.session.clone() else {
            said.engine(refused(id, INVALID_REQUEST, "no session is open".to_string()));
            return;
        };
        if self.tracker.preset.as_deref() == Some(preset) {
            said.engine(Message::Response { id, result: Ok(commands::options_answer(self.tracker.plan, self.tracker.preset.as_deref())) });
            return;
        }
        self.last_query = None;
        let request = self.ask_server(Pending::Query(Query::Preset { engine_id: id, preset: preset.to_string() }));
        said.server(wire::request_line(request, wire::QUERY, wire::query_params(&session, &commands::permission_line(preset))));
    }

    /// A press on a button of the goal's line (`_session/goal`, which the answer to `initialize` names): the action is one of the three that dsh has a form of `/goal` for, sent as a query. The engine is answered
    /// when the server says the command is over, and the line is redrawn from what the server says of the goal (`goal/change`), never from the press.
    fn press_goal(&mut self, id: Value, action: Option<&str>, line: &str, said: &mut Said) {
        let Some(goal_line) = action.and_then(commands::goal_line) else {
            said.engine(refused(id, INVALID_PARAMS, format!("dsh over its SDK has no goal action `{}`", action.unwrap_or_default())));
            return;
        };
        if self.wait_for_open(&id, line, said) {
            return;
        }
        let Some(session) = self.session.clone() else {
            said.engine(refused(id, INVALID_REQUEST, "no session is open".to_string()));
            return;
        };
        self.last_query = None;
        let request = self.ask_server(Pending::Query(Query::Goal { engine_id: id }));
        said.server(wire::request_line(request, wire::QUERY, wire::query_params(&session, goal_line)));
    }

    /// A query is over, with how it ended. A command that ended well answers the prompt that carried it (and says what it printed where that has no row of its own, `commands::says_words`); one that failed gives the
    /// engine the failure, which the Thread shows. A change of the mode that went through is the mode now, and one that failed leaves it as it was. The words of a refusal that the server gave are its own. `command` is the
    /// id that the server gave to the command, where what ended the query said it.
    fn finish_query(&mut self, query: Query, outcome: Result<Option<String>, Failure>, command: Option<String>, said: &mut Said) {
        let session = self.session.clone().unwrap_or_default();
        self.remember_command(command.as_deref());
        match (query, outcome) {
            (Query::Command { engine_id, name }, Ok(words)) => {
                let words = words.filter(|_| commands::says_words(name));
                let spoke = words.is_some();
                if let Some(words) = words {
                    said.note(&session, words);
                }
                self.last_query = Some(Last { name, was_plan: None, was_preset: None, command });
                let mut answer = json!({"stopReason": "end_turn"});
                // A command that ended with no word of its own is not yet one that was answered with nothing where its effect is an event, which may come after this answer: the engine is told which updates it waits for.
                if !spoke && let Some(kinds) = commands::effect_updates(name) {
                    answer[STATE_FOLLOWS] = json!(kinds);
                }
                said.engine(Message::Response { id: engine_id, result: Ok(answer) });
            }
            (Query::Command { engine_id, .. } | Query::Mode { engine_id, .. } | Query::Preset { engine_id, .. } | Query::Goal { engine_id }, Err(failure)) => said.engine(Message::Response { id: engine_id, result: Err(failure) }),
            (Query::Mode { engine_id, plan, was, options }, Ok(_)) => {
                self.last_query = Some(Last { name: "plan", was_plan: Some(was), was_preset: None, command });
                self.tracker.plan = plan;
                said.engine(Message::Response { id: engine_id, result: Ok(if options { commands::options_answer(plan, self.tracker.preset.as_deref()) } else { json!({}) }) });
            }
            (Query::Preset { engine_id, preset }, Ok(_)) => {
                let was = self.tracker.preset.replace(preset);
                self.last_query = Some(Last { name: "permission", was_plan: None, was_preset: Some(was), command });
                said.engine(Message::Response { id: engine_id, result: Ok(commands::options_answer(self.tracker.plan, self.tracker.preset.as_deref())) });
            }
            (Query::Goal { engine_id }, Ok(_)) => {
                self.last_query = Some(Last { name: "goal", was_plan: None, was_preset: None, command });
                said.engine(Message::Response { id: engine_id, result: Ok(json!({})) });
            }
            (Query::Again, Err(failure)) => {
                // The session is not in the mode that the Thread shows: the control is put right, and the person is told.
                self.tracker.plan = false;
                said.update(&session, commands::mode_update(false));
                said.update(&session, json!({"sessionUpdate": "notice", "level": "error", "message": failure.said()}));
            }
            (Query::Again, Ok(_)) => {}
        }
    }

    /// A command is over by what the server says of it (`session.query.completed`, the event `command/done`): the oldest query that waits is the one. Where none waits, its answer came already, and what is said now is news
    /// only when it is a failure: the command did not take after all, which the Thread says, and a change of the mode is put back. `command` is the id that the server gave to the command, where it says one: the end of a
    /// command whose answer came already (a goal ends after its rounds, long after it was set) is no end of a query that waits now, and the end of one command is no news of the query that was answered last, where that is another.
    fn query_over(&mut self, session: &str, ended: commands::Ended, command: Option<&str>, said: &mut Said) {
        let answered = command.is_some_and(|command| self.answered.iter().any(|known| known == command));
        let oldest = if answered { None } else { self.pending.iter().filter(|(_, what)| matches!(what, Pending::Query(_))).map(|(id, _)| *id).min() };
        if let Some(id) = oldest {
            if let Some(Pending::Query(query)) = self.pending.remove(&id) {
                let outcome = outcome_of(ended, &query);
                self.finish_query(query, outcome, command.map(str::to_string), said);
            }
            return;
        }
        if let (Some(command), Some(last)) = (command, self.last_query.as_ref())
            && last.command.as_deref().is_some_and(|own| own != command)
        {
            return;
        }
        let Some(last) = self.last_query.take() else { return };
        if let commands::Ended::Failed(why) = ended {
            said.update(session, json!({"sessionUpdate": "notice", "level": "error", "message": commands::refused_words(last.name, &why)}));
            if let Some(was) = last.was_plan {
                self.tracker.plan = was;
                said.update(session, commands::mode_update(was));
            }
            if let Some(was) = last.was_preset {
                self.tracker.preset = was;
                said.update(session, commands::options_update(self.tracker.plan, self.tracker.preset.as_deref()));
            }
        }
    }

    /// A command that the server gave this id is over for the query that waited for it: what is said of the id later is the end of a command that was answered (`query_over`). Kept up to `MOST_ANSWERED`, the oldest let go.
    fn remember_command(&mut self, command: Option<&str>) {
        let Some(command) = command else { return };
        if self.answered.iter().any(|known| known == command) {
            return;
        }
        if self.answered.len() >= MOST_ANSWERED {
            self.answered.pop_front();
        }
        self.answered.push_back(command.to_string());
    }

    /// What waited for the server to open is answered with the failure, each request that was held, and dropped. How many were answered.
    fn give_up_held(&mut self, why: Option<&str>, said: &mut Said) -> usize {
        let mut answered = 0;
        for held in std::mem::take(&mut self.held) {
            // A message, and a change of the mode that waited too: each is answered, so that the Thread never waits for what nobody will do.
            if let Some(Message::Request { id, .. }) = parse(&held) {
                let message = why.unwrap_or("dsh is not open").to_string();
                said.engine(refused(id, INTERNAL_ERROR, message));
                answered += 1;
            }
        }
        answered
    }

    /// Where a request of the engine that needs the server goes while the server is not open (`Link`): held until it opens, and the session taken back first where a Stop left it unresumed, or refused where too
    /// many wait. True where it was dealt with so and the caller has nothing more to do.
    fn wait_for_open(&mut self, id: &Value, line: &str, said: &mut Said) -> bool {
        match self.link {
            Link::Ready => false,
            Link::Unresumed => {
                if self.held.len() < MOST_HELD {
                    self.held.push(line.to_string());
                    self.opening = Some(Opening::Restart);
                    self.resume(said);
                } else {
                    said.engine(refused(id.clone(), INTERNAL_ERROR, "too many messages wait for dsh to open".to_string()));
                }
                true
            }
            Link::Fresh | Link::Starting | Link::Resuming => {
                if self.held.len() < MOST_HELD {
                    self.held.push(line.to_string());
                } else {
                    said.engine(refused(id.clone(), INTERNAL_ERROR, "too many messages wait for dsh to open".to_string()));
                }
                true
            }
            // Not reached today: `hear_engine` hears nothing once a Stop has ended the process, so no request gets this far. The arm stays so that a new way in cannot hold a request for a server that is
            // gone (it would wait for ever); `true` says that it was dealt with, and nothing is sent.
            Link::Stopped => true,
        }
    }

    /// A message of the person's.
    fn prompt(&mut self, id: Value, params: &Value, line: &str, said: &mut Said) {
        if self.wait_for_open(&id, line, said) {
            return;
        }
        let Some(session) = self.session.clone() else {
            said.engine(refused(id, INVALID_REQUEST, "no session is open".to_string()));
            return;
        };
        let (blocks, left) = wire::blocks_of(params.get("prompt").unwrap_or(&Value::Null));
        if blocks.is_empty() {
            said.engine(refused(id, INVALID_PARAMS, "the message has nothing that dsh takes".to_string()));
            return;
        }
        if left > 0 {
            // What the server cannot take is said, and not dropped in silence.
            said.note(
                &session,
                tr_n!(
                    left,
                    "{n} part of your message was not sent: dsh over its SDK takes text and pictures only",
                    "{n} parts of your message were not sent: dsh over its SDK takes text and pictures only"
                ),
            );
        }
        // A command of the program's own is run by a query, which reads it as that command: a prompt would give it to the model as words. It is answered when the server says that it is over (`query_over`).
        if let Some(typed) = commands::typed(&blocks) {
            // A line that is no command after all (`/permission` with no preset) is answered in the Thread and sent to nobody: the prompt ends as a command's does.
            if let Some(words) = commands::says_instead(&typed, self.tracker.preset.as_deref()) {
                said.note(&session, words);
                said.engine(Message::Response { id, result: Ok(json!({"stopReason": "end_turn"})) });
                return;
            }
            self.last_query = None;
            let request = self.ask_server(Pending::Query(Query::Command { engine_id: id, name: typed.name }));
            said.server(wire::request_line(request, wire::QUERY, wire::query_params(&session, &typed.line)));
            return;
        }
        // A message goes on from the command that came before it: what that command's end says later is no longer news to put right (`query_over`).
        self.last_query = None;
        let steer = !self.prompts.is_empty();
        let request = self.ask_server(Pending::Prompt(id.clone()));
        let words = first_words(&blocks);
        said.server(wire::request_line(request, wire::PROMPT, wire::prompt_params(&session, blocks)));
        self.prompts.push_back(Prompt { engine_id: id, said: words, receipt: None, read: false, steer });
    }

    /// A Stop. The server has nothing that cancels, so the turn is ended with the process; where nothing is at the server (it is not open yet) what waits is given up and no process is ended.
    fn stop(&mut self, said: &mut Said) {
        if self.link == Link::Stopped {
            return;
        }
        // A command that the server runs is at the server as a message is, and ends with the process too.
        let mut queries: Vec<u64> = self.pending.iter().filter(|(_, what)| matches!(what, Pending::Query(_))).map(|(id, _)| *id).collect();
        queries.sort_unstable();
        let at_the_server = self.link == Link::Ready && (!self.prompts.is_empty() || !queries.is_empty());
        // The turn's own prompt first, then each that was sent into it, then the queries, and then what waited for the server to open.
        let mut answers: Vec<Value> = self.prompts.drain(..).map(|prompt| json!({"id": prompt.engine_id, "result": {"stopReason": "cancelled"}})).collect();
        for id in queries {
            match self.pending.remove(&id) {
                Some(Pending::Query(Query::Command { engine_id, .. })) => answers.push(json!({"id": engine_id, "result": {"stopReason": "cancelled"}})),
                // A change of the mode that was cut off did not happen: the options go back as they were.
                Some(Pending::Query(Query::Mode { engine_id, options, .. })) => {
                    answers.push(json!({"id": engine_id, "result": if options { commands::options_answer(self.tracker.plan, self.tracker.preset.as_deref()) } else { json!({}) }}));
                }
                // A change of the preset that was cut off did not happen either, and a press on the goal's line that was cut off did nothing.
                Some(Pending::Query(Query::Preset { engine_id, .. })) => {
                    answers.push(json!({"id": engine_id, "result": commands::options_answer(self.tracker.plan, self.tracker.preset.as_deref())}));
                }
                Some(Pending::Query(Query::Goal { engine_id })) => answers.push(json!({"id": engine_id, "result": {}})),
                _ => {}
            }
        }
        for held in std::mem::take(&mut self.held) {
            match parse(&held) {
                Some(Message::Request { id, method, .. }) if method == "session/prompt" => answers.push(json!({"id": id, "result": {"stopReason": "cancelled"}})),
                // A change of the mode that waited for the process to open did not happen either, and the Thread waits for its answer as it does for a message's.
                Some(Message::Request { id, method, .. }) if method == "session/set_config_option" => answers.push(json!({"id": id, "result": commands::options_answer(self.tracker.plan, self.tracker.preset.as_deref())})),
                Some(Message::Request { id, method, .. }) if method == "session/set_mode" || method == super::air::GOAL_METHOD => answers.push(json!({"id": id, "result": {}})),
                _ => {}
            }
        }
        if !at_the_server {
            // Not a process to end: the answers go as the answers of the prompts that were cut off, with nothing to begin again.
            for answer in answers {
                if let (Some(id), Some(result)) = (answer.get("id"), answer.get("result")) {
                    said.engine(Message::Response { id: id.clone(), result: Ok(result.clone()) });
                }
            }
            return;
        }
        let Some(session) = self.session.clone() else { return };
        // What is at work is said before it ends: the process is what ends, and the helpers and the jobs go with it.
        let names = self.helpers.names();
        if !names.is_empty() {
            said.note(&session, tr_f!("Stopping dsh ends its process, so its subagents end with it: {names}", names = names.join(", ")));
        }
        if !self.jobs.is_empty() {
            said.note(&session, tr!("Stopping dsh ends its process, so the background jobs it runs end with it").to_string());
        }
        // What the Thread shows as waiting for the person, or at work, is taken back.
        for withdrawn in self.asks.withdraw_all() {
            said.engine(withdrawn);
        }
        for update in self.helpers.all_stopped() {
            said.update(&session, update);
        }
        self.jobs.clear();
        self.link = Link::Stopped;
        let resume = json!({
            "jsonrpc": "2.0",
            "method": RESUME,
            "params": {"session": session, "cwd": self.cwd.to_string_lossy(), "window": self.tracker.window, "plan": self.tracker.plan, "preset": self.tracker.preset},
        })
        .to_string();
        said.engine(Message::Notice { method: STOPPED.to_string(), params: json!({"generation": self.generation, "resume": resume, "answers": answers}) });
    }

    /// The first line of the bridge of a process that was begun again after a Stop: the session that goes on, the folder it is in, the size of the context window, which the new process does not say again, and whether
    /// the Thread shows plan mode.
    fn take_over(&mut self, params: &Value, said: &mut Said) {
        if self.link != Link::Fresh {
            return;
        }
        let Some(session) = text(params, "session").filter(|session| !session.is_empty()) else { return };
        self.cwd = folder_of(params, &self.cwd);
        // The session is the same one that the old process had, so what it knew is kept (`begin_session` begins again with what it knows of a session of another id).
        self.session = Some(session.to_string());
        self.tracker = events::Tracker::kept(params.get("window").and_then(Value::as_u64), params.get("plan").and_then(Value::as_bool).unwrap_or(false), text(params, "preset").map(str::to_string));
        // The engine says that it starts again, and counts what it takes: told before the server is asked, so that a failure of the start is heard after it.
        self.restarted = true;
        said.engine(Message::Notice { method: RESTARTING.to_string(), params: json!({}) });
        self.begin_session(session.to_string(), Opening::Restart, said);
    }

    /// The start that a Stop began is over, open or given up on: the engine stops counting it (`OPEN`). Nothing for a bridge that was not begun again.
    fn settle_restart(&mut self, said: &mut Said) {
        if std::mem::take(&mut self.restarted) {
            said.engine(Message::Notice { method: OPEN.to_string(), params: json!({}) });
        }
    }

    /// What the server said.
    pub(crate) fn hear_server(&mut self, line: &str) -> (Vec<String>, Vec<Message>) {
        let mut said = Said::default();
        if self.link == Link::Stopped {
            return said.done();
        }
        match parse(line) {
            Some(Message::Response { id, result }) => {
                if let Some(id) = id.as_u64() {
                    self.server_answered(id, result, &mut said);
                }
            }
            Some(Message::Request { id, method, params }) => self.server_asks(&id, &method, &params, &mut said),
            Some(Message::Notice { method, params }) => self.server_says(&method, &params, &mut said),
            None => {}
        }
        // What the reader has to say to the server goes to the writer, carried (`SEND`).
        let (to_server, to_engine) = said.done();
        (to_server.iter().map(|line| carried(line)).collect(), to_engine)
    }

    fn server_asks(&mut self, id: &Value, method: &str, params: &Value, said: &mut Said) {
        let Some(session) = self.session.clone() else {
            said.server(wire::refusal_line(id, INTERNAL_ERROR, "no session is open"));
            return;
        };
        let asked = match method {
            wire::APPROVAL => self.asks.approval(&session, id, params),
            wire::QUESTION => self.asks.question(&session, id, params),
            other => {
                said.server(wire::refusal_line(id, NO_SUCH_METHOD, &format!("the client has no handler for `{other}`")));
                return;
            }
        };
        match asked {
            ask::Asked::Card(card) => said.engine(card),
            ask::Asked::Answer(line) => said.server(line),
        }
    }

    fn server_says(&mut self, method: &str, params: &Value, said: &mut Said) {
        let Some(session) = self.session.clone() else { return };
        match method {
            wire::EVENT => self.event(&session, params, said),
            // The server says the status of every agent of the runtime, a helper's too: a helper that goes idle is no end of the Thread's turn. A status that names no session is the Thread's, as a notice of the end of a command is.
            wire::STATUS if text(params, "sessionId").is_none_or(|who| who == session) => {
                // The agent is quiet while a message that a step read is still waiting to be answered: the turn is over, though no `turn/end` came to say so.
                if text(params, "status") == Some("idle") && self.prompts.front().is_some_and(|prompt| prompt.read) {
                    self.turn_over(&session, Over::Done, said);
                }
            }
            wire::HELPER_BEGAN => {
                for update in self.helpers.began(&session, params) {
                    said.update(&session, update);
                }
            }
            wire::HELPER_ENDED => {
                for update in self.helpers.ended(&session, params) {
                    said.update(&session, update);
                }
            }
            wire::QUESTION_CANCELLED => {
                if let Some(withdrawn) = self.asks.cancelled(text(params, "requestId").unwrap_or_default()) {
                    said.engine(withdrawn);
                }
            }
            // The end of a query of the Thread's own session (a notice of another's is not what waits here, and falls to the arm below).
            wire::QUERY_COMPLETED if text(params, "sessionId").is_none_or(|who| who == session) => {
                self.query_over(&session, commands::ended(params), commands::command_id(params).as_deref(), said);
            }
            // A notice that this build does not know is left alone.
            _ => {}
        }
    }

    /// One event of a session of the runtime: of the Thread's own, it is told by what it is (`events`); of another (a helper's), what the helper was asked, which is a line of its row, and its words and
    /// calls, which are the updates of its own session (`helpers`): the Thread's own state (its turn, its prompts, its mode, its plan) is never moved by a helper's session.
    fn event(&mut self, session: &str, params: &Value, said: &mut Said) {
        let Some(event) = params.get("event") else { return };
        match text(params, "sessionId") {
            Some(who) if who == session => {
                let heard = self.tracker.hear(event);
                for update in heard.updates {
                    said.update(session, update);
                }
                for mark in heard.marks {
                    self.marked(session, mark, said);
                }
            }
            Some(child) => {
                for update in self.helpers.heard_child(child, event) {
                    said.update(session, update);
                }
                for update in self.helpers.read_child(child, event) {
                    said.update(child, update);
                }
            }
            None => {}
        }
    }

    fn marked(&mut self, session: &str, mark: Mark, said: &mut Said) {
        match mark {
            Mark::TurnOver(over) => self.turn_over(session, over, said),
            Mark::CommandDone(ended, command) => self.query_over(session, ended, command.as_deref(), said),
            Mark::Read { id, said: words, person } => self.read(session, id.as_deref(), words.as_deref(), person, said),
            Mark::JobOpened(id) => {
                if let Some(id) = id {
                    self.jobs.insert(id);
                }
            }
            Mark::JobSettled(id) => {
                if let Some(id) = id {
                    self.jobs.remove(&id);
                }
            }
            Mark::HelperCalled { call, input } => self.helpers.called(&call, &input),
            Mark::HelperCallOver(call) => self.helpers.call_over(&call),
            // What woke the agent is said as a note, with the helper's name where the signal is a helper's: the agent's own turn that follows answers it.
            Mark::Signal(signal) => {
                let name = signal.helper().and_then(|child| self.helpers.name_of(child));
                said.note(session, signals::words(&signal, name.as_deref()));
            }
        }
    }

    /// A message of the person's entered a step: it is the prompt that has its receipt, or its words, or the first that was not read. One that was sent into a turn is told, in the words of this agent, as read.
    fn read(&mut self, session: &str, id: Option<&str>, words: Option<&str>, person: bool, said: &mut Said) {
        if !person {
            return;
        }
        let by_receipt = id.and_then(|id| self.prompts.iter().position(|prompt| !prompt.read && prompt.receipt.as_deref() == Some(id)));
        let by_words = || self.prompts.iter().position(|prompt| !prompt.read && prompt.receipt.is_none() && prompt.said.is_some() && prompt.said.as_deref() == words);
        let Some(at) = by_receipt.or_else(by_words).or_else(|| self.prompts.iter().position(|prompt| !prompt.read)) else { return };
        self.prompts[at].read = true;
        if self.prompts[at].steer {
            said.note(session, tr!("dsh took your message into the turn that was running").to_string());
        }
    }

    /// A turn is over, with the reason that the server gave: the prompt that began it is answered (the engine waits for that), and so is each message that a step of it read. A message that it
    /// ended before reading stays at the server, which reads it in the turn that comes next: the Thread is told so, and the message is the next prompt that is answered.
    fn turn_over(&mut self, session: &str, over: Over, said: &mut Said) {
        let Some(first) = self.prompts.pop_front() else {
            // A turn that the server began itself (a round of a goal, a reminder's fire) has no message of the Thread's to answer. Nothing else tells the engine that it is over, and it ends such a turn a moment
            // after the `usage_update` that an agent says when it has finished (`own_turn_usage`), so the use of the context is said again here, where the end is known, rather than left to its guess of how long a quiet is.
            if let Some(usage) = self.tracker.usage() {
                said.update(session, usage);
            }
            return;
        };
        let (result, unread) = match &over {
            Over::Done => (Ok(json!({"stopReason": "end_turn"})), false),
            Over::Stopped => (Ok(json!({"stopReason": "cancelled"})), false),
            Over::Blocked => (Ok(json!({"stopReason": "refusal"})), false),
            Over::Cut => (Ok(json!({"stopReason": "max_tokens"})), false),
            Over::Failed { message, code } => {
                let words = if message.is_empty() { "dsh ended the turn with an error".to_string() } else { message.clone() };
                (Err(Failure { code: INTERNAL_ERROR, message: words, data: (!code.is_empty()).then(|| json!({"code": code})) }), !first.read)
            }
        };
        said.engine(Message::Response { id: first.engine_id, result: result.clone() });
        if unread {
            // The turn failed before it took the message, and the server keeps it at the head of its queue (its pages say so): the next message goes behind it.
            said.note(session, tr!("dsh did not read your message before the turn failed, and keeps it for the next turn").to_string());
        }
        let mut kept = false;
        for mut prompt in std::mem::take(&mut self.prompts) {
            if prompt.read {
                said.engine(Message::Response { id: prompt.engine_id.clone(), result: result.clone() });
            } else {
                prompt.steer = false;
                kept = true;
                self.prompts.push_back(prompt);
            }
        }
        if kept {
            said.note(session, tr!("dsh keeps your message for its next turn: the turn ended before it could be read").to_string());
        }
    }

    /// What is said to the server when the Thread is closed: `shutdown`, which makes the server save what it holds and end.
    pub(crate) fn on_input_closed(&mut self) -> Vec<String> {
        match self.link {
            Link::Fresh | Link::Starting | Link::Stopped => Vec::new(),
            Link::Resuming | Link::Ready | Link::Unresumed => {
                let id = self.ask_server(Pending::Shutdown);
                vec![wire::request_line(id, wire::SHUTDOWN, json!({}))]
            }
        }
    }
}
