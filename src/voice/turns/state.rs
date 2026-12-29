//! What a conversation can be, how it is set, and what it says of itself.

use super::barge::{CutIn, PROVEN, Platform, Proven, offered};
use super::ids::{Binding, Call};
use super::onset::Tuning;
use std::time::Duration;

/// How the person talks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The microphone is open while a key is held, and the words go when it is let go. The way a conversation begins.
    PushToTalk,
    /// The microphone opens by itself between replies, and the words go after a pause that can be cancelled. Only where the person switched it on.
    HandsFree,
}

/// Where a conversation stands. Ten states, and only one at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Nothing is being said, sent or waited for.
    Idle,
    /// The microphone is open for the person's words.
    Listening,
    /// The person has done (the key is up, or the pause ran out) and the recognizer is asked for its last words.
    Finalizing,
    /// Hands-free: the person has stopped talking. What was said is shown and goes when the grace period ends, unless it is cancelled or the
    /// person goes on.
    Pending,
    /// The words are with the Thread, which has not yet said that it took them.
    Sending,
    /// The agent is at work on the message and its reply is waited for.
    Waiting,
    /// The reply is said aloud.
    Speaking,
    /// Nothing is heard, sent or said until the person resumes it.
    Paused(Pause),
    /// Over. It cannot be resumed.
    Ended(End),
    /// The person puts the message together themselves: what is said, typed and pasted is one text, and nothing goes until they send it.
    Editing,
}

/// Why a conversation stands still.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pause {
    /// The person paused it.
    Person,
    /// The window is not the one in front, or the screen is locked.
    Inactive,
    /// The Mac went to sleep.
    Sleep,
    /// The Thread, the agent, the account or the session of the agent is not what the conversation was begun with. It is never moved: it can only
    /// be resumed once the same one is back, or ended.
    Target,
    /// The agent cannot be reached or is over.
    Link,
    /// The system does not let Cursio listen (any more).
    Permission,
    /// The words may or may not have gone. Nothing is sent again until the person says so.
    Uncertain,
    /// The reply to the message can no longer be told from the rest (the Thread was cleared, told again or cut).
    ReplyLost,
    /// The microphone is gone or cannot be opened.
    Device,
}

/// Why a conversation is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Person,
    /// The Thread was closed.
    ThreadClosed,
    /// The app is quitting.
    Quit,
}

/// What a conversation tells the person for a moment, or until they act on it. The words are the window's: nothing here is worded.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    /// The system is asking whether Cursio may listen; the key has to be pressed again after the answer.
    AccessAsked,
    /// The system's answer was yes.
    AccessGiven,
    /// The recognizer heard no words.
    HeardNothing,
    /// The key was let go before there was time to say anything.
    TooShort,
    /// The recognizer did not give its last words in time: what it had was not sent, and where no message is put together it is kept as text to write over (`KeptWhy::Partial`).
    DidNotFinish,
    /// Hands-free gave up for want of anything said.
    Silence,
    /// The microphone or the recognizer failed, in the words that it has.
    Failed(String),
    /// The words were not sent, and why. They are kept (`Snapshot::kept`).
    NotSent(Refusal),
    /// The words may or may not have gone (`Snapshot::kept`).
    Uncertain,
    /// What the microphone heard was the speaker's own voice, and was let go.
    Echo,
    /// The reply held nothing that is read aloud (only code, a table or a log): it is on the screen.
    NothingToSay,
    /// The reply is longer than what is read aloud: the rest is on the screen.
    CutShort,
    /// The reply is shown and not read: no voice could be had, and why.
    NoVoice(NoVoice),
    /// The conversation ended its turn with no reply to read: the agent was stopped or failed.
    NoReply(How),
    /// Another part of the app has the microphone.
    MicTaken,
    /// The window lost the focus while the key was held: what was said was dropped.
    FocusLost,
    /// Hands-free was asked for and the person has not switched it on.
    HandsFreeOff,
    /// Nothing is listened to, because what is said could not be sent: the Thread would refuse it for this reason. A question of the agent that
    /// waits on the screen is one of them: what is said does not answer it.
    Cannot(Refusal),
    /// The microphone gave no sound while the talk was open: nothing came from it, or all of it was silence. A fact about the microphone and what stands between it and Cursio, not about the person.
    NoSound,
    /// There was sound, and so little of it that a recognizer takes no words from it.
    Faint,
    /// The person asked to hear the voice while words of theirs are in the making: nothing was said, and nothing of theirs was given up.
    SampleWaits,
}

/// How a turn that had no reply to read ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Stopped,
    Failed,
    /// It ended well and said nothing that can be read.
    Empty,
}

/// Why the Thread did not take the words. It is the Thread's own verdict: the window's normal send path decides, and these are the reasons a
/// conversation tells apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Empty,
    /// The Thread is not the one the conversation was begun with.
    Target,
    /// The Thread takes no typed words (it is a terminal screen).
    NoText,
    LinkDown,
    /// The agent is not up, is over, or has not said that it is ready.
    NotReady,
    /// The agent is at work and the requested delivery could not join it.
    Busy,
    /// Messages of the person are waiting their turn.
    QueueWaits,
    /// The agent waits for an approval or an answer on the screen.
    AskWaits,
    /// The spending limit stops new work.
    Budget,
    /// The Thread has something to decide first (where its work goes) that only the person can.
    FirstChoice,
    /// The words would be taken for a command of the Thread.
    Command,
    /// The Thread's own reason, as its normal path words it.
    Declined(String),
}

/// What the Thread is, as the normal way of sending asks. The window fills it from the Thread's own state at every look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    /// It takes typed words at all.
    pub takes_text: bool,
    pub link_up: bool,
    /// The agent's session is up and has said that it is ready.
    pub ready: bool,
    pub over: bool,
    /// A turn is at work (including one that was begun by the agent itself).
    pub working: bool,
    /// How many messages wait their turn.
    pub queued: usize,
    /// An approval or a question waits for the person.
    pub ask_waits: bool,
    pub budget_stops: bool,
    /// The first message needs a decision (a Worktree, a folder) that has not been made.
    pub first_choice: bool,
    /// Where a message may go while a turn is at work, as the session of the Thread says it (`vendors::session_actions`): read for the offers beside the turn and for nothing else.
    pub at_work: AtWork,
    /// The window is lent to the Thread and the client of its agent has not been offered the tool under that yes: `ready` is false for that reason alone. A phrase that waits to go while this is so
    /// is held at once as words that did not go. It goes by itself, once, only when the client is offered the tool under the very yes that the phrase was held under (`lent_under`) and the Thread is
    /// the one it was said to; a Stop, another Go or another Thread ends that, and the words then wait for the person's own press.
    pub awaits_tool: bool,
    /// The mark of the yes that the window is lent to this Thread under now (the name that is made of the lease's id, and not the id), whether or not the client has the tool yet: None where the
    /// window is not lent, or where the window names none. It is the only way to tell a client that listed the tool under the person's Go from a Stop that made the agent ready, and from another Go.
    pub lent_under: Option<String>,
    pub changed_button: (u64, Option<String>),
}

impl Facts {
    /// A Thread that takes a message now.
    pub fn open() -> Facts {
        Facts {
            takes_text: true,
            link_up: true,
            ready: true,
            over: false,
            working: false,
            queued: 0,
            ask_waits: false,
            budget_stops: false,
            first_choice: false,
            at_work: AtWork::default(),
            awaits_tool: false,
            lent_under: None,
            changed_button: (0, None),
        }
    }
}

/// What the session of a Thread does with a message that is told while a turn is at work. Both are false until the session says so: what nobody confirmed is not offered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AtWork {
    /// The message may wait behind the turn and begin one of its own when it is over (what Return does in the field while the agent works).
    pub queues: bool,
    /// The agent takes a message into the turn that is at work (the session confirmed it, and nothing stops it now).
    pub steers: bool,
}

/// Live calls steer an active turn. Explicit delivery options also apply to kept words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Delivery {
    /// A turn of its own, now: the Thread is free to begin one.
    #[default]
    Turn,
    /// Behind the turn that is at work, as a message of its own that begins a turn when that one is over.
    Queue,
    /// Into the active turn, or an interruption for the host to handle (see Submission).
    Steer,
}

/// What the person may ask for the words that were kept: the buttons of the strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeptWays {
    /// Hand them over again as a turn of their own.
    pub resend: bool,
    /// Hand them over to wait behind the turn that is at work.
    pub queue: bool,
    /// Hand them over into the turn that is at work.
    pub steer: bool,
}

/// What the window sees of the Thread, at one moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    /// What the Thread is tied to now; `None` where it cannot be told (the pane is gone, or it is not clear which it is).
    pub binding: Option<Binding>,
    pub facts: Facts,
}

/// What the Thread said of a message that it was handed through the separate way (not the composer).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Submitted {
    /// It was taken: it will show as a turn.
    Accepted,
    /// It was not taken, and nothing was done with it.
    Refused(Refusal),
    /// It is not known whether it was taken (the link broke, the window was closed). It is never sent again by itself.
    Uncertain,
}

/// Why a reply is shown and not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoVoice {
    /// No voice that is installed on this Mac speaks the language of the reply (a code such as `ru-RU`). Voices are added in the system's settings;
    /// nothing is fetched from a service.
    Language(String),
    /// A voice cannot be had on this computer or in this build.
    Unavailable,
    /// The system's synthesizer failed, in its words.
    Failed(String),
}

/// How what was said aloud ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Spoke {
    /// To its end.
    Finished,
    /// It was stopped, by the conversation or by the system.
    Cut,
    /// It could not be said.
    Failed(NoVoice),
}

/// Words kept for the person where they did not go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub text: String,
    pub why: KeptWhy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeptWhy {
    NotSent(Refusal),
    /// They may have gone.
    Uncertain,
    /// What a recognizer had heard of a talk so far when its microphone went or was taken, before it said its last words, where nothing of the talk was said in full: the person's own words, kept to
    /// be written over by hand. They are partly heard, so they are never sent as they are and never offered to be sent again; only the message that the person puts together of them is sent.
    Partial,
}

/// The times that govern a conversation, all of them from the clock it is given.
#[derive(Clone, Debug)]
pub struct Timing {
    /// A key held for less than this is a tap and no speech.
    pub min_hold: Duration,
    /// The longest one talk lasts before it is ended for the person: the recognizer ends one at about a minute.
    pub longest: Duration,
    /// How long the recognizer is given for its last words after the key is up. It is long enough for a request that showed words and said none as its last to be asked once more over the sound
    /// that it was given (`speech::restart`), which takes the time of a second request.
    pub finalize: Duration,
    /// Hands-free: the quiet that ends a phrase and shows it as one that waits to go. A natural final can start the same grace period first.
    pub end_of_speech: Duration,
    /// Hands-free: how long after the last words the phrase can be cancelled or gone on with before it goes. It is counted from the last words, the quiet that ends the phrase included, so that the
    /// phrase goes this long after the person stopped and not this long after the quiet was noticed (`Cap::goes_at`).
    pub grace: Duration,
    /// Hands-free, over a window that is lent to the Thread: the same as `grace` for a short, complete order that moves or shows something in the window (`Machine::is_a_quick_order`), and never
    /// longer than it. It is more than a talk has to have stood still for its last words to be asked for at once, so the wait of the microphone does not follow it, and a phrase that does not
    /// pass that test keeps `grace` whole: this is no wait that dictation or a long phrase is given.
    pub order_grace: Duration,
    /// For such an order, the longest that a sound with no words of its own puts its end off, counted from the last words and the quiet that ends a phrase (`SOUND_WAIT` for any other phrase): an
    /// order is a few words, and a recognizer has shown them in that time if the sound was the person saying more.
    pub order_sound_wait: Duration,
    /// Hands-free: how long it listens with nothing said before it gives up.
    pub silence_limit: Duration,
    /// How long the window is given to say whether the Thread took the words.
    pub send_within: Duration,
    /// How long after the Thread took them the message is waited for to show as a turn.
    pub begin_within: Duration,
    /// How long the microphone stays shut after speech ends: the room still rings with it.
    pub after_speech: Duration,
    /// The same after the person cut the speech short.
    pub after_cut: Duration,
    /// How long after speech what is heard is looked at for the speech's own words.
    pub echo_window: Duration,
    /// How long a notice stays.
    pub notice: Duration,
    /// The longest a reply is given to be said, for each character of it: a speaker that never says that it is done is let go of.
    pub per_char: Duration,
    pub speech_slack: Duration,
}

/// Live endpoint and recognizer share the same quiet interval. Neither
/// should add another delay after stable words and measured silence.
pub(super) const LIVE_QUIET: Duration = Duration::from_millis(1350);
// Local partials carry a sample clock. Reuse the silence already recorded by the segmenter.
pub(super) const LOCAL_QUIET: Duration = Duration::from_millis(crate::speech::local::audio::PAUSE_MS as u64);
pub(super) const CONTROL_QUIET: Duration = Duration::from_millis(650);
pub(super) const CLAUSE_QUIET: Duration = Duration::from_millis(2200);

impl Default for Timing {
    fn default() -> Self {
        Timing {
            min_hold: Duration::from_millis(300),
            longest: Duration::from_secs(55),
            finalize: Duration::from_secs(5),
            end_of_speech: LIVE_QUIET,
            grace: LIVE_QUIET,
            order_grace: Duration::from_millis(1600),
            order_sound_wait: Duration::from_millis(1500),
            silence_limit: Duration::from_secs(30),
            send_within: Duration::from_secs(8),
            begin_within: Duration::from_secs(30),
            after_speech: Duration::from_millis(150),
            after_cut: Duration::from_millis(250),
            echo_window: Duration::from_secs(10),
            notice: Duration::from_secs(4),
            per_char: Duration::from_millis(120),
            speech_slack: Duration::from_secs(8),
        }
    }
}

/// How a conversation is set when it begins.
#[derive(Clone, Debug)]
pub struct Config {
    /// The person has switched hands-free on. Without it a conversation is push to talk, and a switch to hands-free is refused.
    pub hands_free: bool,
    /// The recognizer's language as the dictation settings give it (`voice::language_for`); empty is the system's. The voice that reads a reply
    /// goes by the reply's own words and takes this one only to settle a tie.
    pub language: String,
    /// Recognize on this Mac where the language is installed for it.
    pub on_device: bool,
    /// The most that is read aloud of one reply, in characters; the rest is on the screen.
    pub most_spoken: usize,
    /// Listen during playback on a supported route, independently of recognition location.
    pub interrupt_by_voice: bool,
    /// The system this conversation runs on, for what is built to listen while the voice is on.
    pub platform: Platform,
    /// The enabled sound paths (`PROVEN`). A test sets its own.
    pub proven: Proven,
    /// The numbers of the guard that tells a person who speaks from the room once cutting in is on (`onset`): a first guess, to be tuned on real equipment.
    pub tuning: Tuning,
    pub timing: Timing,
}

impl Config {
    pub(crate) fn for_system_call(mut self) -> Self {
        if self.hands_free {
            self.interrupt_by_voice = offered(self.platform, self.proven);
            self.timing.end_of_speech = self.timing.end_of_speech.max(LIVE_QUIET);
            self.timing.grace = self.timing.grace.max(LIVE_QUIET);
        }
        self
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            hands_free: false,
            language: String::new(),
            on_device: true,
            most_spoken: 1600,
            interrupt_by_voice: offered(Platform::here(), PROVEN),
            platform: Platform::here(),
            proven: PROVEN,
            tuning: Tuning::default(),
            timing: Timing::default(),
        }
    }
}

/// The last turn that the Thread took, kept in sight while the conversation goes on, so that the strip can show what was said and what the agent answered (`Snapshot::last`).
#[derive(Clone, Debug, PartialEq)]
pub struct Last {
    /// The words as they were handed to the Thread, and not what has been said since.
    pub said: String,
    /// What the voice was asked to read of the reply, as it was cleaned for the ear: the reply is shown in full in the Thread, and this is only the part that is said. `None` until a reply comes, and
    /// for a reply that is not read.
    pub reply: Option<String>,
    /// The voice is reading that reply now: it was asked to and has neither ended nor failed. Nothing tells the engine when the sound begins, so this is as near to "heard" as it gets.
    pub voicing: bool,
}

/// What a conversation shows, taken at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub call: Call,
    pub binding: Binding,
    pub phase: Phase,
    pub mode: Mode,
    /// Hands-free is on: the microphone is open or opens when the reply has been said.
    pub armed: bool,
    pub muted: bool,
    /// The microphone is open.
    pub listening: bool,
    /// The words so far while listening, the phrase that is about to go while pending, the words that were sent while sending and waiting.
    pub words: String,
    /// What is being said aloud.
    pub saying: Option<String>,
    /// How long is left of the grace period (hands-free, `Pending`).
    pub grace_left: Option<Duration>,
    /// The microphone's last levels, newest last.
    pub levels: Vec<f32>,
    pub notice: Option<Notice>,
    /// Words that did not go and wait for the person: `Input::Resend`, `Input::Queue`, `Input::Steer` or `Input::Discard`.
    pub kept: Option<Kept>,
    /// The agent waits for the person on the screen.
    pub ask_waits: bool,
    /// A reply came while the conversation was paused and is read when it is resumed.
    pub reply_held: bool,
    /// Whether the person may cut a reply short by speaking over it: `Off` unless they asked, and then on, or exactly why it is not (`barge`).
    pub cut_in: CutIn,
    /// Which of those the kept words may be handed over by now (none while nothing is kept).
    pub kept_ways: KeptWays,
    /// The message that is put together, where there is one: the person's text with what was said in it.
    pub message: Option<String>,
    /// Where the caret is in `message`, in bytes.
    pub message_caret: usize,
    /// Why the message cannot go now, if it cannot (it stays in the field).
    pub message_blocked: Option<Refusal>,
    /// The last turn that the Thread took, from the moment it did until the next one is taken or the conversation moves to another Thread.
    pub last: Option<Last>,
}

impl Snapshot {
    /// Whether there is something said, waiting or not sent that the person may take into their own hands as a message (`Input::Edit`): the phrase that is being said (its words are shown), the one
    /// that waits to go, and words that did not go, among them those that were kept when the microphone went, the leave to listen was taken back, the window was left or the talk ended with nothing
    /// to say, where the conversation stands still. The first words of a talk that were kept (`KeptWhy::Partial`) are offered while the call listens again, as nothing else would give them back
    /// once it does. The engine begins a message in exactly these places (`begin_edit`) and the strip offers it in these and no others. Taking the words in hand opens no microphone.
    pub fn can_edit(&self) -> bool {
        match self.phase {
            Phase::Pending => true,
            Phase::Listening | Phase::Finalizing => !self.words.trim().is_empty() || self.kept.as_ref().is_some_and(|kept| kept.why == KeptWhy::Partial),
            Phase::Idle | Phase::Paused(Pause::Uncertain | Pause::Device | Pause::Permission | Pause::Inactive | Pause::Sleep) => self.kept.is_some(),
            _ => false,
        }
    }
}
