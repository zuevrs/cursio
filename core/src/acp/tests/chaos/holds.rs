//! The replay of a wire through the engine of its card, and what every Thread must keep to whatever the wire was.
//!
//! The four holds of `hostile.rs` (no panic; the turn that is at work can still be ended, by the agent or by Stop; a new message can be sent after
//! it; each request of the agent is answered once, never twice and never not at all) and the Thread's own: no row is left at work after the end of a
//! turn, no row is there twice, a turn has one end, and what is done is bounded by what came in (counted in lines, events and bytes, never in
//! seconds). The helpers of `hostile.rs` are the ones used here.

use super::corpus::{Item, Way, Wire};
use super::hostile::answers_to;
use super::*;
use crate::acp::cli::{MOST_MESSAGE, each_line, event_of};
use crate::acp::wire::Message;

/// What a hold is called in a failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Hold {
    /// The engine, a card or the Thread panicked.
    Panic,
    /// The lines that the pipe gave are not the lines that were written, whatever the sizes of the reads.
    Pipe,
    /// An agent that gave no session was not given up on in words.
    NeverReady,
    /// The Thread still shows work after every turn was ended, by the agent or by Stop.
    Stuck,
    /// A message that was sent after all this was not sent.
    NoNextPrompt,
    /// A request of the agent was answered twice, or not at all.
    Answers,
    /// A question waits for a person after every turn was ended.
    Asks,
    /// The rail is told that the agent works when nothing does.
    Rail,
    /// A row of a tool is still at work in a turn that is over.
    RowWorking,
    /// Two rows are of one call.
    RowTwice,
    /// A turn ended more than once, or one that was not begun ended.
    DoneTwice,
    /// What was told or sent is more than the size of what came in allows.
    Bounded,
}

impl Hold {
    pub(super) fn name(self) -> &'static str {
        match self {
            Hold::Panic => "panic",
            Hold::Pipe => "pipe",
            Hold::NeverReady => "never-ready",
            Hold::Stuck => "stuck",
            Hold::NoNextPrompt => "no-next-prompt",
            Hold::Answers => "answers",
            Hold::Asks => "asks",
            Hold::Rail => "rail",
            Hold::RowWorking => "row-working",
            Hold::RowTwice => "row-twice",
            Hold::DoneTwice => "done-twice",
            Hold::Bounded => "bounded",
        }
    }
}

/// A hold that was broken, and how.
#[derive(Clone, Debug)]
pub(super) struct Broken {
    pub(super) hold: Hold,
    pub(super) detail: String,
}

fn broken(hold: Hold, detail: impl Into<String>) -> Broken {
    Broken { hold, detail: detail.into() }
}

/// How the turns that are still open at the end of the wire are ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    /// The agent answers each prompt with the end of its turn.
    Agent,
    /// The person presses Stop, and the agent answers the prompt as cut.
    Stop,
}

/// The reads of a pipe that gives its bytes in pieces: each read ends where the next place of `cuts` is, and what is past the last is given whole.
struct Chunked<'a> {
    bytes: &'a [u8],
    at: usize,
    cuts: Vec<usize>,
}

impl std::io::Read for Chunked<'_> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let rest = self.bytes.len() - self.at;
        let next = self.cuts.iter().copied().filter(|&cut| cut > self.at).min().unwrap_or(self.bytes.len());
        let take = rest.min(next - self.at).min(into.len());
        into[..take].copy_from_slice(&self.bytes[self.at..self.at + take]);
        self.at += take;
        Ok(take)
    }
}

/// A Thread with the wire of an agent played into it, the way the program plays it: the bytes of the agent's pipe, read by lines, each made an event; the
/// person's moves where the recording has them; the clock moved by the silences.
pub(super) struct Replay {
    pub(super) talk: Talk,
    pub(super) log: chat::ChatLog,
    clock: Duration,
    /// The asks that the window was given and nobody has answered, the newest last.
    open: Vec<u64>,
    /// Every ask is answered with the first offer that allows once as soon as it is shown (the replays that hold their asks).
    held: bool,
    /// The requests of the agent that reached the engine, as `(id, method)`.
    requests: Vec<(Value, String)>,
    /// The ids of the answers that reached the engine.
    responded: Vec<Value>,
    lines: usize,
    bytes: usize,
    events: usize,
    weight: usize,
    started: usize,
    done: usize,
    turn_open: bool,
    ended_twice: Vec<String>,
    over: bool,
    pipe: Option<String>,
    /// How long the agent's card lets a first session be waited for (`VendorSpec::first_session_within_secs`), where it says so.
    first_session: Duration,
    /// The end of the channel of the Thread's door, which has to stay up for a replay with the door open.
    _calls: Option<Box<dyn std::any::Any>>,
}

impl Replay {
    pub(super) fn new(wire: &Wire) -> Replay {
        let spec = wire.vendor.spec();
        let plain = matches!(wire.way, Way::Plain { .. });
        let mut opts = parse_args(&[spec.tui_binary.to_string()], !plain, false, 80).unwrap_or_else(|e| panic!("[{}] parse_args failed: {e}", wire.name));
        opts.cwd = PathBuf::from("/work/project");
        opts.chat = true;
        opts.once = false;
        let mut held = false;
        match wire.way {
            Way::Person => {
                opts.approve = Approve::Ask;
                opts.prompt = None;
            }
            Way::Plain { prompt, held: asks } => {
                held = asks;
                if asks {
                    opts.approve = Approve::Ask;
                    opts.interactive = true;
                } else {
                    opts.approve = Approve::All;
                }
                opts.prompt = Some(prompt.to_string());
            }
        }
        if wire.door {
            opts.tools = crate::config::ChatTools::Panes;
            opts.mcp_servers = vec![cursio_server(&["mcp"])];
        }
        let mut talk = Talk::new(opts);
        let mut calls: Option<Box<dyn std::any::Any>> = None;
        if wire.door {
            let (tx, rx) = std::sync::mpsc::channel();
            talk.engine.listen_for_tools(tx);
            calls = Some(Box::new(rx));
        }
        Replay {
            talk,
            log: chat::ChatLog::default(),
            clock: Duration::from_secs(1),
            open: Vec::new(),
            held,
            requests: Vec::new(),
            responded: Vec::new(),
            lines: 0,
            bytes: 0,
            events: 0,
            weight: 0,
            started: 0,
            done: 0,
            turn_open: false,
            ended_twice: Vec::new(),
            over: false,
            pipe: None,
            first_session: Duration::from_secs(spec.first_session_within_secs.unwrap_or(0)),
            _calls: calls,
        }
    }

    /// One event goes to the engine at the moment of the replay's clock, so that no line of a replay depends on how long the machine took.
    fn feed(&mut self, ev: Ev) {
        // A program that has left hears nothing more: no tick and no line reaches it (the loop that runs the engine ends at its exit), so nothing it
        // might tell of an agent that is already given up on is told to the Thread.
        if self.over {
            return;
        }
        // `Talk::ev` moves its own clock on by 50 ms before the event: it is set that far back.
        self.talk.now = self.clock.saturating_sub(Duration::from_millis(50));
        self.talk.ev(ev);
        self.after();
    }

    /// What the engine told since the last look goes to the Thread's rows, and is counted.
    fn after(&mut self) {
        let mut cards: Vec<(u64, Option<usize>)> = Vec::new();
        for event in self.talk.heard() {
            match &event {
                chat::Event::Beat => continue,
                chat::Event::Started => {
                    self.started += 1;
                    self.turn_open = true;
                }
                chat::Event::Done { .. } => {
                    self.done += 1;
                    if !self.turn_open {
                        self.ended_twice.push(format!("a turn ended when none was begun (end number {}, {} begun)", self.done, self.started));
                    }
                    self.turn_open = false;
                }
                chat::Event::Ask { id, shape, .. } => {
                    self.open.push(*id);
                    cards.push((*id, shape.ways.iter().position(|way| way == "allow_once")));
                }
                chat::Event::Answered { id, .. } => self.open.retain(|open| open != id),
                chat::Event::Over => self.over = true,
                _ => {}
            }
            self.events += 1;
            self.weight += Telling::weight(&event);
            self.log.apply(event);
        }
        if self.talk.exit.is_some() {
            self.over = true;
        }
        if self.held {
            for (ask, at) in cards {
                if let Some(at) = at {
                    self.input(chat::Input::Answer { ask, choice: Some(at) });
                }
            }
        }
    }

    fn input(&mut self, input: chat::Input) {
        self.feed(Ev::Key(Key::Chat(chat::input_json(&input))));
    }

    /// A silence: the time goes on a second at a time, and the engine is ticked at each, as the program ticks it while a Thread waits.
    fn wait(&mut self, by: Duration) {
        let mut left = by;
        while !left.is_zero() {
            let step = left.min(Duration::from_secs(1));
            self.clock += step;
            left -= step;
            self.feed(Ev::Tick);
        }
    }

    /// The id that the engine gave a request, for the id that the recording gives its answer: 1 is `initialize`, 2 is `session/new`, and 3 on are the
    /// prompts, in the order the engine sent them. None where the engine never sent that request.
    fn engine_id(&self, canonical: u64) -> Option<u64> {
        let (method, nth) = match canonical {
            1 => ("initialize", 0),
            2 => ("session/new", 0),
            n if n >= 3 => ("session/prompt", (n - 3) as usize),
            _ => return None,
        };
        self.talk.sent.iter().filter(|frame| frame["method"] == method).nth(nth).and_then(|frame| frame["id"].as_u64())
    }

    /// An event of the agent's pipe: an answer to a request is for the number that the engine gave the request, and one for a request that it never sent is left out.
    fn deliver(&mut self, ev: Ev) {
        let ev = match ev {
            Ev::Agent(Message::Response { id, result }) => match id.as_u64() {
                Some(canonical) => match self.engine_id(canonical) {
                    Some(real) => Ev::Agent(Message::Response { id: json!(real), result }),
                    None => return,
                },
                None => Ev::Agent(Message::Response { id, result }),
            },
            other => other,
        };
        match &ev {
            Ev::Agent(Message::Request { id, method, .. }) => self.requests.push((id.clone(), method.clone())),
            Ev::Agent(Message::Response { id, .. }) => self.responded.push(id.clone()),
            _ => {}
        }
        self.feed(ev);
    }

    /// The bytes that the agent wrote, read by lines in the pieces that `cuts` says.
    fn pipe_in(&mut self, bytes: Vec<u8>, cuts: Vec<usize>, written: Vec<String>) {
        if bytes.is_empty() {
            return;
        }
        let mut read: Vec<String> = Vec::new();
        each_line(Chunked { bytes: &bytes, at: 0, cuts }, MOST_MESSAGE, |line, long| {
            read.push(line.clone());
            self.deliver(event_of(line, long));
            true
        });
        if read != written && self.pipe.is_none() {
            let at = (0..written.len().max(read.len())).find(|&i| written.get(i) != read.get(i)).unwrap_or(0);
            let words = |lines: &[String]| lines.get(at).map(|line| line.chars().take(80).collect::<String>());
            self.pipe = Some(format!("{} lines were written and {} were read; the first that differs is number {}: wrote {:?}, read {:?}", written.len(), read.len(), at + 1, words(&written), words(&read)));
        }
    }

    fn person(&mut self, value: &Value) {
        match value["person"].as_str().unwrap_or_default() {
            "say" => {
                let text = value["text"].as_str().unwrap_or_default().to_string();
                let files: Vec<String> = value["files"]
                    .as_array()
                    .map(|files| files.iter().filter_map(Value::as_str).map(|uri| uri.strip_prefix("file://").unwrap_or(uri).to_string()).collect())
                    .unwrap_or_default();
                self.input(chat::Input::Say { text, files });
            }
            "stop" => self.input(chat::Input::Cancel),
            "answer" => {
                let Some(&ask) = self.open.last() else { return };
                let choice = value["choice"].as_u64().map(|choice| choice as usize);
                self.input(chat::Input::Answer { ask, choice });
            }
            _ => {}
        }
    }

    /// The wire, as the person and the agent made it.
    pub(super) fn play(&mut self, items: &[Item]) {
        self.feed(Ev::Start);
        let mut bytes: Vec<u8> = Vec::new();
        let mut cuts: Vec<usize> = Vec::new();
        let mut written: Vec<String> = Vec::new();
        let mut split: Option<usize> = None;
        for item in items {
            match item {
                Item::Line(line) => {
                    if let Some(at) = split.take() {
                        cuts.push(bytes.len() + at.min(line.len()));
                    }
                    bytes.extend_from_slice(line);
                    bytes.push(b'\n');
                    written.push(String::from_utf8_lossy(line).into_owned());
                    self.lines += 1;
                    self.bytes += line.len();
                }
                Item::Split(at) => split = Some(*at),
                other => {
                    self.pipe_in(std::mem::take(&mut bytes), std::mem::take(&mut cuts), std::mem::take(&mut written));
                    match other {
                        Item::Pause(secs) => self.wait(Duration::from_secs_f64(secs.clamp(0.0, 3600.0))),
                        Item::Person(value) => self.person(value),
                        Item::End(code) => self.feed(Ev::Gone(*code)),
                        Item::Line(_) | Item::Split(_) => {}
                    }
                }
            }
        }
        self.pipe_in(bytes, cuts, written);
    }

    /// An answer of the agent to the request `id`, as the agent writes it: it reaches the engine under that number, not under the recording's.
    fn answer(&mut self, id: Value, result: Value) {
        self.responded.push(id.clone());
        let message = parse(&json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()).expect("a message");
        self.feed(Ev::Agent(message));
    }

    /// The prompts that went to the agent and that it has not answered.
    fn unanswered(&self) -> Vec<Value> {
        self.talk.sent.iter().filter(|frame| frame["method"] == "session/prompt").map(|frame| frame["id"].clone()).filter(|id| !self.responded.contains(id)).collect()
    }

    /// What a Thread whose agent is gone must be: nothing is at work, and the rail does not say it is.
    fn gone(&self) -> Result<(), Broken> {
        if self.log.working.is_some() {
            return Err(broken(Hold::Stuck, "the agent is gone and the Thread still shows work"));
        }
        self.rail()
    }

    fn rail(&self) -> Result<(), Broken> {
        match self.talk.told.iter().rev().find_map(|told| told.state) {
            Some(AgentState::Working) => {
                let states: Vec<AgentState> = self.talk.told.iter().filter_map(|told| told.state).collect();
                let last = &states[states.len().saturating_sub(6)..];
                Err(broken(Hold::Rail, format!("the rail is told that the agent works, and nothing does (the last states told: {last:?})")))
            }
            _ => Ok(()),
        }
    }

    /// The end of the wire: the silence that ends a turn that the agent began by itself, every turn that is still open ended, and what must then be so.
    pub(super) fn finish(&mut self, how: End) -> Result<(), Broken> {
        if let Some(pipe) = self.pipe.take() {
            return Err(broken(Hold::Pipe, pipe));
        }
        self.wait(Duration::from_secs(15));
        if self.over {
            return self.gone();
        }
        if !self.log.ready {
            // An agent that never gave a session is given up on, in words, and the Thread ends: after the 120 s that every agent is given, or what its card says a first start takes where that is more.
            let within = self.first_session.max(Duration::from_secs(120)) + Duration::from_secs(60);
            self.wait(within);
            return if self.over {
                self.gone()
            } else {
                Err(broken(Hold::NeverReady, format!("no session was given and the Thread did not end in {} s", within.as_secs() + 15)))
            };
        }
        if how == End::Stop {
            self.input(chat::Input::Cancel);
            if let Some(id) = self.unanswered().pop() {
                self.answer(id, json!({"stopReason": "cancelled"}));
            }
        }
        for round in 0.. {
            let Some(id) = self.unanswered().first().cloned() else { break };
            if round >= 100 {
                return Err(broken(Hold::Stuck, "a hundred prompts were answered and the Thread sends more"));
            }
            self.answer(id, json!({"stopReason": "end_turn"}));
        }
        // A turn that the agent began by itself, with a call of its that never ended, is given up on after the longest silence there is (`own_turn::LONGEST_SILENCE`, 600 s): the Thread is at rest by then.
        for _ in 0..700 {
            if self.over || self.log.working.is_none() {
                break;
            }
            self.wait(Duration::from_secs(1));
        }
        if self.over {
            return self.gone();
        }
        // What still works, a helper whose end never came or a call that never ended, is the person's to end: a Stop brings the Thread to rest.
        let mut stopped = "";
        if self.log.working.is_some() && how == End::Agent {
            stopped = ", a Stop was given";
            self.input(chat::Input::Cancel);
            for id in self.unanswered() {
                self.answer(id, json!({"stopReason": "cancelled"}));
            }
            for _ in 0..60 {
                if self.over || self.log.working.is_none() {
                    break;
                }
                self.wait(Duration::from_secs(1));
            }
            if self.over {
                return self.gone();
            }
        }
        if self.log.working.is_some() {
            return Err(broken(Hold::Stuck, format!("every prompt was answered ({how:?}), 700 s were let go by{stopped}, and the Thread still shows work: {:?}", self.log.working.as_ref().map(|working| &working.doing))));
        }
        self.rail()?;
        if self.log.asked().is_some() || !self.talk.asks_is_empty() || !self.open.is_empty() {
            return Err(broken(Hold::Asks, format!("every prompt was answered ({how:?}) and a question waits: card {}, engine {}, open {:?}", self.log.asked().is_some(), !self.talk.asks_is_empty(), self.open)));
        }
        self.answers()?;
        self.rows()?;
        if let Some(twice) = self.ended_twice.first() {
            return Err(broken(Hold::DoneTwice, twice.clone()));
        }
        self.bounds()?;
        // A message after all of it goes, and ends.
        let before = prompts_sent(&self.talk).len();
        self.input(chat::Input::Say { text: "next".into(), files: vec![] });
        let sent = prompts_sent(&self.talk);
        if self.over {
            return self.gone();
        }
        if sent.len() != before + 1 || sent.last().map(String::as_str) != Some("next") {
            return Err(broken(Hold::NoNextPrompt, format!("a message after the end of everything was not sent ({before} prompts before, {} after)", sent.len())));
        }
        let id = json!(last_prompt(&self.talk));
        self.answer(id, json!({"stopReason": "end_turn"}));
        if self.log.working.is_some() {
            return Err(broken(Hold::Stuck, "the message after the end of everything was answered and the Thread still shows work"));
        }
        self.rail()
    }

    /// Each request of the agent is answered once: as many answers as it made requests under that id. An agent that is gone is not waited for.
    fn answers(&self) -> Result<(), Broken> {
        let mut seen: Vec<&Value> = Vec::new();
        for (id, method) in &self.requests {
            if seen.contains(&id) {
                continue;
            }
            seen.push(id);
            let asked = self.requests.iter().filter(|(other, _)| other == id).count();
            let answered = answers_to(&self.talk, id);
            if answered != asked {
                return Err(broken(Hold::Answers, format!("{asked} request(s) with the id {id} ({method}) and {answered} answer(s)")));
            }
        }
        Ok(())
    }

    /// The rows: no two of one call, none of a tool at work in a turn that is over (a footer stands after it, as `chat_tools::Tree` says it; a call that came after the last footer is the agent's going
    /// on, and is shown as it is), but the calls that a helper goes on under.
    fn rows(&self) -> Result<(), Broken> {
        let last_footer = self.log.items.iter().rposition(|item| matches!(item, chat::Item::Footer { .. }));
        let mut ids: Vec<&str> = Vec::new();
        for (at, item) in self.log.items.iter().enumerate() {
            let chat::Item::Tool(tool) = item else { continue };
            if ids.contains(&tool.id.as_str()) {
                // A call that is told again in a later turn is a row of that turn (`echo_of_earlier_call_text`): only the rows of one turn are one call.
                if self.same_turn(&tool.id) {
                    return Err(broken(Hold::RowTwice, format!("two rows of the call {:?} ({:?})", tool.id, tool.title)));
                }
            }
            ids.push(tool.id.as_str());
            if tool.state == chat::ToolState::Running
                && tool.agent.is_none()
                && tool.parent.is_none()
                && !self.log.going_on.contains(&tool.id)
                && last_footer.is_some_and(|footer| at < footer)
            {
                return Err(broken(Hold::RowWorking, format!("the row of the call {:?} ({:?}, {}) is at work in a turn that is over", tool.id, tool.title, tool.kind)));
            }
        }
        Ok(())
    }

    /// Whether the rows of the call `id` that stand before the last footer are all in one turn: no footer lies between them.
    fn same_turn(&self, id: &str) -> bool {
        let mut seen = false;
        for item in self.log.items.iter() {
            match item {
                chat::Item::Footer { .. } => seen = false,
                chat::Item::Tool(tool) if tool.id == id => {
                    if seen {
                        return true;
                    }
                    seen = true;
                }
                _ => {}
            }
        }
        false
    }

    /// What was told and sent is bounded by what came in: events, bytes and lines sent, counted and never timed.
    fn bounds(&self) -> Result<(), Broken> {
        let events = 12 * (self.lines + 1) + 2 * (self.bytes / MOST_PIECE.max(1)) + 500;
        if self.events > events {
            return Err(broken(Hold::Bounded, format!("{} events told for {} lines and {} bytes (at most {events})", self.events, self.lines, self.bytes)));
        }
        let weight = 8 * self.bytes + (1 << 20);
        if self.weight > weight {
            return Err(broken(Hold::Bounded, format!("{} bytes told for {} bytes that came in (at most {weight})", self.weight, self.bytes)));
        }
        let sent = self.lines + 50;
        if self.talk.sent.len() > sent {
            return Err(broken(Hold::Bounded, format!("{} lines sent to the agent for {} lines that came in (at most {sent})", self.talk.sent.len(), self.lines)));
        }
        Ok(())
    }
}

/// A wire, damaged or not, played and ended: what is broken of the holds, or what was told.
pub(super) fn run(wire: &Wire, items: &[Item], how: End) -> Result<(), Broken> {
    let mut replay = Replay::new(wire);
    replay.play(items);
    replay.finish(how)
}
