//! What `cursio acp` notes of its start for the clock of the window (`switch_timeline`, fix105 `w1`): each number lands on the stage that
//! took the time. The engine is the real one and says the real lines; the agent is a stand-in whose delays are set, and the time is
//! given by the test (the engine has no clock, and neither has the observer).

use super::*;
use crate::switch_timeline::{QUIET_AFTER, Stage};
use std::sync::{Arc, Mutex};

const BASE: u64 = 1_000_000;

pub(super) type Marks = Arc<Mutex<Vec<(Stage, u64)>>>;

fn watcher() -> (stages::Stages, Marks) {
    let marks: Marks = Arc::default();
    let sink = marks.clone();
    let stages = stages::Stages::new(BASE, Box::new(move |stage, at| sink.lock().unwrap().push((stage, at))));
    (stages, marks)
}

/// The milliseconds after the start at which `stage` was noted.
pub(super) fn at(marks: &Marks, stage: Stage) -> Option<u64> {
    marks.lock().unwrap().iter().find(|(noted, _)| *noted == stage).map(|(_, at)| at - BASE)
}

/// A conversation that is watched the way `cli::run` watches it: what the engine says, what the agent says and what the engine tells the window go
/// past the observer.
pub(super) struct Watched {
    pub(super) talk: Talk,
    pub(super) stages: stages::Stages,
    pub(super) marks: Marks,
    told: usize,
    /// How many of the events that the engine told the window have gone past the observer (fix209: `cli::run` shows it those too).
    window_told: usize,
}

impl Watched {
    pub(super) fn new(options: Options) -> Watched {
        let (stages, marks) = watcher();
        Watched { talk: Talk::new(options), stages, marks, told: 0, window_told: 0 }
    }

    /// The lines the engine said since the last look, and what it told the window, go past the observer, at the time of the conversation.
    fn engine_said(&mut self) {
        let lines: Vec<String> = self.talk.sent[self.told..].iter().map(|value| value.to_string()).collect();
        self.told = self.talk.sent.len();
        for line in lines {
            self.stages.sent(&line, self.talk.now);
        }
        let events: Vec<chat::Event> = self.talk.chat[self.window_told..].to_vec();
        self.window_told = self.talk.chat.len();
        for event in &events {
            self.stages.told(event, self.talk.now);
        }
    }

    pub(super) fn start(&mut self) {
        self.talk.ev(Ev::Start);
        self.engine_said();
    }

    pub(super) fn agent_says(&mut self, value: Value) {
        let ev = Ev::Agent(parse(&value.to_string()).expect("a message"));
        self.talk.hears(value);
        self.stages.heard(&ev, self.talk.now);
        self.engine_said();
    }

    pub(super) fn after(&mut self, by: Duration) {
        self.talk.later(by);
    }

    pub(super) fn initialize_answer(capabilities: Value) -> Value {
        json!({"jsonrpc": "2.0", "id": 1, "result": {
            "protocolVersion": 1,
            "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
            "agentCapabilities": capabilities,
            "authMethods": [],
        }})
    }
}

pub(super) fn update(session: &str, n: usize) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": said(&format!("line {n}"))}})
}

#[test]
fn an_adapter_that_waits_two_seconds_before_initialize_puts_them_on_that_stage_and_on_no_other() {
    let mut run = Watched::new(chatty());
    run.stages.spawned(Duration::from_millis(40));
    run.start();
    run.after(Duration::from_millis(2_000));
    run.agent_says(Watched::initialize_answer(json!({})));
    run.agent_says(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));

    let (began, spawned) = (at(&run.marks, Stage::AcpStarted).unwrap(), at(&run.marks, Stage::AdapterSpawned).unwrap());
    let (initialized, asked) = (at(&run.marks, Stage::Initialized).unwrap(), at(&run.marks, Stage::LoadSent).unwrap());
    assert_eq!((began, spawned), (0, 40));
    assert!((2_000..2_200).contains(&(initialized - spawned)), "the two seconds are the adapter's: spawned at {spawned}, answered at {initialized}");
    assert!(asked - initialized < 100, "the request for the session goes out when initialize is answered: {initialized} then {asked}");
    assert_eq!(at(&run.marks, Stage::FirstUpdate), None, "a new session has no replay");
    assert_eq!(at(&run.marks, Stage::ReplayQuiet), None);
}

#[test]
fn the_time_before_the_spawn_is_split_in_what_cursio_does_and_the_spawn_and_each_is_noted_once() {
    let mut run = Watched::new(chatty());
    run.stages.adapter_ready(Duration::from_millis(3_900));
    run.stages.spawned(Duration::from_millis(4_100));
    // A second look, as a restart of the adapter in the same pane would make, adds no second mark: the first of each stands.
    run.stages.adapter_ready(Duration::from_millis(9_000));
    run.stages.spawned(Duration::from_millis(9_100));
    let (ready, spawned) = (at(&run.marks, Stage::AdapterReady).unwrap(), at(&run.marks, Stage::AdapterSpawned).unwrap());
    assert_eq!((ready, spawned), (3_900, 4_100), "what is before `ready` is the start's own, what is between is the spawn");
    assert_eq!(order(&run.marks), [Stage::AcpStarted, Stage::AdapterReady, Stage::AdapterSpawned]);
    assert!(Stage::PreviewShown < Stage::AdapterReady && Stage::AdapterReady < Stage::AdapterSpawned, "the stages are listed the way a start goes");
}

#[test]
fn a_session_that_is_gone_back_to_is_asked_with_load_and_the_replay_begins_at_its_first_update() {
    let mut run = Watched::new(Options { resume: Some("sess-9".into()), ..chatty() });
    run.stages.spawned(Duration::from_millis(40));
    run.start();
    run.agent_says(Watched::initialize_answer(json!({"loadSession": true})));
    assert_eq!(run.talk.sent_methods(), ["initialize", "session/load"], "the engine's own line is what the observer looks for");
    assert!(at(&run.marks, Stage::LoadSent).is_some());
    run.after(Duration::from_millis(700));
    run.agent_says(update("sess-9", 0));
    let first = at(&run.marks, Stage::FirstUpdate).unwrap();
    let asked = at(&run.marks, Stage::LoadSent).unwrap();
    assert!((700..800).contains(&(first - asked)), "the adapter's 700 ms of reading the session file are before the first update: {asked} then {first}");
}

#[test]
fn a_replay_of_five_thousand_updates_is_quiet_at_its_last_update_not_when_the_quiet_was_found() {
    let (mut stages, marks) = watcher();
    stages.sent(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#, Duration::from_millis(5));
    stages.heard(&Ev::Agent(parse(r#"{"jsonrpc":"2.0","id":1,"result":{}}"#).unwrap()), Duration::from_millis(900));
    stages.sent(r#"{"jsonrpc":"2.0","id":2,"method":"session/load","params":{"sessionId":"s"}}"#, Duration::from_millis(901));
    // 5,000 updates, one every 0.4 ms of the stand-in's time, from 1,000 ms on: the last at 2,999.6 ms.
    let first = Duration::from_millis(1_000);
    for n in 0..5_000_u64 {
        let notice = parse(r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s","update":{}}}"#).unwrap();
        stages.heard(&Ev::Agent(notice), first + Duration::from_micros(n * 400));
    }
    let last = first + Duration::from_micros(4_999 * 400);
    stages.heard(&Ev::Tick, last + Duration::from_millis(120));
    assert_eq!(at(&marks, Stage::ReplayQuiet), None, "120 ms of quiet is not yet the {QUIET_AFTER:?} that says the replay is over");
    stages.heard(&Ev::Tick, last + Duration::from_millis(240));
    stages.heard(&Ev::Tick, last + Duration::from_millis(360));
    assert_eq!(at(&marks, Stage::FirstUpdate), Some(1_000));
    assert_eq!(at(&marks, Stage::ReplayQuiet), Some(last.as_millis() as u64), "stamped at the last update; the replay took {} ms", last.as_millis() - 1_000);
    let quiet_marks = marks.lock().unwrap().iter().filter(|(stage, _)| *stage == Stage::ReplayQuiet).count();
    assert_eq!(quiet_marks, 1, "it is said once");
    // What comes after is a turn of this window and is no replay.
    let live = parse(r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s","update":{}}}"#).unwrap();
    stages.heard(&Ev::Agent(live), last + Duration::from_secs(30));
    assert_eq!(at(&marks, Stage::FirstUpdate), Some(1_000));
}

#[test]
fn the_agents_answer_to_the_load_ends_the_replay_at_once() {
    let (mut stages, marks) = watcher();
    stages.sent(r#"{"jsonrpc":"2.0","id":7,"method":"session/load","params":{}}"#, Duration::from_millis(10));
    let notice = || parse(r#"{"jsonrpc":"2.0","method":"session/update","params":{}}"#).unwrap();
    stages.heard(&Ev::Agent(notice()), Duration::from_millis(100));
    stages.heard(&Ev::Agent(notice()), Duration::from_millis(130));
    stages.heard(&Ev::Agent(parse(r#"{"jsonrpc":"2.0","id":7,"result":{}}"#).unwrap()), Duration::from_millis(150));
    assert_eq!(at(&marks, Stage::ReplayQuiet), Some(130), "no wait for a quiet that the agent has already said");
}

#[test]
fn a_load_that_told_nothing_has_no_first_update_and_no_quiet() {
    let (mut stages, marks) = watcher();
    stages.sent(r#"{"jsonrpc":"2.0","id":7,"method":"session/load","params":{}}"#, Duration::from_millis(10));
    stages.heard(&Ev::Agent(parse(r#"{"jsonrpc":"2.0","id":7,"result":{}}"#).unwrap()), Duration::from_millis(50));
    stages.heard(&Ev::Tick, Duration::from_millis(600));
    assert_eq!(at(&marks, Stage::FirstUpdate), None);
    assert_eq!(at(&marks, Stage::ReplayQuiet), None);
    assert_eq!(at(&marks, Stage::LoadSent), Some(10));
}

/// Every stage that was noted, in the order it was noted.
fn order(marks: &Marks) -> Vec<Stage> {
    marks.lock().unwrap().iter().map(|(stage, _)| *stage).collect()
}

// ---- hello, ready and the composer, for every Thread (fix209, item 4) -------------------------------------------------------------

#[test]
fn a_thread_notes_that_it_said_hello_and_that_its_agent_is_ready_and_the_composer_with_the_ready() {
    // The stand-in agent answers initialize after a second and the session after three, as an omp does under load.
    let mut run = Watched::new(chatty());
    run.stages.spawned(Duration::from_millis(40));
    run.start();
    let hello = at(&run.marks, Stage::Hello).expect("the Thread said hello at its start");
    assert!(hello < 100, "hello is the engine's first word, not the agent's: {hello}");
    assert_eq!((at(&run.marks, Stage::Ready), at(&run.marks, Stage::ComposerReady)), (None, None), "the agent has said nothing yet");

    run.after(Duration::from_millis(1_000));
    run.agent_says(Watched::initialize_answer(json!({})));
    assert_eq!(at(&run.marks, Stage::Ready), None, "an agent that answered initialize is not ready: it has no session");
    run.after(Duration::from_millis(1_900));
    run.agent_says(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));

    let (initialized, ready, composer) = (at(&run.marks, Stage::Initialized).unwrap(), at(&run.marks, Stage::Ready).unwrap(), at(&run.marks, Stage::ComposerReady).unwrap());
    assert!((1_000..1_200).contains(&initialized), "the second of the agent's wait is before initialize: {initialized}");
    assert!((2_900..3_200).contains(&ready), "the agent's three seconds end with the session, which is when the Thread is ready: {ready}");
    assert_eq!(ready, composer, "the engine takes a prompt the moment the Thread says it is ready");
    assert_eq!(
        order(&run.marks),
        [Stage::AcpStarted, Stage::AdapterSpawned, Stage::Hello, Stage::Initialized, Stage::LoadSent, Stage::Ready, Stage::ComposerReady],
        "a start that no window watches ends at the composer, with no stage left out"
    );
}

#[test]
fn a_thread_that_says_hello_again_when_it_wakes_or_begins_a_new_session_adds_no_second_mark() {
    let (mut stages, marks) = watcher();
    let hello = |ready| chat::Event::Hello { who: "Omp".into(), cwd: "/work".into(), ready, session: None };
    stages.told(&hello(false), Duration::from_millis(100));
    stages.told(&hello(true), Duration::from_millis(3_000));
    // It slept, and wakes: not ready, then ready once more.
    stages.told(&hello(false), Duration::from_secs(600));
    stages.told(&hello(true), Duration::from_secs(603));
    assert_eq!(order(&marks), [Stage::AcpStarted, Stage::Hello, Stage::Ready, Stage::ComposerReady]);
    assert_eq!((at(&marks, Stage::Hello), at(&marks, Stage::Ready), at(&marks, Stage::ComposerReady)), (Some(100), Some(3_000), Some(3_000)));
}

#[test]
fn what_the_engine_tells_the_window_besides_hello_is_no_stage() {
    let (mut stages, marks) = watcher();
    stages.told(&chat::Event::Reset, Duration::from_millis(10));
    stages.told(&chat::Event::Said { text: "hi".into(), fresh: true }, Duration::from_millis(20));
    stages.told(&chat::Event::Over, Duration::from_millis(30));
    assert_eq!(order(&marks), [Stage::AcpStarted], "only the two kinds of hello are stages: the start of the program is all that was noted");
}

#[test]
fn the_first_message_the_first_prompt_and_the_first_row_of_the_answer_are_noted_once_and_only_after_the_agent_is_ready() {
    let (mut stages, marks) = watcher();
    stages.sent(r#"{"id":1,"jsonrpc":"2.0","method":"initialize","params":{}}"#, Duration::from_millis(5));
    stages.sent(r#"{"id":2,"jsonrpc":"2.0","method":"session/new","params":{}}"#, Duration::from_millis(6));
    // A session that is gone back to tells its old messages and answers before the agent is ready: they are no news.
    stages.told(&chat::Event::User { text: "old".into(), queued: false, files: Vec::new() }, Duration::from_millis(10));
    stages.told(&chat::Event::Said { text: "old".into(), fresh: true }, Duration::from_millis(11));
    stages.told(&chat::Event::Hello { who: "Claude".into(), cwd: "/work".into(), ready: true, session: None }, Duration::from_millis(900));
    assert_eq!((at(&marks, Stage::UserSaid), at(&marks, Stage::FirstReply)), (None, None));
    stages.told(&chat::Event::User { text: "hi".into(), queued: false, files: Vec::new() }, Duration::from_millis(3_000));
    stages.told(&chat::Event::Said { text: "early".into(), fresh: true }, Duration::from_millis(3_001));
    assert_eq!(at(&marks, Stage::FirstReply), None, "words that come before the prompt was said are not its answer");
    stages.sent(r#"{"id":3,"jsonrpc":"2.0","method":"session/prompt","params":{"sessionId":"s"}}"#, Duration::from_millis(3_400));
    stages.told(&chat::Event::Said { text: "hello".into(), fresh: true }, Duration::from_millis(4_700));
    stages.told(&chat::Event::Said { text: "more".into(), fresh: false }, Duration::from_millis(4_800));
    stages.sent(r#"{"id":4,"jsonrpc":"2.0","method":"session/prompt","params":{"sessionId":"s"}}"#, Duration::from_millis(9_000));
    let (said, prompted, replied) = (at(&marks, Stage::UserSaid), at(&marks, Stage::PromptSent), at(&marks, Stage::FirstReply));
    assert_eq!((said, prompted, replied), (Some(3_000), Some(3_400), Some(4_700)), "the first of each, and no later one");
}
