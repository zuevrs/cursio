use super::cli::{Agent, Backlog, MOST_QUEUED, end_group, start_agent};
use super::*;
use std::sync::atomic::{AtomicBool, AtomicU64};

// ---- asking an agent for words ---------------------------------------------------------------
//
// `write_within` starts an agent as a chat would, in a folder of its own, says `initialize`, makes a session that has none
// of Cursio's tools (`mcpServers` is empty, the client does no file and no terminal), asks it ONE thing, and gives back what
// it said as the answer. The session is the agent's, hidden and thrown away: nothing of the person's Thread is told of it.
// It is the sibling of `--list` and not a second engine: everything that decides is in `Scribe`, which has no process and no
// clock, as `Lister` has none.
//
// What it will not do: it never allows a permission (an agent that asks for one is told no, and is never offered "always"),
// it answers no request of the agent's but that, and what an agent says is never more than text. Whoever asks gets a
// sentence in words for a person when there is no answer.

/// The most of an answer that is kept, in bytes: a commit message or the text of a pull request is a few hundred words, and
/// an agent that does not stop is not given the memory of the window.
const MOST_ANSWER: usize = 64 * 1024;

/// How the agent is told that nothing is allowed: the one reason it is given for a request that is not the answer.
const NOT_ASKED: &str = "cursio is asking for words only: it has no tools, files or terminals to give";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// `initialize` was sent, and is waited for.
    Init(u64),
    /// A session was asked for.
    Session(u64),
    /// The question was asked, and the answer is being said.
    Prompt(u64),
    Over,
}

/// The conversation of one question, as messages come: what is to be sent in answer, and in the end the answer.
pub(super) struct Scribe {
    cwd: String,
    ask: String,
    ids: u64,
    step: Step,
    session: String,
    said: String,
    /// More was said than is kept.
    cut: bool,
    /// How many requests of the agent's were told no.
    refused: usize,
    /// Why there is no answer.
    why: Option<String>,
}

impl Scribe {
    pub(super) fn new(cwd: &str, ask: &str) -> Scribe {
        Scribe {
            cwd: cwd.to_string(),
            ask: ask.to_string(),
            ids: 0,
            step: Step::Over,
            session: String::new(),
            said: String::new(),
            cut: false,
            refused: 0,
            why: None,
        }
    }

    /// The first thing to say: `initialize`, with nothing that the agent could ask of this.
    pub(super) fn begin(&mut self) -> String {
        self.ids += 1;
        self.step = Step::Init(self.ids);
        request(
            self.ids,
            "initialize",
            json!({
                "protocolVersion": PROTOCOL,
                "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false},
                "clientInfo": {"name": "cursio", "title": "Cursio", "version": env!("CARGO_PKG_VERSION")},
            }),
        )
    }

    pub(super) fn over(&self) -> bool {
        self.step == Step::Over
    }

    /// How many requests of the agent's were told no.
    #[cfg(test)]
    pub(super) fn refused(&self) -> usize {
        self.refused
    }

    /// What the agent said, and the lines that are to be said to it in answer.
    pub(super) fn hear(&mut self, message: Message) -> Vec<String> {
        match message {
            Message::Request { id, method, params } => vec![self.refuse_request(&id, &method, &params)],
            Message::Notice { method, params } => {
                if method == "session/update" {
                    self.update(&params);
                }
                Vec::new()
            }
            Message::Response { id, result } => match (self.step, id.as_u64()) {
                (Step::Init(want), Some(got)) if want == got => self.initialized(result),
                (Step::Session(want), Some(got)) if want == got => self.made(result),
                (Step::Prompt(want), Some(got)) if want == got => self.answered(result),
                _ => Vec::new(),
            },
        }
    }

    /// A request of the agent's is never granted: a permission is told no (the offer that says "reject", once, and never one
    /// that says "always"; where there is none, the way ACP has to say the question is dropped), and anything else is a
    /// method this client does not have.
    fn refuse_request(&mut self, id: &Value, method: &str, params: &Value) -> String {
        self.refused += 1;
        if method != "session/request_permission" {
            return refuse(id, NO_SUCH_METHOD, NOT_ASKED);
        }
        let offers = params.get("options").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
        let reject = offers.iter().find(|offer| text(offer, "kind") == Some("reject_once")).and_then(|offer| text(offer, "optionId"));
        match reject {
            Some(option) => reply(id, json!({"outcome": {"outcome": "selected", "optionId": option}})),
            None => reply(id, cancelled()),
        }
    }

    /// A piece of the answer. Only what the agent says of itself while it is answering counts: a thought, a tool or a plan is
    /// not part of the words, and a session that is not the one that was asked is not this one's.
    fn update(&mut self, params: &Value) {
        // Once the end is lost nothing after it is kept: a later piece would be glued to a cut.
        if !matches!(self.step, Step::Prompt(_)) || self.cut {
            return;
        }
        if text(params, "sessionId").is_some_and(|session| session != self.session) {
            return;
        }
        let Some(update) = params.get("update") else { return };
        if text(update, "sessionUpdate") != Some("agent_message_chunk") {
            return;
        }
        let Some(content) = update.get("content") else { return };
        if text(content, "type").is_some_and(|kind| kind != "text") {
            return;
        }
        let Some(piece) = text(content, "text") else { return };
        let piece = inert(piece);
        let room = MOST_ANSWER.saturating_sub(self.said.len());
        if piece.len() <= room {
            self.said.push_str(&piece);
            return;
        }
        // What fits, whole characters only: the end of the answer is lost, the start is what was asked for.
        let mut end = room;
        while !piece.is_char_boundary(end) {
            end -= 1;
        }
        self.said.push_str(&piece[..end]);
        self.cut = true;
    }

    fn stop(&mut self, why: String) -> Vec<String> {
        self.why = Some(one_line(&why));
        self.step = Step::Over;
        Vec::new()
    }

    fn initialized(&mut self, result: Result<Value, Failure>) -> Vec<String> {
        let result = match result {
            Ok(result) => result,
            Err(failure) => return self.stop(format!("it would not start: {}", failure.said())),
        };
        let version = result.get("protocolVersion").and_then(Value::as_u64);
        if version != Some(PROTOCOL) {
            return self.stop(match version {
                Some(other) => format!("the agent speaks version {other} of the protocol; this speaks {PROTOCOL}"),
                None => "the agent did not say which version of the protocol it speaks".to_string(),
            });
        }
        self.ids += 1;
        self.step = Step::Session(self.ids);
        vec![request(self.ids, "session/new", json!({"cwd": self.cwd, "mcpServers": []}))]
    }

    fn made(&mut self, result: Result<Value, Failure>) -> Vec<String> {
        let result = match result {
            Ok(result) => result,
            Err(failure) => {
                let said = failure.said();
                let wants_signing_in = failure.wants_signing_in();
                return self.stop(if wants_signing_in { format!("it wants you signed in: {said}") } else { format!("it would not start a session: {said}") });
            }
        };
        let Some(session) = text(&result, "sessionId").filter(|session| !session.is_empty()) else {
            return self.stop("the agent did not say which session it made".to_string());
        };
        self.session = session.to_string();
        self.ids += 1;
        self.step = Step::Prompt(self.ids);
        vec![request(self.ids, "session/prompt", json!({"sessionId": self.session, "prompt": [{"type": "text", "text": self.ask}]}))]
    }

    fn answered(&mut self, result: Result<Value, Failure>) -> Vec<String> {
        let result = match result {
            Ok(result) => result,
            Err(failure) => {
                let said = failure.said();
                let wants_signing_in = failure.wants_signing_in();
                return self.stop(if wants_signing_in { format!("it wants you signed in: {said}") } else { format!("it could not answer: {said}") });
            }
        };
        match text(&result, "stopReason") {
            Some("end_turn") | None => {
                self.step = Step::Over;
                Vec::new()
            }
            Some("max_tokens") | Some("max_turn_requests") => self.stop("the agent ran out of room before the answer was whole".to_string()),
            Some("cancelled") if self.refused > 0 => self.stop("the agent wanted to use a tool, and a tool is not allowed here".to_string()),
            Some("cancelled") => self.stop("the agent stopped before it answered".to_string()),
            Some("refusal") => self.stop("the agent refused to answer".to_string()),
            Some(other) => self.stop(format!("the agent stopped: {other}")),
        }
    }

    /// The agent ended before it was done, with this code if it had one, and what it said on its error output.
    pub(super) fn gone(&mut self, code: Option<i32>, log: &[String]) {
        if self.over() {
            return;
        }
        let mut why = match code {
            Some(code) => format!("the agent ended (exit code {code}) before it answered"),
            None => "the agent ended before it answered".to_string(),
        };
        if let Some(last) = log.iter().rev().find(|line| !line.trim().is_empty()) {
            why.push_str(&format!(": {}", crate::graphemes::head(last.trim(), 200)));
        }
        self.stop(why);
    }

    /// No answer in the time there is.
    pub(super) fn timed_out(&mut self, within: Duration) {
        if !self.over() {
            self.stop(format!("the agent did not answer in {}", crate::elapsed::span(within.as_secs())));
        }
    }

    /// Whoever asked does not want it any more.
    pub(super) fn stopped(&mut self) {
        if !self.over() {
            self.stop("it was stopped".to_string());
        }
    }

    /// The answer, as the agent said it; or why there is none. An answer of nothing is none.
    pub(super) fn finish(self) -> Result<String, String> {
        if let Some(why) = self.why {
            return Err(why);
        }
        if self.said.trim().is_empty() {
            return Err("the agent answered with nothing".to_string());
        }
        Ok(self.said)
    }
}

/// Words of an agent as one line of plain text: a control character and a blank are both a break between words.
fn one_line(words: &str) -> String {
    words.split(|ch: char| ch.is_whitespace() || ch.is_control()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

// ---- the world -------------------------------------------------------------------------------

/// The form of an agent's command that speaks ACP and that a chat does not need Cursio's own help for: an agent that Cursio
/// drives by another way of its own (omp, over its `--mode rpc`) is asked in its ACP mode, which it has for this.
fn spoken_form(command: &[String]) -> Vec<String> {
    use super::omp_rpc::{fallback_omp_acp_command, resolve_omp_rpc_command};
    resolve_omp_rpc_command(command, false)
        .and_then(|rpc| fallback_omp_acp_command(&rpc))
        .unwrap_or_else(|| command.to_vec())
}

/// A folder that is the agent's and no one else's, made new and taken away at the end: the agents keep their sessions by the
/// folder they were in, and a session in this one is not one of any project's.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Result<Folder, String> {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|time| time.as_nanos()).unwrap_or(0);
        let path = std::env::temp_dir().join(format!("cursio-write-{}-{stamp}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&path).map_err(|error| format!("cannot make a folder to ask in: {}", crate::io_words::why(&error)))?;
        Ok(Folder(path))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Asks the agent that `command` starts ONE question, `ask`, and gives back its answer within `within`; `cancel` set from
/// another thread ends it sooner. The agent is started in a folder of its own, has no tools of Cursio's, is allowed nothing,
/// and is ended at the end, whatever the end is. It is for a blocking thread: the window asks it from a background one.
pub fn write_within(command: &[String], ask: &str, within: Duration, cancel: &AtomicBool) -> Result<String, String> {
    if command.is_empty() {
        return Err("missing agent command".to_string());
    }
    let mut command = spoken_form(command);
    if !command[0].contains('/')
        && let Some(path) = crate::agents::find(&command[0], &crate::agents::search_dirs())
    {
        command[0] = path.to_string_lossy().into_owned();
    }
    let folder = Folder::new()?;
    let (tx, rx) = mpsc::channel::<Ev>();
    let backlog = std::sync::Arc::new(Backlog::new(MOST_QUEUED));
    let deadline = Instant::now() + within;
    let agent = loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("it was stopped".to_string());
        }
        match start_agent(&command, &folder.0, &tx, &backlog) {
            Ok(agent) => break agent,
            Err(error)
                if matches!(
                    error.raw_os_error(),
                    Some(libc::ETXTBSY | libc::EMFILE | libc::ENFILE | libc::EAGAIN | libc::ENOMEM | libc::EINTR)
                ) && Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => return Err(format!("cannot run {}: {}", command[0], crate::io_words::why(&error))),
        }
    };
    let rest = deadline.saturating_duration_since(Instant::now());
    let cwd = folder.0.to_string_lossy().into_owned();
    gather(&cwd, ask, agent, &rx, &backlog, rest, cancel)
}

/// Asks the question of the agent that runs, until it has answered, it has ended, `within` is over or `cancel` is set, and ends it.
/// What is said to it is written from a thread of its own (`Agent::to`), as `--list` has it: a write that waited for room in
/// the pipe would hold up the clock.
fn gather(cwd: &str, ask: &str, agent: Agent, rx: &mpsc::Receiver<Ev>, backlog: &Backlog, within: Duration, cancel: &AtomicBool) -> Result<String, String> {
    let mut scribe = Scribe::new(cwd, ask);
    let _ = agent.to.send(scribe.begin());
    let until = Instant::now() + within;
    let mut said_last: Vec<String> = Vec::new();
    let mut gone = false;
    while !scribe.over() {
        if cancel.load(Ordering::Relaxed) {
            scribe.stopped();
            break;
        }
        let Some(wait) = until.checked_duration_since(Instant::now()) else {
            scribe.timed_out(within);
            break;
        };
        // A cancel is looked for every tenth of a second: it is a flag, and no one wakes this thread for it.
        let heard = rx.recv_timeout(wait.min(Duration::from_millis(100)));
        if let Ok(ev) = &heard {
            backlog.taken(ev);
        }
        match heard {
            Ok(Ev::Agent(message)) => {
                for line in scribe.hear(message) {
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
                scribe.gone(code, &said_last);
            }
            Ok(_) => {}
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => scribe.gone(None, &said_last),
        }
    }

    // It has said what it had, or it was stopped: it is ended, and that is waited for a moment.
    let Agent { pid, to, .. } = agent;
    drop(to);
    if gone {
        // It ended by itself: what it left running is not left.
        // SAFETY: signals the agent's group, which is ours to end; signal 0 only asks whether anyone of it is left.
        unsafe {
            if libc::kill(-pid, 0) == 0 {
                libc::kill(-pid, libc::SIGKILL);
            }
        }
    } else {
        end_group(pid, rx);
    }
    scribe.finish()
}

#[cfg(test)]
mod tests;
