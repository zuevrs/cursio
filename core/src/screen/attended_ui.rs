//! What a person sees and presses while an agent is shown their screen, as plain data with no window in it.
//!
//! An attended share is a lease on the desktop that one Thread holds, for one window or one display, that the person can see and end at any
//! moment. The share itself (which window is bound, what a click does, the one lease) belongs to a controller. This is the other side of it:
//! what the Thread's composer, the strip and the marks over the screen show of the share, and what a press of the person asks for. It decides
//! nothing about authority:
//!
//! - a press becomes a [`Request`], and what the controller answers comes back as an [`Event`];
//! - a display is only ever looked at: no request can give one more (`Preview::new`, `Ui::apply`);
//! - a whole screen is lent only for a picture of it that the person was shown, and a yes that names it: the first press of Start showing on its card asks for the picture, the card then shows
//!   it, and the press that follows is the yes, which carries the picture's word (`Request::Grant::picture`, `Event::Pictured`);
//! - what an agent writes in a request is never consent: the only consent is a press of the person, kept as an approval that is used once
//!   (`Ui::take_approval`);
//! - until a host is installed ([`install`]) every request that reaches [`handle`] is refused, and until a controller is connected ([`connect`]) a press
//!   begins nothing and the screen's button is not offered.
//!
//! The boundary of the first version is [`handle`]: one JSON object in, one out. Keys in: `v` (1), `op` (`preview`, `show`, `act`, `pause`,
//! `stop`, `resume` or `replay`), `thread`, `lease`, `window`, `generation`, `frame` (opaque strings that are only compared with what the
//! controller holds, never used to find anything), `selector` and `action`, and `scope` (`window` or `display`). Keys out: `ok`, `reason`
//! and, where there is something to tell, `evidence`. The words of the window are not here: the Thread turns these facts into its own text.

// The Thread's button, the strip and the marks are connected to this one piece at a time; until the last of them is, some of it is reached by
// its tests alone.
#![allow(dead_code)]

use super::Program;
use serde_json::{Value, json};
use std::sync::Arc;

pub mod hud;
pub mod visual;
mod voice;
// What the Thread's window reads of a share: a build without the window has no reader for most of it.
#[allow(unused_imports)]
pub use voice::{Came, Command, Done, Frame, Phase, Ring, Voice, command, voice};

/// The version of the boundary that [`handle`] speaks.
pub const VERSION: u64 = 1;

/// A rectangle on the screen, in points, with y going down as the windows of `screen` are counted.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    /// Whether the point is inside it.
    pub fn holds(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    fn valid(&self) -> bool {
        self.w > 0.0 && self.h > 0.0 && self.right() > self.x && self.bottom() > self.y
            && [self.x, self.y, self.right(), self.bottom()].into_iter().all(f64::is_finite)
    }

    /// The part of it that lies inside `bounds`: none where they do not meet.
    pub fn within(&self, bounds: &Rect) -> Option<Rect> {
        // min/max would silently replace a NaN edge with the other rectangle's edge.
        if !self.valid() || !bounds.valid() {
            return None;
        }
        let (left, top) = (self.x.max(bounds.x), self.y.max(bounds.y));
        let (right, bottom) = (self.right().min(bounds.right()), self.bottom().min(bounds.bottom()));
        (right > left && bottom > top).then(|| Rect::new(left, top, right - left, bottom - top))
    }

    /// This rectangle moved, and no smaller, so that it lies inside `bounds`; one that is bigger than `bounds` is put at its corner.
    pub fn kept_inside(&self, bounds: &Rect) -> Rect {
        let x = self.x.min(bounds.right() - self.w).max(bounds.x);
        let y = self.y.min(bounds.bottom() - self.h).max(bounds.y);
        Rect::new(x, y, self.w, self.h)
    }
}

/// What a share is aimed at: one window, or one display.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    Window { id: u32, app: String, title: String },
    Display { id: u32, name: String },
}

impl Scope {
    /// `window` or `display`, as the boundary says it.
    pub fn kind(&self) -> &'static str {
        match self {
            Scope::Window { .. } => "window",
            Scope::Display { .. } => "display",
        }
    }

    pub fn is_display(&self) -> bool {
        matches!(self, Scope::Display { .. })
    }
}

/// What the agent may do with what it is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// It looks (pictures, the elements of the window) and marks things for the person to see. It never clicks or types.
    Look,
    /// It also works the one window, which the person said yes to, and never a display.
    Work,
}

impl Reach {
    pub fn as_str(self) -> &'static str {
        match self {
            Reach::Look => "look",
            Reach::Work => "work",
        }
    }
}

/// Who gets the pictures: the agent of the Thread, and the computer it runs on (none: this one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipient {
    pub agent: String,
    pub computer: Option<String>,
}

/// Who asked for the share: the person pressed the screen button, or the agent asked to see something and the person is asked to allow it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Person,
    Agent,
}

/// A thing the person is told before anything is given, besides who gets what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// The whole display is seen: every app on it and what its notifications say.
    WholeDisplay,
    /// The agent looks and marks, and clicks or types nothing.
    ViewOnly,
    /// The agent may work this one window, each step shown first.
    WorksOneWindow,
    /// Pictures of it reach the model through the agent.
    PicturesLeave,
    /// Passwords and protected fields are left to the person.
    PasswordsManual,
}

/// A picture of a whole screen that the person is shown before they are asked whether to show it, made for them alone: nothing of it goes to an agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// The word for this very picture: the person's yes names it, so that it is a yes to what they were shown and to nothing else.
    pub id: String,
    pub width: u32,
    pub height: u32,
    /// The bytes of a PNG.
    pub png: Arc<Vec<u8>>,
}

/// What the person is shown before a share begins: who gets it, what of the screen, how far it reaches, and the things to know. New kinds of note are added at the end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    pub recipient: Recipient,
    pub scope: Scope,
    pub reach: Reach,
    pub by: Asked,
    pub notes: Vec<Note>,
    /// The picture of a whole screen that the person was shown after they pressed Start showing on the card that warned them, and before they are asked again: none for a window, and none until the
    /// controller has made it. The press that follows it is the yes to this picture.
    pub picture: Option<Picture>,
}

impl Preview {
    /// The preview of a share of `scope` that is to reach as far as `wants`. A display never reaches further than a look, whatever is asked.
    pub fn new(recipient: Recipient, scope: Scope, wants: Reach, by: Asked) -> Preview {
        let reach = if scope.is_display() { Reach::Look } else { wants };
        let mut notes = Vec::new();
        if scope.is_display() {
            notes.push(Note::WholeDisplay);
        }
        notes.push(if reach == Reach::Work { Note::WorksOneWindow } else { Note::ViewOnly });
        notes.push(Note::PicturesLeave);
        if reach == Reach::Work {
            notes.push(Note::PasswordsManual);
        }
        Preview { recipient, scope, reach, by, notes, picture: None }
    }
}

/// Why a share stands still. It is the person who goes on, never the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseWhy {
    /// The person pressed Pause.
    Person,
    /// The person's hands are on the mouse or the keyboard.
    Typing,
    /// The person is talking to the agent, asking what it meant.
    Speaking,
    /// The shared window is no longer in front, or Cursio left the front.
    Away,
    /// The window moved or changed, and what the agent saw is no longer what is there.
    Changed,
    /// The agent asked to wait, so that the person can look or answer.
    Agent,
}

/// What a press of the person was turned away for, in the words that the platform gave, until the person presses anything else: the strip says it where their eyes are, because a refusal that is only
/// written down is a button that did nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Turned {
    /// "Switch to" was turned away: the app did not come in front.
    Front(String),
    /// Go on was turned away for a reason that is not the keyboard being in another window (that is `PauseWhy::Away`, said as it always was).
    Resume(String),
}

/// Why a share is over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EndWhy {
    /// The person pressed Stop.
    Person,
    /// The person pressed Escape twice.
    DoubleEscape,
    /// The shared window is closed.
    WindowGone,
    /// The Thread was closed.
    ThreadClosed,
    /// Cursio quit.
    Quit,
    /// It did not begin: what the controller said.
    Refused(String),
    /// The controller lost its hold of the window or the display: what it said.
    Lost(String),
    /// The agent said it is done.
    Agent,
}

/// An element the agent points at: where it is in the shared window, what it is called, and what is said about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Highlight {
    pub rect: Rect,
    pub label: String,
    pub says: String,
    /// The agent is about to do something to it (what is in `says` is the action) and does not only point at it.
    pub doing: bool,
}

/// An element the agent wants to do something to, as the person is told before it is done.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub selector: String,
    pub label: String,
    pub action: String,
    pub rect: Rect,
}

/// What may not be done without a separate, fresh yes of the person on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Risk {
    Send,
    Delete,
    Permission,
    Payment,
}

/// What the person does with their own hands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manual {
    Password,
    Protected,
}

/// What a question to the person is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskKind {
    /// Let the agent work this window, beginning with this element.
    Target,
    /// One step that may not be taken without its own yes.
    Risky(Risk),
    /// A step that only the person takes.
    Manual(Manual),
    /// The right to work this window, with no step in it: the words of the person waited for it. New kinds are added at the end.
    Work,
}

/// A question on the screen that waits for the person.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub id: u64,
    pub kind: AskKind,
    pub target: Target,
}

/// A share that goes on: what it is of, how far it reaches, and what it shows now.
#[derive(Clone, Debug, PartialEq)]
pub struct Live {
    /// Who is shown it, by the name the Thread gave when the share was begun.
    pub agent: String,
    pub scope: Scope,
    pub reach: Reach,
    /// Where the shared window or display is on the screen, as far as is known.
    pub frame: Option<Rect>,
    pub paused: Option<PauseWhy>,
    /// Whether the agent's microphone, the person's voice to it, is open.
    pub listening: bool,
    pub marking: Option<Highlight>,
    pub asking: Option<Ask>,
    /// The person pressed "Switch to" and the app of the shared window has the keyboard (`Event::Handed`): the strip over that app is what they see and press, and the one way that what they say is heard for
    /// the agent from there. It is over the moment the app has not the keyboard, a third app is in front, the strip is lost or the share ends, and nothing but the person's next press begins it again.
    pub handed: bool,
    /// What the last press of the person was turned away for, where it was (`Event::Turned`).
    pub turned: Option<Turned>,
    /// Feedback only. Never change keyboard ownership or microphone authority.
    pub covered: bool,
}

impl Live {
    fn voice_control(&self) -> bool {
        self.handed && self.listening && self.paused.is_none() && self.turned.is_none() && self.reach == Reach::Work
    }
}

/// How a share ended, until the person has seen it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    pub why: EndWhy,
    pub scope: Option<Scope>,
    /// Who was to be shown it.
    pub agent: String,
}

/// Where a share stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Nothing is shared.
    Idle,
    /// The person has seen who gets what and has not said yes.
    Preview(Preview),
    /// The person said yes and the controller has not answered.
    Starting(Preview),
    Live(Live),
    /// It is over, and the person is told so, clearly, until they have seen it (`Ui::dismiss`).
    Ended(Ended),
}

/// What a press asks of the controller. Nothing here is done by the press itself.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// The person's press of Start showing. For a window it is the yes. For a whole screen the first press (`picture` none) asks to be shown a picture of it, and the press that follows the picture is the
    /// yes, which names it.
    Grant { owner: String, recipient: Recipient, scope: Scope, picture: Option<String> },
    Pause,
    Resume,
    Stop(EndWhy),
    /// The person's answer to a question on the screen.
    Answer { ask: u64, allow: bool },
    /// The microphone of the strip, asked for or shut. Asked for, it is not open until the controller says so (`Event::Listening`).
    Listen(bool),
    /// The person gives the agent the right to work the window that is shown, which was given for a look. It is no yes to any step: each is asked for on its own.
    Work { scope: Scope },
    /// The person takes the right to work the window back to a look alone. Added at the end.
    Look { scope: Scope },
    /// The person's press of "Switch to" for the app of the window that is shown: it is asked to come in front, and nothing else is asked or given. Added at the end.
    Front,
    /// The screen is handed back: the microphone that the strip opened is shut, the hand-over ends, and the lease is held back as the person's own pause. Added at the end.
    Back,
    /// One press from a call's view-only menu. Only the matching successful upgrade can finish this hand-over.
    WorkAndFront { owner: String, scope: Scope, epoch: u64 },
    /// The person returns to the same paused window with its existing rights.
    FrontAndResume { owner: String, scope: Scope, epoch: u64 },
}

/// What the controller tells the screen.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Granted { frame: Option<Rect> },
    /// The shared window or display is at this place on the screen now: a ring that was put over the place it had is taken off (`ring_is_left_behind`).
    Moved(Rect),
    Paused(PauseWhy),
    Resumed,
    Reach(Reach),
    Marked(Highlight),
    Unmarked,
    Asks(Ask),
    Ended(EndWhy),
    /// The microphone of the strip is open or is not: the one thing that lights it.
    Listening(bool),
    /// The question with this number is not asked any more: it ran out, or the controller took it back. Added at the end.
    Unasked(u64),
    /// The picture of the whole screen that the person asked to be shown before they say yes to it: the card that asked shows it, and nothing starts. Added at the end.
    Pictured(Picture),
    /// The picture of the window that the agent was handed in its last look, once it was written to the agent: the Voice screen shows it, and nothing newer. Added at the end.
    Seen(Frame),
    /// What the agent points at, in the frame that its point named (none where the controller did not say): as `Marked`, and drawn over a picture only while that picture is of that frame. Added at the end.
    Pointed { frame: Option<String>, highlight: Highlight },
    /// A step that the platform confirmed it carried out. Added at the end.
    Worked(Done),
    /// The app of the shared window has the keyboard by the person's press of "Switch to" (`true`), or is handed back: it has not the keyboard any more, a third app is in front, or the strip is lost (`false`). Added at the end.
    Handed(bool),
    /// A press of the person was turned away, and why. Added at the end.
    Turned(Turned),
    Covered,
    /// The outline of the question with this number is taken off, because the window it was drawn over is somewhere else now: the question stays, is answered as it was, and is not asked again. Added at the end.
    Unringed(u64),
}

/// What a press of the person can mean, before it is a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    Share,
    Cancel,
    Pause,
    Resume,
    Stop,
    DoubleEscape,
    Allow(u64),
    Refuse(u64),
    Listen(bool),
    /// The Thread that holds the share is closed: nothing is shown to an agent that no Thread holds, and nobody is left to be told how it ended.
    Close,
    /// The person's press on the permission control: the agent may work the window that is shown (`Reach::Work`), or only look at it (`Reach::Look`). It is no yes to any step, and what the screen
    /// shows changes only when the controller says the right is as asked (`Event::Reach`). Added at the end.
    Access(Reach),
    /// The person's press of "Switch to" for the app of the window that is shown, so that the app that holds the keyboard is the window's, as working it needs. It asks for nothing else and gives nothing:
    /// the share stands as it was, a pause is left only by the person's own go on, and a whole screen has no app to bring. Added at the end.
    Front,
    /// The strip that stands for a hand-over is lost: nothing is heard for the agent from the app of the window any more, and the lease is held back. It is never a go on. Added at the end.
    Back,
}

/// Why the screen button begins nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cannot {
    /// Another Thread holds the one share.
    Busy,
    /// The Thread's agent is on another computer, which cannot be shown this one.
    Remote,
    /// The Thread has no agent to show it to.
    NoAgent,
}

/// What words, said or typed, wait for before anything is done: what only the person gives, on the screen and by hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    /// The right to work the window: the share was given for a look only.
    pub authority: bool,
    /// The yes to the one step that waits.
    pub approval: bool,
}

impl Needs {
    /// What an answer of the controller to words says they wait for (`evidence.needs`), or none where it says nothing of the kind. Only that a thing is waited for is read: no word of the
    /// answer is taken as it came, and none of it is a yes.
    pub fn of(reply: &Value) -> Option<Needs> {
        let said = reply.get("evidence")?.get("needs")?.as_object()?;
        let needs = Needs { authority: said.contains_key("authority"), approval: said.contains_key("approval") };
        (needs.authority || needs.approval).then_some(needs)
    }
}

/// Two presses of Escape close together: how a person takes a share back without looking for a button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EscapeTwice {
    last: Option<u64>,
}

impl EscapeTwice {
    /// How close the two presses are, in milliseconds.
    pub const WITHIN_MS: u64 = 700;

    /// A press of Escape at `at_ms`, on any clock that only goes forward. True for the second of two that are close together; the pair is then used
    /// up, so that a third press begins a new one.
    pub fn press(&mut self, at_ms: u64) -> bool {
        match self.last.take() {
            Some(before) if at_ms.saturating_sub(before) <= Self::WITHIN_MS => true,
            _ => {
                self.last = Some(at_ms);
                false
            }
        }
    }

    /// Any other key or click between the two presses makes them two separate ones.
    pub fn reset(&mut self) {
        self.last = None;
    }
}

/// What the controller last observed of the shared window, so that what an agent points at can be told from what is there. Every selector that
/// the agent may name is one of these, in the frame that is current.
#[derive(Clone, Debug, PartialEq)]
pub struct Observed {
    pub window: String,
    pub generation: String,
    pub frame: String,
    pub elements: Vec<Element>,
}

/// One element of an observation.
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    pub selector: String,
    pub label: String,
    pub rect: Rect,
    /// A field that only the person fills (a password).
    pub protected: bool,
    /// What the guard says taking this step is, where it is one of the risky kinds.
    pub risk: Option<Risk>,
}

/// A yes of the person for one element and one action, in the frame it was given in. It is used once.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Approval {
    frame: String,
    selector: String,
    action: String,
}

/// How far a ring over the picture of the Voice screen has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// The agent pointed at the element: the ring is over the picture of the frame that the point named, and over no other.
    Pointed,
    /// The platform confirmed the step: the ring stays on that picture as the record of what was worked.
    Taken,
    /// The first picture after the step, which is the step's own result, has it too, and the next one has not.
    Carried,
}

/// A ring over the picture of the Voice screen: the element, and the frame that the agent named when it pointed at it. Kept apart from the mark that the panels over the screen draw, which goes
/// when a step is taken.
#[derive(Clone, Debug, PartialEq)]
struct Pinned {
    mark: Highlight,
    frame: String,
    stage: Stage,
}

/// Only a regular Resume may be acknowledged through the agent boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResumePress {
    Direct,
    Switch,
}

/// A picker choice applies to one new window only. Turning prompts off
/// declines risky actions, never grants blanket approval.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowAccess {
    Watch,
    Point,
    #[default]
    Act,
    ActBlockRisk,
}

impl WindowAccess {
    pub fn for_scope(self, display: bool) -> Self {
        if display { Self::Watch } else { self }
    }

    pub fn acts(self) -> bool {
        matches!(self, Self::Act | Self::ActBlockRisk)
    }
}

/// The picker grants exactly this window once. Host readiness and the
/// first send may arrive in either order, even after the picker is gone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowGrant {
    pub owner: String,
    pub call: Option<u64>,
    pub window: u32,
    pub access: WindowAccess,
    pub attempt: (u64, u64),
    pub sent: Option<u64>,
    pub armed: bool,
}

/// The screen's side of one share. One at a time: there is one lease on the desktop.
#[derive(Clone, Debug, PartialEq)]
pub struct Ui {
    grant: Option<WindowGrant>,
    review: Option<(u64, super::attended::Review)>,
    /// Only a choice made in a call belongs to it. A share opened from the Thread can outlive any call.
    call: Option<u64>,
    step: Step,
    /// Only a controller point has a window snapshot. An unknown place
    /// suppresses the panel even if an earlier point had a known window.
    pub point_area: PointArea,
    owner: Option<String>,
    revision: u64,
    /// Changes to control invalidate an open menu or an outstanding hand-over. New pictures alone do not.
    access_epoch: u64,
    share_generation: u64,
    // A microphone or handover may disappear and return between two call ticks.
    voice_epoch: u64,
    observed: Option<Observed>,
    approvals: Vec<Approval>,
    next_ask: u64,
    resume: Option<ResumePress>,
    /// The picture that the agent was handed in its last look under the lease that goes on, and the ring that is drawn over it (`voice`). Both go with the lease.
    seen: Option<Frame>,
    ring: Option<Pinned>,
    /// The last step that the platform confirmed under the lease that goes on.
    done: Option<Done>,
    steps_done: u64,
    unverified: bool,
    progress: hud::Progress,
    /// The strip over the screen is up, as the app that draws it says (`strip_is`).
    strip_open: bool,
    /// How many times the person pressed "Switch to" for a share that goes on (`Intent::Front`), and whether the last of those has not been answered yet (`Event::Handed`, `Event::Turned`): what a
    /// conversation that follows the person asks, to tell their own press from an app that came to the front for another reason.
    fronts: u64,
    fronting: bool,
}

/// Whether a ring over `ring` is left behind where the window was, now that the window is told to be at `now` (and was at `was`, where that is known). A ring is over a place on the screen and
/// not on the window, so where the window goes somewhere else it points at what the window had there. It stands only where it can be of the place the window has now: it lies over the window as it
/// is and did not lie over it as it was. A ring that lies over both cannot be told from the old one and goes, for a ring that points at the wrong thing is worse than none; and the word
/// that the window is where it was changes nothing.
fn ring_is_left_behind(ring: &Rect, was: Option<Rect>, now: Rect) -> bool {
    if was == Some(now) {
        return false;
    }
    let lies_over = |window: &Rect| ring.within(window).is_some();
    !lies_over(&now) || was.is_some_and(|was| lies_over(&was))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointArea {
    /// Work and confirmation use the existing strip.
    Standard,
    /// The current point has no authorized window position.
    Unknown,
    Window(Rect),
}

impl Default for Ui {
    fn default() -> Self {
        Ui::new()
    }
}

impl Ui {
    pub fn new() -> Ui {
        Ui { grant: None, review: None, call: None, point_area: PointArea::Standard, step: Step::Idle, owner: None, revision: 0, access_epoch: 0, share_generation: 0, voice_epoch: 0, observed: None, approvals: Vec::new(), next_ask: 1, resume: None, seen: None, ring: None, done: None, steps_done: 0, unverified: false, progress: hud::Progress::default(), strip_open: false, fronts: 0, fronting: false }
    }

    pub fn step(&self) -> &Step {
        &self.step
    }

    /// The Thread that holds the share, as the Thread called itself when it began one.
    pub fn owner(&self) -> Option<&str> {
        self.owner.as_deref()
    }

    /// The station can cancel a live lease, but a preview has no lease yet.
    /// Never let a replacement agent in the same pane inherit its confirmation.
    pub fn check_recipient(&mut self, thread: &str, agent: Option<&str>) -> Option<Request> {
        if !self.is_of(thread) {
            return None;
        }
        let recipient = match &self.step {
            Step::Preview(card) | Step::Starting(card) => &card.recipient.agent,
            Step::Live(live) => &live.agent,
            Step::Idle | Step::Ended(_) => return None,
        };
        if agent == Some(recipient.as_str()) {
            return None;
        }
        let intent = if matches!(self.step, Step::Preview(_)) { Intent::Cancel } else { Intent::Close };
        self.intend(intent)
    }

    /// The call that opened this choice. A different Thread never inherits it.
    pub fn call_of(&self, owner: &str) -> Option<u64> {
        self.call.filter(|_| self.is_of(owner))
    }

    /// A pending handover may wait for the host, but cannot follow a replacement preview.
    pub fn call_window(&self, owner: &str, call: u64) -> Option<u64> {
        (self.call_of(owner) == Some(call) && !self.live()?.scope.is_display()).then_some(self.share_generation)
    }

    /// The audio transport can outlive many separate intervals of window control.
    pub fn voice_grant(&self, owner: &str, call: u64) -> Option<(u64, u64)> {
        let generation = self.call_window(owner, call)?;
        let live = self.live()?;
        (self.strip_up() && live.voice_control()).then_some((generation, self.voice_epoch))
    }

    /// A delayed release from the voice transport belongs only to its original lease.
    pub fn release_window(&mut self, owner: &str, call: u64, generation: u64) -> Option<Request> {
        if self.call_window(owner, call) != Some(generation) {
            return None;
        }
        self.finish_call_share(owner, call)
    }

    /// A conversation ends while the person is choosing, waiting for the controller, or already sharing.
    pub fn finish_call_share(&mut self, owner: &str, call: u64) -> Option<Request> {
        if self.call_of(owner) != Some(call) {
            return None;
        }
        let intent = if matches!(&self.step, Step::Preview(_)) { Intent::Cancel } else { Intent::Stop };
        self.intend(intent)
    }

    /// A menu belongs to one control state, even if the same window is shared twice.
    pub fn access_stamp(&self) -> u64 {
        self.access_epoch
    }

    /// A number that grows with every change, for a window that draws from this to see that it must draw again.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Only a new, observed change can be announced ahead of the agent's final answer.
    pub fn changed_button(&self, owner: &str) -> (u64, Option<String>) {
        let title = self.done.as_ref().filter(|done| !self.unverified && self.is_of(owner)
            && self.live().is_some_and(|live| live.paused.is_none())
            && matches!(done.action.as_str(), "press" | "click") && done.came == Some(Came::Changed));
        (self.steps_done, title.map(|done| done.label.clone()))
    }

    /// A native dispatch can succeed before the scoped agent readback fails.
    /// Keep that stricter verdict for both the strip and the spoken result.
    pub fn unverified(&self) -> bool {
        self.unverified
    }

    pub fn readback_stamp(&self, thread: &str) -> Option<(u64, u64)> {
        let live = self.live()?;
        (self.is_of(thread) && live.reach == Reach::Work && live.paused.is_none())
            .then_some((self.access_epoch, self.steps_done))
    }

    pub fn warn_readback(&mut self, thread: &str, (epoch, before): (u64, u64)) {
        if !self.is_of(thread) || self.live().is_none() || epoch != self.access_epoch
            || self.steps_done.saturating_sub(before) > 1 { return }
        if self.steps_done > before && let Some(done) = &mut self.done {
            done.came = Some(Came::Unseen);
        }
        self.unverified = true;
        self.touch();
    }

    pub fn pending_review(&self) -> Option<&super::attended::Review> {
        let ask = self.live()?.asking.as_ref()?;
        self.review.as_ref().filter(|(id, _)| *id == ask.id).map(|(_, details)| details)
    }

    pub fn set_review(&mut self, details: Option<super::attended::Review>) {
        let Some(ask) = self.live().and_then(|live| live.asking.as_ref()) else { return };
        if matches!(ask.kind, AskKind::Manual(_) | AskKind::Work) { return }
        self.review = Some(ask.id).zip(details.filter(|review| {
            use super::attended_agent::scoped::{looks_secret, says_secret};
            !says_secret(&review.target) && !looks_secret(&review.target)
                && review.preview.as_deref().is_none_or(|value| !looks_secret(value))
        }));
        if let Some((_, review)) = &self.review && let Some(preview) = &review.preview {
            let action = match (review.kind, preview.as_str()) {
                ("scroll", "-1") => "scroll_up".to_string(),
                ("scroll", "1") => "scroll_down".to_string(),
                _ => format!("{} “{}”", review.kind, preview),
            };
            self.with_live(|live| {
                if let Some(ask) = &mut live.asking { ask.target.action = action; }
            });
        }
    }

    pub fn live(&self) -> Option<&Live> {
        match &self.step {
            Step::Live(live) => Some(live),
            _ => None,
        }
    }

    /// Whether `owner` is the Thread that holds the share.
    pub fn is_of(&self, owner: &str) -> bool {
        self.owner.as_deref() == Some(owner)
    }

    /// The strip over the screen is up, or is not, as the app that draws it says. It is the app's word and is asked of nobody: what is heard from the strip while a window is handed over is heard only while
    /// it is up, and a strip that is gone while one is handed over hands it back (`handed_without_strip`).
    pub fn strip_is(&mut self, up: bool) {
        if self.strip_open && !up {
            self.voice_epoch += 1;
            self.access_epoch += 1;
            self.fronting = false;
            self.resume = None;
        }
        self.strip_open = up;
    }

    /// Whether the person handed the screen of the share that `owner` holds to the app of its window, and the strip that says so is up: the one case in which a call is listened to while Cursio is not in front.
    pub fn handed_to(&self, owner: &str) -> bool {
        self.strip_open && self.is_of(owner) && matches!(&self.step, Step::Live(live) if live.handed)
    }

    /// A window is handed over and the strip that is to say so is not up: nothing may go on without it.
    pub fn handed_without_strip(&self) -> bool {
        !self.strip_open && matches!(&self.step, Step::Live(live) if live.handed)
    }

    /// The strip over the screen is up, as the app that draws it said last (`strip_is`).
    pub fn strip_up(&self) -> bool {
        self.strip_open
    }

    pub fn direct_resume_pending(&self) -> bool {
        self.resume == Some(ResumePress::Direct)
    }

    /// How many times the person pressed "Switch to" for a share that goes on, whatever came of each press. A press is the one thing that takes the person to the app of the shared window on purpose: a
    /// count that is higher than it was is a press that was made since.
    pub fn fronts(&self) -> u64 {
        self.fronts
    }

    /// The last press of "Switch to" was not answered yet: the app was asked to come in front, and has not said that it has the keyboard (`Event::Handed`) or that it would not come (`Event::Turned`), and the
    /// share has not ended or been replaced.
    pub fn fronting(&self) -> bool {
        self.fronting
    }

    /// Lease identity and permission changes, independent of picture updates.
    pub fn control_stamp(&self) -> (u64, u64) {
        (self.share_generation, self.access_epoch)
    }

    pub fn track_window(&mut self, access: WindowAccess) {
        let Step::Starting(Preview { scope: Scope::Window { id, .. }, .. }) = &self.step else { return };
        let Some(owner) = self.owner.clone() else { return };
        self.grant = Some(WindowGrant {
            owner, call: self.call, window: *id, attempt: self.control_stamp(), access, sent: None, armed: false,
        });
    }

    pub fn window_grant(&self) -> Option<&WindowGrant> {
        let grant = self.grant.as_ref()?;
        let scope = match &self.step {
            Step::Starting(preview) => &preview.scope,
            Step::Live(live) => &live.scope,
            _ => return None,
        };
        (self.is_of(&grant.owner) && self.call == grant.call
            && matches!(scope, Scope::Window { id, .. } if *id == grant.window)).then_some(grant)
    }

    pub fn queue_window_turn(&mut self, owner: &str, stamp: (u64, u64)) -> bool {
        let Some(grant) = self.window_grant() else { return false };
        if grant.owner != owner || (stamp != grant.attempt && stamp != self.control_stamp()) { return false }
        self.grant.as_mut().unwrap().sent = Some(super::attended_guard::controls::input_generation());
        true
    }

    pub(crate) fn window_armed(&mut self, attempt: (u64, u64)) -> bool {
        if !matches!(self.step, Step::Starting(_))
            || self.window_grant().is_none_or(|g| g.attempt != attempt || g.armed) { return false }
        let grant = self.grant.as_mut().unwrap();
        grant.armed = true;
        let work = grant.access.acts();
        self.apply(Event::Granted { frame: None });
        if work { self.apply(Event::Reach(Reach::Work)); }
        true
    }

    pub fn finish_window(&mut self) -> Option<WindowGrant> {
        if !self.window_grant()?.armed || !self.strip_up() || self.live().is_none() { return None }
        self.grant.take()
    }

    fn set(&mut self, step: Step) {
        if !matches!(step, Step::Live(_)) { self.grant = None; }
        self.clear_progress();
        self.unverified = false;
        self.share_generation += 1;
        if matches!(step, Step::Idle | Step::Ended(_)) {
            self.call = None;
        }
        self.access_epoch += 1;
        self.point_area = PointArea::Standard;
        self.step = step;
        // A press of "Switch to" is for the share that it was made in.
        self.fronting = false;
        self.revision += 1;
    }

    fn touch(&mut self) {
        self.revision += 1;
    }

    /// The person chose what to show: the preview comes, and nothing is given yet. Refused while another Thread holds the share, and for what is
    /// not to be shown.
    pub fn choose(&mut self, owner: &str, recipient: Recipient, scope: Scope, by: Asked) -> Result<(), Cannot> {
        if recipient.agent.trim().is_empty() {
            return Err(Cannot::NoAgent);
        }
        if recipient.computer.is_some() {
            return Err(Cannot::Remote);
        }
        match &self.step {
            Step::Idle | Step::Ended(_) => {}
            Step::Preview(_) if self.is_of(owner) => {}
            _ => return Err(Cannot::Busy),
        }
        self.call = None;
        self.owner = Some(owner.to_string());
        self.set(Step::Preview(Preview::new(recipient, scope, Reach::Look, by)));
        Ok(())
    }

    /// What a press of the person means now, as a request for the controller, or none where it means nothing. A stop takes effect here at once and is
    /// then asked for: the screen never shows a share as going on that the person has ended.
    pub fn intend(&mut self, intent: Intent) -> Option<Request> {
        // The strip and the Thread can both send a press before the controller replies.
        // Keep the first press valid through the switch, including its access epoch.
        if matches!(intent, Intent::Resume) && self.resume.is_some() {
            return None;
        }
        if matches!(intent, Intent::Access(Reach::Work)) && self.live().is_some_and(|live| live.paused.is_some()) {
            return None;
        }
        if matches!(intent, Intent::Access(_) | Intent::Front | Intent::Back | Intent::Pause | Intent::Resume) {
            self.access_epoch += 1;
            self.resume = None;
        }
        // What the last press was turned away for is told until the next press, whatever it is.
        if matches!(&self.step, Step::Live(live) if live.turned.is_some()) {
            self.with_live(|live| live.turned = None);
        }
        match (intent, &self.step) {
            (Intent::Share, Step::Preview(preview)) => {
                let preview = preview.clone();
                let request = Request::Grant {
                    owner: self.owner.clone().unwrap_or_default(),
                    recipient: preview.recipient.clone(),
                    scope: preview.scope.clone(),
                    // The yes to a whole screen names the picture that the person was shown of it: nothing else is that yes.
                    picture: preview.picture.as_ref().map(|picture| picture.id.clone()),
                };
                self.set(Step::Starting(preview));
                Some(request)
            }
            (Intent::Cancel, Step::Preview(preview)) => {
                // A picture that was shown goes with the card that showed it: the controller is told, so that it takes the picture back.
                let shown = preview.picture.is_some();
                self.owner = None;
                self.set(Step::Idle);
                shown.then_some(Request::Stop(EndWhy::Person))
            }
            (Intent::Stop, Step::Live(_) | Step::Starting(_)) => Some(self.end(EndWhy::Person)),
            (Intent::DoubleEscape, Step::Live(_) | Step::Starting(_)) => Some(self.end(EndWhy::DoubleEscape)),
            (Intent::Pause, Step::Live(live)) if live.paused.is_none() => {
                self.flush();
                self.with_live(|live| live.paused = Some(PauseWhy::Person));
                Some(Request::Pause)
            }
            (Intent::Resume, Step::Live(live)) if live.paused.is_some() => {
                self.resume = Some(ResumePress::Direct);
                self.touch();
                Some(Request::Resume)
            }
            (Intent::Allow(ask), Step::Live(live)) | (Intent::Refuse(ask), Step::Live(live)) => {
                let allow = matches!(intent, Intent::Allow(_));
                let asked = live.asking.clone().filter(|asked| asked.id == ask)?;
                // The question is answered where it stands, so that a second press cannot answer it again.
                self.review = None;
                self.with_live(|live| live.asking = None);
                // The right to work was asked with no step in it: a yes is that right and no yes to any step, and a no asks nothing of the controller.
                if asked.kind == AskKind::Work {
                    return if allow { self.intend(Intent::Access(Reach::Work)) } else { None };
                }
                if allow && !matches!(asked.kind, AskKind::Manual(_)) {
                    let frame = self.observed.as_ref().map(|seen| seen.frame.clone()).unwrap_or_default();
                    self.approvals.push(Approval { frame, selector: asked.target.selector, action: asked.target.action });
                }
                Some(Request::Answer { ask, allow })
            }
            // The microphone is lit by the window that opened it (`Event::Listening`), never by the press: a press that asks for it waits for that answer, and one that closes it is dark at once.
            (Intent::Listen(on), Step::Live(_)) => {
                if !on {
                    self.with_live(|live| live.listening = false);
                }
                Some(Request::Listen(on))
            }
            (Intent::Close, Step::Preview(_)) => {
                self.owner = None;
                self.set(Step::Idle);
                None
            }
            (Intent::Close, Step::Live(_) | Step::Starting(_)) => {
                let request = self.end(EndWhy::ThreadClosed);
                self.dismiss();
                Some(request)
            }
            (Intent::Close, Step::Ended(_)) => {
                self.dismiss();
                None
            }
            // The right to work a window is the person's press, and a display is never worked. Nothing on the screen changes until the controller says that the right is as asked (`Event::Reach`).
            (Intent::Access(Reach::Work), Step::Live(live)) if live.reach == Reach::Look && !live.scope.is_display()
                && live.asking.as_ref().is_none_or(|ask| ask.kind == AskKind::Work) => {
                let scope = live.scope.clone();
                // What waited for that right is answered by this press.
                self.with_live(|live| {
                    if live.asking.as_ref().is_some_and(|asked| asked.kind == AskKind::Work) {
                        live.asking = None;
                    }
                });
                Some(Request::Work { scope })
            }
            (Intent::Access(Reach::Look), Step::Live(live)) if live.reach == Reach::Work => Some(Request::Look { scope: live.scope.clone() }),
            // The app of a shared window is asked to come in front by the person's press and by nothing else, and the share is left as it stands: nothing here pauses it, goes on or changes what the agent may do.
            (Intent::Front, Step::Live(live)) if !live.scope.is_display() => {
                // The press is counted and waits for its answer: a conversation that follows the person is told by it that the app they go to is the one that they asked for.
                self.fronts += 1;
                self.fronting = true;
                Some(Request::Front)
            }
            // A hand-over that has lost its strip, or is taken back, is over at once: nothing is heard for the agent from it, and the lease is held back as the person's own pause, which only their go on lets go of.
            (Intent::Back, Step::Live(live)) if live.handed => {
                self.fronting = false;
                self.flush();
                self.with_live(|live| {
                    live.handed = false;
                    live.listening = false;
                    if live.paused.is_none() {
                        live.paused = Some(PauseWhy::Person);
                    }
                });
                Some(Request::Back)
            }
            _ => None,
        }
    }

    /// The share is over at this end, now.
    fn end(&mut self, why: EndWhy) -> Request {
        let (scope, agent) = match &self.step {
            Step::Live(live) => (Some(live.scope.clone()), live.agent.clone()),
            Step::Starting(preview) | Step::Preview(preview) => (Some(preview.scope.clone()), preview.recipient.agent.clone()),
            _ => (None, String::new()),
        };
        self.flush();
        self.forget_seen();
        self.set(Step::Ended(Ended { why: why.clone(), scope, agent }));
        Request::Stop(why)
    }

    fn with_live(&mut self, change: impl FnOnce(&mut Live)) {
        if let Step::Live(live) = &mut self.step {
            let controlled = live.voice_control();
            change(live);
            if controlled && !live.voice_control() {
                self.voice_epoch += 1;
            }
            if live.marking.is_none() {
                self.point_area = PointArea::Standard;
            }
            self.touch();
        }
    }

    /// What was in flight when the person's hands came back is dropped: the mark, the question, and a yes that was not used. After a pause the
    /// agent starts from what it is told again, never from what it was about to do.
    fn flush(&mut self) {
        self.review = None;
        self.clear_progress();
        self.fronting = false;
        self.resume = None;
        self.observed = None;
        self.approvals.clear();
        self.ring = None;
        self.with_live(|live| {
            live.marking = None;
            live.asking = None;
        });
    }

    /// What the controller said. A share that is not going on takes nothing but its end: a late word of one that was stopped changes nothing.
    pub fn apply(&mut self, event: Event) {
        let area = self.live().and_then(|live| live.frame);
        self.apply_at(event, area);
    }

    /// The native controller knows the lease window at the time of the
    /// point. A failed lookup must supersede any older frame on the strip.
    pub fn apply_at(&mut self, event: Event, area: Option<Rect>) {
        self.note_hud_event(&event, area);
        if matches!(event, Event::Asks(_) | Event::Ended(_) | Event::Paused(_))
            || matches!(&event, Event::Unasked(id) if self.review.as_ref().is_some_and(|(current, _)| id == current)) {
            self.review = None;
        }
        if matches!(event, Event::Reach(_) | Event::Paused(_) | Event::Resumed | Event::Turned(_) | Event::Handed(_)) {
            self.access_epoch += 1;
            // The bridge discards queued resumes when the keyboard state
            // changes. Clear the pending press so the person can retry.
            if matches!(event, Event::Handed(_) | Event::Turned(Turned::Front(_))) {
                self.resume = None;
            }
        }
        if let Event::Ended(why) = event {
            // A card has no lease to end: the person's stop that is heard while one is shown is the word of the share that the card took the place of (`Command::Select`), and it comes after the card does.
            let echo = matches!((&why, &self.step), (EndWhy::Person, Step::Preview(_)));
            if !echo && matches!(self.step, Step::Live(_) | Step::Starting(_) | Step::Preview(_)) {
                self.end(why);
            }
            return;
        }
        match (event, &self.step) {
            (Event::Granted { frame }, Step::Starting(preview)) => {
                let agent = preview.recipient.agent.clone();
                let live = Live { agent, scope: preview.scope.clone(), reach: preview.reach, frame, paused: None, listening: false, marking: None, asking: None, handed: false, turned: None, covered: false };
                self.forget_seen();
                self.set(Step::Live(live));
            }
            // The picture of a whole screen that the first press asked for comes back to the card that asked: it is shown there, and the share does not start with it.
            (Event::Pictured(picture), Step::Starting(preview)) if preview.scope.is_display() && preview.picture.is_none() => {
                let shown = Preview { picture: Some(picture), ..preview.clone() };
                self.set(Step::Preview(shown));
            }
            (Event::Moved(frame), Step::Live(live)) => {
                let was = match self.point_area {
                    PointArea::Window(area) => Some(area),
                    _ => live.frame,
                };
                let stale = live.marking.as_ref().is_some_and(|mark| ring_is_left_behind(&mark.rect, was, frame));
                if stale {
                    self.ring = None;
                }
                self.with_live(|live| {
                    if stale {
                        live.marking = None;
                    }
                    live.frame = Some(frame);
                });
            }
            (Event::Paused(why), Step::Live(_)) => {
                self.flush();
                self.with_live(|live| {
                    live.covered = false;
                    live.paused = Some(why);
                    live.turned = None;
                });
            }
            // A delayed confirmation cannot release a newer hold.
            (Event::Resumed, Step::Live(live)) if live.paused.is_none() || self.resume.is_some() => {
                self.resume = None;
                // What was seen before the pause is not known to be there now: the controller looks again, and until it has, nothing is marked or done.
                self.observed = None;
                self.with_live(|live| {
                    live.paused = None;
                    live.turned = None;
                });
            }
            // A display is looked at and nothing more, whatever the controller says.
            (Event::Reach(reach), Step::Live(live)) if !(live.scope.is_display() && reach == Reach::Work) => {
                // The right to work, or to look alone, is a new lease: what the old one showed, the ring over it and a yes that was given under it are not carried over, and the agent looks again.
                self.forget_seen();
                self.flush();
                self.unverified = false;
                self.with_live(|live| { live.reach = reach; live.covered = false; });
            }
            (Event::Marked(highlight), Step::Live(live)) if live.paused.is_none() => {
                self.point_area = PointArea::Standard;
                self.ring = None;
                self.with_live(|live| live.marking = Some(highlight));
            }
            (Event::Pointed { frame, highlight }, Step::Live(live)) if live.paused.is_none() => {
                if !highlight.rect.valid() {
                    self.apply(Event::Unmarked);
                    return;
                }
                self.point_area = if highlight.doing {
                    PointArea::Standard
                } else if live.scope.is_display() {
                    PointArea::Unknown
                } else {
                    area.map_or(PointArea::Unknown, PointArea::Window)
                };
                self.ring = frame.map(|frame| Pinned { mark: highlight.clone(), frame, stage: Stage::Pointed });
                self.with_live(|live| live.marking = Some(highlight));
            }
            (Event::Unmarked, Step::Live(_)) => {
                self.ring = None;
                self.with_live(|live| live.marking = None);
            }
            (Event::Seen(frame), Step::Live(live)) if live.paused.is_none() => {
                // The ring of a step that was taken goes on to the first picture after it, which is the step's own result, and to no later one: nothing says that the element is still where it was.
                match self.ring.as_ref().filter(|pinned| pinned.frame != frame.id).map(|pinned| pinned.stage) {
                    Some(Stage::Taken) => {
                        if let Some(pinned) = self.ring.as_mut() {
                            pinned.frame = frame.id.clone();
                            pinned.stage = Stage::Carried;
                        }
                    }
                    // A point may precede its own picture. Retire only a hint bound to the picture being replaced.
                    Some(Stage::Pointed) if self.ring.as_ref().zip(self.seen.as_ref()).is_some_and(|(pin, old)| pin.frame == old.id) => {
                        self.ring = None;
                        self.with_live(|live| live.marking = None);
                    }
                    Some(Stage::Carried) => self.ring = None,
                    Some(Stage::Pointed) | None => {}
                }
                self.seen = Some(frame);
                self.touch();
            }
            (Event::Covered, Step::Live(live)) if live.paused.is_none() && live.reach == Reach::Work && !live.covered => {
                self.with_live(|live| live.covered = true);
            }
            (Event::Worked(done), Step::Live(live)) if live.paused.is_none() => {
                self.steps_done = self.steps_done.saturating_add(1);
                self.unverified = matches!(done.came, None | Some(Came::Unseen | Came::Gone));
                self.done = Some(done);
                // The step is taken: what the panels over the screen ring has nothing left to ring, and the picture keeps the ring as a record of what was worked.
                if let Some(pinned) = self.ring.as_mut() {
                    pinned.stage = Stage::Taken;
                    pinned.mark.doing = false;
                }
                self.with_live(|live| { live.marking = None; live.covered = false; });
            }
            (Event::Asks(ask), Step::Live(live)) if live.paused.is_none() => {
                self.next_ask = self.next_ask.max(ask.id + 1);
                self.with_live(|live| live.asking = Some(ask));
            }
            (Event::Listening(on), Step::Live(_)) => self.with_live(|live| live.listening = on),
            // A whole screen has no app to hand over to. The microphone that the strip opened is never left lit for a hand-over that is over.
            (Event::Handed(on), Step::Live(live)) if !live.scope.is_display() => {
                // The app has said what came of the last press of "Switch to".
                self.fronting = false;
                self.with_live(|live| {
                    live.handed = on;
                    live.turned = None;
                    if !on {
                        live.listening = false;
                    }
                });
            }
            (Event::Turned(why), Step::Live(_)) => {
                self.fronting = false;
                if matches!(why, Turned::Resume(_)) {
                    self.resume = None;
                }
                self.with_live(|live| live.turned = Some(why));
            }
            (Event::Unasked(number), Step::Live(live)) if live.asking.as_ref().is_some_and(|asked| asked.id == number) => self.with_live(|live| live.asking = None),
            (Event::Unringed(number), Step::Live(live)) if live.asking.as_ref().is_some_and(|asked| asked.id == number) => self.with_live(|live| {
                if let Some(asked) = live.asking.as_mut() {
                    asked.target.rect = Rect::default();
                }
            }),
            _ => {}
        }
    }

    /// The person has seen how it ended.
    pub fn dismiss(&mut self) {
        if matches!(self.step, Step::Ended(_)) {
            self.owner = None;
            self.set(Step::Idle);
        }
    }

    /// What the controller saw of the shared window, in the frame now current. A new frame forgets every yes given in the old one.
    pub fn observed(&mut self, seen: Observed) {
        if self.live().is_none_or(|live| live.paused.is_some()) {
            return;
        }
        if self.observed.as_ref().is_some_and(|old| old.window != seen.window || old.frame != seen.frame || old.generation != seen.generation) {
            // A question about one step belongs to the observation that prompted it.
            self.with_live(|live| {
                if live.asking.as_ref().is_some_and(|ask| ask.kind != AskKind::Work) {
                    live.asking = None;
                }
            });
            self.approvals.clear();
            // A step that was about to be taken has been taken, or the window changed under it: its ring has nothing left to ring.
            self.with_live(|live| {
                if live.marking.as_ref().is_some_and(|mark| mark.doing) {
                    live.marking = None;
                }
            });
        }
        self.observed = Some(seen);
        self.touch();
    }

    /// Uses the person's yes for this element and action, if they gave one in the current frame. It is gone once used.
    pub fn take_approval(&mut self, selector: &str, action: &str) -> bool {
        let frame = self.observed.as_ref().map(|seen| seen.frame.as_str()).unwrap_or_default();
        let found = self.approvals.iter().position(|each| each.frame == frame && each.selector == selector && each.action == action);
        found.map(|at| self.approvals.remove(at)).is_some()
    }

    fn element(&self, selector: &str) -> Option<&Element> {
        self.observed.as_ref()?.elements.iter().find(|element| element.selector == selector)
    }

    /// Words that were said or typed wait for the person's hand (`Needs::of` an answer of the controller): what they wait for is asked on the screen. The right to work is asked as the question of
    /// letting the agent work in the window, with no step in it; the yes to a step is the question that already stands, and none is asked in its place. A share that is not going on, that is held
    /// back, that is of a whole screen or that may work already asks nothing, and what stands asked is not asked again. Whether a question stands after it.
    pub fn needs(&mut self, needs: Needs) -> bool {
        let frame = match &self.step {
            Step::Live(live) if live.asking.is_some() => return true,
            Step::Live(live) if needs.authority && live.paused.is_none() && live.reach == Reach::Look && !live.scope.is_display() => live.frame,
            _ => return false,
        };
        let id = self.fresh_ask();
        let target = Target { selector: String::new(), label: String::new(), action: String::new(), rect: frame.unwrap_or_default() };
        self.with_live(|live| live.asking = Some(Ask { id, kind: AskKind::Work, target }));
        true
    }

    /// Describe only the outstanding request for access. Its yes remains
    /// separate from any approval to send the step, especially a risky one.
    pub(in crate::screen) fn describe_work(&mut self, action: &str, label: &str) {
        if self.live().and_then(|live| live.asking.as_ref()).is_none_or(|ask|
            ask.kind != AskKind::Work || !ask.target.action.is_empty()) { return }
        self.with_live(|live| {
            if let Some(ask) = &mut live.asking {
                ask.target.action = action.to_owned();
                ask.target.label = label.to_owned();
            }
        });
    }

    /// Whether `owner` holds a share of one window, being asked about, starting or going on: something that the agent may be given the right to work.
    pub fn shows_window(&self, owner: &str) -> bool {
        self.is_of(owner)
            && match &self.step {
                Step::Preview(preview) | Step::Starting(preview) => !preview.scope.is_display(),
                Step::Live(live) => !live.scope.is_display(),
                Step::Idle | Step::Ended(_) => false,
            }
    }

    fn fresh_ask(&mut self) -> u64 {
        let id = self.next_ask;
        self.next_ask += 1;
        id
    }
}

/// The host that the boundary serves: the Thread and the lease it holds. Only the host that owns the share makes one, and an agent's request is
/// only ever compared with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trusted {
    pub thread: String,
    pub lease: String,
}

/// Whoever holds the lease on the desktop and does what the person asks of the screen: it begins and ends the share, binds the window and works it. The
/// screen hands it a [`Request`] (`send`) and hears its answer as [`Event`]s, which it applies with [`with`] before asking the windows to draw. A request
/// that nobody answers is a share that did not happen.
pub trait Controller: Send + Sync {
    fn request(&self, request: Request);

    /// The monitors that can be shown, each a `Scope::Display`, the main one first. A controller that cannot say lists none, and the list offers no monitor.
    fn displays(&self) -> Vec<Scope> {
        Vec::new()
    }

    /// The person pressed what to show in the list (`Ui::choose` took it) and nothing is given yet: a controller that can tell who a window is notes it now, so that the yes that follows is to
    /// that window and to none that has come to have its number by then. `listed` is the program that the list showed behind the window, with when it began, as the list noted them when it was
    /// made (not when the row was pressed), where the list has it. It is called as the person presses, on the interface thread, and must not wait for anything that is being served.
    fn chosen(&self, _owner: &str, _scope: &Scope, _listed: Option<Program>) {}
}

/// What the windows hand over to be told that the share changed (`on_change`).
pub type Wake = Arc<dyn Fn() + Send + Sync>;

struct Shared {
    trusted: Option<Trusted>,
    controller: Option<Arc<dyn Controller>>,
    ui: Ui,
    wake: Option<Wake>,
}

impl Shared {
    fn new() -> Shared {
        Shared { trusted: None, controller: None, ui: Ui::new(), wake: None }
    }
}

/// The one state of the share, which the windows draw from and the boundary serves. It is never held while the controller is called: one that answers at
/// once would wait for itself.
#[cfg(not(any(test, test_support)))]
fn locked<R>(use_it: impl FnOnce(&mut Shared) -> R) -> R {
    use std::sync::Mutex;
    static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
    let mut shared = SHARED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    use_it(shared.get_or_insert_with(Shared::new))
}

/// In a test the state is that of the test's own thread: tests run side by side, and a share that one of them began is not another's to see.
#[cfg(any(test, test_support))]
fn locked<R>(use_it: impl FnOnce(&mut Shared) -> R) -> R {
    thread_local! {
        static SHARED: std::cell::RefCell<Shared> = std::cell::RefCell::new(Shared::new());
    }
    SHARED.with(|shared| use_it(&mut shared.borrow_mut()))
}

/// The host says whom the boundary serves. Without it every request is refused.
pub fn install(trusted: Trusted) {
    locked(|shared| shared.trusted = Some(trusted));
}

/// The host lets go: requests are refused again.
pub fn uninstall() {
    locked(|shared| shared.trusted = None);
}

/// A test of a window starts from a desktop where nothing is connected, nothing is shared and no host is named, and leaves it so.
#[cfg(any(test, test_support))]
pub fn reset() {
    locked(|shared| *shared = Shared::new());
}

/// The windows are told, by this, that the share changed from somewhere that is not a window: the controller answered, or an agent asked through the boundary. It is called with no state
/// held, on the thread that changed it, and must only hand the news on.
pub fn on_change(wake: Wake) {
    locked(|shared| shared.wake = Some(wake));
}

/// Reads or changes the one `Ui` that the windows draw from. What changes it tells the windows (`on_change`); what only reads it does not.
pub fn with<R>(use_it: impl FnOnce(&mut Ui) -> R) -> R {
    let (out, wake) = locked(|shared| {
        let before = shared.ui.revision();
        let out = use_it(&mut shared.ui);
        (out, if shared.ui.revision() != before { shared.wake.clone() } else { None })
    });
    if let Some(wake) = wake {
        wake();
    }
    out
}

/// The controller is there: the screen's button is offered, and what the person asks reaches it. Until one is, nothing of the share can begin.
pub fn connect(controller: Arc<dyn Controller>) {
    locked(|shared| shared.controller = Some(controller));
}

/// The controller is gone. A share that was going on is over, and the person is told so: nothing is shown to an agent that nobody holds a lease for.
pub fn disconnect() {
    let wake = locked(|shared| {
        shared.controller = None;
        shared.ui.apply(Event::Ended(EndWhy::Lost("sharing stopped".to_string())));
        shared.wake.clone()
    });
    if let Some(wake) = wake {
        wake();
    }
}

/// Whether a controller is connected.
pub fn connected() -> bool {
    locked(|shared| shared.controller.is_some())
}

/// The monitors that the connected controller says can be shown, as `Scope::Display` (none where it says none or none is connected). Asked when a list opens, never in a frame, and never
/// with the state held.
pub fn displays() -> Vec<Scope> {
    let controller = locked(|shared| shared.controller.clone());
    controller.map(|controller| controller.displays().into_iter().filter(Scope::is_display).collect()).unwrap_or_default()
}

/// What the person chose in the list, which `Ui::choose` took, is told to the connected controller, so that it keeps who the window is as they chose it (`Controller::chosen`). Nothing is given by
/// it and nothing is asked of the controller that begins a share; with none connected it is nothing. Never with the state held, for a controller that answers at once would wait for itself.
pub fn chosen(owner: &str, scope: &Scope, listed: Option<Program>) {
    let controller = locked(|shared| shared.controller.clone());
    if let Some(controller) = controller {
        controller.chosen(owner, scope, listed);
    }
}

/// Hands what the person asked for to the controller. With none connected a grant is refused at once, so that the person is told and nothing begins; any other
/// request has nothing to act on.
pub fn send(request: Request) {
    let controller = locked(|shared| shared.controller.clone());
    match controller {
        Some(controller) => controller.request(request),
        None if matches!(request, Request::Grant { .. }) => with(|ui| ui.apply(Event::Ended(EndWhy::Refused("not connected".to_string())))),
        None => {}
    }
}

/// The boundary, version 1: one request in, one answer out, for the share that [`install`] named. A request that is not an object of this version, names an
/// operation that is not known or is of another Thread or lease than the host's is refused, and so is every request while no host is installed.
pub fn handle(request: &Value) -> Value {
    let (answer, wake) = locked(|shared| match shared.trusted.clone() {
        Some(trusted) => {
            let before = shared.ui.revision();
            let answer = handle_with(&mut shared.ui, &trusted, request);
            (answer, if shared.ui.revision() != before { shared.wake.clone() } else { None })
        }
        None => (refuse("not connected"), None),
    });
    if let Some(wake) = wake {
        wake();
    }
    answer
}

/// `handle` for the `Ui` and the host that are given.
pub fn handle_with(ui: &mut Ui, trusted: &Trusted, request: &Value) -> Value {
    let Some(object) = request.as_object() else { return refuse("the request is not an object") };
    if object.get("v").and_then(Value::as_u64) != Some(VERSION) {
        return refuse("the version is not 1");
    }
    let text = |key: &str| object.get(key).and_then(Value::as_str).unwrap_or_default();
    if text("thread").is_empty() || text("lease").is_empty() || text("thread") != trusted.thread || text("lease") != trusted.lease {
        return refuse("the request is not for this share");
    }
    // What an agent says of consent is never read: only a press on the screen is a yes.
    match text("op") {
        "preview" => match ui.step() {
            Step::Live(live) => answer(true, "", Some(json!({ "scope": live.scope.kind(), "reach": live.reach.as_str() }))),
            _ => refuse("waiting for the person"),
        },
        "show" => show(ui, request),
        "act" => act(ui, request),
        "pause" => match ui.live() {
            Some(live) if live.paused.is_none() => {
                ui.apply(Event::Paused(PauseWhy::Agent));
                answer(true, "", None)
            }
            Some(_) => answer(true, "already paused", None),
            None => refuse("nothing is shared"),
        },
        "resume" => {
            if ui.live().is_none() {
                return refuse("nothing is shared");
            }
            if ui.resume != Some(ResumePress::Direct) {
                return refuse("only the person goes on");
            }
            ui.apply(Event::Resumed);
            answer(true, "", None)
        }
        "stop" => {
            if matches!(ui.step(), Step::Live(_) | Step::Starting(_) | Step::Preview(_)) {
                ui.end(EndWhy::Agent);
            }
            answer(true, "", None)
        }
        "replay" => refuse("a repeat is a new share"),
        _ => refuse("the operation is not known"),
    }
}

/// The checks that `show` and `act` have in common: a share that goes on and is not paused, the frame and the generation that the host holds, and an
/// element that was seen in them. The element is what is found, never what the request says it looks like.
fn seen<'a>(ui: &'a Ui, request: &Value) -> Result<&'a Element, &'static str> {
    let Some(live) = ui.live() else { return Err("nothing is shared") };
    if live.paused.is_some() {
        return Err("paused");
    }
    let Some(observed) = &ui.observed else { return Err("nothing was seen yet") };
    let text = |key: &str| request.get(key).and_then(Value::as_str).unwrap_or_default();
    if text("frame") != observed.frame || text("generation") != observed.generation || text("window") != observed.window {
        return Err("stale: look again");
    }
    ui.element(text("selector")).ok_or("no such element in what was seen")
}

fn show(ui: &mut Ui, request: &Value) -> Value {
    let element = match seen(ui, request) {
        Ok(element) => element.clone(),
        Err(why) => return refuse(why),
    };
    let says = request.get("action").and_then(Value::as_str).unwrap_or_default().to_string();
    let highlight = Highlight { rect: element.rect, label: element.label.clone(), says, doing: false };
    ui.apply(Event::Pointed { frame: None, highlight });
    answer(true, "", Some(json!({ "selector": element.selector, "marked": true })))
}

fn act(ui: &mut Ui, request: &Value) -> Value {
    let element = match seen(ui, request) {
        Ok(element) => element.clone(),
        Err(why) => return refuse(why),
    };
    let action = request.get("action").and_then(Value::as_str).unwrap_or_default().to_string();
    if action.is_empty() {
        return refuse("no action");
    }
    if ui.live().is_some_and(|live| live.scope.is_display()) {
        return refuse("a display is only looked at");
    }
    let target = Target { selector: element.selector.clone(), label: element.label.clone(), action: action.clone(), rect: element.rect };
    // A field that only the person fills is never filled by anyone else, whatever was said yes to.
    if element.protected {
        let kind = AskKind::Manual(Manual::Password);
        return ask(ui, kind, target, "the person does this themselves");
    }
    if let Some(risk) = element.risk {
        if ui.take_approval(&element.selector, &action) {
            ui.apply(Event::Marked(Highlight { rect: element.rect, label: element.label.clone(), says: action, doing: true }));
            return answer(true, "", Some(json!({ "selector": element.selector })));
        }
        return ask(ui, AskKind::Risky(risk), target, "waiting for the person");
    }
    let works = ui.live().is_some_and(|live| live.reach == Reach::Work);
    if works || ui.take_approval(&element.selector, &action) {
        ui.apply(Event::Marked(Highlight { rect: element.rect, label: element.label.clone(), says: action, doing: true }));
        return answer(true, "", Some(json!({ "selector": element.selector })));
    }
    ask(ui, AskKind::Target, target, "waiting for the person")
}

/// Puts a question to the person, once: asking again for what is already asked changes nothing.
fn ask(ui: &mut Ui, kind: AskKind, target: Target, reason: &str) -> Value {
    let pending = ui.live().and_then(|live| live.asking.clone());
    let id = match pending {
        Some(asked) if asked.kind == kind && asked.target == target => asked.id,
        _ => {
            let id = ui.fresh_ask();
            ui.apply(Event::Asks(Ask { id, kind, target }));
            id
        }
    };
    answer(false, reason, Some(json!({ "ask": id })))
}

fn answer(ok: bool, reason: &str, evidence: Option<Value>) -> Value {
    let mut out = json!({ "ok": ok, "reason": reason });
    if let (Some(evidence), Some(out)) = (evidence, out.as_object_mut()) {
        out.insert("evidence".to_string(), evidence);
    }
    out
}

fn refuse(reason: &str) -> Value {
    answer(false, reason, None)
}

#[cfg(test)]
mod moved_tests;
#[cfg(test)]
mod front_tests;
#[cfg(test)]
mod handed_tests;
#[cfg(test)]
mod chosen_tests;
#[cfg(test)]
mod picture_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod review_tests;
#[cfg(test)]
mod voice_tests;
