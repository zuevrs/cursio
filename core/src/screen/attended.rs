//! Attended window control, version 1: the one boundary between an agent that asks to look at or work a window and the code that does it.
//!
//! The person decides, the agent asks, and nothing the agent says is believed: every word of a request is a claim that the controller
//! (`Controller`, the only one) checks against what the host holds. The pieces that stand behind it (the Mac and Windows backends, the
//! guard's policy, the agent's door, the voice, the Thread's strip) are adapters: each exports
//! `pub(crate) fn handle(request: &serde_json::Value) -> serde_json::Value`, the controller calls them in order, and no adapter calls another.
//!
//! ## A request (JSON object; every key is the agent's own words)
//!
//! - `v`: `1`. Any other number is refused.
//! - `op`: `preview` (what would be seen or done, and the tree; nothing is touched), `show` (highlight one element, never input),
//!   `act` (one action on one element, after the person said yes), `pause`, `stop` (revoke), `resume` (only the person's), `replay`.
//! - `thread`, `lease`, `window`, `generation`, `frame`: opaque strings (1 to 128 characters, no control characters) that the host gave out and
//!   the agent only gives back. They are compared whole and never read for a meaning. `window` is one window's identity (a fresh build is
//!   a new one), `generation` the window's creation, `frame` the one observation the agent is deciding on: an old frame is a stale one.
//! - `selector`: which element, by what it is and never by where it is: `{"role": "button", "name": "Save"}`, optionally
//!   `"within": [{"role": ..., "name": ...}]` (the elements around it, outermost first) and `"nth": N` (which of several equal ones, from 0; with none
//!   the match must be one), or `{"ref": "..."}` for an element of the tree that this very `frame` showed. A place on the screen
//!   (`x`, `y`, `at`, `point`, `rect`, ...) is refused as `coordinates`.
//! - `action`: `{"kind": "click"}`, `{"kind": "type", "text": "..."}`, `{"kind": "key", "keys": ["cmd-s"]}`, `{"kind": "scroll", "lines": 3}`,
//!   `{"kind": "focus"}`; `"click"` and `"focus"` may be the bare word.
//! - `scope`: `window` (the default) or `display`; a display is looked at (`preview`) and nothing else is done to it.
//! - `image`: `true` on a `preview` that also asks for a picture of the screen whose `frame` it gives (so after the tree of that frame was read). What is
//!   asked for is given, or said as not given: a window that cannot make the picture says so, and is never taken to have said yes.
//! - `recipe`: (`replay` only) up to 32 steps of `{"selector": ..., "action": ...}`; with none the Thread's own kept steps are replayed.
//!
//! An unknown key, an unknown `op`, a value of the wrong kind or size, or a key an `op` does not take, is refused: this is a boundary of power.
//!
//! ## A reply (JSON object)
//!
//! `v`: 1, `ok`: bool, `reason`: words for a person (never what was typed), `code` (when not `ok`: one of `Code`, as its `word()`), `tree`, `evidence`
//! (what was seen or done), and the next `lease`, `window`, `generation`, `frame` to give back. Only `ok: true` is a yes: a reply that is not an
//! object, has no `ok`, or has another kind of `ok` is a no.
//!
//! ## What an act answers
//!
//! An `act` that was done is not answered with a bare yes. A controller that is told to (`look_after_steps`) looks at the window once more, after a moment and with nothing
//! named, and the answer says what the step came to in `evidence.result`: `status` is `changed` (the window shows other than it did), `unchanged` (it looks as it did, which is
//! no failure: a step may show nothing, or take a moment), `gone` (the window is not there any more, or is another one now, and the lease went with it) or `unverified` (nobody
//! could look, and `why` says so). The tree of that look is the window's words and goes to the agent's adapter alone, which reads it as it reads every tree and tells the agent the
//! element it worked as it is now and what came and went; the agent looks again before its next step. The element is found again by what it is, never by the handle of an older look: in
//! the next build of a program (another window, another generation) a step is found again by role and name, where two are alike nothing is done until the agent says which, and the
//! answer is for the window as it is then. A lease that is held back or ends while the step is under way, or before the
//! look after it, is no success: the answer is not `ok`, has the code of what lapsed and `evidence.sent: true` (the step went out: do not make it twice, look at the window), and
//! nothing is kept of the step for a recipe. A refused or failed step gets no further look. In a replay each look finds the next step, and one final look checks the last action.
//! The replay reports its result alongside the step counts, without sending the tree.
//!
//! ## What the host adds, and the agent cannot
//!
//! The controller adds `"host"` to what it forwards (`Host`; `Host::of(&request)` reads it): the Thread it authenticated (never the one the agent
//! said), who is asking (`agent`, `bot` or `person`), the time, the lease it holds with its authority, and once an element is found the facts of it
//! (`target`). A request that arrives with a `host` key is refused as an unknown key, so the key is the host's alone. A bot prepares and never
//! acts; a display is view only; an agent never resumes; an act and a replay are the agent's alone, since a person works a window with their own hands.
//!
//! ## The host's side (`Controller`, one for the whole app)
//!
//! `thread_began(thread)` and `thread_ended(thread)`: which Threads are open; only an open Thread is lent a window or heard, and the lease ends with its Thread.
//! `grant(thread, window, scope, authority, ttl_ms)`: the person's yes, for one window (or one display, to look at), for at most half an hour; another
//! Thread that asks while it holds is told it is busy. What the person says to the Thread, or presses, from the moment the host picks the window for a yes
//! until the lease is made (`yes_begins`) is for the lease that the yes makes: a question or the Pause begins it held back and a stop means no lease is
//! made, where no lease stood to hear it. `resume(thread)`: the person's alone: the window is looked at again first, and the agent has to
//! look again before it does anything. `handle(&Asker, &request)`: the door, with the Thread the host authenticated beside the agent's words.
//! `subscribe(listener)`: typed `Event`s (lent, looked, pointed, worked, held, resumed, ended, refused, and the questions below), told in order with no
//! lock held. A backend or a policy reads what it is called with by `Request::unforwarded(&call)`, which gives the request and the host beside it, or refuses a
//! call that has no host.
//!
//! ## What an agent is given of the screen
//!
//! Whatever a backend sends, the agent is given a tree cut to the bounds of `cursio screen tree` (8 deep, 400 elements, 200 characters a word; what was left out is
//! counted as `omitted`), with no place on the screen in it (`frame`, `rect`, `bounds`, `position`, ...) and no value of a protected element (a field that is
//! `secure`, or of role `AXSecureTextField`, `password` and the like). A picture goes on only when the `preview` asked for it with `image: true`, for the frame
//! the agent holds, once for a screen, and `MOST_IMAGES` for one lease; one over `MOST_IMAGE_BYTES` is dropped and said so (`evidence.image_dropped`), and
//! only `mime`, `width`, `height` and `data` of it are kept. A picture that was asked for and that no backend sent is said the same way, and a look that has
//! neither a tree nor a picture (a screen that is looked at by its picture alone) is `failed`: there was nothing to look at, and that is not a yes. At most
//! `MOST_LOOKS_PER_MINUTE` looks in a minute for one lease: over that is `budget`, and the window is not asked. `Controller::stats(thread)` counts requests,
//! refusals, trees, frames and pictures for an open Thread; nothing of what was on the screen.
//!
//! A picture is counted when it is offered, and comes with `evidence.receipt`, the id that the one it is for answers with. `Controller::receipt(thread, id, Receipt)`
//! is the host's word, and no op of the boundary, that it was `Taken` or `Refused(Cause)` (stale, unsupported, unmasked, wrong recipient, oversized). A refused
//! picture was never given: it goes back to the yes (`Stats::images_given_back`) and its screen may be pictured again, at most `MOST_IMAGE_RETRIES` times for a lease.
//! The first word on a picture is the only one, and a picture that is never answered stays counted.
//!
//! The host builds the one controller and hands it to `install`; the code that carries an agent's words into the app calls `door(&Asker, &request)`, which
//! fails closed until then.
//!
//! ## What the strip shows
//!
//! `Controller::state(thread)` is the strip of a Thread as one `State`: the window lent (`Lent`: app, scope, authority, when it ends, why it is held back), how its
//! last lease ended until another is lent (so a stop is said clearly), and what the person is asked (`Asking`). `State::apply(&Event)` takes the events that follow
//! and gives the same state, so a view built late and one that was there from the start draw the same strip; `State::last` (what the agent did last) comes from
//! events only. Nothing typed and no place on the screen is in it.
//!
//! ## A replay
//!
//! After a code fix and a fresh build the window is another one, the old lease went with it, and the person lends the new window. `replay` (with the new
//! `lease`, `window` and `generation`) then does steps again: the `recipe` the agent gives, or the steps this Thread has worked (kept in memory while the Thread is
//! open, each naming its element by what it is, never by a reference of a frame or a place). Each step is a look at the window and one `act` on an element found
//! afresh, with every check an act has: the policy, the person's yes to a risky step, the person's hands. It stops at the first step that is not done and says how
//! far it got (`evidence.replayed` of `evidence.of`), so that the agent can go on with the steps that are left. A bot prepares a replay and does not do it.
//!
//! ## What the person's hands and voice do
//!
//! The native layers and the voice call `Controller::signal(Signal)`, which holds nothing of what was said or where: `ManualInput` (a hand on the mouse or
//! keyboard), `FocusLost` and `Question { thread }` hold the lease back and have the backend drop what it had queued; two `Escape` within `DOUBLE_ESC_MS`,
//! `Stop` and `WindowGone` take it away; `Resume` looks at the window again first and makes the agent look again before it does anything. The monitors leave out
//! what the backend sent itself, and what goes to Cursio's own windows: answering a question on Cursio's screen is not taking the window back. A signal that
//! finds no lease, or one already held back, changes nothing, so a monitor may send every input it sees. The voice cannot say yes to a risky action: that is a
//! click on the question (`approve`), never a word.
//!
//! Every way a lease is held or ends has a reason of its own in the events, so that the strip can say whose doing it was: held back (`Pause`) by the person's own Pause
//! (`Person`), their hands on the mouse or the keyboard (`Manual`), a question to the agent (`Question`), the window not in front (`Focus`), or the agent's own request
//! (`Agent`); ended (`Ended`) by the person's stop (`Stopped`), two Escapes (`Escape`), the agent saying it is done (`Agent`), the time (`Expired`), the Thread (`ThreadEnded`),
//! another window (`Replaced`) or the window going (`WindowGone`).
//!
//! What the person says to a Thread goes to the spoken front (`attended_voice::handle`) through `Controller::hear(front, thread, utterance, mic)`. The controller gives
//! the front the facts that only it holds (the Thread, the person, the clock, the lease, whether steps are kept to be repeated, the one step that waits for a yes, the last
//! tree the agent was given) and carries out what the front asks as the person's own, but only as far as a word goes: `preview`, `show`, `pause`, `resume` and `stop`, never
//! `act` or `replay`. The answer is `Heard`: `Pass` (not for the screen: the words go to the agent; where they are talk to it a lease the Thread holds is held back, since
//! the person is talking to it, and where they tell it to go on or to work it is left as it is; talk holds nothing back from an agent that the host says is at rest, whose work
//! the words are, nor where it is the rest of a talk that the person's go on was said over), `Ignore` (a partial, or old), `Asked` (what the controller answered;
//! `consume` says the words are not also a message to the agent; where the words wait for the person's hand, the authority to work one window or the yes to one step,
//! nothing was done and `reply.evidence.needs` says what to ask on the screen, and the host hears the same words again once it was given) or `Refused`. A front that fails or
//! answers oddly is no word for the screen, and talk. A word is never the yes: it is told where the yes is said.
//!
//! ## How the parts are joined
//!
//! The host builds one `Controller` for the whole app: `Controller::new(backend)`, where the backend is the adapter of the Mac or of Windows (any
//! `Fn(&Value) -> Value + Send + Sync` is one), `with_guard(policy)` for the risk decision, and `install(controller)` for the agent's door. A part that is not joined
//! fails closed: no backend is `not_connected`, and no guard asks for the person's yes before anything that works a window. Each part speaks to the controller and to nothing
//! else, and none calls another:
//!
//! - the agent's door: `door(&Asker::new(thread, Caller::Agent), &request)`, with the Thread the host authenticated; a bot's is the same with `Caller::Bot`;
//! - the person's words: `hear(front, thread, utterance, mic)`; the front only asks. The window's speech does not call it by hand but through `Ears::shared(thread_name(n))`, the
//!   ears of one Thread: a spoken conversation (`Turns::overhear`) and a dictation hold them for the Thread where the talk began, and every word of the talk goes through them
//!   before it is a message or is typed. `Hearing::Taken` says the screen took the words, so they are not also sent; any other is the agent's, as it always was. With no controller
//!   installed there are no ears, and nothing is changed. The window also says, at each look it makes at a Thread, whether its agent is at work (`Ears::agent_works`); what it has not
//!   said in the last moments is taken as at work, so that only the host's own word lets the words of an order to an agent at rest hold nothing back;
//! - the person's hands: `signal(Signal)` from the monitors of the native layers; `grant`, `resume`, `approve` and `decline` from the strip, which are the person's alone;
//! - the strip: `subscribe(listener)` for `Event`s, `state(thread)` for what to draw when it opens, and `State::apply` to keep it up to date;
//! - the Threads: `thread_began` and `thread_ended`, from the window that owns them;
//! - the joined host: `Live` builds all of the above over a platform's adapter and an agent's adapter (two small traits), opens a Thread's door and binds its agent, and keeps the
//!   order of what the pieces cannot do alone; it opens only for the person's own switch and a checked policy. `Door` and `Mac` are the two translations it joins: the agent
//!   adapter's words into the controller's, and the controller's into the Mac adapter's.
//!
//! ## What a risky action needs
//!
//! Before anything is dispatched the policy (the guard) is asked, with the host's facts of the element, and only its `ok: true` lets an `act` go on. A policy
//! that wants the person's own yes answers `needs_approval`; the controller then asks the person (`Event::Approval`: the element, the kind of action and the
//! policy's words, never typed text) and tells the agent to wait. `approve(thread, id)` or `decline(thread, id)` is the person's answer and nobody else's:
//! no key of a request carries one. A yes is for exactly that element, action and text, on that sight of the screen (`frame`) of that lease; it is good for
//! `APPROVAL_MS`, it is spent when the policy takes it (the policy is called again with `host.approval` set to the question's id, and says `ok`), and it is
//! gone when the lease is held back, ends, or the screen changes. A no stands while the screen is as it was. A new question takes the place of the one
//! before (`Event::Withdrawn`). Whatever the policy says, `type` and `key` into a field that is not plainly an ordinary one (a password, or a backend that
//! does not say) are refused as `protected`: those are typed by the person.
//!
//! ## What is kept
//!
//! Nothing is kept on disk: a lease, an approval and a recipe live and die with the process and with the Thread they were given for. What was done
//! is told to `screen.log` (the kind of thing and the app, never typed words).
//!
//! The module is built in every build, and nothing is lent or heard until the host installs the controller (`install`): every door of it is closed before that.

// Until the window and the agent's door call the controller, only the tests read most of this, and a door that nothing opens does nothing.
#![cfg_attr(
    not(test),
    expect(dead_code, unused_imports, reason = "the Thread's screen control and the agent's door call this when they are wired in; until then its tests read it")
)]

use crate::unpoisoned::Locked as _;
use serde_json::{Map, Value, json};
use std::sync::{Arc, Mutex};

mod approval;
mod budget;
pub(in crate::screen) mod control;
mod ears;
mod lease;
mod link;
mod live;
mod route;
mod state;
#[cfg(any(test, test_support))]
pub mod fake;
#[cfg(any(test, test_support))]
pub mod rig;
#[cfg(any(test, test_support))]
pub mod stand_in;
#[cfg(test)]
mod after_tests;
#[cfg(test)]
mod approval_tests;
#[cfg(test)]
mod approval_target_tests;
#[cfg(test)]
mod budget_tests;
#[cfg(test)]
mod door_tests;
#[cfg(test)]
mod e2e_tests;
#[cfg(test)]
mod ears_tests;
#[cfg(test)]
mod garbage_tests;
#[cfg(test)]
mod interruption_tests;
#[cfg(test)]
mod late_order_tests;
#[cfg(test)]
mod late_words_tests;
#[cfg(test)]
mod lifetime_tests;
#[cfg(test)]
mod live_front_tests;
#[cfg(test)]
mod live_move_tests;
#[cfg(test)]
mod live_replace_tests;
#[cfg(test)]
mod live_screen_tests;
#[cfg(test)]
mod live_tests;
#[cfg(test)]
mod live_window_tests;
#[cfg(test)]
mod picture_receipt_tests;
#[cfg(test)]
mod picture_tests;
#[cfg(test)]
mod refused_press_tests;
#[cfg(test)]
mod replay_tests;
#[cfg(test)]
mod route_tests;
#[cfg(test)]
mod signal_tests;
#[cfg(test)]
mod spoken_tests;
#[cfg(test)]
mod state_tests;
#[cfg(test)]
mod talk_hold_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod voice_handoff_tests;

pub use approval::APPROVAL_MS;
pub use budget::{Cause, ImageBound, MOST_IMAGE_BYTES, MOST_IMAGE_RETRIES, MOST_IMAGES, MOST_LOOKS_PER_MINUTE, Receipt, Stats};
pub use control::{DelegatedTurn, SpokenResult};

/// A suggestion has no authority. Only the host can name a field or grant an action.
/// The history carries button titles and the fact of an entry, never its contents.
#[derive(PartialEq, Eq)]
pub enum WindowChoice {
    Press(usize),
    TypeText(String),
    Scroll { target: usize, delta: i32 },
    PressKey { chord: Vec<String> },
    Wait { ms: u64 },
    Block(Vec<WindowChoice>),
    Finish,
}

impl WindowChoice {
    pub const MAX_BLOCK: usize = 3;
    pub const MAX_TURN: usize = 8;
}

impl std::fmt::Debug for WindowChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Press(n) => f.debug_tuple("Press").field(n).finish(),
            Self::TypeText(_) => f.write_str("TypeText(..)"),
            Self::Scroll { target, delta } => write!(f, "Scroll({target}, {delta})"),
            Self::PressKey { .. } => f.write_str("PressKey(..)"),
            Self::Wait { ms } => write!(f, "Wait({ms})"),
            Self::Block(steps) => f.debug_tuple("Block").field(&steps.len()).finish(),
            Self::Finish => f.write_str("Finish"),
        }
    }
}
pub fn spoken_text(task: &str, value: &str) -> bool {
    !value.is_empty() && value.trim() == value && value.chars().count() <= 256 && task.contains(value)
        && !value.contains(|ch: char| ch.is_control() || matches!(ch, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
}

pub type Adviser<'a> = dyn FnMut(&[Option<String>], &[String]) -> Option<(WindowChoice, bool)> + 'a;
pub use control::{Controller, DOUBLE_ESC_MS, Grant, Heard, Mic, Signal};
pub use ears::{Ears, Hearing, Told, thread_name};
pub use lease::{Ended, Pause};
pub use link::{Door, Mac, Picked};
pub(in crate::screen) use link::parse_outline;
pub use live::{AgentPort, Consent, Live, PausedBy, Peek, Platform, Standing, live};
pub use route::{Came, Event, Rect, Target};
pub use state::{Asking, Doing, Lent, State};

/// The version of the boundary, the `v` of every request and reply.
pub const VERSION: u64 = 1;

/// The key under which the controller hands its own context to an adapter (`Host`).
pub const HOST_KEY: &str = "host";

/// The most characters of an opaque string.
pub const MOST_OPAQUE: usize = 128;

/// The most characters of a role, a name, a key or a word of text in a selector or an action.
pub const MOST_WORD: usize = 200;

/// The most characters an action types in one go; a longer text is several actions.
pub const MOST_TEXT: usize = 2_000;

/// The most keys of one `key` action.
pub const MOST_KEYS: usize = 8;

/// The most elements around a selector's element.
pub const MOST_WITHIN: usize = 8;

/// The most steps of a recipe.
pub const MOST_STEPS: usize = 32;

/// The most lines of one `scroll`.
pub const MOST_LINES: i64 = 50;

/// What is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Preview,
    Show,
    Act,
    Pause,
    Stop,
    Resume,
    Replay,
}

impl Op {
    pub const ALL: [Op; 7] = [Op::Preview, Op::Show, Op::Act, Op::Pause, Op::Stop, Op::Resume, Op::Replay];

    /// The word of the op in a request.
    pub fn word(self) -> &'static str {
        match self {
            Op::Preview => "preview",
            Op::Show => "show",
            Op::Act => "act",
            Op::Pause => "pause",
            Op::Stop => "stop",
            Op::Resume => "resume",
            Op::Replay => "replay",
        }
    }

    pub fn parse(word: &str) -> Option<Op> {
        Op::ALL.into_iter().find(|op| op.word() == word)
    }
}

/// How much of the screen is the person's yes for: one window, or the display to look at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    #[default]
    Window,
    Display,
}

impl Scope {
    pub fn word(self) -> &'static str {
        match self {
            Scope::Window => "window",
            Scope::Display => "display",
        }
    }

    pub fn parse(word: &str) -> Option<Scope> {
        [Scope::Window, Scope::Display].into_iter().find(|scope| scope.word() == word)
    }
}

/// Who is asking, as the host knows it and never as the agent says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caller {
    /// The agent of the Thread the host authenticated.
    Agent,
    /// A background automation: it prepares and never looks at a window or works one.
    Bot,
    /// The person, through the window's own controls or the voice: never an agent's words.
    Person,
}

impl Caller {
    pub fn word(self) -> &'static str {
        match self {
            Caller::Agent => "agent",
            Caller::Bot => "bot",
            Caller::Person => "person",
        }
    }

    pub fn parse(word: &str) -> Option<Caller> {
        [Caller::Agent, Caller::Bot, Caller::Person].into_iter().find(|caller| caller.word() == word)
    }
}

/// What the person's yes allows in the window it is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Authority {
    /// To look (`preview`) and to point (`show`).
    View,
    /// And to work the window, one action at a time (`act`, `replay`).
    Do,
}

impl Authority {
    pub fn word(self) -> &'static str {
        match self {
            Authority::View => "view",
            Authority::Do => "do",
        }
    }

    pub fn parse(word: &str) -> Option<Authority> {
        [Authority::View, Authority::Do].into_iter().find(|authority| authority.word() == word)
    }
}

/// Why a request was not done: the word the agent can act on, and the words for a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// Not a request of this version: an unknown key or op, a value of the wrong kind or size, a key the op does not take.
    BadRequest,
    /// Nothing stands behind this door yet, or what does is not there: it fails closed.
    NotConnected,
    /// No lease of this Thread: the person has not chosen a window for it.
    NoLease,
    /// The lease is of another Thread.
    WrongThread,
    /// Not the lease the host holds.
    WrongLease,
    /// The lease ran out.
    Expired,
    /// Another Thread holds the one lease of the desktop.
    Busy,
    /// The person stopped it: do not ask again, say so in the Thread.
    Revoked,
    /// Held for the person: after a manual input, a question or a lost focus.
    Paused,
    /// Not the window the lease is for.
    WrongWindow,
    /// The window is not there any more, or is another one with the same number.
    WindowGone,
    /// The generation or the frame is not the current one: look again.
    Stale,
    /// What the lease allows is looking and pointing, not this.
    ViewOnly,
    /// A bot prepares and does not act.
    BotPrepares,
    /// Only the person may do this.
    NeedsPerson,
    /// A separate yes of the person, on the screen, for this one action, is not there yet.
    NeedsApproval,
    /// The policy says no.
    Denied,
    /// A password or another protected field: the person does it by hand.
    Protected,
    /// The selector names more than one element.
    Ambiguous,
    /// The selector names none.
    NotFound,
    /// A place on the screen is not a selector.
    Coordinates,
    /// Too many requests or pictures for one yes.
    Budget,
    /// Cursio's own window is never worked from here.
    OwnWindow,
    /// No visible place to press. The platform stopped before dispatch.
    Occluded,
    /// The adapter tried and could not, or said something that was not understood.
    Failed,
}

impl Code {
    pub const ALL: [Code; 25] = [
        Code::BadRequest,
        Code::NotConnected,
        Code::NoLease,
        Code::WrongThread,
        Code::WrongLease,
        Code::Expired,
        Code::Busy,
        Code::Revoked,
        Code::Paused,
        Code::WrongWindow,
        Code::WindowGone,
        Code::Stale,
        Code::ViewOnly,
        Code::BotPrepares,
        Code::NeedsPerson,
        Code::NeedsApproval,
        Code::Denied,
        Code::Protected,
        Code::Ambiguous,
        Code::NotFound,
        Code::Coordinates,
        Code::Budget,
        Code::OwnWindow,
        Code::Occluded,
        Code::Failed,
    ];

    /// The word of the code in a reply.
    pub fn word(self) -> &'static str {
        match self {
            Code::BadRequest => "bad_request",
            Code::NotConnected => "not_connected",
            Code::NoLease => "no_lease",
            Code::WrongThread => "wrong_thread",
            Code::WrongLease => "wrong_lease",
            Code::Expired => "expired",
            Code::Busy => "busy",
            Code::Revoked => "revoked",
            Code::Paused => "paused",
            Code::WrongWindow => "wrong_window",
            Code::WindowGone => "window_gone",
            Code::Stale => "stale",
            Code::ViewOnly => "view_only",
            Code::BotPrepares => "bot_prepares",
            Code::NeedsPerson => "needs_person",
            Code::NeedsApproval => "needs_approval",
            Code::Denied => "denied",
            Code::Protected => "protected",
            Code::Ambiguous => "ambiguous",
            Code::NotFound => "not_found",
            Code::Coordinates => "coordinates",
            Code::Budget => "budget",
            Code::OwnWindow => "own_window",
            Code::Occluded => "occluded",
            Code::Failed => "failed",
        }
    }

    pub fn parse(word: &str) -> Option<Code> {
        Code::ALL.into_iter().find(|code| code.word() == word)
    }
}

/// A request that is not done, with the words for a person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: Code,
    pub reason: String,
}

impl Refusal {
    pub fn new(code: Code, reason: impl Into<String>) -> Refusal {
        Refusal { code, reason: reason.into() }
    }

    fn bad(reason: impl Into<String>) -> Refusal {
        Refusal::new(Code::BadRequest, reason)
    }
}

/// Which element: by what it is, never by where it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selector {
    /// An element of the tree that the request's `frame` showed; with nothing else.
    pub reference: Option<String>,
    pub role: Option<String>,
    pub name: Option<String>,
    /// The elements around it, outermost first.
    pub within: Vec<Ancestor>,
    /// Which of several equal matches, from 0.
    pub nth: Option<usize>,
}

/// One element around the selector's: what it is and what it is called, either of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ancestor {
    pub role: Option<String>,
    pub name: Option<String>,
}

/// Local-only details of a single outstanding decision. Never part of an agent reply or event log.
#[derive(Clone, PartialEq, Eq)]
pub struct Review {
    pub target: String,
    pub kind: &'static str,
    pub preview: Option<String>,
}

impl std::fmt::Debug for Review {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Review").field("kind", &self.kind).finish_non_exhaustive()
    }
}

impl Review {
    fn new(target: &Target, kind: &'static str, action: &Action) -> Self {
        use crate::screen::attended_agent::scoped::{looks_secret, says_secret};
        let preview = match action {
            Action::Type(text) if !target.secure && !says_secret(&target.name) && !looks_secret(text) => Some(text.clone()),
            Action::Key(keys) => Some(keys.join(" ")),
            Action::Wait(ms) => Some(format!("{ms} ms")),
            Action::Scroll(lines) => Some(lines.to_string()),
            _ => None,
        };
        Self { target: target.name.clone(), kind, preview }
    }
}

/// What is done to the element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Click,
    Type(String),
    Key(Vec<String>),
    Scroll(i64),
    Wait(u64),
    Focus,
}

impl Action {
    /// The `kind` word of the action in a request.
    pub fn kind(&self) -> &'static str {
        match self {
            Action::Click => "click",
            Action::Type(_) => "type",
            Action::Key(_) => "key",
            Action::Scroll(_) => "scroll",
            Action::Wait(_) => "wait",
            Action::Focus => "focus",
        }
    }
}

/// One step of a recipe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub selector: Selector,
    pub action: Action,
}

/// A request, read: the shape is right, and nothing in it is believed yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub op: Op,
    pub thread: Option<String>,
    pub lease: Option<String>,
    pub window: Option<String>,
    pub generation: Option<String>,
    pub frame: Option<String>,
    pub selector: Option<Selector>,
    pub action: Option<Action>,
    pub scope: Scope,
    pub recipe: Option<Vec<Step>>,
    /// A `preview` that also asks for a picture of the screen it holds the frame of; the tree is the way to look, and a picture is the exception.
    pub image: bool,
    /// The side and the weight that the picture is kept to, when the agent that asked for it said what it can take: a backend cuts to it, and a picture of more is not given.
    pub image_bound: Option<ImageBound>,
}

/// The keys of a request; any other is refused.
const REQUEST_KEYS: [&str; 12] =
    ["v", "op", "thread", "lease", "window", "generation", "frame", "selector", "action", "scope", "recipe", "image"];

/// Keys that say where on the screen, and so are never a selector.
const PLACES: [&str; 10] = ["x", "y", "at", "point", "rect", "bounds", "frame", "position", "coords", "coordinates"];

fn opaque(map: &Map<String, Value>, key: &str) -> Result<Option<String>, Refusal> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => {
            let long = text.chars().count() > MOST_OPAQUE;
            if text.is_empty() || long || text.chars().any(char::is_control) {
                return Err(Refusal::bad(format!("{key} is a word of 1 to {MOST_OPAQUE} characters that the host gave out")));
            }
            Ok(Some(text.clone()))
        }
        Some(_) => Err(Refusal::bad(format!("{key} is a string"))),
    }
}

/// A word of a selector or a key: plain text of one line, not empty, not long.
fn word(value: &Value, what: &str) -> Result<String, Refusal> {
    let Value::String(text) = value else { return Err(Refusal::bad(format!("{what} is a string"))) };
    if text.trim().is_empty() || text.chars().count() > MOST_WORD || text.chars().any(char::is_control) {
        return Err(Refusal::bad(format!("{what} is one line of 1 to {MOST_WORD} characters")));
    }
    Ok(text.clone())
}

fn only_keys(map: &Map<String, Value>, allowed: &[&str], what: &str) -> Result<(), Refusal> {
    match map.keys().find(|key| !allowed.contains(&key.as_str())) {
        Some(key) => Err(Refusal::bad(format!("{what} has no key `{key}`"))),
        None => Ok(()),
    }
}

impl Selector {
    fn parse(value: &Value) -> Result<Selector, Refusal> {
        let Value::Object(map) = value else { return Err(Refusal::bad("selector is an object")) };
        if map.keys().any(|key| PLACES.contains(&key.as_str())) {
            return Err(Refusal::new(
                Code::Coordinates,
                "a place on the screen is not a selector: name the element by its role and its name",
            ));
        }
        only_keys(map, &["ref", "role", "name", "within", "nth"], "selector")?;
        let reference = map.get("ref").map(|value| word(value, "ref")).transpose()?;
        let role = map.get("role").map(|value| word(value, "role")).transpose()?;
        let name = map.get("name").map(|value| word(value, "name")).transpose()?;
        let within = match map.get("within") {
            None => Vec::new(),
            Some(Value::Array(list)) if list.len() <= MOST_WITHIN => list.iter().map(Ancestor::parse).collect::<Result<_, _>>()?,
            Some(_) => return Err(Refusal::bad(format!("within is a list of at most {MOST_WITHIN} elements"))),
        };
        let nth = match map.get("nth") {
            None => None,
            Some(value) => Some(value.as_u64().filter(|nth| *nth <= 1_000).ok_or_else(|| Refusal::bad("nth is a number from 0 to 1000"))? as usize),
        };
        let by_reference = reference.is_some();
        if by_reference && (role.is_some() || name.is_some() || !within.is_empty() || nth.is_some()) {
            return Err(Refusal::bad("a ref stands alone: it is one element of one frame"));
        }
        if !by_reference && role.is_none() && name.is_none() {
            return Err(Refusal::bad("a selector has a ref, a role or a name"));
        }
        Ok(Selector { reference, role, name, within, nth })
    }

    fn to_value(&self) -> Value {
        let mut map = Map::new();
        for (key, text) in [("ref", &self.reference), ("role", &self.role), ("name", &self.name)] {
            if let Some(text) = text {
                map.insert(key.to_string(), json!(text));
            }
        }
        if !self.within.is_empty() {
            map.insert("within".to_string(), Value::Array(self.within.iter().map(Ancestor::to_value).collect()));
        }
        if let Some(nth) = self.nth {
            map.insert("nth".to_string(), json!(nth));
        }
        Value::Object(map)
    }
}

impl Ancestor {
    fn parse(value: &Value) -> Result<Ancestor, Refusal> {
        let Value::Object(map) = value else { return Err(Refusal::bad("an element of within is an object")) };
        only_keys(map, &["role", "name"], "an element of within")?;
        let role = map.get("role").map(|value| word(value, "role")).transpose()?;
        let name = map.get("name").map(|value| word(value, "name")).transpose()?;
        if role.is_none() && name.is_none() {
            return Err(Refusal::bad("an element of within has a role or a name"));
        }
        Ok(Ancestor { role, name })
    }

    fn to_value(&self) -> Value {
        let mut map = Map::new();
        for (key, text) in [("role", &self.role), ("name", &self.name)] {
            if let Some(text) = text {
                map.insert(key.to_string(), json!(text));
            }
        }
        Value::Object(map)
    }
}

impl Action {
    fn parse(value: &Value) -> Result<Action, Refusal> {
        let empty = Map::new();
        let (kind, map) = match value {
            Value::String(kind) => (kind.as_str(), &empty),
            Value::Object(map) => match map.get("kind") {
                Some(Value::String(kind)) => (kind.as_str(), map),
                _ => return Err(Refusal::bad("action has a kind")),
            },
            _ => return Err(Refusal::bad("action is an object or the word of a kind")),
        };
        let takes: &[&str] = match kind {
            "click" | "focus" => &["kind"],
            "type" => &["kind", "text"],
            "key" => &["kind", "keys"],
            "scroll" => &["kind", "lines"],
            "wait" => &["kind", "ms"],
            other => return Err(Refusal::bad(format!("`{other}` is not a kind of action (click, type, key, scroll, wait, focus)"))),
        };
        only_keys(map, takes, "action")?;
        Ok(match kind {
            "click" => Action::Click,
            "focus" => Action::Focus,
            "type" => match map.get("text") {
                Some(Value::String(text)) if !text.is_empty() && text.chars().count() <= MOST_TEXT && !text.contains('\0') => {
                    Action::Type(text.clone())
                }
                _ => return Err(Refusal::bad(format!("type has a text of 1 to {MOST_TEXT} characters"))),
            },
            "key" => match map.get("keys") {
                Some(Value::Array(keys)) if !keys.is_empty() && keys.len() <= MOST_KEYS => {
                    Action::Key(keys.iter().map(|key| word(key, "a key")).collect::<Result<_, _>>()?)
                }
                _ => return Err(Refusal::bad(format!("key has 1 to {MOST_KEYS} keys"))),
            },
            "wait" => match map.get("ms").and_then(Value::as_u64) {
                Some(ms @ 50..=3000) => Action::Wait(ms),
                _ => return Err(Refusal::bad("wait takes 50 to 3000 milliseconds")),
            },
            _ => match map.get("lines").and_then(Value::as_i64) {
                Some(lines) if lines != 0 && lines.unsigned_abs() <= MOST_LINES as u64 => Action::Scroll(lines),
                _ => return Err(Refusal::bad(format!("scroll has lines, not 0, at most {MOST_LINES} either way"))),
            },
        })
    }

    fn to_value(&self) -> Value {
        match self {
            Action::Click | Action::Focus => json!({ "kind": self.kind() }),
            Action::Type(text) => json!({ "kind": "type", "text": text }),
            Action::Key(keys) => json!({ "kind": "key", "keys": keys }),
            Action::Wait(ms) => json!({ "kind": "wait", "ms": ms }),
            Action::Scroll(lines) => json!({ "kind": "scroll", "lines": lines }),
        }
    }
}

impl Step {
    fn parse(value: &Value) -> Result<Step, Refusal> {
        let Value::Object(map) = value else { return Err(Refusal::bad("a step is an object")) };
        only_keys(map, &["selector", "action"], "a step")?;
        let selector = Selector::parse(map.get("selector").ok_or_else(|| Refusal::bad("a step has a selector"))?)?;
        if selector.reference.is_some() {
            return Err(Refusal::bad("a step names its element by role and name: a ref belongs to one frame"));
        }
        let action = Action::parse(map.get("action").ok_or_else(|| Refusal::bad("a step has an action"))?)?;
        Ok(Step { selector, action })
    }

    fn to_value(&self) -> Value {
        json!({ "selector": self.selector.to_value(), "action": self.action.to_value() })
    }
}

impl Request {
    /// A request of `op` with nothing else said: what the host itself asks of an adapter, and what the tests fill in.
    pub fn of(op: Op) -> Request {
        Request {
            op,
            thread: None,
            lease: None,
            window: None,
            generation: None,
            frame: None,
            selector: None,
            action: None,
            scope: Scope::Window,
            recipe: None,
            image: false,
            image_bound: None,
        }
    }

    /// What an adapter is called with, read back: the request, and the host's context that stands beside it. A call that carries no whole context was not
    /// made by the controller, and an adapter that is given one refuses it.
    pub fn unforwarded(value: &Value) -> Result<(Request, Host), Refusal> {
        let host = Host::of(value).ok_or_else(|| Refusal::new(Code::NotConnected, "the controller did not vouch for this request"))?;
        let mut bare = value.clone();
        if let Value::Object(map) = &mut bare {
            map.remove(HOST_KEY);
        }
        Request::parse(&bare).map(|request| (request, host))
    }

    /// A request that has no keys but the ones of `op`; the state it is asked in is not looked at here.
    pub fn parse(value: &Value) -> Result<Request, Refusal> {
        let Value::Object(map) = value else { return Err(Refusal::bad("a request is a JSON object")) };
        only_keys(map, &REQUEST_KEYS, "a request")?;
        match map.get("v") {
            Some(version) if version.as_u64() == Some(VERSION) => {}
            Some(_) => return Err(Refusal::bad(format!("v is {VERSION}"))),
            None => return Err(Refusal::bad("a request has a v")),
        }
        let op = match map.get("op") {
            Some(Value::String(op)) => Op::parse(op).ok_or_else(|| {
                Refusal::bad(format!("`{op}` is not an op ({})", Op::ALL.map(Op::word).join(", ")))
            })?,
            _ => return Err(Refusal::bad("a request has an op")),
        };
        let scope = match map.get("scope") {
            None | Some(Value::Null) => Scope::Window,
            Some(Value::String(scope)) => Scope::parse(scope).ok_or_else(|| Refusal::bad("scope is window or display"))?,
            Some(_) => return Err(Refusal::bad("scope is window or display")),
        };
        let selector = map.get("selector").filter(|value| !value.is_null()).map(Selector::parse).transpose()?;
        let action = map.get("action").filter(|value| !value.is_null()).map(Action::parse).transpose()?;
        let recipe = match map.get("recipe") {
            None | Some(Value::Null) => None,
            Some(Value::Array(steps)) if steps.len() <= MOST_STEPS => Some(steps.iter().map(Step::parse).collect::<Result<_, _>>()?),
            Some(_) => return Err(Refusal::bad(format!("recipe is a list of at most {MOST_STEPS} steps"))),
        };
        let (image, image_bound) = match map.get("image") {
            None | Some(Value::Null) => (false, None),
            Some(Value::Bool(image)) => (*image, None),
            Some(Value::Object(bound)) => {
                only_keys(bound, &["max_side", "max_bytes"], "image")?;
                let side = bound.get("max_side").and_then(Value::as_u64).and_then(|side| u32::try_from(side).ok()).filter(|side| *side >= 1);
                let bytes = bound.get("max_bytes").and_then(Value::as_u64).filter(|bytes| *bytes >= 1);
                match (side, bytes) {
                    (Some(side), Some(bytes)) => (true, Some(ImageBound { side, bytes })),
                    _ => return Err(Refusal::bad("image has a max_side and a max_bytes, each a whole number from 1")),
                }
            }
            Some(_) => return Err(Refusal::bad("image is true, false or a bound")),
        };
        let request = Request {
            op,
            thread: opaque(map, "thread")?,
            lease: opaque(map, "lease")?,
            window: opaque(map, "window")?,
            generation: opaque(map, "generation")?,
            frame: opaque(map, "frame")?,
            selector,
            action,
            scope,
            recipe,
            image,
            image_bound,
        };
        request.shaped()?;
        Ok(request)
    }

    /// What each op takes: the shape of the request, apart from the state it is asked in.
    fn shaped(&self) -> Result<(), Refusal> {
        let has = |present: bool, key: &str| {
            if present { Ok(()) } else { Err(Refusal::bad(format!("{} needs {key}", self.op.word()))) }
        };
        let has_not = |present: bool, key: &str| {
            if present { Err(Refusal::bad(format!("{} takes no {key}", self.op.word()))) } else { Ok(()) }
        };
        let held = |request: &Request| -> Result<(), Refusal> {
            has(request.lease.is_some(), "lease")?;
            // The host names no window for a lease of the display, and the scope says which it is: the lease is what such a request is held to.
            has(request.window.is_some() || request.scope == Scope::Display, "window")?;
            has(request.generation.is_some(), "generation")?;
            has(request.frame.is_some(), "frame")
        };
        if self.image && self.op != Op::Preview {
            return Err(Refusal::bad(format!("{} takes no image", self.op.word())));
        }
        match self.op {
            Op::Preview => {
                has_not(self.recipe.is_some(), "recipe")?;
                if self.image {
                    held(self)?;
                }
                if self.action.is_some() {
                    has(self.selector.is_some(), "selector")?;
                }
            }
            Op::Show => {
                held(self)?;
                has(self.selector.is_some(), "selector")?;
                has_not(self.action.is_some(), "action")?;
                has_not(self.recipe.is_some(), "recipe")?;
            }
            Op::Act => {
                held(self)?;
                has(self.selector.is_some(), "selector")?;
                has(self.action.is_some(), "action")?;
                has_not(self.recipe.is_some(), "recipe")?;
            }
            Op::Pause | Op::Stop | Op::Resume => {
                has_not(self.selector.is_some(), "selector")?;
                has_not(self.action.is_some(), "action")?;
                has_not(self.recipe.is_some(), "recipe")?;
                if self.op == Op::Resume {
                    has(self.lease.is_some(), "lease")?;
                }
            }
            Op::Replay => {
                has(self.lease.is_some(), "lease")?;
                has(self.window.is_some(), "window")?;
                has(self.generation.is_some(), "generation")?;
                has_not(self.selector.is_some(), "selector")?;
                has_not(self.action.is_some(), "action")?;
            }
        }
        Ok(())
    }

    /// The request as the JSON it came from: only the keys it has, in a fixed order.
    pub fn to_value(&self) -> Value {
        let mut map = Map::new();
        map.insert("v".to_string(), json!(VERSION));
        map.insert("op".to_string(), json!(self.op.word()));
        for (key, text) in [
            ("thread", &self.thread),
            ("lease", &self.lease),
            ("window", &self.window),
            ("generation", &self.generation),
            ("frame", &self.frame),
        ] {
            if let Some(text) = text {
                map.insert(key.to_string(), json!(text));
            }
        }
        if let Some(selector) = &self.selector {
            map.insert("selector".to_string(), selector.to_value());
        }
        if let Some(action) = &self.action {
            map.insert("action".to_string(), action.to_value());
        }
        if self.scope != Scope::Window {
            map.insert("scope".to_string(), json!(self.scope.word()));
        }
        if let Some(bound) = self.image_bound {
            map.insert("image".to_string(), json!({ "max_side": bound.side, "max_bytes": bound.bytes }));
        } else if self.image {
            map.insert("image".to_string(), json!(true));
        }
        if let Some(recipe) = &self.recipe {
            map.insert("recipe".to_string(), Value::Array(recipe.iter().map(Step::to_value).collect()));
        }
        Value::Object(map)
    }
}

/// A reply, as the agent reads it and as an adapter writes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Response {
    pub ok: bool,
    pub reason: String,
    /// Why not, when not `ok`.
    pub code: Option<Code>,
    /// The elements of the window, first: a tree is the cheap way to look.
    pub tree: Option<Value>,
    /// What was seen or done: the window's facts, the element's, a picture's name, what the screen showed after.
    pub evidence: Option<Value>,
    pub lease: Option<String>,
    pub window: Option<String>,
    pub generation: Option<String>,
    pub frame: Option<String>,
}

impl Response {
    pub fn yes(reason: impl Into<String>) -> Response {
        Response { ok: true, reason: reason.into(), ..Response::default() }
    }

    pub fn no(code: Code, reason: impl Into<String>) -> Response {
        Response { ok: false, reason: reason.into(), code: Some(code), ..Response::default() }
    }

    /// What an adapter said, read the careful way: only an object with `ok: true` is a yes, and a no with a code that is not known is a `failed`.
    pub fn of(value: &Value) -> Response {
        let Value::Object(map) = value else { return Response::no(Code::Failed, "the adapter's reply is not an object") };
        let text = |key: &str| map.get(key).and_then(Value::as_str).map(str::to_string);
        let ok = map.get("ok").and_then(Value::as_bool);
        let reason = text("reason").unwrap_or_default();
        let (ok, code) = match ok {
            Some(true) => (true, None),
            Some(false) => (false, Some(text("code").and_then(|word| Code::parse(&word)).unwrap_or(Code::Failed))),
            None => return Response::no(Code::Failed, "the adapter's reply has no ok"),
        };
        Response {
            ok,
            reason,
            code,
            tree: map.get("tree").filter(|value| !value.is_null()).cloned(),
            evidence: map.get("evidence").filter(|value| !value.is_null()).cloned(),
            lease: text("lease"),
            window: text("window"),
            generation: text("generation"),
            frame: text("frame"),
        }
    }

    pub fn to_value(&self) -> Value {
        let mut map = Map::new();
        map.insert("v".to_string(), json!(VERSION));
        map.insert("ok".to_string(), json!(self.ok));
        map.insert("reason".to_string(), json!(self.reason));
        if let (false, Some(code)) = (self.ok, self.code) {
            map.insert("code".to_string(), json!(code.word()));
        }
        for (key, value) in [("tree", &self.tree), ("evidence", &self.evidence)] {
            if let Some(value) = value {
                map.insert(key.to_string(), value.clone());
            }
        }
        for (key, text) in [("lease", &self.lease), ("window", &self.window), ("generation", &self.generation), ("frame", &self.frame)] {
            if let Some(text) = text {
                map.insert(key.to_string(), json!(text));
            }
        }
        Value::Object(map)
    }
}

impl From<Refusal> for Response {
    fn from(refusal: Refusal) -> Response {
        Response::no(refusal.code, refusal.reason)
    }
}

/// What the lease says of itself, for an adapter that has to know what it is working under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeaseFacts {
    pub id: String,
    pub thread: String,
    pub window: String,
    pub generation: String,
    pub frame: Option<String>,
    pub scope: Scope,
    pub authority: Authority,
    /// How long it still holds, in milliseconds.
    pub left_ms: u64,
    pub paused: bool,
}

/// What the host knows and the agent cannot say: handed to an adapter beside the request, under `HOST_KEY`.
#[derive(Clone, Debug, PartialEq)]
pub struct Host {
    /// The Thread the host authenticated.
    pub thread: String,
    pub caller: Caller,
    /// The host's own clock, in milliseconds since it began.
    pub now_ms: u64,
    pub lease: Option<LeaseFacts>,
    /// The facts of the element once it is found (role, name, whether it is protected), as the backend told them.
    pub target: Option<Value>,
}

impl Host {
    pub fn to_value(&self) -> Value {
        let mut map = Map::new();
        map.insert("thread".to_string(), json!(self.thread));
        map.insert("caller".to_string(), json!(self.caller.word()));
        map.insert("now_ms".to_string(), json!(self.now_ms));
        if let Some(lease) = &self.lease {
            map.insert(
                "lease".to_string(),
                json!({
                    "id": lease.id,
                    "thread": lease.thread,
                    "window": lease.window,
                    "generation": lease.generation,
                    "frame": lease.frame,
                    "scope": lease.scope.word(),
                    "authority": lease.authority.word(),
                    "left_ms": lease.left_ms,
                    "paused": lease.paused,
                }),
            );
        }
        if let Some(target) = &self.target {
            map.insert("target".to_string(), target.clone());
        }
        Value::Object(map)
    }

    /// The host's context in a request that the controller forwarded, none when there is not one or it is not whole: an adapter that gets none refuses.
    pub fn of(request: &Value) -> Option<Host> {
        let map = request.get(HOST_KEY)?.as_object()?;
        let text = |map: &Map<String, Value>, key: &str| map.get(key).and_then(Value::as_str).map(str::to_string);
        let lease = match map.get("lease") {
            None | Some(Value::Null) => None,
            Some(Value::Object(lease)) => Some(LeaseFacts {
                id: text(lease, "id")?,
                thread: text(lease, "thread")?,
                window: text(lease, "window")?,
                generation: text(lease, "generation")?,
                frame: text(lease, "frame"),
                scope: Scope::parse(&text(lease, "scope")?)?,
                authority: Authority::parse(&text(lease, "authority")?)?,
                left_ms: lease.get("left_ms")?.as_u64()?,
                paused: lease.get("paused")?.as_bool()?,
            }),
            Some(_) => return None,
        };
        Some(Host {
            thread: text(map, "thread")?,
            caller: Caller::parse(&text(map, "caller")?)?,
            now_ms: map.get("now_ms")?.as_u64()?,
            lease,
            target: map.get("target").filter(|value| !value.is_null()).cloned(),
        })
    }
}

/// The request with the host's context beside it: what an adapter is called with.
pub fn forwarded(request: &Request, host: &Host) -> Value {
    let mut value = request.to_value();
    if let Value::Object(map) = &mut value {
        map.insert(HOST_KEY.to_string(), host.to_value());
    }
    value
}

/// An adapter, as the controller calls it: the one boundary of the version.
pub trait Adapter: Send + Sync {
    fn handle(&self, request: &Value) -> Value;

    /// Said to the policy, by the controller, when the platform answered that the step that this policy has just let through for `thread` was done. A policy that
    /// notes something at the moment it lets a step through, and must not take it back unless the step was done, learns here that it was. A step that is refused, dropped
    /// or never answered is never said, and the policy then leaves its notes as they are.
    fn delivered(&self, _thread: &str) {}
}

impl<F: Fn(&Value) -> Value + Send + Sync> Adapter for F {
    fn handle(&self, request: &Value) -> Value {
        self(request)
    }
}

/// The front door, with the host's context never given: an agent's words and nobody behind them. It fails closed (`not_connected`) for everything
/// but `stop` and `pause`, which only take power away.
pub fn handle(request: &Value) -> Value {
    Controller::unwired().handle(&Asker::unknown(), request)
}

/// The one controller of the app, once the host has built it: the bridge that carries an agent's words in, and the voice, find it here, so that there is never
/// a second of anything.
static SHARED: Mutex<Option<Arc<Controller>>> = Mutex::new(None);

/// The host hands over the controller it built. A second is refused and comes back; the first stays.
pub fn install(controller: Arc<Controller>) -> Result<(), Arc<Controller>> {
    let mut shared = SHARED.locked();
    if shared.is_some() {
        return Err(controller);
    }
    *shared = Some(controller);
    Ok(())
}

/// The controller the host handed over, if it has.
pub fn shared() -> Option<Arc<Controller>> {
    SHARED.locked().clone()
}

/// The agent's door, for the code that carries its words to the app: `asker` is what the host authenticated (the Thread, and that it is an agent), `request`
/// the agent's own words. Until the host has installed the controller it fails closed.
pub fn door(asker: &Asker, request: &Value) -> Value {
    match shared() {
        Some(controller) => controller.handle(asker, request),
        None => Response::from(Refusal::new(Code::NotConnected, "attended window control is not set up: nothing was done")).to_value(),
    }
}

/// Takes the controller back: every door of window control is closed again (`Live::close` is how the host turns the switch off), and a test that stood one in lets go of it.
pub fn uninstall() {
    *SHARED.locked() = None;
    live::forget();
}

/// Who is asking, as the host knows it: the Thread it authenticated and the kind of caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asker {
    pub thread: String,
    pub caller: Caller,
}

impl Asker {
    pub fn new(thread: impl Into<String>, caller: Caller) -> Asker {
        Asker { thread: thread.into(), caller }
    }

    /// Nobody the host knows: no Thread.
    pub fn unknown() -> Asker {
        Asker { thread: String::new(), caller: Caller::Agent }
    }
}
