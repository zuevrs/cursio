//! The third pass of the audit `night_wire_hostile_agent` (2026-11-15), the first item: what the engine does with the ANSWERS to the requests
//! that the window itself makes later, `session/set_config_option` (a choice and a switch), `session/set_mode`, `session/set_model`,
//! `session/load`, `session/resume` and `session/fork`. The second pass drove every message an agent starts with each part of it of the wrong
//! kind; the recorded handshakes hold only `initialize`, `session/new`, `session/list`, `session/prompt` and `session/cancel`, so no answer to
//! these was ever confused. Here each valid answer (and each refusal) is the corpus, each part of it in turn is taken out or put right by something
//! of another kind (`testkit::confuse`), and it arrives at the three places a change of a setting can be at.
//!
//! What every cell holds to: no panic and no message worth more than a few seconds; the Thread is not ended by an answer to a change of a setting
//! (an answer to the request that begins the session may end it, but in words and once); what the window is told of the settings is what the
//! agent said, or, where it said nothing in the way of a list, what the person chose (an answer that took it) or what it was (a refusal), with no
//! setting lost; the change that was asked is forgotten when it is answered; a message that the person sends next goes.

use super::hostile::ends_turn;
use super::*;
use crate::acp::cli::event_of;
use crate::testkit::confuse::{confusions, judged};
use crate::testkit::matrix::Matrix;

/// A folder of its own for each Thread, as the second pass has it: what waits for a session is kept under a key that has its folder in it.
pub(super) fn own_folder() -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    std::path::PathBuf::from(format!("/work/hostile-third-{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)))
}

pub(super) fn need(holds: bool, words: impl FnOnce() -> String) -> Result<(), String> {
    if holds { Ok(()) } else { Err(words()) }
}

/// What a window keeps of what it is told, and how many ends of a turn it was told.
#[derive(Default)]
pub(super) struct Window {
    pub(super) log: chat::ChatLog,
    pub(super) ends: usize,
}

impl Window {
    pub(super) fn take(&mut self, talk: &mut Talk) {
        for event in talk.heard() {
            self.ends += usize::from(matches!(event, chat::Event::Done { .. }));
            self.log.apply(event);
        }
    }

    /// The notes that say a change did not go, of the words that the engine writes for it.
    pub(super) fn refusals(&self) -> usize {
        self.log.items.iter().filter(|item| matches!(item, chat::Item::Note { text, bad: true } if text.contains(" did not change to "))).count()
    }

    pub(super) fn setting(&self, id: &str) -> Option<&str> {
        self.log.settings.iter().find(|setting| setting.id == id).map(|setting| setting.current.as_str())
    }
}

pub(super) fn ok(call: u64, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": call, "result": result})
}

pub(super) fn refused(call: u64, why: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32602, "message": why, "data": {"details": "that is not offered", "retry": false}}})
}

/// The options of `omps_options` as an agent says them after the model and the switch were changed.
pub(super) fn options_with(model: &str, verbose: bool) -> Value {
    let mut options = omps_options()["configOptions"].clone();
    options[1]["currentValue"] = json!(model);
    options[2]["currentValue"] = json!(verbose);
    options
}

/// What an agent that has the older way says of its session: the modes and the models, and no options.
pub(super) fn older_session() -> Value {
    json!({
        "modes": {"availableModes": [{"id": "default", "name": "Default"}, {"id": "code", "name": "Code"}], "currentModeId": "default"},
        "models": {"availableModels": [{"modelId": "m1", "name": "Model One"}, {"modelId": "m2", "name": "Model Two"}], "currentModelId": "m1"},
    })
}

// ---- the answer to a change of a setting

/// What the person changes, and by which request the Thread asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A choice among values, by `session/set_config_option`.
    Choice,
    /// A switch, by the same request with the type and a boolean.
    Switch,
    /// The older way: `session/set_mode`.
    Mode,
    /// The older way: `session/set_model`.
    Model,
}

impl Kind {
    /// The setting, what it is, and what it is changed to.
    fn change(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Kind::Choice | Kind::Model => ("model", "m1", "m2"),
            Kind::Switch => ("verbose", "true", "false"),
            Kind::Mode => ("mode", "default", "code"),
        }
    }

    fn session(self) -> Value {
        match self {
            Kind::Choice | Kind::Switch => omps_options(),
            Kind::Mode | Kind::Model => older_session(),
        }
    }

    fn method(self) -> &'static str {
        match self {
            Kind::Choice | Kind::Switch => "session/set_config_option",
            Kind::Mode => "session/set_mode",
            Kind::Model => "session/set_model",
        }
    }

    /// How many settings the window has.
    fn count(self) -> usize {
        match self {
            Kind::Choice | Kind::Switch => 3,
            Kind::Mode | Kind::Model => 2,
        }
    }
}

/// Where the Thread is when the answer comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// Nothing is at work.
    AtRest,
    /// The first turn is at work.
    AtWork,
    /// The answer did not come in `CHANGE_WITHIN`: the change was taken back, and the answer is late.
    Late,
}

/// A Thread whose person changed a setting, and the id of the request that waits for its answer.
fn change_asked(kind: Kind, place: Place) -> (Talk, Window, u64) {
    let prompt = (place == Place::AtWork).then(|| "go".to_string());
    let mut talk = Talk::new(Options { prompt, cwd: own_folder(), ..chatty() });
    talk.up_saying(kind.session());
    let mut window = Window::default();
    window.take(&mut talk);
    let (id, before, value) = kind.change();
    assert_eq!(window.setting(id), Some(before), "{kind:?}: the setting is what the agent said");
    talk.says(chat::Input::Set { id: id.into(), value: value.into() });
    assert_eq!(talk.sent.last().unwrap()["method"], kind.method(), "{kind:?}");
    let call = last_id(&talk);
    window.take(&mut talk);
    assert_eq!(window.setting(id), Some(value), "{kind:?}: the chip shows what was chosen until the agent says");
    if place == Place::Late {
        talk.later(Duration::from_secs(31));
        talk.ev(Ev::Tick);
        window.take(&mut talk);
        assert_eq!(window.refusals(), 1, "{kind:?}: the change was taken back");
        assert_eq!(window.setting(id), Some(before), "{kind:?}: and the chip is what it was");
    }
    (talk, window, call)
}

/// Whether the message that the person sends goes to the agent, after what has gone before.
pub(super) fn next_goes(talk: &mut Talk, window: &mut Window) -> Result<(), String> {
    let sent = talk.sent.len();
    talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
    window.take(talk);
    let went = talk.sent[sent..].iter().any(|line| line["method"] == "session/prompt" && line["params"]["prompt"][0]["text"] == "next");
    need(went, || format!("a new message did not go: sent {:?}", talk.sent[sent..].iter().map(|line| line.to_string()).collect::<Vec<_>>()))
}

/// The answer arrives in `place`; the Thread comes out of it as a Thread does.
fn after_answer(kind: Kind, place: Place, reply: &Value) -> Result<(), String> {
    let Ev::Agent(parsed) = event_of(reply.to_string(), false) else { return Ok(()) };
    let (mut talk, mut window, _) = change_asked(kind, place);
    let (id, before, value) = kind.change();
    let went_wrong = reply.get("error").is_some_and(|error| !error.is_null());
    let listed = reply.get("result").and_then(|result| result.get("configOptions")).is_some_and(Value::is_array);
    let refusals = window.refusals();
    talk.ev(Ev::Agent(parsed));
    window.take(&mut talk);
    need(talk.exit.is_none(), || format!("the Thread ended with {:?}", talk.exit))?;
    need(talk.engine.changes.is_empty(), || format!("the change is still kept after its answer: {} kept", talk.engine.changes.len()))?;
    if !listed {
        // An answer that says nothing of the options in the way of a list says nothing that changes them: what is asked is what is, or, when the
        // agent refused (and it was not taken back before), what was.
        let have = window.log.settings.len();
        need(have == kind.count(), || format!("the window has {have} settings of {} after an answer that listed none", kind.count()))?;
        let want = if went_wrong { before } else { value };
        need(window.setting(id) == Some(want), || format!("the chip of {id} is {:?} where it is to be {want:?}", window.setting(id)))?;
    }
    // What the Thread said of the change: the note of a refusal once, none for an answer that took it, and for a late one the note of the take-back only.
    let said = window.refusals() - refusals;
    let to_say = usize::from(went_wrong && place != Place::Late);
    need(said == to_say, || format!("{said} notes that the change did not go where {to_say} are to be"))?;
    if place == Place::AtWork {
        talk.says(chat::Input::Cancel);
        ends_turn(&mut talk, 3);
        window.take(&mut talk);
        need(window.ends == 1, || format!("the window was told {} ends of the turn", window.ends))?;
        need(window.log.working.is_none(), || "the Thread still says it works after the turn ended".to_string())?;
    }
    next_goes(&mut talk, &mut window)?;
    need(talk.exit.is_none(), || format!("the Thread ended with {:?}", talk.exit))
}

/// What an agent answers to each change, valid.
fn answers(kind: Kind, call: u64) -> Vec<(&'static str, Value)> {
    let mut answers = Vec::new();
    match kind {
        Kind::Choice => answers.push(("the options as they are now", ok(call, json!({"configOptions": options_with("m2", true), "_meta": {"seen": 1}})))),
        Kind::Switch => answers.push(("the options as they are now", ok(call, json!({"configOptions": options_with("m1", false)})))),
        Kind::Mode | Kind::Model => {}
    }
    answers.push(("nothing said", ok(call, json!({}))));
    answers.push(("a note only", ok(call, json!({"_meta": {"took": "it", "n": [1, 2]}}))));
    answers.push(("a refusal", refused(call, "this is not offered")));
    answers
}

fn answer_cells(kind: Kind, place: Place) {
    // The request's id is the same in every Thread of a kind and a place.
    let (_, _, call) = change_asked(kind, place);
    let mut matrix = Matrix::new(&format!("answer to {} at {place:?}", kind.method()));
    for (label, message) in answers(kind, call) {
        let variants = confusions(label, &message, 60);
        let size = variants.iter().map(|(_, variant)| variant.to_string().len() as u64).max().unwrap_or(0);
        matrix.cell(&format!("{kind:?}, {label}, {} variants", variants.len()), size, || judged(&variants, |variant| after_answer(kind, place, variant)));
    }
    matrix.end();
}

#[test]
fn the_answers_to_a_change_of_a_setting_are_taken_whatever_part_of_them_is_of_another_kind() {
    // Every row is run: a row that is red is counted and the rows after it still run (each says its own cells above).
    let mut red = Vec::new();
    for kind in [Kind::Choice, Kind::Switch, Kind::Mode, Kind::Model] {
        for place in [Place::AtRest, Place::AtWork, Place::Late] {
            if std::panic::catch_unwind(|| answer_cells(kind, place)).is_err() {
                red.push(format!("{} at {place:?}", kind.method()));
            }
        }
    }
    assert!(red.is_empty(), "rows that are red: {red:?}");
}

// ---- the answer to the request that begins a session

/// The request of the window that the answer is to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Start {
    /// `session/load`, for a session that was asked for.
    Load,
    /// `session/resume`, where the agent has no load.
    Resume,
    /// `session/fork`, which makes the session.
    Fork,
    /// The `session/load` that goes to the session that a fork made.
    Forked,
}

/// A Thread that waits for the answer to the request that is the last thing that was sent: the Thread and the id.
fn start_asked(start: Start) -> (Talk, Window, u64) {
    let (options, capabilities) = match start {
        Start::Load => (Options { resume: Some("sess-9".into()), cwd: own_folder(), ..chatty() }, json!({"loadSession": true})),
        Start::Resume => (Options { resume: Some("sess-9".into()), cwd: own_folder(), ..chatty() }, json!({"sessionCapabilities": {"resume": {}}})),
        Start::Fork | Start::Forked => {
            (Options { fork: Some("sess-9".into()), cwd: own_folder(), ..chatty() }, json!({"loadSession": true, "sessionCapabilities": {"fork": {}}}))
        }
    };
    let mut talk = Talk::new(options);
    up_with(&mut talk, capabilities);
    let want = match start {
        Start::Load | Start::Forked => "session/load",
        Start::Resume => "session/resume",
        Start::Fork => "session/fork",
    };
    if start == Start::Forked {
        assert_eq!(talk.sent[1]["method"], "session/fork");
        let asked = last_id(&talk);
        talk.hears(ok(asked, json!({"sessionId": "sess-10", "configOptions": options_with("m1", true)})));
    }
    assert_eq!(talk.sent.last().unwrap()["method"], want, "{start:?}");
    let call = last_id(&talk);
    let mut window = Window::default();
    window.take(&mut talk);
    (talk, window, call)
}

/// The answer arrives; the Thread is up, or it ends in words once.
fn after_start_answer(start: Start, reply: &Value) -> Result<(), String> {
    let Ev::Agent(parsed) = event_of(reply.to_string(), false) else { return Ok(()) };
    let (mut talk, mut window, _) = start_asked(start);
    talk.ev(Ev::Agent(parsed));
    window.take(&mut talk);
    // A fork is made, and the session that it made is asked for next: the agent answers that as it would.
    for _ in 0..3 {
        let waits = talk.sent.last().is_some_and(|line| line.get("method").is_some() && line.get("id").is_some_and(|id| id.is_u64()));
        if talk.exit.is_some() || window.log.ready || !waits {
            break;
        }
        let asked = last_id(&talk);
        talk.hears(ok(asked, json!({})));
        window.take(&mut talk);
    }
    // A request that is refused ends the Thread in words, or keeps its error and a way to the agent's own screen (a load that failed: the window is told that it
    // is over, and why, while the program is held until the window lets it go): either way the window is told it is over, and there is a note that says why.
    if talk.exit.is_some() || window.log.over {
        need(window.log.over, || "the Thread ended and the window was not told that it is over".to_string())?;
        let said_why = window.log.items.iter().any(|item| matches!(item, chat::Item::Note { bad: true, .. }));
        return need(said_why, || "the Thread is over and said nothing in words".to_string());
    }
    need(window.log.ready, || format!("the Thread is not ended and not ready: sent {:?}", talk.sent_methods()))?;
    next_goes(&mut talk, &mut window)
}

fn start_answers(start: Start, call: u64) -> Vec<(&'static str, Value)> {
    let session = omp_session("anthropic/claude-sonnet-4-5", "auto", &["low", "high"], "plan");
    match start {
        Start::Load | Start::Resume | Start::Forked => vec![
            ("the session as the agent keeps it", ok(call, session)),
            ("only the options", ok(call, json!({"configOptions": options_with("m2", false)}))),
            ("the older words", ok(call, older_session())),
            ("nothing said", ok(call, json!({}))),
            ("a refusal", refused(call, "Session not found")),
        ],
        Start::Fork => vec![
            ("a fork with its options", ok(call, json!({"sessionId": "sess-10", "configOptions": options_with("m2", true), "_meta": {"from": "sess-9"}}))),
            ("a fork with the older words", ok(call, {
                let mut said = older_session();
                said["sessionId"] = json!("sess-10");
                said
            })),
            ("a fork with only its id", ok(call, json!({"sessionId": "sess-10"}))),
            ("a refusal", refused(call, "this agent cannot fork")),
        ],
    }
}

#[test]
fn the_answers_to_the_request_that_begins_a_session_are_the_end_in_words_or_a_thread_that_is_up() {
    // Every row is run: a row that is red is counted and the rows after it still run (each says its own cells above).
    let mut red = Vec::new();
    for start in [Start::Load, Start::Resume, Start::Fork, Start::Forked] {
        let (_, _, call) = start_asked(start);
        let mut matrix = Matrix::new(&format!("answer to {start:?}"));
        for (label, message) in start_answers(start, call) {
            let variants = confusions(label, &message, 60);
            let size = variants.iter().map(|(_, variant)| variant.to_string().len() as u64).max().unwrap_or(0);
            matrix.cell(&format!("{label}, {} variants", variants.len()), size, || judged(&variants, |variant| after_start_answer(start, variant)));
        }
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| matrix.end())).is_err() {
            red.push(format!("{start:?}"));
        }
    }
    assert!(red.is_empty(), "rows that are red: {red:?}");
}
