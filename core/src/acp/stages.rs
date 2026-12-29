//! What `cursio acp` notes of its own start for the clock of the window (`switch_timeline`, fix105 `w1`): the process began, the
//! adapter was spawned and answered `initialize`, the request for the session was sent, and (for a session that is gone back to) the
//! replay began and went quiet; since fix209 also that the Thread said hello and that the agent said it is ready; and, for the first words
//! of a Thread, when the engine took the first message, wrote its prompt to the agent and told the first row of the answer. It watches the lines
//! that the engine says, the messages the agent says and what the engine tells the window, and decides nothing; the
//! times are given by the one who calls it (the engine has no clock of its own, and this has none either), so a test gives the time.

use super::engine::Ev;
use super::wire::Message;
use crate::chat;
use crate::switch_timeline::{self, QUIET_AFTER, Stage};
use serde_json::Value;
use std::time::Duration;

/// The place a mark goes to: the stage and the time of the clock of this computer in milliseconds since 1970.
pub(super) type Sink = Box<dyn FnMut(Stage, u64) + Send>;

pub(super) struct Stages {
    /// The clock of this computer when the time given is zero.
    base_ms: u64,
    sink: Sink,
    noted: Vec<Stage>,
    /// What the engine said, until the request for the session is out: its numbers are what the agent's answers are told by.
    initialize_id: Option<Value>,
    session_id: Option<Value>,
    sending_done: bool,
    /// The session is being told again: the agent's updates are the replay until it answers the load.
    replaying: bool,
    /// When the last update of the replay came.
    last_update: Option<Duration>,
}

impl Stages {
    /// Marks go where `sink` puts them; time given later is since the moment that is `base_ms` on the clock of this computer.
    pub(super) fn new(base_ms: u64, sink: Sink) -> Stages {
        let mut stages = Stages {
            base_ms,
            sink,
            noted: Vec::new(),
            initialize_id: None,
            session_id: None,
            sending_done: false,
            replaying: false,
            last_update: None,
        };
        stages.mark(Stage::AcpStarted, Duration::ZERO);
        stages
    }

    /// The one that notes for the pane this program runs in, when it runs in one that Cursio started: nothing else is noted.
    pub(super) fn here(base_ms: u64) -> Option<Stages> {
        let pane = crate::control::current_pane()?;
        Some(Stages::new(base_ms, Box::new(move |stage, at| switch_timeline::note(pane, stage, at))))
    }

    fn mark(&mut self, stage: Stage, at: Duration) {
        if self.noted.contains(&stage) {
            return;
        }
        self.noted.push(stage);
        let ms = self.base_ms + at.as_millis() as u64;
        (self.sink)(stage, ms);
    }

    /// The adapter is on this computer and ready to start, and the person's own program passed its look: what is left before the spawn is the spawn.
    pub(super) fn adapter_ready(&mut self, at: Duration) {
        self.mark(Stage::AdapterReady, at);
    }

    /// The adapter's process is spawned.
    pub(super) fn spawned(&mut self, at: Duration) {
        self.mark(Stage::AdapterSpawned, at);
    }

    /// A line that the engine says to the agent. Only the first lines are looked into: after the request for the session only the first `session/prompt` is.
    pub(super) fn sent(&mut self, line: &str, at: Duration) {
        // The first prompt, whenever it is said: the lines after the request for the session are not looked into, but this one is the message going to the
        // agent (`keep_start` says it as the turn begins) and begins what the agent takes. It is looked for only until it is noted, and only in a line that has
        // the method in it.
        if self.sending_done && !self.noted.contains(&Stage::PromptSent) && line.contains("\"method\":\"session/prompt\"") {
            self.mark(Stage::PromptSent, at);
        }
        if self.sending_done {
            return;
        }
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let Some(method) = value.get("method").and_then(Value::as_str) else {
            return;
        };
        match method {
            "initialize" => self.initialize_id = value.get("id").cloned(),
            "session/load" | "session/new" | "session/resume" => {
                self.session_id = value.get("id").cloned();
                self.replaying = method == "session/load";
                self.sending_done = true;
                self.mark(Stage::LoadSent, at);
            }
            _ => {}
        }
    }

    /// What the engine tells the window of the Thread (`Out::Chat`), for EVERY Thread (fix209): that it is there and who is in it (`Hello`), and
    /// that its agent answered the request for a session (`Hello` with `ready`), from when the engine takes a prompt. A helper that `agent start`
    /// made has no window that puts it on the clock, and these are what say where its start is and `agent explain` says it. The second and the
    /// later times of a Thread that sleeps and wakes, or that begins a new session, are no news (`mark` keeps the first). After that the first message the engine
    /// takes, and the first row of the answer that comes once its prompt is said, are noted the same way.
    pub(super) fn told(&mut self, event: &chat::Event, at: Duration) {
        match event {
            chat::Event::Hello { ready: false, .. } => self.mark(Stage::Hello, at),
            chat::Event::Hello { ready: true, .. } => {
                self.mark(Stage::Ready, at);
                self.mark(Stage::ComposerReady, at);
            }
            // After `Ready` only: the replay of a session that is gone back to tells the old messages and answers before the agent is ready, and they are no news.
            chat::Event::User { queued: false, .. } if self.noted.contains(&Stage::Ready) => self.mark(Stage::UserSaid, at),
            chat::Event::Said { .. } | chat::Event::Thought { .. } | chat::Event::ToolBegan { .. } if self.noted.contains(&Stage::PromptSent) => {
                self.mark(Stage::FirstReply, at);
            }
            _ => {}
        }
    }

    /// What comes from the agent, and the ticks of the clock (the quiet of a replay is found at one).
    pub(super) fn heard(&mut self, ev: &Ev, at: Duration) {
        match ev {
            Ev::Agent(Message::Response { id, .. }) => {
                if self.initialize_id.as_ref() == Some(id) {
                    self.mark(Stage::Initialized, at);
                } else if self.session_id.as_ref() == Some(id) {
                    self.replay_over();
                }
            }
            Ev::Agent(Message::Notice { method, .. }) if self.replaying && method == "session/update" => {
                self.mark(Stage::FirstUpdate, at);
                self.last_update = Some(at);
            }
            Ev::Tick
                if self.replaying && self.last_update.is_some_and(|last| at.saturating_sub(last) >= QUIET_AFTER) => {
                    self.replay_over();
                }
            _ => {}
        }
    }

    /// The replay is over: the agent answered the load, or no update has come for a while. It is stamped at the last update, which is
    /// when what was told ended.
    fn replay_over(&mut self) {
        if !self.replaying {
            return;
        }
        self.replaying = false;
        if let Some(last) = self.last_update {
            self.mark(Stage::ReplayQuiet, last);
        }
    }
}
