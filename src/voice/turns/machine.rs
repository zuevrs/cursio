//! The order of a conversation, with no clock, no microphone, no speaker and no Thread of its own: every input comes with the time it happened,
//! and what it asks for is given back as effects for whoever drives it (`Turns`). Like `Dictation`, it can be run in a test as fast as the test likes.
//!
//! What it holds to, in every state:
//!
//! - Only the final, non-empty recognition of one talk is ever handed to the Thread, once. A partial result, the words that were had when the
//!   recognizer did not finish in time, an empty final and a second final of the same talk are dropped. A talk by the key is the whole of the time that the key is down, and when its recognizer
//!   ends under it the talk goes on over another: the finals of all of them, in order, are the one message (`held`). Hands-free does the same while a phrase waits to go: when its recognizer ends by
//!   itself, what the person says in the grace period is heard by another, and the whole is one message (`goes_on`).
//! - The end of a phrase is not taken while a person is speaking: the words of a recognizer come after the voice, so the levels of the microphone put the end off, for a time that is bounded
//!   (`goes_on`). A microphone that went is told and a hands-free call stands still; it is never begun again as the quiet that a recognizer gave up on is, and what was said in full is kept for the person and
//!   not sent, hands-free or by the key (`goes_on`, `held`).
//! - Nothing that a callback says counts unless it names what is open now. Captures, speeches and turns are numbered for the conversation
//!   (`ids`), so that what comes late, after a retry, a switch or the end, is let go of and counted (`ignored`).
//! - A live call stays bound to its Thread across focus changes. Playback watches require a supported route.
//! - A message that may or may not have gone is never sent again by itself.
//! - Live follow-ups steer the active turn. A host without steering must interrupt before sending.
//! - A message that the person puts together (`Input::Edit`) by typing, pasting and speaking is theirs to send: while it is under their hands nothing goes by itself, neither at the end of a
//!   pause, nor at the end of a talk, nor with the last words that come late (`editing`).

use super::barge::{Limit, Route, Sound};
use super::clean;
use super::echo;
use super::evidence::Evidence;
use super::ids::{Binding, CaptureId, Call, SpeechId, TurnId};
use super::message::Message;
use super::press::Press;
use super::reply::Seen;
use super::state::*;
use super::thread::{listen_verdict, offered, verdict, verdict_by};
use crate::speech::{Heard, Trouble};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
pub(super) use crate::codex_bridge::subscription::spoken_hang_up;
#[cfg(not(target_os = "macos"))]
#[path = "../../../core/src/codex_bridge/subscription/hang_up.rs"]
mod hang_up;
#[cfg(not(target_os = "macos"))]
pub(super) use hang_up::spoken_hang_up;

mod conversation;
pub(crate) use conversation::suggest_step;
#[cfg(test)]
mod reentry_tests;
mod cut_in;
use cut_in::Watch;
mod editing;
use editing::Edit;
mod goes_on;
use goes_on::{Sounding, is_mic_gone};
mod held;
use held::joined;
mod pressing;

fn filler(word: &str) -> bool {
    matches!(word, "uh" | "um" | "hmm" | "mhm" | "oh" | "ээ" | "эм" | "мм" | "хм" | "ага")
}

fn incomplete_clause(text: &str) -> bool {
    let line = text.trim_end();
    if line.ends_with([',', ':', '-', '–', '—']) { return true }
    let Some(last) = line.split_whitespace().next_back() else { return false };
    matches!(last.trim_end_matches(['.', '…']).to_lowercase().as_str(),
        "и" | "но" | "а" | "что" | "чтобы" | "если" | "когда" | "или" | "для" | "в" | "на" | "с" | "по"
        | "из" | "к" | "как" | "ну" | "эм" | "ээ" | "and" | "but" | "or" | "so" | "that" | "to" | "if"
        | "when" | "with" | "for" | "of" | "in" | "on" | "uh" | "um")
}

pub(super) fn quick_control(words: &str) -> bool {
    stop_word(words) || spoken_hang_up(words) || super::control::control(words).is_some()
}

fn filler_only(text: &str) -> bool {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).all(filler)
}

pub(super) fn stop_word(text: &str) -> bool {
    let lower = text.to_lowercase();
    let mut words = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !filler(w));
    let stop = |word| matches!(word, "stop" | "cancel" | "wait" | "стоп" | "отмена" | "хватит" | "подожди");
    words.next().is_some_and(stop) && words.all(stop)
}

/// What the conversation is told.
#[derive(Clone, Debug)]
pub enum Input {
    #[cfg(target_os = "macos")]
    RealtimeFailed(SpeechId),
    // The person.
    /// The key of the conversation went down. `repeat`: the system's repeat of a key that is held. `composing`: an input method has the key.
    KeyDown { repeat: bool, composing: bool },
    KeyUp,
    /// Hands-free: begin listening.
    Listen,
    /// Drop what is being said, kept or finalized. Hands-free stops listening. While a reply is said it stops the voice, and nothing else.
    Cancel,
    /// Stop the voice, and nothing else. The agent is not touched.
    Interrupt,
    Mute(bool),
    /// Switch hands-free on or off in the conversation (it needs the person's opt-in, `Config::hands_free`).
    HandsFree(bool),
    Pause,
    Resume,
    End,
    /// Hand the words that were kept to the Thread again, as a message of their own. Only the person asks for it.
    Resend,
    /// Let go of the words that were kept.
    Discard,

    // The devices.
    Heard { capture: CaptureId, heard: Heard },
    WatchLevels { capture: CaptureId, levels: Vec<f32> },
    /// The microphone could not be opened.
    OpenFailed { capture: CaptureId, why: String },
    /// The system is asking the person whether Cursio may listen; nothing was opened.
    AccessAsked { capture: CaptureId },
    /// The microphone went away while it was open.
    MicLost { capture: CaptureId, why: String },
    /// Another part of the app has the microphone (ordinary dictation).
    MicTaken(bool),
    /// What the system says of its leave to listen, when that changes.
    Access(Result<(), String>),
    Spoke { speech: SpeechId, how: Spoke },

    // The Thread.
    Look(Look),
    Sent { turn: TurnId, outcome: Submitted },
    Saw(Seen),
    ThreadClosed,

    // The world.
    /// The window is the one in front, in the app that is in front.
    Focus(bool),
    Sleep,
    Wake,
    Quit,
    Tick,

    /// What the system says of the sound path now: where the voice goes, what is done to the sound of the capture that is open, and whether the microphone can be watched. Only a
    /// conversation that was asked to let the person cut in by speaking takes any notice of it (`barge`).
    Sound(Sound),
    Interruption(CaptureId),
    // The person, again: where words that were kept for the agent at work may go.
    /// Hand the words that were kept to the Thread to wait behind the turn that is at work. Only the person asks for it, and only where it was offered.
    Queue,
    /// Hand the words that were kept to the Thread to go into the turn that is at work. Only the person asks for it, and only where it was offered.
    Steer,
    // The message that the person puts together.
    /// Put the message together by hand: what is being said, or was kept, becomes text that can be edited, and nothing goes until `Send`.
    Edit,
    /// What the field of the message holds now: the text, where the caret is in it (bytes), and whether an input method has letters marked in it.
    Edited { text: String, caret: usize, composing: bool },
    /// Send the message that was put together, once.
    Send,
    /// The last words of the talk were for something else and that has done with them (`Overhear`): the talk ends as one that sent nothing, and the person is told nothing of it.
    Overheard { capture: CaptureId, interrupt: bool },
    /// The system will not let Cursio listen, and says why: nothing was opened. The conversation stands still, where the leave can be given, until the person goes on.
    Refused { capture: CaptureId, why: String },
    /// The talk was ended before its microphone was ever opened (the voice was still being said): it ends as one that heard nothing, and nothing is told of the microphone.
    Unheard { capture: CaptureId },
    /// The person asked to hear the voice: one sentence is said as a reply is, with the microphone shut, and it is no reply (`sample`).
    Sample { text: String },

    // The helpers of the Thread.
    /// Something that a helper of the Thread's own agent has to tell the person, that is no reply to anything they said: a question that waits for them on the screen, or its end. `key` names the
    /// event, so that the same one told twice is said once. It is said aloud once, when the conversation is not saying or hearing anything else, and let go of, never said late, when it can no
    /// longer be what is true: a pause, a mute, the end of the conversation, another Thread, a Mac that slept, or `NEWS_STALE` of waiting. Nothing that it says is answered by voice: a question is
    /// answered where it stands, on the screen, and what is said here allows nothing.
    Announce { key: u64, text: String },

    // The hand-over of the screen.
    /// The person handed the screen to the app of the share that this Thread holds, with the strip that says so up (`true`), or that is over (`false`). It is no focus and opens nothing: a conversation that
    /// stands still because the window was left (`Pause::Inactive`) reads the reply to a person who is there, once, and goes on standing still; it is cut where this ends.
    Attend(bool),

    // The press that the host carries out in place of the Thread (`pressing`).
    /// The host is done with the press that `Effect::Press` handed over for `turn`. `said` is what the window tells the person of it, in its own words: the conversation says it once as the answer
    /// to what was asked, and listens after it. None says nothing. What comes for a press that was given up, or for another turn, is let go of and counted (`ignored`).
    Pressed { turn: TurnId, said: Option<String> },
}

/// What the conversation asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Open the microphone for this capture.
    Open { id: CaptureId },
    /// Close it and have the recognizer give its last words.
    Stop(CaptureId),
    /// Close it and drop what was heard.
    Cancel(CaptureId),
    /// Hand these words to the Thread as a message of the person, apart from its composer; tell the outcome with `Input::Sent`. The reply to it is
    /// waited for from now on.
    Submit { turn: TurnId, text: String },
    /// Say these words aloud.
    Speak { id: SpeechId, text: String },
    /// Commit the captured question after the playback watch has opened.
    #[cfg(target_os = "macos")]
    Realtime(SpeechId),
    /// Stop saying them.
    Silence(SpeechId),
    /// Stop waiting for the reply to a message.
    Disarm,
    /// Open the microphone for its level alone, for this capture: no recognizer, nothing kept, nothing sent. It is the microphone, and the system shows that it is open.
    Watch { id: CaptureId },
    /// Close a microphone that was opened for its level alone.
    Unwatch(CaptureId),
    /// A person spoke over the voice: the microphone of this watch becomes the talk `id`, and the recognizer is given the sound from `preroll` before now so that the first words are
    /// not lost. The voice was silenced in the same step. Where it cannot be done the port says so with `Input::OpenFailed` for `id`.
    Adopt { watch: CaptureId, id: CaptureId, preroll: Duration },
    /// Consume standalone stop controls before dispatch (Submission::is_stop_agent).
    /// Hand these words to the Thread by `delivery`, which is a place beside the turn that is at work (`Delivery::Queue`, `Delivery::Steer`); tell the outcome with `Input::Sent`.
    /// `tracked`: the reply to it is waited for from now on, as for `Submit`; where a message of the conversation is waited for already, it is not, and the words are only handed over.
    HandOver { turn: TurnId, text: String, delivery: Delivery, tracked: bool },
    /// Hand this press to the host in place of the Thread: nothing is sent to the Thread, no reply is waited for from it, and what the host comes to is told with `Input::Pressed`. It is handed over
    /// once and never again, whatever comes of it; `press.cancelled` is set when the conversation gives it up.
    Press { turn: TurnId, text: String, press: Press },
}

/// What is known of the talk that the microphone is open for.
struct Cap {
    /// Speech heard while the client lacked the window tool stays local even if Stop restores ordinary readiness before the final transcript.
    heard_without_tool: bool,
    /// The yes that the window was lent under while that speech was heard (`Facts::lent_under`), and None where the talk was heard under none or under two: only a talk that was heard under one yes
    /// from its first words to its last can go by itself once the client has the tool under that yes (`Machine::tool_wait`).
    heard_under: Option<String>,
    id: CaptureId,
    opened: Instant,
    /// The key is down (push to talk).
    held: bool,
    /// The words so far, as the recognizer has them.
    words: String,
    words_at: Instant,
    /// The recognizer's last words, when they have come and are not empty.
    last: Option<String>,
    /// The recognizer has said all it will say, whether or not there was anything in it.
    over: bool,
    /// When the recognizer was asked for its last words.
    stopped: Option<Instant>,
    /// Hands-free: when the phrase goes if it is not cancelled or gone on with, and what it was when it began to wait.
    grace: Option<(Instant, String)>,
    /// What the microphone's loudness was while this talk was open: what a talk that ends with no words is told by (`evidence`).
    evidence: Evidence,
    /// The microphone was never opened for this talk, so what it gave is not known to be anything.
    unopened: bool,
    /// When the recognizer of this capture began to listen: `opened` is when the talk did, and a talk that the key holds goes on over another recognizer when the first ends (`held`).
    since: Instant,
    /// What the recognizers that listened to this talk before this one said in full, which stands in front of what this one says (`held`, and `goes_on` for a phrase that waits to go).
    before: String,
    /// What the levels of this talk's microphone say of a person's sound in it (`goes_on`).
    sound: Sounding,
    /// The yes that the window was lent under when the talk was opened (`Facts::lent_under`), and whether a look since then said another (or none): an order for the window is carried out only for a
    /// talk that was held under one yes from its first sound to its last words (`pressing`).
    lent_from: Option<String>,
    lent_moved: bool,
    /// The person handed focus to a window under a different grant during this capture. Its words cannot go to that window.
    crossed_handoff: bool,
}

impl Cap {
    /// Words of this talk were heard (or are there) at a look that says the window is lent under `under` and the client of the agent has not the tool. Heard under the same yes throughout, the talk
    /// keeps it; under another yes, or under none, in the middle, it keeps none, and is never sent by itself later.
    fn heard_awaiting(&mut self, under: Option<&String>) {
        self.heard_under = if self.heard_without_tool && self.heard_under.as_ref() != under { None } else { under.cloned() };
        self.heard_without_tool = true;
    }
}

/// A phrase that was held as words that did not go because the window was lent and the client of the agent had not the tool, which goes once by itself when the client is offered the tool under the
/// same yes: the person gave that Go, and the words were said inside it. It ends, and the words wait for the person's own press, at a Stop, another Go (another yes), a Thread that is not the one
/// the call was begun with, a pause of the call, and anything that takes the words that were kept away or puts other words in their place. No clock ends it and none sends it.
struct ToolWait {
    text: String,
    under: String,
    /// The call was listening hands-free when the words were held: once they have gone it listens again after the answer, as it would have, had they gone at once.
    armed: bool,
}

/// The message that was handed to the Thread, and what is known of it.
struct Sent {
    progress: crate::screen::attended_voice::Progress,
    id: TurnId,
    text: String,
    at: Instant,
    /// The Thread said that it took it.
    accepted: bool,
    /// It showed as a turn (or as a message that waits its turn).
    began: bool,
    /// By when it must show as a turn, once the Thread has said that it took it.
    begin_by: Option<Instant>,
    /// The words were handed to the host as a press and not to the Thread (`pressing`): there is no reply to wait for, only what the host comes to.
    press: Option<Press>,
}

/// Words that were handed to the Thread beside the turn that is at work while the reply to an earlier message of the conversation is waited for: only whether the Thread took them is
/// known, and the reply to them is not waited for (the one that is, is the earlier message's).
struct Side {
    id: TurnId,
    text: String,
    at: Instant,
}

struct Talk {
    id: SpeechId,
    text: String,
    until: Instant,
    /// What is being said (`Saying`): the one speech that the voice has at a time.
    kind: Saying,
}

/// The first whole phrase of a reply that was said before the turn was over (`Seen::Early`). What is said once the turn is over is what follows it, once and in its order; where it was cut short nothing of
/// the reply is said by itself after it, and where it was said and the turn ends otherwise (stopped, failed) nothing more is said at all.
struct Early {
    turn: TurnId,
    queue: super::stream::SentenceQueue,
    /// The speech that said them.
    speech: SpeechId,
    /// The person cut it short, or the voice never said that it was done: the rest of the reply is on the screen.
    cut: bool,
}

/// What a speech of the voice is. There is one speech at a time and the microphone is shut while any of them is said, but the three are not alike. A reply is what the person waited for: it is put
/// aside for a sentence of the voice and read again after it, and it waits behind any speech that is being said. A sentence that the person asked to hear the voice by (`Input::Sample`) is no
/// reply: it may be said over a pause and leaves the pause as it was, a mute does not stop it, and what the person stops of it is stopped for good. What a helper had to tell
/// (`Input::Announce`) is no reply either: it is said only where the conversation is neither paused nor muted, a mute stops it, and it is let go of, never put aside and never said late.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Saying {
    Reply,
    Sample,
    Announce,
}

/// Something that a helper of the Thread's agent has to say (`Input::Announce`), until it is said or can no longer be true.
struct News {
    text: String,
    at: Instant,
}

/// How long an announcement waits for a quiet moment: after it, it is let go of and not said late. The Thread has it on the screen, as it always had.
const NEWS_STALE: Duration = Duration::from_secs(60);
/// The most announcements that wait at once: a helper that has more to say than that has said it in the Thread, and the oldest are let go of.
const MOST_NEWS: usize = 3;
/// How many events are remembered as told, so that one that is told again is said once.
const MOST_TOLD: usize = 32;

/// The last turn that the Thread took, which the strip keeps in sight (`Snapshot::last`): from the moment it took it until it takes the next, or the conversation moves to another Thread.
struct Latest {
    id: TurnId,
    said: String,
    /// What the voice was asked to read of the reply, once it was.
    reply: Option<String>,
}

/// What was said last, for the words that it is taken to be when they come back through the microphone.
struct Spoken {
    text: String,
    /// Until when what is heard is looked at for it: `None` while it is still said.
    until: Option<Instant>,
    /// Short button results require an exact echo. Voice samples allow partial echoes.
    press_result: bool,
    sample: bool,
}

pub struct Machine {
    conversation: conversation::Conversation,
    #[cfg(target_os = "macos")]
    pub(super) audio: super::realtime::Lane,
    call: Call,
    binding: Binding,
    cfg: Config,
    mode: Mode,
    phase: Phase,
    look: Option<Look>,
    focus: bool,
    mic_taken: bool,
    muted: bool,
    /// Hands-free is on: it listens whenever it can.
    armed: bool,
    reopen_at: Option<Instant>,
    /// When this stretch of hands-free listening began, for the silence that ends it.
    listening_since: Option<Instant>,
    /// What the microphone gave over that stretch, which runs through the talks that the recognizer ends by itself and is begun again.
    stretch: Evidence,
    cap: Option<Cap>,
    levels: VecDeque<f32>,
    captures: u32,
    speeches: u32,
    turns: u32,
    sent: Option<Sent>,
    latest: Option<Latest>,
    /// Words handed over beside a turn while `sent` is waited for, whose outcome is not known yet.
    side: Option<Side>,
    /// The last such words that were given up as a doubt for want of an answer, so that an answer that comes late can still settle it, once.
    doubted: Option<(TurnId, String)>,
    talk: Option<Talk>,
    /// The first phrase of the reply that is waited for, once it was said ahead of the end of the turn.
    early: Option<Early>,
    spoken: Option<Spoken>,
    /// What came as a reply while the conversation stood still: said when it goes on.
    held: Option<clean::Speakable>,
    /// The person is in the app that the screen was handed to, with the strip up (`Input::Attend`): not in front, so no listening, but where a reply is said to them.
    attended: bool,
    /// While a reply is read to a person who is in that app, the pause that the conversation goes back to once it is over (`read_where_attended`).
    read_over: Option<Pause>,
    notice: Option<(Notice, Option<Instant>)>,
    kept: Option<Kept>,
    /// The kept words that go by themselves, once, when the client of the agent has the window tool under the yes that they were held under (`ToolWait`).
    tool_wait: Option<ToolWait>,
    /// The message that the person puts together, while they do (`editing`).
    edit: Option<Edit>,
    /// The message that was handed to the Thread and is not yet known to have been taken: given back to the person if the Thread refuses it.
    carried: Option<(TurnId, Edit)>,
    ask_waits: bool,
    /// What callbacks were let go of for naming something that is not open, and for coming twice.
    ignored: u32,
    /// The sound path as the system last said it (`Input::Sound`).
    sound: Sound,
    /// The last route that the system named, which a reading that names none leaves as it was: what shut cutting in is held to it.
    named: Route,
    /// A failed watch is retried on the next reply or route change.
    shut: Option<Limit>,
    /// The microphone, open for its level alone while a reply is said.
    watch: Option<Watch>,
    /// How many times a person was told apart from the voice while it was said.
    onsets: u32,
    /// The talk that was begun by a person cutting in, and when: until its words come it is not known that the guard was right.
    adopted: Option<(CaptureId, Instant)>,
    /// The same talk, until it ends: what it comes to says whether it was a person or the voice in the microphone.
    cut_talk: Option<CaptureId>,
    /// What the Thread's helpers have to tell that waits for a quiet moment, the oldest first (`Input::Announce`).
    news: VecDeque<News>,
    /// The events that were announced, said or not, newest last: the same event told again is no news.
    told: VecDeque<u64>,
}

/// The most levels of the microphone that are kept for the live chart (`voice::LEVELS`).
const LEVELS: usize = 30;

impl Machine {
    pub fn new(call: Call, binding: Binding, cfg: Config, _now: Instant) -> Machine {
        let mode = if cfg.hands_free { Mode::HandsFree } else { Mode::PushToTalk };
        Machine {
            conversation: Default::default(),
            #[cfg(target_os = "macos")]
            audio: Default::default(),
            call,
            binding,
            cfg,
            mode,
            phase: Phase::Idle,
            look: None,
            focus: true,
            mic_taken: false,
            muted: false,
            armed: false,
            reopen_at: None,
            listening_since: None,
            stretch: Evidence::default(),
            cap: None,
            levels: VecDeque::new(),
            captures: 0,
            speeches: 0,
            turns: 0,
            sent: None,
            latest: None,
            side: None,
            doubted: None,
            talk: None,
            early: None,
            spoken: None,
            held: None,
            attended: false,
            read_over: None,
            notice: None,
            kept: None,
            tool_wait: None,
            edit: None,
            carried: None,
            ask_waits: false,
            ignored: 0,
            sound: Sound::default(),
            named: Route::Unknown,
            shut: None,
            watch: None,
            onsets: 0,
            adopted: None,
            cut_talk: None,
            news: VecDeque::new(),
            told: VecDeque::new(),
        }
    }

    pub fn call(&self) -> Call {
        self.call
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn binding(&self) -> &Binding {
        &self.binding
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub(super) fn continuous_input(&self) -> bool {
        self.mode == Mode::HandsFree && self.armed && !matches!(self.phase, Phase::Paused(_) | Phase::Ended(_))
    }

    /// The capture that the microphone is open for now, if one is.
    pub fn open_capture(&self) -> Option<CaptureId> {
        self.cap.as_ref().map(|cap| cap.id)
    }

    /// How many callbacks were let go of for naming what is not open (a test's way of seeing that a stale one was not taken).
    pub fn ignored(&self) -> u32 {
        self.ignored
    }

    /// The conversation has something to do when time passes: the clock is asked about it, and it is not otherwise.
    pub fn wants_ticks(&self) -> bool {
        let notice_goes = self.notice.as_ref().is_some_and(|(_, until)| until.is_some());
        match self.phase {
            Phase::Ended(_) => false,
            Phase::Idle => self.reopen_at.is_some() || notice_goes,
            Phase::Editing => self.cap.is_some() || notice_goes,
            Phase::Paused(_) => notice_goes,
            _ => true,
        }
    }

    pub fn snapshot(&self, now: Instant) -> Snapshot {
        let words = match (&self.cap, &self.sent, self.phase) {
            (Some(cap), _, Phase::Pending) => joined(&cap.before, &cap.grace.as_ref().map(|(_, phrase)| phrase.clone()).unwrap_or_else(|| cap.words.clone())),
            (Some(cap), _, _) => joined(&cap.before, &cap.words),
            (None, Some(sent), _) => sent.text.clone(),
            _ => String::new(),
        };
        let (message, message_caret, message_blocked) = self.message_view();
        Snapshot {
            call: self.call,
            binding: self.binding.clone(),
            phase: self.phase,
            mode: self.mode,
            armed: self.armed,
            muted: self.muted,
            listening: self.cap.is_some(),
            words,
            saying: self.talk.as_ref().map(|talk| talk.text.clone()),
            grace_left: self.cap.as_ref().and_then(|cap| cap.grace.as_ref()).map(|(at, _)| at.saturating_duration_since(now)),
            levels: self.levels.iter().copied().collect(),
            notice: self.notice.as_ref().filter(|(_, until)| until.is_none_or(|until| now < until)).map(|(notice, _)| notice.clone()),
            kept: self.kept.clone(),
            ask_waits: self.ask_waits,
            reply_held: self.held.is_some(),
            cut_in: self.cut_in(),
            kept_ways: self.kept_ways(),
            message,
            message_caret,
            message_blocked,
            last: self.latest.as_ref().map(|latest| Last {
                said: latest.said.clone(),
                reply: latest.reply.clone(),
                voicing: latest.reply.is_some() && self.talk.as_ref().is_some_and(|talk| talk.kind == Saying::Reply),
            }),
        }
    }

    /// What the person may ask for the words that were kept: sending them again where the Thread could take them as a turn now, or a place beside the turn that is at work where
    /// the session of the Thread says it takes them there.
    fn kept_ways(&self) -> KeptWays {
        let Some(kept) = &self.kept else { return KeptWays::default() };
        let facts = self.look.as_ref().filter(|look| look.binding.as_ref() == Some(&self.binding)).map(|look| &look.facts);
        let busy = matches!(kept.why, KeptWhy::NotSent(Refusal::Busy));
        // A press of `Resend` while the same turn is at work would be refused again: it is not offered then.
        let still_busy = busy && facts.is_some_and(|facts| verdict(facts, &kept.text) == Err(Refusal::Busy));
        let beside = match facts {
            Some(facts) if busy && self.side.is_none() && matches!(self.phase, Phase::Idle | Phase::Waiting) => offered(facts, &kept.text),
            _ => AtWork::default(),
        };
        // Sending again would only be refused again while the turn is at work or while words that went beside it are not answered for. Words that were only partly heard are never sent as they are:
        // the person writes them over (`Input::Edit`) and sends what they wrote.
        let resend = matches!(self.phase, Phase::Idle | Phase::Paused(Pause::Uncertain)) && !still_busy && self.side.is_none() && kept.why != KeptWhy::Partial;
        KeptWays { resend, queue: beside.queues, steer: beside.steers }
    }

    pub fn step(&mut self, input: Input, now: Instant) -> Vec<Effect> {
        let mut fx = Vec::new();
        if matches!(self.phase, Phase::Ended(_)) {
            return fx;
        }
        match input {
            Input::KeyDown { repeat, composing } => self.key_down(repeat, composing, now, &mut fx),
            Input::KeyUp => self.key_up(now, &mut fx),
            Input::Listen => self.listen(now, &mut fx),
            Input::Cancel => self.cancel(now, &mut fx),
            Input::Interrupt => self.interrupt(now, &mut fx),
            Input::Mute(on) => self.mute(on, now, &mut fx),
            Input::HandsFree(on) => self.set_hands_free(on, now, &mut fx),
            Input::Pause => self.pause(Pause::Person, now, &mut fx),
            Input::Resume => self.resume(now, &mut fx),
            Input::End => self.end(End::Person, &mut fx),
            Input::Resend => self.resend(now, &mut fx),
            Input::Discard => self.discard(now, &mut fx),
            Input::Heard { capture, heard } => self.heard(capture, heard, now, &mut fx),
            Input::WatchLevels { capture, levels } => {
                if self.is_watch(capture) {
                    self.watch_levels(&levels, now, &mut fx);
                } else {
                    self.ignored += 1;
                }
            }
            Input::OpenFailed { capture, why } => self.failed(capture, why, now, &mut fx),
            Input::AccessAsked { capture } => self.access_asked(capture, now),
            Input::MicLost { capture, why } => self.mic_lost(capture, why, now, &mut fx),
            Input::MicTaken(taken) => self.mic_taken(taken, now, &mut fx),
            Input::Access(answer) => self.access(answer, now, &mut fx),
            #[cfg(target_os = "macos")]
            Input::RealtimeFailed(id) => {
                if self.talk.as_ref().is_some_and(|t| t.id == id) { self.refuse_realtime(now, &mut fx); }
            }
            Input::Spoke { speech, how } => self.spoke(speech, how, now),
            Input::Look(look) => self.looked(look, now, &mut fx),
            Input::Sent { turn, outcome } => self.sent(turn, outcome, now, &mut fx),
            Input::Saw(seen) => self.saw(seen, now, &mut fx),
            Input::ThreadClosed => self.end(End::ThreadClosed, &mut fx),
            Input::Focus(active) => self.focused(active, now, &mut fx),
            Input::Sleep => self.pause(Pause::Sleep, now, &mut fx),
            Input::Wake => {}
            Input::Quit => self.end(End::Quit, &mut fx),
            Input::Tick => self.tick(now, &mut fx),
            Input::Sound(sound) => {
                self.conversation.sound_observed = true;
                self.sounded(sound);
            }
            Input::Interruption(id) => self.recognized_interruption(id, now, &mut fx),
            Input::Queue => self.deliver(Delivery::Queue, now, &mut fx),
            Input::Steer => self.deliver(Delivery::Steer, now, &mut fx),
            Input::Edit => {
                // A phrase that was said in full and waits to go, with nothing said after it, is text already: it is not asked of a recognizer that has nothing more to give.
                if self.nothing_more_was_said() {
                    self.settle_on_what_was_heard();
                }
                self.begin_edit(now, &mut fx)
            }
            Input::Edited { text, caret, composing } => self.edited(&text, caret, composing),
            Input::Send => self.send(now, &mut fx),
            Input::Overheard { capture, interrupt } => {
                if self.accepts_audio(capture) {
                    if interrupt && self.conversation.enabled {
                        self.stop_agent("stop".into(), &mut fx);
                    }
                }
                self.overheard(capture, now, &mut fx);
            }
            Input::Refused { capture, why } => self.refused(capture, why, now, &mut fx),
            Input::Unheard { capture } => self.unheard(capture, now, &mut fx),
            Input::Sample { text } => self.sample(text, now, &mut fx),
            Input::Announce { key, text } => self.announce(key, text, now),
            Input::Attend(on) => self.attend(on, now, &mut fx),
            Input::Pressed { turn, said } => self.pressed(turn, said, now, &mut fx),
        }
        #[cfg(target_os = "macos")]
        {
            // A new recognizer can continue a held key or the grace period.
            // Seal the old tap before the driver installs its replacement.
            if self.audio.capture.as_ref().is_some_and(|(id, _)| Some(*id) != self.open_capture())
                && !fx.iter().any(|e| matches!(e, Effect::Realtime(_))) {
                if self.open_capture().is_some() && self.realtime_selected() {
                    if self.audio.drain(true).is_none() {
                        fx.retain(|e| !matches!(e, Effect::Open { .. }));
                        self.refuse_realtime(now, &mut fx);
                    }
                } else {
                    self.audio.cancel();
                }
            }
            if self.audio.reply.is_some_and(|id| self.talk.as_ref().is_none_or(|t| t.id != id)) {
                self.audio.cancel();
            }
            if (self.audio.capture.is_some() || self.audio.reply.is_some())
                && (!self.realtime_selected() || !self.check_realtime(now, &mut fx)) {
                self.audio.cancel();
            }
        }
        self.settle(now, &mut fx);
        self.sync_watch(now, &mut fx);
        fx
    }

    // The person.

    fn key_down(&mut self, repeat: bool, composing: bool, now: Instant, fx: &mut Vec<Effect>) {
        // The system repeats a key that is held, and an input method that is composing has the key: neither is the person pressing it.
        if repeat || composing {
            return;
        }
        if self.mode == Mode::HandsFree {
            if self.live_call() && self.muted {
                self.mute(false, now, fx);
                self.listen(now, fx);
            } else if self.armed {
                self.cancel(now, fx);
            } else {
                self.listen(now, fx);
            }
            return;
        }
        match self.phase {
            Phase::Idle => self.open(true, now, fx),
            // Pressing the key over a reply that is said cuts it short and begins to listen: the voice is the only thing that stops.
            Phase::Speaking => {
                self.silence(now, fx);
                self.open(true, now, fx);
            }
            // The agent is at work on the message and its reply is waited for: what is said now is a follow-up that is kept, and the person says where it goes.
            Phase::Waiting => self.open(true, now, fx),
            // The Thread has not yet said that it took the message: nothing is said before it has.
            Phase::Sending => self.tell(Notice::Cannot(Refusal::Busy), now),
            Phase::Editing if self.cap.is_none() => self.open(true, now, fx),
            _ => {}
        }
    }

    fn key_up(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.mode == Mode::HandsFree {
            return;
        }
        let Some(cap) = self.cap.as_mut().filter(|cap| cap.held) else { return };
        cap.held = false;
        if now.saturating_duration_since(cap.opened) < self.cfg.timing.min_hold {
            self.drop_capture(fx);
            self.tell(Notice::TooShort, now);
            self.rest(now, Duration::ZERO);
            return;
        }
        self.finalize(now, fx);
    }

    fn listen(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.mode != Mode::HandsFree {
            return;
        }
        match self.phase {
            Phase::Idle => {
                self.armed = true;
                self.listening_since = None;
                // Where the microphone cannot be opened yet (it is muted, another part of the app has it), it is opened when it can be: a call is never left saying that it listens soon to nobody.
                self.reopen_at = Some(now);
                self.open(false, now, fx);
            }
            // It listens when what is going on is over.
            Phase::Sending | Phase::Waiting | Phase::Speaking => self.armed = true,
            Phase::Editing if self.cap.is_none() => {
                self.armed = true;
                self.open(false, now, fx);
            }
            _ => {}
        }
    }

    fn cancel(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.cancel_press() && self.phase == Phase::Waiting {
            self.rest(now, Duration::ZERO);
        }
        match self.phase {
            Phase::Listening | Phase::Finalizing | Phase::Pending | Phase::Editing => {
                self.drop_capture(fx);
                self.armed = false;
                self.rest(now, Duration::ZERO);
            }
            // The key of a hands-free call, pressed over the voice, is the stop: a sentence that it cuts is cut for good, as the stop's is (`interrupt`).
            Phase::Speaking => self.interrupt(now, fx),
            Phase::Idle => {
                self.armed = false;
                self.reopen_at = None;
            }
            // The agent is not stopped from here.
            _ => {}
        }
    }

    /// The words of the talk were for something else, which did what they asked: nothing goes, and nothing is said of it. Hands-free listens again, as after any talk, and a message that
    /// is put together is where it was.
    fn overheard(&mut self, id: CaptureId, now: Instant, fx: &mut Vec<Effect>) {
        if !self.accepts_audio(id) {
            self.ignored += 1;
            return;
        }
        self.drop_capture(fx);
        self.rest(now, Duration::ZERO);
    }

    /// Whether `id` is the opening of the microphone that the person is talking into now.
    pub fn is_talk(&self, id: CaptureId) -> bool {
        self.cap.as_ref().is_some_and(|cap| cap.id == id)
    }

    fn interrupt(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        // A stop gives up the press that is waited for, and nothing of it is told or sent in its place.
        if self.cancel_press() && self.phase == Phase::Waiting {
            self.rest(now, Duration::ZERO);
        }
        if self.phase == Phase::Speaking {
            self.silence(now, fx);
        }
    }

    fn mute(&mut self, on: bool, now: Instant, fx: &mut Vec<Effect>) {
        self.muted = on;
        // What a helper has to tell is no reply: a conversation that is muted says none of it, and what was being said of it stops.
        if on {
            self.news.clear();
            if self.talk.as_ref().is_some_and(|talk| talk.kind == Saying::Announce) {
                self.silence_quietly(now, fx);
                self.rest(now, Duration::ZERO);
            }
        }
        if on && matches!(self.phase, Phase::Listening | Phase::Finalizing | Phase::Pending | Phase::Editing) {
            self.drop_capture(fx);
            self.rest(now, Duration::ZERO);
        }
    }

    fn set_hands_free(&mut self, on: bool, now: Instant, fx: &mut Vec<Effect>) {
        if on && !self.cfg.hands_free {
            self.tell(Notice::HandsFreeOff, now);
            return;
        }
        let mode = if on { Mode::HandsFree } else { Mode::PushToTalk };
        if mode == self.mode {
            return;
        }
        self.mode = mode;
        self.armed = false;
        self.reopen_at = None;
        if matches!(self.phase, Phase::Listening | Phase::Finalizing | Phase::Pending | Phase::Editing) {
            self.drop_capture(fx);
            self.rest(now, Duration::ZERO);
        }
    }

    fn pause(&mut self, why: Pause, now: Instant, fx: &mut Vec<Effect>) {
        if matches!(self.phase, Phase::Paused(Pause::Uncertain)) && why != Pause::Uncertain {
            return;
        }
        // A call that stands still gives up the press that it waited for: what the host comes to is told by nobody, and nothing goes to the Thread in its place.
        self.cancel_press();
        // A reply that is read to a person in the app that the screen was handed to is no longer read for them where the call stands still for another reason: that stop takes its place (below).
        self.read_over = None;
        // Words that were to go by themselves inside the Go that they were said in wait for the person's press from now on: a call that stands still sends nothing, whatever the client does.
        self.tool_wait = None;
        // A conversation that stands still says nothing of its helpers, and what waited to be said is not said when it goes on: it is no longer news.
        self.news.clear();
        if self.phase == Phase::Speaking {
            // A phrase of the reply that a pause cuts is said again from its start, with the rest, when the conversation goes on.
            if self.early.as_ref().is_some_and(|early| self.talk.as_ref().is_some_and(|talk| talk.id == early.speech)) {
                self.early = None;
            }
            self.silence_quietly(now, fx);
        }
        // A window that is left, or a machine that goes to sleep, stands the call still without the person having asked for it, and the talk that was open is not taken away with it without a trace: what
        // was said in full is kept as words that did not go are, and what a recognizer had made of the first words is kept as text to write over by hand; a talk that is part of a message that is
        // put together puts what it had heard into it, as when the microphone goes (`mic_lost`). Nothing is sent by it, and the person's own Pause keeps nothing: they asked for the stop.
        if matches!(why, Pause::Inactive | Pause::Sleep) {
            self.keep_what_was_said_in_full("");
            self.put_what_was_heard_in_the_message();
        }
        // A Thread that moves under a phrase that waits to go cancels it, and the phrase is not lost with the cancel: it stays, for the Thread it was said to.
        if why == Pause::Target {
            self.keep_what_was_said_to_a_thread_that_moved(now);
        }
        self.drop_capture(fx);
        self.armed = false;
        self.reopen_at = None;
        self.listening_since = None;
        self.phase = Phase::Paused(why);
    }

    fn resume(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        // A person who asks the call to go on while a reply is read to them in the other app (the press of the strip's microphone) has it read to its end all the same, and the call listens after it as any that
        // goes on does (`rest`).
        if self.read_over.is_some() && self.phase == Phase::Speaking {
            if self.focus {
                self.read_over = None;
                if self.mode == Mode::HandsFree {
                    self.armed = true;
                }
            }
            return;
        }
        let Phase::Paused(why) = self.phase else { return };
        if why == Pause::ReplyLost && self.realtime_selected() {
            if !self.check_realtime(now, fx) { return }
            self.notice = None;
        }
        match why {
            // The person decides what becomes of the words (`Resend`, `Discard`).
            Pause::Uncertain => return,
            Pause::Target if self.look.as_ref().and_then(|look| look.binding.as_ref()) != Some(&self.binding) => return,
            Pause::Link if self.look.as_ref().is_some_and(|look| !look.facts.link_up || look.facts.over) => return,
            _ => {}
        }
        // A call is tied to the Thread that it was begun with, and nothing that stopped it makes the window's Thread the call's: not the person's pause and not a sleep, which `pause` lets take the place of the stop
        // for the Thread that `looked` made, and which may as well have come before the window left. While the window shows another Thread, what was put aside is not read and no microphone is opened for it:
        // the call stands still for its own, and goes on where it was when the person resumes it once the window is back.
        if self.elsewhere() {
            self.phase = Phase::Paused(Pause::Target);
            return;
        }
        if !self.focus {
            return;
        }
        // The message that was put together is the person's still, and it is where they left it.
        if self.edit.is_some() {
            self.phase = Phase::Editing;
            return;
        }
        // A conversation that listens by itself goes on listening once it is resumed, as it did before it stood still: where a reply is still waited for or is read, that is when it is over (`rest`),
        // and not a call that has gone deaf behind a window that was left for a moment.
        if self.mode == Mode::HandsFree {
            self.armed = true;
        }
        if let Some(held) = self.held.take() {
            self.phase = Phase::Waiting;
            self.read(held, now, fx);
            return;
        }
        match &self.sent {
            Some(sent) if sent.accepted || sent.began => self.phase = Phase::Waiting,
            Some(_) => self.phase = Phase::Sending,
            None => {
                self.phase = Phase::Idle;
                if self.mode == Mode::HandsFree {
                    self.reopen_at = Some(now);
                }
            }
        }
    }

    fn end(&mut self, why: End, fx: &mut Vec<Effect>) {
        self.drop_capture(fx);
        if let Some(talk) = self.talk.take() {
            fx.push(Effect::Silence(talk.id));
        }
        // The end gives up a press that was waited for, which was never tapped for and has nothing to disarm.
        self.cancel_press();
        if self.sent.take().is_some() {
            fx.push(Effect::Disarm);
        }
        self.side = None;
        self.doubted = None;
        self.edit = None;
        self.carried = None;
        self.armed = false;
        self.reopen_at = None;
        self.held = None;
        self.early = None;
        self.news.clear();
        self.phase = Phase::Ended(why);
    }

    fn resend(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let Some(kept) = self.kept.clone() else { return };
        if !matches!(self.phase, Phase::Idle | Phase::Paused(Pause::Uncertain)) {
            return;
        }
        // Words that were only partly heard are never handed over as they are, whatever is pressed: they are written over and sent as a message (`begin_edit`).
        if kept.why == KeptWhy::Partial {
            self.ignored += 1;
            return;
        }
        // What was waited for before is left: this is another message with a number of its own.
        if self.sent.take().is_some() {
            fx.push(Effect::Disarm);
        }
        // A press before the client has the tool is refused again, and the words still go by themselves when it has: the person asked for them to go, and the Go they were said inside is not over.
        let wait = self.tool_wait.take().filter(|wait| wait.text == kept.text);
        self.kept = None;
        self.phase = Phase::Idle;
        self.commit(kept.text, now, fx);
        self.tool_wait = wait.filter(|wait| {
            matches!(&self.kept, Some(Kept { text, why: KeptWhy::NotSent(Refusal::NotReady) }) if *text == wait.text)
                && self.look.as_ref().is_some_and(|look| look.facts.awaits_tool && look.facts.lent_under.as_deref() == Some(wait.under.as_str()))
        });
    }

    fn discard(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.edit.is_some() {
            return self.discard_edit(now, fx);
        }
        if self.kept.take().is_none() {
            return;
        }
        self.tool_wait = None;
        self.clear_sticky_notice();
        if self.phase == Phase::Paused(Pause::Uncertain) {
            if self.sent.take().is_some() {
                fx.push(Effect::Disarm);
            }
            self.rest(now, Duration::ZERO);
        }
    }

    // Listening.

    /// Begins a talk, when it may begin: the Thread could take what is said, nothing else has the microphone, the window is in front.
    fn open(&mut self, held: bool, now: Instant, fx: &mut Vec<Effect>) {
        if !held && self.live_call() && self.conversation.speaker_tail.is_some_and(|until| now < until) {
            self.reopen_at = self.conversation.speaker_tail;
            return;
        }
        if self.muted || !(self.focus || self.live_call()) {
            return;
        }
        if self.mic_taken {
            self.tell(Notice::MicTaken, now);
            return;
        }
        // Words that may or may not have gone beside the turn are the person's to settle first (sent again, or let go of): what is said now would take their place.
        if matches!(&self.kept, Some(Kept { why: KeptWhy::Uncertain, .. })) {
            self.tell(Notice::Uncertain, now);
            if self.mode == Mode::HandsFree {
                self.armed = false;
            }
            return;
        }
        if let Some(look) = &self.look {
            // A conversation that is tied to another Thread never listens for this one.
            if look.binding.as_ref() != Some(&self.binding) {
                self.pause(Pause::Target, now, fx);
                return;
            }
            // Words that could not be sent are not listened for: the person is told why instead. A message that is put together may be written while the Thread cannot take it yet: it is
            // sent when it can. A question of the agent is answered on the screen, never by what is said, and the turn that was waited for may have seen it before the last look at the Thread did,
            // so it is the fact that stands (`ask_waits`) and not only what that look says.
            if self.edit.is_none()
                && let Err(why) = listen_verdict(&Facts { ask_waits: self.ask_waits, ..look.facts.clone() })
            {
                self.tell(Notice::Cannot(why), now);
                if self.mode == Mode::HandsFree {
                    self.armed = false;
                }
                return;
            }
        }
        if !self.check_realtime(now, fx) { return }
        let id = self.begin_capture(held, now);
        fx.push(Effect::Open { id });
    }

    /// A talk that is listened to from now on: its number. What opens the microphone for it says so itself (`Effect::Open`, `Effect::Adopt`).
    fn begin_capture(&mut self, held: bool, now: Instant) -> CaptureId {
        self.cut_talk = None;
        self.captures += 1;
        let id = CaptureId::new(self.call, self.captures);
        self.cap = Some(Cap { id, heard_without_tool: false, heard_under: None, opened: now, held, words: String::new(), words_at: now, last: None, over: false, stopped: None, grace: None, evidence: Evidence::default(), unopened: false, since: now, before: String::new(), sound: Sounding::default(), lent_from: self.look.as_ref().and_then(|look| look.facts.lent_under.clone()), lent_moved: false, crossed_handoff: false });
        self.levels.clear();
        self.reopen_at = None;
        if matches!(self.notice, Some((Notice::NoSound | Notice::Faint, _))) {
            self.notice = None;
        }
        if self.listening_since.is_none() {
            self.listening_since = Some(now);
            self.stretch = Evidence::default();
        }
        self.listening_phase();
        id
    }

    fn drop_capture(&mut self, fx: &mut Vec<Effect>) {
        if let Some(cap) = self.cap.take() {
            fx.push(Effect::Cancel(cap.id));
            self.talk_dropped();
        }
    }

    /// Asks the recognizer for its last words. What comes after is `Said`, or nothing and the time runs out.
    fn finalize(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let Some(cap) = self.cap.as_mut() else { return };
        cap.grace = None;
        if cap.over {
            // It has said its last already: nothing more to wait for.
            return self.finished(now, fx);
        }
        // It was asked already, and is given the time it was promised: a second ask does not begin it again.
        if cap.stopped.is_some() {
            return;
        }
        cap.stopped = Some(now);
        fx.push(Effect::Stop(cap.id));
        if self.edit.is_none() {
            self.phase = Phase::Finalizing;
        }
    }

    /// The talk is over: what the recognizer finally said is what goes, if it said anything.
    fn finished(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let Some(cap) = self.cap.take() else { return };
        // A recognizer that ended by itself leaves the microphone open: it is closed. One that was asked to stop closed it.
        if cap.stopped.is_none() {
            fx.push(Effect::Cancel(cap.id));
        }
        // The words of a talk that is part of a message that is put together go into it, and nothing is sent by them.
        if self.edit.is_some() {
            let heard = self.heard_to_write_over(&cap);
            return self.merged(cap.last.or(heard), now, fx);
        }
        match cap.last {
            Some(text) => {
                let cut = self.cut_talk == Some(cap.id);
                self.cut_talk_ended(cap.id, &text, now);
                let local = self.is_conversation() && !cap.lent_moved && !cap.crossed_handoff && !cap.heard_without_tool;
                let leaked = cut && self.spoken.as_ref().is_some_and(|s| echo::fragment(&text, &s.text));
                // Speaker leakage can finish after the echo timer expires. The adopted
                // capture still belongs to that speech, even across recognizer rollover.
                if local && leaked {
                    self.tell(Notice::Echo, now);
                    return self.rest(now, Duration::ZERO);
                }
                // Only a complete spoken turn may end this call. Editing, resending and ordinary dictation never pass through here. Words that wait for the person (`kept`) do not hold it back: the end
                // hands them over the field of the Thread as the button's does (`unsent`), whereas a hang-up that was taken for a message would be sent to the agent as a prompt and leave the call on.
                let echo = leaked || self.is_the_replys_own(&text, now) || self.is_a_sentence_heard_back(&text, now);
                #[cfg(target_os = "macos")]
                let verified = self.audio.unverified != Some(cap.id);
                #[cfg(not(target_os = "macos"))]
                let verified = true;
                if spoken_hang_up(&text) {
                    if verified && !echo && !cap.lent_moved && !cap.crossed_handoff {
                        return self.end(End::Person, fx);
                    }
                    // An unverified control must never fall through to a prompt.
                    return self.rest(now, Duration::ZERO);
                }
                if self.mode == Mode::HandsFree && (filler_only(&text) || stop_word(&text)) {
                    self.cut_talk = None;
                    self.adopted = None;
                    if !echo && stop_word(&text) && !self.realtime_selected() {
                        self.stop_agent(text, fx);
                    }
                    return self.rest(now, Duration::ZERO);
                }
                // Never readdress a phrase that began under a window lease.
                if cap.crossed_handoff || (cap.lent_from.is_some() && cap.lent_moved) {
                    self.keep_a_phrase(text, Refusal::Target, now);
                    self.armed = false;
                    return self.rest(now, Duration::ZERO);
                }
                if (local && echo) || (self.live_call() && self.conversation.duplicate(&text, now)) {
                    self.tell(Notice::Echo, now);
                    return self.rest(now, Duration::ZERO);
                }
                if verified && !echo && self.mode == Mode::HandsFree
                    && let Some(control) = super::control::control(&text) {
                    self.cancel_press();
                    self.conversation.interrupted = self.sent.as_ref().map(|sent| sent.id);
                    if control == super::control::Control::Pause { return self.pause(Pause::Person, now, fx) }
                    return self.rest(now, Duration::ZERO)
                }
                if self.realtime_selected() {
                    if cap.lent_moved || cap.heard_without_tool || echo {
                        return self.refuse_realtime(now, fx);
                    }
                    #[cfg(target_os = "macos")]
                    return self.realtime_question(cap.id, now, fx);
                    #[cfg(not(target_os = "macos"))]
                    return self.refuse_realtime(now, fx);
                }
                if !cap.lent_moved && !cap.heard_without_tool && self.answer_in_call(cap.id, &text, now, fx) {
                    return;
                }
                // Until the audio transcript arrives an echo cannot be checked against it.
                // Keep a possible action for the owner instead of running the speaker's words.
                if !verified {
                    self.keep_a_phrase(text, Refusal::Command, now);
                    self.armed = false;
                    return self.rest(now, Duration::ZERO);
                }
                let window = if cap.lent_moved { None } else { cap.lent_from.clone() };
                self.commit_heard(text, cap.heard_without_tool, cap.heard_under, window, now, fx)
            }
            None if cap.stopped.is_some() && self.quiet_between_turns(&cap, now) => {
                // A healthy, empty recognizer reached its normal duration. A fresh capture still goes through can_listen.
                self.rest(now, Duration::ZERO);
            }
            None if cap.crossed_handoff && cap.words.is_empty() && cap.stopped.is_some() => {
                self.rest(now, Duration::ZERO);
            }
            None => {
                // The recognizer ended with nothing to say, and what it had heard before is no phrase and is never sent. It is the person's still, and it is kept as text to write over by hand
                // (`KeptWhy::Partial`), so that a talk that ends empty never takes the first words of it away without a trace.
                self.keep_as_heard(&cap.words);
                // What it comes to is what the microphone gave, and nothing is guessed: no sound, too little of it, or sound and no words (`evidence`). A microphone that was never opened gave nothing to read.
                let notice = if cap.unopened { Notice::HeardNothing } else { cap.evidence.without_words(now.saturating_duration_since(cap.opened)) };
                self.tell(notice, now);
                self.rest(now, Duration::ZERO);
            }
        }
    }

    // A held key may retain a sealed capture. Check before screen actions too.
    pub(super) fn accepts_audio(&self, id: CaptureId) -> bool {
        self.cap.as_ref().is_some_and(|cap| cap.id == id && !cap.over)
    }

    pub(super) fn playback_copy(&self, id: CaptureId, text: &str, now: Instant) -> bool {
        self.is_the_replys_own(text, now) || self.is_a_sentence_heard_back(text, now)
            || (self.cut_talk == Some(id) && self.spoken.as_ref().is_some_and(|s| echo::fragment(text, &s.text)))
    }

    fn stop_agent(&mut self, text: String, fx: &mut Vec<Effect>) {
        self.cancel_press();
        self.held = None;
        self.conversation.interrupted = self.sent.as_ref().map(|sent| sent.id);
        if self.look.as_ref().is_some_and(|look| look.binding.as_ref() == Some(&self.binding)
            && (look.facts.working || self.sent.is_some()))
        {
            self.turns += 1;
            fx.push(Effect::HandOver {
                turn: TurnId::new(self.call, self.turns), text, delivery: Delivery::Steer, tracked: false,
            });
        }
    }

    fn heard(&mut self, id: CaptureId, heard: Heard, now: Instant, fx: &mut Vec<Effect>) {
        if self.is_watch(id) {
            return self.watched(heard, now, fx);
        }
        if !self.is_talk(id) || (matches!(&heard, Heard::Words(_) | Heard::Said(_)) && !self.accepts_audio(id)) {
            self.ignored += 1;
            return;
        }
        match heard {
            Heard::Level(level) => {
                if self.levels.len() == LEVELS {
                    self.levels.pop_front();
                }
                self.levels.push_back(level.clamp(0.0, 1.0));
                self.stretch.note(level);
                if let Some(cap) = self.cap.as_mut() {
                    cap.evidence.note(level);
                    cap.sound.note(level, now);
                }
            }
            Heard::Words(words) => self.words(words, now),
            Heard::Said(text) => self.said(text, now, fx),
            Heard::Failed(why) => self.failed(id, why, now, fx),
            Heard::Access(answer) => self.access(answer, now, fx),
        }
    }

    fn words(&mut self, words: String, now: Instant) {
        let Some(cap) = self.cap.as_mut() else { return };
        let words = squeezed(&words);
        if words == cap.words {
            return;
        }
        if !words.is_empty() {
            if let Some(look) = self.look.as_ref().filter(|look| look.facts.awaits_tool) {
                cap.heard_awaiting(look.facts.lent_under.as_ref());
            }
            cap.evidence.note_words();
            self.stretch.note_words();
        }
        cap.words = words;
        cap.words_at = now;
        // The person goes on talking while the phrase waits to go: it does not go, and what comes is the rest of one phrase.
        if self.phase == Phase::Pending && cap.grace.as_ref().is_some_and(|(_, phrase)| *phrase != cap.words) {
            cap.grace = None;
            self.phase = Phase::Listening;
        }
        // A recognizer that takes its words back leaves the phrase that was said in full waiting, and not a talk that nothing is said in.
        if self.mode == Mode::HandsFree && self.phase == Phase::Listening && cap.words.is_empty() && !cap.before.is_empty() {
            cap.grace = Some((now + self.cfg.timing.grace, String::new()));
            self.phase = Phase::Pending;
        }
    }

    fn said(&mut self, text: String, now: Instant, fx: &mut Vec<Effect>) {
        let held = self.held_through(now);
        let Some(cap) = self.cap.as_mut() else { return };
        // Seal before any effect can reopen the microphone.
        cap.over = true;
        let own = squeezed(&text);
        // Some recognizers give a whole segment without any partials. The
        // new words restart the pause even if the previous segment was due.
        if self.mode == Mode::HandsFree && !own.is_empty() && cap.words.is_empty() && cap.stopped.is_none() {
            cap.words_at = now;
            if self.phase == Phase::Pending && !cap.before.is_empty() {
                self.phase = Phase::Listening;
            }
        }
        let text = joined(&cap.before, &own);
        if let Some(look) = self.look.as_ref().filter(|look| look.facts.awaits_tool) {
            cap.heard_awaiting(look.facts.lent_under.as_ref());
        }
        cap.last = Some(text).filter(|text| !text.is_empty());
        // A last that comes empty after words that the recognizer showed, behind a part that was said in full, does not make the part the whole: it is not sent alone, and all that was heard is kept (`finished`).
        // It ends the talk where it was asked for, and where a recognizer ends by itself hands-free or under the key, which leave nothing for a grace period or a next recognizer to go on over.
        let ends = matches!(self.phase, Phase::Finalizing | Phase::Pending) || (self.phase == Phase::Listening && (self.mode == Mode::HandsFree || held));
        if ends && own.is_empty() && !cap.words.is_empty() {
            cap.words = joined(&cap.before, &cap.words);
            cap.last = None;
            // Silence started the countdown before this empty final arrived. The earlier
            // words alone might be an actionable command. Keep the whole draft instead.
            if self.phase == Phase::Pending {
                return self.finished(now, fx);
            }
        }
        if self.edit.is_none() && cap.last.as_deref().is_some_and(spoken_hang_up) {
            return self.finished(now, fx);
        }
        // A complete stop overrides the continuation timer. A partial "stop"
        // can still become "stop the test server", which belongs to the Thread.
        if self.mode == Mode::HandsFree && self.edit.is_none() && cap.last.as_deref().is_some_and(|s| stop_word(s) || filler_only(s)) {
            return self.finished(now, fx);
        }
        // Reject a repeated final before it can become the prefix of the next
        // capture or outlast the replay window while waiting out the pause.
        if self.mode == Mode::HandsFree && self.conversation.enabled && self.edit.is_none()
            && !cap.crossed_handoff && !cap.lent_moved
            && let Some(text) = self.cap.as_ref().and_then(|cap| cap.last.as_deref())
            && (self.conversation.duplicate(text, now)
                || (self.conversation.speaker_tail.is_some() && self.is_a_sentence_heard_back(text, now))) {
            return self.finished(now, fx);
        }
        let grace = self.cap.as_ref().and_then(|cap| cap.last.as_deref()).map(|text| self.endpoint(text).1);
        let Some(cap) = self.cap.as_mut() else { return };
        match self.phase {
            // The person asked for them, or the grace period is over: they go.
            Phase::Finalizing => self.finished(now, fx),
            // The recognizer ended by itself while the key is still down: the person is listened to still, and the words go when the key is let go.
            Phase::Listening if self.mode == Mode::PushToTalk => self.said_under_the_key(now, fx),
            // The message is put together: the last words go into it when the key is let go, or at once where the recognizer was asked for them or ended by itself hands-free.
            Phase::Editing if cap.stopped.is_some() || self.mode == Mode::HandsFree => self.finished(now, fx),
            Phase::Editing => {}
            // Hands-free, by itself: the phrase waits out its grace period like any other, and the talk goes on over a recognizer of its own for what is said in it (`goes_on`).
            Phase::Listening => {
                if let Some(grace) = grace {
                    let due = cap.goes_at(now, grace);
                    if due == now && self.conversation.enabled && !cap.crossed_handoff && cap.lent_from.is_none() {
                        return self.finished(now, fx);
                    }
                    cap.grace = Some((due, cap.words.clone()));
                    self.phase = Phase::Pending;
                    if !own.is_empty() {
                        self.goes_on(now, fx);
                    }
                } else {
                    self.finished(now, fx);
                }
            }
            // The recognizer ended by itself while the phrase waits to go: the same.
            Phase::Pending if !own.is_empty() => self.goes_on(now, fx),
            _ => {}
        }
    }

    fn failed(&mut self, id: CaptureId, why: String, now: Instant, fx: &mut Vec<Effect>) {
        if self.is_watch(id) {
            return self.watch_lost(why, fx);
        }
        let Some(cap) = self.cap.as_ref().filter(|cap| cap.id == id) else {
            self.ignored += 1;
            return;
        };
        let (open, words_empty) = (now.saturating_duration_since(cap.opened), cap.words.is_empty());
        // A microphone that went, as Windows says it (the Mac's adapter says it as `Input::MicLost`), is no quiet room and no failure of the recognizer, hands-free or by the key: it is told, what was
        // said in full is kept and not sent (`mic_lost`), and the call stands still where the way back is in view.
        if is_mic_gone(&why) {
            return self.mic_lost(id, why, now, fx);
        }
        // A terminal transcript already owns the deadline. A trailing service error
        // cannot revoke it or turn the same capture into a retry.
        if cap.over && self.phase == Phase::Pending {
            self.ignored += 1;
            return;
        }
        let kind = Trouble::told(&why);
        // A recognizer that heard no speech says so as a failure: it is no fault of the Mac, and it is told by what the microphone gave (`evidence`), as a talk that ended with no words is.
        let nothing_said = words_empty && kind == Trouble::NoSpeech;
        // A recognizer that gave up on silence, or whose service was interrupted, says so as a failure. Hands-free, with nothing heard in a stretch that was long enough to be a wait and not a fault,
        // that is only the quiet that it listens through: it begins again. Any other failure is told: the call is not made to listen again behind the person's back.
        // The usual silence deadline bounds retries. In a handed-over window allow at most one unexpected restart per stretch.
        // An adopted watch can end immediately on a click. Its guard is closed
        // below, so this one fresh, ordinary capture cannot loop on adoption.
        let false_cut = nothing_said && self.cut_talk == Some(id) && cap.before.is_empty()
            && self.is_conversation() && !cap.unopened && !cap.crossed_handoff;
        let quiet = self.mode == Mode::HandsFree && words_empty && matches!(kind, Trouble::NoSpeech | Trouble::Interrupted) && open >= Duration::from_secs(2)
            && (!self.attended || self.listening_since == Some(cap.opened));
        let expired_quietly = nothing_said && cap.stopped.is_some() && self.quiet_between_turns(cap, now);
        let drained = cap.crossed_handoff && cap.stopped.is_some() && nothing_said && cap.before.is_empty();
        if self.failed_under_the_key(nothing_said, &why, now, fx) {
            return;
        }
        let Some(cap) = self.cap.as_ref() else { return };
        let evidence = cap.evidence;
        self.adopted_failed(id, &why);
        // A recognizer that failed after the first words took no phrase with it that was whole, and what it had made so far is the person's: it is kept, and never sent (`mic_lost` is the same).
        self.keep_what_was_said_in_full(&why);
        self.keep_what_was_said_under_the_key(&why);
        self.put_what_was_heard_in_the_message();
        self.drop_capture(fx);
        if (drained || expired_quietly) && self.phase == Phase::Finalizing {
            return self.rest(now, Duration::ZERO);
        }
        if false_cut {
            self.cut_talk = None;
            return self.rest(now, self.cfg.timing.after_cut);
        }
        if quiet && self.phase == Phase::Listening {
            self.phase = Phase::Idle;
            self.reopen_at = Some(now);
            return;
        }
        self.tell(if nothing_said { evidence.without_words(open) } else { Notice::Failed(why) }, now);
        self.armed = false;
        self.rest(now, Duration::ZERO);
    }

    /// The talk was ended before its microphone was opened: it ends as one that heard nothing, and the microphone is not blamed.
    fn unheard(&mut self, id: CaptureId, now: Instant, fx: &mut Vec<Effect>) {
        if let Some(cap) = self.cap.as_mut().filter(|cap| cap.id == id) {
            cap.unopened = true;
        }
        self.heard(id, Heard::Said(String::new()), now, fx);
    }

    /// The system will not let Cursio listen, and said why in its own words: they are what is told, nothing was opened, and the conversation stands still where the leave can be given
    /// (`Pause::Permission`, whose strip has the way to it) until the person goes on. It is not a fault of the microphone and it is not a talk that heard nothing.
    fn refused(&mut self, id: CaptureId, why: String, now: Instant, fx: &mut Vec<Effect>) {
        if self.is_watch(id) {
            return self.watch_lost(why, fx);
        }
        if self.cap.as_ref().is_none_or(|cap| cap.id != id) {
            self.ignored += 1;
            return;
        }
        self.adopted_failed(id, &why);
        // A phrase that waits to go is not sent over a leave that the system will not give: it is kept for the person.
        self.keep_what_was_said_in_full(&why);
        self.tell(Notice::Failed(why), now);
        self.pause(Pause::Permission, now, fx);
    }

    fn access_asked(&mut self, id: CaptureId, now: Instant) {
        if self.cap.as_ref().is_none_or(|cap| cap.id != id) {
            self.ignored += 1;
            return;
        }
        // The system asks the person; nothing was opened, and the key has to be pressed again once the answer is given. What was said in full before the question is kept.
        self.keep_what_was_said_in_full("");
        self.cap = None;
        self.armed = false;
        self.tell(Notice::AccessAsked, now);
        self.rest(now, Duration::ZERO);
    }

    fn mic_lost(&mut self, id: CaptureId, why: String, now: Instant, fx: &mut Vec<Effect>) {
        if self.is_watch(id) {
            return self.watch_lost(why, fx);
        }
        if self.cap.as_ref().is_none_or(|cap| cap.id != id) {
            self.ignored += 1;
            return;
        }
        self.adopted_failed(id, &why);
        // What a talk had said in full is whole and the person's, whether it is a phrase that waits to go or the words that a key holds: it is kept for them and not sent, and only what came after it is
        // let go of with the talk.
        self.keep_what_was_said_in_full(&why);
        self.keep_what_was_said_under_the_key(&why);
        self.put_what_was_heard_in_the_message();
        self.drop_capture(fx);
        self.tell(Notice::Failed(why), now);
        if self.mode == Mode::HandsFree {
            self.pause(Pause::Device, now, fx);
        } else {
            self.rest(now, Duration::ZERO);
        }
    }

    fn mic_taken(&mut self, taken: bool, now: Instant, fx: &mut Vec<Effect>) {
        self.mic_taken = taken;
        if taken && matches!(self.phase, Phase::Listening | Phase::Finalizing | Phase::Pending | Phase::Editing) {
            // What was said in full is the person's still, though the microphone is not theirs to use now: it is kept.
            self.keep_what_was_said_in_full("");
            self.put_what_was_heard_in_the_message();
            self.drop_capture(fx);
            self.tell(Notice::MicTaken, now);
            self.rest(now, Duration::ZERO);
        }
    }

    fn access(&mut self, answer: Result<(), String>, now: Instant, fx: &mut Vec<Effect>) {
        match answer {
            Ok(()) => self.tell(Notice::AccessGiven, now),
            Err(why) => {
                // A leave that is taken back sends nothing: a phrase that waits to go is kept for the person, and the call stands still.
                self.keep_what_was_said_in_full(&why);
                self.tell(Notice::Failed(why), now);
                if self.cap.is_some() || self.armed {
                    self.pause(Pause::Permission, now, fx);
                }
            }
        }
    }

    pub(super) fn live_call(&self) -> bool {
        self.conversation.enabled && self.mode == Mode::HandsFree && self.armed
    }

    fn focused(&mut self, active: bool, now: Instant, fx: &mut Vec<Effect>) {
        self.focus = active;
        // A live call follows its bound Thread across app switches. Keep actual focus for screen actions.
        if active || self.live_call() {
            return;
        }
        // Nothing is listened to behind the person's back: the microphone is let go of, and hands-free stops until it is resumed. What was being said is kept as text to write over where the call
        // stands still (`pause`), and is dropped, with the person told, in a talk by the key (`Notice::FocusLost`). A talk that
        // the person ended by letting the key go has its microphone shut, or about to be (the adapter gives the end of the last word a moment: `mic.rs`), and is given the moment that the
        // recognizer needs.
        if self.cap.is_some() {
            if self.mode == Mode::HandsFree {
                self.pause(Pause::Inactive, now, fx);
            } else if matches!(self.phase, Phase::Listening | Phase::Editing) {
                self.drop_capture(fx);
                self.tell(Notice::FocusLost, now);
                self.rest(now, Duration::ZERO);
            }
        } else if self.armed {
            self.pause(Pause::Inactive, now, fx);
        }
    }

    /// The person is in the app that the screen was handed to, with its strip up, or is not (`Input::Attend`). It is no focus: nothing is listened to for it, and a call that stands still goes on standing still.
    /// What it changes is that the reply that waits for them is read to them now, and the one that comes is read when it does (`read_where_attended`). Where it is over before such a reply was read to its end,
    /// the voice stops with it and the reply waits whole for the person's resume, as it did before.
    fn attend(&mut self, on: bool, now: Instant, fx: &mut Vec<Effect>) {
        if self.attended == on {
            return;
        }
        self.attended = on;
        if on {
            if let Some(cap) = &mut self.cap {
                cap.crossed_handoff |= cap.lent_moved && self.mode == Mode::HandsFree;
            }
            self.read_where_attended(now, fx);
            return;
        }
        let Some(why) = self.read_over.take() else { return };
        if self.phase == Phase::Speaking && self.talk.as_ref().is_some_and(|talk| talk.kind == Saying::Reply) {
            if let Some(talk) = self.talk.as_ref() {
                self.held = Some(self.replay(talk));
            }
            self.silence_quietly(now, fx);
        }
        if self.phase == Phase::Speaking {
            self.phase = Phase::Paused(why);
        }
    }

    /// Reads the reply that waits to a person who is in the app that the screen was handed to, once, with the call standing still where it is (the window was left, `Pause::Inactive`, and no other stop) and nothing
    /// opened: only the voice is started, and when it is over (`rest`) the call is as still as it was, to be gone on with by the person's press alone. Where anything is said, listened to or put together, or the
    /// Thread is another, nothing is read, and the reply waits for the resume as it always did.
    fn read_where_attended(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let ready = self.attended && self.phase == Phase::Paused(Pause::Inactive) && self.cap.is_none() && self.talk.is_none() && self.edit.is_none() && !self.elsewhere();
        if !ready {
            return;
        }
        let Some(reply) = self.held.take() else { return };
        self.read_over = Some(Pause::Inactive);
        self.read(reply, now, fx);
    }

    // The Thread.

    fn looked(&mut self, look: Look, now: Instant, fx: &mut Vec<Effect>) {
        let moved = look.binding.as_ref() != Some(&self.binding);
        let gone = !look.facts.link_up || look.facts.over;
        let awaits_tool = look.facts.awaits_tool;
        let reviewing = self.ask_waits || look.facts.ask_waits;
        self.ask_waits = look.facts.ask_waits;
        let (sequence, label) = look.facts.changed_button.clone();
        let grant_changed = self.look.as_ref().is_some_and(|old| old.facts.lent_under != look.facts.lent_under);
        if grant_changed && self.guarding_work() {
            self.conversation.interrupted = self.sent.as_ref().map(|sent| sent.id);
        }
        if moved || gone || grant_changed {
            if let Some(sent) = &mut self.sent {
                sent.progress.interrupt();
            }
            self.forget_answers();
        }
        // Consume snapshots through dismissal so an old click cannot
        // be announced when the review closes.
        if reviewing && let Some(sent) = &mut self.sent {
            sent.progress.review(now);
            sent.progress.observe(sequence, None, &sent.text, now);
        }
        self.look = Some(look);
        // The yes that the window is lent under now: a talk that began under another is no order for the window, and a press that went under another, or for another Thread, is given up (`pressing`).
        self.window_moved(now);
        // Before the call's own pause is looked at: a Stop or another Go that came while the call stood still ends what would have gone by itself, as it does while the call listens.
        self.follow_the_tool_wait(now, fx);
        if matches!(self.phase, Phase::Paused(_)) {
            return;
        }
        if moved {
            // Never carried over: what was waited for belongs to the Thread that it was said to.
            if self.sent.take().is_some() {
                fx.push(Effect::Disarm);
                self.carried_back(now);
            }
            self.side = None;
            self.doubted = None;
            // The disarmed turn cannot finish and clear its first phrase. It must not delay the next reply.
            self.early = None;
            // What was said and answered belongs to the Thread that it was said in.
            self.latest = None;
            self.pause(Pause::Target, now, fx);
        } else if gone && self.edit.is_none() {
            // A message that is put together stays under the person's hands, and says what stops it from going. What was said in full is not taken away with the pause.
            self.keep_what_was_said_to_a_thread_out_of_reach(now);
            self.pause(Pause::Link, now, fx);
        } else if awaits_tool {
            let under = self.look.as_ref().and_then(|look| look.facts.lent_under.clone());
            if let Some(cap) = &mut self.cap
                && (!cap.words.is_empty() || !cap.before.is_empty())
            {
                cap.heard_awaiting(under.as_ref());
            }
            // The window is lent and the client has not the tool: a phrase that waits is held now, and goes by itself only when the client has the tool under this yes (`hold_what_waits_for_the_tool`).
            self.hold_what_waits_for_the_tool(now, fx);
        } else if !reviewing && self.guarding_work() {
            if let Some(sent) = &mut self.sent
                && sent.progress.observe(sequence, label.as_deref(), &sent.text, now)
                && let Some(title) = label
            {
                self.report_button(title, now, fx);
            }
        }
    }

    /// What a phrase that was held for the tool does at a look (`ToolWait`). The look says whether the window is still lent under the yes that the phrase was held under, and whether the client has the tool
    /// under it now. A Stop (no yes), another Go (another yes), another Thread, and kept words that are not the held ones any more end it, and the words stay kept for the person's press, which is what
    /// a pause of the call does too (`pause`). Where the yes is the same and the client has the tool, the phrase is sent again once, as the person's press would, and the Thread says no to it
    /// in its own words if it must: nothing is tried a second time by itself. While the client has not the tool, or the call is busy with something else, it waits as it is.
    fn follow_the_tool_wait(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let Some(wait) = &self.tool_wait else { return };
        let Some(look) = &self.look else { return };
        let still_kept = matches!(&self.kept, Some(Kept { text, why: KeptWhy::NotSent(Refusal::NotReady) }) if *text == wait.text);
        let same_thread = look.binding.as_ref() == Some(&self.binding);
        let same_yes = look.facts.lent_under.as_deref() == Some(wait.under.as_str());
        if !still_kept || !same_thread || !same_yes {
            self.tool_wait = None;
            return;
        }
        if look.facts.awaits_tool || self.phase != Phase::Idle || self.edit.is_some() {
            return;
        }
        let armed = wait.armed;
        self.tool_wait = None;
        self.resend(now, fx);
        // Words that went leave the call listening as it was; words that were refused stay kept, and the call stands by for the person, as it does for any refusal.
        if self.mode == Mode::HandsFree && self.kept.is_none() && self.phase == Phase::Sending {
            self.armed = armed;
        }
    }

    fn sent(&mut self, turn: TurnId, outcome: Submitted, now: Instant, fx: &mut Vec<Effect>) {
        if matches!(outcome, Submitted::Refused(_)) {
            self.conversation.refused(turn);
        }
        if self.side.as_ref().is_some_and(|side| side.id == turn) {
            return self.handed(outcome, now);
        }
        if self.doubted.as_ref().is_some_and(|(id, _)| *id == turn) {
            return self.settled_late(outcome, now);
        }
        if self.sent.as_ref().is_none_or(|sent| sent.id != turn) {
            self.ignored += 1;
            return;
        }
        match outcome {
            Submitted::Accepted => {
                self.carried = None;
                self.took(false, now)
            }
            Submitted::Refused(why) => {
                let text = self.sent.take().map(|sent| sent.text).unwrap_or_default();
                fx.push(Effect::Disarm);
                // A message that was put together goes back under the person's hands with the reason, and is not turned into words that did not go.
                if self.give_back(turn, &why, now) {
                    return;
                }
                if why != Refusal::Busy || !self.live_call() {
                    self.armed = false;
                }
                self.keep(text, KeptWhy::NotSent(why.clone()), Notice::NotSent(why), now);
                if self.phase == Phase::Sending {
                    self.rest(now, Duration::ZERO);
                }
            }
            Submitted::Uncertain => {
                let text = self.sent.as_ref().map(|sent| sent.text.clone()).unwrap_or_default();
                // It may have gone: the words are kept as they were sent, and are never brought back into a message that the person could send a second time by chance.
                self.carried = None;
                self.keep(text, KeptWhy::Uncertain, Notice::Uncertain, now);
                self.pause(Pause::Uncertain, now, fx);
            }
        }
    }

    /// The Thread has the message: it said so (`began` false), or it showed it as a turn (`began`).
    fn took(&mut self, began: bool, now: Instant) {
        let begin_within = self.cfg.timing.begin_within;
        let Some(sent) = self.sent.as_mut() else { return };
        if self.latest.as_ref().is_none_or(|latest| latest.id != sent.id) {
            self.latest = Some(Latest { id: sent.id, said: sent.text.clone(), reply: None });
        }
        if began {
            if !sent.began && sent.press.is_none()
                && let Some(look) = &self.look
                && look.facts.lent_under.is_some()
            {
                sent.progress.begin(look.facts.changed_button.0, now);
            }
            sent.began = true;
            sent.begin_by = None;
        } else if !sent.accepted {
            sent.accepted = true;
            sent.begin_by = (!sent.began).then_some(now + begin_within);
        }
        if matches!(self.phase, Phase::Sending | Phase::Paused(Pause::Uncertain)) {
            // A message that was said to have maybe gone is known to have gone.
            if matches!(self.kept, Some(Kept { why: KeptWhy::Uncertain, .. })) {
                self.kept = None;
                self.clear_sticky_notice();
            }
            // What the Thread tells late is no reason to go on for the Thread that the window shows: the call is tied to the one that it was begun with, and stands still for it until the window is back and the
            // person resumes it. A reply that comes in the meantime is put aside for it (`saw`), and nothing is said or listened for before.
            self.phase = if self.elsewhere() { Phase::Paused(Pause::Target) } else { Phase::Waiting };
        }
    }

    fn saw(&mut self, seen: Seen, now: Instant, fx: &mut Vec<Effect>) {
        let turn = match &seen {
            Seen::Took { turn, .. }
            | Seen::Asks { turn, .. }
            | Seen::Replied { turn, .. }
            | Seen::Ended { turn, .. }
            | Seen::Lost { turn, .. }
            | Seen::Early { turn, .. }
            | Seen::Withdrawn { turn } => *turn,
        };
        if self.sent.as_ref().is_none_or(|sent| sent.id != turn) {
            self.ignored += 1;
            return;
        }
        match seen {
            Seen::Took { .. } => self.took(true, now),
            Seen::Asks { open, .. } => {
                self.ask_waits = open;
                if let Some(sent) = &mut self.sent {
                    sent.progress.review(now);
                }
                if open {
                    self.take_floor(now, fx);
                }
            }
            Seen::Replied { text, .. } if self.conversation.interrupted == Some(turn) || self.already_reported(turn, &text) => {
                // Leave the microphone of the next phrase alone. The old turn is
                // still readable, including when a new grant has already been given.
                self.took(true, now);
                self.over_turn();
                self.early = None;
                if let Some(latest) = self.latest.as_mut() {
                    latest.reply = Some(clean::speakable(&text, self.cfg.most_spoken).text);
                }
                if self.phase == Phase::Waiting {
                    self.rest(now, Duration::ZERO);
                }
            }
            Seen::Replied { text, .. } => {
                let brief = self.guarding_work() && self.sent.as_ref().is_some_and(|s| s.progress.single_step());
                self.took(true, now);
                self.take_floor(now, fx);
                self.over_turn();
                let mut speakable = clean::speakable(&text, self.cfg.most_spoken);
                if brief {
                    clean::brief_click(&mut speakable);
                }
                if let Some(early) = self.early.take().filter(|early| early.turn == turn) {
                    self.leave_out_what_was_said(early, &mut speakable, now, fx);
                    if speakable.text.is_empty() {
                        // All of it was said before the end of the turn, or the person cut it short and asked for no more: nothing is read now, and the conversation stands where it is once nothing is said.
                        if !matches!(self.phase, Phase::Paused(why) if why != Pause::Uncertain) && self.talk.is_none() && self.cap.is_none() {
                            let wait = if self.live_call() { Duration::ZERO } else { self.cfg.timing.after_speech };
                            self.rest(now, wait);
                        }
                        return;
                    }
                }
                if matches!(self.phase, Phase::Paused(why) if why != Pause::Uncertain) || self.cap.is_some() || self.talk.is_some() {
                    // It is said when the person resumes, when the person has finished talking, or when what is being said is over (a sentence that they asked to hear the voice by, or what a helper
                    // had to tell), and not before: the voice never talks over the microphone, and never over itself. To a person who is in the app that the screen was handed to it is said now (`attend`).
                    self.held = Some(speakable);
                    self.read_where_attended(now, fx);
                } else {
                    self.read(speakable, now, fx);
                }
            }
            Seen::Ended { how, .. } => {
                self.took(true, now);
                self.over_turn();
                // A phrase of a reply that is still said, of a turn that was stopped or failed: nothing more is said, and what is said of it stops.
                self.drop_early(now, fx);
                self.tell(Notice::NoReply(how), now);
                // What a helper had to tell is still being said: the conversation stands where it is until that is over. So it does while the person is talking: the end of the turn that
                // they spoke over is no end of their talk, and the words of it go when the talk ends as any others do. Where the stage was reset here, the last words of that talk found
                // no stage to go from and were let go of, with the microphone still open.
                if !matches!(self.phase, Phase::Paused(why) if why != Pause::Uncertain) && self.talk.is_none() && self.cap.is_none() {
                    self.rest(now, Duration::ZERO);
                }
            }
            Seen::Lost { .. } => {
                self.over_turn();
                fx.push(Effect::Disarm);
                self.pause(Pause::ReplyLost, now, fx);
                self.early = None;
            }
            Seen::Early { ref text, .. } if self.conversation.interrupted == Some(turn) || self.already_reported(turn, text) => {}
            Seen::Early { .. } if self.ask_waits || self.early.as_ref().is_some_and(|e| e.cut)
                || self.sent.as_ref().is_some_and(|s| s.progress.defer_stream()) => {}
            Seen::Early { text, .. } => {
                self.take_floor(now, fx);
                self.say_first_phrase(turn, text, now, fx);
            }
            // A tool can replace a provisional answer. Keep a stop or a voice timeout in effect until this turn ends.
            Seen::Withdrawn { .. } => {
                if !self.early.as_ref().is_some_and(|early| early.cut) {
                    self.drop_early(now, fx);
                }
            }
        }
    }

    pub(super) fn stream_limit(&self) -> Option<usize> {
        // Push-to-talk also enables conversation controls. Keep its conservative
        // reply filter so provisional narration before a tool is not read aloud.
        (self.live_call() && self.look.as_ref().is_some_and(|look| look.facts.lent_under.is_none()))
            .then_some(self.cfg.most_spoken)
    }

    fn say_first_phrase(&mut self, turn: TurnId, phrase: String, now: Instant, fx: &mut Vec<Effect>) {
        if !self.is_ours() || phrase.is_empty() || phrase.chars().count() > self.cfg.most_spoken { return }
        if let Some(early) = &mut self.early {
            if early.turn == turn && !early.cut { early.queue.update(phrase); }
            return;
        }
        if self.phase != Phase::Waiting || self.cap.is_some() || self.talk.is_some() || self.held.is_some() || self.edit.is_some() {
            return;
        }
        let (queue, line) = if self.stream_limit().is_some() {
            let mut queue = super::stream::SentenceQueue::default();
            queue.update(phrase);
            let Some(line) = queue.next() else { return };
            (queue, line)
        } else {
            (super::stream::SentenceQueue::whole_phrase(&phrase), phrase)
        };
        self.say(line, Saying::Reply, now, fx);
        if let Some(speech) = self.talk.as_ref().map(|talk| talk.id) {
            self.early = Some(Early { turn, queue, speech, cut: false });
        }
    }

    pub(super) fn next_sentence(&self) -> Option<(SpeechId, &str)> {
        let early = self.early.as_ref()?;
        if early.cut || self.talk.as_ref()?.id != early.speech || self.sent.as_ref()?.progress.defer_stream() { return None }
        Some((early.speech, early.queue.peek()?))
    }

    fn continue_reply(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.phase != Phase::Waiting || self.talk.is_some() || self.cap.is_some() || self.ask_waits
            || self.held.is_some() || self.edit.is_some() || !self.is_ours() { return }
        let Some(early) = &mut self.early else { return };
        if early.cut || self.sent.as_ref().is_none_or(|s| s.id != early.turn || s.progress.defer_stream()) { return }
        let Some(line) = early.queue.next() else { return };
        let shown = early.queue.spoken().to_owned();
        self.say_shown(line, Some(shown), Saying::Reply, false, now, fx);
        if let (Some(early), Some(talk)) = (&mut self.early, &self.talk) { early.speech = talk.id; }
    }

    /// What was said of the reply ahead of the end of the turn is no longer to be said: what is still said of it stops, and the conversation stands where it was.
    fn drop_early(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let Some(early) = self.early.take() else { return };
        if self.talk.as_ref().is_some_and(|talk| talk.id == early.speech) {
            self.silence_quietly(now, fx);
            self.rest(now, self.cfg.timing.after_cut);
        }
    }

    /// The reply is told in full and its first phrase was said before: what is said now is what follows that phrase, once. Where the person cut the phrase short nothing is said of the reply by itself,
    /// and where the reply does not begin with the words that were said (the Thread worded it afresh) what is still said of them stops and the reply is said whole. The strip shows the reply whole.
    fn leave_out_what_was_said(&mut self, early: Early, reply: &mut clean::Speakable, now: Instant, fx: &mut Vec<Effect>) {
        let whole = reply.shown.clone().unwrap_or_else(|| reply.text.clone());
        if early.cut {
            reply.text.clear();
        } else if let Some(rest) = reply.text.strip_prefix(early.queue.spoken()) {
            reply.text = rest.trim_start().to_string();
            reply.shown = Some(whole.clone());
        } else if self.talk.as_ref().is_some_and(|talk| talk.id == early.speech) {
            self.silence_quietly(now, fx);
        }
        if let Some(latest) = self.latest.as_mut() {
            latest.reply = Some(whole);
        }
    }

    /// The turn that was waited for is over.
    fn over_turn(&mut self) {
        self.sent = None;
        self.carried = None;
        self.ask_waits = false;
        if self.phase == Phase::Paused(Pause::Uncertain) {
            self.kept = None;
            self.clear_sticky_notice();
        }
    }

    // Speaking.

    /// Keep the echo rule when a preview or a change of focus interrupts playback.
    fn replay(&self, talk: &Talk) -> clean::Speakable {
        let press_result = self.spoken.as_ref().is_some_and(|spoken| spoken.press_result);
        clean::Speakable { text: talk.text.clone(), cut: false, left_out: clean::LeftOut::default(), shown: None, press_result }
    }

    /// Says a reply, or says nothing of one that has nothing to read.
    fn read(&mut self, reply: clean::Speakable, now: Instant, fx: &mut Vec<Effect>) {
        if reply.text.is_empty() {
            self.tell(Notice::NothingToSay, now);
            self.rest(now, Duration::ZERO);
            return;
        }
        if reply.cut {
            self.tell(Notice::CutShort, now);
        }
        self.say_shown(reply.text, reply.shown, Saying::Reply, reply.press_result, now, fx);
    }

    /// Says `text` aloud, which is the voice's alone from here: the microphone is not opened over it and stays shut for a moment after, what it then hears of it is no one's words
    /// (`is_the_replys_own`, and `is_a_sentence_heard_back` for a sentence), and a reply that comes while it is said waits. `kind` is what it is.
    fn say(&mut self, text: String, kind: Saying, now: Instant, fx: &mut Vec<Effect>) {
        self.say_shown(text, None, kind, false, now, fx);
    }

    /// `say`, for the end of a reply whose first phrase was said before: the strip shows `shown`, the whole of the reply, and not only what is said now.
    fn say_shown(&mut self, text: String, shown: Option<String>, kind: Saying, press_result: bool, now: Instant, fx: &mut Vec<Effect>) {
        self.shut = None;
        self.conversation.speaker_tail = None;
        self.speeches += 1;
        let id = SpeechId::new(self.call, self.speeches);
        let t = &self.cfg.timing;
        let until = now + t.per_char * text.chars().count() as u32 + t.speech_slack;
        self.spoken = Some(Spoken { text: text.clone(), until: None, press_result, sample: kind == Saying::Sample });
        if kind == Saying::Reply {
            self.note_answer(shown.as_deref().unwrap_or(&text));
        }
        if kind == Saying::Reply
            && let Some(latest) = self.latest.as_mut()
        {
            latest.reply = Some(shown.unwrap_or_else(|| text.clone()));
        }
        // The duplex recognizer's echo reference belongs to one utterance.
        if let Some(watch) = self.watch.take() { fx.push(Effect::Unwatch(watch.id)); }
        fx.push(Effect::Speak { id, text: text.clone() });
        self.talk = Some(Talk { id, text, until, kind });
        self.phase = Phase::Speaking;
    }

    /// A helper of the Thread's agent has something to tell. It waits for a quiet moment (`speak_news`); where the conversation cannot say it, it is let go of, and the same event told
    /// again is no news (`key`). What the person is told is on the screen, in the Thread, as it always was: this is no more than the voice of it.
    fn announce(&mut self, key: u64, text: String, now: Instant) {
        if self.told.contains(&key) {
            return;
        }
        if self.told.len() == MOST_TOLD {
            self.told.pop_front();
        }
        self.told.push_back(key);
        let text = squeezed(&text);
        if text.is_empty() || self.muted || matches!(self.phase, Phase::Paused(_)) || !self.is_ours() {
            return;
        }
        if self.news.len() == MOST_NEWS {
            self.news.pop_front();
        }
        self.news.push_back(News { text, at: now });
    }

    /// Whether the window shows a Thread other than the one that the conversation was begun with.
    fn elsewhere(&self) -> bool {
        self.look.as_ref().is_some_and(|look| look.binding.as_ref() != Some(&self.binding))
    }

    /// Whether the Thread that was last looked at is the one that the conversation is held with, and is there to take what is said to it.
    fn is_ours(&self) -> bool {
        self.look.as_ref().is_some_and(|look| look.binding.as_ref() == Some(&self.binding) && look.facts.link_up && !look.facts.over)
    }

    /// The oldest of what the helpers had to tell is said once nothing else is going on; what went stale, or what the conversation can no longer stand behind, is let go of.
    fn speak_news(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.news.is_empty() {
            return;
        }
        if self.muted || matches!(self.phase, Phase::Paused(_) | Phase::Ended(_)) || !self.is_ours() {
            self.news.clear();
            return;
        }
        self.news.retain(|news| now.saturating_duration_since(news.at) < NEWS_STALE);
        // The voice is never over the microphone or over itself, a reply that waits goes first, and a message that is put together is the person's.
        let quiet = self.cap.is_none() && self.talk.is_none() && self.held.is_none() && self.edit.is_none();
        if !quiet || !matches!(self.phase, Phase::Idle | Phase::Waiting) {
            return;
        }
        if let Some(news) = self.news.pop_front() {
            self.say(news.text, Saying::Announce, now, fx);
        }
    }

    fn spoke(&mut self, id: SpeechId, how: Spoke, now: Instant) {
        let Some(kind) = self.talk.as_ref().filter(|talk| talk.id == id).map(|talk| talk.kind) else {
            self.ignored += 1;
            return;
        };
        self.heard_over(now);
        self.talk = None;
        if !matches!(how, Spoke::Finished)
            && let Some(early) = self.early.as_mut().filter(|e| e.speech == id) {
            early.cut = true;
        }
        if let Spoke::Failed(why) = &how {
            // A sentence that could not be said gave the room nothing to give back.
            if let Some(spoken) = &mut self.spoken {
                spoken.sample = false;
            }
            self.tell(Notice::NoVoice(why.clone()), now);
        }
        // Only isolated or actively processed playback can reopen immediately
        // on speakers. Keep the drain deadline across a late turn completion.
        let wait = if self.live_call() && kind != Saying::Sample && matches!(how, Spoke::Finished) {
            Duration::ZERO
        } else {
            self.cfg.timing.after_speech
        };
        self.rest(now, wait);
    }

    // The voice, heard on its own.

    /// Whether the voice may be heard now without taking anything from the person: what they are saying, the phrase that waits to go and the message that they put together are theirs, and
    /// are never given up for a sentence of the voice. A paused call stays silent until resume.
    pub fn can_sample(&self) -> bool {
        match self.phase {
            Phase::Idle | Phase::Waiting | Phase::Sending | Phase::Speaking => true,
            Phase::Paused(_) => false,
            // A microphone that is open and has heard nothing is only waiting (hands-free): it is let go of for the sentence, and opened again after it. Where the key is held, or words were
            // heard, it is the person's.
            Phase::Listening => self.cap.as_ref().is_some_and(|cap| !cap.held && cap.words.trim().is_empty()),
            Phase::Finalizing | Phase::Pending | Phase::Editing | Phase::Ended(_) => false,
        }
    }

    /// Whether a sentence that the person asked to hear the voice by is being said now.
    fn sampling(&self) -> bool {
        self.talk.as_ref().is_some_and(|talk| talk.kind == Saying::Sample)
    }

    /// Whether `id` is that sentence: the one speech that is said by the chosen voice whatever its language, and no other that is asked for in the same breath (a reply that is read again).
    pub fn says_a_sample(&self, id: SpeechId) -> bool {
        self.talk.as_ref().is_some_and(|talk| talk.id == id && talk.kind == Saying::Sample)
    }

    /// A rejected preview never reached the device. Even the full reply echo
    /// check can match a short sentence when Unicode splits it into many words.
    pub(super) fn sample_refused(&mut self, id: SpeechId) {
        if self.says_a_sample(id) {
            self.spoken = None;
        }
    }

    /// Whether `id` is the reply of the agent that is said.
    pub fn says_a_reply(&self, id: SpeechId) -> bool {
        self.talk.as_ref().is_some_and(|talk| talk.id == id && talk.kind == Saying::Reply)
    }

    /// Whether a talk is open: a microphone listens, or its last words are waited for.
    pub fn has_a_talk(&self) -> bool {
        self.cap.is_some()
    }

    /// When the last words of the open talk were told, where it has any: the end of what the person said, for the numbers of a turn (`pace`). Under a key it is the moment that the key was let go.
    pub fn spoke_until(&self) -> Option<Instant> {
        let cap = self.cap.as_ref().filter(|cap| !cap.words.is_empty())?;
        Some(match cap.stopped {
            Some(at) if self.mode == Mode::PushToTalk => at,
            _ => cap.words_at,
        })
    }

    /// One sentence is said as a reply is, so that the microphone is shut while it is said and its echo is not taken for the person. It is no reply: nothing is sent, nothing waits for
    /// it, and a reply that comes while it is said waits for it (`saw`). A reply that was being read is read again from its start when the sentence is over, and a microphone that waited
    /// for the person listens again. What a helper had to tell, if that is what was being said, is let go of: it is on the screen, and it is not said late.
    fn sample(&mut self, text: String, now: Instant, fx: &mut Vec<Effect>) {
        let words = squeezed(&text);
        if words.is_empty() {
            return;
        }
        if !self.can_sample() {
            self.tell(Notice::SampleWaits, now);
            return;
        }
        match self.phase {
            Phase::Speaking => {
                if let Some(talk) = self.talk.as_ref().filter(|talk| talk.kind == Saying::Reply)
                    && self.held.is_none()
                {
                    // A phrase of a reply that is still told is not put aside: the reply is read whole when it is told.
                    if self.early.as_ref().is_some_and(|early| early.speech == talk.id) {
                        self.early = None;
                    } else {
                        self.held = Some(self.replay(talk));
                    }
                }
                self.silence_quietly(now, fx);
            }
            Phase::Listening => self.drop_capture(fx),
            _ => {}
        }
        self.say(words, Saying::Sample, now, fx);
    }

    /// Whether what was heard is the reply that was said, and still near enough to it to be its echo and no one's words.
    fn is_the_replys_own(&self, text: &str, now: Instant) -> bool {
        match &self.spoken {
            Some(Spoken { text: spoken, until, .. }) => until.is_none_or(|until| now <= until) && echo::is_echo(text, spoken),
            None => false,
        }
    }

    /// Short local answers can come straight back when a hands-free call reopens.
    fn is_a_sentence_heard_back(&self, text: &str, now: Instant) -> bool {
        let Some(spoken) = &self.spoken else { return false };
        if self.mode != Mode::HandsFree || spoken.until.is_some_and(|until| now > until) {
            return false;
        }
        // A short fragment may be all that survived a speaker buffer drain.
        // Bound this stricter comparison so later legitimate answers still work.
        (self.conversation.speaker_tail.is_some_and(|until| now <= until + Duration::from_secs(3))
            && echo::fragment(text, &spoken.text))
            || (spoken.sample && echo::is_sentence_echo(text, &spoken.text))
            || ((spoken.press_result || self.conversation.enabled) && echo::is_press_echo(text, &spoken.text))
    }

    /// The voice is stopped by the person: it stops and the microphone waits a moment less than after a reply that was said to its end.
    fn silence(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        // A stop and a push-to-talk press both end a voice sample. Its suspended reply stays in the Thread,
        // but must neither play over the next phrase nor make the conversation treat that phrase as busy.
        if self.sampling() {
            self.held = None;
        }
        // What a helper had to tell, or a sentence that the person asked to hear the voice by, and the person cut short is not followed by what waits of the helpers' at once: it is all on the
        // screen, and the person asked for quiet.
        if self.talk.as_ref().is_some_and(|talk| talk.kind != Saying::Reply) {
            self.news.clear();
        }
        self.cut_voice(now, fx);
        self.rest(now, self.cfg.timing.after_cut);
    }

    /// The person stopped the first phrase. If the turn ended before the sound did, the rest is already waiting in held instead of early.
    /// Drop only that continuation. A separate reply that arrived during an announcement still belongs to the person.
    fn cut_voice(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.talk.as_ref().is_some_and(|talk| talk.kind == Saying::Reply) && self.held.as_ref().is_some_and(|reply| reply.shown.is_some()) {
            self.held = None;
        }
        self.silence_quietly(now, fx);
    }

    fn silence_quietly(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.talk.is_some() { self.heard_over(now); }
        if let Some(talk) = self.talk.take() {
            // The first phrase of a reply that was said ahead of its end and is cut short here is not made up for with the rest of the reply.
            if let Some(early) = self.early.as_mut().filter(|early| early.speech == talk.id) {
                early.cut = true;
            }
            fx.push(Effect::Silence(talk.id));
        }
    }

    /// The reply is no longer said: from now on what is heard is looked at for it.
    fn heard_over(&mut self, now: Instant) {
        let protected = self.sound.route.isolated()
            || self.sound.processing == super::barge::Processing::On
            || (self.measuring_speakers() && matches!(self.cut_in(), super::barge::CutIn::On(super::barge::Way::Cancelled)));
        if let Some(spoken) = &mut self.spoken {
            // A failed route reading is still an audio session. Only a
            // confirmed isolated or echo-cancelled path can skip the drain.
            let room = self.conversation.sound_observed || !self.cfg.interrupt_by_voice;
            self.conversation.speaker_tail = (self.conversation.enabled && room && !protected)
                .then(|| now + self.cfg.timing.after_speech.max(Duration::from_millis(350)));
            spoken.until = Some(now + self.cfg.timing.echo_window);
        }
    }

    // Sending.

    /// Hands words that were said to the Thread, when it takes them.
    fn commit(&mut self, text: String, now: Instant, fx: &mut Vec<Effect>) {
        self.commit_heard(text, false, None, None, now, fx);
    }

    /// `commit` for words that were said in a talk: `heard_without_tool` says that some of them were heard while the window was lent and the client of the agent had not the tool, and `heard_under` the
    /// one yes that the window was lent under all that time (`Cap::heard_under`). Such words go only inside that Go: where the client has the tool by now and the window is lent under the same yes
    /// still. After a Stop, another Go, or a talk that was heard under two yes, they are kept for the person. Where the client has not the tool yet they are kept too, and go by themselves when it
    /// has (`follow_the_tool_wait`). `window` is the one yes that the window was lent under from the first sound of the talk to its last words, and none where it was lent under none, or under another
    /// by the end (`Cap::lent_from`): words that are the one order to press a button go to the host only under it (`press_in`).
    fn commit_heard(&mut self, text: String, heard_without_tool: bool, heard_under: Option<String>, window: Option<String>, now: Instant, fx: &mut Vec<Effect>) {
        self.tool_wait = None;
        // What goes is what the message hands over (`Message::to_send`): the blank lines at its ends and the blanks after its last word are taken off, and nothing inside it is changed, the
        // indentation of its first line too. The words that were said are one line already (`words`, `said`).
        let text = Message::of(&text).to_send();
        if text.is_empty() {
            self.tell(Notice::HeardNothing, now);
            self.rest(now, Duration::ZERO);
            return;
        }
        if self.is_the_replys_own(&text, now) || self.is_a_sentence_heard_back(&text, now) {
            self.tell(Notice::Echo, now);
            self.rest(now, Duration::ZERO);
            return;
        }
        // What was said before for an agent at work and was not handed over is the first half of what is said now: both are the person's, in the order they came, and neither is lost or changed
        // (a message that was kept keeps its lines, and the words go on after its last).
        let text = match &self.kept {
            Some(Kept { text: before, why: KeptWhy::NotSent(Refusal::Busy) }) => format!("{before} {text}"),
            _ => text,
        };
        let Some(look) = self.look.clone() else {
            // The window has not said what the Thread is: nothing is handed to a Thread that is not known.
            self.keep(text, KeptWhy::NotSent(Refusal::Target), Notice::NotSent(Refusal::Target), now);
            self.armed = false;
            self.rest(now, Duration::ZERO);
            return;
        };
        if look.binding.as_ref() != Some(&self.binding) {
            self.keep(text, KeptWhy::NotSent(Refusal::Target), Notice::NotSent(Refusal::Target), now);
            self.pause(Pause::Target, now, fx);
            return;
        }
        let inside = heard_under.is_some() && heard_under == look.facts.lent_under;
        let delivery = if self.live_call() {
            super::thread::live_delivery(&look.facts, &text)
        } else {
            verdict(&look.facts, &text).map(|_| Delivery::Turn)
        };
        let ready = delivery.and_then(|way| if heard_without_tool && !inside { Err(Refusal::NotReady) } else { Ok(way) });
        if let Err(why) = ready {
            let armed = self.armed;
            let wait = heard_under
                .filter(|under| why == Refusal::NotReady && heard_without_tool && look.facts.awaits_tool && look.facts.lent_under.as_ref() == Some(under))
                .map(|under| ToolWait { text: text.clone(), under, armed });
            self.keep(text, KeptWhy::NotSent(why.clone()), Notice::NotSent(why), now);
            self.tool_wait = wait;
            self.armed = false;
            self.rest(now, Duration::ZERO);
            return;
        }
        if ready == Ok(Delivery::Steer) && self.side.is_none() {
            // Keep the tap on the original turn for native steering. Interrupt-and-send
            // replaces it with a new tracked turn, so late replies cannot take the floor.
            if !look.facts.at_work.steers && self.sent.take().is_some() {
                self.early = None;
                fx.push(Effect::Disarm);
            }
            self.held = None;
            self.conversation.interrupted = None;
            self.rest(now, Duration::ZERO);
            return self.hand_over(text, Delivery::Steer, now, fx);
        }
        // A message of this conversation is still waited for, or words that went beside the turn have not been answered for: nothing else goes as a turn of its own beside it, and the words wait
        // for the person.
        if self.sent.is_some() || self.side.is_some() {
            self.keep(text, KeptWhy::NotSent(Refusal::Busy), Notice::NotSent(Refusal::Busy), now);
            self.armed = false;
            self.rest(now, Duration::ZERO);
            return;
        }
        // The one spoken order that the host carries out and the model is not asked about (`pressing`): decided here, before anything goes and while what was kept is still known, and never undone once it has gone.
        let press = self.press_in(&text, &look, window.as_ref(), heard_without_tool);
        self.kept = None;
        self.clear_sticky_notice();
        self.turns += 1;
        let id = TurnId::new(self.call, self.turns);
        self.sent = Some(Sent { progress: Default::default(), id, text: text.clone(), at: now, accepted: false, began: false, begin_by: None, press: press.clone() });
        self.held = None;
        self.phase = Phase::Sending;
        match press {
            Some(press) => {
                // Nothing is handed to the Thread, so nothing is waited for from it: the turn stands as taken and is over when the host says what the press came to.
                self.took(true, now);
                fx.push(Effect::Press { turn: id, text, press });
            }
            None => {
                if self.live_call() { self.conversation.dispatched(id, &text, now); }
                fx.push(Effect::Submit { turn: id, text });
            }
        }
    }

    /// The person asked for the words that were kept to wait behind the turn that is at work, or to go into it. Nothing happens that was not offered: the verdict is asked again with
    /// what the Thread is now, and a Thread that is free by now takes them as a turn of their own.
    fn deliver(&mut self, by: Delivery, now: Instant, fx: &mut Vec<Effect>) {
        let Some(kept) = self.kept.clone() else { return };
        // One hand-over is out at a time, and only words that were kept for the turn at work have a place beside it.
        if !matches!(kept.why, KeptWhy::NotSent(Refusal::Busy)) || self.side.is_some() || !matches!(self.phase, Phase::Idle | Phase::Waiting) {
            return;
        }
        let Some(look) = self.look.clone() else { return };
        if look.binding.as_ref() != Some(&self.binding) {
            return;
        }
        let way = match verdict_by(&look.facts, &kept.text, by) {
            Ok(way) => way,
            // A question that waits is answered on the screen and passes by itself. The words stay kept for the turn that is at work, as they were, so that the places it offers are back when the
            // question is answered; the person is only told why nothing went.
            Err(Refusal::AskWaits) => {
                self.tell(Notice::Cannot(Refusal::AskWaits), now);
                return;
            }
            Err(why) => {
                self.keep(kept.text, KeptWhy::NotSent(why.clone()), Notice::NotSent(why), now);
                return;
            }
        };
        self.hand_over(kept.text, way, now, fx);
    }

    fn hand_over(&mut self, text: String, way: Delivery, now: Instant, fx: &mut Vec<Effect>) {
        // Keep tracking an earlier message until its turn finishes.
        let tracked = self.sent.is_none();
        if way == Delivery::Turn && !tracked {
            return;
        }
        self.kept = None;
        self.clear_sticky_notice();
        self.turns += 1;
        let id = TurnId::new(self.call, self.turns);
        if tracked {
            self.sent = Some(Sent { progress: Default::default(), id, text: text.clone(), at: now, accepted: false, began: false, begin_by: None, press: None });
            self.held = None;
            self.phase = Phase::Sending;
        } else {
            self.side = Some(Side { id, text: text.clone(), at: now });
        }
        if self.live_call() { self.conversation.dispatched(id, &text, now); }
        fx.push(match way {
            Delivery::Turn => Effect::Submit { turn: id, text },
            delivery => Effect::HandOver { turn: id, text, delivery, tracked },
        });
    }

    /// What the Thread said of the words that were handed over beside a turn: they are in the Thread, or they are kept again, and a doubt is never settled by sending them again.
    fn handed(&mut self, outcome: Submitted, now: Instant) {
        let Some(side) = self.side.take() else { return };
        match outcome {
            Submitted::Accepted => {}
            Submitted::Refused(why) => self.keep(side.text, KeptWhy::NotSent(why.clone()), Notice::NotSent(why), now),
            Submitted::Uncertain => self.keep(side.text, KeptWhy::Uncertain, Notice::Uncertain, now),
        }
    }

    /// The Thread answers, late, for words that went beside a turn and were given up as a doubt: it knows now, and the doubt is settled the way it says, once. Words that the person has let
    /// go of or replaced by others in the meantime have nothing here to settle.
    fn settled_late(&mut self, outcome: Submitted, now: Instant) {
        let Some((_, text)) = self.doubted.take() else { return };
        if !matches!(&self.kept, Some(Kept { text: kept, why: KeptWhy::Uncertain }) if *kept == text) {
            return;
        }
        match outcome {
            Submitted::Accepted => {
                self.kept = None;
                self.clear_sticky_notice();
            }
            Submitted::Refused(why) => self.keep(text, KeptWhy::NotSent(why.clone()), Notice::NotSent(why), now),
            Submitted::Uncertain => {}
        }
    }

    /// A reply that came while the person was talking is said once the talk is over.
    fn settle(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.cap.is_none() && self.phase == Phase::Idle && self.held.is_some() {
            if let Some(held) = self.held.take() {
                self.read(held, now, fx);
            }
        }
        if self.early.is_some() { self.continue_reply(now, fx); }
        self.speak_news(now, fx);
    }

    fn keep(&mut self, text: String, why: KeptWhy, notice: Notice, now: Instant) {
        self.kept = Some(Kept { text, why });
        self.tell(notice, now);
    }

    // Time.

    fn tick(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let t = self.cfg.timing.clone();
        if self.notice.as_ref().is_some_and(|(_, until)| until.is_some_and(|until| now >= until)) {
            self.notice = None;
        }
        #[cfg(target_os = "macos")]
        self.realtime_tick(now, fx);
        self.conversation_tick(now, fx);
        self.report_wait(now, fx);
        self.watch_starved(now, fx);
        self.adopted_silent(now);
        let unanswered = self.side.as_ref().filter(|side| now.saturating_duration_since(side.at) >= t.send_within).map(|side| (side.id, side.text.clone()));
        if let Some(doubt) = unanswered {
            // The window did not say whether the words that went beside the turn were taken: they may have been, and they are not sent again. An answer that comes late still settles it.
            self.handed(Submitted::Uncertain, now);
            self.doubted = Some(doubt);
        }
        match self.phase {
            Phase::Idle => {
                if self.reopen_at.is_some_and(|at| now >= at) && self.can_listen() {
                    self.open(false, now, fx);
                }
            }
            Phase::Listening => {
                // A tick follows the microphone poll. Drain even an apparently empty recognizer so its late words stay with the old capture.
                if self.drain_for_handoff(now) {
                    return self.finalize(now, fx);
                }
                let Some(cap) = &self.cap else { return };
                let age = now.saturating_duration_since(cap.opened);
                let quiet = now.saturating_duration_since(cap.words_at);
                let spoke = !cap.words.is_empty();
                let held = cap.held;
                let local = self.local_segment();
                // Avoid reclassifying the utterance on every microphone beat.
                let (endpoint, grace) = if spoke && self.mode == Mode::HandsFree && quiet >= CONTROL_QUIET.min(t.end_of_speech) {
                    if cap.before.is_empty() { self.endpoint(&cap.words) } else { self.endpoint(&joined(&cap.before, &cap.words)) }
                } else { (t.end_of_speech, t.grace) };
                if self.mode == Mode::PushToTalk {
                    // The recognizer ends a talk at about a minute: the person is not made to hold the key past it.
                    if held && age >= t.longest {
                        self.finalize(now, fx);
                    }
                } else if age >= t.longest {
                    self.finalize(now, fx);
                } else if spoke && quiet >= endpoint
                    && (local || !self.sound_holds_the_end(now))
                {
                    // The quiet that ended the phrase is inside its grace period, which is counted from the last words (`Cap::goes_at`).
                    if let Some(cap) = self.cap.as_mut() {
                        // The local VAD already measured silence. UI meter
                        // delivery can lag and must not start another timer.
                        let due = if local { (cap.words_at + grace).max(now) } else { cap.goes_at(now, grace) };
                        if due == now {
                            return self.finalize(now, fx);
                        }
                        cap.grace = Some((due, cap.words.clone()));
                    }
                    self.phase = Phase::Pending;
                } else if !spoke && self.listening_since.is_some_and(|since| now.saturating_duration_since(since) >= t.silence_limit) {
                    // Leave the running recognizer alone between spoken orders. It still has its ordinary longest duration.
                    if self.cap.as_ref().is_some_and(|cap| self.quiet_between_turns(cap, now)) {
                        return;
                    }
                    let open = self.listening_since.map_or(Duration::ZERO, |since| now.saturating_duration_since(since));
                    let notice = self.stretch.without_speech(open);
                    self.drop_capture(fx);
                    self.armed = false;
                    self.tell(notice, now);
                    self.rest(now, Duration::ZERO);
                }
            }
            Phase::Pending => {
                // A person who speaks while the phrase waits to go puts its end off: what the recognizer has not made words of yet is not cut (`goes_on`).
                if !self.local_segment() { self.put_off_by_sound(now); }
                let Some(cap) = &self.cap else { return };
                if cap.grace.as_ref().is_some_and(|(at, _)| now >= *at) {
                    if cap.over {
                        self.finished(now, fx);
                    } else if self.nothing_more_was_said() {
                        // The recognizer that was begun after a phrase that was said in full heard nothing of its own: the phrase is the talk, and there are no last words to ask for.
                        self.settle_on_what_was_heard();
                        self.finished(now, fx);
                    } else {
                        self.finalize(now, fx);
                    }
                }
            }
            Phase::Finalizing => {
                let Some(cap) = &self.cap else { return };
                if cap.stopped.is_some_and(|at| now.saturating_duration_since(at) >= t.finalize) {
                    // What the recognizers before this one said in full is the talk, and goes (`held`).
                    if self.timed_out_with_words_before(now, fx) {
                        return;
                    }
                    // The recognizer did not give its last words: what it had is partial and is not sent, but it is not lost either: it is kept as text to write over (`keep_what_was_heard`).
                    self.keep_what_was_heard();
                    self.drop_capture(fx);
                    self.tell(Notice::DidNotFinish, now);
                    self.armed = false;
                    self.rest(now, Duration::ZERO);
                }
            }
            Phase::Sending => {
                if self.sent.as_ref().is_some_and(|sent| now.saturating_duration_since(sent.at) >= t.send_within) {
                    // The window did not say. It is not known whether the words went, and they are not sent again.
                    let text = self.sent.as_ref().map(|sent| sent.text.clone()).unwrap_or_default();
                    self.keep(text, KeptWhy::Uncertain, Notice::Uncertain, now);
                    self.pause(Pause::Uncertain, now, fx);
                }
            }
            Phase::Waiting => {
                self.listen_during_work(now, fx);
                // A press that nothing has told of for this long is not waited for for ever: the window says "not confirmed" long before (`Shell::call_presses_over`), and this is for a window that does not. The
                // press is given up and nothing is claimed of it; the call listens again.
                if self.press_overdue(now) {
                    self.cancel_press();
                    self.rest(now, Duration::ZERO);
                    return;
                }
                if self.sent.as_ref().and_then(|sent| sent.begin_by).is_some_and(|by| now >= by) {
                    // Taken, and never shown as a turn: the same doubt.
                    let text = self.sent.as_ref().map(|sent| sent.text.clone()).unwrap_or_default();
                    if let Some(sent) = &mut self.sent {
                        sent.begin_by = None;
                    }
                    self.keep(text, KeptWhy::Uncertain, Notice::Uncertain, now);
                    self.pause(Pause::Uncertain, now, fx);
                }
            }
            Phase::Speaking => {
                if self.talk.as_ref().is_some_and(|talk| now >= talk.until) {
                    // A voice that does not say that it is done is let go of.
                    self.silence_quietly(now, fx);
                    self.rest(now, t.after_cut);
                }
            }
            Phase::Editing => self.editing_tick(now, fx),
            Phase::Paused(_) => {
                // A sentence of the voice said over a pause that its voice never says it is done with is let go of, as a reply's is.
                if self.talk.as_ref().is_some_and(|talk| talk.kind == Saying::Sample && now >= talk.until) {
                    self.silence_quietly(now, fx);
                }
            }
            Phase::Ended(_) => {}
        }
    }

    // Small things.

    /// Whether a talk could be begun now.
    fn can_listen(&self) -> bool {
        self.armed
            && !self.sampling()
            && (self.focus || self.live_call())
            && !self.muted
            && !self.mic_taken
            // Words that wait for the person are theirs to settle before anything is listened over them; words that were only partly heard when a microphone went are kept to be written over, and
            // what is said next takes their place, so that a call that is resumed listens again (`commit`).
            && self.kept.as_ref().is_none_or(|kept| kept.why == KeptWhy::Partial)
            && self.look.as_ref().is_some_and(|look| look.binding.as_ref() == Some(&self.binding) && !self.ask_waits
                && listen_verdict(&look.facts).is_ok())
    }

    /// Where the conversation stands when nothing is going on. Hands-free listens again after `wait`, if it is on.
    fn rest(&mut self, now: Instant, wait: Duration) {
        // A reply that was read to a person in the app that the screen was handed to leaves the call standing still as it was: nothing is listened to after it and it is not gone on with by itself. A person
        // who asked it to go on meanwhile (`armed`) has it listen as any call does.
        if let Some(why) = self.read_over.take()
            && self.mode == Mode::HandsFree
            && !self.armed
        {
            self.phase = Phase::Paused(why);
            self.listening_since = None;
            self.reopen_at = None;
            return;
        }
        // A sentence of the voice that is still said keeps the stage of speaking until it is over: the microphone stays shut (`sample`).
        if self.sampling() {
            self.phase = Phase::Speaking;
            return;
        }
        // A message that is put together is where the conversation stands, and nothing opens the microphone by itself.
        if self.edit.is_some() {
            self.phase = Phase::Editing;
            self.listening_since = None;
            self.reopen_at = None;
            return;
        }
        // A message of the conversation that the agent is still at work on is still waited for: a follow-up that was said, kept or dropped does not end that.
        self.phase = match &self.sent {
            Some(sent) if sent.accepted || sent.began => Phase::Waiting,
            Some(_) => Phase::Sending,
            None => Phase::Idle,
        };
        self.listening_since = None;
        self.reopen_at = self.armed.then_some(now + wait);
    }

    fn tell(&mut self, notice: Notice, now: Instant) {
        // Words that were kept wait for the person, and so does a microphone that gave nothing to hear: what to do about it is not taken away after a few seconds. The next talk clears it.
        let sticky = matches!(notice, Notice::NotSent(_) | Notice::Uncertain | Notice::NoSound | Notice::Faint);
        let until = (!sticky).then_some(now + self.cfg.timing.notice);
        self.notice = Some((notice, until));
    }

    /// The notice of words that were kept goes with them.
    fn clear_sticky_notice(&mut self) {
        if matches!(self.notice, Some((Notice::NotSent(_) | Notice::Uncertain, _))) {
            self.notice = None;
        }
    }
}

/// Words as the recognizer gave them, on one line.
fn squeezed(words: &str) -> String {
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod live_voice_tests {
    use super::*;
    use super::super::barge::Processing;
    use super::super::ids::Agent;

    fn live(now: Instant) -> Machine {
        let binding = Binding { thread: 7, host: String::new(), agent: Agent::Codex, account: String::new(), generation: 1 };
        let mut m = Machine::new(Call::next(), binding.clone(), Config { hands_free: true, ..Default::default() }, now);
        m.conversation(0, "");
        m.step(Input::Look(Look { binding: Some(binding), facts: Facts::open() }), now);
        m.step(Input::Listen, now);
        m
    }

    #[test]
    fn the_replay_window_includes_steers_but_never_extends_on_a_duplicate() {
        let now = Instant::now();
        let mut call = conversation::Conversation::default();
        let id = Call::next();
        let first = TurnId::new(id, 1);
        let steer = TurnId::new(id, 2);
        call.dispatched(first, "Привет!", now);
        call.dispatched(steer, "Check the logs", now + Duration::from_secs(1));
        let later = now + Duration::from_secs(4);
        assert!(call.duplicate(" ПРИВЕТ. ", later));
        assert!(call.duplicate("check   the logs.", later));
        assert!(!call.duplicate("Привет, есть вопрос", later));
        assert!(!call.duplicate("Привет", now + Duration::from_secs(5)));
        call.refused(steer);
        assert!(!call.duplicate("Check the logs", now + Duration::from_secs(5)));
    }

    #[test]
    fn russian_final_ends_the_call_even_when_it_also_means_stop() {
        for command in ["Завершай!", "Хватит.", "Finish call"] {
            let now = Instant::now();
            let mut m = live(now);
            let capture = m.open_capture().unwrap();
            let fx = m.step(Input::Heard { capture, heard: Heard::Said(command.into()) }, now);
            assert_eq!(m.phase(), Phase::Ended(End::Person));
            assert!(!fx.iter().any(|e| matches!(e, Effect::HandOver { .. } | Effect::Submit { .. })));
        }
    }

    #[test]
    fn a_new_capture_cannot_steer_the_greeting_back_into_its_own_turn() {
        let now = Instant::now();
        let mut m = live(now);
        let id = m.open_capture().unwrap();
        m.step(Input::Heard { capture: id, heard: Heard::Said("Привет!".into()) }, now);
        let at = now + Duration::from_secs(2);
        m.step(Input::Tick, at);
        let turn = m.sent.as_ref().unwrap().id;
        m.step(Input::Saw(Seen::Took { turn, queued: false }), at);
        m.look.as_mut().unwrap().facts.working = true;
        let next = at + Duration::from_millis(500);
        m.step(Input::Tick, next);
        let capture = m.open_capture().unwrap();
        assert_ne!(id, capture);
        let fx = m.step(Input::Heard { capture, heard: Heard::Said("ПРИВЕТ.".into()) }, next);
        assert!(!fx.iter().any(|e| matches!(e, Effect::HandOver { .. } | Effect::Submit { .. } | Effect::Disarm)));
        assert_eq!(m.sent.as_ref().unwrap().id, turn);
        assert_eq!(m.phase(), Phase::Waiting);
    }

    #[test]
    fn unprocessed_speakers_drain_before_capture_and_reject_short_playback() {
        let now = Instant::now();
        let mut m = live(now);
        m.step(Input::Sound(Sound { route: Route::Speakers, processing: Processing::Off, watch: false }), now);
        m.take_floor(now, &mut Vec::new());
        m.say("Привет! Слушаю вас.".into(), Saying::Reply, now, &mut Vec::new());
        let speech = m.talk.as_ref().unwrap().id;
        m.step(Input::Spoke { speech, how: Spoke::Finished }, now);
        m.step(Input::Tick, now);
        assert!(m.open_capture().is_none());
        let next = now + Duration::from_millis(500);
        m.step(Input::Tick, next);
        let capture = m.open_capture().unwrap();
        assert!(m.playback_copy(capture, "Слушаю вас", next));
        assert!(!m.playback_copy(capture, "Слушаю вас, проверь файл", next));
        m.step(Input::Heard { capture, heard: Heard::Said("Привет".into()) }, next);
        m.step(Input::Tick, next + Duration::from_secs(2));
        assert!(m.sent.is_none());
    }
}
