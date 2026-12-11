//! Windows on one Thread under random sequences of what a person, an agent and the windows do.
//!
//! A pane holds one program, and any number of windows are its clients: one that was there from the start, one that comes late, one whose link is cut and comes back. The program
//! tells every window what it says, and a window that asks for the Thread again (`Input::Resend`, which a window writes by itself when it first hears a program that began before it
//! was there, and when its link comes back) is told it from the beginning, to EVERY window: the telling begins with `Event::Reset`, which rebuilds the log of the windows that were
//! there as much as the log of the one that asked. A question that waits, a sign-in that goes on, a turn at work are the things a person must never lose to another window's asking,
//! and the faults of that kind are faults of ORDER: what a window knew from a word that is told once and not told again is gone when the next window asks.
//!
//! So here is a world with a stand-in agent (a table of facts in this file, never a real program) and the same world a second time, the CONTROL, that has one window which hears
//! everything as it is said and is never cut, never asks and never comes late. Both are given the same words of the person and of the agent and the same clock (what the first is
//! spoken to by a window that asks, the control is spoken to by an empty word: the program reads time off the words it is given, and the two must have been given the same number).
//! The first has the windows too: they come, go, are cut and come back, and what they write to the pane reaches the program later than it is written, as on the real road. After every
//! step, every window of the first that has the Thread (it is not waiting for a telling) must show what the control window shows: the rows, the question that waits, the sign-in,
//! the work, the lists. The program must have said the same to the agent and to the rail. At the end a new window comes, the roads are emptied, and it must show the same too: that is
//! a window that is opened beside a Thread that has lived.
//!
//! A difference is a counterexample of one CLASS (what differs, by name). A window that differs is let go of, and the walk goes on, so that one walk can show several classes. A class
//! is printed once with its seed and the steps that lead to it, shrunk: a step is dropped while the class stays. A class that was mended is pinned by its steps (the tests below that
//! name them) and not by its seed, since the walk reads the state and a mend changes the state.
//!
//! A program that has left (`Out::Exit`: a second Stop, a start that did not come, an agent that is gone) is not spoken to any more, as the loop that runs it (`cli.rs`) ends with it: the walk
//! ends there, and a window that asks for the Thread after it is told nothing.
//!
//! A few words are told by the program of its own accord and are no part of the conversation (`Once`: what a turn used of the prompt cache, and the three words of a start that is slow: what is
//! fetched, the seconds, the last line printed). They go through the program's own way of telling (`Engine::told_by_program`), which keeps them as it keeps the usage, so that another window's
//! asking, which begins the telling again with `Reset` for every window, gives them back to the windows that were there and to the one that asks (`TOLD_ONCE`).

use super::*;
use crate::chat::ChatLog;
use crate::testkit::mutate::Rng;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// How many steps a walk has before a window comes and every road is emptied.
const STEPS: usize = 36;
/// How many walks a shard runs, and how many classes of failure a shard reports.
const SHARD: u64 = 250;
const MOST_CLASSES: usize = 14;
/// The most windows at one time.
const MOST_WINDOWS: usize = 4;

/// What the agent of the world is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scenario {
    /// An agent that is signed in, and a turn at work from the start.
    Plain,
    /// An agent that wants signing in before it has a session, and offers two ways.
    Unsigned,
    /// A session that is gone back to (`session/load`): the agent tells what was said in it, a piece at a time, and ends the loading when a step says so.
    Resumed,
    /// An agent that is slow to answer `initialize`: the program is starting, and tells the windows how (what is fetched, the seconds, the last line that was printed) until a step says that the agent is up.
    Starting,
}

/// What happens in a step. The words and the numbers are chosen when the step is made, so that a step that is taken out of a walk does not change the others.
#[derive(Clone, Debug)]
enum Op {
    /// The person says something (from whichever window: the program takes it from any).
    Say(String),
    /// The person answers the question that waits, by the number that the live window knew it by.
    Answer { ask: u64, choice: Option<usize> },
    /// A window that still shows a question that was answered answers it again: the program must not take it for the answer to the one that waits now.
    Stale { choice: Option<usize> },
    Stop,
    /// The agent says some words, begins a tool call, ends one, asks permission, asks a form of two questions, or ends the turn.
    Words(String),
    Tool,
    ToolEnds,
    Permission,
    Form,
    TurnEnds,
    /// The sign-in that the agent runs itself ends well, or ends refused.
    AuthDone,
    AuthFails,
    /// The person gives the agent's own sign-in up for the card's line at the terminal, and what is run there ends well or badly.
    Escape,
    LoginEnds(bool),
    /// The agent tells a piece of the session that is being loaded, and ends the loading.
    History(String),
    LoadDone,
    /// Time goes by, and the program is ticked: a beat is told, which is what tells a window that came late to ask.
    Tick(u64),
    /// A window comes, goes, loses its link, finds it again, or its oldest word reaches the program; or every road is emptied.
    Join,
    Leave(usize),
    Cut(usize),
    Heal(usize),
    Deliver(usize),
    Settle,
    /// The program says one of the things that it says of its own accord and keeps for the windows that ask (`Once`).
    Once(Once),
    /// The agent answers `initialize`: its start is over.
    Up,
}

/// What the program tells of its own accord, to the windows that are there, and tells again to one that asks (`Engine::window`: the arms that keep them, and `window_resend`). The numbers are
/// chosen when the step is made, like the words of the others.
#[derive(Clone, Debug)]
enum Once {
    /// What the last turn used of the prompt cache (`Event::Cache`), told before the turn ends.
    Cache(u64),
    /// The seconds of the first start of an adapter (`Event::Preparing`).
    Preparing(u32),
    /// What that start is about to fetch, in megabytes (`Event::Fetching`).
    Fetching(u32),
    /// The line that the agent's program printed last while it starts (`Event::Printing`).
    Printing(u32),
}

impl Once {
    fn event(&self) -> chat::Event {
        match self {
            Once::Cache(n) => chat::Event::Cache { read: Some(*n), written: Some(n / 2), input: Some(n + 1), kept_secs: None },
            Once::Preparing(secs) => chat::Event::Preparing { who: "Fake Agent".to_string(), secs: *secs },
            Once::Fetching(mb) => chat::Event::Fetching { mb: *mb, whole: mb % 2 == 0 },
            Once::Printing(n) => chat::Event::Printing { line: Some(format!("syncing {n} packages")) },
        }
    }
}

/// The facts of `project` that the program tells of its own accord, which the walk of a start is about.
const TOLD_ONCE: [&str; 4] = ["cache", "preparing", "fetching", "printing"];

/// The agent, as facts: it answers what the program asks at once, except its sign-in and a prompt, which it holds until a step says so.
struct Agent {
    unsigned: bool,
    signed: bool,
    /// The number of the session it tells its updates in.
    session: &'static str,
    /// It takes a session back (`session/load`), and holds the end of it until a step says so.
    resumed: bool,
    held_load: Option<u64>,
    /// It is slow to start: it holds its answer to `initialize` until a step says so (`Op::Up`), and answers every request after that at once.
    slow: bool,
    held_init: Option<u64>,
    told_history: u32,
    /// How many lines of what the program sent it have been read.
    seen: usize,
    held_auth: Option<u64>,
    held_prompts: VecDeque<u64>,
    /// A `session/cancel` came while a prompt was held: the turn ends as cancelled.
    cancelled: bool,
    /// The numbers of its own requests, its tool calls, and the calls that are open.
    own: u64,
    calls: u32,
    open: Vec<String>,
}

impl Agent {
    fn new(scenario: Scenario) -> Agent {
        Agent {
            unsigned: scenario == Scenario::Unsigned,
            signed: scenario != Scenario::Unsigned,
            session: if scenario == Scenario::Resumed { "sess-9" } else { "s1" },
            resumed: scenario == Scenario::Resumed,
            held_load: None,
            slow: scenario == Scenario::Starting,
            held_init: None,
            told_history: 0,
            seen: 0,
            held_auth: None,
            held_prompts: VecDeque::new(),
            cancelled: false,
            own: 0,
            calls: 0,
            open: Vec::new(),
        }
    }

    fn turn_on(&self) -> bool {
        !self.held_prompts.is_empty()
    }

    fn hello(&self, id: u64) -> Value {
        if self.unsigned {
            json!({"jsonrpc": "2.0", "id": id, "result": {
                "protocolVersion": 1,
                "agentInfo": {"name": "gemini", "title": "Gemini CLI"},
                "authMethods": [{"id": "oauth", "name": "Log in with Google"}, {"id": "key", "name": "API key"}],
            }})
        } else {
            json!({"jsonrpc": "2.0", "id": id, "result": {
                "protocolVersion": 1,
                "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
                "agentCapabilities": if self.resumed { json!({"loadSession": true}) } else { json!({}) },
                "authMethods": [],
            }})
        }
    }

    /// What the agent says about its session while it is at work.
    fn update(&self, talk: &mut Talk, update: Value) {
        in_session(talk, self.session, update);
    }

    /// A piece of what was said in the session that is being loaded: the person's words, the agent's, and a call that ended.
    fn history(&mut self, talk: &mut Talk, text: &str) {
        if self.held_load.is_none() {
            return;
        }
        self.told_history += 1;
        let n = self.told_history;
        self.update(talk, user_said(&format!("m{n}"), text));
        self.update(talk, said(&format!("reply {n}")));
        self.update(talk, call(&format!("h{n}"), "Run it", "execute", "completed"));
    }

    fn load_done(&mut self, talk: &mut Talk) {
        if let Some(id) = self.held_load.take() {
            talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {}}));
        }
    }

    /// The start is over: it answers `initialize`, and what the program asks after that (`pump`) it answers as an agent that is quick.
    fn up(&mut self, talk: &mut Talk) {
        self.slow = false;
        if let Some(id) = self.held_init.take() {
            talk.hears(self.hello(id));
        }
    }

    /// Reads what the program sent since it last looked and answers it: at once, or not at all where the agent holds it.
    fn pump(&mut self, talk: &mut Talk) {
        while self.seen < talk.sent.len() {
            let line = talk.sent[self.seen].clone();
            self.seen += 1;
            let method = line.get("method").and_then(|method| method.as_str()).unwrap_or("").to_string();
            let id = line.get("id").and_then(|id| id.as_u64());
            match (method.as_str(), id) {
                ("session/cancel", _) => {
                    if self.turn_on() {
                        self.cancelled = true;
                    }
                }
                ("initialize", Some(id)) if self.slow => self.held_init = Some(id),
                ("initialize", Some(id)) => talk.hears(self.hello(id)),
                ("session/new", Some(id)) => {
                    if self.unsigned && !self.signed {
                        talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "API key is missing"}}));
                    } else {
                        talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "s1"}}));
                    }
                }
                ("authenticate", Some(id)) => self.held_auth = Some(id),
                ("session/load", Some(id)) => self.held_load = Some(id),
                ("session/prompt", Some(id)) => self.held_prompts.push_back(id),
                (method, Some(id)) if !method.is_empty() => talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {}})),
                _ => {}
            }
        }
    }

    fn tool(&mut self, talk: &mut Talk) {
        if !self.turn_on() {
            return;
        }
        self.calls += 1;
        let id = format!("t{}", self.calls);
        self.update(talk, call(&id, "Run it", "execute", "in_progress"));
        self.open.push(id);
    }

    fn tool_ends(&mut self, talk: &mut Talk) {
        if self.turn_on() && !self.open.is_empty() {
            let id = self.open.remove(0);
            self.update(talk, json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed"}));
        }
    }

    fn permission(&mut self, talk: &mut Talk) {
        if !self.turn_on() {
            return;
        }
        self.calls += 1;
        let id = format!("t{}", self.calls);
        self.update(talk, call(&id, "Write a file", "edit", "pending"));
        self.own += 1;
        let mut request = permission_request(1000 + self.own, &id, &ALLOW_OR_NOT);
        request["params"]["sessionId"] = json!(self.session);
        talk.hears(request);
    }

    fn form(&mut self, talk: &mut Talk) {
        if self.turn_on() {
            self.own += 1;
            talk.hears(cursor_asks(1000 + self.own, two_questions()));
        }
    }

    fn turn_ends(&mut self, talk: &mut Talk) {
        if let Some(id) = self.held_prompts.pop_front() {
            let reason = if self.cancelled { "cancelled" } else { "end_turn" };
            self.cancelled = false;
            self.open.clear();
            talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": reason}}));
        }
    }

    fn auth_done(&mut self, talk: &mut Talk) {
        if let Some(id) = self.held_auth.take() {
            self.signed = true;
            talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {}}));
        }
    }

    fn auth_fails(&mut self, talk: &mut Talk) {
        if let Some(id) = self.held_auth.take() {
            talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "the sign-in was refused"}}));
        }
    }

    /// What was run at the terminal ended: the agent is begun again, so what it held is gone, and it is signed in if the program went well.
    fn login_ends(&mut self, ok: bool) {
        self.held_auth = None;
        if ok {
            self.signed = true;
        }
    }
}

/// A window: what it has heard of the program, what it has written that the program has not read, and whether it has the Thread.
struct Win {
    name: usize,
    /// It hears what the program says as it says it and never asks: the window that the others are measured by.
    live: bool,
    hearing: chat::Hearing,
    log: ChatLog,
    writes: VecDeque<chat::Input>,
    /// It has the Thread from its beginning, or from a telling again.
    up: bool,
    /// It asked for the Thread again and has not been told it.
    waits: bool,
    /// Its link is cut: it hears nothing.
    muted: bool,
    /// It showed something else than the live one did, and was let go of: the walk goes on without it, to find what else there is.
    diverged: bool,
}

impl Win {
    fn new(name: usize, live: bool) -> Win {
        Win { name, live, hearing: chat::Hearing::default(), log: ChatLog::default(), writes: VecDeque::new(), up: live, waits: false, muted: false, diverged: false }
    }

    /// What a window does with a word of the program: the same as `Terminal::hear_chat` does with the log. Whether it took the word into its log.
    fn hear(&mut self, event: &chat::Event) -> bool {
        if self.muted {
            return false;
        }
        if self.live {
            self.log.apply(event.clone());
            return true;
        }
        match self.hearing.hear(event) {
            chat::Next::Skip => false,
            chat::Next::Ask => {
                self.writes.push_back(chat::Input::Resend);
                self.waits = true;
                self.up = false;
                false
            }
            chat::Next::Take => {
                if *event == chat::Event::Reset {
                    self.waits = false;
                }
                if !self.waits && matches!(event, chat::Event::Reset | chat::Event::Hello { .. }) {
                    self.up = true;
                }
                self.log.apply(event.clone());
                true
            }
        }
    }
}

/// One program with its agent and its windows.
struct Side {
    talk: Talk,
    agent: Agent,
    wins: Vec<Win>,
}

impl Side {
    fn new(scenario: Scenario, live: bool) -> Side {
        let options = match scenario {
            Scenario::Plain => Options { prompt: Some("go".into()), ..chatty() },
            // No first message of its own: the row of one that waits for an agent that is not up is told once, to the window that is there (`Event::Early`), by its own rule.
            Scenario::Unsigned | Scenario::Starting => chatty(),
            Scenario::Resumed => Options { resume: Some("sess-9".into()), ..chatty() },
        };
        let mut side = Side { talk: Talk::new(options), agent: Agent::new(scenario), wins: vec![Win::new(0, live)] };
        side.talk.ev(Ev::Start);
        side.agent.pump(&mut side.talk);
        side.deliver();
        side
    }

    /// What the program said since it last was looked at goes to every window, in the order it was said.
    fn deliver(&mut self) {
        let told = self.talk.heard();
        for event in &told {
            for win in &mut self.wins {
                win.hear(event);
            }
        }
    }

    /// A step of the world, which both sides take alike.
    fn world(&mut self, op: &Op) {
        // A program that ended is not spoken to again: the loop that runs it ends with `Out::Exit` (`cli.rs`), so what an agent, a window or the clock would say to it after that is said to nobody.
        if self.talk.exit.is_some() {
            return;
        }
        match op {
            Op::Say(text) => self.talk.says(chat::Input::Say { text: text.clone(), files: Vec::new() }),
            Op::Answer { ask, choice } => self.talk.says(chat::Input::Answer { ask: *ask, choice: *choice }),
            Op::Stop => self.talk.says(chat::Input::Cancel),
            Op::Words(text) => {
                if self.agent.turn_on() {
                    self.agent.update(&mut self.talk, said(text));
                }
            }
            Op::History(text) => self.agent.history(&mut self.talk, text),
            Op::LoadDone => self.agent.load_done(&mut self.talk),
            Op::Tool => self.agent.tool(&mut self.talk),
            Op::ToolEnds => self.agent.tool_ends(&mut self.talk),
            Op::Permission => self.agent.permission(&mut self.talk),
            Op::Form => self.agent.form(&mut self.talk),
            Op::TurnEnds => self.agent.turn_ends(&mut self.talk),
            Op::AuthDone => self.agent.auth_done(&mut self.talk),
            Op::AuthFails => self.agent.auth_fails(&mut self.talk),
            Op::Escape => self.talk.says(chat::Input::SignInAtTerminal),
            Op::LoginEnds(ok) => {
                self.agent.login_ends(*ok);
                let restarts = self.talk.restarts;
                self.talk.ev(Ev::LoginDone(if *ok { Ok(()) } else { Err("it ended with exit code 1".to_string()) }));
                // A program that ended badly where the agent's own sign-in was given up for it is begun again, and the loop says when it is.
                if self.talk.restarts > restarts {
                    self.talk.ev(Ev::Restarted(Ok(None)));
                }
            }
            Op::Tick(secs) => {
                self.talk.later(Duration::from_secs(*secs));
                self.talk.ev(Ev::Tick);
            }
            Op::Once(once) => {
                let told = self.talk.engine.told_by_program(once.event());
                self.talk.absorb(told);
            }
            Op::Up => self.agent.up(&mut self.talk),
            Op::Stale { .. } | Op::Join | Op::Leave(_) | Op::Cut(_) | Op::Heal(_) | Op::Deliver(_) | Op::Settle => {}
        }
        self.agent.pump(&mut self.talk);
        self.deliver();
    }

    /// The program reads what the window at this place wrote first. While the sign-in goes on at the terminal (`signing`) what a window writes to the pane is read by the program that
    /// is run there, not by this one: it is lost. Whether the program read it.
    fn read_one(&mut self, at: usize, signing: bool) -> bool {
        if self.wins.is_empty() {
            return false;
        }
        let at = at % self.wins.len();
        let Some(input) = self.wins[at].writes.pop_front() else {
            return false;
        };
        // What a window writes to a program that ended is lost, as what it writes to a sign-in is.
        if signing || self.talk.exit.is_some() {
            return false;
        }
        self.talk.says(input);
        self.agent.pump(&mut self.talk);
        self.deliver();
        true
    }

    fn rail(&self) -> Vec<String> {
        self.talk.told.iter().map(|told| format!("{:?} {:?}", told.state, told.message)).collect()
    }
}

/// What differs, by class, and where in the walk it was found.
#[derive(Clone, Debug)]
struct Failure {
    class: String,
    detail: String,
    at: usize,
}

impl Failure {
    fn new(class: impl Into<String>, detail: impl Into<String>) -> Failure {
        Failure { class: class.into(), detail: detail.into(), at: 0 }
    }

    fn from_panic(panic: Box<dyn std::any::Any + Send>) -> Failure {
        let words = panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|words| words.to_string())).unwrap_or_default();
        let head: String = words.chars().take(70).collect();
        Failure::new(format!("panic: {head}"), words)
    }
}

/// A row without the seconds that a window counts on the clock of the machine. The footer of a turn says how long it ran from the count that the window was told and the time that has gone by since,
/// and the time of a walk is the program's own (`Op::Tick`), which no window's clock follows: the window that was told the turn again after the walk's seconds went by counts them, and the one that
/// was there all along does not. In a real run both clocks are the same one, so the seconds are no fact to be set beside another window's.
fn clock_free(row: &str) -> String {
    if !row.starts_with("footer ") {
        return row.to_string();
    }
    // The row ends with the seconds, and perhaps with a mark in brackets that says which of several footers it is.
    let (body, mark) = match row.rfind(" [") {
        Some(at) if row.ends_with(']') => row.split_at(at),
        _ => (row, ""),
    };
    match body.rsplit_once(' ') {
        Some((head, secs)) if secs.strip_suffix('s').is_some_and(|count| !count.is_empty() && count.bytes().all(|byte| byte.is_ascii_digit())) => format!("{head}{mark}"),
        _ => row.to_string(),
    }
}

/// What a window shows, a fact at a time, to be set beside what another window shows.
fn project(log: &ChatLog) -> Vec<(&'static str, String)> {
    let ask = match log.asked() {
        Some(ask) => format!("#{} {:?} {:?} {:?} step {:?} behind {}", ask.id, ask.what, ask.title, ask.offers, ask.shape.step, ask.shape.behind),
        None => "none".to_string(),
    };
    vec![
        ("rows", log.describe().iter().map(|row| clock_free(row)).collect::<Vec<_>>().join("\n")),
        ("question", ask),
        ("working", log.working.is_some().to_string()),
        ("over", log.over.to_string()),
        ("ready", log.ready.to_string()),
        ("sign-in at the terminal", log.login.to_string()),
        ("sign-in by the agent", format!("{:?}", log.agent_signing)),
        ("asleep", log.asleep.to_string()),
        ("next run", log.next_run.to_string()),
        ("waking", log.waking.to_string()),
        ("questions that do not wait", log.later.len().to_string()),
        ("to-dos", log.todos.len().to_string()),
        ("settings", log.settings.len().to_string()),
        ("commands", log.commands.len().to_string()),
        ("usage", log.usage.is_some().to_string()),
        ("goal", log.goal.is_some().to_string()),
        ("title", format!("{:?}", log.title)),
        ("retrying", log.retrying.is_some().to_string()),
        ("silence", log.silent.is_some().to_string()),
        ("programs left running", log.running.len().to_string()),
        ("programs the agent runs", log.own_running.len().to_string()),
        ("helpers", log.subagents.len().to_string()),
        ("steered", log.steered.len().to_string()),
        // The messages that a Stop gave back are told once, to the windows that are there, into their drafts: a window that asks has the words already (`Engine::window`, `QueueDropped`), so what a log
        // holds of them is no fact of the Thread to be set beside another window's (`the_messages_that_a_stop_gave_back_are_told_once_and_not_again_to_a_window_that_asks`).
        ("providers to sign in to", log.login_providers.is_some().to_string()),
        ("accounts to sign out of", log.logout_accounts.is_some().to_string()),
        ("tree", log.tree.is_some().to_string()),
        ("side questions", log.btw.topics.len().to_string()),
        ("how it was resumed", format!("{:?}", log.resumed)),
        ("history", log.history.to_string()),
        ("loading", format!("{:?}", log.loading_total)),
        ("suggestion", format!("{:?}", log.suggestion)),
        ("wait for room", log.work_wait.is_some().to_string()),
        // The facts that the program tells of its own accord (`TOLD_ONCE`).
        ("cache", format!("{:?}", log.cache)),
        ("preparing", format!("{:?}", log.preparing)),
        ("fetching", format!("{:?}", log.fetching)),
        ("printing", format!("{:?}", log.printing)),
    ]
}

/// The first place where two lists of rows differ, as the two rows that differ (a row that one list has and the other has not is None).
fn differing_rows<'a>(live: &'a str, other: &'a str) -> Option<(Option<&'a str>, Option<&'a str>)> {
    let (mut live_rows, mut other_rows) = (live.lines(), other.lines());
    loop {
        match (live_rows.next(), other_rows.next()) {
            (None, None) => return None,
            (a, b) if a == b => continue,
            (a, b) => return Some((a, b)),
        }
    }
}

/// A row as a name for a class: its first words, without the numbers (the seconds and the counts of one walk are the same fault in another).
fn row_name(row: Option<&str>) -> String {
    match row {
        None => "no row".to_string(),
        Some(row) => row.split_whitespace().take(3).map(|word| word.chars().filter(|ch| !ch.is_ascii_digit()).collect::<String>()).collect::<Vec<_>>().join(" "),
    }
}

fn short(text: &str) -> String {
    let head: String = text.chars().take(260).collect();
    if head.len() < text.len() { format!("{head}...") } else { head }
}

/// The last rows of a list, for a failure to be read by.
fn tail_of(rows: &str) -> String {
    let all: Vec<&str> = rows.lines().collect();
    let from = all.len().saturating_sub(5);
    format!("{:?}", &all[from..])
}

fn rows_failure(window: usize, live: &str, other: &str) -> Failure {
    let Some((a, b)) = differing_rows(live, other) else {
        return Failure::new("rows differ", "no row differs");
    };
    Failure::new(
        format!("rows differ: live \"{}\", other \"{}\"", row_name(a), row_name(b)),
        format!("window {window}: live row {:?}; other row {:?}; the live rows end {}; the other's end {}", a.unwrap_or("(no more rows)"), b.unwrap_or("(no more rows)"), tail_of(live), tail_of(other)),
    )
}

struct World {
    /// The control: one window that hears everything.
    ctl: Side,
    /// The same world, with the windows that come, go and ask.
    test: Side,
    names: usize,
    /// The number of the question that was answered last, for a window that answers it again.
    last_answered: Option<u64>,
    /// What a step itself found wrong, to be told by the next check.
    broken: Vec<Failure>,
    /// The two programs differed (in what they asked of the agent, what they asked of the rail): said once, and not looked at again.
    engine_diverged: bool,
}

impl World {
    fn new(scenario: Scenario) -> World {
        World { ctl: Side::new(scenario, true), test: Side::new(scenario, false), names: 0, last_answered: None, broken: Vec::new(), engine_diverged: false }
    }

    /// Whether the program has left (a Stop that is given up, a start that did not come, the agent gone): its loop is over, and no step of the world reaches it.
    fn ended(&self) -> bool {
        self.ctl.talk.exit.is_some() || self.test.talk.exit.is_some()
    }

    fn sync_clocks(&mut self) {
        let now = self.ctl.talk.now.max(self.test.talk.now);
        self.ctl.talk.now = now;
        self.test.talk.now = now;
    }

    /// What is done next, from what the control window shows: the weights say what is likely, a step that does not apply to the state is taken as no step.
    fn pick(&self, rng: &mut Rng) -> Op {
        let log = &self.ctl.wins[0].log;
        let agent = &self.ctl.agent;
        let turn = agent.turn_on();
        let asked = log.asked().map(|ask| (ask.id, ask.offers.len()));
        let mut table: Vec<(usize, Op)> = Vec::new();
        if let Some((ask, offers)) = asked {
            let choice = if offers == 0 || rng.below(6) == 0 { None } else { Some(rng.below(offers)) };
            table.push((8, Op::Answer { ask, choice }));
        }
        if let Some(old) = self.last_answered
            && asked.is_none_or(|(ask, _)| ask != old)
        {
            table.push((1, Op::Stale { choice: if rng.below(3) == 0 { None } else { Some(rng.below(2)) } }));
        }
        if turn {
            table.push((4, Op::Words(format!("w{}", rng.below(100)))));
            table.push((2, Op::Tool));
            table.push((1, Op::ToolEnds));
            table.push((3, Op::Permission));
            table.push((2, Op::Form));
            table.push((1, Op::Stop));
            if asked.is_none() {
                table.push((3, Op::TurnEnds));
            }
        }
        if log.ready && !log.over {
            table.push((if turn { 2 } else { 6 }, Op::Say(format!("m{}", rng.below(100)))));
        }
        if agent.held_auth.is_some() {
            table.push((3, Op::AuthDone));
            table.push((1, Op::AuthFails));
            table.push((1, Op::Escape));
        }
        if log.login {
            table.push((4, Op::LoginEnds(rng.below(3) != 0)));
        }
        if agent.held_load.is_some() {
            table.push((6, Op::History(format!("h{}", rng.below(100)))));
            table.push((2, Op::LoadDone));
        }
        // What the program says once: the cache of a turn that is at work, and the words of a start that is not over (an agent that is slow to answer `initialize` has the three of them).
        if turn {
            table.push((2, Op::Once(Once::Cache(rng.below(1000) as u64))));
        }
        if !log.ready {
            table.push((2, Op::Once(Once::Printing(rng.below(100) as u32))));
        }
        if agent.held_init.is_some() {
            table.push((2, Op::Once(Once::Preparing(rng.below(60) as u32))));
            table.push((1, Op::Once(Once::Fetching(rng.below(200) as u32))));
            table.push((3, Op::Up));
        }
        table.push((2, Op::Tick(1 + rng.below(3) as u64)));
        if self.test.wins.len() < MOST_WINDOWS {
            table.push((3, Op::Join));
        }
        if !self.test.wins.is_empty() {
            table.push((1, Op::Leave(rng.below(MOST_WINDOWS))));
            table.push((1, Op::Cut(rng.below(MOST_WINDOWS))));
        }
        let muted: Vec<usize> = self.test.wins.iter().enumerate().filter(|(_, win)| win.muted).map(|(at, _)| at).collect();
        if !muted.is_empty() {
            table.push((2, Op::Heal(muted[rng.below(muted.len())])));
        }
        let writing: Vec<usize> = self.test.wins.iter().enumerate().filter(|(_, win)| !win.writes.is_empty()).map(|(at, _)| at).collect();
        if !writing.is_empty() {
            table.push((4, Op::Deliver(writing[rng.below(writing.len())])));
        }
        table.push((1, Op::Settle));
        let total: usize = table.iter().map(|(weight, _)| weight).sum();
        let mut roll = rng.below(total);
        for (weight, op) in table {
            if roll < weight {
                return op;
            }
            roll -= weight;
        }
        Op::Settle
    }

    /// A step that both programs take.
    fn both(&mut self, op: &Op) {
        self.sync_clocks();
        self.ctl.world(op);
        self.test.world(op);
    }

    /// The program of the first side reads what the window at this place wrote, and the control is spoken to the same number of times.
    fn deliver_one(&mut self, at: usize) {
        self.sync_clocks();
        let signing = self.ctl.wins[0].log.login;
        if self.test.read_one(at, signing) {
            self.ctl.talk.ev(Ev::Key(Key::Chat("{}".to_string())));
            self.ctl.agent.pump(&mut self.ctl.talk);
            self.ctl.deliver();
        }
    }

    fn apply(&mut self, op: &Op) {
        match op {
            Op::Join => {
                if self.test.wins.len() < MOST_WINDOWS {
                    self.names += 1;
                    self.test.wins.push(Win::new(self.names, false));
                }
            }
            Op::Leave(at) => {
                if !self.test.wins.is_empty() {
                    let at = at % self.test.wins.len();
                    self.test.wins.remove(at);
                }
            }
            Op::Cut(at) => {
                if !self.test.wins.is_empty() {
                    let at = at % self.test.wins.len();
                    let win = &mut self.test.wins[at];
                    win.muted = true;
                    win.up = false;
                }
            }
            Op::Heal(at) => {
                if !self.test.wins.is_empty() {
                    let at = at % self.test.wins.len();
                    let win = &mut self.test.wins[at];
                    if win.muted {
                        win.muted = false;
                        win.up = false;
                        // What `Terminal` does when its link is back: it asks again if the program has ever spoken to it.
                        win.waits = win.hearing.reconnected();
                        if win.waits {
                            win.writes.push_back(chat::Input::Resend);
                        }
                    }
                }
            }
            Op::Deliver(at) => self.deliver_one(*at),
            Op::Settle => self.settle(),
            Op::Answer { ask, .. } => {
                self.last_answered = Some(*ask);
                self.both(op);
            }
            Op::Stale { choice } => {
                let Some(old) = self.last_answered else {
                    return;
                };
                let waiting = self.ctl.wins[0].log.asked().map(|ask| ask.id);
                self.both(&Op::Answer { ask: old, choice: *choice });
                let after = self.ctl.wins[0].log.asked().map(|ask| ask.id);
                if waiting.is_some_and(|ask| ask != old) && waiting != after {
                    self.broken.push(Failure::new(
                        "an answer to a question that was answered took the question that waits for its answer",
                        format!("#{old} was answered again; #{:?} waited, and after it #{after:?} does", waiting),
                    ));
                }
            }
            world => self.both(world),
        }
    }

    /// Every road emptied: a beat is told, so that a window that came late asks, and the program reads what the windows wrote, until none is left.
    fn settle(&mut self) {
        for _ in 0..4 {
            self.both(&Op::Tick(1));
            loop {
                let mut any = false;
                for at in 0..self.test.wins.len() {
                    if !self.test.wins[at].writes.is_empty() {
                        any = true;
                        self.deliver_one(at);
                    }
                }
                if !any {
                    break;
                }
            }
        }
    }

    /// What must hold after each step: what is wrong, a class once for each window that shows it (and for the programs, once).
    fn check(&mut self) -> Vec<Failure> {
        let mut found = std::mem::take(&mut self.broken);
        let live = project(&self.ctl.wins[0].log);
        let waiting = !self.test.talk.asks_is_empty();
        // A program that ended has nothing more that it waits for, whatever it was holding when it did.
        let ended = self.test.talk.exit.is_some();
        for win in &mut self.test.wins {
            if !win.up || win.waits || win.muted || win.diverged {
                continue;
            }
            let shown = project(&win.log);
            let mut failure = None;
            for ((name, want), (_, got)) in live.iter().zip(shown.iter()) {
                if want != got {
                    failure = Some(if *name == "rows" {
                        rows_failure(win.name, want, got)
                    } else {
                        Failure::new(format!("a window shows other {name} than the live one"), format!("window {}: live: {}; other: {}", win.name, short(want), short(got)))
                    });
                    break;
                }
            }
            if failure.is_none() && !ended && win.log.asked().is_some() != waiting {
                failure = Some(Failure::new(
                    "a window does not show the question that the program waits for",
                    format!("window {} shows {}; the program {}", win.name, if win.log.asked().is_some() { "one" } else { "none" }, if waiting { "waits" } else { "does not wait" }),
                ));
            }
            if let Some(failure) = failure {
                win.diverged = true;
                found.push(failure);
            }
        }
        if !self.engine_diverged {
            let mut engine = None;
            let (a, b) = (self.ctl.talk.sent_methods(), self.test.talk.sent_methods());
            if self.ctl.talk.asks_is_empty() != self.test.talk.asks_is_empty() {
                engine = Some(Failure::new("the program holds other questions than the control", format!("control waits: {}", !self.ctl.talk.asks_is_empty())));
            } else if a != b {
                let tail = |all: &[String]| all.iter().rev().take(6).rev().cloned().collect::<Vec<_>>();
                engine = Some(Failure::new("the agent was sent other things than the control's", format!("control sent {:?}; other {:?}", tail(&a), tail(&b))));
            } else if self.ctl.rail() != self.test.rail() {
                engine = Some(Failure::new("the rail was told other words than the control's", format!("control {:?}; other {:?}", self.ctl.rail().last(), self.test.rail().last())));
            }
            if let Some(engine) = engine {
                self.engine_diverged = true;
                found.push(engine);
            }
        }
        found
    }

    /// A new window comes beside a Thread that has lived, every road is emptied, and every window that is not cut must have the Thread and show what the live one does.
    fn finish(&mut self) -> Vec<Failure> {
        self.names += 1;
        self.test.wins.push(Win::new(self.names, false));
        self.apply(&Op::Settle);
        let mut found = self.check();
        // A program that ended tells nobody the Thread again, and one that waits for a sign-in at the terminal says nothing until it is over (no beat is told: a window that asked would write
        // into the sign-in).
        let silent = self.test.talk.exit.is_some() || self.ctl.wins[0].log.login;
        for win in &self.test.wins {
            if !win.muted && !win.up && !win.diverged && !silent {
                found.push(Failure::new("a window that came was never told the Thread", format!("window {} waits: {}", win.name, win.waits)));
            }
        }
        found
    }
}

/// The steps of a walk of this seed, made as the world is seen, and what failed.
fn walk_into(scenario: Scenario, seed: u64, ops: &mut Vec<Op>, failures: &mut Vec<Failure>) {
    let mut rng = Rng::new(seed);
    let mut world = World::new(scenario);
    for at in 0..STEPS {
        // The walk ends with the program: nothing more is said to one that has left (`Side::world`).
        if world.ended() {
            break;
        }
        let op = world.pick(&mut rng);
        ops.push(op.clone());
        world.apply(&op);
        for mut failure in world.check() {
            failure.at = at;
            failures.push(failure);
        }
    }
    for mut failure in world.finish() {
        failure.at = STEPS;
        failures.push(failure);
    }
}

fn walk(scenario: Scenario, seed: u64) -> (Vec<Op>, Vec<Failure>) {
    let (mut ops, mut failures) = (Vec::new(), Vec::new());
    let outcome = catch_unwind(AssertUnwindSafe(|| walk_into(scenario, seed, &mut ops, &mut failures)));
    if let Err(panic) = outcome {
        let mut failure = Failure::from_panic(panic);
        failure.at = ops.len().saturating_sub(1);
        failures.push(failure);
    }
    (ops, failures)
}

/// The steps given, from the beginning: what fails, each class once.
fn run_ops(scenario: Scenario, ops: &[Op]) -> Vec<Failure> {
    let mut failures = Vec::new();
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let mut world = World::new(scenario);
        for (at, op) in ops.iter().enumerate() {
            world.apply(op);
            for mut failure in world.check() {
                failure.at = at;
                failures.push(failure);
            }
        }
        for mut failure in world.finish() {
            failure.at = ops.len();
            failures.push(failure);
        }
    }));
    if let Err(panic) = outcome {
        failures.push(Failure::from_panic(panic));
    }
    failures
}

/// A walk that failed, with the steps that are left when none can be taken out and the class stays.
fn shrink(scenario: Scenario, mut ops: Vec<Op>, failure: &Failure) -> Vec<Op> {
    ops.truncate(failure.at + 1);
    let stays = |ops: &[Op]| run_ops(scenario, ops).iter().any(|found| found.class == failure.class);
    for _ in 0..4 {
        let mut changed = false;
        let mut at = ops.len();
        while at > 0 {
            at -= 1;
            let mut shorter = ops.clone();
            shorter.remove(at);
            if stays(&shorter) {
                ops = shorter;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    ops
}

struct Found {
    scenario: Scenario,
    seed: u64,
    ops: Vec<Op>,
    failure: Failure,
    hits: usize,
}

/// The world of each seed of the four shards: the three kinds of agent in turn.
fn world_of(seed: u64) -> Scenario {
    match seed % 3 {
        0 => Scenario::Plain,
        1 => Scenario::Unsigned,
        _ => Scenario::Resumed,
    }
}

/// The classes of failure of the walks from `from` to `to`, each with the first walk that found it, shrunk.
fn explore(from: u64, to: u64) -> Vec<Found> {
    explore_in(from, to, world_of)
}

/// The same, in the world that `world_of` says for each seed.
fn explore_in(from: u64, to: u64, world_of: fn(u64) -> Scenario) -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    for seed in from..to {
        let scenario = world_of(seed);
        let (ops, failures) = walk(scenario, seed);
        let mut seen: Vec<String> = Vec::new();
        for failure in failures {
            if seen.contains(&failure.class) {
                continue;
            }
            seen.push(failure.class.clone());
            if let Some(known) = found.iter_mut().find(|known| known.failure.class == failure.class) {
                known.hits += 1;
                continue;
            }
            if found.len() >= MOST_CLASSES {
                continue;
            }
            let shrunk = shrink(scenario, ops.clone(), &failure);
            let failure = run_ops(scenario, &shrunk).into_iter().find(|found| found.class == failure.class).unwrap_or(failure);
            found.push(Found { scenario, seed, ops: shrunk, failure, hits: 1 });
        }
    }
    found
}

fn report(found: &[Found]) -> String {
    let mut text = format!("{} class(es) of counterexamples\n", found.len());
    for one in found {
        text.push_str(&format!("\n== {} (found by {} walk(s))\n", one.failure.class, one.hits));
        text.push_str(&format!("{:?} world, seed {}, {} step(s) after shrinking, then a window comes and every road is emptied:\n", one.scenario, one.seed, one.ops.len()));
        for (at, op) in one.ops.iter().enumerate() {
            text.push_str(&format!("  {}. {:?}\n", at + 1, op));
        }
        text.push_str(&format!("{}\n", one.failure.detail));
    }
    text
}

fn hunt(from: u64, to: u64) {
    let found = explore(from, to);
    assert!(found.is_empty(), "{}", report(&found));
}

#[test]
fn a_tick_a_beat_later_tells_the_windows_that_the_program_is_there() {
    let mut side = Side::new(Scenario::Plain, true);
    side.talk.later(Duration::from_secs(1));
    side.talk.ev(Ev::Tick);
    let told = side.talk.heard();
    assert!(told.contains(&chat::Event::Beat), "the beat is what a window that comes late asks by: {told:?}");
}

#[test]
fn a_window_that_comes_late_is_told_the_thread_on_the_next_beat_and_shows_what_the_live_one_shows() {
    let mut world = World::new(Scenario::Plain);
    for op in [Op::Words("some words".into()), Op::Permission, Op::Join, Op::Settle] {
        world.apply(&op);
        let found = world.check();
        assert!(found.is_empty(), "{found:?}");
    }
    assert!(world.finish().is_empty());
    assert!(world.test.wins.iter().all(|win| win.up), "every window has the Thread");
}

#[test]
fn a_sign_in_that_failed_is_not_told_again_when_a_window_comes() {
    // The agent signs itself in, the page fails, and the ways are asked again: a window that comes now is told the question, not that the sign-in goes on.
    let mut world = World::new(Scenario::Unsigned);
    let ask = world.ctl.wins[0].log.asked().expect("the ways are asked").id;
    world.apply(&Op::Answer { ask, choice: Some(0) });
    assert!(world.ctl.wins[0].log.agent_signing.is_some(), "the agent signs itself in");
    world.apply(&Op::AuthFails);
    assert!(world.ctl.wins[0].log.agent_signing.is_none() && world.ctl.wins[0].log.asked().is_some(), "the ways are asked again after the failure");
    for op in [Op::Join, Op::Settle] {
        world.apply(&op);
        let found = world.check();
        assert!(found.is_empty(), "{found:?}");
    }
    assert!(world.test.wins.iter().all(|win| win.up && win.log.agent_signing.is_none() && win.log.asked().is_some()), "every window shows the question and none a sign-in that goes on");
    assert!(world.finish().is_empty());
}

#[test]
fn a_sign_in_at_the_terminal_that_ends_badly_asks_the_ways_again_for_every_window() {
    let mut world = World::new(Scenario::Unsigned);
    let ask = world.ctl.wins[0].log.asked().expect("the ways are asked").id;
    world.apply(&Op::Answer { ask, choice: Some(0) });
    world.apply(&Op::Escape);
    assert!(world.ctl.wins[0].log.login, "the sign-in goes on at the terminal");
    for op in [Op::Join, Op::Settle, Op::LoginEnds(false), Op::Settle] {
        world.apply(&op);
        let found = world.check();
        assert!(found.is_empty(), "{found:?}");
    }
    assert!(!world.ctl.wins[0].log.login && world.ctl.wins[0].log.asked().is_some(), "the ways are asked again when it ended badly");
    assert!(world.finish().is_empty());
}

#[test]
fn a_window_that_answers_a_question_again_does_not_answer_the_next_one() {
    let mut world = World::new(Scenario::Plain);
    world.apply(&Op::Words("a".into()));
    world.apply(&Op::Permission);
    let first = world.ctl.wins[0].log.asked().expect("a question waits").id;
    world.apply(&Op::Answer { ask: first, choice: Some(0) });
    assert!(world.ctl.wins[0].log.asked().is_none(), "the first was answered");
    world.apply(&Op::Permission);
    let second = world.ctl.wins[0].log.asked().expect("the next one waits").id;
    assert_ne!(first, second);
    world.apply(&Op::Stale { choice: Some(0) });
    assert_eq!(world.ctl.wins[0].log.asked().map(|ask| ask.id), Some(second), "the question that waits still waits");
    let found = world.check();
    assert!(found.is_empty(), "{found:?}");
    assert!(world.finish().is_empty());
}

/// The footer of a turn is set beside another window's by what it says and not by the seconds, which each window counts on its own clock.
#[test]
fn the_seconds_of_a_footer_are_left_out_of_what_windows_are_compared_by() {
    assert_eq!(clock_free("footer stopped:  3s"), clock_free("footer stopped:  0s"));
    assert_eq!(clock_free("footer fine: done 1s"), "footer fine: done");
    assert_eq!(clock_free("footer failed: it failed: ECONNRESET 1s [failed 2x]"), "footer failed: it failed: ECONNRESET [failed 2x]");
    assert_ne!(clock_free("footer stopped:  3s"), clock_free("footer fine: done 3s"));
    assert_eq!(clock_free("user: m1 2s"), "user: m1 2s");
}

/// What a Stop gives back of the messages that waited goes into the field of the window that is there, once. Another window's asking begins the telling again with `Reset` for every window,
/// and the field has the words already: no window is told them again, and the log of one that asks has none to compare with what the window that never asks was told.
#[test]
fn the_messages_that_a_stop_gave_back_are_told_once_and_not_again_to_a_window_that_asks() {
    let mut world = World::new(Scenario::Plain);
    for op in [Op::Say("waits".into()), Op::Stop] {
        world.apply(&op);
    }
    assert!(!world.ctl.wins[0].log.dropped_queue.is_empty(), "the window that was there is given the words back");
    for op in [Op::Join, Op::Settle] {
        world.apply(&op);
        let found = world.check();
        assert!(found.is_empty(), "{found:?}");
    }
    assert!(world.test.wins.iter().all(|win| win.up && win.log.dropped_queue.is_empty()), "no window is given the same words again");
    assert!(!world.ctl.wins[0].log.dropped_queue.is_empty(), "the window that was never told the Thread again still holds what it was given");
    assert!(world.finish().is_empty());
}

/// The words of a start that stood while an agent signed in at the terminal and came up are taken away by the first `Hello` that says it is up. A window that is told the Thread later has them
/// in what it is told before that `Hello` is told, so what is kept leaves them out.
#[test]
fn the_notes_of_a_start_that_is_over_are_not_told_again_to_a_window_that_comes_later() {
    let mut world = World::new(Scenario::Unsigned);
    let ask = world.ctl.wins[0].log.asked().expect("the ways are asked").id;
    for op in [Op::Answer { ask, choice: Some(0) }, Op::Escape, Op::LoginEnds(true), Op::Say("m60".into()), Op::Join, Op::Settle] {
        world.apply(&op);
        let found = world.check();
        assert!(found.is_empty(), "{found:?}");
    }
    let rows = world.test.wins.last().expect("a window came").log.describe();
    assert!(rows.iter().all(|row| !row.starts_with("note: Signing in")), "the note of the sign-in at the terminal stands under the agent that is up: {rows:?}");
    assert!(world.finish().is_empty());
}

/// A program that has left says nothing more and hears nothing: the second Stop of a turn that does not end gives the program up, and what the agent or a window does after it is no step.
#[test]
fn a_program_that_has_left_is_not_spoken_to_again() {
    let mut world = World::new(Scenario::Plain);
    for op in [Op::Settle, Op::Stop, Op::Stop] {
        world.apply(&op);
    }
    assert!(world.ended(), "the second Stop ends the program");
    for op in [Op::Form, Op::Words("late".into()), Op::Tick(60), Op::Join, Op::Settle] {
        world.apply(&op);
    }
    assert!(world.test.talk.asks_is_empty() && world.ctl.talk.asks_is_empty(), "a question that the agent asks after the end is heard by nobody");
    assert!(world.check().is_empty());
    assert!(world.finish().is_empty());
}

#[test]
fn every_window_shows_what_the_live_one_shows_shard_a() {
    hunt(0, SHARD);
}

#[test]
fn every_window_shows_what_the_live_one_shows_shard_b() {
    hunt(SHARD, SHARD * 2);
}

#[test]
fn every_window_shows_what_the_live_one_shows_shard_c() {
    hunt(SHARD * 2, SHARD * 3);
}

#[test]
fn every_window_shows_what_the_live_one_shows_shard_d() {
    hunt(SHARD * 3, SHARD * 4);
}

/// The agent that is slow to start, with the windows that come, go and ask while the program tells how it starts.
#[test]
fn every_window_shows_what_the_live_one_shows_while_the_agent_starts() {
    // Only the words that the program tells once are this walk's business: what else the windows differ in is printed by the shards, whose classes are their own.
    let found: Vec<Found> = explore_in(0, SHARD, |_| Scenario::Starting).into_iter().filter(|one| TOLD_ONCE.iter().any(|fact| one.failure.class == format!("a window shows other {fact} than the live one"))).collect();
    assert!(found.is_empty(), "{}", report(&found));
}

/// The three words of a start, told to the window that is there: another window asks for the Thread, and the telling begins with `Reset` for both. The one that was there is not left without
/// them, and the one that asks has them.
#[test]
fn a_window_that_was_told_how_the_agent_starts_keeps_it_when_another_window_asks() {
    let mut world = World::new(Scenario::Starting);
    for op in [Op::Once(Once::Fetching(80)), Op::Once(Once::Preparing(4)), Op::Once(Once::Printing(12)), Op::Join, Op::Settle] {
        world.apply(&op);
        let found = world.check();
        assert!(found.is_empty(), "{found:?}");
    }
    let kept = &world.test.wins[0].log;
    assert!(kept.preparing.is_some() && kept.fetching.is_some() && kept.printing.is_some(), "the window that was there has what it was told of the start: {:?} {:?} {:?}", kept.preparing, kept.fetching, kept.printing);
    // The start ends for every window by the answer of the agent, the ones that kept the words as the ones that did not.
    world.apply(&Op::Up);
    let found = world.check();
    assert!(found.is_empty(), "{found:?}");
    assert!(world.test.wins.iter().all(|win| win.log.preparing.is_none() && win.log.fetching.is_none() && win.log.printing.is_none()), "the agent is up and no window says it starts");
    assert!(world.finish().is_empty());
}

/// What a turn used of the prompt cache is told before the turn ends, to the window that is there: another window that asks does not take it from that one, and has it too.
#[test]
fn a_window_that_was_told_the_cache_of_a_turn_keeps_it_when_another_window_asks() {
    let mut world = World::new(Scenario::Plain);
    for op in [Op::Once(Once::Cache(900)), Op::Join, Op::Settle] {
        world.apply(&op);
        let found = world.check();
        assert!(found.is_empty(), "{found:?}");
    }
    assert!(world.test.wins[0].log.cache.is_some(), "the window that was there still has the cache of the turn");
    assert!(world.finish().is_empty());
}
