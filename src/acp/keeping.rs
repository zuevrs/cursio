use super::cli::{Agent, Backlog, MOST_QUEUED, end_group, start_agent};
use super::*;

// ---- asking an agent to do one thing to a session it keeps ---------------------------------------
//
// `keep_within` starts the agent as `--list` does, in the folder the session was made in, says `initialize`, and, only where the agent says in
// `sessionCapabilities` that it has the method (`delete` for `session/delete`, `title` for `session/set_title`: the protocol's own words for the two),
// asks it that ONE thing about ONE session by the id the agent gave it. It makes no session, loads none and sends no prompt, so no turn is made and
// no model is used. An agent that does not say it has the method is asked nothing, and the answer says so (`Kept::NotOffered`): the session stays
// as it is and nothing pretends.
//
// It is the sibling of `list`, `write` and `models_read`, not a second engine: everything that decides is in `Keeper`, which has no process and no
// clock and is tested without them; `keep_within` is the little that connects it to the world. What it will not do: it never allows a permission (an
// agent that asks for one is told no), and it answers no request of the agent's but that.

/// How long the agent has, all in all, to start, say `initialize` and answer the one request.
pub const WITHIN: Duration = Duration::from_secs(20);

/// The code ACP has for "no such resource": what an agent says to a delete of a session that it does not hold.
const NOT_FOUND: i64 = -32002;

/// How the agent is told that nothing is allowed.
const NOT_ASKED: &str = "cursio is asking for one thing about one session: it has no tools, files or terminals to give";

/// What is asked of the agent about a session of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chore {
    /// `session/delete`: the agent takes the session out of what it keeps, and so out of its own list.
    Delete,
    /// `session/set_title`: the agent gives the session this title (one line of the person's own words).
    Title(String),
}

impl Chore {
    /// The method of the protocol that does it.
    fn method(&self) -> &'static str {
        match self {
            Chore::Delete => "session/delete",
            Chore::Title(_) => "session/set_title",
        }
    }

    /// The key of `sessionCapabilities` where an agent says that it has that method.
    fn capability(&self) -> &'static str {
        match self {
            Chore::Delete => "delete",
            Chore::Title(_) => "title",
        }
    }

    fn params(&self, session: &str) -> Value {
        match self {
            Chore::Delete => json!({"sessionId": session}),
            Chore::Title(title) => json!({"sessionId": session, "title": title}),
        }
    }
}

/// What the agent did about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept {
    /// The agent did it, or says that the session is not there any more (a delete of a session that is gone is done).
    Done,
    /// The agent does not say that it can, so nothing was asked of it.
    NotOffered,
    /// The agent would not or could not, or did not answer: why, as one line for a person.
    Failed(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// `initialize` was sent, and its answer is waited for.
    Init(u64),
    /// The request of the chore was sent, and the agent's word to it is waited for.
    Chore(u64),
    Over,
}

/// The conversation of one chore, as messages come: what is to be sent in answer, and in the end what became of it.
pub(super) struct Keeper {
    session: String,
    chore: Chore,
    ids: u64,
    step: Step,
    result: Option<Kept>,
}

/// Words of an agent as one line of plain text: a control character and a blank are both a break between words.
fn one_line(words: &str) -> String {
    words.split(|ch: char| ch.is_whitespace() || ch.is_control()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

impl Keeper {
    pub(super) fn new(session: &str, chore: Chore) -> Keeper {
        Keeper { session: session.to_string(), chore, ids: 0, step: Step::Over, result: None }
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

    /// What the agent said, and the lines that are to be said to it in answer.
    pub(super) fn hear(&mut self, message: Message) -> Vec<String> {
        match message {
            Message::Request { id, method, params } => vec![self.refuse_request(&id, &method, &params)],
            Message::Notice { .. } => Vec::new(),
            Message::Response { id, result } => match (self.step, id.as_u64()) {
                (Step::Init(want), Some(got)) if want == got => self.initialized(result),
                (Step::Chore(want), Some(got)) if want == got => {
                    self.chored(result);
                    Vec::new()
                }
                _ => Vec::new(),
            },
        }
    }

    /// A request of the agent's is never granted: a permission is told no (the offer that says "reject", once, and never one that says "always"; where there is
    /// none, the way ACP has to say the question is dropped), and anything else is a method this client does not have.
    fn refuse_request(&mut self, id: &Value, method: &str, params: &Value) -> String {
        #[cfg(any(test, feature = "offscreen"))]
        super::strict::heard(id, method);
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

    fn end(&mut self, kept: Kept) {
        self.result = Some(kept);
        self.step = Step::Over;
    }

    fn initialized(&mut self, result: Result<Value, Failure>) -> Vec<String> {
        let result = match result {
            Ok(result) => result,
            Err(failure) => {
                self.end(Kept::Failed(format!("it would not start: {}", one_line(&failure.said()))));
                return Vec::new();
            }
        };
        let version = result.get("protocolVersion").and_then(Value::as_u64);
        if version != Some(PROTOCOL) {
            self.end(Kept::Failed(match version {
                Some(other) => format!("the agent speaks version {other} of the Agent Client Protocol; Cursio speaks {PROTOCOL}"),
                None => "the agent did not say which version of the Agent Client Protocol it speaks".to_string(),
            }));
            return Vec::new();
        }
        // Only what the agent says it has is asked of it: a method that it did not list is one that a real agent answers `no such method`, which is
        // not a thing to find out by sending it.
        let offered = result
            .get("agentCapabilities")
            .and_then(|agent| agent.get("sessionCapabilities"))
            .and_then(|sessions| sessions.get(self.chore.capability()))
            .is_some_and(|word| !word.is_null() && word.as_bool() != Some(false));
        if !offered {
            self.end(Kept::NotOffered);
            return Vec::new();
        }
        self.ids += 1;
        self.step = Step::Chore(self.ids);
        vec![request(self.ids, self.chore.method(), self.chore.params(&self.session))]
    }

    fn chored(&mut self, result: Result<Value, Failure>) {
        let kept = match result {
            Ok(_) => Kept::Done,
            // The protocol says that a delete of a session that is not there succeeds; an agent that says it as a failure all the same has what was wanted: the
            // session is not in its list.
            Err(failure) if self.chore == Chore::Delete && says_it_is_gone(&failure) => Kept::Done,
            Err(failure) => {
                let said = one_line(&failure.said());
                Kept::Failed(if failure.wants_signing_in() { format!("it wants you signed in: {said}") } else { said })
            }
        };
        self.end(kept);
    }

    /// The agent ended before it answered, with this code if it had one, and what it said on its error output.
    pub(super) fn gone(&mut self, code: Option<i32>, log: &[String]) {
        if self.over() {
            return;
        }
        let mut why = match code {
            Some(code) => format!("the agent ended (exit code {}) before it answered", crate::acp::exit_words(code)),
            None => "the agent ended before it answered".to_string(),
        };
        if let Some(last) = log.iter().rev().find(|line| !line.trim().is_empty()) {
            why.push_str(&format!(": {}", crate::graphemes::head(last.trim(), 200)));
        }
        self.end(Kept::Failed(why));
    }

    /// No answer in the time there is.
    pub(super) fn timed_out(&mut self, within: Duration) {
        if !self.over() {
            self.end(Kept::Failed(format!("the agent did not answer in {}", crate::elapsed::span(within.as_secs()))));
        }
    }

    /// What became of it.
    pub(super) fn finish(self) -> Kept {
        self.result.unwrap_or_else(|| Kept::Failed("the agent did not answer".to_string()))
    }
}

/// Whether a failure to a delete says that the session is not there: by the protocol's code for it, or in words, as some agents say it under another code.
fn says_it_is_gone(failure: &Failure) -> bool {
    let said = failure.said().to_lowercase();
    failure.code == NOT_FOUND || said.contains("not found") || said.contains("no such session") || said.contains("does not exist") || said.contains("unknown session")
}

// ---- the world -------------------------------------------------------------------------------

/// Asks the agent that `command` starts to do `chore` to its session `session`, within `within`, and ends it. The agent is started in `cwd`, the folder the session was
/// made in (agents keep sessions by folder), where that folder is still there. It is for a blocking thread: the window asks it from a background one.
pub fn keep_within(command: &[String], cwd: &Path, session: &str, chore: &Chore, within: Duration) -> Kept {
    if command.is_empty() {
        return Kept::Failed("missing agent command".to_string());
    }
    if session.trim().is_empty() {
        return Kept::Failed("the session has no id".to_string());
    }
    let mut command = command.to_vec();
    if !command[0].contains('/')
        && let Some(path) = crate::agents::find(&command[0], &crate::agents::search_dirs())
    {
        command[0] = path.to_string_lossy().into_owned();
    }
    let cwd = if cwd.is_dir() { cwd.to_path_buf() } else { std::env::temp_dir() };
    let (tx, rx) = mpsc::channel::<Ev>();
    let backlog = std::sync::Arc::new(Backlog::new(MOST_QUEUED));
    let deadline = Instant::now() + within;
    let agent = loop {
        match start_agent(&command, &cwd, &tx, &backlog) {
            Ok(agent) => break agent,
            Err(error)
                if matches!(
                    error.raw_os_error(),
                    Some(libc::ETXTBSY | libc::EMFILE | libc::ENFILE | libc::EAGAIN | libc::ENOMEM | libc::EINTR)
                ) && Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => return Kept::Failed(format!("cannot run {}: {}", command[0], crate::io_words::why(&error))),
        }
    };
    let rest = deadline.saturating_duration_since(Instant::now());
    gather(Keeper::new(session, chore.clone()), agent, &rx, &backlog, rest)
}

/// Says the conversation to the agent that runs, until it has answered, it has ended or `within` is over, and ends it. What is said to it is written from a thread
/// of its own (`Agent::to`), as `--list` has it: a write that waited for room in the pipe would hold up the clock.
fn gather(mut keeper: Keeper, agent: Agent, rx: &mpsc::Receiver<Ev>, backlog: &Backlog, within: Duration) -> Kept {
    let _ = agent.to.send(keeper.begin());
    let until = Instant::now() + within;
    let mut said_last: Vec<String> = Vec::new();
    let mut gone = false;
    while !keeper.over() {
        let Some(wait) = until.checked_duration_since(Instant::now()) else {
            keeper.timed_out(within);
            break;
        };
        let heard = rx.recv_timeout(wait);
        if let Ok(ev) = &heard {
            backlog.taken(ev);
        }
        match heard {
            Ok(Ev::Agent(message)) => {
                for line in keeper.hear(message) {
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
                keeper.gone(code, &said_last);
            }
            Ok(_) => {}
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => keeper.gone(None, &said_last),
        }
    }

    // It has said what it had: it is ended, and that is waited for a moment.
    let Agent { pid, to, .. } = agent;
    drop(to);
    if gone {
        // It ended by itself: what it left running is not left.
        if crate::os_process::is_group_alive(pid) {
            let _ = crate::os_process::kill_hard_group(pid);
        }
    } else {
        end_group(pid, rx);
    }
    keeper.finish()
}

#[cfg(test)]
mod tests;
