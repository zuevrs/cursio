//! The twelve ways that an agent fails, held against what the Thread tells of each: one table for each agent (`twelve_failures/<agent>.rs`), one row for each failure, and the matrix
//! of them printed (`cargo test twelve_failures -- --nocapture`, one line `TWELVE agent | n failure | verdict | where the frame is from | what the Thread says` for each cell).
//!
//! The failures: 1 not signed in at the start; 2 the sign-in runs out in the middle of a turn; 3 the plan or the quota is spent; 4 a rate limit; 5 the model that was chosen is gone;
//! 6 the network is down or the provider answers 5xx; 7 the context is too long; 8 a tool call fails and the agent goes on; 9 the process ends with a code in the middle of a turn;
//! 10 the agent says what is no JSON or breaks the protocol; 11 the agent is older or newer than its card knows; 12 the working folder is gone.
//!
//! No agent runs: a stand-in sends what each agent sends, and each cell says where its frame comes from (the frames that a real program sent, `real_signed_out/*.json`; the shape
//! in the files of what providers say, `chat_states/error_shapes/`, in the two places that agents put their words; the code of the card) or that the agent cannot fail so
//! (`n/a`, and why). What a cell must hold, for every agent alike:
//!  - the line says the cause in plain words, in English and in Russian (the Russian line is another line, in Russian, and so is the button where there is one);
//!  - the one thing to do is a button where there is one (Sign in, Try again, Switch model, New Thread with summary, Resume Thread, Open Agents), and the same one in both languages;
//!  - no line is a code, a stack or a body of JSON on its own;
//!  - a turn that is dead does not look alive: no work, no wait for a try that will not come, one footer that says how it ended, the pane's dot in its state of an error;
//!  - what the person typed is kept: the row of their message stands, and the way to say it again is there (or the words went back to the field).
//!
//! A failure that may pass (the network, a busy service) is sent again by itself in the three tries that the engine makes, and ends as a failure when they are spent; the other causes are
//! never sent again, for the same request is the same answer and each try is one more request on the person's account.

use super::dialect_helpers::{ends_turn, say, state_of, thread_of};
use super::*;
use crate::chat::{ChatLog, Item, ToolState};
use crate::i18n::Lang;
use crate::testkit::small::log_of;
use crate::thread_states::ended::{DeadEnd, DeadEndButton, Ended, Why, dead_end_buttons, ended_details_in, ended_from_log, stopped_line};
use crate::thread_states::errors_form::say as phrase;
use crate::thread_states::{Action, Plain, plain_error_for, reason_line, words};
use crate::vendors::VendorId;
use crate::wire::AgentState;
use std::time::Duration;

mod claude;
mod codex;
mod cursor;
mod devin;
mod gemini;
mod grok;

/// What the person says, and the one time that the agent is sent it.
const MESSAGE: &str = "fix the build";

/// The twelve failures, in the order of the task: a cell says its number.
const FAILURES: [&str; 12] = [
    "not signed in at the start",
    "the sign-in runs out in the middle of a turn",
    "the plan or the quota is spent",
    "a rate limit",
    "the model that was chosen is gone",
    "the network is down, or the provider answers 5xx",
    "the context is too long",
    "a tool call fails and the agent goes on",
    "the process ends with a code in the middle of a turn",
    "the agent says what is no JSON, or breaks the protocol",
    "the agent is older or newer than its card knows",
    "the working folder is gone",
];

/// The files of what providers say, one for each provider (`chat_states/error_shapes/`).
const SHAPES: [(&str, &str); 14] = [
    ("anthropic", include_str!("../../chat_states/error_shapes/anthropic.tsv")),
    ("openai", include_str!("../../chat_states/error_shapes/openai.tsv")),
    ("google", include_str!("../../chat_states/error_shapes/google.tsv")),
    ("xai", include_str!("../../chat_states/error_shapes/xai.tsv")),
    ("zai", include_str!("../../chat_states/error_shapes/zai.tsv")),
    ("moonshot", include_str!("../../chat_states/error_shapes/moonshot.tsv")),
    ("openrouter", include_str!("../../chat_states/error_shapes/openrouter.tsv")),
    ("local_router", include_str!("../../chat_states/error_shapes/local_router.tsv")),
    ("deepseek", include_str!("../../chat_states/error_shapes/deepseek.tsv")),
    ("codex", include_str!("../../chat_states/error_shapes/codex.tsv")),
    ("cursor", include_str!("../../chat_states/error_shapes/cursor.tsv")),
    ("engine", include_str!("../../chat_states/error_shapes/engine.tsv")),
    ("socket", include_str!("../../chat_states/error_shapes/socket.tsv")),
    ("opencode", include_str!("../../chat_states/error_shapes/opencode.tsv")),
];

/// The providers whose models an agent that takes the models of several of them may have (Cursor Agent and Devin), as `bad_day_wires` reads them.
pub(super) const ANY: &[&str] = &["anthropic", "openai", "google", "xai", "zai", "moonshot", "openrouter", "local_router", "deepseek"];

// ---- what an agent sends, and what the Thread must tell of it

/// What the Thread tells of a failed turn, as what a person reads first: a line that says the cause. Read from the line (`gist_of`), so that a cause is the same cause in both languages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Gist {
    /// The agent wants signing in.
    SignedOut,
    /// The account is at the end of what its plan allows.
    PlanLimit,
    /// Too many requests: it lifts by itself.
    RateLimit,
    /// A limit that the words do not tell the kind of: either of the two lines of a limit.
    Limit,
    /// The model that was asked for is not to be had.
    NoModel,
    /// What the account signs in with lists no model that it may use.
    NoAllowedModel,
    /// What was asked is longer than the model takes.
    TooLong,
    /// The connection to the service dropped.
    Lost,
    /// The service is busy.
    Busy,
    /// The service did not answer in time.
    TimedOut,
    /// The name of the service has no address: the network is down.
    NoAddress,
    /// The agent said it in words that no row of the table knows: the line is its own, or says that the agent stopped with an error.
    OwnWords,
}

impl Gist {
    /// Whether the failure may pass by itself, so that the engine sends the turn again before it gives it up.
    fn may_pass(self) -> bool {
        matches!(self, Gist::Lost | Gist::Busy | Gist::TimedOut | Gist::NoAddress)
    }

    /// Whether `read` is this.
    fn is(self, read: Gist) -> bool {
        self == read || (self == Gist::Limit && matches!(read, Gist::PlanLimit | Gist::RateLimit))
    }
}

/// Which cause a line of plain words says, in the language that is spoken now.
fn gist_of(plain: &Plain) -> Gist {
    let line = plain.line.as_str();
    for (stock, gist) in [
        (tr!(words::NOT_SIGNED_IN), Gist::SignedOut),
        (tr!(words::MODEL_NOT_AVAILABLE), Gist::NoModel),
        (tr!(phrase::TOO_LONG), Gist::TooLong),
        (tr!(words::CONNECTION_LOST), Gist::Lost),
        (tr!(words::SERVICE_BUSY), Gist::Busy),
        (tr!(phrase::TIMED_OUT), Gist::TimedOut),
        (tr!(phrase::NO_ADDRESS), Gist::NoAddress),
    ] {
        if line == stock {
            return gist;
        }
    }
    for (head, gist) in [
        (tr!(words::PLAN_LIMIT), Gist::PlanLimit),
        (tr!(words::RATE_LIMIT), Gist::RateLimit),
        (tr!(phrase::NO_ALLOWED_MODEL), Gist::NoAllowedModel),
    ] {
        if line.starts_with(head) {
            return gist;
        }
    }
    Gist::OwnWords
}

/// One thing that an agent sends when a turn fails.
#[derive(Clone, Debug)]
pub(super) enum Sent {
    /// An error, as the answer to the request of the turn.
    Error(Value),
    /// A sentence that the agent says as its own answer, and then it ends the turn well (Cursor Agent, Codex: `failure_in_answer`).
    Answer(String),
}

impl Sent {
    fn describe(&self) -> String {
        match self {
            Sent::Error(error) => format!("error {error}"),
            Sent::Answer(said) => format!("answer {said:?}"),
        }
    }
}

/// What the file of `topic` says for `cause`, one string for each row (`<NL>` is a line break).
pub(super) fn rows_of(topic: &str, cause: &str) -> Vec<String> {
    let file = SHAPES.iter().find(|(name, _)| *name == topic).unwrap_or_else(|| panic!("no file of shapes for {topic}")).1;
    file.lines()
        .map(|line| line.trim_end_matches('\r'))
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('\t'))
        .filter(|(name, _)| *name == cause)
        .map(|(_, said)| said.replace("<NL>", "\n"))
        .collect()
}

/// The rows of `cause` in the file of what `topic` says, each sent in the places that agents put their words (`Failure::said` reads them all): the message of the error itself, and, under the
/// protocol's own `Internal error`, `data` as the words, `data.details` and `data.message`.
pub(super) fn shapes(topic: &str, cause: &str) -> Vec<Sent> {
    let rows = rows_of(topic, cause);
    assert!(!rows.is_empty(), "the file of {topic} has no row of {cause}");
    rows.into_iter()
        .flat_map(|said| {
            [
                Sent::Error(json!({"code": -32603, "message": said})),
                Sent::Error(json!({"code": -32603, "message": "Internal error", "data": said})),
                Sent::Error(json!({"code": -32603, "message": "Internal error", "data": {"details": said}})),
                Sent::Error(json!({"code": -32603, "message": "Internal error", "data": {"message": said}})),
            ]
        })
        .collect()
}

/// The sentence of the engine for a model that a start asked for and `who` does not list, as a failed turn carries it.
pub(super) fn unoffered(who: &str) -> Vec<Sent> {
    with_data(&format!("model `gpt-99-nonexistent` is not offered by {who} (offered: model-a, model-b)"), json!({}))
}

/// The rows of `cause` of every provider that a multi-model agent may have its model from (`ANY`), as `shapes` sends them.
pub(super) fn any(cause: &str) -> Vec<Sent> {
    ANY.iter().filter(|topic| !rows_of(topic, cause).is_empty()).flat_map(|topic| shapes(topic, cause)).collect()
}

/// The rows of `cause` in the file of `topic`, each as the message of an error that carries `data` too (what the card of the agent reads its cause off).
pub(super) fn shapes_with(topic: &str, cause: &str, data: Value) -> Vec<Sent> {
    let rows = rows_of(topic, cause);
    assert!(!rows.is_empty(), "the file of {topic} has no row of {cause}");
    rows.into_iter().map(|said| Sent::Error(json!({"code": -32603, "message": said, "data": data}))).collect()
}

/// An error that carries what the card of the agent reads its cause off (`failure_cause`): the message, and `data`.
pub(super) fn with_data(message: &str, data: Value) -> Vec<Sent> {
    vec![Sent::Error(json!({"code": -32603, "message": message, "data": data}))]
}

/// A sentence that the agent says as its answer.
pub(super) fn answered(said: &str) -> Vec<Sent> {
    vec![Sent::Answer(said.to_string())]
}

/// One cell of a table: which failure, where its frame comes from, and the day.
pub(super) struct Cell {
    pub(super) n: usize,
    pub(super) from: &'static str,
    pub(super) day: Day,
}

/// A failed turn that a cell holds: what the agent sends of it, the cause that the Thread must tell, and the one thing to do about it.
pub(super) struct Turn {
    sent: Vec<Sent>,
    gist: Gist,
    way: Option<Action>,
}

pub(super) fn turn(sent: Vec<Sent>, gist: Gist, way: Option<Action>) -> Turn {
    Turn { sent, gist, way }
}

/// The frames of several rows as one list.
pub(super) fn all(parts: Vec<Vec<Sent>>) -> Vec<Sent> {
    parts.into_iter().flatten().collect()
}

/// What happens to the Thread on that day.
pub(super) enum Day {
    /// The agent cannot fail so, and why.
    Cannot(&'static str),
    /// Turns that fail, each with each of its frames, and are told as the cause that the turn names, with its one thing to do.
    Turns(Vec<Turn>),
    /// A program that wants signing in at the start, as the card's dialect says it (`initialize` that lists these ways, `session/new` refused with `Authentication required`): the card
    /// that asks to sign in. For an agent that has no recording of its own.
    WantsSignIn(&'static [(&'static str, &'static str)]),
    /// A real program refused with what each recording holds (`real_signed_out/*.json`): the card that asks to sign in, or a first message that fails as a sign-in.
    Recorded(&'static [&'static str]),
    /// Several days, each judged, and what each of them came to put together.
    Many(Vec<Day>),
    /// The program ends in the middle of a turn, with each of the codes of `ENDS`.
    Exits,
    /// The program speaks a version of the protocol that is not Cursio's, or none.
    Version,
    /// A call of a tool fails, and the agent goes on to end its turn well.
    Tool,
    /// The agent says what is no JSON, asks for a method that no client has, answers what nobody asked, and leaves out what the protocol asks for.
    Wire,
    /// The folder of the Thread is removed under it.
    Folder,
}

// ---- the Thread, and the day

/// A Thread that was told what happened, in order.
struct Run {
    talk: Talk,
    all: Vec<chat::Event>,
}

impl Run {
    /// A Thread of `vendor` that is up and has been told `MESSAGE`, with the switch that sends a failed turn again by itself ON: a failure that the engine reads as one that may pass is then
    /// sent a second time, which a cell that is wrongly read shows as.
    fn at_work(vendor: VendorId) -> Run {
        let mut talk = Talk::new(thread_of(vendor));
        talk.engine.tries_again_by(|| true, None);
        talk.up();
        let mut run = Run { talk, all: Vec::new() };
        run.take();
        say(&mut run.talk, MESSAGE);
        run.take();
        run
    }

    /// What the window was told since it was last asked.
    fn take(&mut self) -> Vec<chat::Event> {
        let told = self.talk.heard();
        self.all.extend(told.iter().cloned());
        told
    }

    /// Three minutes go by in steps of five seconds: every wait of the tries (8, 16 and 32 seconds) lies inside them.
    fn wait_out(&mut self) {
        for _ in 0..36 {
            self.talk.later(Duration::from_secs(5));
            self.talk.ev(Ev::Tick);
        }
    }

    /// The agent fails the request that is at work, as `sent` says.
    fn fail_once(&mut self, sent: &Sent) {
        match sent {
            Sent::Error(error) => {
                let id = last_prompt(&self.talk);
                self.talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": error}));
            }
            Sent::Answer(said) => {
                self.talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": said}}));
                ends_turn(&mut self.talk, "end_turn");
            }
        }
    }

    /// The agent fails the turn as `sent` says, and what the window was told until the tries are over: a service that keeps failing fails each of the
    /// tries that the engine makes the same way, so a failure that may pass runs through all of them and ends as a failure.
    fn fails(&mut self, sent: &Sent) -> Vec<chat::Event> {
        self.fail_once(sent);
        let mut answered = prompts_sent(&self.talk).len();
        for _ in 0..36 {
            self.talk.later(Duration::from_secs(5));
            self.talk.ev(Ev::Tick);
            let asked = prompts_sent(&self.talk).len();
            if asked > answered {
                answered = asked;
                self.fail_once(sent);
            }
        }
        self.take()
    }

    fn log(&self) -> ChatLog {
        log_of(self.all.clone())
    }
}

/// What a cell came to: what the Thread says (for the matrix), and what was wrong with it.
#[derive(Default)]
struct Came {
    said: Vec<String>,
    wrong: Vec<String>,
}

impl Came {
    fn says(&mut self, said: String) {
        if !said.is_empty() && !self.said.contains(&said) {
            self.said.push(said);
        }
    }

    /// What another judging came to is part of this one.
    fn put(&mut self, other: Came) {
        for said in other.said {
            self.says(said);
        }
        self.wrong.extend(other.wrong);
    }

    fn not(&mut self, name: &str, wrong: String) {
        self.wrong.push(if name.is_empty() { wrong } else { format!("{name}: {wrong}") });
    }
}

/// Whether a line is a code, a stack or a body of JSON, which no person can use as the words of a failure.
fn looks_raw(line: &str) -> bool {
    let line = line.trim();
    line.is_empty()
        || line.starts_with(['{', '[', '<', '"'])
        || line.starts_with("Error")
        || line.starts_with("API Error")
        || line.starts_with("ConnectError")
        || line.contains("\"code\"")
        || line.contains("-3260")
        || line.contains("-3200")
        || line.contains("panicked at")
        || line.contains("stack backtrace")
        || line.contains("Traceback")
        || line.contains("\n    at ")
}

/// Whether a line has a letter of the Russian alphabet.
fn is_russian(line: &str) -> bool {
    line.chars().any(|ch| matches!(ch, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё'))
}

/// What the window tells of the words of a failed turn in one language: the line (read as a cause), and the label of the button.
struct Reading {
    plain: Plain,
    gist: Gist,
    button: Option<String>,
}

fn told_in(lang: Lang, said: &str) -> Reading {
    let _speaking = crate::i18n::forced::speak(lang);
    let plain = plain_error_for(said, None, None, crate::limits::now());
    let gist = gist_of(&plain);
    let button = plain.action.as_ref().map(|action| action.label().into_owned());
    Reading { plain, gist, button }
}

/// What must hold in both languages of the words of a line, whatever the cause: the Russian line is Russian, and is not the English one, and neither is a raw word.
fn both_languages(name: &str, en: &str, ru: &str, own_words: bool, came: &mut Came) {
    if looks_raw(en) {
        came.not(name, format!("the line is a raw word: {en:?}"));
    }
    if looks_raw(ru) {
        came.not(name, format!("the Russian line is a raw word: {ru:?}"));
    }
    if !own_words && (en == ru || !is_russian(ru)) {
        came.not(name, format!("the line has no Russian words of its own: {en:?} and {ru:?}"));
    }
}

/// What must hold of a Thread whose turn failed and was given up on: the checks that are the same for every cause (the Thread is not alive, and what was typed is kept).
fn dead_turn(name: &str, run: &Run, told: &[chat::Event], gist: Gist, came: &mut Came) -> Option<(chat::How, String)> {
    let ends = dones(told);
    if ends.len() != 1 {
        came.not(name, format!("the turn had {} ends: {ends:?}", ends.len()));
        return None;
    }
    let end = ends[0].clone();
    let log = run.log();
    if log.working.is_some() {
        came.not(name, "the Thread still looks at work".to_string());
    }
    if log.retrying.is_some() {
        came.not(name, "the Thread still waits for a try".to_string());
    }
    if log.silent.is_some() {
        came.not(name, "the Thread still says that the agent is silent".to_string());
    }
    if state_of(&run.talk) != Some(AgentState::Error) {
        came.not(name, format!("the pane's dot is {:?}, not an error", state_of(&run.talk)));
    }
    if run.talk.exit.is_some() {
        came.not(name, "the Thread ended: what is mended cannot be tried at once".to_string());
    }
    let footers = log.items.iter().filter(|item| matches!(item, Item::Footer { how: chat::How::Failed, .. })).count();
    if footers != 1 {
        came.not(name, format!("{footers} footers say that the turn failed"));
    }
    if !log.items.iter().any(|item| matches!(item, Item::User { text, .. } if text == MESSAGE)) {
        came.not(name, "the words that the person typed are not in the Thread".to_string());
    }
    match log.retry() {
        Some(retry) if retry.text == MESSAGE => {}
        other => came.not(name, format!("there is no way to say the words again: {other:?}")),
    }
    let sends = prompts_sent(&run.talk);
    let retries = told.iter().filter(|event| matches!(event, chat::Event::Retrying { .. })).count();
    if gist.may_pass() {
        if sends.is_empty() || sends.len() > 4 || sends.iter().any(|sent| sent != MESSAGE) {
            came.not(name, format!("the message went {} times: {sends:?}", sends.len()));
        }
    } else if sends != [MESSAGE] || retries != 0 {
        came.not(name, format!("a failure that does not pass was sent again: {sends:?}, {retries} tries told"));
    }
    Some(end)
}

/// Turns that fail with each of their frames: what the Thread says, as the cause that the turn names, with its one thing to do, in both languages.
fn turn_cell(vendor: VendorId, turns: &[Turn]) -> Came {
    let mut came = Came::default();
    for Turn { sent, gist, way } in turns {
        for frame in sent {
            one_turn(vendor, frame, *gist, way, &mut came);
        }
    }
    came
}

fn one_turn(vendor: VendorId, frame: &Sent, gist: Gist, way: &Option<Action>, came: &mut Came) {
    let name = frame.describe();
    let mut run = Run::at_work(vendor);
    let told = run.fails(frame);
    let Some((how, said)) = dead_turn(&name, &run, &told, gist, came) else { return };
    if how != chat::How::Failed {
        came.not(&name, format!("the turn ended as {how:?}: {said:?}"));
    }
    let (en, ru) = (told_in(Lang::En, &said), told_in(Lang::Ru, &said));
    if !gist.is(en.gist) {
        came.not(&name, format!("told as {:?}, not as {gist:?}: {:?}, from the words {said:?}", en.gist, en.plain.line));
    }
    if !gist.is(ru.gist) {
        came.not(&name, format!("told in Russian as {:?}, not as {gist:?}: {:?}", ru.gist, ru.plain.line));
    }
    if en.plain.action != *way {
        came.not(&name, format!("the one thing to do is {:?}, not {way:?}", en.plain.action));
    }
    if ru.plain.action != *way {
        came.not(&name, format!("in Russian the one thing to do is {:?}, not {way:?}", ru.plain.action));
    }
    both_languages(&name, &en.plain.line, &ru.plain.line, gist == Gist::OwnWords, came);
    match (&en.button, &ru.button) {
        (Some(en_label), Some(ru_label)) if en_label == ru_label || !is_russian(ru_label) => {
            came.not(&name, format!("the button has no Russian words of its own: {en_label:?} and {ru_label:?}"));
        }
        (Some(_), None) | (None, Some(_)) => came.not(&name, "the button is in one language only".to_string()),
        _ => {}
    }
    let button = en.button.as_deref().map_or(String::new(), |label| format!("  [{label}]"));
    came.says(format!("{}{button}", en.plain.line));
}

// ---- a refusal that a real program sent

/// A recording: the frames in order, each with whether the program sent it (the others are what the probe asked).
struct Real {
    frames: Vec<(bool, Value)>,
}

impl Real {
    fn of(text: &str) -> Real {
        let file: Value = serde_json::from_str(text).expect("a recording");
        let frames = file["frames"].as_array().expect("its frames").iter().map(|line| (line["from"] == "agent", line["frame"].clone())).collect();
        Real { frames }
    }

    /// The method of the request that the probe numbered `id`.
    fn method_of(&self, id: &Value) -> Option<&str> {
        self.frames.iter().find(|(agent, frame)| !agent && frame["id"] == *id).and_then(|(_, frame)| frame["method"].as_str())
    }
}

/// A frame as the Thread hears it: an answer carries the number that this Thread's own request of that method had, which is not always the probe's.
fn hear(talk: &mut Talk, real: &Real, frame: &Value) {
    let mut frame = frame.clone();
    if frame.get("method").is_none()
        && let Some(method) = real.method_of(&frame["id"])
        && let Some(own) = talk.sent.iter().rev().find(|sent| sent["method"] == method).map(|sent| sent["id"].clone())
    {
        frame["id"] = own;
    }
    talk.hears(frame);
}

/// What a program that is signed out sent, in the order that it sent it: the Thread is told the person's words while it comes up (they wait for it, as they do in a window), and what
/// comes after the first message of the probe is heard once the Thread has sent its own.
fn recorded_cell(vendor: VendorId, recording: &str) -> Came {
    let real = Real::of(recording);
    starts_signed_out(vendor, |talk| {
        for (agent, frame) in &real.frames {
            if *agent {
                hear(talk, &real, frame);
            }
        }
    })
}

/// A program that lists `ways` to sign in and refuses `session/new` with `Authentication required`.
fn wants_cell(vendor: VendorId, ways: &[(&str, &str)]) -> Came {
    starts_signed_out(vendor, |talk| {
        let methods: Vec<Value> = ways.iter().map(|(id, name)| json!({"id": id, "name": name})).collect();
        let hello = last_id(talk);
        talk.hears(json!({"jsonrpc": "2.0", "id": hello, "result": {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": methods}}));
        let session = last_id(talk);
        talk.hears(wants_signing_in(session));
    })
}

/// A Thread that is started, is told the person's words, and hears what `play` says of a program that is signed out: the card that asks to sign in, or a first message that fails as a
/// sign-in, and the words that the person typed kept either way.
fn starts_signed_out(vendor: VendorId, play: impl FnOnce(&mut Talk)) -> Came {
    let mut came = Came::default();
    let mut run = Run { talk: Talk::new(thread_of(vendor)), all: Vec::new() };
    run.talk.engine.tries_again_by(|| true, None);
    run.talk.ev(Ev::Start);
    say(&mut run.talk, MESSAGE);
    play(&mut run.talk);
    run.wait_out();
    run.take();
    let log = run.log();
    // The ways to sign in are the offers of the card; its `Shape::ways` only says what each one does at the terminal, and is empty for every agent but four.
    let card = run.all.iter().rev().find_map(|event| match event {
        chat::Event::Ask { what: chat::AskKind::Question, title, offers, shape, .. } if shape.sign_in => Some((title.clone(), offers.clone())),
        _ => None,
    });
    let ends = dones(&run.all);
    match (card, ends.as_slice()) {
        (Some((title, ways)), []) => {
            if ways.is_empty() {
                came.not("", "the card that asks to sign in offers no way to".to_string());
            }
            if title.trim().is_empty() || looks_raw(&title) {
                came.not("", format!("the card has no plain title: {title:?}"));
            }
            came.says(format!("a card asks to sign in: {title}  [{}]", ways.join(" | ")));
        }
        (None, [(how, said)]) => {
            if *how != chat::How::Failed {
                came.not("", format!("the first message ended as {how:?}: {said:?}"));
            }
            let (en, ru) = (told_in(Lang::En, said), told_in(Lang::Ru, said));
            if !Gist::SignedOut.is(en.gist) || !Gist::SignedOut.is(ru.gist) || en.plain.action != Some(Action::SignIn) || ru.plain.action != Some(Action::SignIn) {
                came.not("", format!("the first message was told as {:?} with {:?}, from the words {said:?}", en.plain.line, en.plain.action));
            }
            both_languages("", &en.plain.line, &ru.plain.line, false, &mut came);
            // The first message is a turn like any other that failed: the Thread is dead, the words are kept, and a sign-in is not asked for again by the Thread.
            dead_turn("", &run, &run.all, Gist::SignedOut, &mut came);
            came.says(format!("{}  [{}]", en.plain.line, en.button.unwrap_or_default()));
        }
        (card, ends) => came.not("", format!("neither a card that asks to sign in nor one failed first message: card {}, ends {ends:?}", card.is_some())),
    }
    if !log.items.iter().any(|item| matches!(item, Item::User { text, .. } if text == MESSAGE)) {
        came.not("", "the words that the person typed are not in the Thread".to_string());
    }
    came
}

// ---- the program ends in the middle of a turn

/// The ways that a program ends in the middle of a turn: its code (none where it left none), what it printed last, and whether the code is one that a signal leaves (130, 137, 143, 139):
/// the band must then say a cause of its own besides the agent's name and the number, for a program that was killed is not one that `stopped`.
const ENDS: [(Option<i32>, &str, bool); 6] = [
    (Some(1), "boom: the model gave a bad answer", false),
    (Some(130), "", true),
    (Some(137), "", true),
    (Some(143), "", true),
    (Some(139), "", true),
    (None, "", false),
];

fn exit_cell(vendor: VendorId) -> Came {
    let mut came = Came::default();
    let who = vendor.spec().display_name;
    // The line of each code with its number taken out, in both languages: what the line says besides the number.
    let mut bands: Vec<(i32, bool, [String; 2])> = Vec::new();
    for (code, printed, signal) in ENDS {
        let name = format!("exit {code:?}");
        let mut run = Run::at_work(vendor);
        if !printed.is_empty() {
            run.talk.ev(Ev::Log(printed.to_string()));
        }
        run.talk.ev(Ev::Gone(code));
        run.take();
        let log = run.log();
        if !log.over || log.working.is_some() {
            came.not(&name, format!("the Thread of a program that is gone looks alive: over {}, at work {}", log.over, log.working.is_some()));
        }
        let cut = log.items.iter().filter(|item| matches!(item, Item::Footer { how: chat::How::Stopped | chat::How::Failed, .. })).count();
        if cut != 1 {
            came.not(&name, format!("{cut} footers say that the turn was cut"));
        }
        if !log.items.iter().any(|item| matches!(item, Item::User { text, .. } if text == MESSAGE)) {
            came.not(&name, "the words that the person typed are not in the Thread".to_string());
        }
        if state_of(&run.talk) != Some(AgentState::Error) {
            came.not(&name, format!("the pane's dot is {:?}, not an error", state_of(&run.talk)));
        }
        let ended = ended_from_log(&log, None);
        if ended != (Ended { code, why: Why::Stopped }) {
            came.not(&name, format!("the log says it ended as {ended:?}"));
        }
        let details = ended_details_in(&log);
        if !printed.is_empty() && !details.iter().any(|line| line == printed) {
            came.not(&name, format!("what it printed is not behind Details: {details:?}"));
        }
        let lines = [Lang::En, Lang::Ru].map(|lang| {
            let _speaking = crate::i18n::forced::speak(lang);
            stopped_line(who, &ended, &details)
        });
        let [en, ru] = &lines;
        if !en.contains(who) || !ru.contains(who) {
            came.not(&name, format!("the band does not say whose program it is: {en:?}, {ru:?}"));
        }
        both_languages(&name, en, ru, false, &mut came);
        if let Some(code) = code {
            if !en.contains(&code.to_string()) || !ru.contains(&code.to_string()) {
                came.not(&name, format!("the band does not say the code: {en:?}, {ru:?}"));
            }
            bands.push((code, signal, lines.clone().map(|line| line.replace(&code.to_string(), "N"))));
        }
        let ways = dead_end_buttons(DeadEnd::Stopped, who, "", false, false, false, true);
        if !ways.contains(&DeadEndButton::ResumeThread) {
            came.not(&name, format!("there is no way to go on: {ways:?}"));
        }
        came.says(format!("{}  [{} then Close tab]", en, ways.iter().map(|way| format!("{way:?}")).take(2).collect::<Vec<_>>().join(" + ")));
    }
    // A code that a signal leaves says its own cause: its line is neither the line of an ordinary code nor the line of another signal, once the number is taken out of each.
    for language in 0..2 {
        let mut seen: Vec<&String> = bands.iter().filter(|(_, signal, _)| !signal).map(|(_, _, lines)| &lines[language]).collect();
        for (code, _, lines) in bands.iter().filter(|(_, signal, _)| *signal) {
            if seen.contains(&&lines[language]) {
                let which = ["English", "Russian"][language];
                came.not(&format!("exit {code}"), format!("the band says no more of it in {which} than of a code that is no signal's, or than of another signal: {:?}", lines[language]));
            }
            seen.push(&lines[language]);
        }
    }
    came
}

// ---- the program is not the one that the card knows

fn version_cell(vendor: VendorId) -> Came {
    let mut came = Came::default();
    let who = vendor.spec().display_name;
    for (said, newer) in [(Some(2), true), (Some(0), false), (None, false)] {
        let name = format!("protocol version {said:?}");
        let mut talk = Talk::new(thread_of(vendor));
        talk.ev(Ev::Start);
        say(&mut talk, MESSAGE);
        let mut result = json!({"agentInfo": {"name": "fake", "title": "Fake Agent", "version": "9.9"}, "agentCapabilities": {}, "authMethods": []});
        if let Some(version) = said {
            result["protocolVersion"] = json!(version);
        }
        talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": result}));
        let told = talk.heard();
        let log = log_of(told.clone());
        if talk.exit.is_none() && !log.over {
            came.not(&name, "the Thread goes on with a program that it cannot talk to".to_string());
        }
        let note = told.iter().rev().find_map(|event| match event {
            chat::Event::Note { text, bad: true } => Some(text.clone()),
            _ => None,
        });
        let Some(note) = note else {
            came.not(&name, format!("the Thread says nothing of it: {told:?}"));
            continue;
        };
        let lines = [Lang::En, Lang::Ru].map(|lang| {
            let _speaking = crate::i18n::forced::speak(lang);
            reason_line(who, &note)
        });
        let [en, ru] = &lines;
        let want = if newer { "is newer than this Cursio knows" } else { "is too old for Cursio" };
        if !en.contains(who) || !en.ends_with(want) {
            came.not(&name, format!("the line is {en:?}, not one that says that {who} {want}"));
        }
        both_languages(&name, en, ru, false, &mut came);
        let ways = dead_end_buttons(DeadEnd::DidNotOpen, who, &note, false, false, false, true);
        if !ways.contains(&DeadEndButton::OpenAgents) {
            came.not(&name, format!("there is no way to the page that says what the program must be: {ways:?}"));
        }
        if !log.items.iter().any(|item| matches!(item, Item::User { text, .. } if text == MESSAGE)) {
            came.not(&name, "the words that the person typed are not in the Thread".to_string());
        }
        came.says(en.clone());
    }
    came
}

// ---- a tool call that fails

fn tool_cell(vendor: VendorId) -> Came {
    let mut came = Came::default();
    let mut run = Run::at_work(vendor);
    run.talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run the tests", "kind": "execute", "status": "pending"}));
    run.talk.update(json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "t1",
        "status": "failed",
        "content": [{"type": "content", "content": {"type": "text", "text": "command not found: cargo"}}],
    }));
    run.talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "That did not run, so I will look for another way."}}));
    let before = run.take();
    if dones(&before).iter().any(|(how, _)| *how == chat::How::Failed) || run.log().working.is_none() {
        came.not("", "a call that failed ended the turn, or took the Thread's work away".to_string());
    }
    ends_turn(&mut run.talk, "end_turn");
    let told = run.take();
    let log = run.log();
    match dones(&told).as_slice() {
        [(chat::How::Fine, _)] => {}
        ends => came.not("", format!("the turn did not end well once the agent went on: {ends:?}")),
    }
    let tool = log.items.iter().find_map(|item| match item {
        Item::Tool(tool) => Some(tool.clone()),
        _ => None,
    });
    match tool {
        Some(tool) if tool.state == ToolState::Failed => came.says(format!("the call stays as a failed row ({:?}); the turn ends well", tool.title)),
        other => came.not("", format!("the failed call is not a failed row: {other:?}")),
    }
    if log.working.is_some() || log.retry().is_some() || run.talk.exit.is_some() {
        came.not("", "the Thread of a turn that ended well is not at rest".to_string());
    }
    if state_of(&run.talk) != Some(AgentState::Done) {
        came.not("", format!("the pane's dot is {:?}, not done", state_of(&run.talk)));
    }
    came
}

// ---- an agent that breaks the protocol

fn wire_cell(vendor: VendorId) -> Came {
    let mut came = Came::default();
    let breaks = ["a line that is no JSON", "a request for a method that no client has", "an answer to a request that nobody made", "a notice without what it carries"];
    for name in breaks {
        let mut run = Run::at_work(vendor);
        let before = run.talk.sent.len();
        match name {
            "a line that is no JSON" => run.talk.ev(Ev::Noise("{\"jsonrpc\": \"2.0\", \"id\": ".to_string())),
            "a request for a method that no client has" => run.talk.hears(json!({"jsonrpc": "2.0", "id": 977, "method": "vendor/unheard_of", "params": {}})),
            "an answer to a request that nobody made" => run.talk.hears(json!({"jsonrpc": "2.0", "id": 4242, "result": {"stopReason": "end_turn"}})),
            _ => {
                run.talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1"}}));
                run.talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": {}}}));
            }
        }
        let told = run.take();
        if !dones(&told).is_empty() || run.talk.exit.is_some() || run.log().working.is_none() {
            came.not(name, format!("the Thread was ended by it: {:?}, exit {:?}", dones(&told), run.talk.exit));
            continue;
        }
        if name.starts_with("a request") {
            let answered = run.talk.sent[before..].iter().any(|line| line["id"] == 977 && line["error"]["code"] == -32601);
            if !answered {
                came.not(name, "a request that no client does was not answered as one that is not done".to_string());
            }
        }
        ends_turn(&mut run.talk, "end_turn");
        let ended = run.take();
        match dones(&ended).as_slice() {
            [(chat::How::Fine, _)] => {}
            other => came.not(name, format!("the turn did not go on to end well: {other:?}")),
        }
        if prompts_sent(&run.talk) != [MESSAGE] {
            came.not(name, format!("the message went again: {:?}", prompts_sent(&run.talk)));
        }
    }
    // The end of a turn that says no reason is an end, and no failure.
    let mut run = Run::at_work(vendor);
    let id = last_prompt(&run.talk);
    run.talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {}}));
    let ended = run.take();
    match dones(&ended).as_slice() {
        [(how, _)] if *how != chat::How::Failed => {}
        other => came.not("the end of a turn without a reason", format!("it is not told as an end: {other:?}")),
    }
    if run.log().working.is_some() {
        came.not("the end of a turn without a reason", "the Thread still looks at work".to_string());
    }
    came.says("the Thread goes on through each of them; a request that is not done is answered so".to_string());
    came
}

// ---- the folder of the Thread is gone

fn folder_cell(vendor: VendorId) -> Came {
    let mut came = Came::default();
    let mut said = Vec::new();
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = crate::i18n::forced::speak(lang);
        let dir = crate::testkit::scratch::fresh("twelve-failures-folder");
        let mut talk = Talk::new(Options { cwd: dir.clone(), ..thread_of(vendor) });
        talk.up();
        talk.heard();
        std::fs::remove_dir_all(&dir).expect("the folder of the stand-in");
        say(&mut talk, MESSAGE);
        let told = talk.heard();
        if !prompts_sent(&talk).is_empty() {
            came.not(&format!("{lang:?}"), format!("an agent that has no folder to work in was sent the message: {:?}", talk.sent_methods()));
        }
        if !told.iter().any(|event| matches!(event, chat::Event::QueueDropped { texts, .. } if texts == &[MESSAGE.to_string()])) {
            came.not(&format!("{lang:?}"), format!("the words are not given back to the field: {told:?}"));
        }
        if told.iter().any(|event| matches!(event, chat::Event::User { .. } | chat::Event::Started)) {
            came.not(&format!("{lang:?}"), "the message is shown as sent".to_string());
        }
        match notes(&told).as_slice() {
            [(note, true)] => said.push(note.lines().next().unwrap_or_default().to_string()),
            other => came.not(&format!("{lang:?}"), format!("the Thread does not say once that its folder is gone: {other:?}")),
        }
    }
    if let [en, ru] = said.as_slice() {
        both_languages("", en, ru, false, &mut came);
        came.says(en.clone());
    }
    #[cfg(unix)]
    closed_folder(vendor, &mut came);
    came
}

/// A folder that is there and that this program may not read: it is said before the agent is asked for a session, once, in both languages, and the start goes on.
#[cfg(unix)]
fn closed_folder(vendor: VendorId, came: &mut Came) {
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = crate::testkit::scratch::Scratch::new("twelve-failures-closed");
    let folder = scratch.create().join("closed");
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o000)).expect("a mode");
    // A person that may look into it anyway (root) is no test of this.
    if std::fs::read_dir(&folder).is_ok() {
        let _ = std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755));
        return;
    }
    let mut said = Vec::new();
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = crate::i18n::forced::speak(lang);
        let mut talk = Talk::new(Options { cwd: folder.clone(), ..thread_of(vendor) });
        talk.ev(Ev::Start);
        let told = talk.heard();
        match notes(&told).as_slice() {
            [(note, true)] => said.push(note.clone()),
            other => came.not(&format!("a closed folder, {lang:?}"), format!("the Thread does not say once that it may not read its folder: {other:?}")),
        }
        if talk.exit.is_some() || talk.sent_methods() != ["initialize"] {
            came.not(&format!("a closed folder, {lang:?}"), format!("the start does not go on: exit {:?}, sent {:?}", talk.exit, talk.sent_methods()));
        }
    }
    if let [en, ru] = said.as_slice() {
        both_languages("a closed folder", en, ru, false, came);
        came.says(format!("a closed folder: {}", en.lines().next().unwrap_or_default()));
    }
    let _ = std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755));
}

// ---- the matrix

/// What the Thread comes to on `day`.
fn judge(vendor: VendorId, day: &Day) -> Came {
    match day {
        Day::Cannot(why) => Came { said: vec![format!("n/a: {why}")], wrong: Vec::new() },
        Day::Turns(turns) => turn_cell(vendor, turns),
        Day::WantsSignIn(ways) => wants_cell(vendor, ways),
        Day::Recorded(recordings) => {
            let mut came = Came::default();
            for recording in *recordings {
                came.put(recorded_cell(vendor, recording));
            }
            came
        }
        Day::Many(days) => {
            let mut came = Came::default();
            for day in days {
                came.put(judge(vendor, day));
            }
            came
        }
        Day::Exits => exit_cell(vendor),
        Day::Version => version_cell(vendor),
        Day::Tool => tool_cell(vendor),
        Day::Wire => wire_cell(vendor),
        Day::Folder => folder_cell(vendor),
    }
}

/// The table of an agent is run: each cell is judged, the matrix is printed, and every cell that is red is said at the end.
fn run_table(vendor: VendorId, cells: Vec<Cell>) {
    let who = vendor.spec().display_name;
    let mut red = Vec::new();
    let mut numbers = Vec::new();
    for cell in &cells {
        numbers.push(cell.n);
        let came = judge(vendor, &cell.day);
        let verdict = if came.wrong.is_empty() { "ok" } else { "RED" };
        let failure = FAILURES[cell.n - 1];
        eprintln!("TWELVE {who:<12} | {:>2} {failure:<52} | {verdict:<3} | {} | {}", cell.n, cell.from, came.said.join(" / "));
        for wrong in &came.wrong {
            eprintln!("TWELVE {who:<12} | {:>2}   wrong: {wrong}", cell.n);
        }
        if !came.wrong.is_empty() {
            red.push(format!("{who} {} ({failure}): {}", cell.n, came.wrong.join("; ")));
        }
    }
    numbers.sort_unstable();
    assert_eq!(numbers, (1..=12).collect::<Vec<_>>(), "{who}: the table has a cell for each of the twelve failures, once");
    assert!(red.is_empty(), "{who}: {} of the twelve failures are told wrong:\n{}", red.len(), red.join("\n"));
}

#[test]
fn the_twelve_failures_of_claude_code_are_told_in_plain_words_with_the_one_thing_to_do() {
    run_table(VendorId::Claude, claude::cells());
}

#[test]
fn the_twelve_failures_of_codex_are_told_in_plain_words_with_the_one_thing_to_do() {
    run_table(VendorId::Codex, codex::cells());
}

#[test]
fn the_twelve_failures_of_cursor_agent_are_told_in_plain_words_with_the_one_thing_to_do() {
    run_table(VendorId::Cursor, cursor::cells());
}

#[test]
fn the_twelve_failures_of_gemini_cli_are_told_in_plain_words_with_the_one_thing_to_do() {
    run_table(VendorId::Gemini, gemini::cells());
}

#[test]
fn the_twelve_failures_of_grok_are_told_in_plain_words_with_the_one_thing_to_do() {
    run_table(VendorId::Grok, grok::cells());
}

#[test]
fn the_twelve_failures_of_devin_are_told_in_plain_words_with_the_one_thing_to_do() {
    run_table(VendorId::Devin, devin::cells());
}
