//! Stand-ins for what a conversation is run against: a clock, a microphone, a voice, a Thread, and the turns of the three agents as their adapters tell
//! them to the Thread. Nothing here opens a device, starts an agent or waits for time.

use super::super::*;
use crate::chat::{AskKind, Event, HELPER_TEXT, How as Ended, Step as PlanStep, StepStatus};
use crate::speech::{Access, Heard};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// A clock that only moves when it is told to: every time in a test is an offset from its start.
pub struct Clock {
    t0: Instant,
}

impl Clock {
    pub fn new() -> Clock {
        Clock { t0: Instant::now() }
    }

    pub fn at(&self, ms: u64) -> Instant {
        self.t0 + Duration::from_millis(ms)
    }
}

pub fn binding(agent: Agent) -> Binding {
    Binding { thread: 7, host: String::new(), agent, account: "work".into(), generation: 1 }
}

/// A Thread that takes a message now.
pub fn open_look(agent: Agent) -> Look {
    Look { binding: Some(binding(agent)), facts: Facts::open() }
}

pub fn look_with(agent: Agent, facts: Facts) -> Look {
    Look { binding: Some(binding(agent)), facts }
}

/// Tests of continuation across long recognizer gaps use a configurable two-second
/// cancellation window. Live endpoint tests use the current defaults directly.
pub fn long_grace_config() -> Config {
    let timing = Timing {
        end_of_speech: Duration::from_millis(1200),
        grace: Duration::from_millis(2000),
        ..Timing::default()
    };
    Config { timing, ..hands_free_config() }
}

pub fn hands_free_config() -> Config {
    Config { hands_free: true, ..Config::default() }
}

pub fn down() -> Input {
    Input::KeyDown { repeat: false, composing: false }
}

pub fn words(capture: CaptureId, words: &str) -> Input {
    Input::Heard { capture, heard: Heard::Words(words.into()) }
}

pub fn said(capture: CaptureId, words: &str) -> Input {
    Input::Heard { capture, heard: Heard::Said(words.into()) }
}

/// A reading of the microphone's loudness, which the tap hands on about fifteen times a second.
pub fn level(capture: CaptureId, level: f32) -> Input {
    Input::Heard { capture, heard: Heard::Level(level) }
}

/// The order of a conversation, run against a clock of its own.
pub struct Bench {
    pub m: Machine,
    pub clock: Clock,
    pub log: Vec<Effect>,
}

impl Bench {
    pub fn new(config: Config) -> Bench {
        Bench::with(Agent::Claude, config)
    }

    pub fn with(agent: Agent, config: Config) -> Bench {
        let clock = Clock::new();
        let mut m = Machine::new(Call::next(), binding(agent), config, clock.at(0));
        m.step(Input::Look(open_look(agent)), clock.at(0));
        Bench { m, clock, log: Vec::new() }
    }

    /// Gives the conversation an input `ms` after the start, and returns what it asked for.
    pub fn at(&mut self, ms: u64, input: Input) -> Vec<Effect> {
        let effects = self.m.step(input, self.clock.at(ms));
        self.log.extend(effects.iter().cloned());
        effects
    }

    /// The capture that is open.
    pub fn id(&self) -> CaptureId {
        self.m.open_capture().expect("a capture is open")
    }

    pub fn phase(&self) -> Phase {
        self.m.phase()
    }

    pub fn snap(&self, ms: u64) -> Snapshot {
        self.m.snapshot(self.clock.at(ms))
    }

    /// Everything that was handed to the Thread so far.
    pub fn submitted(&self) -> Vec<(TurnId, String)> {
        self.log
            .iter()
            .filter_map(|effect| match effect {
                Effect::Submit { turn, text } => Some((*turn, text.clone())),
                _ => None,
            })
            .collect()
    }

    /// Talks with the key, from `from` to `to`, and gets as far as the words being handed over. Returns the turn.
    pub fn talk(&mut self, from: u64, to: u64, final_words: &str) -> TurnId {
        self.at(from, down());
        let id = self.id();
        self.at(from + 200, words(id, final_words));
        self.at(to, Input::KeyUp);
        let fx = self.at(to + 100, said(id, final_words));
        match &fx[..] {
            [Effect::Submit { turn, .. }] => *turn,
            other => panic!("the words were not handed over: {other:?}"),
        }
    }
}

/// What the stand-in microphone was asked, and what it will say at the next look.
pub struct MicState {
    pub access: Access,
    pub fail_open: Option<String>,
    pub opened: Vec<CaptureId>,
    pub stopped: Vec<CaptureId>,
    pub cancelled: Vec<CaptureId>,
    pub asked: u32,
    pub events: Vec<MicEvent>,
    /// The language that each capture in `opened` was opened for.
    pub languages: Vec<String>,
    live: Vec<CaptureId>,
}

impl MicState {
    fn new() -> MicState {
        MicState {
            access: Access::Ready,
            fail_open: None,
            opened: Vec::new(),
            stopped: Vec::new(),
            cancelled: Vec::new(),
            asked: 0,
            events: Vec::new(),
            languages: Vec::new(),
            live: Vec::new(),
        }
    }

    /// The last capture that was opened.
    pub fn last(&self) -> CaptureId {
        *self.opened.last().expect("the microphone was opened")
    }
}

pub struct FakeMic(pub Rc<RefCell<MicState>>);

impl Microphone for FakeMic {
    fn access(&self) -> Access {
        self.0.borrow().access.clone()
    }

    fn ask(&mut self) {
        self.0.borrow_mut().asked += 1;
    }

    fn open(&mut self, id: CaptureId, language: &str, _on_device: bool) -> Result<(), String> {
        let mut state = self.0.borrow_mut();
        if let Some(why) = state.fail_open.clone() {
            return Err(why);
        }
        state.opened.push(id);
        state.languages.push(language.to_string());
        state.live.push(id);
        Ok(())
    }

    fn stop(&mut self, id: CaptureId) {
        self.0.borrow_mut().stopped.push(id);
    }

    fn cancel(&mut self, id: CaptureId) {
        let mut state = self.0.borrow_mut();
        state.cancelled.push(id);
        state.live.retain(|live| *live != id);
    }

    fn poll(&mut self) -> Vec<MicEvent> {
        std::mem::take(&mut self.0.borrow_mut().events)
    }

    fn busy(&self) -> bool {
        !self.0.borrow().live.is_empty()
    }
}

#[derive(Default)]
pub struct VoiceState {
    pub refuse: Option<NoVoice>,
    /// What was said, with the language that was asked for.
    pub said: Vec<(SpeechId, String, String)>,
    /// For each thing said: whether the voice that is chosen was to say it whatever its language (`Prefs::anywhere`, as the process held it when it was asked to speak).
    pub anywhere: Vec<bool>,
    pub stopped: Vec<SpeechId>,
    pub ended: Vec<(SpeechId, Spoke)>,
    /// What began to sound, with the moment that the system said so, not yet asked for.
    pub began: Vec<(SpeechId, Instant)>,
    /// How many times the voice was told that a conversation begins.
    pub prepared: u32,
    /// Whether the voice can be heard right now, as the speaker of a PC without echo cancellation can: a test says so, and the conversation then keeps the microphone shut.
    pub audible: bool,
    live: Option<SpeechId>,
}

impl VoiceState {
    pub fn last(&self) -> SpeechId {
        self.said.last().expect("something was said").0
    }
}

pub struct FakeVoice(pub Rc<RefCell<VoiceState>>);

impl Speaker for FakeVoice {
    fn prepare(&mut self) {
        self.0.borrow_mut().prepared += 1;
    }

    fn speak(&mut self, id: SpeechId, text: &str, language: &str) -> Result<(), NoVoice> {
        let mut state = self.0.borrow_mut();
        if let Some(why) = state.refuse.clone() {
            return Err(why);
        }
        state.said.push((id, text.to_string(), language.to_string()));
        state.anywhere.push(super::super::speak::preferences().anywhere);
        state.live = Some(id);
        Ok(())
    }

    fn stop(&mut self, id: SpeechId) {
        let mut state = self.0.borrow_mut();
        state.stopped.push(id);
        if state.live == Some(id) {
            state.live = None;
        }
    }

    fn poll(&mut self) -> Vec<(SpeechId, Spoke)> {
        std::mem::take(&mut self.0.borrow_mut().ended)
    }

    fn began(&mut self) -> Vec<(SpeechId, Instant)> {
        std::mem::take(&mut self.0.borrow_mut().began)
    }

    fn busy(&self) -> bool {
        self.0.borrow().live.is_some()
    }

    fn audible(&self) -> bool {
        self.0.borrow().audible
    }
}

/// The devices of a conversation as stand-ins, and the handles that say what they were asked: for a test of the window around a conversation, which begins it itself.
pub fn devices() -> (Turns, Rc<RefCell<MicState>>, Rc<RefCell<VoiceState>>) {
    let mic = Rc::new(RefCell::new(MicState::new()));
    let voice = Rc::new(RefCell::new(VoiceState::default()));
    let turns = Turns::new(Box::new(FakeMic(mic.clone())), Box::new(FakeVoice(voice.clone())));
    (turns, mic, voice)
}

/// A conversation with stand-in devices, and a person at the window who does what the test says.
pub struct Rig {
    pub turns: Turns,
    pub mic: Rc<RefCell<MicState>>,
    pub voice: Rc<RefCell<VoiceState>>,
    pub clock: Clock,
    pub agent: Agent,
    pub facts: Facts,
}

impl Rig {
    pub fn new(agent: Agent, config: Config) -> Rig {
        let mic = Rc::new(RefCell::new(MicState::new()));
        let voice = Rc::new(RefCell::new(VoiceState::default()));
        let mut turns = Turns::new(Box::new(FakeMic(mic.clone())), Box::new(FakeVoice(voice.clone())));
        let clock = Clock::new();
        turns.start(binding(agent), config, open_look(agent), clock.at(0)).expect("the conversation begins");
        Rig { turns, mic, voice, clock, agent, facts: Facts::open() }
    }

    pub fn at(&self, ms: u64) -> Instant {
        self.clock.at(ms)
    }

    pub fn look(&self) -> Look {
        look_with(self.agent, self.facts.clone())
    }

    /// The recognizer of the capture that is open says something, and the window looks.
    pub fn hear(&mut self, ms: u64, heard: Heard) -> Option<Submission> {
        let id = self.mic.borrow().last();
        self.mic.borrow_mut().events.push(MicEvent::Heard(id, heard));
        self.turns.tick(self.at(ms))
    }

    /// The Thread takes the words and shows them as a turn; the agent goes on to tell what its adapter tells.
    pub fn deliver(&mut self, ms: u64, submission: &Submission, events: &[Event]) {
        self.turns.submitted(submission.turn, Submitted::Accepted, self.at(ms));
        for event in events {
            self.turns.thread_event(7, event, self.at(ms));
        }
    }

    /// The voice reports that it is done with what it was saying.
    pub fn voice_done(&mut self, ms: u64, how: Spoke) {
        let id = self.voice.borrow().last();
        self.voice.borrow_mut().ended.push((id, how));
        self.turns.tick(self.at(ms));
    }

    pub fn snap(&self, ms: u64) -> Snapshot {
        self.turns.snapshot(self.at(ms)).expect("a conversation is going")
    }
}

// The turns of the three agents, as each adapter tells them to the Thread. The order of the events is each adapter's: what differs between them is what a
// reply is made of, and what comes around it.

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn said_event(text: &str, fresh: bool) -> Event {
    Event::Said { text: text.into(), fresh }
}

fn thought(text: &str) -> Event {
    Event::Thought { text: text.into() }
}

pub fn tool(id: &str) -> [Event; 2] {
    [
        Event::ToolBegan { id: id.into(), title: format!("Run {id}"), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: id.into(), title: format!("Run {id}"), ok: true, details: Vec::new(), stopped: false },
    ]
}

pub fn done(how: Ended) -> Event {
    Event::Done { how, words: "done".into(), secs: 3 }
}

pub fn ask(id: u64) -> Event {
    Event::Ask { id, what: AskKind::Permission, title: "Run cargo test".into(), details: Vec::new(), offers: vec!["Allow".into(), "Deny".into()], shape: Default::default() }
}

pub fn answered(id: u64) -> Event {
    Event::Answered { id, label: Some("Allow".into()), ok: true }
}

/// What an adapter or the engine tells beside the words of the agent and is no step of the agent: the plan as it stands, a row of a helper in the card of its call, and the call that updates the
/// agent's own to-do list (the Thread draws no row for it). The engine tells a plan that it held back while the turn was at work only at the end of the turn, after the agent's last words.
pub fn beside_the_words() -> Vec<(&'static str, Vec<Event>)> {
    let plan = Event::Plan { steps: vec![PlanStep { what: "Run the tests".into(), status: StepStatus::Done }] };
    let helper = Event::ToolBegan { id: "h1".into(), title: "reviewer".into(), kind: HELPER_TEXT.into(), parent: Some("card".into()), agent: None, args: None };
    let to_dos = [
        Event::ToolBegan { id: "t1".into(), title: "Update todos: 2 items".into(), kind: "other".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "t1".into(), title: "Update todos".into(), ok: true, details: Vec::new(), stopped: false },
    ];
    vec![("a plan", vec![plan]), ("a row of a helper", vec![helper]), ("an update of the to-do list", to_dos.to_vec())]
}

/// `turn`, as an adapter tells it, with `rows` told after the agent's last words and before the end of the turn.
pub fn with_rows_before_the_end(mut turn: Vec<Event>, rows: &[Event]) -> Vec<Event> {
    let end = turn.pop().expect("a turn ends");
    turn.extend(rows.iter().cloned());
    turn.push(end);
    turn
}

/// Claude Code: its messages carry ids, so each new message is `fresh`; it thinks before it calls a tool and says what it is about to do.
pub fn claude_turn(asked: &str, reply: &str) -> Vec<Event> {
    let mut events = vec![user(asked), Event::Started, thought("The person wants the tests run.")];
    events.push(said_event("I will look at the project first. ", true));
    events.extend(tool("ls"));
    events.push(said_event("The tests need a build. ", true));
    events.extend(tool("cargo"));
    events.push(thought("They passed."));
    let (first, rest) = reply.split_once(' ').unwrap_or((reply, ""));
    events.push(said_event(&format!("{first} "), true));
    if !rest.is_empty() {
        events.push(said_event(rest, false));
    }
    events.push(done(Ended::Fine));
    events
}

/// Codex: it says what it is doing between its calls, and tells the finding of a review twice, as the message and again as the end of the turn.
pub fn codex_turn(asked: &str, reply: &str) -> Vec<Event> {
    let mut events = vec![user(asked), Event::Started];
    events.push(said_event("Checking the diff.", true));
    events.extend(tool("git"));
    events.push(said_event(reply, true));
    events.push(said_event(reply, true));
    events.push(done(Ended::Fine));
    events
}

/// omp: its words come in pieces that are not told apart as messages (no `fresh`), a notice that it waits to ask the provider again goes into the turn, and
/// what it says of its tools is worded as a thought.
pub fn omp_turn(asked: &str, reply: &str) -> Vec<Event> {
    let mut events = vec![user(asked), Event::Started, thought("[omp] 3 tools mounted")];
    events.push(said_event("Looking at it.", false));
    events.extend(tool("grep"));
    events.push(Event::Retrying { attempt: 1, of: 3, left: Some(2) });
    events.push(said_event("Looking at it again.", false));
    events.extend(tool("edit"));
    let mid = reply.char_indices().map(|(at, _)| at).find(|at| *at >= reply.len() / 2).unwrap_or(reply.len());
    events.push(said_event(&reply[..mid], false));
    events.push(said_event(&reply[mid..], false));
    events.push(done(Ended::Fine));
    events
}

pub fn turn_of(agent: Agent, asked: &str, reply: &str) -> Vec<Event> {
    match agent {
        Agent::Claude => claude_turn(asked, reply),
        Agent::Codex => codex_turn(asked, reply),
        Agent::Omp => omp_turn(asked, reply),
    }
}

pub const AGENTS: [Agent; 3] = [Agent::Omp, Agent::Codex, Agent::Claude];
