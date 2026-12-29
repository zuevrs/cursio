//! The models of an agent read over a connection of its own, with no Thread (`acp::read_models_within`; build322): the first menu's tab of another agent lists that
//! agent's models at once, and for an agent whose card says `OneShot` (`vendors::model_list`) this is how they are asked for.
//!
//! The same shape as `list` and `write`: `Reader` is the whole conversation as a state machine that is given what the agent says and answers with what is to be sent, no
//! process and no clock, so that it is tested with no agent; `read_models_within` is the world around it, the program, what it says and a time that is up. The
//! conversation: `initialize`; `session/new` in a folder of Cursio's own with no tool to offer; the models are read from the answer exactly as a Thread of that agent
//! reads them (`configOptions`, and the older `models` as the select it is), so a list that is read here and a list that a Thread says are the same list; then the
//! session is let go of, `session/delete` where the agent says in `initialize` that it can delete one and `session/close` where it says it can close one, and the program
//! and the processes of its group are ended. No prompt is sent, so no turn is made and no model is used.
//!
//! The answer to `session/new` says more than the models: the level of effort that the agent is at and the ones it has (`thought_level`), which the foot of the agent's tab in the first menu
//! is made of (`small_jobs::heard`). They are read from the same `configOptions` by the same function as a Thread's (`settings_of`), and a read that made no session (`initialize` only) heard none.
//!
//! An agent whose answer to `initialize` lists its models (Grok CLI, `ModelList::Initialize`) is read by the same state machine told to stop at that answer (`Reader::from_initialize`): the models are taken
//! from `_meta.modelState` and no session is made, so there is nothing to let go of.

use super::cli::{Agent, Backlog, MOST_QUEUED, end_group, start_agent};
use super::*;

/// How long what the agent says to `session/close` or `session/delete` is waited for, each. The models are read by then, so an agent that is silent here is ended all the same.
const LETTING_GO_WAITS: Duration = Duration::from_secs(2);
/// The most that is kept of what an agent lists: a list longer than this is the agent's catalogue of a provider and not a choice of a person.
const MOST: usize = 1_000;

/// Words of an agent as one line of plain text (as `list` and `write` keep theirs): a control character and a blank are both a break between words.
fn one_line(words: &str) -> String {
    words.split(|ch: char| ch.is_whitespace() || ch.is_control()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// `initialize` was sent (the id is that of the request), and its answer is waited for.
    Starting(u64),
    /// `session/new` was sent.
    Making(u64),
    /// The models are read and the session is being let go of: this request was sent, and its answer is waited for.
    LettingGo(u64),
    Over,
}

/// The conversation of one read of an agent's models: `begin` is the first line to send, `hear` takes what the agent says and gives what is to be sent in return.
pub(super) struct Reader {
    cwd: String,
    who: String,
    ids: u64,
    step: Step,
    can_delete: bool,
    can_close: bool,
    session: Option<String>,
    /// What is still to be said to let go of the session: the methods, the one that is next last.
    to_say: Vec<&'static str>,
    rows: Vec<(String, String)>,
    why: Option<String>,
    /// The read stops at the answer to `initialize`, which lists the models: no session is made.
    from_initialize: bool,
    /// What the answer to `session/new` said of the agent's levels: none while no answer was heard, and `Some(None)` where the answer has none.
    levels: Option<Option<crate::chat::Setting>>,
}

/// What a read heard: the models, and the levels of effort the answer to `session/new` said (`Reader::levels`).
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub models: Vec<(String, String)>,
    /// The setting of the agent's levels as the agent said it: none where no session was made (a read that went no further than `initialize`), `Some(None)` where the answer has no levels.
    pub levels: Option<Option<crate::chat::Setting>>,
}

impl Reader {
    /// A read in this folder of an agent that is called `who` in the window (the word the Thread's own list is made with).
    pub(super) fn new(cwd: &str, who: &str) -> Reader {
        Reader {
            cwd: cwd.to_string(),
            who: who.to_string(),
            ids: 0,
            step: Step::Over,
            can_delete: false,
            can_close: false,
            session: None,
            to_say: Vec::new(),
            rows: Vec::new(),
            why: None,
            from_initialize: false,
            levels: None,
        }
    }

    /// A read that stops at the answer to `initialize`: the models are the ones that answer lists (`initialize_rows`), no `session/new` is sent, and nothing is made that would be let go of.
    pub(super) fn from_initialize(cwd: &str, who: &str) -> Reader {
        Reader { from_initialize: true, ..Reader::new(cwd, who) }
    }

    /// The first thing to say: `initialize`, which gives nothing that a person owns (no file system, no terminal) and asks for nothing.
    pub(super) fn begin(&mut self) -> String {
        self.ids += 1;
        self.step = Step::Starting(self.ids);
        request(
            self.ids,
            "initialize",
            json!({
                "protocolVersion": PROTOCOL,
                "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false},
                "clientInfo": {"name": "cursio", "title": "Cursio", "version": env!("CURSIO_VERSION")},
            }),
        )
    }

    pub(super) fn over(&self) -> bool {
        self.step == Step::Over
    }

    /// The models are read and the session is being let go of: the wait for the answers is short (`LETTING_GO_WAITS`).
    pub(super) fn letting_go(&self) -> bool {
        matches!(self.step, Step::LettingGo(_))
    }

    /// What the agent said. A request of its own is told no: nothing here owns a file, a terminal or a permission to give.
    pub(super) fn hear(&mut self, message: Message) -> Vec<String> {
        match message {
            Message::Request { id, .. } => vec![refuse(&id, NO_SUCH_METHOD, "this client reads the models of the agent and does nothing else")],
            Message::Notice { .. } => Vec::new(),
            Message::Response { id, result } => match (self.step, id.as_u64()) {
                (Step::Starting(want), Some(got)) if want == got => self.started(result),
                (Step::Making(want), Some(got)) if want == got => self.made(result),
                (Step::LettingGo(want), Some(got)) if want == got => self.let_go(),
                _ => Vec::new(),
            },
        }
    }

    fn stop(&mut self, why: String) -> Vec<String> {
        self.why = Some(one_line(&why));
        self.step = Step::Over;
        Vec::new()
    }

    fn started(&mut self, result: Result<Value, Failure>) -> Vec<String> {
        let result = match result {
            Ok(result) => result,
            Err(failure) => return self.stop(format!("it would not start: {}", failure.said())),
        };
        let version = result.get("protocolVersion").and_then(Value::as_u64);
        if version != Some(PROTOCOL) {
            return self.stop(match version {
                Some(other) => format!("the agent speaks version {other} of the Agent Client Protocol; Cursio speaks {PROTOCOL}"),
                None => "the agent did not say which version of the Agent Client Protocol it speaks".to_string(),
            });
        }
        if self.from_initialize {
            self.rows = initialize_rows(&self.who, &result);
            if self.rows.is_empty() {
                return self.stop("the agent's first answer lists no model".to_string());
            }
            self.step = Step::Over;
            return Vec::new();
        }
        let sessions = result.get("agentCapabilities").and_then(|agent| agent.get("sessionCapabilities"));
        let says = |name: &str| sessions.and_then(|sessions| sessions.get(name)).is_some_and(|value| !value.is_null());
        self.can_delete = says("delete");
        self.can_close = says("close");
        self.ids += 1;
        self.step = Step::Making(self.ids);
        // No tool is offered: a list of models is no reason to start a server for the agent.
        vec![request(self.ids, "session/new", json!({"cwd": self.cwd, "mcpServers": []}))]
    }

    fn made(&mut self, result: Result<Value, Failure>) -> Vec<String> {
        let made = match result {
            Ok(made) => made,
            Err(failure) if failure.wants_signing_in() => return self.stop("the agent wants you signed in before it lists its models".to_string()),
            Err(failure) => return self.stop(format!("it would not make a session: {}", failure.said())),
        };
        self.rows = model_rows(&self.who, &made);
        self.levels = Some(crate::small_jobs::levels_in(&settings_of(made.get("configOptions"))));
        self.session = text(&made, "sessionId").filter(|id| !id.is_empty()).map(str::to_string);
        // The session that was made is let go of whatever the models were, so that it is not left in the agent's list. The next to be said is the last of `to_say`: delete
        // first, while the session is alive, and close after.
        if self.session.is_some() {
            if self.can_close {
                self.to_say.push("session/close");
            }
            if self.can_delete {
                self.to_say.push("session/delete");
            }
        }
        self.let_go()
    }

    /// The next request that lets go of the session, or the end.
    fn let_go(&mut self) -> Vec<String> {
        match (self.to_say.pop(), &self.session) {
            (Some(method), Some(session)) => {
                self.ids += 1;
                self.step = Step::LettingGo(self.ids);
                vec![request(self.ids, method, json!({"sessionId": session}))]
            }
            _ => {
                self.step = Step::Over;
                Vec::new()
            }
        }
    }

    /// The agent did not answer to a request that lets go of the session in the time there is: the models are read, and the next one is said, or it is over.
    pub(super) fn waited_out(&mut self) -> Vec<String> {
        if self.letting_go() { self.let_go() } else { Vec::new() }
    }

    /// The agent ended before it was done, with this code if it had one, and what it said on its error output.
    pub(super) fn gone(&mut self, code: Option<i32>, log: &[String]) {
        if self.over() {
            return;
        }
        if self.letting_go() {
            // The models were read: an agent that ends when it is asked to let go of its session has done what was wanted of it.
            self.step = Step::Over;
            return;
        }
        let mut why = match code {
            Some(code) => format!("the agent ended (exit code {}) before it listed its models", crate::acp::exit_words(code)),
            None => "the agent ended before it listed its models".to_string(),
        };
        // The last line that says something, as it stands and not as the characters that turn a line round (`wire::is_turning`) would have it read.
        if let Some(last) = log.iter().rev().map(|line| crate::wire::without_turning(line).trim().to_string()).find(|line| !line.is_empty()) {
            why.push_str(&format!(": {}", crate::graphemes::head(&last, 200)));
        }
        self.stop(why);
    }

    /// No answer in the time there is.
    pub(super) fn timed_out(&mut self, within: Duration) {
        if self.over() {
            return;
        }
        if self.letting_go() {
            self.step = Step::Over;
            return;
        }
        self.stop(format!("the agent did not answer in {}", crate::elapsed::span(within.as_secs())));
    }

    /// What is read, with what the answer said of the levels: the models and the levels, or why there are no models.
    fn finish_heard(self) -> Result<Heard, String> {
        let levels = self.levels.clone();
        self.finish().map(|models| Heard { models, levels })
    }

    /// What is read: the models as a value and a title each, or why there are none.
    pub(super) fn finish(self) -> Result<Vec<(String, String)>, String> {
        if !self.rows.is_empty() {
            return Ok(self.rows);
        }
        Err(self.why.unwrap_or_else(|| "the agent listed no model".to_string()))
    }
}

/// The models a Thread of this agent would list from the same answer of `session/new`: the select of the model in `configOptions`, or else the older `models` field, which is
/// given to the reader of the newer one as the select it is, so that both are cut and kept the same way; then the rows that a Thread's own list is made of
/// (`chat_options::footer`). At most `MOST` of them, each value once.
pub(super) fn model_rows(who: &str, made: &Value) -> Vec<(String, String)> {
    let mut settings = settings_of(made.get("configOptions"));
    let has_model = settings.iter().any(|setting| setting.id == "model" || setting.category == "model");
    if !has_model && let Some(models) = made.get("models") {
        let options: Vec<Value> = models
            .get("availableModels")
            .and_then(Value::as_array)
            .map(|list| list.iter().filter_map(|model| Some(json!({"value": text(model, "modelId")?, "name": text(model, "name")}))).collect())
            .unwrap_or_default();
        let select = json!([{
            "id": "model", "name": "Model", "category": "model", "type": "select",
            "currentValue": text(models, "currentModelId").unwrap_or_default(), "options": options,
        }]);
        settings.extend(settings_of(Some(&select)));
    }
    let rows = crate::chat_options::footer(who, &settings).model.map(|control| control.rows).unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    rows.into_iter().filter(|row| !row.value.is_empty() && seen.insert(row.value.clone())).take(MOST).map(|row| (row.value, row.title)).collect()
}

/// The models that an agent lists in its answer to `initialize`, as Grok CLI does under `_meta.modelState` (the shape of the `models` field of a `session/new` answer, and the rows are made of it the
/// same way): none where the answer has no such list.
fn initialize_rows(who: &str, result: &Value) -> Vec<(String, String)> {
    match result.get("_meta").and_then(|meta| meta.get("modelState")) {
        Some(state) => model_rows(who, &json!({"models": state})),
        None => Vec::new(),
    }
}

// ---- the world -------------------------------------------------------------------------------

/// The models alone of `read_models_heard_within`, which is what the window reads with: the program that `command` starts is started in `cwd` (a folder of Cursio's own that the caller
/// takes away) and ended, with the processes of its group, when the read is over or `within` is up. `who` is what the agent is called in the window. The tests of the reader ask for no more.
#[cfg(any(test, test_support))]
pub fn read_models_within(command: &[String], cwd: &Path, who: &str, within: Duration) -> Result<Vec<(String, String)>, String> {
    read_with(command, cwd, who, within, LETTING_GO_WAITS)
}

/// The models of the agent that `command` starts, read with no Thread, and what the answer of `session/new` said of the agent's levels (`Heard`): the program is started in `cwd` (a folder of
/// Cursio's own that the caller takes away) and ended, with the processes of its group, when the read is over or `within` is up. `who` is what the agent is called in the window.
pub fn read_models_heard_within(command: &[String], cwd: &Path, who: &str, within: Duration) -> Result<Heard, String> {
    read_by(command, cwd, within, LETTING_GO_WAITS, Reader::new(&cwd.to_string_lossy(), who))
}

/// The models of an agent that lists them in its answer to `initialize`, read with no Thread and no session: the program is started in `cwd`, asked `initialize` and nothing else, and ended with the
/// processes of its group, when its answer is in or `within` is up.
pub fn read_models_from_initialize_within(command: &[String], cwd: &Path, who: &str, within: Duration) -> Result<Vec<(String, String)>, String> {
    read_by(command, cwd, within, LETTING_GO_WAITS, Reader::from_initialize(&cwd.to_string_lossy(), who)).map(|heard| heard.models)
}

/// `read_models_within`, with the time that the answers of `session/delete` and `session/close` are waited for each (a test gives a short one).
#[cfg(any(test, test_support))]
fn read_with(command: &[String], cwd: &Path, who: &str, within: Duration, waits: Duration) -> Result<Vec<(String, String)>, String> {
    read_by(command, cwd, within, waits, Reader::new(&cwd.to_string_lossy(), who)).map(|heard| heard.models)
}

/// The program is started and `reader` talks to it until the read is over.
fn read_by(command: &[String], cwd: &Path, within: Duration, waits: Duration, reader: Reader) -> Result<Heard, String> {
    if command.is_empty() {
        return Err("missing agent command".to_string());
    }
    let mut command = command.to_vec();
    if !command[0].contains('/')
        && let Some(path) = crate::agents::find(&command[0], &crate::agents::search_dirs())
    {
        command[0] = path.to_string_lossy().into_owned();
    }
    let (tx, rx) = mpsc::channel::<Ev>();
    let backlog = std::sync::Arc::new(Backlog::new(MOST_QUEUED));
    let deadline = Instant::now() + within;
    let agent = loop {
        match start_agent(&command, cwd, &tx, &backlog) {
            Ok(agent) => break agent,
            // A program written a moment ago, or no free descriptor for a moment: asked again, as a one-off question does.
            Err(error)
                if matches!(error.raw_os_error(), Some(libc::ETXTBSY | libc::EMFILE | libc::ENFILE | libc::EAGAIN | libc::ENOMEM | libc::EINTR))
                    && Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => return Err(format!("cannot run {}: {}", command[0], crate::io_words::why(&error))),
        }
    };
    let rest = deadline.saturating_duration_since(Instant::now());
    gather(reader, agent, &rx, &backlog, rest, waits)
}

/// Talks to the agent that runs until the models are read and the session is let go of, it has ended, or `within` is over, and ends it (as `list` does: what is said to it
/// is written from a thread of its own, `Agent::to`).
fn gather(mut reader: Reader, agent: Agent, rx: &mpsc::Receiver<Ev>, backlog: &Backlog, within: Duration, waits: Duration) -> Result<Heard, String> {
    let _ = agent.to.send(reader.begin());
    let until = Instant::now() + within;
    let mut said_last: Vec<String> = Vec::new();
    let mut gone = false;
    while !reader.over() {
        let Some(left) = until.checked_duration_since(Instant::now()) else {
            reader.timed_out(within);
            break;
        };
        // Once the models are in, an agent that is slow to let go of its session is waited for a moment, not for the rest of the time.
        let wait = if reader.letting_go() { left.min(waits) } else { left };
        let heard = rx.recv_timeout(wait);
        if let Ok(ev) = &heard {
            backlog.taken(ev);
        }
        match heard {
            Ok(Ev::Agent(message)) => {
                for line in reader.hear(message) {
                    let _ = agent.to.send(line);
                }
            }
            Ok(Ev::Log(line)) => {
                said_last.push(line);
                if said_last.len() > 6 {
                    said_last.remove(0);
                }
            }
            Ok(Ev::Gone(code)) => {
                gone = true;
                reader.gone(code, &said_last);
            }
            Ok(_) => {}
            Err(mpsc::RecvTimeoutError::Timeout) => {
                for line in reader.waited_out() {
                    let _ = agent.to.send(line);
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => reader.gone(None, &said_last),
        }
    }

    // It has said what it had: it is ended, and that is waited for a moment.
    let Agent { pid, to, .. } = agent;
    drop(to);
    if gone {
        // It ended by itself: what it left running is not left (a child of it may have held its pipes, as it ended).
        if crate::os_process::is_group_alive(pid) {
            let _ = crate::os_process::kill_hard_group(pid);
        }
    } else {
        end_group(pid, rx);
    }
    reader.finish_heard()
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod initialize_tests;
#[cfg(test)]
mod levels_tests;
