//! The attended adapter for the Mac: one window that a person approved, worked on while they watch.
//!
//! `handle` is the whole door (boundary v1): a JSON object in, a JSON object out. The seven things it does are the `op`s:
//! `preview` (read the elements of the window, or look at a screen), `show` (a highlight, never input), `act` (one element action),
//! `pause`, `stop`, `resume` and `replay` (the steps of an earlier run, on a rebuilt app).
//!
//! Who is trusted, in one paragraph. Only the host of the app, after the person said yes on the screen, may give this module the right
//! to do anything: `arm` takes a `Grant` and nothing in a request can make one. A request is the host's context (`thread`, `lease`,
//! `window`, `generation`, `frame`, which the host writes from its own records) with the agent's words beside it (`selector`,
//! `action`): the context is never believed, it is compared with the grant and with the window as it is now, and the agent's part is
//! read strictly and may name an element, never a place, a window, a lease or a consent (a key that this module does not know is a
//! refusal, so a "consent" that an agent slipped into a request is read as what it is). Until the host has armed it nothing here acts or
//! reads: it fails closed, and `pause` and `stop` are the only words that always work.
//!
//! What stays true however the host uses it: an element is acted on through the accessibility tree and never at a place that was
//! told; the window of Cursio itself is never the target; a password field is never read or written; and the picture the agent has
//! (`frame`) is looked at again just before the action, so a window that changed since is refused, not guessed at.
//!
//! A window is named by its number, the process behind it and when that process began: a pid that comes round again, or a number that
//! another process comes to have, is not the window that was approved. The host is also given the number of the window's creation (a
//! count that only goes up); a window number with a new process behind it is a new creation, and what was approved for the old one is
//! of no use for it. A replay is for the window of a rebuilt app: its elements are named by what they are, the same Thread must have
//! acted before, and the window must not be the one those steps were done on.
//!
//! The person's choice is held to who the window was when they made it. The host says which window they pressed in the list (`choose_window`),
//! and the adapter keeps who it was then, by number, process and start. The pick that follows their yes (`bind`) is refused for a window that has
//! that number and is not that one, whatever app it is of and however it is called, and for a window that could not be told when it was chosen:
//! nothing is lent that the person did not choose, and choosing again is the way back. The host also says which program the list showed behind
//! the window and when it began, as the list noted them when it was made: a list that is older than the program that has the window by the press
//! (even one that has the same pid, handed out again) is no choice of that window, and a new list is.
//!
//! An action is sent only after one more look, at the screen as it is at that moment: the window has the keyboard (one that lost it
//! pauses the lease), is on the screen and has not moved; the screens are those of the look, each with a scale that is known; and what a
//! person would look at to see the element shows this window and no other. The press itself then finds the window and the element again and
//! judges what it finds before it presses: a path only says where to look, and a window that closed or a list that was laid out again would
//! leave another thing at the end of it.
//!
//! What is read has to be the window's own: its elements lie in its frame, and a window that has a twin (the same app, title and place)
//! is not worked on, since the system could not tell which of the two is meant. `show` only says where an element is (`highlight`), for
//! the host to draw. Field replacement uses AXValue on one control. A reviewed key targets only the focused application.
//!
//! A replacement needs a current numeric reference. AX success alone does not advance the sequence. The same window, field,
//! keyboard focus and full string must be observed after delivery. A timeout or lost receipt retires the reference.
//!
//! The tree comes first. A picture of a window is made only when a `preview` asks for one (`image`), for the look whose tree the asker holds
//! (`frame`), and only while the window shows no password field and macOS has let this record the screen (asking for that is the host's):
//! any of those not so is a refusal and nothing is captured, and a look that does not ask never makes a picture. A window is pictured by
//! itself, by its number and never by an area of the screen, so that a window over it is left out of the picture; and the window is found
//! again just before and just after the picture is made, so that one that was closed, handed to another process, moved or resized
//! meanwhile is refused and what was made of it is taken away. Pictures of a window go into a folder that only the person can open, the
//! last few are kept, and a pause, a press or the end of the lease takes them away.
//!
//! An agent is given a window as bytes: when the ask names a size and a weight (`image` is `{ "max_side", "max_bytes" }`, which is how the link
//! asks) the answer is one PNG within them and its size, with `masked` true, and nothing names a file, none is kept, and what the system wrote
//! to make it is gone before it is given. `masked` is said only when nothing protected can be in the picture: no password field anywhere in the
//! window, its elements read to the end (a tree that was cut could hide one), and no secure keyboard input, which is looked at again once the
//! picture is made, with the window and its elements, so that what came into the window meanwhile refuses it. A window that is not the one
//! that was looked at, or a look that is not the one the asker holds, is a refusal at either end. (`image: true` is the earlier way, a file.)
//!
//! A screen is a lease of another kind: it is looked at and never worked on; the grant for it names the screen and the way the screens were
//! set up, and a request for it says `scope: display`. It shows everything on it, so it is given in steps that are each the person's, and
//! only the host can take them (nothing in a request is a yes): the host shows the warning, then a picture for the person alone
//! (`peek_display`), then the person says yes to showing that screen to one agent in one Thread under one lease (`confirm_screen`).
//! Until then a look at the screen is refused and nothing is captured. After it a look says which screen it is and gives its `frame`,
//! and a picture is a second ask for that frame (`image`, with the size and the weight that the agent can take): the screen is checked, the
//! picture is made for the moment and checked again before it is given. Whatever has changed since the yes (a screen plugged in, taken out or
//! set up again, a lease that was paused, taken back or ended, secure keyboard input switched on, a frame that is not the look) refuses it,
//! and a change of the screens ends the yes. What is given is the bytes of one bounded picture and nothing that names a file; none is
//! kept, and nothing is moved or typed on a screen.
//!
//! The person stays in charge. A lease that acts is armed only while the keyboard and the mouse can be listened to (an event tap
//! that consumes review and pointing shortcuts, which needs Input Monitoring: the host asks for it, this never does). A key, a click, a drag, a scroll or a long move of the
//! mouse by the person pauses the lease and makes whatever was in flight old; an event that Cursio posted itself is told from theirs
//! (this module posts none). Esc twice, in any state and whichever app has the keyboard, takes the lease back for good, and the next
//! thing the lease can do is a new yes. Nothing is done in a window whose password field has the cursor, and nothing when the listening
//! has stopped.
//!
//! For the host: `state`, `revoke`, `highlight`, `allow_resume` and `permissions` never wait for a request that is being served, so an
//! interface thread may call them on every frame, and `choose_window` as the person presses a window; `bind`, `arm` and `disarm` do wait, so
//! they are called off it. A `pause` or a `stop` that comes through `handle` takes its effect before it
//! waits, too: what is being served is made old at that moment, and the press that it is about to make is not made.

use super::attended_guard::controls;
use super::attended_ui::Rect as ControlRect;
use super::tree::mac::{Found, Pressed};
use super::tree::{AxNode, MOST_ELEMENT_TEXT, MOST_TREE_DEPTH, MOST_TREE_ELEMENTS, TreeRef, TreeSnapshot, build_outline};
use super::{Front, OWN_WINDOW_REFUSAL, Program, Window, is_cursio_window, one_line, platform};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

mod capture;
pub mod field;
#[path = "attended_mac/review.rs"]
mod pointer_review;

/// A delegated step owns its hold until the controller spends the ticket.
/// Keyboard and app-policy answers use the same surface and epoch checks,
/// without synthesizing a pointer press or accepting an earlier answer.
pub mod review {
    use super::{INTERLOCK, Identity, pointer_review, target};
    use std::sync::{Arc, Mutex, Weak, atomic::{AtomicBool, Ordering}};
    pub use pointer_review::{awaiting_panel_answer, position};
    pub(super) use pointer_review::{Held, guidance};

    static CURRENT: Mutex<Weak<AtomicBool>> = Mutex::new(Weak::new());

    pub struct Review<'a> {
        pointer: pointer_review::Review<'a>,
        surface: target::Surface,
        epoch: u64,
        granted: Arc<AtomicBool>,
    }

    pub fn begin(thread: &str, lease: &str, window: &str, generation: &str) -> Option<Review<'static>> {
        let identity = Identity::parse(window)?;
        let epoch = INTERLOCK.read().1;
        let surface = target::Surface::read(identity.window)?;
        if surface.identity != identity { return None }
        let pointer = pointer_review::begin(thread, lease, window, generation)?;
        if !INTERLOCK.unchanged_since(epoch) { return None }
        let granted = Arc::new(AtomicBool::new(false));
        *CURRENT.lock().ok()? = Arc::downgrade(&granted);
        Some(Review { pointer, surface, epoch, granted })
    }

    pub fn accept_current() {
        if let Ok(slot) = CURRENT.lock() && let Some(grant) = slot.upgrade() {
            grant.store(true, Ordering::Release);
        }
    }

    impl Review<'_> {
        pub fn answered(self) -> bool {
            let alternative = self.granted.load(Ordering::Acquire);
            let clicked = self.pointer.answered();
            clicked || (alternative && self.surface.current() && INTERLOCK.unchanged_since(self.epoch))
        }
    }
}
mod target;
mod settle;
pub mod scroll;

// ---- the words of the door -------------------------------------------------------------------------------

/// The version of the request and the reply that this module speaks.
const VERSION: u64 = 1;

/// The longest an opaque word may be. The whole request (including field text) also has a byte limit.
const MOST_ID: usize = 200;
const MOST_REQUEST: usize = 8 * 1024;

/// The most a role named by a selector may be, and the last of the elements it may count to.
const MOST_ROLE: usize = 64;
const MOST_NTH: usize = 50;

/// How long a lease may last at the longest, in seconds: the host asks for what it wants and gets at most this.
const LONGEST_LEASE: u64 = 30 * 60;

/// The longest side, in pixels, and the weight, in bytes, of a picture of a screen when the asker names none: the agent's own defaults, and so what the person is shown.
const SCREEN_SIDE: u32 = 768;
const SCREEN_BYTES: u64 = 256 << 10;
/// The most that is ever made of a picture of a screen, whatever is asked: what the agent's door holds a picture to as well.
const SCREEN_MOST_SIDE: u32 = 1_568;
const SCREEN_MOST_BYTES: u64 = 1 << 20;
/// A picture is made smaller to be lighter, but not to a side below this: one that small says nothing.
const SCREEN_LEAST_SIDE: u32 = 320;
/// The most that a file of a picture is read from, so that a fault of the tool that wrote it cannot fill the memory.
const SCREEN_MOST_READ: u64 = 16 << 20;
/// How long a picture that the person was shown is good to say yes to, in milliseconds.
const PEEK_VALID_MS: u64 = 120_000;

/// The keys of a request. Anything else is refused: there is no place in a request for a consent, a point or a window of one's own. (`recipient` is the
/// host's word for the agent that is at the Thread, in a look at a screen: it grants nothing, and is compared with the agent that the person's yes names.)
const KEYS: [&str; 12] = ["v", "op", "thread", "lease", "window", "generation", "frame", "selector", "action", "scope", "image", "recipient"];
/// The keys of a selector: an element by its number in the tree that was shown, or by what it is called.
const SELECTOR_KEYS: [&str; 4] = ["ref", "role", "label", "nth"];
/// Words that mean a place on the screen, which no part of a request may carry.
const PLACE_KEYS: [&str; 10] = ["x", "y", "at", "point", "position", "coordinates", "from", "to", "left", "top"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Preview,
    Show,
    Act,
    Pause,
    Stop,
    Resume,
    Replay,
}

impl Op {
    fn parse(word: &str) -> Option<Op> {
        Some(match word {
            "preview" => Op::Preview,
            "show" => Op::Show,
            "act" => Op::Act,
            "pause" => Op::Pause,
            "stop" => Op::Stop,
            "resume" => Op::Resume,
            "replay" => Op::Replay,
            _ => return None,
        })
    }
}

/// What a request is about: the window that was approved, or the display (which is only ever looked at).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scope {
    Window,
    Display,
}

/// What an agent may ask to be done to an element.
#[derive(PartialEq, Eq)]
enum Action {
    Press,
    SetValue(String),
    Scroll(i64),
    Key(String),
}

impl std::fmt::Debug for Action {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt.write_str(self.word())
    }
}

impl Action {
    fn word(&self) -> &'static str {
        match self {
            Self::Press => "press",
            Self::SetValue(_) => "set_value",
            Self::Scroll(_) => "scroll",
            Self::Key(_) => "key",
        }
    }
}

/// How an element is named: by its number in the tree the agent was shown, or by its role and what it is called (the only way that
/// survives a new build of the app, and so the only one a replay may use).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Selector {
    Ref(usize),
    Find { role: String, label: String, nth: Option<usize> },
}

/// A request, read and bounded. The context is the host's; `selector` and `action` are the agent's.
#[derive(Debug)]
struct Request {
    op: Op,
    thread: Option<String>,
    lease: Option<String>,
    window: Option<String>,
    generation: Option<String>,
    frame: Option<String>,
    selector: Option<Selector>,
    action: Option<Action>,
    scope: Scope,
    /// A `preview` that asks for a picture, for the look (`frame`) that the agent holds: of a window, whose tree it holds, or of a screen,
    /// whose name it holds, with the size and weight that it can take (a window's is a file when it said only `true`). Nothing else makes a picture.
    image: Option<Fit>,
    /// Whether the size and the weight were named (`image` is an object): a window is given as bytes then, as a screen always is.
    bounded: bool,
    /// Which agent a look at a screen is for, as the host says it: the agent that is bound to the Thread of the lease.
    recipient: Option<String>,
}

/// What a picture of a screen, or of a window that is given as bytes, is held to: no side longer than `side` pixels and no more than `bytes` bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fit {
    side: u32,
    bytes: u64,
}

impl Fit {
    /// What is made when the asker says only that it wants a picture.
    const DEFAULT: Fit = Fit { side: SCREEN_SIDE, bytes: SCREEN_BYTES };

    /// The bound that was asked for, never past what is ever made.
    fn parse(bound: &serde_json::Map<String, Value>) -> Result<Fit, Refusal> {
        let mut fit = Fit::DEFAULT;
        for (key, value) in bound {
            let number = value.as_u64().filter(|number| *number >= 1);
            match (key.as_str(), number) {
                ("max_side", Some(side)) => fit.side = u32::try_from(side.min(u64::from(SCREEN_MOST_SIDE))).unwrap_or(SCREEN_MOST_SIDE),
                ("max_bytes", Some(bytes)) => fit.bytes = bytes.min(SCREEN_MOST_BYTES),
                ("max_side" | "max_bytes", None) => {
                    return Err(Refusal::BadRequest(format!("`image.{key}` is a number of at least 1")));
                }
                _ => return Err(Refusal::UnknownKey(one_line(&format!("image.{key}"), MOST_ROLE))),
            }
        }
        Ok(fit)
    }
}

/// Why a request was not done. Each has a `code` that a program may rely on and `words` for a person.
#[derive(Debug)]
enum Refusal {
    /// AX accepted the press, but the lease no longer allows checking its effect.
    Sent(Box<Refusal>),
    Unconfirmed,
    BadRequest(String),
    Version,
    UnknownKey(String),
    NotArmed,
    Busy,
    Mismatch(&'static str),
    ViewOnly,
    Scope,
    Expired,
    Paused(Why),
    Revoked,
    NoAccess,
    NoWindow,
    OwnWindow,
    Stale,
    NoElement,
    Ambiguous,
    Disabled,
    NoAction,
    Secret,
    Interrupted,
    Platform(String),
    Internal,
    NeedsLookup,
    NoEarlierRun,
    SameWindow,
    Occluded,
    OffScreen,
    DisplayChanged,
    TwinWindow,
    WrongTree,
    NoRecording,
    NoWatch(String),
    SecretInView,
    /// A screen is looked at only with the person's yes to showing it to this agent, in this Thread, under this lease.
    NoScreenYes,
    /// The person's yes is to a picture that they were shown, and none that is fresh was.
    NoPeek,
    /// Secure keyboard input is on, which is how a password that is being typed shows from outside.
    Typing,
    /// The person has not been told that a screen shows everything on it.
    NoWarning,
    /// The number of the window that the person chose is another process's now (or the window could not be told when it was chosen): it is not the window that they said yes to.
    Replaced,
    /// The person took the control back (the stop button, or Esc twice) after the window of the yes was picked and before the lease for it was armed: the yes is over, and no lease is armed.
    TakenBack,
}

impl Refusal {
    fn cause(&self) -> &Self {
        match self {
            Self::Sent(why) => why,
            other => other,
        }
    }

    fn code(&self) -> &'static str {
        match self {
            Refusal::Sent(cause) => cause.code(),
            Refusal::Unconfirmed => "unconfirmed",
            Refusal::BadRequest(_) => "bad_request",
            Refusal::Version => "version",
            Refusal::UnknownKey(_) => "unknown_key",
            Refusal::NotArmed => "not_armed",
            Refusal::Busy => "busy",
            Refusal::Mismatch(_) => "context_mismatch",
            Refusal::ViewOnly => "view_only",
            Refusal::Scope => "scope",
            Refusal::Expired => "expired",
            Refusal::Paused(_) => "paused",
            Refusal::Revoked => "revoked",
            Refusal::NoAccess => "no_accessibility",
            Refusal::NoWindow => "window_gone",
            Refusal::OwnWindow => "own_window",
            Refusal::Stale => "stale_frame",
            Refusal::NoElement => "no_element",
            Refusal::Ambiguous => "ambiguous",
            Refusal::Disabled => "disabled",
            Refusal::NoAction => "no_action",
            Refusal::Secret => "secret_field",
            Refusal::Interrupted => "interrupted",
            Refusal::Platform(_) => "platform",
            Refusal::Internal => "internal",
            Refusal::NeedsLookup => "needs_lookup",
            Refusal::NoEarlierRun => "no_earlier_run",
            Refusal::SameWindow => "same_window",
            Refusal::Occluded => "occluded",
            Refusal::OffScreen => "off_screen",
            Refusal::DisplayChanged => "display_changed",
            Refusal::TwinWindow => "window_ambiguous",
            Refusal::WrongTree => "tree_mismatch",
            Refusal::NoRecording => "no_recording",
            Refusal::NoWatch(_) => "no_input_watch",
            Refusal::SecretInView | Refusal::Typing => "secret_in_view",
            Refusal::NoScreenYes | Refusal::NoPeek | Refusal::NoWarning => "needs_approval",
            Refusal::Replaced => "window_gone",
            Refusal::TakenBack => "revoked",
        }
    }

    fn words(&self) -> String {
        match self {
            Refusal::Sent(cause) => format!("The press was sent. Its effect is unknown. Do not repeat it. {}", cause.words()),
            Refusal::Unconfirmed => "The window may have changed. Check it before continuing.".into(),
            Refusal::BadRequest(what) => format!("the request is not understood: {what}"),
            Refusal::Version => format!("this speaks version {VERSION} of the request only"),
            Refusal::UnknownKey(key) => {
                format!("`{key}` is not a key of the request: a consent, a place or a window of its own cannot be asked for")
            }
            Refusal::NotArmed => "no window has been approved to work on".to_string(),
            Refusal::Busy => "a window is already being worked on; one at a time".to_string(),
            Refusal::Mismatch(what) => format!("the {what} of the request is not the one that was approved"),
            Refusal::ViewOnly => "the person allowed looking only, not acting".to_string(),
            Refusal::Scope => "that is not what was approved: the window is worked on, the display is only looked at".to_string(),
            Refusal::Expired => "the time that was given for this is over; the person has to say yes again".to_string(),
            Refusal::Paused(Why::Asked) => "paused: waiting for the person to say go on".to_string(),
            Refusal::Paused(Why::Manual) => "paused: the person took the mouse or the keyboard; waiting for them to say go on".to_string(),
            Refusal::Paused(Why::Focus) => "paused: the window is no longer in front; waiting for the person to say go on".to_string(),
            Refusal::Revoked => "the person took the control back (Esc twice); a new yes is needed".to_string(),
            Refusal::NoAccess => "macOS has not let Cursio read or work the windows of other apps (Accessibility). Allow it in System Settings > Privacy & Security > Accessibility, then say yes again; \
                 a whole screen needs only Screen Recording"
                .to_string(),
            Refusal::NoWindow => "the approved window is not on the screen".to_string(),
            Refusal::OwnWindow => OWN_WINDOW_REFUSAL.to_string(),
            Refusal::Stale => "the window changed since it was looked at: look again".to_string(),
            Refusal::NoElement => "no such element in the window".to_string(),
            Refusal::Ambiguous => "more than one element answers to that: name which (`nth`) or use its number".to_string(),
            Refusal::Disabled => "the element is switched off".to_string(),
            Refusal::NoAction => "the element cannot do that".to_string(),
            Refusal::Secret => "a password is for the person to type".to_string(),
            Refusal::Interrupted => "the person took over, so what was left was dropped".to_string(),
            Refusal::Platform(why) => why.clone(),
            Refusal::Internal => "the adapter stopped on an error and ended the lease".to_string(),
            Refusal::NeedsLookup => "a replay names an element by what it is (`role` and `label`), not by its number in an earlier look".to_string(),
            Refusal::NoEarlierRun => "this Thread has not worked on a window before, so there is nothing to replay".to_string(),
            Refusal::SameWindow => "these steps were done on this very window: a replay is for the window of a new build, use act here".to_string(),
            Refusal::Occluded => "the element is covered by another window, or has no place that could be seen: nothing is pressed under it".to_string(),
            Refusal::OffScreen => "the element is not on a screen that is on".to_string(),
            Refusal::DisplayChanged => "the screens are not what they were when the window was looked at, or their scale cannot be told: look again".to_string(),
            Refusal::TwinWindow => "another window of this app has the same title and place, so which one is meant cannot be told: nothing is done".to_string(),
            Refusal::WrongTree => "what was read is not in the approved window: it may be another window of the app, so nothing is shown or done".to_string(),
            Refusal::NoRecording => "macOS has not let this record the screen (Screen Recording)".to_string(),
            Refusal::NoWatch(why) => format!("nothing is worked on while the keyboard and the mouse cannot be watched: {why}"),
            Refusal::SecretInView => "a password field is in the window and a picture of it would show it: the tree says what the window holds".to_string(),
            Refusal::NoScreenYes => "the person has not said yes to showing this screen to this agent, in this Thread, under this lease: nothing was captured".to_string(),
            Refusal::NoPeek => "the person was not shown a picture of this screen just now to say yes to: it is shown again first".to_string(),
            Refusal::Typing => "secure keyboard input is on, so a password may be being typed: no picture is made".to_string(),
            Refusal::NoWarning => "the person was not told first that a screen shows everything on it: nothing was captured".to_string(),
            Refusal::Replaced => "the window that you chose was replaced by another one: choose it again".to_string(),
            Refusal::TakenBack => "the person took the control back while the yes was being made; a new yes is needed".to_string(),
        }
    }
}

// ---- reading a request -------------------------------------------------------------------------------------

/// An opaque word of the context: a short word of plain characters, so that it can go into a log and a reply untouched.
fn opaque(value: &Value, key: &str) -> Result<String, Refusal> {
    let word = value.as_str().ok_or_else(|| Refusal::BadRequest(format!("`{key}` is not a string")))?;
    plain_word(word, key)
}

/// A word that is short and plain, as `opaque` wants it, from a host that gives a string and not a request.
fn plain_word(word: &str, key: &str) -> Result<String, Refusal> {
    let plain = |letter: char| letter.is_ascii_alphanumeric() || "._:~=+-".contains(letter);
    if word.is_empty() || word.len() > MOST_ID || !word.chars().all(plain) {
        return Err(Refusal::BadRequest(format!("`{key}` is not a plain word of at most {MOST_ID} characters")));
    }
    Ok(word.to_string())
}

fn small_number(value: &Value, key: &str, most: usize, least: usize) -> Result<usize, Refusal> {
    let number = value.as_u64().ok_or_else(|| Refusal::BadRequest(format!("`{key}` is not a whole number")))?;
    if number < least as u64 || number > most as u64 {
        return Err(Refusal::BadRequest(format!("`{key}` is not between {least} and {most}")));
    }
    Ok(number as usize)
}

fn parse_selector(value: &Value) -> Result<Selector, Refusal> {
    let object = value.as_object().ok_or_else(|| Refusal::BadRequest("`selector` is not an object".into()))?;
    for key in object.keys() {
        if !SELECTOR_KEYS.contains(&key.as_str()) {
            return Err(Refusal::UnknownKey(format!("selector.{}", one_line(key, MOST_ROLE))));
        }
    }
    if let Some(number) = object.get("ref") {
        if object.len() > 1 {
            return Err(Refusal::BadRequest("a selector is a `ref` or a `role` with a `label`, not both".into()));
        }
        return Ok(Selector::Ref(small_number(number, "ref", MOST_TREE_ELEMENTS, 1)?));
    }
    let text = |key: &str, most: usize| -> Result<String, Refusal> {
        let word = object
            .get(key)
            .and_then(Value::as_str)
            .ok_or_else(|| Refusal::BadRequest(format!("a selector needs a `ref`, or a `role` and a `label` (no `{key}`)")))?
            .trim();
        if word.is_empty() || word.chars().count() > most || word.chars().any(char::is_control) {
            return Err(Refusal::BadRequest(format!("`{key}` is empty, too long or not plain text")));
        }
        Ok(word.to_string())
    };
    let nth = match object.get("nth") {
        Some(number) => Some(small_number(number, "nth", MOST_NTH, 0)?),
        None => None,
    };
    Ok(Selector::Find { role: text("role", MOST_ROLE)?, label: text("label", MOST_ELEMENT_TEXT)?, nth })
}

impl Request {
    fn parse(request: &Value) -> Result<Request, Refusal> {
        let object = request.as_object().ok_or_else(|| Refusal::BadRequest("a request is an object".into()))?;
        if request.to_string().len() > MOST_REQUEST {
            return Err(Refusal::BadRequest(format!("a request is at most {MOST_REQUEST} bytes")));
        }
        for key in object.keys() {
            if PLACE_KEYS.contains(&key.as_str()) || !KEYS.contains(&key.as_str()) {
                return Err(Refusal::UnknownKey(one_line(key, MOST_ROLE)));
            }
        }
        if object.get("v").and_then(Value::as_u64) != Some(VERSION) {
            return Err(Refusal::Version);
        }
        let op = object
            .get("op")
            .and_then(Value::as_str)
            .and_then(Op::parse)
            .ok_or_else(|| Refusal::BadRequest("`op` is one of preview, show, act, pause, stop, resume, replay".into()))?;
        let word = |key: &str| object.get(key).map(|value| opaque(value, key)).transpose();
        let scope = match object.get("scope").map(|value| value.as_str()) {
            None | Some(Some("window")) => Scope::Window,
            Some(Some("display")) => Scope::Display,
            Some(_) => return Err(Refusal::BadRequest("`scope` is window or display".into())),
        };
        let action = match object.get("action") {
            None => None,
            Some(Value::String(word)) if word == "press" => Some(Action::Press),
            Some(Value::Object(map)) if op == Op::Act && scope == Scope::Window
                && map.len() == 2 && map.get("kind").and_then(Value::as_str) == Some("key") => {
                let key = map.get("key").and_then(Value::as_str).filter(|k| super::attended_guard::canonical_key(k))
                    .ok_or_else(|| Refusal::BadRequest("invalid key chord".into()))?;
                Some(Action::Key(key.into()))
            }
            Some(Value::Object(map)) if op == Op::Act && scope == Scope::Window
                && map.len() == 2 && map.get("kind").and_then(Value::as_str) == Some("type") => {
                let text = map.get("text").and_then(Value::as_str)
                    .filter(|s| field::valid(s, super::attended::MOST_TEXT))
                    .ok_or_else(|| Refusal::BadRequest("invalid field value".into()))?;
                Some(Action::SetValue(text.to_owned()))
            }
            Some(Value::Object(map)) if op == Op::Act && scope == Scope::Window
                && map.len() == 2 && map.get("kind").and_then(Value::as_str) == Some("scroll") => {
                let count = map.get("lines").and_then(Value::as_i64).and_then(scroll::lines)
                    .ok_or_else(|| Refusal::BadRequest("invalid scroll distance".into()))?;
                Some(Action::Scroll(count))
            }
            _ => return Err(Refusal::BadRequest("expected a press, field edit or scroll".into())),
        };
        let image = match object.get("image") {
            None | Some(Value::Bool(false)) => None,
            Some(Value::Bool(true)) => Some(Fit::DEFAULT),
            Some(Value::Object(bound)) => Some(Fit::parse(bound)?),
            Some(_) => return Err(Refusal::BadRequest("`image` is true or false, or a size and a weight".into())),
        };
        let bounded = matches!(object.get("image"), Some(Value::Object(_)));
        let request = Request {
            op,
            thread: word("thread")?,
            lease: word("lease")?,
            window: word("window")?,
            generation: word("generation")?,
            frame: word("frame")?,
            selector: object.get("selector").map(parse_selector).transpose()?,
            action,
            scope,
            image,
            bounded,
            recipient: word("recipient")?,
        };
        if matches!(&request.action, Some(Action::SetValue(_) | Action::Key(_))) && !matches!(&request.selector, Some(Selector::Ref(_))) {
            return Err(Refusal::BadRequest("a field edit needs the reference from the current look".into()));
        }
        if matches!(&request.action, Some(Action::Scroll(_))) && !matches!(&request.selector, Some(Selector::Ref(_))) {
            return Err(Refusal::BadRequest("scroll needs a current element reference".into()));
        }
        if request.recipient.is_some() && request.scope != Scope::Display {
            return Err(Refusal::BadRequest("a recipient is named in a look at a screen".into()));
        }
        if request.image.is_some() {
            // A picture is of the look that the agent holds: it is asked for in a look and names the frame. A screen is looked at first, so
            // that the agent knows which screen it is, and then pictured.
            if request.op != Op::Preview {
                return Err(Refusal::BadRequest("a picture is asked for in a look".into()));
            }
            if request.frame.is_none() {
                return Err(Refusal::BadRequest("a picture is of a frame that was given by a look: give the `frame`".into()));
            }
        }
        Ok(request)
    }
}

// ---- the reply -------------------------------------------------------------------------------------------

fn done(tree: Option<String>, evidence: Value) -> Value {
    let mut reply = json!({ "ok": true, "reason": "", "evidence": evidence });
    if let (Some(tree), Some(object)) = (tree, reply.as_object_mut()) {
        object.insert("tree".into(), Value::String(tree));
    }
    reply
}

fn refuse(why: &Refusal, state: State) -> Value {
    if matches!(why.cause(), Refusal::NoAccess | Refusal::NoRecording) {
        return json!({ "ok": false, "reason": why.words(), "code": why.code() });
    }
    json!({ "ok": false, "reason": why.words(), "evidence": { "code": why.code(), "state": state.word() } })
}

// ---- the state of a lease, which the person can change from the keyboard -------------------------------------------

/// Why a lease is paused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The agent or the host asked for it (a question for the person, for one).
    Asked,
    /// The person used the mouse or the keyboard.
    Manual,
    /// The window is no longer the one in front.
    Focus,
}

/// Where a lease stands: nothing approved, working, waiting for the person, or taken back by them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Idle,
    Running,
    Paused(Why),
    Revoked,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            State::Idle => "idle",
            State::Running => "running",
            State::Paused(_) => "paused",
            State::Revoked => "revoked",
        }
    }
}

/// What the person can change at any moment, kept apart from the session so that whoever watches their input (a thread of its own)
/// never waits for a request that is being served: its lock is held for a few assignments and never while anything is read or done.
struct Interlock {
    cell: Mutex<Cell>,
}

struct Cell {
    review: Option<review::Held>,
    state: State,
    /// Counts every change of the lease; a look at the window (`frame`) and an action that was begun belong to one number of it, and
    /// a pause, a stop or a take-over makes both old.
    epoch: u64,
    /// The person said go on, once; a pause is left only with it.
    may_resume: bool,
    /// When the lease began to run (it was armed, or went on), on the clock of the module.
    since_ms: u64,
    /// Whether it was Esc twice that took the lease back (and not the stop button), kept beside `Revoked` so that the person's own word for it can be told. Only a lease that was
    /// taken back has it, and the first way it was taken back is the one that stays.
    escaped: bool,
    /// The yes that is being made, from the pick of its window to the arm of its lease (`Making`); none while no yes is.
    making: Option<Making>,
}

/// What the person did since the window of a yes was picked, before the lease for it is armed. The lease that stood was let go of before the pick and the new one is not armed yet, so a pause, a hand on the
/// mouse or the keyboard, or a take-back in these moments finds no lease to act on and would be lost; it is kept here and met at the arm, which begins the lease held back for what held it (the first
/// reason stays), or does not begin it at all if the person took the control back. It can only make the new lease wait or not begin, and gives it nothing: what was done before the pick was the lease
/// before's and is not carried, and a go on, which is the person's word to a lease that was held, is not kept for the next.
#[derive(Clone, Copy)]
struct Making {
    /// When the window was picked, on the clock of the module: the first moments of a yes are not judged, as those of a lease that runs are not (`GRACE_MS`).
    at_ms: u64,
    /// Why the lease is held back from the start: the first reason that came.
    held: Option<Why>,
    /// Whether the person took the control back since the pick.
    taken_back: bool,
}

impl Interlock {
    fn new() -> Interlock {
        Interlock { cell: Mutex::new(Cell { review: None, state: State::Idle, epoch: 0, may_resume: false, since_ms: 0, escaped: false, making: None }) }
    }

    fn cell(&self) -> MutexGuard<'_, Cell> {
        // Plain state that each method changes in a few assignments: a panic cannot leave it half written.
        self.cell.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read(&self) -> (State, u64) {
        let cell = self.cell();
        (cell.state, cell.epoch)
    }

    /// Where the lease stands, and whether it was Esc twice that took it back: both in one look, so that a new lease cannot come between them.
    fn read_with_cause(&self) -> (State, bool) {
        let cell = self.cell();
        (cell.state, cell.state == State::Revoked && cell.escaped)
    }

    /// The window of a yes was picked: what the person does from now until `arm` is for the lease that the yes makes (`Making`). A yes that was begun and never armed (it was refused on the way) is
    /// forgotten here, so the one that begins now starts clean.
    fn picked(&self, now_ms: u64) {
        self.cell().making = Some(Making { at_ms: now_ms, held: None, taken_back: false });
    }

    /// The yes that was being made came to nothing (its window could not be picked): what the person did while it was tried is of no lease.
    fn forget_the_making(&self) {
        self.cell().making = None;
    }

    /// When the window of the yes that is being made was picked, or none while no yes is.
    fn making_since(&self) -> Option<u64> {
        self.cell().making.map(|making| making.at_ms)
    }

    /// The person's hands, or a pause, came while a yes was being made and no lease is running: the lease that the yes makes begins held back, and the first reason stays. It does nothing when no yes is being made.
    fn hold_the_making(&self, why: Why) {
        if let Some(making) = self.cell().making.as_mut() {
            making.held.get_or_insert(why);
        }
    }

    /// A new lease. Only from nothing, or from one that the person took back (and so said yes again). What the person did while the yes for it was being made is met here, once: a take-back ends
    /// the yes (`Err(State::Revoked)`, nothing is armed) and a hold begins the lease held back, for the reason that came first. A go on that was said earlier is no part of it: the lease begins with none.
    fn arm(&self, now_ms: u64) -> Result<(), State> {
        let mut cell = self.cell();
        let making = cell.making.take();
        match cell.state {
            State::Idle | State::Revoked => {
                if making.is_some_and(|making| making.taken_back) {
                    return Err(State::Revoked);
                }
                cell.state = making.and_then(|making| making.held).map_or(State::Running, State::Paused);
                cell.epoch += 1;
                cell.may_resume = false;
                cell.since_ms = now_ms;
                cell.escaped = false;
                Ok(())
            }
            other => Err(other),
        }
    }

    /// Holds a lease that runs back; the first reason stays. With no lease running it holds back the lease that a yes is making, if one is being made, and nothing else.
    fn pause(&self, why: Why) -> State {
        let mut cell = self.cell();
        if cell.state == State::Running {
            cell.state = State::Paused(why);
            cell.epoch += 1;
            cell.may_resume = false;
        } else if let Some(making) = cell.making.as_mut() {
            making.held.get_or_insert(why);
        }
        cell.state
    }

    fn stop(&self) -> State {
        let mut cell = self.cell();
        if cell.state != State::Idle {
            cell.state = State::Idle;
            cell.epoch += 1;
            cell.may_resume = false;
            cell.escaped = false;
        }
        cell.state
    }

    /// The person took the control back for good: nothing is served until the host arms a new lease. With no lease to take back, a yes that is being made is what is taken back: it is not armed.
    fn revoke(&self) -> State {
        let mut cell = self.cell();
        if let Some(making) = cell.making.as_mut() {
            making.taken_back = true;
        }
        if cell.state != State::Idle {
            cell.state = State::Revoked;
            cell.epoch += 1;
            cell.may_resume = false;
        }
        cell.state
    }

    /// The person pressed Esc twice: taken back for good exactly as `revoke` does it, and the way it was done is kept. A lease that was taken back already keeps the way it was.
    fn revoke_by_escape(&self) -> State {
        let mut cell = self.cell();
        if let Some(making) = cell.making.as_mut() {
            making.taken_back = true;
        }
        if cell.state != State::Idle {
            cell.escaped = cell.escaped || cell.state != State::Revoked;
            cell.state = State::Revoked;
            cell.epoch += 1;
            cell.may_resume = false;
        }
        cell.state
    }

    fn allow_resume(&self) {
        let mut cell = self.cell();
        if matches!(cell.state, State::Paused(_)) {
            cell.may_resume = true;
        }
    }

    fn may_resume(&self) -> bool {
        let cell = self.cell();
        matches!(cell.state, State::Paused(_)) && cell.may_resume
    }

    fn resume(&self, now_ms: u64) -> Result<(), State> {
        let mut cell = self.cell();
        match cell.state {
            State::Paused(_) if cell.may_resume => {
                cell.state = State::Running;
                cell.epoch += 1;
                cell.may_resume = false;
                cell.since_ms = now_ms;
                Ok(())
            }
            other => Err(other),
        }
    }

    /// When the lease that is running began (or went on after a pause), or `None` if none is running.
    fn running_since(&self) -> Option<u64> {
        let cell = self.cell();
        (cell.state == State::Running).then_some(cell.since_ms)
    }

    /// Whether the lease is still running and nothing has changed it since `epoch` was read.
    fn unchanged_since(&self, epoch: u64) -> bool {
        let cell = self.cell();
        cell.state == State::Running && cell.epoch == epoch
    }
}

// ---- the person's hands ----------------------------------------------------------------------------------------

/// The mark that a program of Cursio's puts on the keyboard and mouse events it posts, in the field that the system keeps for it (the
/// user data of the event source), so that they are not taken for the person's. An event is Cursio's own only with this mark and from
/// this very process: the mark alone is a thing that any program could write.
pub const OWN_INPUT_MARK: i64 = 0x4355_5253_494F;

/// What was done at the keyboard or the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The mouse moved.
    Move,
    /// A button went down.
    Press,
    /// The mouse moved with a button down.
    Drag,
    Scroll,
    KeyDown,
    /// A button, a key or a modifier let go: the end of something that began before, which says nothing new.
    Release,
}

/// One input event as the system reports it, reduced to what is judged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Input {
    pub kind: Kind,
    /// The process that posted it; 0 for the hardware.
    pub from_pid: i64,
    pub mark: i64,
    /// The key code, for a key.
    pub key: i64,
    /// How far the mouse moved, in points, for a move.
    pub moved: f64,
}

/// How long after a lease is armed or goes on its first inputs are not judged: the person said yes with a click or a key that may still
/// be letting go, and that is not taking over.
const GRACE_MS: u64 = 120;
/// A mouse that only moves counts when it travels this many points within this many milliseconds: a bump of the desk is not a take-over.
const DRIFT_POINTS: f64 = 10.0;
const DRIFT_MS: u64 = 1_000;
/// The key code of Esc, and how close together, in milliseconds, two of them are the person taking everything back.
const KEY_ESCAPE: i64 = 53;
const DOUBLE_ESCAPE_MS: u64 = super::attended_guard::DOUBLE_ESCAPE_MS;

/// What the person's hands did, judged against the lease. It holds nothing of the screen and never sleeps: whoever asks gives the time.
struct Takeover {
    own_pid: i64,
    drift_from_ms: u64,
    drifted: f64,
    /// When the last Esc was pressed, if the one before it has not made a pair.
    escape_at: Option<u64>,
}

/// What one input came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Heard {
    /// Cursio's own.
    Own,
    /// Nothing that takes over: no lease is running, it has only just begun, or the event says nothing new.
    Nothing,
    /// The person took over: the lease is paused, and what was in flight is dropped (a look or an action that was begun is old).
    Took,
    /// Esc twice: the lease is taken back for good, whatever was running or waiting.
    Revoked,
}

impl Takeover {
    fn new(own_pid: i64) -> Takeover {
        Takeover { own_pid, drift_from_ms: 0, drifted: 0.0, escape_at: None }
    }

    fn hear(&mut self, input: Input, now_ms: u64, interlock: &Interlock) -> Heard {
        if input.from_pid == self.own_pid && input.mark == OWN_INPUT_MARK {
            return Heard::Own;
        }
        // Esc twice takes everything back, from a lease that runs and from one that waits, in the first moments too, and whichever
        // program has the keyboard: it is asked before anything else, and nothing about the window or the focus is.
        if input.kind == Kind::KeyDown && input.key == KEY_ESCAPE && self.is_second_escape(now_ms) && interlock.revoke_by_escape() == State::Revoked {
            return Heard::Revoked;
        }
        let Some(since) = interlock.running_since() else {
            // No lease runs. A yes may be being made (its window was picked and its lease is not armed yet): what the person does once the first moments of the yes are over is for that lease, which then
            // begins held back, as if their hands had come a moment after it began.
            if interlock.making_since().is_some_and(|picked| now_ms >= picked + GRACE_MS) && self.takes_over(input, now_ms) {
                interlock.hold_the_making(Why::Manual);
                return Heard::Took;
            }
            return Heard::Nothing;
        };
        if now_ms < since + GRACE_MS || !self.takes_over(input, now_ms) {
            return Heard::Nothing;
        }
        interlock.pause(Why::Manual);
        Heard::Took
    }

    /// Whether this is the person's hand on the keyboard or the mouse: a key, a button, the wheel, a drag, or a mouse that has travelled far enough; not the end of something that began before.
    fn takes_over(&mut self, input: Input, now_ms: u64) -> bool {
        match input.kind {
            Kind::Press | Kind::Drag | Kind::Scroll | Kind::KeyDown => true,
            Kind::Move => self.has_drifted(input.moved, now_ms),
            Kind::Release => false,
        }
    }

    /// Notes an Esc and says whether it is the second of a pair; a pair is used up, so that three make one pair and a half.
    fn is_second_escape(&mut self, now_ms: u64) -> bool {
        let pair = self.escape_at.is_some_and(|before| now_ms.saturating_sub(before) <= DOUBLE_ESCAPE_MS);
        self.escape_at = if pair { None } else { Some(now_ms) };
        pair
    }

    /// Whether the mouse has now moved far enough, within the last second, to be a hand on it.
    fn has_drifted(&mut self, by: f64, now_ms: u64) -> bool {
        if now_ms.saturating_sub(self.drift_from_ms) > DRIFT_MS {
            self.drift_from_ms = now_ms;
            self.drifted = 0.0;
        }
        self.drifted += by.abs();
        self.drifted >= DRIFT_POINTS
    }
}

// ---- what the host gives: a window, and the right to work on it --------------------------------------------------------

/// What the host approved after the person said yes on the screen.
#[derive(Clone)]
pub struct Grant {
    /// The Thread that holds the lease: the only one whose requests are served.
    pub thread: String,
    pub lease: String,
    pub target: Target,
    /// Whether the person allowed acting, or only looking.
    pub acts: bool,
    /// How long it lasts, in seconds (at most half an hour).
    pub seconds: u64,
}

/// What is approved. The ends of the list are for what comes later.
#[derive(Clone)]
pub enum Target {
    Window { window: String, generation: String },
    /// One screen, to be looked at and nothing else: a lease for it never acts, whatever else the grant says.
    Display { display: String, generation: String },
}

/// What the host learns of a window that the person picked, to show them and to put in the grant.
#[derive(Debug, PartialEq, Eq)]
pub struct Bound {
    pub window: String,
    pub generation: String,
    pub app: String,
    pub title: String,
}

/// The window as the system names it, the process behind it, and when that process began (in microseconds since 1970): a pid is
/// handed out again after a process ends, and a window number may come to be another process's, but the three together are not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Identity {
    window: u32,
    pid: i32,
    started: u64,
}

impl Identity {
    fn token(&self) -> String {
        format!("w1.{}.{}.{}", self.window, self.pid, self.started)
    }

    fn parse(token: &str) -> Option<Identity> {
        let mut parts = token.strip_prefix("w1.")?.split('.');
        let identity = Identity {
            window: parts.next()?.parse().ok()?,
            pid: parts.next()?.parse().ok()?,
            started: parts.next()?.parse().ok()?,
        };
        (parts.next().is_none() && identity.window > 0 && identity.pid > 0).then_some(identity)
    }
}

fn generation_token(number: u64) -> String {
    format!("g1.{number}")
}

/// How a screen is named in the grant and in the context of a request.
fn display_token(id: u32) -> String {
    format!("d1.{id}")
}

fn display_id(token: &str) -> Option<u32> {
    token.strip_prefix("d1.")?.parse().ok().filter(|id| *id > 0)
}

/// A word for the screens as they are set up (where each is, how big, at what scale): the generation of a lease for a screen, so that
/// one that was plugged in, taken out, moved or set to another scale since is not the screen that was approved.
fn config_token(displays: &[Display]) -> String {
    let mut sorted: Vec<&Display> = displays.iter().collect();
    sorted.sort_by_key(|display| display.id);
    let mut text = String::new();
    for display in sorted {
        text.push_str(&format!(
            "{}|{}|{}|{}|{}|{}\n",
            display.id, display.x, display.y, display.width, display.height, display.scale
        ));
    }
    format!("c1.{}", &crate::sha256::hex(text.as_bytes())[..16])
}

fn generation_number(token: &str) -> Option<u64> {
    token.strip_prefix("g1.")?.parse().ok()
}

/// What the adapter has been told of the windows the host picked: which identity a window number has now, and the number of the
/// creation (a count that only goes up, for the whole run of the app) that the host was given for it. A window number that another
/// process comes to have is a new creation with a higher number, and what was approved for the old one stays with the old one.
struct Registry {
    last: u64,
    seen: HashMap<u32, (Identity, u64)>,
}

impl Registry {
    /// The most window numbers that are kept; the oldest creations go first, never the one that is being worked on.
    const MOST: usize = 256;

    fn new() -> Registry {
        Registry { last: 0, seen: HashMap::new() }
    }

    /// The creation number of a window: what it had when the host picked it, or the next one in line if this is another process or
    /// has not been seen.
    fn creation(&mut self, identity: Identity, working_on: Option<u32>) -> u64 {
        if let Some((known, number)) = self.seen.get(&identity.window)
            && *known == identity
        {
            return *number;
        }
        self.last += 1;
        if self.seen.len() >= Self::MOST
            && let Some(oldest) = self.seen.iter().filter(|(window, _)| Some(**window) != working_on).min_by_key(|(_, (_, number))| *number).map(|(window, _)| *window)
        {
            self.seen.remove(&oldest);
        }
        self.seen.insert(identity.window, (identity, self.last));
        self.last
    }

    /// The creation number of this very window, if the host has picked it and nothing has come to have its number since.
    fn current(&self, identity: Identity) -> Option<u64> {
        self.seen.get(&identity.window).filter(|(known, _)| *known == identity).map(|(_, number)| *number)
    }
}

/// A lease that is armed: the grant, the window it is for, the creation of that window it was given, and when it ends.
#[derive(Clone)]
struct Armed {
    grant: Grant,
    identity: Identity,
    window: String,
    generation: String,
    creation: u64,
    acts: bool,
    ends_at: u64,
    /// The window that this Thread last acted on before this lease began: what a replay has to be a different window from.
    earlier: Option<Identity>,
    /// The number of the screen, when the lease is for a screen to be looked at and not for a window.
    display: Option<u32>,
}

/// Where each Thread last acted, for as long as the app runs: a replay is for a window that is not the one the steps were done on.
struct Ran {
    threads: Vec<(String, Identity)>,
}

impl Ran {
    const MOST: usize = 64;

    fn last(&self, thread: &str) -> Option<Identity> {
        self.threads.iter().find(|(known, _)| known == thread).map(|(_, identity)| *identity)
    }

    fn record(&mut self, thread: &str, identity: Identity) {
        self.threads.retain(|(known, _)| known != thread);
        self.threads.push((thread.to_string(), identity));
        if self.threads.len() > Self::MOST {
            self.threads.remove(0);
        }
    }
}

struct Session {
    initial_tree: Option<u64>,
    armed: Option<Armed>,
    interlock: Arc<Interlock>,
    registry: Registry,
    ran: Ran,
    shown: Mark,
    pictures: Pictures,
    consent: Consent,
    /// The window that the person chose last, and who it was when they chose it (`choose_window`).
    choice: Choice,
    /// The lease whose window was found off the screen, and when it was first found so, until it is found on it again (`window_lost_in`).
    missing: Option<(String, u64)>,
    /// The lease whose mark of a point was left behind by its window moving, and where that mark was as the point told it, until the host takes it in (`take_left_in`). It is found at the
    /// tick that sees the window elsewhere (`leave_a_mark_behind`), and it is gone with the next point, with the lease and with a stop.
    left: Option<(String, (f64, f64, f64, f64))>,
}

/// What the person was shown of a screen and said yes to, kept apart from the session like the interlock and the mark: the host takes a yes
/// back without waiting for a request that is being served, and that request looks again before it gives anything.
type Consent = Arc<Mutex<Screen>>;

/// The window that the person chose to show, and who it was then, kept apart from the session as well: the host notes it as the person presses a row of the list, on its interface thread,
/// and must not wait for a request that is being served. The pick that follows the person's yes is held to it (`bind_in`).
type Choice = Arc<Mutex<Option<Chosen>>>;

/// A window as the person chose it. It is replaced whole by the next choice and is not given up by a yes, so that the yes to work, which comes after the yes to look, is to the same window.
struct Chosen {
    window: u32,
    /// Who the window was when it was chosen: its number, the process behind it and when that process began. None where that could not be told (the window was not on the screen, its
    /// process could not be asked when it began, it is Cursio's own or has a twin, or the list that the person chose from showed another process behind it): no yes is to such a choice.
    identity: Option<Identity>,
}

#[derive(Default)]
struct Screen {
    /// The picture that the person was shown last, and nothing of the picture itself: which one, of what, and when.
    peek: Option<Peeked>,
    /// The person's yes to showing a screen to an agent, once they said it.
    yes: Option<Yes>,
    /// Counts the pictures that were shown, so that none is shown under a word that an earlier one had.
    peeks: u64,
}

impl Screen {
    /// Nothing that was shown or said yes to is good any more.
    fn forget(&mut self) {
        self.peek = None;
        self.yes = None;
    }
}

/// A picture of a screen that the person was shown, as far as a yes needs to know it: the word for it, the screen and the setup of the screens
/// it was of, and when.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Peeked {
    id: String,
    display: String,
    generation: String,
    at_ms: u64,
}

/// The person's yes to showing one screen, as it was set up, to one agent in one Thread under one lease. It is what a look at a screen
/// checks against the lease that is armed: a yes for anything else is no yes at all.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Yes {
    thread: String,
    lease: String,
    display: String,
    generation: String,
    recipient: String,
}

impl Yes {
    /// Whether the yes is for this very lease, of this Thread, for this screen and its setup.
    fn is_for(&self, armed: &Armed) -> bool {
        self.thread == armed.grant.thread
            && self.lease == armed.grant.lease
            && self.display == armed.window
            && self.generation == armed.generation
    }
}

/// The pictures made for the agent, in a folder of their own: a few are kept, the oldest go first, and all go when the lease ends.
struct Pictures {
    kept: Vec<PathBuf>,
    made: u64,
}

impl Pictures {
    /// The most that are kept.
    const MOST: usize = 3;

    fn new() -> Pictures {
        Pictures { kept: Vec::new(), made: 0 }
    }

    fn forget_all(&mut self) {
        for path in self.kept.drain(..) {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Where the host is to draw a mark over the screen, to show the person which element an agent means, and what the mark is for.
#[derive(Clone, Debug, PartialEq)]
pub struct Highlight {
    pub window: u32,
    pub label: String,
    /// The element's place in the points of the screen: x, y, width and height.
    pub at: (f64, f64, f64, f64),
}

/// A highlight and the time and the lease it belongs to: it is gone when its few seconds are over or when the lease was paused, stopped
/// or taken back since.
#[derive(Clone)]
struct Shown {
    highlight: Highlight,
    epoch: u64,
    until: u64,
    /// The window as it stood when the point was made. The place of the element is in the points of the screen, so the mark is over the element only while the window is where it was.
    window: Window,
}

/// How long a highlight stays on the screen, in milliseconds.
const SHOWN_FOR_MS: u64 = 5_000;

/// The highlight that is on, kept apart from the session like the interlock, so that the host asks for it on every frame without waiting
/// for a request that is being served.
type Mark = Arc<Mutex<Option<Shown>>>;

/// What the person can change at any moment, for the whole app: the session works with it, and the host reads and changes it without
/// waiting for a request that is being served.
static INTERLOCK: LazyLock<Arc<Interlock>> = LazyLock::new(|| Arc::new(Interlock::new()));

static MARK: LazyLock<Mark> = LazyLock::new(|| Arc::new(Mutex::new(None)));

static CONSENT: LazyLock<Consent> = LazyLock::new(|| Arc::new(Mutex::new(Screen::default())));

static CHOICE: LazyLock<Choice> = LazyLock::new(|| Arc::new(Mutex::new(None)));

static SESSION: LazyLock<Mutex<Session>> = LazyLock::new(|| {
    Mutex::new(Session { shown: MARK.clone(), consent: CONSENT.clone(), choice: CHOICE.clone(), ..Session::new(INTERLOCK.clone()) })
});

/// The session of the app. One that a panic left half written is believed in nothing: it is cleared, and the lease with it.
fn lock_session() -> MutexGuard<'static, Session> {
    match SESSION.lock() {
        Ok(guard) => guard,
        Err(poisoned) => {
            let mut guard = poisoned.into_inner();
            guard.clear();
            RealMac.unwatch();
            SESSION.clear_poison();
            guard
        }
    }
}

impl Session {
    fn new(interlock: Arc<Interlock>) -> Session {
        Session {
            initial_tree: None,
            armed: None,
            interlock,
            registry: Registry::new(),
            ran: Ran { threads: Vec::new() },
            shown: Arc::new(Mutex::new(None)),
            pictures: Pictures::new(),
            consent: Arc::new(Mutex::new(Screen::default())),
            choice: Arc::new(Mutex::new(None)),
            missing: None,
            left: None,
        }
    }

    fn mark(&self) -> MutexGuard<'_, Option<Shown>> {
        // A highlight is replaced whole: a panic cannot leave it half written.
        self.shown.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn consent(&self) -> MutexGuard<'_, Screen> {
        // What was shown and said yes to is replaced whole, in a few assignments: a panic cannot leave it half written.
        self.consent.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn choice(&self) -> MutexGuard<'_, Option<Chosen>> {
        // A choice is replaced whole, in one assignment: a panic cannot leave it half written.
        self.choice.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn state(&self) -> State {
        self.interlock.read().0
    }

    fn clear(&mut self) {
        self.armed = None;
        self.initial_tree = None;
        self.missing = None;
        self.left = None;
        *self.mark() = None;
        self.consent().forget();
        self.pictures.forget_all();
        self.interlock.stop();
    }
}

// ---- the door ---------------------------------------------------------------------------------------------

/// Boundary v1. Never panics and never blocks on the person: the reply says `ok`, why not (`reason`, and `evidence.code` to rely on),
/// and the `tree` and `evidence` of what was asked.
pub fn handle(request: &Value) -> Value {
    let paused = take_power_away(&INTERLOCK, request);
    let mut session = lock_session();
    if paused {
        RealMac.note("attended: paused");
    }
    guarded(&mut session, &mut RealMac, request)
}

/// A `pause` or a `stop` only takes power away, so it takes effect before it waits for the request that is being served (`disarm` is the same for the host's own stop): the lease is held back
/// or ended at the moment that was asked, and whatever that request has begun is made old, down to the press that it is about to make. The request itself is served in its turn, and the
/// lease is cleared there. It says whether a lease that was running was held back here, for the line that the person's log is given then.
fn take_power_away(interlock: &Interlock, request: &Value) -> bool {
    match Request::parse(request).map(|request| request.op) {
        Ok(Op::Pause) => {
            let was_running = interlock.read().0 == State::Running;
            interlock.pause(Why::Asked);
            was_running
        }
        Ok(Op::Stop) => {
            interlock.stop();
            false
        }
        _ => false,
    }
}

/// The host's side of the door: what the person picked, for the grant. It waits for a request that is being served, so a host calls it
/// off its interface thread.
pub fn bind(window: u32) -> Result<Bound, String> {
    let mut session = lock_session();
    bind_in(&mut session, &RealMac, window).map_err(|why| why.words())
}

/// The host's side of the door: the person pressed this window in the list of what to show, and who it is now is kept for the yes that follows (`bind` is refused for a window that has this number
/// and is not that one, and for a choice that could not tell who the window was). `listed` is the program that the list showed behind the window and when it began, as the list noted them when it was
/// made, where the host has it: another that has the number by the time of the press is not the window that the person pressed, and neither is a program that has come to have the same pid since the
/// list was made. It reads the system's list and the start of one process and waits for nothing, so a host calls it on its interface thread, as the person presses; it touches no lease.
pub fn choose_window(window: u32, listed: Option<Program>) {
    choose_in(&CHOICE, &RealMac, window, listed);
}

/// The host's side of the door: the screen that the person picked to be looked at, for the grant.
pub fn bind_display(display: u32) -> Result<Bound, String> {
    INTERLOCK.picked(RealMac.now_ms());
    let bound = bind_display_in(&RealMac, display).map_err(|why| why.words());
    if bound.is_err() {
        INTERLOCK.forget_the_making();
    }
    bound
}

/// The host's side of the door: the screens that can be lent to be looked at, each by the system's number and a name for the person to tell them by, the main one first. It reads the
/// system's list and waits for nothing, so a host asks it when a list opens.
pub fn displays_to_lend() -> Vec<(u32, String)> {
    displays_in(&RealMac)
}

/// The host's side of the door: whether the word that a grant names its target by is a screen's.
pub fn is_display_token(token: &str) -> bool {
    display_id(token).is_some()
}

/// The host's side of the door: why the screen that is lent is not the one that was picked any more, or none while it is. A lease that is not of a screen, and none, are never lost here.
/// It never waits for a request that is being served: a session that is busy is asked again at the next tick.
pub fn display_lost() -> Option<String> {
    let session = SESSION.try_lock().ok()?;
    display_lost_in(&session, &RealMac)
}

/// What the person is shown of a screen before they are asked whether to show it to an agent: which screen, as the grant names it, and a
/// picture of it for them alone.
#[derive(Debug)]
pub struct Peek {
    /// The word for this very picture: the yes names it, so that it is a yes to what was shown and to nothing else.
    pub id: String,
    pub display: String,
    pub generation: String,
    pub width: u32,
    pub height: u32,
    /// The bytes of a PNG, made for the moment and kept nowhere: for the person's own eyes, and no agent is given it.
    pub png: Vec<u8>,
}

/// The person's yes to showing the screen that they were shown to one agent, in one Thread, under the lease that the host armed for it.
#[derive(Clone, Debug)]
pub struct ScreenYes {
    /// The picture that the person was shown (`Peek::id`).
    pub peek: String,
    pub thread: String,
    pub lease: String,
    /// The agent that the screen is shown to, as the host names it.
    pub recipient: String,
}

/// The host's side of the door: a picture of a screen, for the person alone, once the person has been warned that everything on the
/// screen goes to the agent. Nothing in a request does this, and no agent is given the picture. It waits for a request that is being
/// served, so a host calls it off its interface thread.
pub fn peek_display(display: u32, warned: bool) -> Result<Peek, String> {
    let mut session = lock_session();
    peek_in(&mut session, &mut RealMac, display, warned).map_err(|why| why.words())
}

/// The host's side of the door: the person said yes to showing the screen that they were shown to this agent, and a lease for the screen
/// is armed. Nothing in a request does this. A look at the screen is served only after it, and only for the lease and the Thread that
/// it names. It waits for a request that is being served, so a host calls it off its interface thread.
pub fn confirm_screen(yes: ScreenYes) -> Result<(), String> {
    let mut session = lock_session();
    confirm_in(&mut session, &RealMac, yes).map_err(|why| why.words())
}

/// The host's side of the door: the person takes their yes back, or closes what they were shown. It never waits for a request that is being
/// served, and one that is being served finds it gone before it gives anything.
pub fn withdraw_screen() {
    CONSENT.lock().unwrap_or_else(PoisonError::into_inner).forget();
}

/// The host's side of the door: why the window that is lent cannot be read or worked any more (macOS took Accessibility back), or none while it can. A lease of a screen, and none, are never lost
/// here. It never waits for a request that is being served: a session that is busy is asked again at the next tick.
pub fn access_lost() -> Option<String> {
    let session = SESSION.try_lock().ok()?;
    access_lost_in(&session, &RealMac)
}

/// The host's side of the door: why the window that is lent is not the one that was approved any more, or none while it is. A lease that is not of a window, and none, are never lost here.
/// It never waits for a request that is being served: a session that is busy is asked again at the next tick.
pub fn window_lost() -> Option<String> {
    let mut session = SESSION.try_lock().ok()?;
    window_lost_in(&mut session, &RealMac)
}

/// A handoff lasts only while the selected window has focus. Skip busy ticks and unknown foreground apps.
pub fn lent_app_in_front() -> Option<bool> {
    let session = SESSION.try_lock().ok()?;
    lent_app_in_front_in(&session, &RealMac)
}

fn lent_app_in_front_in(session: &Session, mac: &impl Mac) -> Option<bool> {
    let armed = session.armed.as_ref().filter(|armed| armed.display.is_none())?;
    let front = mac.front();
    if front.as_ref()?.pid? != armed.identity.pid || !mac.can_control() {
        return Some(false);
    }
    let Ok(window) = live_window(armed, mac, &session.registry) else {
        return Some(false);
    };
    has_the_keyboard(mac, &front, &window).ok()
}

/// The host's side of the door: the lease whose mark of a point was left behind because its window was seen at another place or size than it stood at when the point was made, and where the
/// mark was, in the points of the screens as the point told it; none while no mark was left behind. It is told again until it is taken in (`mark_left_taken`). It never waits for a request that
/// is being served: a session that is busy is asked again at the next tick.
pub fn mark_left_behind() -> Option<(String, (f64, f64, f64, f64))> {
    let session = SESSION.try_lock().ok()?;
    left_behind_in(&session)
}

/// The host's side of the door: the word of `mark_left_behind` is taken in for `lease`, and is not told again; it says whether it was this call that took it. A word that is another lease's is
/// left as it is, and so is one that a point made since has taken away itself: a host that was not the one that took it tells nothing. It never waits for a request that is being served: a word that
/// was not taken is told again at the next tick.
pub fn mark_left_taken(lease: &str) -> bool {
    SESSION.try_lock().is_ok_and(|mut session| take_left_in(&mut session, lease))
}

/// The host's side of the door: the person said yes. Nothing in a request does this. It waits for a request that is being served (and
/// for the listening to start), so a host calls it off its interface thread.
pub fn arm(grant: Grant) -> Result<(), String> {
    let mut session = lock_session();
    arm_in(&mut session, &mut RealMac, grant).map_err(|why| why.words())?;
    if let Some(armed) = session.armed.as_ref().filter(|a| a.display.is_none()) {
        let pid = armed.identity.pid;
        let app = std::process::Command::new("/usr/bin/lsappinfo")
            .args(["info", "-only", "name", "-only", "bundleid", "-only", "pid", &format!("pid={pid}")])
            .output().ok().filter(|out| out.status.success())
            .and_then(|out| super::parse_front(&String::from_utf8_lossy(&out.stdout)))
            .filter(|front| front.pid == Some(pid) && process_started(pid) == Some(armed.identity.started))
            .and_then(|front| front.bundle).map(|id| format!("bundle:{id}"));
        controls::bind(&armed.window, &armed.grant.lease, app);
    }
    Ok(())
}

/// What macOS has let this do. The host shows it before it asks for a lease, and asks for what is missing itself: nothing here ever asks.
/// Looking at a window needs `accessibility`, a picture needs `screen_recording`, and working on a window needs `input_monitoring` as well,
/// so that a person who takes the mouse or the keyboard is heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Permissions {
    pub accessibility: bool,
    pub screen_recording: bool,
    pub input_monitoring: bool,
}

pub fn permissions() -> Permissions {
    permissions_of(&RealMac)
}

fn permissions_of(mac: &impl Mac) -> Permissions {
    Permissions { accessibility: mac.can_control(), screen_recording: mac.can_record(), input_monitoring: mac.can_watch() }
}

/// The host's side of the door: the person said go on after a pause. It lets one `resume` through.
pub fn allow_resume() {
    INTERLOCK.allow_resume();
}

/// The host's side of the door: the person pressed "Switch to" for the window that is lent, which asks its app, and no other, to come in front (`bring_forward_in`). Nothing in a request does this, and it
/// goes on for nothing: the lease stands as it was, and a pause is left only by the person's go on. It waits for a request that is being served, so a host calls it off its interface thread.
pub fn bring_forward() -> Result<(), String> {
    let mut session = lock_session();
    bring_forward_in(&mut session, &mut RealMac).map_err(|why| why.words())
}

/// The host's side of the door: the end of the lease, whatever is being served. What is in flight is made old at once; the lease itself is
/// cleared when that request has ended, so a host calls it off its interface thread (`revoke` is the one that never waits).
pub fn disarm() {
    INTERLOCK.stop();
    let mut session = lock_session();
    stop_in(&mut session, &mut RealMac);
}

/// The host's side of the door: the lease is let go of because the yes that is to take its place is being made. It is `disarm` in everything but the listening to the person's hands, which goes on
/// until the lease that the yes makes is armed, so that what their hands do in between is heard (`Takeover::hear`) and not lost with the listening. A yes that does not come to be ends the lease
/// that stood, and the listening with it (`stop_in`); a yes to look only ends it when its lease is armed (`arm_in`); and the listening keeps the end that the lease that went gave it, which
/// nothing here pushes out. So it lasts no longer than the lease that the person said yes to, and it never serves a lease that only looks.
pub fn disarm_to_replace() {
    INTERLOCK.stop();
    let mut session = lock_session();
    replace_in(&mut session, &mut RealMac);
}

/// Where the lease stands, for the mark that tells the person.
pub fn state() -> State {
    let state = INTERLOCK.read().0;
    // The visual driver checks this before each post, including drag segments.
    // The host polls state_and_cause separately for durable native holds.
    if state == State::Running && controls::input_blocked() { State::Paused(Why::Asked) } else { state }
}

/// Where the lease stands, and whether it was Esc twice that took it back: the host says which of its words the person is told.
pub fn state_and_cause() -> (State, bool) {
    INTERLOCK.read_with_cause()
}

/// The person takes the control back for good (a stop button, say): nothing is served until the host arms a new lease. It never waits for
/// a request that is being served, and does nothing when no lease is armed.
pub fn revoke() -> State {
    INTERLOCK.revoke()
}

/// What the host is to draw over the screen now to show which element is meant, or `None`. It is the host that draws it: the adapter
/// gives a place and a name, and sends nothing to the window.
pub fn highlight() -> Option<Highlight> {
    highlight_of(&MARK, &INTERLOCK, clock_ms())
}

fn highlight_in(session: &Session, mac: &impl Mac) -> Option<Highlight> {
    highlight_of(&session.shown, &session.interlock, mac.now_ms())
}

fn highlight_of(mark: &Mutex<Option<Shown>>, interlock: &Interlock, now_ms: u64) -> Option<Highlight> {
    let shown = mark.lock().unwrap_or_else(PoisonError::into_inner);
    let shown = shown.as_ref()?;
    (now_ms < shown.until && interlock.unchanged_since(shown.epoch)).then(|| shown.highlight.clone())
}

fn guarded(session: &mut Session, mac: &mut impl Mac, request: &Value) -> Value {
    let served = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handle_in(&mut *session, &mut *mac, request)));
    served.unwrap_or_else(|_| {
        stop_in(session, mac);
        refuse(&Refusal::Internal, State::Idle)
    })
}

fn handle_in(session: &mut Session, mac: &mut impl Mac, request: &Value) -> Value {
    let request = match Request::parse(request) {
        Ok(request) => request,
        Err(why) => return refuse(&why, session.state()),
    };
    let served = match request.op {
        Op::Stop => Ok(stop_in(session, mac)),
        Op::Pause => Ok(pause_in(session, mac)),
        Op::Preview => preview(session, mac, &request),
        Op::Act => act(session, mac, &request, false),
        Op::Resume => resume(session, mac, &request),
        Op::Show => show(session, mac, &request),
        Op::Replay => act(session, mac, &request, true),
    };
    served.unwrap_or_else(|why| {
        if matches!(why.cause(), Refusal::NoAccess | Refusal::NoRecording | Refusal::WrongTree | Refusal::NoWindow | Refusal::Interrupted | Refusal::Expired) {
            session.pictures.forget_all();
            *session.mark() = None;
            session.interlock.cell().epoch += 1;
        }
        if matches!(request.op, Op::Act | Op::Replay) {
            // The code only: what an agent wrote never goes into the person's log.
            mac.note(&format!("attended: refused {}", why.code()));
        }
        refuse(&why, session.state())
    })
}

// ---- the lease ------------------------------------------------------------------------------------------

/// The window of a yes is picked. The yes is being made from here to the arm of its lease, and what the person does in between is for that lease (`Interlock::picked`); a pick that is refused makes no yes,
/// and nothing is kept of what happened while it was tried.
fn bind_in(session: &mut Session, mac: &impl Mac, window: u32) -> Result<Bound, Refusal> {
    session.interlock.picked(mac.now_ms());
    let bound = pick_window(session, mac, window);
    if bound.is_err() {
        session.interlock.forget_the_making();
    }
    bound
}

fn pick_window(session: &mut Session, mac: &impl Mac, window: u32) -> Result<Bound, Refusal> {
    // 0 is the system's "no window": nothing to look for.
    if window == 0 {
        return Err(Refusal::NoWindow);
    }
    let windows = mac.windows().map_err(Refusal::Platform)?;
    let (identity, found) = the_window(mac, &windows, window)?;
    // The yes is to the window that the person chose. A number that is another process's by now, of whatever app, is not that window, and a choice that could not tell who the window was is
    // no choice to say yes to: nothing is registered or bound for it, and the person chooses again. Direct host bindings are possible only when there is no pending choice.
    if let Some(chosen) = session.choice().as_ref()
        && (chosen.window != window || chosen.identity != Some(identity))
    {
        return Err(Refusal::Replaced);
    }
    let working_on = session.armed.as_ref().map(|armed| armed.identity.window);
    let creation = session.registry.creation(identity, working_on);
    Ok(Bound {
        window: identity.token(),
        generation: generation_token(creation),
        app: one_line(&found.app, MOST_ELEMENT_TEXT),
        title: one_line(&found.title, MOST_ELEMENT_TEXT),
    })
}

/// The window that has this number as the system lists it, and who it is: the number, the process behind it and when that process began. Not one that is off the screen, one that is Cursio's own,
/// one that has a twin (the system could not tell which of the two is meant), or one whose process cannot be asked when it began (it could not be told from another that came to have its pid).
fn the_window<'a>(mac: &impl Mac, windows: &'a [Window], window: u32) -> Result<(Identity, &'a Window), Refusal> {
    let found = target::unique(windows, window, |one| one.id).filter(|one| one.visible()).ok_or(Refusal::NoWindow)?;
    if is_cursio_window(found, mac.own_pid()) {
        return Err(Refusal::OwnWindow);
    }
    // A process that cannot be asked when it began cannot be told from another one that came to have its pid.
    let started = mac.started(found.pid).ok_or(Refusal::NoWindow)?;
    if has_a_twin(found, windows) {
        return Err(Refusal::TwinWindow);
    }
    Ok((Identity { window: found.id, pid: found.pid, started }, found))
}

/// The person chose this window to show: who it is now is kept, whole, in the place of the choice before it. The yes that follows is to this window and to none that comes to have its number before then.
fn choose_in(choice: &Choice, mac: &impl Mac, window: u32, listed: Option<Program>) {
    let identity = mac.windows().ok().and_then(|windows| {
        let (identity, _) = the_window(mac, &windows, window).ok()?;
        // The list that the person pressed showed the program that had the number when it was drawn, and when that program began: another that has the number now is not the window that they pressed,
        // and neither is a program that has the same pid and began later (the pid was handed out again after the list was drawn). A list that could not tell when its program began cannot be held to it.
        listed.is_none_or(|program| program.pid == identity.pid && program.started == Some(identity.started)).then_some(identity)
    });
    *choice.lock().unwrap_or_else(PoisonError::into_inner) = Some(Chosen { window, identity });
}

fn bind_display_in(mac: &impl Mac, id: u32) -> Result<Bound, Refusal> {
    let displays = mac.displays().map_err(Refusal::Platform)?;
    let found = the_display(id, &displays)?;
    Ok(Bound {
        window: display_token(id),
        generation: config_token(&displays),
        app: format!("Screen {id}"),
        title: format!("{} x {} points, scale {}", found.width.round(), found.height.round(), found.scale),
    })
}

/// The screens that can be lent, as the person is offered them: the main one first (it lies at the origin of the screens' own space), then the others from left to right, each by its
/// number and a name that tells it from the rest. A screen whose scale cannot be told is none of them: it would be refused where it is picked.
fn displays_in(mac: &impl Mac) -> Vec<(u32, String)> {
    let Ok(mut displays) = mac.displays() else { return Vec::new() };
    displays.retain(Display::scale_is_known);
    let at_origin = |display: &Display| display.x == 0.0 && display.y == 0.0;
    displays.sort_by(|a, b| at_origin(b).cmp(&at_origin(a)).then(a.x.total_cmp(&b.x)).then(a.y.total_cmp(&b.y)).then(a.id.cmp(&b.id)));
    displays
        .iter()
        .enumerate()
        .map(|(place, display)| {
            let size = format!("{} x {}", display.width.round(), display.height.round());
            let name = if at_origin(display) { format!("Main, {size}") } else { format!("Screen {}, {size}", place + 1) };
            (display.id, name)
        })
        .collect()
}

/// Why the screen of the lease is not the one that was picked any more: it was unplugged, the screens are not set up as they were (one was plugged in, moved or set to another scale), or
/// the system no longer lets a picture of it be made, which is all that a lease for a screen is for. None for a lease that is of a window and for none: only a screen is watched here, and
/// a request that finds the screen changed is refused on its own (`live_display`), which ends nothing.
fn display_lost_in(session: &Session, mac: &impl Mac) -> Option<String> {
    let armed = session.armed.as_ref()?;
    armed.display?;
    if !mac.can_record() {
        return Some("macOS no longer lets Cursio record the screen".to_string());
    }
    match live_display(armed, mac) {
        Ok(_) => None,
        Err(Refusal::OffScreen) => Some("the screen was unplugged".to_string()),
        Err(Refusal::DisplayChanged) => Some("the screens were set up another way".to_string()),
        Err(other) => Some(other.words()),
    }
}

/// Why the window of the lease cannot be read or worked any more: macOS took Accessibility back while it was lent, and every look and every press of a window goes through it. None for a lease of a
/// screen (a picture needs the other leave and no tree is read), for none, and while the leave stands. A request that finds it gone is refused on its own; it is the host's poll that ends the lease, so
/// that what was said yes to (a question that waits, a yes that was not used) is not carried on when the leave comes back: the window is lent again by a new yes, and looked at again before it is worked.
fn access_lost_in(session: &Session, mac: &impl Mac) -> Option<String> {
    let armed = session.armed.as_ref()?;
    if armed.display.is_some() || mac.can_control() {
        return None;
    }
    Some(
        "macOS no longer lets Cursio read or work the windows of other apps (Accessibility): allow it again in System Settings > Privacy & Security > Accessibility, then say yes again"
            .to_string(),
    )
}


/// How long the window of a lease may be missing from the system's list before it is taken for closed. The list is of the windows that are on the screen, so a window is off it for a moment
/// when its app is hidden or the person goes to another Space, and is back on it; one that was closed is not.
pub const OFF_SCREEN_MS: u64 = 2_000;

/// Why the window of the lease is not the one that was approved any more, so that the lease is over before anything is asked of it: the number is another process's now (the window was
/// closed and another app opened one that came to have it), which is told at once, or the window is not listed at all and has not been for `OFF_SCREEN_MS` (it was closed), and a window that is
/// listed again starts that count anew. The title of a window is no part of this: it changes while a person works, and the window that has the approved number, process and start is the one,
/// whatever it is called. None for a lease that is of a screen (`display_lost_in`) and for none, and while the system cannot be asked, which is not a window that is gone. The window that is
/// found to be the approved one is also where a mark of a point is found to have been left behind (`leave_a_mark_behind`): it is read here for that and for nothing else.
fn window_lost_in(session: &mut Session, mac: &impl Mac) -> Option<String> {
    let Some(armed) = session.armed.as_ref().filter(|armed| armed.display.is_none()) else {
        session.missing = None;
        return None;
    };
    let (identity, lease) = (armed.identity, armed.grant.lease.clone());
    let windows = mac.windows().ok()?;
    match approved_window(armed, mac, &session.registry, &windows) {
        Ok(window) => {
            session.missing = None;
            let covered = session.mark().as_ref().is_some_and(|shown| {
                shown.until > mac.now_ms() && uncovered(&window, shown.highlight.at, &windows).is_err()
            });
            leave_a_mark_behind(session, &lease, &window, covered);
            None
        }
        Err(Refusal::TwinWindow) => {
            session.missing = None;
            None
        }
        Err(Refusal::Mismatch(_)) => Some(REPLACED_WORDS.to_string()),
        Err(Refusal::NoWindow) => {
            let taken = windows.iter().any(|one| {
                one.id == identity.window && (one.pid != identity.pid || mac.started(one.pid).is_some_and(|start| start != identity.started))
            });
            if taken {
                return Some(REPLACED_WORDS.to_string());
            }
            let now = mac.now_ms();
            let since = match &session.missing {
                Some((known, since)) if *known == lease => *since,
                _ => now,
            };
            session.missing = Some((lease, since));
            (now.saturating_sub(since) >= OFF_SCREEN_MS).then(|| Refusal::NoWindow.words())
        }
        Err(_) => None,
    }
}

/// A mark of a point that is on is left behind where the window is seen at another place or size than it stood at when the point was made: the element is not under it any more. It is taken
/// off here, and the lease it was made for is told where it was (`left_behind_in`), so that the ring that the host drew from it is taken off with it. What is seen of the window is what
/// `window_lost_in` has read already, so nothing is read for this; and where that cannot prove that the window moved (no mark, a mark of a lease that was paused, stopped or replaced since,
/// a place that is not a number) the mark is left as it is. A mark is held to its window for as long as the host keeps its ring, which is longer than the few seconds of the mark.
fn leave_a_mark_behind(session: &mut Session, lease: &str, now: &Window, covered: bool) {
    let at = {
        let mut mark = session.mark();
        let Some(shown) = mark.as_ref() else { return };
        if !session.interlock.unchanged_since(shown.epoch) || (!covered && !has_moved(&shown.window, now)) {
            return;
        }
        let at = shown.highlight.at;
        *mark = None;
        at
    };
    // The place is told as the point told it (`show`), which is how the host finds the ring that was drawn from it.
    session.left = Some((lease.to_string(), (at.0.round(), at.1.round(), at.2.round(), at.3.round())));
}

/// Whether a window is seen at another place or size than it stood at: by more than the slack with which a look takes it for the same place (`seeable`). A place that is not a number says
/// nothing either way, and is not taken for a move.
fn has_moved(was: &Window, now: &Window) -> bool {
    let known = |window: &Window| [window.x, window.y, window.width, window.height].iter().all(|edge| edge.is_finite());
    known(was) && known(now) && !same_place(was, now, 0.5)
}

/// The lease whose mark was left behind by its window moving and where the mark was, or none: what `window_lost_in` found, until it is taken in.
fn left_behind_in(session: &Session) -> Option<(String, (f64, f64, f64, f64))> {
    session.left.clone()
}

/// The word of `left_behind_in` is taken in for `lease`: it is not told again, and it is said whether this call took it. A word that is another lease's is left as it is.
fn take_left_in(session: &mut Session, lease: &str) -> bool {
    let is_this_lease = session.left.as_ref().is_some_and(|(held, _)| held.as_str() == lease);
    if is_this_lease {
        session.left = None;
    }
    is_this_lease
}

/// What a lease that ended because another window had the number of the approved one is told.
const REPLACED_WORDS: &str = "the approved window was closed, and the number it had is another window's now";

/// The lease for a screen: looked at, never worked on.
fn arm_display(session: &mut Session, mac: &mut impl Mac, grant: Grant) -> Result<(), Refusal> {
    let Target::Display { display, generation } = &grant.target else {
        return Err(Refusal::Internal);
    };
    let id = display_id(display).ok_or_else(|| Refusal::BadRequest("the grant names no screen".into()))?;
    if grant.acts {
        return Err(Refusal::BadRequest("a screen is looked at and is never worked on".into()));
    }
    // A screen is looked at by a picture, so a lease that cannot be given one is not approved at all.
    if !mac.can_record() {
        return Err(Refusal::NoRecording);
    }
    let displays = mac.displays().map_err(Refusal::Platform)?;
    the_display(id, &displays)?;
    if config_token(&displays) != *generation {
        return Err(Refusal::Mismatch("generation"));
    }
    if let Err(state) = session.interlock.arm(mac.now_ms()) {
        return Err(not_armed(state));
    }
    // A lease is armed with no yes to showing the screen, whatever there was before: the yes comes after it, from the person, for this lease. What
    // the person was shown stays, since it is of the screen and not of a lease.
    session.consent().yes = None;
    session.left = None;
    let seconds = grant.seconds.min(LONGEST_LEASE);
    let (window, generation) = (display.clone(), generation.clone());
    mac.note(&format!("attended: a look at screen {id} approved (looking only)"));
    let ends_at = mac.now_ms() + seconds * 1000;
    let identity = Identity { window: id, pid: 0, started: 0 };
    session.armed =
        Some(Armed { grant, identity, window, generation, creation: 0, acts: false, ends_at, earlier: None, display: Some(id) });
    begin_held_back(session, mac);
    Ok(())
}

fn arm_in(session: &mut Session, mac: &mut impl Mac, grant: Grant) -> Result<(), Refusal> {
    for (what, word) in [("thread", &grant.thread), ("lease", &grant.lease)] {
        if word.is_empty() || word.len() > MOST_ID {
            return Err(Refusal::BadRequest(format!("the grant has no {what}")));
        }
    }
    if grant.seconds == 0 {
        return Err(Refusal::BadRequest("the grant has no time".into()));
    }
    let Target::Window { window, generation } = &grant.target else {
        return arm_display(session, mac, grant);
    };
    let identity = Identity::parse(window).ok_or_else(|| Refusal::BadRequest("the grant names no window".into()))?;
    if !mac.can_control() {
        return Err(Refusal::NoAccess);
    }
    let windows = mac.windows().map_err(Refusal::Platform)?;
    let found = windows
        .iter()
        .find(|one| one.id == identity.window && one.pid == identity.pid && one.visible())
        .ok_or(Refusal::NoWindow)?;
    if is_cursio_window(found, mac.own_pid()) {
        return Err(Refusal::OwnWindow);
    }
    if mac.started(found.pid) != Some(identity.started) {
        return Err(Refusal::NoWindow);
    }
    if has_a_twin(found, &windows) {
        return Err(Refusal::TwinWindow);
    }
    let creation = generation_number(generation).ok_or_else(|| Refusal::BadRequest("the grant names no generation".into()))?;
    if session.registry.current(identity) != Some(creation) {
        return Err(Refusal::Mismatch("generation"));
    }
    if let Err(state) = session.interlock.arm(mac.now_ms()) {
        return Err(not_armed(state));
    }
    session.consent().forget();
    // What was found of the mark of an earlier lease is of that lease, and is not told for this one.
    session.left = None;
    let seconds = grant.seconds.min(LONGEST_LEASE);
    // Acting is for a person who is watched for: if their keyboard and mouse cannot be listened to, nothing is ever worked on.
    if grant.acts
        && let Err(why) = mac.watch(&session.interlock, seconds)
    {
        session.interlock.stop();
        return Err(Refusal::NoWatch(why));
    }
    if !grant.acts {
        // To look only is to act on nothing, so nothing is listened to for it: not even what the lease before it kept going while this yes was made (`disarm_to_replace`).
        mac.unwatch();
    }
    let (window, generation, acts) = (window.clone(), generation.clone(), grant.acts);
    let earlier = session.ran.last(&grant.thread);
    mac.note(&format!(
        "attended: {} window {} of {} approved{}",
        if acts { "work on" } else { "a look at" },
        found.id,
        found.app,
        if acts { "" } else { " (looking only)" }
    ));
    let ends_at = mac.now_ms() + seconds * 1000;
    session.initial_tree = None;
    session.armed = Some(Armed { grant, identity, window, generation, creation, acts, ends_at, earlier, display: None });
    begin_held_back(session, mac);
    Ok(())
}

/// Why a lease was not armed: the person took the control back while the yes was being made, or another lease is armed.
fn not_armed(state: State) -> Refusal {
    if state == State::Revoked { Refusal::TakenBack } else { Refusal::Busy }
}

/// The person's log says so when a lease begins held back, for what they did while the yes for it was being made.
fn begin_held_back(session: &Session, mac: &mut impl Mac) {
    if matches!(session.state(), State::Paused(_)) {
        mac.note("attended: paused before it began");
    }
}

fn stop_in(session: &mut Session, mac: &mut impl Mac) -> Value {
    let had = session.armed.is_some();
    session.clear();
    mac.unwatch();
    if had {
        mac.note("attended: stopped");
    }
    done(None, json!({ "state": State::Idle.word() }))
}

/// What `stop_in` does for a lease that is let go of for the yes that takes its place, except that the listening goes on (`disarm_to_replace`).
fn replace_in(session: &mut Session, mac: &mut impl Mac) {
    let had = session.armed.is_some();
    session.clear();
    if had {
        mac.note("attended: stopped");
    }
}

fn pause_in(session: &mut Session, mac: &mut impl Mac) -> Value {
    let before = session.state();
    let state = session.interlock.pause(Why::Asked);
    session.pictures.forget_all();
    if before == State::Running {
        mac.note("attended: paused");
    }
    done(None, json!({ "state": state.word() }))
}

/// What a request has to be before anything is read or done for it: a lease that is armed, running, not over, and the context of the
/// request the same as what was approved.
fn gate(session: &mut Session, mac: &impl Mac, request: &Request, needs_acts: bool) -> Result<Armed, Refusal> {
    let (state, _) = session.interlock.read();
    if session.armed.is_none() {
        return Err(if state == State::Revoked { Refusal::Revoked } else { Refusal::NotArmed });
    }
    // A pause or a take-back may come from the thread that listens to the person's hands, which cannot reach the pictures: the first request
    // that finds it takes them away.
    if let State::Paused(why) = state {
        session.pictures.forget_all();
        return Err(Refusal::Paused(why));
    }
    if state == State::Revoked {
        session.pictures.forget_all();
        return Err(Refusal::Revoked);
    }
    if state != State::Running {
        return Err(Refusal::NotArmed);
    }
    if session.armed.as_ref().is_some_and(|armed| mac.now_ms() >= armed.ends_at) {
        session.clear();
        mac.unwatch();
        return Err(Refusal::Expired);
    }
    let armed = session.armed.as_ref().ok_or(Refusal::NotArmed)?;
    context_matches(armed, request)?;
    // What was approved is either a window or a screen, and a request is for the one it was approved for.
    let approved = if armed.display.is_some() { Scope::Display } else { Scope::Window };
    if request.scope != approved {
        return Err(Refusal::Scope);
    }
    if needs_acts && !armed.acts {
        return Err(Refusal::ViewOnly);
    }
    if armed.display.is_none() && !mac.can_control() {
        return Err(Refusal::NoAccess);
    }
    Ok(armed.clone())
}

/// The request names the same Thread, lease and window as the grant: not a belief in them, a comparison.
fn context_matches(armed: &Armed, request: &Request) -> Result<(), Refusal> {
    let same = |what: &'static str, asked: &Option<String>, approved: &str| match asked {
        Some(word) if word == approved => Ok(()),
        _ => Err(Refusal::Mismatch(what)),
    };
    same("thread", &request.thread, &armed.grant.thread)?;
    same("lease", &request.lease, &armed.grant.lease)?;
    same("window", &request.window, &armed.window)?;
    same("generation", &request.generation, &armed.generation)
}

/// The approved window as it is now, or why it is not the one that was approved: the number, the process behind it, when that process
/// began and the creation that the host was given must all be the same.
fn live_window(armed: &Armed, mac: &impl Mac, registry: &Registry) -> Result<Window, Refusal> {
    if armed.display.is_some() {
        return Err(Refusal::Scope);
    }
    let windows = mac.windows().map_err(Refusal::Platform)?;
    approved_window(armed, mac, registry, &windows)
}

fn approved_window(armed: &Armed, mac: &impl Mac, registry: &Registry, windows: &[Window]) -> Result<Window, Refusal> {
    let found = target::unique(windows, armed.identity.window, |one| one.id)
        .filter(|one| one.pid == armed.identity.pid && one.visible())
        .ok_or(Refusal::NoWindow)?
        .clone();
    if is_cursio_window(&found, mac.own_pid()) {
        return Err(Refusal::OwnWindow);
    }
    // The pid may be another process's by now, however well the window number and the pid agree.
    if mac.started(found.pid) != Some(armed.identity.started) {
        return Err(Refusal::NoWindow);
    }
    if registry.current(armed.identity) != Some(armed.creation) {
        return Err(Refusal::Mismatch("generation"));
    }
    if has_a_twin(&found, windows) {
        return Err(Refusal::TwinWindow);
    }
    Ok(found)
}

/// The screen with this number, as the screens are listed now: one that is there once, with a place, a size and a scale that mean something.
/// A number that two screens answer to, or a size that is not one, is no screen to name, and no other screen is taken in its place.
fn the_display(id: u32, displays: &[Display]) -> Result<Display, Refusal> {
    let mut found = displays.iter().filter(|one| one.id == id);
    let first = found.next().ok_or(Refusal::OffScreen)?;
    if found.next().is_some() || !first.is_sound() {
        return Err(Refusal::DisplayChanged);
    }
    Ok(first.clone())
}

/// The approved screen as it is now, or why it is not the one that was approved: it has to be there, sound, and the screens as a whole must
/// be set up as they were (a screen plugged in, taken out or moved is another setup).
fn live_display(armed: &Armed, mac: &impl Mac) -> Result<Display, Refusal> {
    let displays = mac.displays().map_err(Refusal::Platform)?;
    the_display_of(armed, &displays)
}

fn the_display_of(armed: &Armed, displays: &[Display]) -> Result<Display, Refusal> {
    let id = armed.display.ok_or(Refusal::Scope)?;
    let found = the_display(id, displays)?;
    if config_token(displays) != armed.generation {
        return Err(Refusal::DisplayChanged);
    }
    Ok(found)
}

// ---- looking ------------------------------------------------------------------------------------------------

const CLOSED_COMMAND: &str = "CursioClosedMenuCommand";

/// Closed commands have no window child path. Keep their native receivers
/// alongside this one look, never in the outline or in the persistent cache.
mod closed_menus {
    use super::{AxNode, MOST_ELEMENT_TEXT, MOST_TREE_ELEMENTS, Pressed, Refusal};
    use core_foundation::{array::{CFArray, CFArrayRef}, base::{CFType, CFTypeID, CFTypeRef, TCFType},
        boolean::CFBoolean, string::{CFString, CFStringRef}};
    use core_graphics::geometry::{CGPoint, CGSize};
    use std::time::{Duration, Instant};

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
        fn AXUIElementGetTypeID() -> CFTypeID;
        fn AXValueGetTypeID() -> CFTypeID;
        fn AXValueGetValue(value: CFTypeRef, kind: u32, dest: *mut std::ffi::c_void) -> bool;
        fn AXUIElementSetMessagingTimeout(element: CFTypeRef, seconds: f32) -> i32;
        fn AXUIElementCopyMultipleAttributeValues(element: CFTypeRef, names: CFArrayRef, options: u32, out: *mut CFArrayRef) -> i32;
        fn AXUIElementPerformAction(element: CFTypeRef, action: CFStringRef) -> i32;
    }

    pub(super) struct Command {
        pub node: AxNode,
        receiver: CFType,
    }

    impl Command {
        pub fn same(&self, other: &Self) -> bool {
            self.receiver == other.receiver && self.node.title == other.node.title
                && self.node.frame == other.node.frame && other.node.enabled == Some(true)
        }

        pub fn press(&self) -> Result<Pressed, Refusal> {
            let press = CFString::from_static_string("AXPress");
            // SAFETY: the retained receiver was type-checked during this walk.
            let error = unsafe { AXUIElementPerformAction(self.receiver.as_CFTypeRef(), press.as_concrete_TypeRef()) };
            if error == 0 { Ok(Pressed::Done) } else { Err(Refusal::Unconfirmed) }
        }
    }

    fn attrs(element: &CFType, keys: &[&'static str], until: Instant) -> Option<Vec<CFType>> {
        let names = CFArray::from_CFTypes(&keys.iter().copied().map(CFString::from_static_string).collect::<Vec<_>>());
        let mut out = std::ptr::null();
        let remaining = until.checked_duration_since(Instant::now())?.as_secs_f32();
        // SAFETY: only AX elements enter this function. Copy returns an owned
        // array. Each value is retained before that array leaves scope.
        unsafe {
            let ptr = element.as_CFTypeRef();
            if remaining <= 0.0 || element.type_of() != AXUIElementGetTypeID()
                || AXUIElementSetMessagingTimeout(ptr, remaining.min(0.05)) != 0
                || AXUIElementCopyMultipleAttributeValues(ptr, names.as_concrete_TypeRef(), 0, &mut out) != 0 || out.is_null()
            { return None }
            let values: CFArray = CFArray::wrap_under_create_rule(out);
            if values.len() as usize != keys.len() { return None }
            Some(values.iter().map(|value| CFType::wrap_under_get_rule(*value)).collect())
        }
    }

    fn children(value: &CFType) -> Vec<CFType> {
        let Some(array) = value.downcast::<CFArray>() else { return Vec::new() };
        if array.len() > 60 { return Vec::new() }
        // SAFETY: array owns these objects throughout the retain.
        array.iter().map(|item| unsafe { CFType::wrap_under_get_rule(*item) }).collect()
    }

    type Frame = (f64, f64, f64, f64);
    fn frame(position: &CFType, size: &CFType) -> Option<Frame> {
        let mut pt = CGPoint::new(0., 0.);
        let mut sz = CGSize::new(0., 0.);
        // SAFETY: AX checks the requested value kind before writing into the
        // corresponding CGPoint and CGSize storage.
        unsafe {
            if position.type_of() != AXValueGetTypeID() || size.type_of() != AXValueGetTypeID()
                || !AXValueGetValue(position.as_CFTypeRef(), 1, (&raw mut pt).cast())
                || !AXValueGetValue(size.as_CFTypeRef(), 2, (&raw mut sz).cast())
            { return None }
        }
        let rect = (pt.x, pt.y, sz.width, sz.height);
        super::places(rect).map(|_| rect)
    }

    struct Walk { end: Instant, commands: Vec<Command> }

    impl Walk {
        fn menu(&mut self, menu: &CFType, path: &str, rect: Frame, depth: usize) {
            if depth >= 5 { return }
            let Some(rows) = attrs(menu, &["AXChildren"], self.end) else { return };
            for receiver in children(&rows[0]) {
                if Instant::now() >= self.end || self.commands.len() >= MOST_TREE_ELEMENTS { return }
                let Some(row) = attrs(&receiver, &["AXRole", "AXTitle", "AXEnabled", "AXChildren"], self.end) else { continue };
                if row[0].downcast::<CFString>().is_none_or(|role| role.to_string() != "AXMenuItem") { continue }
                let Some(title) = row[1].downcast::<CFString>() else { continue };
                let title = title.to_string();
                if title.trim().is_empty() { continue }
                let name = format!("{path} › {}", title.trim());
                if name.len() > MOST_ELEMENT_TEXT || name.chars().any(char::is_control) { continue }
                let enabled = row[2].downcast::<CFBoolean>().is_some_and(bool::from);
                if let Some(submenu) = row[3].downcast::<CFArray>().filter(|a| !a.is_empty()) {
                    if enabled && submenu.len() == 1 && let Some(child) = children(&row[3]).first() {
                        self.menu(child, &name, rect, depth + 1);
                    }
                    continue;
                }
                let node = AxNode { role: "AXMenuItem".into(), subrole: Some(super::CLOSED_COMMAND.into()), title: name, frame: Some(rect),
                    enabled: Some(enabled), can_press: enabled, ..AxNode::default() };
                self.commands.push(Command { node, receiver });
            }
        }
    }

    pub(super) fn read(pid: i32) -> Vec<Command> {
        let mut walk = Walk { end: Instant::now() + Duration::from_millis(300), commands: Vec::new() };
        // SAFETY: Create returns an owned application reference or null.
        let app = unsafe {
            let ptr = AXUIElementCreateApplication(pid);
            if ptr.is_null() { return Vec::new() }
            CFType::wrap_under_create_rule(ptr)
        };
        let Some(bar) = attrs(&app, &["AXMenuBar"], walk.end) else { return Vec::new() };
        let Some(titles) = attrs(&bar[0], &["AXChildren"], walk.end) else { return Vec::new() };
        for title in children(&titles[0]).into_iter().skip(1) {
            let Some(row) = attrs(&title, &["AXTitle", "AXPosition", "AXSize", "AXChildren"], walk.end) else { continue };
            if let (Some(name), Some(rect), Some(menu)) = (row[0].downcast::<CFString>(), frame(&row[1], &row[2]), children(&row[3]).first()) {
                walk.menu(menu, &name.to_string(), rect, 0);
            }
        }
        if Instant::now() >= walk.end { Vec::new() } else { walk.commands }
    }
}

/// The elements of the window as they stand, with the word that says which look they are (`frame`).
struct Look {
    outline: String,
    snapshot: TreeSnapshot,
    roots: Vec<AxNode>,
    frame: String,
    /// The screens when it was taken: what the screens are at the moment of an action is compared with them.
    displays: Vec<Display>,
}

fn look(armed: &Armed, mac: &impl Mac, window: &Window, epoch: u64) -> Result<Look, Refusal> {
    Ok(with_commands(armed, mac, window, epoch)?.0)
}

fn with_commands(armed: &Armed, mac: &impl Mac, window: &Window, epoch: u64)
    -> Result<(Look, Vec<closed_menus::Command>), Refusal>
{
    let result = mac.tree(window, MOST_TREE_DEPTH);
    if !mac.can_control() {
        return Err(Refusal::NoAccess);
    }
    let mut roots = result.map_err(Refusal::Platform)?;
    if !is_of_window(&roots, window) {
        return Err(Refusal::WrongTree);
    }
    let displays = window_displays(mac)?;
    // Only host-appended roots can carry the menu-bar marker.
    for root in &mut roots {
        if root.subrole.as_deref() == Some(CLOSED_COMMAND) { root.subrole = None; }
    }
    let menus = mac.menus(window);
    roots.extend(menus.iter().map(|command| command.node.clone()));
    let (outline, snapshot) = build_outline(window, &roots, MOST_TREE_DEPTH);
    let frame = frame_token(armed, epoch, window, &roots, &snapshot, &displays);
    Ok((Look { outline, snapshot, roots, frame, displays }, menus))
}

/// Whether the cursor is in a password field of the window.
fn in_a_password(roots: &[AxNode]) -> bool {
    roots.iter().any(|node| (node.focused && node.is_secure()) || in_a_password(&node.children))
}

fn node_at<'a>(roots: &'a [AxNode], path: &[usize]) -> Option<&'a AxNode> {
    let (&first, rest) = path.split_first()?;
    let mut node = roots.get(first)?;
    for &index in rest {
        node = node.children.get(index)?;
    }
    Some(node)
}

/// The screens as a line each, for the word of a look: where each is, how big, and at what scale.
fn display_lines(displays: &[Display]) -> String {
    let mut text = String::new();
    for display in displays {
        text.push_str(&format!("d|{}|{}|{}|{}|{}|{}\n", display.id, display.x, display.y, display.width, display.height, display.scale));
    }
    text
}

/// A word for a look at the window that a change of anything an agent could act on makes another word: the lease and its epoch, and for
/// each element what it is, what it is called, whether it is on and can be pressed, and where it is in the window. Ordinary edits count, caret movement does not. The screens count: a look from
/// before one was plugged in, taken out or set to another scale is not of the screen there is now.
fn frame_token(
    armed: &Armed,
    epoch: u64,
    window: &Window,
    roots: &[AxNode],
    snapshot: &TreeSnapshot,
    displays: &[Display],
) -> String {
    let context = (&armed.grant.thread, &armed.grant.lease, &armed.window, &armed.generation, epoch);
    // Translation preserves relative references. A resize or document
    // switch may leave every button in place while changing its effect.
    let surface = (&window.title, window.width, window.height, window.layer);
    let mut text = format!("{context:?}\n{surface:?}\n{}", display_lines(displays));
    for entry in &snapshot.refs {
        let node = node_at(roots, &entry.path);
        let name = node.map(target::name);
        // Caret motion is harmless. A replacement, including a change past
        // the clipped outline, must invalidate a previously reviewed edit.
        let edit = node.filter(|node| field::ordinary(node) && field::eligible(roots, &entry.path))
            .and_then(|node| node.value.as_deref()).map(|value| crate::sha256::hex(value.as_bytes()));
        let focused = node.is_some_and(|node| !node.is_secure() && node.focused);
        let value = node.and_then(target::control_value);
        let on = node.and_then(|node| node.enabled);
        let subrole = node.and_then(|node| node.subrole.as_deref());
        let place = entry.frame.map(|(x, y, width, height)| {
            format!("{}:{}:{}:{}", (x - window.x).round(), (y - window.y).round(), width.round(), height.round())
        });
        text.push_str(&format!(
            "{}|{:?}|{:?}|{:?}|{on:?}|{}|{place:?}|{subrole:?}|{name:?}|{value:?}|{edit:?}|{focused}\n",
            entry.index, entry.path, entry.role, entry.label, entry.can_press
        ));
    }
    let digest = crate::sha256::hex(text.as_bytes());
    format!("f1.{}", &digest[..24])
}

/// The element a selector names, in the look that was just taken.
fn find<'a>(look: &'a Look, selector: &Selector) -> Result<(&'a TreeRef, &'a AxNode), Refusal> {
    let entry = match selector {
        Selector::Ref(number) => number
            .checked_sub(1)
            .and_then(|index| look.snapshot.refs.get(index))
            .ok_or(Refusal::NoElement)?,
        Selector::Find { role, label, nth } => {
            let mut matches = look.snapshot.refs.iter().filter(|entry| entry.role == *role && entry.label == *label);
            match nth {
                Some(index) => matches.nth(*index).ok_or(Refusal::NoElement)?,
                None => {
                    let first = matches.next().ok_or(Refusal::NoElement)?;
                    if matches.next().is_some() {
                        return Err(Refusal::Ambiguous);
                    }
                    first
                }
            }
        }
    };
    let node = node_at(&look.roots, &entry.path).ok_or(Refusal::NoElement)?;
    Ok((entry, node))
}

fn element_evidence(entry: &TreeRef, node: &AxNode, window: &Window) -> Value {
    let place = entry.frame.map(|(x, y, width, height)| {
        json!([(x - window.x).round(), (y - window.y).round(), width.round(), height.round()])
    });
    json!({
        "ref": entry.index,
        "role": entry.role,
        "label": entry.label,
        "enabled": node.enabled,
        "can_press": node.can_press,
        // Whether the element is a field that holds a secret, read from the system's own role and subrole of it: what the host's policy relies on.
        "secure": node.is_secure(),
        "at": place,
    })
}

/// A browser can expose its toolbar while the web area is still empty.
/// Never wake a protected tree or one truncated by our own traversal limit.
fn sparse_web_tree(roots: &[AxNode]) -> bool {
    #[derive(Default)]
    struct Content { page: bool, native: bool }
    fn sparse(nodes: &[AxNode], in_page: bool, chrome: bool, seen: &mut Content) -> bool {
        nodes.iter().all(|node| {
            if node.is_secure() || node.omitted_children != 0 { return false }
            let role = node.role.as_str();
            let page = in_page || role == "AXWebArea";
            seen.page |= page;
            let chrome = chrome || matches!(role, "AXToolbar" | "AXTabGroup")
                || matches!(node.subrole.as_deref(), Some("AXCloseButton" | "AXZoomButton" | "AXMinimizeButton"));
            if node.can_press || !matches!(role, "AXWindow" | "AXGroup" | "AXWebArea" | "AXScrollArea" | "AXSplitGroup" | "AXUnknown") {
                if page { return false }
                seen.native |= !chrome;
            }
            sparse(&node.children, page, chrome, seen)
        })
    }
    let mut seen = Content::default();
    sparse(roots, false, false, &mut seen) && (seen.page || !seen.native)
}

/// Only pay the extra layout wait for browser executables and Electron
/// bundles. The writer independently checks the running executable again.
fn web_candidate(executable: &str, electron: bool) -> bool {
    electron || ["Google Chrome", "Chromium", "Microsoft Edge", "Brave Browser", "Arc", "Vivaldi", "Opera"]
        .iter().any(|name| executable == *name || executable.strip_prefix(*name)
            .is_some_and(|suffix| matches!(suffix, " Beta" | " Dev" | " Canary" | " Nightly")))
}

fn web_process(pid: i32) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let mut buffer = [0u8; 4096];
    // SAFETY: proc_pidpath is bounded by the supplied buffer.
    let length = unsafe { libc::proc_pidpath(pid, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
    if length <= 0 { return false }
    let path = Path::new(std::ffi::OsStr::from_bytes(&buffer[..length as usize]));
    let Some(contents) = path.parent().and_then(Path::parent) else { return false };
    let Some(executable) = path.file_name().and_then(|n| n.to_str()) else { return false };
    web_candidate(executable, contents.join("Frameworks/Electron Framework.framework").is_dir())
}

#[test]
fn web_wake_requires_a_browser_executable_or_electron_framework() {
    assert!(web_candidate("Google Chrome Canary", false));
    assert!(web_candidate("Chromium", false));
    assert!(web_candidate("Code", true));
    assert!(!web_candidate("Google Chrome Helper", false));
    assert!(!web_candidate("Code", false));
    assert!(!web_candidate("IntelliJ IDEA", false));
}

/// A switch to a different app must not make the first launch eligible again.
/// Keep only the most recent start per PID, including unsuccessful attempts.
#[derive(Default)]
struct WebWakes(HashMap<i32, u64>);

impl WebWakes {
    fn claim(&mut self, id: Identity) -> bool {
        if self.0.get(&id.pid).is_some_and(|&last| last >= id.started) { return false }
        self.0.insert(id.pid, id.started);
        true
    }
}

#[test]
fn web_wake_is_once_per_launch_even_across_windows_and_switches() {
    let mut wakes = WebWakes::default();
    let first = Identity { window: 10, pid: 3, started: 100 };
    assert!(wakes.claim(first));
    assert!(wakes.claim(Identity { pid: 4, ..first }));
    assert!(!wakes.claim(Identity { window: 11, ..first }));
    assert!(wakes.claim(Identity { started: 200, ..first }));
    assert!(!wakes.claim(first));
}

#[test]
fn chromium_toolbar_and_empty_electron_shell_do_not_count_as_page_content() {
    let node = |role: &str| AxNode { role: role.into(), ..AxNode::default() };
    let mut roots = [node("AXToolbar"), node("AXGroup")];
    roots[0].children.push(node("AXButton"));
    assert!(sparse_web_tree(&roots));
    roots[1].children.push(node("AXWebArea"));
    assert!(sparse_web_tree(&roots));
    roots[1].children[0].children.push(node("AXStaticText"));
    assert!(!sparse_web_tree(&roots));
    roots[0].children.push(node("AXSecureTextField"));
    roots[1].children.clear();
    assert!(!sparse_web_tree(&roots));
}

fn preview(session: &mut Session, mac: &mut impl Mac, request: &Request) -> Result<Value, Refusal> {
    let interlock = session.interlock.clone();
    let armed = gate(session, mac, request, false)?;
    let (_, epoch) = interlock.read();
    if armed.display.is_some() {
        return preview_display(session, mac, request, &armed, epoch);
    }
    let window = live_window(&armed, mac, &session.registry)?;
    let mut seen = look(&armed, mac, &window, epoch)?;
    still_the_window(&armed, mac, &session.registry, &window)?;
    // Settle only a new, unbound observation. A selector, a picture and
    // every press must still refer to the exact frame the caller saw.
    if request.frame.is_none() && request.selector.is_none() && request.image.is_none() {
        // A press may replace all content below an already populated window.
        // Closed bar commands are stable background controls. Only actual
        // window descendants can indicate that a popup is still laying out.
        let window_roots = seen.roots.iter().position(|n| n.subrole.as_deref() == Some(CLOSED_COMMAND)).unwrap_or(seen.roots.len());
        let roots = &seen.roots[..window_roots];
        let wake = sparse_web_tree(roots) && mac.wake_web(armed.identity, &|| {
            still_the_window(&armed, mac, &session.registry, &window).is_ok()
                && mac.can_control() && mac.secure_input() == Some(false)
                && interlock.unchanged_since(epoch) && mac.now_ms() < armed.ends_at
        });
        let confirmation = if wake { Some(true) } else { settle::confirmation(session.initial_tree, epoch, roots) };
        if let Some(mut delayed) = confirmation {
            seen = settle::stable(seen, || {
                mac.settle_window_controls(delayed, &interlock, epoch);
                if !interlock.unchanged_since(epoch) {
                    return Err(Refusal::Interrupted);
                }
                let current = gate(session, mac, request, false)?;
                still_the_window(&current, mac, &session.registry, &window)?;
                let next = look(&current, mac, &window, epoch)?;
                still_the_window(&current, mac, &session.registry, &window)?;
                delayed = settle::pending(&next.roots);
                Ok(next)
            }, Refusal::Stale)?;
            gate(session, mac, request, false)?;
        }
        session.initial_tree = Some(epoch);
    }
    if request.frame.as_deref().is_some_and(|expected| expected != seen.frame) {
        return Err(Refusal::Stale);
    }
    let mut evidence = json!({
        "state": State::Running.word(),
        "window": armed.window,
        "generation": armed.generation,
        "frame": seen.frame,
        "app": one_line(&window.app, MOST_ELEMENT_TEXT),
        "title": one_line(&window.title, MOST_ELEMENT_TEXT),
        "elements": seen.snapshot.refs.len(),
        // Keep subrole information out of the printable outline but preserve
        // its verdict by handle. Stable handles need not be consecutive.
        "protected_refs": seen.snapshot.refs.iter().map(|entry|
            (entry.index.to_string(), json!(node_at(&seen.roots, &entry.path).map(AxNode::is_secure)))
        ).collect::<serde_json::Map<String, Value>>(),
    });
    if let (Some(selector), Some(object)) = (&request.selector, evidence.as_object_mut()) {
        let (entry, node) = find(&seen, selector)?;
        if let Some((x, y, w, h)) = entry.frame && !node.is_secure() {
            controls::target(&armed.window, ControlRect::new(x, y, w, h));
        }
        object.insert("element".into(), element_evidence(entry, node, &window));
    }
    // The tree comes first, and a picture of the window is made only when one was asked for, of the look that the agent holds the tree of: the window as it is
    // now must be that look, and show no password field, and macOS must have let this record. Any of those not so is a refusal, and nothing is captured: a look
    // that was asked to give a picture is not a yes without one. The window must be the same one when the picture is made, and after it. One that names a size and a
    // weight is given as bytes (`window_bytes`), which says that nothing protected was in it (`masked`) when, and only when, that is so; the earlier way is a file.
    if let Some(fit) = request.image {
        if request.bounded {
            evidence["image"] = window_bytes(session, mac, &armed, &window, &seen, epoch, fit)?;
            evidence["masked"] = json!(true);
        } else {
            if shows_a_password(&seen.roots) {
                return Err(Refusal::SecretInView);
            }
            evidence["image"] = picture_of_window(session, mac, &armed, &window, &seen, epoch)?;
        }
    }
    if !interlock.unchanged_since(epoch) {
        session.pictures.forget_all();
        return Err(Refusal::Interrupted);
    }
    if request.image.is_some() && !mac.can_record() {
        session.pictures.forget_all();
        return Err(Refusal::NoRecording);
    }
    if !mac.can_control() {
        session.pictures.forget_all();
        return Err(Refusal::NoAccess);
    }
    // A slow AX read or picture can outlast the grant.
    gate(session, mac, request, false)?;
    if request.selector.is_none()
        && let Some((x, y)) = controls::point(&armed.window, ControlRect::new(window.x, window.y, window.width, window.height))
    {
        evidence["point_hint"] = json!([x, y]);
        // The relay projects only numbered outline rows. A hint has no
        // native receiver, and its reserved number never replaces a control.
        if seen.snapshot.refs.iter().all(|entry| entry.index < MOST_TREE_ELEMENTS) {
            seen.outline.push_str(&format!("\n[{MOST_TREE_ELEMENTS}] PointHint \"({x:.0}, {y:.0})\" disabled\n"));
            evidence["protected_refs"][MOST_TREE_ELEMENTS.to_string()] = json!(false);
        }
    }
    Ok(done(Some(seen.outline), evidence))
}

/// A look at a whole screen: which screen it is, and, when a picture is asked for, a picture of it. A screen has no tree and nothing to act on.
/// It is served only with the person's yes to showing this screen to this agent, in this Thread, under this lease: without it nothing of the
/// screen is read, not even which screens there are. The look gives the word for itself (`frame`), and a picture is a second ask for that word.
fn preview_display(session: &mut Session, mac: &mut impl Mac, request: &Request, armed: &Armed, epoch: u64) -> Result<Value, Refusal> {
    if request.selector.is_some() {
        return Err(Refusal::BadRequest("a screen has no elements to name".into()));
    }
    let yes = agreed(session, armed, request.recipient.as_deref())?;
    let displays = mac.displays().map_err(Refusal::Platform)?;
    let screen = the_display_of(armed, &displays).inspect_err(|_| session.consent().forget())?;
    let frame = display_frame(armed, epoch, &displays);
    let mut evidence = json!({
        "state": State::Running.word(),
        "window": armed.window,
        "generation": armed.generation,
        "frame": frame,
        "app": format!("Screen {}", screen.id),
        "title": format!("{} x {} points, scale {}", screen.width.round(), screen.height.round(), screen.scale),
        "display": { "at": [screen.x.round(), screen.y.round(), screen.width.round(), screen.height.round()], "scale": screen.scale },
    });
    if let Some(fit) = request.image {
        // A picture is of the look that the agent holds: the screens as they are now must be that look, as must the lease.
        if request.frame.as_deref() != Some(frame.as_str()) {
            return Err(Refusal::Stale);
        }
        evidence["image"] = screen_picture(session, mac, armed, fit, epoch)?;
        // What this says is that nothing was captured while a password could have been typed, and that the person said yes to this picture's
        // going to this agent: a screen cannot be masked in part, so the warning the person was given first is what covers the rest.
        evidence["masked"] = json!(true);
        evidence["agreed"] = json!(true);
    }
    if !session.interlock.unchanged_since(epoch) {
        return Err(Refusal::Interrupted);
    }
    // The last look, right before it is given: the person's yes is still the one that this was asked under.
    if session.consent().yes.as_ref() != Some(&yes) {
        return Err(Refusal::NoScreenYes);
    }
    Ok(done(None, evidence))
}

/// The person's yes for the lease that is armed and for the agent that is asking. A yes that is for anything else is dropped, so that it cannot come back; a request
/// that does not say which agent asks is refused and leaves the yes as it was, since that is for the host to mend and not a sign that the agent is another one.
fn agreed(session: &Session, armed: &Armed, asked_by: Option<&str>) -> Result<Yes, Refusal> {
    let mut consent = session.consent();
    let Some(yes) = consent.yes.clone() else { return Err(Refusal::NoScreenYes) };
    if !yes.is_for(armed) {
        consent.forget();
        return Err(Refusal::NoScreenYes);
    }
    match asked_by {
        Some(recipient) if recipient == yes.recipient => Ok(yes),
        Some(_) => {
            consent.forget();
            Err(Refusal::Mismatch("recipient"))
        }
        None => Err(Refusal::Mismatch("recipient")),
    }
}

/// A word for a look at a screen: the lease and its epoch, and the setup of all the screens. A picture is of this look and no other, so a
/// pause, a stop, a take-over or a change of the screens makes the word that an agent holds old.
fn display_frame(armed: &Armed, epoch: u64, displays: &[Display]) -> String {
    let text = format!("{}|{}|{}|{epoch}\n{}", armed.window, armed.generation, armed.grant.lease, display_lines(displays));
    format!("f1.{}", &crate::sha256::hex(text.as_bytes())[..24])
}

/// The approved screen as it is now. One that is gone, or set up otherwise, ends the person's yes: it was to the screen as it was.
fn screen_now(session: &Session, armed: &Armed, mac: &impl Mac) -> Result<Display, Refusal> {
    let displays = mac.displays().map_err(Refusal::Platform)?;
    the_display_of(armed, &displays).inspect_err(|_| session.consent().forget())
}

/// Whether a password may be being typed. Secure keyboard input is how macOS shows it from outside, whichever program has it, and a picture
/// cannot be made in part: with it on, or when it cannot be told, no picture of a screen or of a window as bytes is made.
fn not_typing(mac: &impl Mac) -> Result<(), Refusal> {
    match mac.secure_input() {
        Some(false) => Ok(()),
        Some(true) => Err(Refusal::Typing),
        None => Err(Refusal::Platform("whether a password is being typed cannot be told, so no picture is made".into())),
    }
}

/// The size of a picture that was made, if it is a PNG that keeps to what it was asked to be.
fn checked_picture(png: &[u8], fit: Fit) -> Result<(u32, u32), Refusal> {
    let Some((width, height)) = super::png_size(png) else {
        return Err(Refusal::Platform("the picture is not a PNG".into()));
    };
    if width == 0 || height == 0 || width.max(height) > fit.side || png.len() as u64 > fit.bytes {
        return Err(Refusal::Platform("the picture is larger than it was asked to be".into()));
    }
    Ok((width, height))
}

/// What a picture that could not be made is: an interruption when what asked for it does not stand any more (`wanted` says no, and the program that made it was ended for that), and the
/// system's own words otherwise.
fn not_pictured(why: String, wanted: &dyn Fn() -> bool) -> Refusal {
    if wanted() { Refusal::Platform(why) } else { Refusal::Interrupted }
}

/// A picture of the approved screen, for the agent: its bytes, bounded, and nothing that names a file. It is made after the lease, the person's
/// yes (which the caller holds), the screens and the keyboard were looked at, and the time, the screens and the keyboard are looked at once more
/// before it is given: whatever changed while it was being made refuses it, and what was made is dropped. The caller looks at the lease and at the
/// yes a last time, right before the reply goes. The lease is asked while the picture is being made, too: one that is stopped, held back or taken back
/// since the look of `epoch` ends the program that makes it, and nothing is waited for.
fn screen_picture(session: &Session, mac: &mut impl Mac, armed: &Armed, fit: Fit, epoch: u64) -> Result<Value, Refusal> {
    if !mac.can_record() {
        return Err(Refusal::NoRecording);
    }
    not_typing(mac)?;
    let screen = screen_now(session, armed, mac)?;
    let wanted = || session.interlock.unchanged_since(epoch);
    let captured = mac.display_png(&screen, fit.side, fit.bytes, &wanted);
    if !mac.can_record() {
        return Err(Refusal::NoRecording);
    }
    let png = captured.map_err(|why| not_pictured(why, &wanted))?;
    let (width, height) = checked_picture(&png, fit)?;
    if mac.now_ms() >= armed.ends_at {
        return Err(Refusal::Expired);
    }
    screen_now(session, armed, mac)?;
    not_typing(mac)?;
    window_permissions(mac)?;
    Ok(json!({ "mime": "image/png", "width": width, "height": height, "data": crate::mcp::base64(&png) }))
}

/// What the person is shown of a screen. Made after the warning, of a screen that is there once and is sound, with nothing typed
/// as a password while it was made and the screens as they were when it was done; none of it is kept but a word for it, the screen and the time.
fn peek_in(session: &mut Session, mac: &mut impl Mac, id: u32, warned: bool) -> Result<Peek, Refusal> {
    if !warned {
        return Err(Refusal::NoWarning);
    }
    if !mac.can_record() {
        return Err(Refusal::NoRecording);
    }
    let displays = mac.displays().map_err(Refusal::Platform)?;
    let screen = the_display(id, &displays)?;
    let generation = config_token(&displays);
    not_typing(mac)?;
    let fit = Fit::DEFAULT;
    // The picture is for the person alone and is made before any lease for the screen is armed, so what ends it is a change of the lease that stands (a pause, a stop, a take-back, another arm).
    let (interlock, before) = (session.interlock.clone(), session.interlock.read());
    let wanted = move || interlock.read() == before;
    let captured = mac.display_png(&screen, fit.side, fit.bytes, &wanted);
    if !mac.can_record() {
        return Err(Refusal::NoRecording);
    }
    let png = captured.map_err(|why| not_pictured(why, &wanted))?;
    let (width, height) = checked_picture(&png, fit)?;
    if config_token(&mac.displays().map_err(Refusal::Platform)?) != generation {
        return Err(Refusal::DisplayChanged);
    }
    not_typing(mac)?;
    let display = display_token(id);
    let mut consent = session.consent();
    consent.peeks += 1;
    let word = format!("{display}|{generation}|{}|{}", crate::sha256::hex(&png), consent.peeks);
    let id = format!("p1.{}", &crate::sha256::hex(word.as_bytes())[..16]);
    consent.peek = Some(Peeked { id: id.clone(), display: display.clone(), generation: generation.clone(), at_ms: mac.now_ms() });
    Ok(Peek { id, display, generation, width, height, png })
}

/// The person's yes. It is for the lease that is armed, for a screen, and for the picture that was shown of that screen as it is set up now
/// and not long ago: anything else is no yes. It is kept for this lease and this Thread and this agent alone, and one picture is one yes.
fn confirm_in(session: &mut Session, mac: &impl Mac, yes: ScreenYes) -> Result<(), Refusal> {
    let (peek, thread, lease, recipient) = (
        plain_word(&yes.peek, "peek")?,
        plain_word(&yes.thread, "thread")?,
        plain_word(&yes.lease, "lease")?,
        plain_word(&yes.recipient, "recipient")?,
    );
    let armed = session.armed.clone().ok_or(Refusal::NotArmed)?;
    if armed.display.is_none() {
        return Err(Refusal::Scope);
    }
    match session.interlock.read().0 {
        State::Running => {}
        State::Paused(why) => return Err(Refusal::Paused(why)),
        State::Revoked => return Err(Refusal::Revoked),
        State::Idle => return Err(Refusal::NotArmed),
    }
    if mac.now_ms() >= armed.ends_at {
        return Err(Refusal::Expired);
    }
    if thread != armed.grant.thread {
        return Err(Refusal::Mismatch("thread"));
    }
    if lease != armed.grant.lease {
        return Err(Refusal::Mismatch("lease"));
    }
    live_display(&armed, mac)?;
    let mut consent = session.consent();
    let fresh = consent.peek.as_ref().is_some_and(|peeked| {
        peeked.id == peek
            && peeked.display == armed.window
            && peeked.generation == armed.generation
            && mac.now_ms().saturating_sub(peeked.at_ms) <= PEEK_VALID_MS
    });
    if !fresh {
        return Err(Refusal::NoPeek);
    }
    consent.peek = None;
    consent.yes = Some(Yes { thread, lease, display: armed.window.clone(), generation: armed.generation.clone(), recipient });
    Ok(())
}

/// Whether any element of the window is a field that holds a password: a picture of the window shows it, and nothing here can hide one place of a picture.
fn shows_a_password(roots: &[AxNode]) -> bool {
    roots.iter().any(|node| node.is_secure() || shows_a_password(&node.children))
}

// ---- pictures ---------------------------------------------------------------------------------------------

/// No picture is wider than this many pixels: a person's screen at about a pixel to a point, and no more than an agent can use.
const WIDEST_PICTURE: u32 = 1280;

/// Recheck both grants after the capture tool returns, including on failure.
fn window_permissions(mac: &impl Mac) -> Result<(), Refusal> {
    if !mac.can_control() {
        return Err(Refusal::NoAccess);
    }
    if !mac.can_record() {
        return Err(Refusal::NoRecording);
    }
    Ok(())
}

/// A picture of the approved window, given only while the window is the one that was looked at. The system pictures a window by its number
/// and gives whatever has that number at that moment, so the window is found again just before the picture is made and again just after it:
/// the same process behind the number, the creation the host was given, and the place and size that the look had. A window that was closed,
/// that came to be another process's, or that was moved or resized while its elements were read or its picture was made is not the window
/// that was looked at: what was made of it is taken away at once, and nothing of it is kept or given. The lease is asked while the picture is being made (`epoch` is the one of the look): a lease
/// that is stopped, held back or taken back ends the program that makes it, and nothing is waited for.
fn picture_of_window(session: &mut Session, mac: &mut impl Mac, armed: &Armed, window: &Window, seen: &Look, epoch: u64) -> Result<Value, Refusal> {
    not_typing(mac)?;
    still_the_window(armed, mac, &session.registry, window)?;
    let made = match make_picture(session, mac, window, epoch) {
        Ok(made) => made,
        // A picture that the system could not make of a window that has gone is a refusal in the word for the window, and not the system's.
        Err(Refusal::Platform(why)) => {
            still_the_window(armed, mac, &session.registry, window)?;
            return Err(Refusal::Platform(why));
        }
        Err(other) => return Err(other),
    };
    if let Err(why) = (|| {
        still_the_window(armed, mac, &session.registry, window)?;
        not_typing(mac)?;
        let again = look(armed, mac, window, epoch)?;
        if shows_a_password(&again.roots) {
            return Err(Refusal::SecretInView);
        }
        if again.frame != seen.frame {
            return Err(Refusal::Stale);
        }
        window_permissions(mac)?;
        still_the_window(armed, mac, &session.registry, window)?;
        if !session.interlock.unchanged_since(epoch) {
            return Err(Refusal::Interrupted);
        }
        if mac.now_ms() >= armed.ends_at {
            return Err(Refusal::Expired);
        }
        Ok(())
    })() {
        let _ = std::fs::remove_file(&made.path);
        return Err(why);
    }
    Ok(keep_picture(session, made))
}

/// The approved window as it is now (`live_window`), and the one that was looked at: in the same place and of the same size.
fn still_the_window(armed: &Armed, mac: &impl Mac, registry: &Registry, looked_at: &Window) -> Result<(), Refusal> {
    let now = live_window(armed, mac, registry)?;
    if same_place(&now, looked_at, 0.5) { Ok(()) } else { Err(Refusal::Stale) }
}

/// A picture that is made and not yet kept: nothing is given of it until the one who asked for it has judged it.
struct Made {
    path: PathBuf,
    width: u32,
    height: u32,
}

/// A picture of the window, made into the folder of the person alone and not yet kept. It is made only when macOS has let this record the
/// screen. (A screen is never given as a file: `screen_picture`.)
fn make_picture(session: &mut Session, mac: &mut impl Mac, window: &Window, epoch: u64) -> Result<Made, Refusal> {
    if !mac.can_record() {
        return Err(Refusal::NoRecording);
    }
    // The folder is looked at again for every picture: the system may have tidied it away since, and a name that is free again is one that
    // someone else can take first. One that is not the person's alone is refused, as it is the first time.
    let dir = mac.picture_dir().map_err(Refusal::Platform)?;
    session.pictures.made += 1;
    let out = dir.join(format!("window-{}-{}.png", window.id, session.pictures.made));
    let widest = (window.width.round() as u32).clamp(1, WIDEST_PICTURE);
    let interlock = session.interlock.clone();
    let wanted = move || interlock.unchanged_since(epoch);
    let captured = mac.window_picture(window, &out, widest, &wanted);
    if let Err(reason) = window_permissions(mac).and_then(|()| captured.map_err(|why| not_pictured(why, &wanted))) {
        let _ = std::fs::remove_file(&out);
        return Err(reason);
    }
    let Some((width, height)) = png_header(&out) else {
        let _ = std::fs::remove_file(&out);
        return Err(Refusal::Platform("the picture is not a PNG".into()));
    };
    Ok(Made { path: out, width, height })
}

/// The lease keeps a picture that was judged to be of what was asked for, and the oldest go when there are more than a few.
fn keep_picture(session: &mut Session, made: Made) -> Value {
    session.pictures.kept.push(made.path.clone());
    while session.pictures.kept.len() > Pictures::MOST {
        let oldest = session.pictures.kept.remove(0);
        let _ = std::fs::remove_file(oldest);
    }
    json!({ "available": true, "path": made.path.to_string_lossy(), "width": made.width, "height": made.height })
}

/// The size of a PNG in pixels, from the first bytes of its file.
fn png_header(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut head = [0u8; 24];
    std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    super::png_size(&head)
}

// ---- a window as bytes -----------------------------------------------------------------------------------

/// A picture of the approved window as bytes, for the agent, to the size and the weight that it named: a PNG and its size, and nothing that names a file; none of it is kept. It is
/// made for the look that the agent holds (`seen`) and only when nothing protected can be in it (`nothing_protected`). The window, the keyboard and the elements are looked at once
/// more after it is made, as they were before it, so that whatever came into the window or took it over while the system was making the picture refuses it and what was made is dropped.
fn window_bytes(session: &Session, mac: &mut impl Mac, armed: &Armed, window: &Window, seen: &Look, epoch: u64, fit: Fit) -> Result<Value, Refusal> {
    if !mac.can_record() {
        return Err(Refusal::NoRecording);
    }
    nothing_protected(&seen.roots)?;
    not_typing(mac)?;
    still_the_window(armed, mac, &session.registry, window)?;
    // The lease is asked while the picture is being made: one that is stopped, held back or taken back ends the program that makes it (and what it had written is taken away) at once.
    let wanted = || session.interlock.unchanged_since(epoch);
    let captured = mac.window_png(window, fit.side, fit.bytes, &wanted);
    if !wanted() {
        return Err(Refusal::Interrupted);
    }
    window_permissions(mac)?;
    let png = match captured {
        Ok(png) => png,
        // A picture that the system could not make of a window that has gone is a refusal in the word for the window, and not the system's.
        Err(why) => {
            if !wanted() {
                return Err(Refusal::Interrupted);
            }
            still_the_window(armed, mac, &session.registry, window)?;
            return Err(Refusal::Platform(why));
        }
    };
    let (width, height) = checked_picture(&png, fit)?;
    if mac.now_ms() >= armed.ends_at {
        return Err(Refusal::Expired);
    }
    still_the_window(armed, mac, &session.registry, window)?;
    not_typing(mac)?;
    let again = look(armed, mac, window, epoch)?;
    nothing_protected(&again.roots)?;
    if again.frame != seen.frame {
        return Err(Refusal::Stale);
    }
    let data = crate::mcp::base64(&png);
    window_permissions(mac)?;
    still_the_window(armed, mac, &session.registry, window)?;
    if mac.now_ms() >= armed.ends_at {
        return Err(Refusal::Expired);
    }
    if !wanted() {
        return Err(Refusal::Interrupted);
    }
    Ok(json!({ "mime": "image/png", "width": width, "height": height, "data": data }))
}

/// Whether nothing protected can be in a picture of the window, which is all that `masked` says of one. A password field anywhere in the window refuses it, and so does a tree that was not
/// read to the end: what was left unread could hold one, and nothing here can hide one place of a picture.
fn nothing_protected(roots: &[AxNode]) -> Result<(), Refusal> {
    if shows_a_password(roots) {
        return Err(Refusal::SecretInView);
    }
    if !read_to_the_end(roots) {
        return Err(Refusal::Platform("the window has more elements than can be read, so it cannot be told whether anything protected is in it: no picture is made".into()));
    }
    Ok(())
}

/// Whether the walk of the tree stopped nowhere (`omitted_children` is what it left unread, at its depth and at its count).
fn read_to_the_end(roots: &[AxNode]) -> bool {
    roots.iter().all(|node| node.omitted_children == 0 && read_to_the_end(&node.children))
}

// ---- the screen just before an action ----------------------------------------------------------------------

/// A screen that is on, in points (the unit of the windows and of the elements), and how many pixels make a point on it.
#[derive(Clone, Debug, PartialEq)]
struct Display {
    id: u32,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    scale: f64,
}

impl Display {
    fn holds(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    /// 1 for a plain screen, 2 for a Retina one and what lies between for a scaled mode. 0 is how the system says it does not know.
    fn scale_is_known(&self) -> bool {
        (1.0..=4.0).contains(&self.scale)
    }

    /// A place, a size and a scale that mean something: every number finite, at least a point wide and high, and a scale that is known.
    fn is_sound(&self) -> bool {
        [self.x, self.y, self.width, self.height].iter().all(|number| number.is_finite())
            && self.width >= 1.0
            && self.height >= 1.0
            && self.scale_is_known()
    }
}

/// The app in front, the windows and the screens as they are at one moment. It is read when an action is about to be sent, after
/// everything slow, so that what is checked is the screen the person has at that moment and not the one of the look.
struct Scene {
    front: Option<Front>,
    windows: Vec<Window>,
    displays: Vec<Display>,
    /// Whether the keyboard and the mouse are being listened to.
    watching: bool,
}

// CG may enumerate the same screens in a different order. Keep each
// scale attached to its server ID and compare the entire arrangement.
fn window_displays(mac: &impl Mac) -> Result<Vec<Display>, Refusal> {
    let mut displays = mac.displays().map_err(Refusal::Platform)?;
    displays.sort_by_key(|screen| screen.id);
    Ok(displays)
}

fn scene(mac: &impl Mac) -> Result<Scene, Refusal> {
    // The slow read first: the geometry is read last, as near to the action as it can be.
    let front = mac.front();
    let windows = mac.windows().map_err(Refusal::Platform)?;
    let displays = window_displays(mac)?;
    Ok(Scene { front, windows, displays, watching: mac.watching() })
}

/// Whether the app of the window has the keyboard. When the system cannot say, that is not a yes and not a no: nothing is done, and the
/// lease is not paused for a thing nobody saw.
fn has_the_keyboard(mac: &impl Mac, front: &Option<Front>, window: &Window) -> Result<bool, Refusal> {
    match front.as_ref().and_then(|front| front.pid) {
        Some(pid) if pid == window.pid && mac.window_focused(window) => {
            // AX may have blocked while another application took the keyboard.
            Ok(mac.front().and_then(|app| app.pid) == Some(pid))
        }
        Some(_) => Ok(false),
        None => Err(Refusal::Platform("the app that has the keyboard cannot be told".into())),
    }
}

/// The same place and size on the screen, to within `slack` points.
fn same_place(one: &Window, other: &Window, slack: f64) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() < slack;
    near(one.x, other.x) && near(one.y, other.y) && near(one.width, other.width) && near(one.height, other.height)
}

/// Another window of the same app with the same title and, to two points, the same place and size. The system finds a window of an app
/// by its number and, where the app does not give that, by its title and place: nothing tells a window that has a twin from the twin.
fn has_a_twin(window: &Window, windows: &[Window]) -> bool {
    windows.iter().any(|other| {
        other.id != window.id
            && other.pid == window.pid
            && other.visible()
            && other.title == window.title
            && same_place(other, window, 2.0)
    })
}

/// Whether the elements that were read lie in the window that was asked for. Where the system cannot find the window of an app by its
/// number it guesses, and a guess that went to another window of the app would read it (and press in it). The elements next to the window
/// itself are inside its frame, to a few points, for the most part; a tree that is not, or that cannot be told, is not taken for the
/// window's. A window with nothing in it has nothing to give away.
fn is_of_window(roots: &[AxNode], window: &Window) -> bool {
    const SLACK: f64 = 4.0;
    let framed: Vec<(f64, f64, f64, f64)> = roots.iter().filter_map(|node| node.frame).collect();
    if framed.is_empty() {
        return roots.is_empty();
    }
    let inside = framed
        .iter()
        .filter(|&&(x, y, width, height)| {
            x >= window.x - SLACK
                && y >= window.y - SLACK
                && x + width <= window.x + window.width + SLACK
                && y + height <= window.y + window.height + SLACK
        })
        .count();
    inside * 2 >= framed.len()
}

/// The places of an element that a person looks at to see what is pressed: its middle and four points near its corners. An element
/// that is not at least a point in size cannot be seen, so it has none.
fn places(frame: (f64, f64, f64, f64)) -> Option<[(f64, f64); 5]> {
    let (x, y, width, height) = frame;
    if !(width >= 1.0 && height >= 1.0) {
        return None;
    }
    let at = |across: f64, down: f64| (x + width * across, y + height * down);
    Some([at(0.5, 0.5), at(0.25, 0.25), at(0.75, 0.25), at(0.25, 0.75), at(0.75, 0.75)])
}

/// A sibling can occupy exactly the old bounds while AX walks the path.
fn is_the_window(window: &Window, number: Option<i64>, frame: Option<(f64, f64, f64, f64)>) -> bool {
    target::matches_ax(window.id, number, [window.x, window.y, window.width, window.height], frame.map(|(x, y, w, h)| [x, y, w, h]))
}

/// Whether the element found at the end of the path is the one that was looked at: the same kind, the same name and the same place, to within
/// half a point. Its number among its neighbours says nothing, since a list that was laid out again puts another element at the same one. A
/// password field is never the one.
fn is_the_element(entry: &TreeRef, found: &AxNode) -> bool {
    let role = if found.role.trim().is_empty() { "AXUnknown" } else { found.role.trim() };
    let same_place = match (entry.frame, found.frame) {
        (Some(was), Some(now)) => [(was.0, now.0), (was.1, now.1), (was.2, now.2), (was.3, now.3)].iter().all(|(a, b)| (a - b).abs() <= 0.5),
        (None, None) => true,
        _ => false,
    };
    role == entry.role && found.label() == entry.label && !found.is_secure() && same_place
}

/// The last look before an action is sent, at the screen as it is then: the element can be seen (`seeable`) and its window has the
/// keyboard. A window that lost the keyboard pauses the lease, since the person or something else took it and going on is the person's
/// to say; every other thing is a refusal, and the next look is a new one.
fn ready(mac: &impl Mac, interlock: &Interlock, window: &Window, seen: &Look, entry: &TreeRef, now: &Scene) -> Result<(), Refusal> {
    // Nobody is listening for a person who takes over: nothing is done.
    if !now.watching || !mac.can_watch() {
        return Err(Refusal::NoWatch("the listening stopped".into()));
    }
    // A person who is in a password field is typing it, and what is typed in one cannot be heard: nothing is done in that window.
    if in_a_password(&seen.roots) {
        return Err(Refusal::Secret);
    }
    if !has_the_keyboard(mac, &now.front, window)? {
        return Err(match interlock.pause(Why::Focus) {
            State::Paused(why) => Refusal::Paused(why),
            State::Revoked => Refusal::Revoked,
            _ => Refusal::Interrupted,
        });
    }
    seeable(window, seen, entry, now)
}

/// Whether a person could see the element where it is: its window is on the screen and where it was; the screens are those of the look,
/// each with a scale that is known; and every place of the element that a person would look at is on a screen and shows this window and
/// no other.
fn seeable(window: &Window, seen: &Look, entry: &TreeRef, now: &Scene) -> Result<(), Refusal> {
    let here = target::unique(&now.windows, window.id, |one| one.id)
        .filter(|one| one.pid == window.pid && one.visible())
        .ok_or(Refusal::NoWindow)?;
    if here.title != window.title || here.layer != window.layer || !same_place(here, window, 0.5) {
        return Err(Refusal::Stale);
    }
    if now.displays != seen.displays || !now.displays.iter().all(Display::is_sound)
        || now.displays.windows(2).any(|pair| pair[0].id == pair[1].id) {
        return Err(Refusal::DisplayChanged);
    }
    let frame = entry.frame.ok_or(Refusal::Occluded)?;
    places(frame).ok_or(Refusal::Occluded)?;
    if !target::on_displays(frame, &now.displays) {
        return Err(Refusal::OffScreen);
    }
    // A closed item is anchored to its own menu bar title. The shared
    // window still needs to be visible and in front under that title.
    if entry.path.len() == 1 && node_at(&seen.roots, &entry.path).and_then(|n| n.subrole.as_deref()) == Some(CLOSED_COMMAND) {
        if now.front.as_ref().and_then(|front| front.pid) != Some(window.pid) { return Err(Refusal::Occluded) }
        return uncovered(window, (window.x, window.y, window.width, window.height), &now.windows);
    }
    uncovered(window, frame, &now.windows)
}

fn uncovered(window: &Window, frame: (f64, f64, f64, f64), windows: &[Window]) -> Result<(), Refusal> {
    for (x, y) in places(frame).ok_or(Refusal::Occluded)? {
        if super::at(windows, x, y).map(|top| top.id) != Some(window.id) {
            return Err(Refusal::Occluded);
        }
    }
    // A narrow panel can fall between all five samples. Check the
    // interior they enclose, stopping at the shared window in z order.
    let bounds = |w: &Window| [w.x, w.y, w.width, w.height];
    let above = windows.iter().take_while(|w| w.id != window.id);
    if above.filter(|w| w.visible() && !w.is_the_systems())
        .any(|w| target::covers_interior([frame.0, frame.1, frame.2, frame.3], bounds(w))) {
        return Err(Refusal::Occluded);
    }
    Ok(())
}

/// What stands at each place of an element that a person would look at to see it, told by kind and by nothing that anyone wrote, for the trace when a press is refused as covered or off the
/// screen (`seeable`), so that the refusal can be told from what caused it: the window itself (`target`: nothing is over it there), a window of Cursio's own (`own`: a pill, a ring or a
/// window of the host), another window of the same app (`sibling`: a sheet or a panel that the app opened), a window of another app (`foreign`), no window at all (`none`) or no screen (`off`).
/// A window over it is told by its layer, and an own one by its size and place as well, which are the host's own. The places are those of `places`, in their order. It judges and decides nothing: no title, app name or text of anyone is in
/// it, only kinds, layers and points.
fn cover_of(window: &Window, entry: &TreeRef, now: &Scene, own_pid: i32) -> String {
    const NAMES: [&str; 5] = ["middle", "top_left", "top_right", "bottom_left", "bottom_right"];
    let rounded = |(x, y, width, height): (f64, f64, f64, f64)| format!("{} {} {}x{}", x.round() as i64, y.round() as i64, width.round() as i64, height.round() as i64);
    let Some(frame) = entry.frame else { return "attended: covered: the element has no place on the screen".to_string() };
    let Some(spots) = places(frame) else { return format!("attended: covered: the element is smaller than a point, at {}", rounded(frame)) };
    let found: Vec<String> = spots
        .iter()
        .zip(NAMES)
        .map(|(&(x, y), name)| {
            let kind = if !now.displays.iter().any(|display| display.holds(x, y)) {
                "off".to_string()
            } else {
                match super::at(&now.windows, x, y) {
                    None => "none".to_string(),
                    Some(top) if top.id == window.id => "target".to_string(),
                    Some(top) if is_cursio_window(top, own_pid) => {
                        format!("own({},{}x{}@{},{})", top.layer, top.width.round() as i64, top.height.round() as i64, top.x.round() as i64, top.y.round() as i64)
                    }
                    Some(top) if top.pid == window.pid => format!("sibling({})", top.layer),
                    Some(top) => format!("foreign({})", top.layer),
                }
            };
            format!("{name}={kind}")
        })
        .collect();
    format!("attended: covered: {}; element {}, window {}", found.join(" "), rounded(frame), rounded((window.x, window.y, window.width, window.height)))
}

// ---- doing --------------------------------------------------------------------------------------------------

/// A highlight of one element: where it is on the screen, for the person to see what an agent means before anything is done to it. The
/// host draws it (`highlight()`); nothing is sent to the window, so a lease for looking only is enough, and the window need not have
/// the keyboard, only be seen where the element is.
fn show(session: &mut Session, mac: &impl Mac, request: &Request) -> Result<Value, Refusal> {
    let interlock = session.interlock.clone();
    let armed = gate(session, mac, request, false)?;
    let Some(selector) = &request.selector else {
        return Err(Refusal::BadRequest("a show needs a `selector`".into()));
    };
    let (_, epoch) = interlock.read();
    let window = live_window(&armed, mac, &session.registry)?;
    let seen = look(&armed, mac, &window, epoch)?;
    // A point is at the element of the look the agent read, as a press is: a window that has changed since is not pointed at from the old look, and what the host rings is
    // what the host was asked to ring.
    if request.frame.as_deref() != Some(seen.frame.as_str()) {
        return Err(Refusal::Stale);
    }
    let (entry, node) = find(&seen, selector)?;
    // Check the process start and window creation again after the AX walk.
    // Use this same z order for visibility, including any newly opened panel.
    let now = scene(mac)?;
    approved_window(&armed, mac, &session.registry, &now.windows)?;
    seeable(&window, &seen, entry, &now)?;
    gate(session, mac, request, false)?;
    let at = entry.frame.ok_or(Refusal::Occluded)?;
    if !interlock.unchanged_since(epoch) {
        return Err(Refusal::Interrupted);
    }
    let label = one_line(&entry.label, MOST_ELEMENT_TEXT);
    let now_ms = mac.now_ms();
    let remaining = armed.ends_at.saturating_sub(now_ms);
    if remaining == 0 {
        return Err(Refusal::Expired);
    }
    let duration = remaining.min(SHOWN_FOR_MS);
    let until = now_ms + duration;
    *session.mark() = Some(Shown { highlight: Highlight { window: window.id, label, at }, epoch, until, window: window.clone() });
    // What was found of the mark before this one is of a ring that this point rings over again: it is not told after it.
    session.left = None;
    let mut shown = element_evidence(entry, node, &window);
    if let Some(object) = shown.as_object_mut() {
        object.insert("screen".into(), json!([at.0.round(), at.1.round(), at.2.round(), at.3.round()]));
        object.insert("for_ms".into(), json!(duration));
    }
    Ok(done(None, json!({ "state": State::Running.word(), "highlight": shown })))
}

// The AX path walk can outlast the scene checked before it began.
fn at_dispatch(mac: &impl Mac, armed: &Armed, window: &Window, seen: &Look, entry: &TreeRef, lock: &Interlock, epoch: u64,
    command: Option<&closed_menus::Command>) -> bool {
    if controls::for_window(&armed.window).preview() || controls::input_blocked() { return false }
    let Ok((fresh, commands)) = with_commands(armed, mac, window, epoch) else { return false };
    if fresh.frame != seen.frame || !lock.unchanged_since(epoch) {
        return false;
    }
    if let Some(command) = command {
        let Some(index) = entry.path[0].checked_sub(fresh.roots.len() - commands.len()) else { return false };
        if commands.get(index).is_none_or(|other| !command.same(other)) { return false }
    }
    // Check protected focus on the last traversal even when every reference is unchanged.
    scene(mac).is_ok_and(|now| !has_a_twin(window, &now.windows) && ready(mac, lock, window, &fresh, entry, &now).is_ok())
        && mac.started(window.pid) == Some(armed.identity.started)
        && mac.can_control() && mac.can_watch() && mac.watching()
        && mac.now_ms() < armed.ends_at
        && lock.unchanged_since(epoch)
}

/// One action on one element. A replay is the same, but for the steps of an earlier run on the app as it was built then: the elements
/// are named by what they are, never by a number from a look at another window, and the window is a different one from the window
/// those steps were done on (the new build's, which the person approved as a window of its own).
fn act<M: Mac>(session: &mut Session, mac: &mut M, request: &Request, replay: bool) -> Result<Value, Refusal> {
    let interlock = session.interlock.clone();
    let armed = gate(session, mac, request, true)?;
    if let Some((options, _)) = controls::options(&armed.grant.lease) {
        if options.preview() { return Err(Refusal::Interrupted) }
        std::thread::sleep(options.delay());
        gate(session, mac, request, true)?;
    }
    if interlock.in_review() { return Err(Refusal::Paused(Why::Asked)) }
    let (selector, action) = match (&request.selector, &request.action) {
        (Some(selector), Some(action)) => (selector, action),
        _ => return Err(Refusal::BadRequest("an act needs a `selector` and an `action`".into())),
    };
    if replay {
        if !matches!(selector, Selector::Find { .. }) {
            return Err(Refusal::NeedsLookup);
        }
        match armed.earlier {
            None => return Err(Refusal::NoEarlierRun),
            Some(earlier) if earlier == armed.identity => return Err(Refusal::SameWindow),
            Some(_) => {}
        }
    }
    let (_, epoch) = interlock.read();
    let window = live_window(&armed, mac, &session.registry)?;
    let (seen, commands) = with_commands(&armed, mac, &window, epoch)?;
    if request.frame.as_deref() != Some(seen.frame.as_str()) {
        return Err(Refusal::Stale);
    }
    let (entry, node) = find(&seen, selector)?;
    if node.is_secure() {
        return Err(Refusal::Secret);
    }
    if node.enabled == Some(false) {
        return Err(Refusal::Disabled);
    }
    match action {
        Action::Press if !node.can_press => return Err(Refusal::NoAction),
        Action::Press => {}
        Action::Key(_) => {
            if mac.secure_input() != Some(false) { return Err(Refusal::Secret) }
            if !node.focused || !field::eligible(&seen.roots, &entry.path) { return Err(Refusal::NoAction) }
        }
        Action::Scroll(_) => {
            if mac.secure_input() != Some(false) { return Err(Refusal::Secret) }
            if !scroll::eligible(&seen.roots, &entry.path, node) { return Err(Refusal::NoAction) }
        }
        Action::SetValue(text) => {
            if mac.secure_input() != Some(false) { return Err(Refusal::Secret) }
            if !field::eligible(&seen.roots, &entry.path) || node.value.is_none() || node.value.as_ref() == Some(text) {
                return Err(Refusal::NoAction);
            }
        }
    }
    // Everything slow is done: what the screen is like is read now, and judged now.
    let now = scene(mac)?;
    if let Err(why) = ready(mac, &interlock, &window, &seen, entry, &now) {
        // A press that is refused as covered says what covered it, by kind and never by name, so that the next failure can be told from its cause: the refusal itself is the same.
        if matches!(why, Refusal::Occluded | Refusal::OffScreen) {
            let own = mac.own_pid();
            mac.note(&cover_of(&window, entry, &now, own));
        } else if matches!(why, Refusal::Paused(Why::Focus)) {
            // Use the very reading that blocked the press. The right app alone does not prove which window has the keyboard.
            let reason = match now.front.as_ref().and_then(|front| front.pid) {
                Some(pid) if pid == window.pid => "attended: focus: shared app, window focus unconfirmed",
                Some(pid) if pid == mac.own_pid() => "attended: focus: Cursio",
                Some(_) => "attended: focus: another app",
                None => "attended: focus: unknown",
            };
            mac.note(reason);
        }
        return Err(why);
    }
    if !interlock.unchanged_since(epoch) || controls::input_blocked() || controls::for_window(&armed.window).preview() {
        return Err(Refusal::Interrupted);
    }
    let place = if !matches!(action, Action::Press) {
        format!("[{}] {} (window {})", entry.index, entry.role, window.id)
    } else {
        format!("[{}] {} \"{}\" ({} window {})", entry.index, entry.role, entry.label, window.app, window.id)
    };
    mac.note(&format!("attended {} {place}", action.word()));
    // Writing it down took a moment, and a person may have used it: the last thing before the press is to ask again.
    if !interlock.unchanged_since(epoch) {
        return Err(Refusal::Interrupted);
    }
    // The press finds the window and the element again, and what it finds is judged there, in the same moment, by what was looked at: a window
    // that closed leaves the app's next window to be taken for it, and a list that was laid out again puts another element at the end of the
    // same path. What is found is not told to the agent or written down. The walk is slow, and this is the last moment in which the person's hands can still be heard: one that came in
    // during it makes the press old, as it makes everything else that was in flight.
    let meant = |boundary: &M, found: &Found| {
        interlock.unchanged_since(epoch) && is_the_window(&window, found.window_number, found.window_frame) && is_the_element(entry, &found.element)
            && node.subrole == found.element.subrole && target::name(node) == target::name(&found.element)
            && at_dispatch(boundary, &armed, &window, &seen, entry, &interlock, epoch, None)
    };
    if !mac.can_control() {
        return Err(Refusal::NoAccess);
    }
    if mac.now_ms() >= armed.ends_at {
        return Err(Refusal::Expired);
    }
    let delivered: Result<Pressed, Refusal> = match action {
        Action::Press if entry.path.len() == 1 && node.subrole.as_deref() == Some(CLOSED_COMMAND) => {
            let index = entry.path[0].checked_sub(seen.roots.len() - commands.len()).ok_or(Refusal::Stale)?;
            let command = commands.get(index).ok_or(Refusal::Stale)?;
            if !at_dispatch(mac, &armed, &window, &seen, entry, &interlock, epoch, Some(command)) { return Err(Refusal::Stale) }
            command.press()
        }
        Action::Press => mac.press(&window, &entry.path, &meant).map_err(Refusal::Platform),
        Action::SetValue(_) | Action::Key(_) | Action::Scroll(_) => {
            let current = |boundary: &M| {
                boundary.can_control() && boundary.can_watch() && boundary.watching() && boundary.secure_input() == Some(false)
                    && boundary.now_ms() < armed.ends_at
                    && !interlock.in_review() && interlock.unchanged_since(epoch)
            };
            let authorized = |boundary: &M, after: bool| {
                if !current(boundary) || still_the_window(&armed, boundary, &session.registry, &window).is_err() {
                    return false;
                }
                if !after {
                    return at_dispatch(boundary, &armed, &window, &seen, entry, &interlock, epoch, None);
                }
                let Ok(fresh) = look(&armed, boundary, &window, epoch) else { return false };
                let Ok((again, live)) = find(&fresh, &Selector::Ref(entry.index)) else { return false };
                let same = match action {
                    Action::SetValue(text) => field::eligible(&fresh.roots, &again.path) && field::matches(node, live, text),
                    Action::Scroll(_) => scroll::eligible(&fresh.roots, &again.path, node),
                    Action::Press | Action::Key(_) => false,
                };
                same && fresh.displays == seen.displays && again.path == entry.path
                    && scene(boundary).is_ok_and(|now| !has_a_twin(&window, &now.windows)
                        && ready(boundary, &interlock, &window, &fresh, again, &now).is_ok())
                    && still_the_window(&armed, boundary, &session.registry, &window).is_ok()
            };
            let delivery = match action {
                Action::Key(key) => mac.key(&window, &entry.path, node, key, &|boundary| authorized(boundary, false), &current),
                Action::SetValue(text) => mac.replace_field(&window, &entry.path, node, text, &authorized, &current),
                Action::Scroll(lines) => mac.scroll(&window, &entry.path, node, *lines, &authorized, &current),
                Action::Press => unreachable!(),
            };
            match delivery {
                field::Delivery::Blocked => Ok(Pressed::Another),
                field::Delivery::Verified => Ok(Pressed::Done),
                field::Delivery::Unconfirmed => Err(Refusal::Unconfirmed),
            }
        }
    };
    let mut expected = epoch;
    // AX can time out after delivery. Retire the reference even if
    // permission or the lease expires before the reply arrives.
    if !matches!(&delivered, Ok(Pressed::Another)) {
        session.initial_tree = Some(epoch);
        interlock.cell().epoch += 1;
        expected += 1;
        session.pictures.forget_all();
        *session.mark() = None;
    }
    let stopped = if interlock.read().0 == State::Paused(Why::Focus) {
        Some(Refusal::Paused(Why::Focus))
    } else if !mac.can_control() {
        Some(Refusal::NoAccess)
    } else if !interlock.unchanged_since(expected) {
        Some(Refusal::Interrupted)
    } else if mac.now_ms() >= armed.ends_at {
        Some(Refusal::Expired)
    } else {
        None
    };
    if let Some(why) = stopped {
        if !matches!(action, Action::Press) && !matches!(&delivered, Ok(Pressed::Another)) {
            return Err(Refusal::Unconfirmed);
        }
        return Err(if matches!(delivered, Ok(Pressed::Done)) { Refusal::Sent(Box::new(why)) } else { why });
    }
    if delivered? == Pressed::Another {
        // Nothing was sent: another element or window stood there, or the person came in, and then it is told as that.
        return Err(if interlock.unchanged_since(epoch) { Refusal::Stale } else { Refusal::Interrupted });
    }
    let mut evidence = json!({
        "state": State::Running.word(),
        "acted": { "action": action.word(), "replay": replay, "element": element_evidence(entry, node, &window) },
    });
    if matches!(action, Action::Press) {
        session.ran.record(&armed.grant.thread, armed.identity);
    } else {
        evidence["window"] = json!(armed.window);
        evidence["generation"] = json!(armed.generation);
        evidence["acted"]["verified"] = json!(true);
        if let Action::Scroll(lines) = action {
            evidence["acted"]["lines"] = json!(lines);
        }
    }
    Ok(done(None, evidence))
}

fn resume(session: &mut Session, mac: &mut impl Mac, request: &Request) -> Result<Value, Refusal> {
    let (state, _) = session.interlock.read();
    if session.armed.as_ref().is_some_and(|armed| mac.now_ms() >= armed.ends_at) {
        session.clear();
        mac.unwatch();
        return Err(Refusal::Expired);
    }
    let Some(armed) = session.armed.as_ref() else {
        return Err(if state == State::Revoked { Refusal::Revoked } else { Refusal::NotArmed });
    };
    if state == State::Revoked {
        return Err(Refusal::Revoked);
    }
    context_matches(armed, request)?;
    if !matches!(state, State::Paused(_)) {
        return Ok(done(None, json!({ "state": state.word() })));
    }
    if !session.interlock.may_resume() {
        return Err(Refusal::Paused(match state {
            State::Paused(why) => why,
            _ => Why::Asked,
        }));
    }
    if armed.display.is_some() {
        live_display(armed, mac)?;
    } else {
        if !mac.can_control() {
            return Err(Refusal::NoAccess);
        }
        let window = live_window(armed, mac, &session.registry)?;
        // Going on is for a window that has the keyboard again: otherwise the first action would only pause the lease once more.
        if !has_the_keyboard(mac, &mac.front(), &window)? {
            return Err(Refusal::Paused(Why::Focus));
        }
        // The listening may have stopped (the system turns one off that is slow): a person who says go on gets it started again, or
        // the lease stays as it is.
        if armed.acts && !mac.watching() {
            let seconds = armed.ends_at.saturating_sub(mac.now_ms()) / 1000 + 1;
            mac.watch(&session.interlock, seconds).map_err(Refusal::NoWatch)?;
        }
    }
    if session.interlock.resume(mac.now_ms()).is_err() {
        return Err(Refusal::Interrupted);
    }
    mac.note("attended: went on");
    // No `frame` is given back: what was seen before the pause is not what the agent knows now, so it looks again.
    Ok(done(None, json!({ "state": State::Running.word(), "next": "preview" })))
}

/// The person's own press brings the app of the window that is lent in front, for a lease that is live and is of a window: the person talks to the agent in Cursio, and the window can be worked only
/// while its app has the keyboard, so this is the way from the one to the other. It is the host's call (`bring_forward`) and no word of a request reaches it. Only the app of the approved window is
/// asked (`live_window` finds it as every look and press does), and nothing is pressed, typed or moved for it. The lease is left as it stands: a pause is still a pause and only the person's go on
/// (`allow_resume`) lets it go, and `resume` and every action still need the window's app to have the keyboard, so a window that lost it again is paused again and not worked. A person who takes the
/// control back while the app is asked for ends it at once.
fn bring_forward_in(session: &mut Session, mac: &mut impl Mac) -> Result<(), Refusal> {
    let (state, epoch) = session.interlock.read();
    if session.armed.as_ref().is_some_and(|armed| mac.now_ms() >= armed.ends_at) {
        session.clear();
        mac.unwatch();
        return Err(Refusal::Expired);
    }
    let Some(armed) = session.armed.as_ref() else {
        return Err(if state == State::Revoked { Refusal::Revoked } else { Refusal::NotArmed });
    };
    match state {
        State::Revoked => return Err(Refusal::Revoked),
        State::Idle => return Err(Refusal::NotArmed),
        State::Running | State::Paused(_) => {}
    }
    if armed.display.is_some() {
        return Err(Refusal::Scope);
    }
    if !mac.can_control() {
        return Err(Refusal::NoAccess);
    }
    let window = live_window(armed, mac, &session.registry)?;
    let interlock = session.interlock.clone();
    let lease_is_live = || interlock.read() == (state, epoch);
    if !mac.can_control() {
        return Err(Refusal::NoAccess);
    }
    if !lease_is_live() || mac.now_ms() >= armed.ends_at {
        return Err(Refusal::Interrupted);
    }
    // AX discovery may block past the end of the grant. Check the remaining
    // duration at each native mutation, even when the session lock delays polling.
    let start = std::time::Instant::now();
    let remaining = std::time::Duration::from_millis(armed.ends_at.saturating_sub(mac.now_ms()));
    let raised = mac.bring_forward(&window, &|| lease_is_live() && start.elapsed() < remaining);
    // The person's hands, or a stop, came while it was asked: nothing is gone on with, and the lease is as the person left it.
    match interlock.read().0 {
        State::Revoked => return Err(Refusal::Revoked),
        State::Idle => return Err(Refusal::Interrupted),
        State::Running | State::Paused(_) => {}
    }
    if !mac.can_control() {
        return Err(Refusal::NoAccess);
    }
    raised.map_err(Refusal::Platform)?;
    still_the_window(armed, mac, &session.registry, &window)?;
    let focused = has_the_keyboard(mac, &mac.front(), &window);
    if !mac.can_control() {
        return Err(Refusal::NoAccess);
    }
    if !lease_is_live() || mac.now_ms() >= armed.ends_at {
        return Err(Refusal::Interrupted);
    }
    if !focused? {
        return Err(Refusal::Platform(format!("{} did not come to the front", window.app)));
    }
    mac.note(&format!("attended: brought {} to the front at the person's word", window.app));
    Ok(())
}

// ---- the platform ----------------------------------------------------------------------------------------

/// What this module needs of the computer. The real one is the Mac; the fake is a window made up for the tests.
trait Mac {
    fn own_pid(&self) -> i32;
    /// Whether macOS has let this work the screen through the accessibility tree.
    fn can_control(&self) -> bool;
    fn windows(&self) -> Result<Vec<Window>, String>;
    /// The app that has the keyboard, or `None` when the system cannot say.
    fn front(&self) -> Option<Front>;
    fn window_focused(&self, window: &Window) -> bool;
    /// Asks for the app of the window, and no other, to come in front, because the person pressed for it, and waits a moment for it to have the keyboard. Nothing is pressed, typed or moved for it.
    /// `wanted` is asked while it waits and says no once the lease was stopped or taken back: the wait ends at once. It says when the ask was made or why it could not be; whether the app has the
    /// keyboard is for the caller to look at.
    fn bring_forward(&mut self, window: &Window, wanted: &dyn Fn() -> bool) -> Result<(), String>;
    /// The screens that are on, with their places and scales.
    fn displays(&self) -> Result<Vec<Display>, String>;
    /// When the process began, in microseconds since 1970, or `None` if it cannot be asked (it is gone, or not let be asked).
    fn started(&self, pid: i32) -> Option<u64>;
    fn menus(&self, _window: &Window) -> Vec<closed_menus::Command> { Vec::new() }
    fn tree(&self, window: &Window, depth: usize) -> Result<Vec<AxNode>, String>;
    fn wake_web(&self, _identity: Identity, _current: &dyn Fn() -> bool) -> bool { false }
    fn settle_window_controls(&mut self, _delayed: bool, _lock: &Interlock, _epoch: u64) {}
    /// Presses the element at the end of `path` in the window, but only if `meant` says that what is found there at that moment is the one
    /// that was looked at: a path says where to look, and nothing says that what stands at its end now is what stood there before.
    fn press(&mut self, window: &Window, path: &[usize], meant: &dyn Fn(&Self, &Found) -> bool) -> Result<Pressed, String>;
    fn key(&self, _: &Window, _: &[usize], _: &AxNode, _: &str, _: &dyn Fn(&Self) -> bool,
        _: &dyn Fn(&Self) -> bool) -> field::Delivery { field::Delivery::Blocked }
    fn scroll(&mut self, window: &Window, path: &[usize], original: &AxNode, lines: i64,
        authorized: &dyn Fn(&Self, bool) -> bool, current: &dyn Fn(&Self) -> bool) -> field::Delivery;
    fn replace_field(&mut self, window: &Window, path: &[usize], original: &AxNode, text: &str,
        authorized: &dyn Fn(&Self, bool) -> bool, current: &dyn Fn(&Self) -> bool) -> field::Delivery;
    /// Whether macOS has let this record the screen (Screen Recording). Asking for it is the host's, never this module's.
    fn can_record(&self) -> bool;
    /// A folder for pictures that only the person who runs this can open, made if it is not there.
    fn picture_dir(&mut self) -> Result<PathBuf, String>;
    /// A picture of the window, a PNG in `out`, at most `widest` pixels wide. `wanted` is asked while the picture is being made: when it says no (the lease that asked for the picture was
    /// stopped, held back or taken back, or the person took over) the program that makes the picture is ended and waited for, and what it had written is taken away, before this returns.
    fn window_picture(&mut self, window: &Window, out: &Path, widest: u32, wanted: &dyn Fn() -> bool) -> Result<(), String>;
    /// A picture of the window, by its number and never by an area of the screen, as the bytes of a PNG that is no longer than `side` pixels on its longest side and no heavier
    /// than `bytes`, or why it could not be made so. Nothing of it is left on the computer when this returns, and what it says of a failure names no file and no folder. `wanted` is
    /// asked while the picture is being made, as `window_picture` says.
    fn window_png(&mut self, window: &Window, side: u32, bytes: u64, wanted: &dyn Fn() -> bool) -> Result<Vec<u8>, String>;
    /// A picture of the whole screen of the display, as the bytes of a PNG that is no longer than `side` pixels on its longest side and no
    /// heavier than `bytes`, or why it could not be made so. Nothing of it is left on the computer when this returns. `wanted` is asked while the picture is being made, as
    /// `window_picture` says.
    fn display_png(&mut self, display: &Display, side: u32, bytes: u64, wanted: &dyn Fn() -> bool) -> Result<Vec<u8>, String>;
    /// Whether secure keyboard input is on, which is how a program that takes a password says so to the system, or `None` when that cannot
    /// be told: and `None` is never taken for "off".
    fn secure_input(&self) -> Option<bool>;
    /// Whether macOS has let this listen to the keyboard and the mouse (Input Monitoring). It asks for nothing.
    fn can_watch(&self) -> bool;
    /// Starts listening to the keyboard and the mouse for the lease that `interlock` stands for, for `seconds` at most, or says why it
    /// cannot. Asking macOS for the permission is the host's, never this module's.
    fn watch(&self, interlock: &Arc<Interlock>, seconds: u64) -> Result<(), String>;
    /// Stops listening: nothing is heard while no lease is armed, but for the moments in which a yes that takes the place of a lease is being made (`disarm_to_replace`).
    fn unwatch(&self);
    /// Whether the listening goes on.
    fn watching(&self) -> bool;
    /// Writes down what is about to be done, where the person can read it (`cursio screen log`).
    fn note(&mut self, what: &str);
    /// A clock that only goes forward, in milliseconds.
    fn now_ms(&self) -> u64;
}

/// How often, and how far apart in milliseconds, the keyboard is looked at while an app that was asked to come in front does so: half a second in all.
const FORWARD_LOOKS: u32 = 10;
const FORWARD_STEP_MS: u64 = 50;

struct RealMac;

impl Mac for RealMac {
    fn own_pid(&self) -> i32 {
        std::process::id() as i32
    }
    fn can_control(&self) -> bool {
        platform::can_control()
    }
    fn windows(&self) -> Result<Vec<Window>, String> {
        platform::windows()
    }
    fn front(&self) -> Option<Front> {
        platform::front()
    }
    fn window_focused(&self, window: &Window) -> bool {
        platform::window_focused(window)
    }
    fn bring_forward(&mut self, window: &Window, wanted: &dyn Fn() -> bool) -> Result<(), String> {
        if !wanted() || !platform::can_control() {
            return Err("The shared window is no longer available".into());
        }
        let front_pid = || platform::front().and_then(|app| app.pid);
        let Some(origin) = front_pid().filter(|pid| *pid == std::process::id() as i32 || *pid == window.pid) else {
            return Err("The shared window is no longer available".into());
        };
        // Do not reclaim the keyboard from a third app during AX discovery or
        // after activation. Once the target appears, a return to the origin counts too.
        let arrived = std::cell::Cell::new(origin == window.pid);
        let generation = controls::input_generation();
        let allowed = || {
            if !wanted() || controls::input_generation() != generation || !platform::can_control() { return false }
            match front_pid() {
                Some(pid) if pid == window.pid => {
                    arrived.set(true);
                    true
                }
                Some(pid) => pid == origin && !arrived.get(),
                None => false,
            }
        };
        let focused = platform::bring_forward(window, &allowed)?;
        // The system brings an app forward a moment after it says yes: the keyboard is looked at until it is this app's, for half a second at the most, and not at all once the lease is over.
        for _ in 0..FORWARD_LOOKS {
            if !allowed() {
                return Err("The shared window is no longer available".to_string());
            }
            if arrived.get() && focused() && allowed() {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(FORWARD_STEP_MS));
        }
        Err(format!("The shared window in {} did not get focus", window.app))
    }
    fn displays(&self) -> Result<Vec<Display>, String> {
        read_displays()
    }
    fn started(&self, pid: i32) -> Option<u64> {
        process_started(pid)
    }
    fn menus(&self, window: &Window) -> Vec<closed_menus::Command> {
        if self.window_focused(window) { closed_menus::read(window.pid) } else { Vec::new() }
    }
    fn tree(&self, window: &Window, depth: usize) -> Result<Vec<AxNode>, String> {
        super::tree::mac::read_shared_tree(window, depth)
    }
    fn wake_web(&self, identity: Identity, current: &dyn Fn() -> bool) -> bool {
        static WAKES: LazyLock<Mutex<WebWakes>> = LazyLock::new(Default::default);
        if !web_process(identity.pid) || !current()
            || !WAKES.lock().is_ok_and(|mut wakes| wakes.claim(identity)) { return false }
        // The native helper checks the executable or Electron framework,
        // rechecks the launch and bounds its single AX write to 250 ms.
        target::wake_web(identity.pid);
        true
    }
    fn settle_window_controls(&mut self, delayed: bool, lock: &Interlock, epoch: u64) {
        if !delayed { return }
        for _ in 0..15 {
            if !lock.unchanged_since(epoch) { break }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    fn press(&mut self, window: &Window, path: &[usize], meant: &dyn Fn(&Self, &Found) -> bool) -> Result<Pressed, String> {
        let button = std::cell::Cell::new(false);
        let result = platform::press_element_if(window, path, &|found| {
            button.set(found.element.role == "AXButton");
            platform::can_control() && meant(self, found)
        });
        // A modal button can consume the press and time out while its dialog is open.
        // The tree adapter exposes the native error only in this exact diagnostic.
        match result {
            Err(error) if button.get() && error == format!("AXPress failed on window {} (AXError -25204)", window.id) => Ok(Pressed::Done),
            other => other,
        }
    }
    fn key(&self, window: &Window, path: &[usize], original: &AxNode, key: &str,
        authorized: &dyn Fn(&Self) -> bool, current: &dyn Fn(&Self) -> bool) -> field::Delivery {
        super::tree::mac::field_ax::key(window, path, original, key, &|| authorized(self), &|| current(self))
    }
    fn scroll(&mut self, window: &Window, path: &[usize], original: &AxNode, lines: i64,
        authorized: &dyn Fn(&Self, bool) -> bool, current: &dyn Fn(&Self) -> bool) -> field::Delivery {
        super::tree::mac::field_ax::scroll_area(window, path, original, lines, &|after| authorized(self, after), &|| current(self))
    }
    fn replace_field(&mut self, window: &Window, path: &[usize], original: &AxNode, text: &str,
        authorized: &dyn Fn(&Self, bool) -> bool, current: &dyn Fn(&Self) -> bool) -> field::Delivery {
        super::tree::mac::field_ax::replace_field(window, path, original, text, &|after| authorized(self, after), &|| current(self))
    }
    fn can_record(&self) -> bool {
        platform::can_record()
    }
    fn picture_dir(&mut self) -> Result<PathBuf, String> {
        let dir = std::env::temp_dir().join(format!("cursio-attended-{}", std::process::id()));
        private_dir(&dir)?;
        Ok(dir)
    }
    fn window_picture(&mut self, window: &Window, out: &Path, widest: u32, wanted: &dyn Fn() -> bool) -> Result<(), String> {
        if let Some(png) = capture::fast(window.id, widest, None, wanted)? {
            return crate::atomic_file::write_quick(out, &png, crate::atomic_file::PRIVATE).map_err(|e| crate::io_words::why(&e));
        }
        capture::window(window.id, out, wanted)?;
        if !wanted() {
            return Err("The capture was interrupted".into());
        }
        shrink(out, widest);
        Ok(())
    }
    fn window_png(&mut self, window: &Window, side: u32, bytes: u64, wanted: &dyn Fn() -> bool) -> Result<Vec<u8>, String> {
        if let Some(png) = capture::fast(window.id, side, Some(bytes), wanted)? { return Ok(png); }
        // As a screen is: the system writes a capture to a file and to nothing else, so the file is made in the person's own folder and is gone, however this ends, before
        // anything is done with what was read of it. What goes to an agent in a failure says what failed and not where: no place on this computer is named.
        static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let dir = self.picture_dir().map_err(|_| "a folder for the picture that only the person can open could not be made".to_string())?;
        let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let file = Scratch(dir.join(format!("window-bytes-{}-{made}.png", window.id)));
        capture::window(window.id, &file.0, wanted).map_err(|_| "the window could not be pictured (is it minimised, or on another desktop?)".to_string())?;
        fit_png(&file.0, side, bytes, wanted, fit_side)
    }
    fn display_png(&mut self, display: &Display, side: u32, bytes: u64, wanted: &dyn Fn() -> bool) -> Result<Vec<u8>, String> {
        // The system writes a capture to a file and to nothing else, so the file is made in the person's own folder and is gone, however this
        // ends, before anything is done with what was read of it.
        static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let dir = self.picture_dir()?;
        let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let file = Scratch(dir.join(format!("screen-{}-{made}.png", display.id)));
        capture::display(display, &file.0, wanted)?;
        let mut longest = side;
        loop {
            fit_side(&file.0, longest);
            let png = read_png(&file.0)?;
            if png.len() as u64 <= bytes {
                return Ok(png);
            }
            // Lighter by making it smaller, a quarter at a time, down to a picture that still says something and no further.
            let next = longest - longest / 4;
            if next < SCREEN_LEAST_SIDE || next >= longest {
                return Err(format!("the screen {} cannot be pictured as light as {bytes} bytes", display.id));
            }
            longest = next;
        }
    }
    fn secure_input(&self) -> Option<bool> {
        system_secure_input()
    }
    fn can_watch(&self) -> bool {
        listen::allowed()
    }
    fn watch(&self, interlock: &Arc<Interlock>, seconds: u64) -> Result<(), String> {
        listen::start(interlock.clone(), seconds)
    }
    fn unwatch(&self) {
        listen::stop();
    }
    fn watching(&self) -> bool {
        listen::alive()
    }
    fn note(&mut self, what: &str) {
        super::note(what);
    }
    fn now_ms(&self) -> u64 {
        clock_ms()
    }
}

/// A clock that only goes forward, in milliseconds, for the session and for the thread that listens alike.
fn clock_ms() -> u64 {
    static START: LazyLock<std::time::Instant> = LazyLock::new(std::time::Instant::now);
    START.elapsed().as_millis() as u64
}

/// The real listening to the keyboard and the mouse: an event tap that only listens, run by a thread of its own for as long as a lease that
/// acts is armed. It needs Input Monitoring, which this never asks for: without it nothing can act, and the host is the one to ask.
mod listen {
    use super::*;
    use core_foundation::runloop::{CFRunLoop, kCFRunLoopDefaultMode};
    use core_graphics::event::{
        CGEvent, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType, CallbackResult, EventField,
    };
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::time::Duration;

    /// The thread that listens, as whoever started it keeps hold of it: how to stop it, whether it is still there, and when it ends.
    pub(super) struct Going {
        pub(super) stop: Arc<AtomicBool>,
        pub(super) alive: Arc<AtomicBool>,
        /// When the listening ends of itself, on the clock of the module. A lease that is armed while it goes on pushes it out.
        pub(super) deadline: Arc<AtomicU64>,
    }

    /// Lets a listening that goes on serve one more lease until `end`: the one that is going has an end of its own, which is only pushed out.
    /// Says whether there was one to serve it.
    pub(super) fn reuse(going: &Option<Going>, end: u64) -> bool {
        let Some(one) = going.as_ref().filter(|one| one.alive.load(Ordering::Acquire)) else {
            return false;
        };
        one.deadline.fetch_max(end, Ordering::AcqRel);
        true
    }

    static GOING: Mutex<Option<Going>> = Mutex::new(None);

    /// How long `start` waits for the thread to say that the tap is in place: the program's own wait, which a slower machine does not stretch.
    const TAP_WAIT: Duration = Duration::from_secs(3);

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGPreflightListenEventAccess() -> bool;
    }

    fn going() -> MutexGuard<'static, Option<Going>> {
        GOING.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn alive() -> bool {
        going().as_ref().is_some_and(|one| one.alive.load(Ordering::Acquire))
    }

    /// Whether macOS has let this listen to the keyboard and the mouse. It only reads that, and never asks the person.
    pub(super) fn allowed() -> bool {
        // SAFETY: a call that takes nothing and only reads whether the permission was given.
        unsafe { CGPreflightListenEventAccess() }
    }

    pub(super) fn stop() {
        if let Some(one) = going().take() {
            one.stop.store(true, Ordering::Release);
        }
    }

    /// Starts the thread that listens, unless one is going already, and says when the tap is in place or why it could not be.
    pub(super) fn start(interlock: Arc<Interlock>, seconds: u64) -> Result<(), String> {
        let mut slot = going();
        let end = clock_ms() + seconds * 1000;
        if reuse(&slot, end) {
            return Ok(());
        }
        if !allowed() {
            return Err("macOS has not let this watch the keyboard and the mouse (Input Monitoring)".to_string());
        }
        let stop = Arc::new(AtomicBool::new(false));
        let alive = Arc::new(AtomicBool::new(false));
        let (told, hears) = std::sync::mpsc::channel::<Result<(), String>>();
        let deadline = Arc::new(AtomicU64::new(end));
        let (thread_stop, thread_alive, thread_deadline) = (stop.clone(), alive.clone(), deadline.clone());
        std::thread::Builder::new()
            .name("attended-watch".into())
            .spawn(move || run(&interlock, &thread_deadline, &thread_stop, &thread_alive, &told))
            .map_err(|error| format!("the listening could not be started: {}", crate::io_words::why(&error)))?;
        match hears.recv_timeout(TAP_WAIT) {
            Ok(Ok(())) => {
                *slot = Some(Going { stop, alive, deadline });
                Ok(())
            }
            Ok(Err(why)) => Err(why),
            Err(_) => {
                stop.store(true, Ordering::Release);
                Err("the listening did not start".to_string())
            }
        }
    }

    fn run(
        interlock: &Interlock,
        deadline: &AtomicU64,
        stop: &AtomicBool,
        alive: &AtomicBool,
        told: &std::sync::mpsc::Sender<Result<(), String>>,
    ) {
        let takeover = Mutex::new(Takeover::new(i64::from(std::process::id())));
        let consumed = AtomicU64::new(0);
        let local_drag = AtomicBool::new(false);
        let callback = |_: *const std::ffi::c_void, kind: CGEventType, event: &CGEvent| {
            if matches!(kind, CGEventType::KeyUp | CGEventType::KeyDown) {
                let key = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE);
                let bit = match key { 36 => 1, 76 => 2, 100 => 4, _ => 0 };
                if matches!(kind, CGEventType::KeyUp) {
                    return if consumed.fetch_and(!bit, Ordering::Relaxed) & bit != 0 { CallbackResult::Drop } else { CallbackResult::Keep };
                }
                if event.get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT) != 0 {
                    return if consumed.load(Ordering::Relaxed) & bit != 0 { CallbackResult::Drop } else { CallbackResult::Keep };
                }
                consumed.fetch_and(!bit, Ordering::Relaxed);
                let physical = event.get_integer_value_field(EventField::EVENT_SOURCE_UNIX_PROCESS_ID) == 0
                    && event.get_integer_value_field(EventField::EVENT_SOURCE_USER_DATA) == 0
                    && event.get_integer_value_field(EventField::EVENT_SOURCE_STATE_ID) == 1;
                if physical && bit != 0 && interlock.running_since().is_some() {
                    let modifiers = event.get_flags().bits() & 0x001e_0000;
                    let point = event.location();
                    if matches!(key, 36 | 76) && modifiers == 0x0004_0000 && controls::approve()
                        || key == 100 && modifiers == 0 && controls::point_here(point.x, point.y)
                    {
                        consumed.fetch_or(bit, Ordering::Relaxed);
                        return CallbackResult::Drop;
                    }
                }
            }
            if matches!(kind, CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput) {
                // The system turned the listening off, so the person is no longer watched for: it is a take-over, and nothing acts.
                alive.store(false, Ordering::Release);
                interlock.pause(Why::Manual);
            } else if let Some(input) = input_of(kind, event) {
                if input.from_pid == i64::from(std::process::id()) && input.mark == OWN_INPUT_MARK {
                    return CallbackResult::Keep;
                }
                let physical = input.from_pid == 0 && input.mark == 0
                    && event.get_integer_value_field(EventField::EVENT_SOURCE_STATE_ID) == 1;
                if physical && input.kind == Kind::Release && local_drag.swap(false, Ordering::Relaxed) {
                    controls::pointer_up();
                    return CallbackResult::Keep;
                }
                let escape = input.kind == Kind::KeyDown && input.key == KEY_ESCAPE;
                if escape {
                    interlock.pause(Why::Manual);
                }
                let mut takeover = takeover.lock().unwrap_or_else(PoisonError::into_inner);
                let reviewing = physical && match kind {
                    CGEventType::MouseMoved => interlock.reviewing_pointer(None),
                    CGEventType::LeftMouseDown => {
                        let pt = event.location();
                        interlock.reviewing_pointer(Some((pt.x, pt.y)))
                    }
                    _ => false,
                };
                // Annotated events carry the receiving process. A captured
                // panel drag stays local after crossing its moving edge.
                let local = event.get_integer_value_field(EventField::EVENT_TARGET_UNIX_PROCESS_ID)
                    == i64::from(std::process::id());
                if physical && local && input.kind == Kind::Press && controls::reviewing() {
                    return CallbackResult::Keep;
                }
                if !escape && !reviewing && physical && (local || input.kind == Kind::Drag && local_drag.load(Ordering::Relaxed)) {
                    if input.kind == Kind::Press { local_drag.store(true, Ordering::Relaxed); }
                    if !matches!(input.kind, Kind::Move | Kind::Release) || controls::releasing_input() {
                        controls::local_input(input.kind == Kind::KeyDown, input.kind == Kind::Press);
                        let mut cell = interlock.cell();
                        if cell.state == State::Running { cell.epoch += 1; }
                    }
                    return CallbackResult::Keep;
                }
                if !reviewing && !matches!(input.kind, Kind::Move | Kind::Release) {
                    interlock.pause(Why::Manual);
                }
                if !reviewing && takeover.hear(input, clock_ms(), interlock) == Heard::Revoked {
                    // Taken back for good: nothing more is listened to, and the host has to ask again for anything new.
                    alive.store(false, Ordering::Release);
                }
            }
            CallbackResult::Keep
        };
        let kinds = vec![
            CGEventType::MouseMoved,
            CGEventType::LeftMouseDown,
            CGEventType::RightMouseDown,
            CGEventType::OtherMouseDown,
            CGEventType::LeftMouseUp,
            CGEventType::RightMouseUp,
            CGEventType::OtherMouseUp,
            CGEventType::LeftMouseDragged,
            CGEventType::RightMouseDragged,
            CGEventType::OtherMouseDragged,
            CGEventType::ScrollWheel,
            CGEventType::KeyDown,
            CGEventType::KeyUp,
        ];
        let tapped = CGEventTap::with_enabled(
            CGEventTapLocation::AnnotatedSession,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::Default,
            kinds,
            callback,
            || {
                alive.store(true, Ordering::Release);
                let _ = told.send(Ok(()));
                while !stop.load(Ordering::Acquire) && alive.load(Ordering::Acquire) && clock_ms() < deadline.load(Ordering::Acquire) {
                    // SAFETY: the mode is a constant that the system defines.
                    let mode = unsafe { kCFRunLoopDefaultMode };
                    CFRunLoop::run_in_mode(mode, Duration::from_millis(250), false);
                }
            },
        );
        alive.store(false, Ordering::Release);
        if tapped.is_err() {
            let _ = told.send(Err("the system did not give a place to listen to the keyboard and the mouse".to_string()));
        }
    }

    /// An event of the system, reduced to what is judged. Only what is listened to is turned into anything.
    fn input_of(kind: CGEventType, event: &CGEvent) -> Option<Input> {
        let kind = match kind {
            CGEventType::MouseMoved => Kind::Move,
            CGEventType::LeftMouseDown | CGEventType::RightMouseDown | CGEventType::OtherMouseDown => Kind::Press,
            CGEventType::LeftMouseUp | CGEventType::RightMouseUp | CGEventType::OtherMouseUp => Kind::Release,
            CGEventType::LeftMouseDragged | CGEventType::RightMouseDragged | CGEventType::OtherMouseDragged => Kind::Drag,
            CGEventType::ScrollWheel => Kind::Scroll,
            CGEventType::KeyDown => Kind::KeyDown,
            _ => return None,
        };
        let field = |which| event.get_integer_value_field(which);
        Some(Input {
            kind,
            from_pid: field(EventField::EVENT_SOURCE_UNIX_PROCESS_ID),
            mark: field(EventField::EVENT_SOURCE_USER_DATA),
            key: field(EventField::KEYBOARD_EVENT_KEYCODE),
            moved: (field(EventField::MOUSE_EVENT_DELTA_X).abs() + field(EventField::MOUSE_EVENT_DELTA_Y).abs()) as f64,
        })
    }
}

/// A folder that is the person's own and closed to everyone else, made if it is not there. One that is there already has to be a plain
/// folder of this user, closed the same way, or it is not used: a place that someone else made is not a place for what is on the screen.
fn private_dir(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    let why = |error: &std::io::Error| crate::io_words::why_at(path, error);
    match std::fs::DirBuilder::new().mode(0o700).create(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            let found = std::fs::symlink_metadata(path).map_err(|error| why(&error))?;
            // SAFETY: `getuid` takes nothing, touches no memory and cannot fail.
            let mine = found.uid() == unsafe { libc::getuid() };
            if found.is_dir() && mine && found.permissions().mode() & 0o077 == 0 {
                Ok(())
            } else {
                Err(format!("{} is not a folder that only this user can open", path.display()))
            }
        }
        Err(error) => Err(why(&error)),
    }
}

/// A picture made no wider than `widest` pixels, in its own proportion. One that cannot be made smaller is left as it is.
fn shrink(path: &Path, widest: u32) {
    let Some((width, height)) = png_header(path) else {
        return;
    };
    if width > widest {
        let high = (u64::from(height) * u64::from(widest) / u64::from(width)).max(1) as u32;
        let _ = platform::resize(path, widest, high);
    }
}

/// A picture made no longer than `side` pixels on its longest side, in its own proportion. One that cannot be made smaller is left as it
/// is, and `checked_picture` refuses it.
fn fit_side(path: &Path, side: u32) {
    let Some((width, height)) = png_header(path) else {
        return;
    };
    let longest = width.max(height);
    if longest > side {
        let scaled = |part: u32| (u64::from(part) * u64::from(side) / u64::from(longest)).max(1) as u32;
        let _ = platform::resize(path, scaled(width), scaled(height));
    }
}

/// The bytes of the PNG in `file`, once `shrink` has made it no longer than `side` pixels on its longest side and, if it is still heavier than `bytes`, smaller by a quarter at a time down
/// to a side that still says something: or why that cannot be done. The file is the caller's to take away, and nothing that is said of a failure names it.
fn fit_png(file: &Path, side: u32, bytes: u64, wanted: &dyn Fn() -> bool, mut shrink: impl FnMut(&Path, u32)) -> Result<Vec<u8>, String> {
    let mut longest = side;
    loop {
        if !wanted() {
            return Err("The capture was interrupted".into());
        }
        shrink(file, longest);
        if !wanted() {
            return Err("The capture was interrupted".into());
        }
        let png = read_png(file).map_err(|_| "the picture could not be read".to_string())?;
        if png.len() as u64 <= bytes {
            return Ok(png);
        }
        let next = longest - longest / 4;
        if next < SCREEN_LEAST_SIDE || next >= longest {
            return Err(format!("the picture cannot be made as light as {bytes} bytes"));
        }
        longest = next;
    }
}

/// A file that is taken away when it goes out of scope, however that comes about: a picture of a screen, or of a window as bytes, is never left in the folder.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The bytes of a picture file, unless it is far larger than a picture of a screen can be: a fault of the tool that wrote it is not to fill
/// the memory.
fn read_png(path: &Path) -> Result<Vec<u8>, String> {
    let why = |error: std::io::Error| crate::io_words::why_at(path, &error);
    if std::fs::metadata(path).map_err(why)?.len() > SCREEN_MOST_READ {
        return Err("the picture of the screen is far too large".to_string());
    }
    std::fs::read(path).map_err(why)
}

/// Whether secure keyboard input is on: a program that takes a password asks the system for it, so that no other program can read the keys,
/// and the system says whether any has it (this one included). Only the flag is read.
#[cfg(not(any(test, test_support)))]
fn system_secure_input() -> Option<bool> {
    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn IsSecureEventInputEnabled() -> u8;
    }
    // SAFETY: `IsSecureEventInputEnabled` takes no arguments, touches no memory and returns a `Boolean` (an unsigned byte).
    Some(unsafe { IsSecureEventInputEnabled() } != 0)
}

/// The tests never read the system's flag: what it says is not theirs to know, and the fixture answers for it.
#[cfg(any(test, test_support))]
fn system_secure_input() -> Option<bool> {
    None
}

/// The screens that are on, as the system lists them: where each is in the points of the windows and how many pixels make a point on
/// it (its pixel width over its width in points). A screen whose mode cannot be read has the scale 0, which is "not known".
fn read_displays() -> Result<Vec<Display>, String> {
    use core_graphics::display::CGDisplay;
    let ids = CGDisplay::active_displays().map_err(|code| format!("the system does not list the screens ({code})"))?;
    Ok(ids
        .into_iter()
        .map(|id| {
            let screen = CGDisplay::new(id);
            let bounds = screen.bounds();
            let scale = screen
                .display_mode()
                .filter(|mode| mode.width() > 0)
                .map_or(0.0, |mode| mode.pixel_width() as f64 / mode.width() as f64);
            Display { id, x: bounds.origin.x, y: bounds.origin.y, width: bounds.size.width, height: bounds.size.height, scale }
        })
        .collect())
}

/// When a process began, in microseconds since 1970, as the kernel keeps it: what tells a pid from the process that had it before. The list of windows that the person chooses in asks it too
/// (`window_capture::Mac`), so that what a list noted and what is read here at the press are one measure.
pub fn process_started(pid: i32) -> Option<u64> {
    if pid <= 0 {
        return None;
    }
    // SAFETY: `info` is plain data, zero-filled, and the size passed is its own; `proc_pidinfo` writes at most that many bytes and says
    // how many it wrote, which is checked before anything in it is read.
    let (info, whole) = unsafe {
        let mut info: libc::proc_bsdinfo = std::mem::zeroed();
        let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
        let wrote = libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), size);
        (info, wrote == size)
    };
    (whole && info.pbi_start_tvsec > 0).then(|| info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    mod chosen;
    mod covered;
    mod display;
    mod given_up;
    mod handoff;
    mod initial_tree;
    mod entry;
    mod making;
    mod moved;
    mod window;

    /// The names and words of the fixture are made up: no window, name or text of a person is in any of it.
    const FIXTURE_PID: i32 = 7001;
    const FIXTURE_WINDOW: u32 = 41;
    /// When the made-up process began (the 14th of November 2023), in microseconds since 1970.
    const FIXTURE_STARTED: u64 = 1_700_000_000_000_000;
    /// The agent that a made-up person shows the screen to.
    const RECIPIENT: &str = "recipient-1";

    /// A change of the made-up app that a test lets happen at a moment of its choosing.
    type Change = Box<dyn FnOnce(&mut Fixture) + Send>;

    /// A window of an app that does not exist, with a small form in it, and a record of what was done to it.
    struct Fixture {
        own_pid: i32,
        control: bool,
        windows: Vec<Window>,
        started: HashMap<i32, u64>,
        trees: HashMap<u32, Vec<AxNode>>,
        pressed: Vec<(u32, Vec<usize>)>,
        log: Vec<String>,
        clock: u64,
        trees_read: std::cell::Cell<usize>,
        /// The app that has the keyboard (`None`: the system cannot say).
        front: Option<Front>,
        sibling_focused: bool,
        displays: Vec<Display>,
        windows_read: std::cell::Cell<usize>,
        displays_read: std::cell::Cell<usize>,
        /// From this read of the windows on, the window is 30 points further right: a person who moved it while a look was being taken.
        window_moves_at: std::cell::Cell<Option<usize>>,
        /// From this read of the screens on, the screen is at another scale.
        displays_change_at: std::cell::Cell<Option<usize>>,
        /// Whether macOS has let this record the screen.
        record: bool,
        /// A folder of the test's own for the pictures, and how many pictures were asked for.
        pictures_in: PathBuf,
        pictures_taken: usize,
        /// How often the folder of the pictures was asked for, and whether someone else has taken its name since.
        picture_dirs_asked: usize,
        picture_dir_taken: bool,
        /// A lease whose person takes the mouse while a picture is being made.
        takes_over: Option<Arc<Interlock>>,
        /// A lease whose person takes the mouse as the app is asked who has the keyboard: the last thing read before an action.
        takes_over_at_front: Option<Arc<Interlock>>,
        /// A lease whose person takes everything back while the press that is about to be made is being written down.
        takes_back_at_note: Option<Arc<Interlock>>,
        /// The windows whose tree was read, and the ones that were pictured, in order: nothing may be read or pictured but the approved one.
        read_ids: std::cell::RefCell<Vec<u32>>,
        pictured_ids: Vec<u32>,
        /// The windows whose app was asked to come in front, in order: nothing may be asked for but the approved one.
        forwarded: Vec<u32>,
        /// Why the platform cannot bring an app in front, when it cannot, and whether an app that is asked does take the keyboard (the system may let an app stay behind).
        forward_fails: Option<String>,
        forward_gives_the_keyboard: bool,
        /// A lease whose person takes everything back while the app is being asked to come in front.
        takes_back_at_forward: Option<Arc<Interlock>>,
        /// Whether listening to the keyboard and the mouse can be started, whether it goes on, and how often it was started and stopped.
        watch_works: bool,
        watching: std::cell::Cell<bool>,
        watches: std::cell::Cell<usize>,
        unwatches: std::cell::Cell<usize>,
        /// Whether the app names its windows by number (`AXWindowNumber`); when it does not, the platform finds one by title and place.
        ax_numbers: bool,
        /// What was really pressed: the window whose tree was walked, and the kind and the name of the element that stood at the end of the path.
        reply_lost: bool,
        after_delivery: Option<Change>,
        pressed_objects: Vec<(u32, String, String)>,
        /// A change in the app that comes after the last check and before the press, which is when the platform walks the path again.
        after_the_last_check: Option<Change>,
        /// A change at the next wait between tree reads.
        during_first_look: Option<Change>,
        /// What happens inside the next press, while the platform has the window and walks the path to the element, before it asks whether that is what was meant: the last moment
        /// there is for a person's hands (or a pause from the controller) to come in.
        while_the_path_is_walked: Option<Change>,
        /// A change that comes while a picture of a window is being made: a window closed, moved, resized or given to another process under it.
        while_pictured: Option<Change>,
        /// What the system says of secure keyboard input (`None`: it cannot be told), and, once, from which read of it on it is on: a person
        /// who began to type a password while a picture of the screen was being made.
        secure: Option<bool>,
        secure_reads: std::cell::Cell<usize>,
        secure_on_at: std::cell::Cell<Option<usize>>,
        /// A change that comes at the nth look at secure keyboard input (counted from the first), once: what a person does right as a picture is about to be given.
        at_secure_read: std::cell::RefCell<Option<(usize, Box<dyn FnOnce() + Send>)>>,
        /// The screens that were pictured, in order, and the bytes that the last picture of one was made of.
        pictured_screens: Vec<u32>,
        last_png: Option<Vec<u8>>,
        /// What the picture of a screen is made of: its weight in bytes (a header and then made-up pixels), and whether the platform keeps to
        /// the bound it was given (a fault of it, when it does not).
        png_weight: usize,
        png_ignores_bounds: bool,
        /// Why the platform cannot picture a screen, or a window as bytes, when it cannot.
        capture_fails: Option<String>,
        /// A change that comes while a picture of a screen is being made, after the screen and the keyboard were looked at and before the
        /// picture is given: the person takes their yes back, say.
        during_capture: Option<Change>,
        /// The folder in which a real program of the test's own (`capture::STAND_IN`: it writes part of a picture and then takes its time) is the picture tool, in place of the made-up
        /// pictures, and what it left when the picture was over: whether it was run, whether its process was gone and whether its file was, seen before the adapter was given back.
        stand_in_in: Option<PathBuf>,
        stand_in_left: Option<capture::Left>,
    }

    /// Gives each fixture a folder of its own for pictures.
    static FOLDERS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.pictures_in);
        }
    }

    /// Moves the places of elements to the right.
    fn shift(nodes: &mut [AxNode], dx: f64) {
        for node in nodes {
            node.frame = node.frame.map(|(x, y, width, height)| (x + dx, y, width, height));
            shift(&mut node.children, dx);
        }
    }

    fn node(role: &str, title: &str, at: (f64, f64, f64, f64)) -> AxNode {
        AxNode { role: role.into(), title: title.into(), enabled: Some(true), frame: Some(at), ..AxNode::default() }
    }

    fn button(title: &str, at: (f64, f64, f64, f64)) -> AxNode {
        AxNode { can_press: true, ..node("AXButton", title, at) }
    }

    fn form() -> Vec<AxNode> {
        let mut secret = node("AXSecureTextField", "Passphrase", (120.0, 190.0, 200.0, 24.0));
        secret.value = Some("fixture-secret-value".into());
        let mut name = node("AXTextField", "Name", (120.0, 150.0, 200.0, 24.0));
        name.value = Some("Fixture Person".into());
        vec![AxNode {
            children: vec![
                node("AXStaticText", "Fixture form", (110.0, 110.0, 300.0, 20.0)),
                name,
                secret,
                button("Save", (120.0, 240.0, 80.0, 28.0)),
                AxNode { enabled: Some(false), ..button("Remove", (220.0, 240.0, 80.0, 28.0)) },
                button("More", (320.0, 240.0, 80.0, 28.0)),
                button("More", (420.0, 240.0, 80.0, 28.0)),
            ],
            ..node("AXGroup", "", (100.0, 100.0, 420.0, 200.0))
        }]
    }

    impl Fixture {
        fn new() -> Fixture {
            let window = Window {
                id: FIXTURE_WINDOW,
                pid: FIXTURE_PID,
                app: "Fixture App".into(),
                title: "Fixture Window".into(),
                layer: 0,
                alpha: 1.0,
                x: 100.0,
                y: 80.0,
                width: 600.0,
                height: 400.0,
            };
            Fixture {
                own_pid: 4242,
                control: true,
                windows: vec![window],
                started: HashMap::from([(FIXTURE_PID, FIXTURE_STARTED)]),
                trees: HashMap::from([(FIXTURE_WINDOW, form())]),
                pressed: Vec::new(),
                log: Vec::new(),
                clock: 1_000,
                trees_read: std::cell::Cell::new(0),
                sibling_focused: false,
                front: Some(Front { name: "Fixture App".into(), bundle: None, pid: Some(FIXTURE_PID) }),
                displays: vec![Display { id: 1, x: 0.0, y: 0.0, width: 1440.0, height: 900.0, scale: 2.0 }],
                windows_read: std::cell::Cell::new(0),
                displays_read: std::cell::Cell::new(0),
                window_moves_at: std::cell::Cell::new(None),
                displays_change_at: std::cell::Cell::new(None),
                record: true,
                pictures_in: std::env::temp_dir().join(format!(
                    "cursio-attended-test-{}-{}",
                    std::process::id(),
                    FOLDERS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                )),
                pictures_taken: 0,
                picture_dirs_asked: 0,
                picture_dir_taken: false,
                takes_over: None,
                takes_over_at_front: None,
                takes_back_at_note: None,
                read_ids: std::cell::RefCell::new(Vec::new()),
                pictured_ids: Vec::new(),
                forwarded: Vec::new(),
                forward_fails: None,
                forward_gives_the_keyboard: true,
                takes_back_at_forward: None,
                watch_works: true,
                watching: std::cell::Cell::new(false),
                watches: std::cell::Cell::new(0),
                unwatches: std::cell::Cell::new(0),
                ax_numbers: true,
                reply_lost: false,
                after_delivery: None,
                pressed_objects: Vec::new(),
                after_the_last_check: None,
                during_first_look: None,
                while_the_path_is_walked: None,
                while_pictured: None,
                secure: Some(false),
                secure_reads: std::cell::Cell::new(0),
                secure_on_at: std::cell::Cell::new(None),
                at_secure_read: std::cell::RefCell::new(None),
                pictured_screens: Vec::new(),
                last_png: None,
                png_weight: 2_000,
                png_ignores_bounds: false,
                capture_fails: None,
                during_capture: None,
                stand_in_in: None,
                stand_in_left: None,
            }
        }

        /// The picture into `out` that the stand-in tool is run for, a real child process that is given up when `wanted` says no: it never ends by itself, so what comes of it is a failure, whose
        /// words are given back, and what it left is kept for the test (`stand_in_left`).
        fn run_the_stand_in(&mut self, out: &Path, wanted: &dyn Fn() -> bool) -> String {
            let (made, left) = capture::make_with_the_stand_in(out, wanted);
            self.stand_in_left = Some(left);
            match made {
                Ok(()) => "the stand-in tool made a picture, which it never does".to_string(),
                Err(failed) => failed.words("the picture"),
            }
        }

        /// The picture of a screen that the platform makes: made-up pixels, as wide as the screen is in pixels and no longer than `side` on
        /// its longest side, and as light as `bytes` allows unless the fixture is told to break the bounds. Only the header says anything
        /// of what it is of; it is a made-up picture and shows nothing of a real screen.
        fn screen_png(&self, display: &Display, side: u32, bytes: u64) -> Result<Vec<u8>, String> {
            let (wide, high) = ((display.width * display.scale).round() as u32, (display.height * display.scale).round() as u32);
            let (wide, high) = if self.png_ignores_bounds || wide.max(high) <= side {
                (wide, high)
            } else {
                let to = |part: u32| (u64::from(part) * u64::from(side) / u64::from(wide.max(high))).max(1) as u32;
                (to(wide), to(high))
            };
            if !self.png_ignores_bounds && self.png_weight as u64 > bytes {
                return Err(format!("the screen {} cannot be pictured as light as {bytes} bytes", display.id));
            }
            let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
            png.extend_from_slice(&wide.to_be_bytes());
            png.extend_from_slice(&high.to_be_bytes());
            png.extend_from_slice(&[8, 6, 0, 0, 0]);
            png.extend(b"made-up pixels ".iter().copied().cycle().take(self.png_weight.saturating_sub(png.len())));
            Ok(png)
        }

        /// A PNG that is only a header: all that is read of a picture is its size.
        fn write_picture(&mut self, out: &Path, width: u32, height: u32) -> Result<(), String> {
            self.pictures_taken += 1;
            if let Some(interlock) = &self.takes_over {
                interlock.pause(Why::Manual);
            }
            let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
            png.extend_from_slice(&width.to_be_bytes());
            png.extend_from_slice(&height.to_be_bytes());
            png.extend_from_slice(&[8, 6, 0, 0, 0]);
            std::fs::write(out, png).map_err(|error| error.to_string())
        }

        /// Counts a read and says whether the change that is set to come with the `at`-th read is due.
        fn due(count: &std::cell::Cell<usize>, at: &std::cell::Cell<Option<usize>>) -> bool {
            count.set(count.get() + 1);
            at.get().is_some_and(|nth| count.get() >= nth)
        }

        /// A person drags the window to the right: its elements go with it.
        fn move_window(&mut self, id: u32, dx: f64) {
            self.windows.iter_mut().filter(|window| window.id == id).for_each(|window| window.x += dx);
            if let Some(tree) = self.trees.get_mut(&id) {
                shift(tree, dx);
            }
        }

        /// The window is put in front of the others and its app is given the keyboard: what a person does before an agent works on it.
        fn bring_to_front(&mut self, id: u32) {
            let at = self.windows.iter().position(|window| window.id == id).expect("a window of the fixture");
            let window = self.windows.remove(at);
            self.front = Some(Front { name: window.app.clone(), bundle: None, pid: Some(window.pid) });
            self.windows.insert(0, window);
        }

        /// A window of another app, in front of the others, with the place and the glass (alpha) that the test gives it.
        fn put_in_front(&mut self, id: u32, at: (f64, f64, f64, f64), alpha: f64) {
            let first = self.windows[0].clone();
            let (x, y, width, height) = at;
            let cover = Window { id, pid: 8000 + id as i32, app: "Cover App".into(), title: String::new(), alpha, x, y, width, height, ..first };
            self.windows.insert(0, cover);
        }

        /// Another window of the same app (the same process) with the same form, under the title that the test gives it and `x` points to
        /// the right of the first.
        fn add_window_of_the_app(&mut self, id: u32, title: &str, x: f64) {
            let first = self.windows[0].clone();
            self.windows.push(Window { id, title: title.into(), x: first.x + x, ..first });
            let mut tree = form();
            shift(&mut tree, x);
            self.trees.insert(id, tree);
        }

        /// The window of the app that the platform takes for `asked` when it is asked for one: the one that has its number where the app gives
        /// numbers, else the nearest by title and place, and always some window when the app has any, since it has no way of saying that the
        /// one asked for is gone (`find_ax_window` takes the best of what is left, whatever it scores).
        fn ax_window(&self, asked: &Window) -> Option<Window> {
            let of_the_app: Vec<&Window> = self.windows.iter().filter(|one| one.pid == asked.pid).collect();
            if self.ax_numbers
                && let Some(exact) = of_the_app.iter().find(|one| one.id == asked.id)
            {
                return Some((*exact).clone());
            }
            let near = |a: f64, b: f64| (a - b).abs() <= 2.0;
            let score = |one: &Window| {
                u32::from(!asked.title.is_empty() && one.title == asked.title) * 4
                    + u32::from(near(one.x, asked.x) && near(one.y, asked.y)) * 3
                    + u32::from(near(one.width, asked.width) && near(one.height, asked.height)) * 2
            };
            let mut best: Option<(u32, &Window)> = None;
            for one in of_the_app {
                if best.is_none_or(|(most, _)| score(one) > most) {
                    best = Some((score(one), one));
                }
            }
            best.map(|(_, one)| one.clone())
        }

        /// Another made-up window with the same form, of another process (a rebuilt app, say), put behind the first.
        fn add_window(&mut self, id: u32, pid: i32, started: u64) {
            let first = self.windows[0].clone();
            self.windows.push(Window { id, pid, ..first });
            self.started.insert(pid, started);
            self.trees.insert(id, form());
        }
    }

    /// The token of the fixture window as the host gets it.
    fn fixture_token() -> String {
        format!("w1.{FIXTURE_WINDOW}.{FIXTURE_PID}.{FIXTURE_STARTED}")
    }

    impl Mac for Fixture {
        fn own_pid(&self) -> i32 {
            self.own_pid
        }
        fn can_control(&self) -> bool {
            self.control
        }
        fn windows(&self) -> Result<Vec<Window>, String> {
            let mut windows = self.windows.clone();
            if Fixture::due(&self.windows_read, &self.window_moves_at) {
                windows.iter_mut().filter(|window| window.id == FIXTURE_WINDOW).for_each(|window| window.x += 30.0);
            }
            Ok(windows)
        }
        fn front(&self) -> Option<Front> {
            if let Some(interlock) = &self.takes_over_at_front {
                interlock.pause(Why::Manual);
            }
            self.front.clone()
        }
        fn window_focused(&self, _window: &Window) -> bool {
            !self.sibling_focused
        }
        fn bring_forward(&mut self, window: &Window, wanted: &dyn Fn() -> bool) -> Result<(), String> {
            self.forwarded.push(window.id);
            if let Some(why) = &self.forward_fails {
                return Err(why.clone());
            }
            if let Some(interlock) = &self.takes_back_at_forward {
                interlock.revoke();
            }
            if wanted() && self.forward_gives_the_keyboard {
                self.bring_to_front(window.id);
            }
            Ok(())
        }
        fn displays(&self) -> Result<Vec<Display>, String> {
            let mut displays = self.displays.clone();
            if Fixture::due(&self.displays_read, &self.displays_change_at) {
                displays.iter_mut().for_each(|display| display.scale = 1.0);
            }
            Ok(displays)
        }
        fn started(&self, pid: i32) -> Option<u64> {
            self.started.get(&pid).copied()
        }
        fn settle_window_controls(&mut self, _delayed: bool, _: &Interlock, _: u64) {
            if let Some(change) = self.during_first_look.take() { change(self); }
        }
        fn tree(&self, window: &Window, _depth: usize) -> Result<Vec<AxNode>, String> {
            self.trees_read.set(self.trees_read.get() + 1);
            self.read_ids.borrow_mut().push(window.id);
            self.trees.get(&window.id).cloned().ok_or_else(|| "no accessible windows".to_string())
        }
        fn scroll(&mut self, window: &Window, path: &[usize], original: &AxNode, lines: i64,
            authorized: &dyn Fn(&Self, bool) -> bool, current: &dyn Fn(&Self) -> bool) -> field::Delivery {
            if let Some(change) = self.while_the_path_is_walked.take() { change(self) }
            let boundary = std::cell::RefCell::new(self);
            scroll::run(lines, |after| {
                let mac = boundary.borrow();
                if !authorized(&**mac, after) || !current(&**mac) { return None }
                let area = node_at(mac.trees.get(&window.id)?, path)?;
                if !scroll::same_area(original, area) { return None }
                let value = match &area.value { Some(v) => v.parse().ok()?, None => 0. };
                Some((window.id, scroll::Position { min: -100., max: 100., value }))
            }, |_, down| {
                let mut mac = boundary.borrow_mut();
                let mut children = mac.trees.get_mut(&window.id).unwrap();
                for (depth, &index) in path.iter().enumerate() {
                    let area = &mut children[index];
                    if depth + 1 == path.len() {
                        let before = area.value.as_ref().map_or(0, |v| v.parse::<i64>().unwrap());
                        area.value = Some((before + if down { 1 } else { -1 }).to_string());
                        break;
                    }
                    children = &mut area.children;
                }
                if let Some(change) = mac.after_delivery.take() { change(&mut **mac) }
                !mac.reply_lost
            })
        }
        fn replace_field(&mut self, window: &Window, path: &[usize], original: &AxNode, text: &str,
            authorized: &dyn Fn(&Self, bool) -> bool, current: &dyn Fn(&Self) -> bool) -> field::Delivery {
            if let Some(change) = self.while_the_path_is_walked.take() { change(self) }
            if !authorized(self, false) || !current(self) { return field::Delivery::Blocked }
            let Some(roots) = self.trees.get_mut(&window.id) else { return field::Delivery::Blocked };
            let mut children = roots;
            for (depth, &index) in path.iter().enumerate() {
                let Some(node) = children.get_mut(index) else { return field::Delivery::Blocked };
                if depth + 1 == path.len() {
                    if !original.value.as_deref().is_some_and(|old| field::matches(original, node, old)) {
                        return field::Delivery::Blocked;
                    }
                    node.value = Some(text.into());
                    break;
                }
                children = &mut node.children;
            }
            if let Some(change) = self.after_delivery.take() { change(self) }
            if !self.reply_lost && authorized(self, true) && current(self) { field::Delivery::Verified } else { field::Delivery::Unconfirmed }
        }
        fn press(&mut self, window: &Window, path: &[usize], meant: &dyn Fn(&Self, &Found) -> bool) -> Result<Pressed, String> {
            // As the platform does it: the window is found again, the path is walked in it, what stands at its end is shown to `meant`, and if that
            // says yes it is pressed. The walk is the slow part, and what a person or the controller does in it comes before `meant`.
            if let Some(change) = self.while_the_path_is_walked.take() {
                change(self);
            }
            let at = self.ax_window(window).ok_or_else(|| format!("{} has no accessible windows", window.app))?;
            let node = self.trees.get(&at.id).and_then(|roots| node_at(roots, path)).ok_or_else(|| "the element is stale".to_string())?;
            let found = Found {
                window_number: self.ax_numbers.then_some(i64::from(at.id)),
                window_frame: Some((at.x, at.y, at.width, at.height)),
                element: AxNode {
                    role: node.role.clone(),
                    subrole: node.subrole.clone(),
                    title: node.title.clone(),
                    description: node.description.clone(),
                    frame: node.frame,
                    ..AxNode::default()
                },
            };
            if !self.control || !meant(self, &found) {
                return Ok(Pressed::Another);
            }
            if !node.can_press {
                return Err("AXPress failed".to_string());
            }
            let object = (at.id, node.role.clone(), node.label());
            self.pressed.push((window.id, path.to_vec()));
            self.pressed_objects.push(object);
            if let Some(change) = self.after_delivery.take() {
                change(self);
            }
            if self.reply_lost {
                return Err("AX reply lost".into());
            }
            Ok(Pressed::Done)
        }
        fn can_record(&self) -> bool {
            self.record
        }
        fn picture_dir(&mut self) -> Result<PathBuf, String> {
            self.picture_dirs_asked += 1;
            if self.picture_dir_taken {
                return Err(format!("{} is not a folder that only this user can open", self.pictures_in.display()));
            }
            std::fs::create_dir_all(&self.pictures_in).map_err(|error| error.to_string())?;
            Ok(self.pictures_in.clone())
        }
        fn window_picture(&mut self, window: &Window, out: &Path, widest: u32, wanted: &dyn Fn() -> bool) -> Result<(), String> {
            self.pictured_ids.push(window.id);
            if let Some(change) = self.while_pictured.take() {
                change(self);
            }
            // The system gives no picture of a number that no window has.
            if !self.windows.iter().any(|one| one.id == window.id) {
                self.pictures_taken += 1;
                return Err(format!("the window {} could not be pictured", window.id));
            }
            if self.stand_in_in.is_some() {
                return Err(self.run_the_stand_in(out, wanted));
            }
            let wide = (window.width.round() as u32).min(widest);
            self.write_picture(out, wide, (window.height * f64::from(wide) / window.width).round() as u32)
        }
        fn window_png(&mut self, window: &Window, side: u32, bytes: u64, wanted: &dyn Fn() -> bool) -> Result<Vec<u8>, String> {
            self.pictures_taken += 1;
            self.pictured_ids.push(window.id);
            if let Some(interlock) = &self.takes_over {
                interlock.pause(Why::Manual);
            }
            if let Some(change) = self.while_pictured.take() {
                change(self);
            }
            // The system gives no picture of a number that no window has, and it keeps to the bound or says that it cannot: a made-up picture of the window
            // is as large in pixels as the window is in points on the first screen, as a screen of that size would be.
            if !self.windows.iter().any(|one| one.id == window.id) {
                return Err("the window could not be pictured".to_string());
            }
            if let Some(folder) = self.stand_in_in.clone() {
                return Err(self.run_the_stand_in(&folder.join("window.png"), wanted));
            }
            if let Some(why) = &self.capture_fails {
                return Err(why.clone());
            }
            let scale = self.displays.first().map_or(1.0, |display| display.scale);
            let as_a_screen = Display { id: window.id, x: window.x, y: window.y, width: window.width, height: window.height, scale };
            let png = self.screen_png(&as_a_screen, side, bytes)?;
            self.last_png = Some(png.clone());
            Ok(png)
        }
        fn display_png(&mut self, display: &Display, side: u32, bytes: u64, wanted: &dyn Fn() -> bool) -> Result<Vec<u8>, String> {
            self.pictures_taken += 1;
            self.pictured_screens.push(display.id);
            if let Some(interlock) = &self.takes_over {
                interlock.pause(Why::Manual);
            }
            if let Some(change) = self.during_capture.take() {
                change(self);
            }
            if let Some(folder) = self.stand_in_in.clone() {
                return Err(self.run_the_stand_in(&folder.join("screen.png"), wanted));
            }
            if let Some(why) = &self.capture_fails {
                return Err(why.clone());
            }
            let png = self.screen_png(display, side, bytes)?;
            self.last_png = Some(png.clone());
            Ok(png)
        }
        fn secure_input(&self) -> Option<bool> {
            self.secure_reads.set(self.secure_reads.get() + 1);
            let due = self.at_secure_read.borrow().as_ref().is_some_and(|(nth, _)| self.secure_reads.get() >= *nth);
            if due && let Some((_, change)) = self.at_secure_read.borrow_mut().take() {
                change();
            }
            if self.secure.is_some() && self.secure_on_at.get().is_some_and(|nth| self.secure_reads.get() >= nth) {
                return Some(true);
            }
            self.secure
        }
        fn can_watch(&self) -> bool {
            self.watch_works
        }
        fn watch(&self, _: &Arc<Interlock>, _: u64) -> Result<(), String> {
            if !self.watch_works {
                return Err("the fixture lets nothing be listened to".to_string());
            }
            self.watches.set(self.watches.get() + 1);
            self.watching.set(true);
            Ok(())
        }
        fn unwatch(&self) {
            self.unwatches.set(self.unwatches.get() + 1);
            self.watching.set(false);
        }
        fn watching(&self) -> bool {
            self.watching.get()
        }
        fn note(&mut self, what: &str) {
            if what.starts_with("attended press")
                && let Some(interlock) = &self.takes_back_at_note
            {
                interlock.revoke();
            }
            if what.starts_with("attended press")
                && let Some(change) = self.after_the_last_check.take()
            {
                change(self);
            }
            self.log.push(what.to_string());
        }
        fn now_ms(&self) -> u64 {
            self.clock
        }
    }

    /// A session with a lease on the fixture window, and what the host holds of it.
    struct Rig {
        session: Session,
        fixture: Fixture,
        bound: Bound,
    }

    fn grant(bound: &Bound, acts: bool) -> Grant {
        Grant {
            thread: "thread-1".into(),
            lease: "lease-1".into(),
            target: Target::Window { window: bound.window.clone(), generation: bound.generation.clone() },
            acts,
            seconds: 600,
        }
    }

    impl Rig {
        fn armed(acts: bool) -> Rig {
            let mut fixture = Fixture::new();
            let mut session = Session::new(Arc::new(Interlock::new()));
            let bound = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect("the fixture window is there");
            arm_in(&mut session, &mut fixture, grant(&bound, acts)).expect("armed");
            Rig { session, fixture, bound }
        }

        /// A session with a lease on the fixture's screen, to be looked at.
        fn on_screen() -> Rig {
            let mut fixture = Fixture::new();
            let mut session = Session::new(Arc::new(Interlock::new()));
            let bound = bind_display_in(&fixture, 1).expect("the fixture screen is there");
            let target = Target::Display { display: bound.window.clone(), generation: bound.generation.clone() };
            let grant = Grant { thread: "thread-1".into(), lease: "lease-1".into(), target, acts: false, seconds: 600 };
            arm_in(&mut session, &mut fixture, grant).expect("armed");
            Rig { session, fixture, bound }
        }

        /// The person is warned, shown the screen, and says yes to showing it to the agent, as the host does it: the lease is for this Thread, and
        /// the yes is for this lease.
        fn agree(&mut self) {
            let peek = peek_in(&mut self.session, &mut self.fixture, 1, true).expect("the person was shown the screen");
            let yes = ScreenYes { peek: peek.id, thread: "thread-1".into(), lease: "lease-1".into(), recipient: RECIPIENT.into() };
            confirm_in(&mut self.session, &self.fixture, yes).expect("the person said yes");
        }

        /// A lease on the fixture's screen with the person's yes to showing it to the agent, and nothing counted of how it was got.
        fn on_shown_screen() -> Rig {
            let mut rig = Rig::on_screen();
            rig.agree();
            rig.fixture.pictures_taken = 0;
            rig.fixture.pictured_screens.clear();
            rig.fixture.last_png = None;
            rig.fixture.displays_read.set(0);
            rig.fixture.secure_reads.set(0);
            rig
        }

        /// The context of a request as the host writes it, with what the agent said beside it. A look at a screen says which agent it is for, as the
        /// host writes it too (`"recipient": null` makes one that does not).
        fn request(&self, op: &str, rest: Value) -> Value {
            let mut request = json!({
                "v": 1, "op": op, "thread": "thread-1", "lease": "lease-1",
                "window": self.bound.window, "generation": self.bound.generation,
            });
            if let (Some(into), Some(from)) = (request.as_object_mut(), rest.as_object()) {
                into.extend(from.clone());
            }
            if let Some(object) = request.as_object_mut() {
                if op == "preview" && object.get("scope") == Some(&json!("display")) {
                    object.entry("recipient").or_insert_with(|| json!(RECIPIENT));
                }
                if object.get("recipient").is_some_and(Value::is_null) {
                    object.remove("recipient");
                }
            }
            request
        }

        fn ask(&mut self, request: Value) -> Value {
            handle_in(&mut self.session, &mut self.fixture, &request)
        }

        /// The `frame` of a look at the window, as an agent would get it.
        fn frame(&mut self) -> String {
            let request = self.request("preview", json!({}));
            let reply = self.ask(request);
            assert_eq!(reply["ok"], true, "{reply}");
            reply["evidence"]["frame"].as_str().expect("a frame").to_string()
        }

        fn act(&mut self, selector: Value) -> Value {
            let frame = self.frame();
            let request = self.request("act", json!({ "frame": frame, "selector": selector, "action": "press" }));
            self.ask(request)
        }

        /// The `frame` of a look at the screen, as an agent would get it.
        fn screen_frame(&mut self) -> String {
            let request = self.request("preview", json!({ "scope": "display" }));
            let reply = self.ask(request);
            assert_eq!(reply["ok"], true, "{reply}");
            reply["evidence"]["frame"].as_str().expect("a frame").to_string()
        }

        /// The second ask: a picture of the look whose `frame` the agent holds, with the size and weight it can take (`true` for none named).
        fn screen_picture(&mut self, frame: &str, bound: Value) -> Value {
            let request = self.request("preview", json!({ "scope": "display", "frame": frame, "image": bound }));
            self.ask(request)
        }

        /// A show of the element `selector` names, on the look that has just been taken: the frame the agent would have to point with.
        fn show(&mut self, selector: Value) -> Value {
            let frame = self.frame();
            let request = self.request("show", json!({ "frame": frame, "selector": selector }));
            self.ask(request)
        }
    }

    /// The adapter over the made-up window, with a session of its own and a lock on the person's hands of its own (not the app's): for the tests of whatever is joined to the adapter,
    /// so that they ask the adapter as the app does, and hear the keys as its tap does, with no real window, key, screen or session of the app anywhere in it.
    pub struct Stage {
        run: Mutex<(Session, Fixture)>,
        interlock: Arc<Interlock>,
        takeover: Arc<Mutex<Takeover>>,
        /// Every request the door was given, as the host wrote it.
        asked: Mutex<Vec<Value>>,
        /// The person's yes, which the host takes back without waiting for a request that is being served.
        consent: Consent,
        /// The window that the person chose, which the host notes without waiting for a request that is being served.
        choice: Choice,
    }

    /// What a person's hands do at the moment that a test chooses, heard by the takeover as the tap hears them.
    #[derive(Clone, Copy, Debug)]
    pub enum Hands {
        /// A mouse button goes down.
        Click,
        /// Esc, and Esc again soon after.
        EscapeTwice,
    }

    /// The change that makes `hands` come in, as the tap hears them, for a hook that runs inside the press. The lease has been running for longer than the grace in which the first
    /// inputs of a yes are not judged.
    fn the_hands(takeover: &Arc<Mutex<Takeover>>, interlock: &Arc<Interlock>, hands: Hands) -> Change {
        let (takeover, interlock) = (takeover.clone(), interlock.clone());
        Box::new(move |fixture: &mut Fixture| {
            fixture.clock += GRACE_MS + 1;
            let mut takeover = takeover.lock().unwrap_or_else(PoisonError::into_inner);
            let key = Input { kind: Kind::KeyDown, from_pid: 0, mark: 0, key: KEY_ESCAPE, moved: 0.0 };
            match hands {
                Hands::Click => {
                    takeover.hear(Input { kind: Kind::Press, key: 0, ..key }, fixture.clock, &interlock);
                }
                Hands::EscapeTwice => {
                    takeover.hear(key, fixture.clock, &interlock);
                    takeover.hear(key, fixture.clock + 100, &interlock);
                }
            }
        })
    }

    /// The window of the made-up app, by the number that the host picks it with.
    pub const STAGE_WINDOW: u32 = FIXTURE_WINDOW;

    /// The process behind it, as a list of windows shows it.
    pub const STAGE_PID: i32 = FIXTURE_PID;

    /// When that process began, as the made-up Mac keeps it (microseconds since 1970).
    pub const STAGE_STARTED: u64 = FIXTURE_STARTED;

    impl Stage {
        pub fn new() -> Stage {
            let interlock = Arc::new(Interlock::new());
            let fixture = Fixture::new();
            let takeover = Takeover::new(i64::from(fixture.own_pid));
            let session = Session::new(interlock.clone());
            let consent = session.consent.clone();
            let choice = session.choice.clone();
            Stage {
                run: Mutex::new((session, fixture)),
                interlock,
                takeover: Arc::new(Mutex::new(takeover)),
                asked: Mutex::new(Vec::new()),
                consent,
                choice,
            }
        }

        fn run(&self) -> MutexGuard<'_, (Session, Fixture)> {
            self.run.lock().unwrap_or_else(PoisonError::into_inner)
        }

        /// One request, served as the door of the app serves it: a pause or a stop takes its effect before it waits for the request that is being served.
        pub fn call(&self, request: &Value) -> Value {
            self.asked.lock().unwrap_or_else(PoisonError::into_inner).push(request.clone());
            let paused = take_power_away(&self.interlock, request);
            let mut run = self.run();
            let (session, fixture) = &mut *run;
            if paused {
                fixture.note("attended: paused");
            }
            guarded(session, fixture, request)
        }

        /// What was really pressed in the made-up app: the window whose tree was walked, and the kind and the name of what stood at the end of the path. It waits for a request that is being served.
        pub fn pressed(&self) -> Vec<(u32, String, String)> {
            self.run().1.pressed_objects.clone()
        }

        /// The person's hands come in during the next press: after the adapter has made its last check, while the platform finds the window and walks the path to the element, which is the
        /// slow part of a press and the last moment before it is made.
        pub fn during_the_next_press(&self, hands: Hands) {
            self.run().1.while_the_path_is_walked = Some(the_hands(&self.takeover, &self.interlock, hands));
        }

        /// The next press is held where the platform walks the path, with the adapter's session in the made-up app locked, until `go` is told or let go of. `reached` is told when the press is
        /// there: everything the adapter checks before a press is behind it, and the press itself is not made yet.
        pub fn hold_the_next_press(&self, reached: std::sync::mpsc::Sender<()>, go: std::sync::mpsc::Receiver<()>) {
            self.run().1.while_the_path_is_walked = Some(Box::new(move |_: &mut Fixture| {
                let _ = reached.send(());
                let _ = go.recv();
            }));
        }

        /// The number of the window is another process's now: the app was closed and another one opened a window that came to have the same number.
        pub fn give_the_window_number_to_another_process(&self) {
            let mut run = self.run();
            let fixture = &mut run.1;
            fixture.windows.iter_mut().filter(|window| window.id == FIXTURE_WINDOW).for_each(|window| window.pid = FIXTURE_PID + 1);
            fixture.started.insert(FIXTURE_PID + 1, FIXTURE_STARTED + 5_000_000);
            fixture.front = Some(Front { name: "Fixture App".into(), bundle: None, pid: Some(FIXTURE_PID + 1) });
        }

        /// The person's hands, heard now by the takeover as the tap hears them.
        pub fn the_person(&self, hands: Hands) {
            let mut run = self.run();
            the_hands(&self.takeover, &self.interlock, hands)(&mut run.1);
        }

        /// Another window of the made-up app, with the same form in it and so the same handles for its elements, in front of the first.
        pub fn open_another_window(&self, id: u32, title: &str) {
            let mut run = self.run();
            run.1.add_window_of_the_app(id, title, 40.0);
            run.1.bring_to_front(id);
        }

        /// What the door was given, in order.
        pub fn asked(&self) -> Vec<Value> {
            self.asked.lock().unwrap_or_else(PoisonError::into_inner).clone()
        }

        pub fn pick(&self, window: u32) -> Result<Bound, String> {
            let mut run = self.run();
            let (session, fixture) = &mut *run;
            bind_in(session, fixture, window).map_err(|why| why.words())
        }

        /// The person presses the window in the list, as the host notes it (`choose_window`): who it is now is kept for the pick that follows their yes. `listed` is the program that the
        /// list showed behind it, and when it began, as the list noted them when it was made.
        pub fn choose(&self, window: u32, listed: Option<Program>) {
            choose_in(&self.choice, &self.run().1, window, listed);
        }

        /// What a list of windows that is made now knows of the program with this pid, as the made-up Mac keeps it: the pid, and when its process began (none where the made-up Mac has no
        /// such process).
        pub fn program_now(&self, pid: i32) -> Program {
            Program { pid, started: self.run().1.started.get(&pid).copied() }
        }

        /// How many windows the host has been given words for (the number of the last creation): none for a window that was refused before anything was made for it.
        pub fn creations(&self) -> u64 {
            self.run().0.registry.last
        }

        /// The screens of the made-up Mac, as the host offers them to be lent.
        pub fn displays(&self) -> Vec<(u32, String)> {
            displays_in(&self.run().1)
        }

        pub fn pick_display(&self, display: u32) -> Result<Bound, String> {
            let run = self.run();
            self.interlock.picked(run.1.now_ms());
            let bound = bind_display_in(&run.1, display).map_err(|why| why.words());
            if bound.is_err() {
                self.interlock.forget_the_making();
            }
            bound
        }

        /// Why the screen that is lent is lost, as the host's poll asks it: it never waits for a request that is being served (a press that is held has the session), and is asked again at the
        /// next tick.
        pub fn display_lost(&self) -> Option<String> {
            let run = self.run.try_lock().ok()?;
            display_lost_in(&run.0, &run.1)
        }

        /// Why the window that is lent is lost, as the host's poll asks it: it never waits for a request that is being served, and is asked again at the next tick.
        pub fn window_lost(&self) -> Option<String> {
            let mut run = self.run.try_lock().ok()?;
            let (session, fixture) = &mut *run;
            window_lost_in(session, &*fixture)
        }

        /// The lease whose mark of a point was left behind by its window moving, and where the mark was, as the host's poll asks it: it never waits for a request that is being served.
        pub fn mark_left_behind(&self) -> Option<(String, (f64, f64, f64, f64))> {
            let run = self.run.try_lock().ok()?;
            left_behind_in(&run.0)
        }

        /// The word of `mark_left_behind` is taken in for `lease`, as the host's poll does it, and whether this call took it.
        pub fn mark_left_taken(&self, lease: &str) -> bool {
            self.run.try_lock().is_ok_and(|mut run| take_left_in(&mut run.0, lease))
        }

        /// The window is closed: its app put it away, and the system lists it no more.
        pub fn close_the_window(&self) {
            self.run().1.windows.retain(|window| window.id != FIXTURE_WINDOW);
        }

        /// The window is off the screen for a while (its app is hidden, or the person is in another Space) when `away`, and on it again when not: it is the same window, listed only while it is on the screen.
        pub fn put_the_window_away(&self, away: bool) {
            let mut run = self.run();
            run.1.windows.iter_mut().filter(|window| window.id == FIXTURE_WINDOW).for_each(|window| window.alpha = if away { 0.0 } else { 1.0 });
        }

        /// The window is called something else: a document was saved, a page was loaded. It is the same window, and the app that has it is the same.
        pub fn retitle_the_window(&self, title: &str) {
            let mut run = self.run();
            run.1.windows.iter_mut().filter(|window| window.id == FIXTURE_WINDOW).for_each(|window| window.title = title.into());
        }

        /// The number of the window is another process's now, and the app that has it is not the one that had it: what a list showed at that number is not what is there.
        pub fn give_the_window_number_to_another_app(&self, app: &str) {
            self.give_the_window_number_to_another_process();
            let mut run = self.run();
            run.1.windows.iter_mut().filter(|window| window.id == FIXTURE_WINDOW).for_each(|window| window.app = app.into());
        }

        /// Another screen is plugged in, with its left edge `x` points from the main one's (the main one is at 0, and a screen to its left is at less).
        pub fn plug_in_a_screen(&self, id: u32, x: f64) {
            self.run().1.displays.push(Display { id, x, y: 0.0, width: 2560.0, height: 1440.0, scale: 1.0 });
        }

        /// The cable of the screen `id` is pulled.
        pub fn unplug_a_screen(&self, id: u32) {
            self.run().1.displays.retain(|display| display.id != id);
        }

        /// The monitor on the cable of the screen `id` is another one, which the system numbers the same: it is another size.
        pub fn swap_a_screen_for_another(&self, id: u32) {
            for display in self.run().1.displays.iter_mut().filter(|display| display.id == id) {
                (display.width, display.height, display.scale) = (1920.0, 1080.0, 1.0);
            }
        }

        /// The person takes the permission to record the screen away.
        pub fn take_recording_away(&self) {
            self.run().1.record = false;
        }

        /// The person takes the permission to read and work other apps' windows away, or gives it back.
        pub fn take_accessibility_away(&self) {
            self.run().1.control = false;
        }

        pub fn give_accessibility_back(&self) {
            self.run().1.control = true;
        }

        /// The person takes the permission to listen to the keyboard and the mouse away: a lease that works is not armed without it.
        pub fn take_input_monitoring_away(&self) {
            self.run().1.watch_works = false;
        }

        /// Why the window that is lent cannot be read or worked any more, as the host's poll asks it: it never waits for a request that is being served.
        pub fn access_lost(&self) -> Option<String> {
            let run = self.run.try_lock().ok()?;
            access_lost_in(&run.0, &run.1)
        }

        pub fn arm(&self, grant: Grant) -> Result<(), String> {
            let mut run = self.run();
            let (session, fixture) = &mut *run;
            arm_in(session, fixture, grant).map_err(|why| why.words())
        }

        /// What the person is shown of the screen, once they were warned (`peek_display`).
        pub fn peek(&self, display: u32, warned: bool) -> Result<Peek, String> {
            let mut run = self.run();
            let (session, fixture) = &mut *run;
            peek_in(session, fixture, display, warned).map_err(|why| why.words())
        }

        /// The person's yes to showing the screen they were shown to the agent (`confirm_screen`).
        pub fn confirm(&self, yes: ScreenYes) -> Result<(), String> {
            let mut run = self.run();
            let (session, fixture) = &mut *run;
            confirm_in(session, fixture, yes).map_err(|why| why.words())
        }

        /// The person takes the yes back (`withdraw_screen`): it never waits for a request that is being served.
        pub fn withdraw(&self) {
            self.consent.lock().unwrap_or_else(PoisonError::into_inner).forget();
        }

        pub fn disarm(&self) {
            self.interlock.stop();
            let mut run = self.run();
            let (session, fixture) = &mut *run;
            stop_in(session, fixture);
        }

        /// The lease is let go of for the yes that takes its place: as `disarm`, and the made-up tap goes on listening (`disarm_to_replace`).
        pub fn disarm_to_replace(&self) {
            self.interlock.stop();
            let mut run = self.run();
            let (session, fixture) = &mut *run;
            replace_in(session, fixture);
        }

        /// Whether the made-up tap listens to the person's hands, and how often it was started and stopped: the real one is never started here.
        pub fn listening(&self) -> (bool, usize, usize) {
            let run = self.run();
            (run.1.watching.get(), run.1.watches.get(), run.1.unwatches.get())
        }

        pub fn revoke(&self) -> State {
            self.interlock.revoke()
        }

        pub fn allow_resume(&self) {
            self.interlock.allow_resume();
        }

        pub fn state_and_cause(&self) -> (State, bool) {
            self.interlock.read_with_cause()
        }

        /// An Esc of the person's, down, on the hardware: the tap that watches the keys hears it at the time the made-up window has now.
        pub fn press_escape(&self) {
            let now = self.run().1.clock;
            let key = Input { kind: Kind::KeyDown, from_pid: 0, mark: 0, key: KEY_ESCAPE, moved: 0.0 };
            self.takeover.lock().unwrap_or_else(PoisonError::into_inner).hear(key, now, &self.interlock);
        }

        /// Time goes on for the made-up window, and so for the keys that are counted against each other.
        pub fn wait(&self, ms: u64) {
            self.run().1.clock += ms;
        }

        /// A new build of the app calls the element `from` by another name: what was seen of the window is old, and what the agent holds of it points at something else.
        pub fn rename(&self, from: &str, to: &str) {
            fn retitle(nodes: &mut [AxNode], from: &str, to: &str) {
                for node in nodes {
                    if node.title == from {
                        node.title = to.into();
                    }
                    retitle(&mut node.children, from, to);
                }
            }
            for tree in self.run().1.trees.values_mut() {
                retitle(tree, from, to);
            }
        }

        /// The person drags the window `dx` points to the right: its elements go with it, and nothing about them is changed in the window.
        pub fn move_window(&self, dx: f64) {
            self.run().1.move_window(FIXTURE_WINDOW, dx);
        }
    }

    fn code(reply: &Value) -> &str {
        reply.get("code").or_else(|| reply.get("evidence")?.get("code")).and_then(Value::as_str).unwrap_or("")
    }

    /// A request of the agent for the lease of `bound`, as the host writes it, with what the agent said beside it.
    fn staged_request(bound: &Bound, op: &str, rest: Value) -> Value {
        let mut request = json!({
            "v": 1, "op": op, "thread": "thread-1", "lease": "lease-1",
            "window": bound.window, "generation": bound.generation,
        });
        if let (Some(into), Some(from)) = (request.as_object_mut(), rest.as_object()) {
            into.extend(from.clone());
        }
        request
    }

    /// Waits until `ready` says yes, and says whether it did before the deadline of a quiet machine times the slack of this one: the deadline only ends a hang.
    fn becomes(ready: impl Fn() -> bool) -> bool {
        let until = std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(10));
        while !ready() {
            if std::time::Instant::now() >= until {
                return false;
            }
            std::thread::yield_now();
        }
        true
    }

    #[test]
    fn nothing_is_done_or_read_until_the_host_has_armed_it() {
        let mut fixture = Fixture::new();
        let mut session = Session::new(Arc::new(Interlock::new()));
        for op in ["preview", "show", "act", "resume", "replay"] {
            let request = json!({
                "v": 1, "op": op, "thread": "thread-1", "lease": "lease-1", "window": "w1.41.7001.1700000000000000", "generation": "g1.1",
                "frame": "f1.0", "selector": { "ref": 1 }, "action": "press",
            });
            let reply = handle_in(&mut session, &mut fixture, &request);
            assert_eq!(reply["ok"], false, "{op}: {reply}");
            assert_eq!(code(&reply), "not_armed", "{op}: {reply}");
        }
        assert!(fixture.pressed.is_empty(), "nothing was pressed");
        assert_eq!(fixture.trees_read.get(), 0, "nothing was read");
        for op in ["pause", "stop"] {
            let reply = handle_in(&mut session, &mut fixture, &json!({ "v": 1, "op": op }));
            assert_eq!(reply["ok"], true, "{op} always works: {reply}");
            assert_eq!(reply["evidence"]["state"], "idle");
        }
    }

    #[test]
    fn the_door_of_the_app_is_closed_until_something_arms_it() {
        let reply = crate::screen::attended_mac_handle(&json!({ "v": 1, "op": "preview" }));
        assert_eq!(reply["ok"], false);
        assert_eq!(reply["evidence"]["code"], "not_armed");
        assert_eq!(state(), State::Idle);
    }

    #[test]
    fn a_request_is_read_strictly_and_a_consent_or_a_place_in_it_is_a_key_that_is_not_known() {
        let mut rig = Rig::armed(true);
        let cases = [
            (json!("preview"), "bad_request"),
            (json!({ "op": "preview" }), "version"),
            (json!({ "v": 2, "op": "preview" }), "version"),
            (json!({ "v": "1", "op": "preview" }), "version"),
            (json!({ "v": 1 }), "bad_request"),
            (json!({ "v": 1, "op": "delete" }), "bad_request"),
            (json!({ "v": 1, "op": "preview", "approved": true }), "unknown_key"),
            (json!({ "v": 1, "op": "act", "consent": "yes" }), "unknown_key"),
            (json!({ "v": 1, "op": "act", "x": 10, "y": 20 }), "unknown_key"),
            (json!({ "v": 1, "op": "act", "selector": { "ref": 1, "x": 3 } }), "unknown_key"),
            (json!({ "v": 1, "op": "act", "selector": { "at": [1, 2] } }), "unknown_key"),
            (json!({ "v": 1, "op": "act", "selector": { "ref": 0 } }), "bad_request"),
            (json!({ "v": 1, "op": "act", "selector": { "ref": 1, "role": "AXButton" } }), "bad_request"),
            (json!({ "v": 1, "op": "act", "selector": { "role": "AXButton" } }), "bad_request"),
            (json!({ "v": 1, "op": "act", "selector": { "role": "AXButton", "label": "" } }), "bad_request"),
            (json!({ "v": 1, "op": "act", "selector": { "role": "AXButton", "label": "a\u{7}b" } }), "bad_request"),
            (json!({ "v": 1, "op": "act", "selector": { "role": "AXButton", "label": "x", "nth": 99 } }), "bad_request"),
            (json!({ "v": 1, "op": "act", "action": "drag" }), "bad_request"),
            (json!({ "v": 1, "op": "act", "action": 7 }), "bad_request"),
            (json!({ "v": 1, "op": "preview", "scope": "desktop" }), "bad_request"),
            (json!({ "v": 1, "op": "preview", "thread": "a b" }), "bad_request"),
            (json!({ "v": 1, "op": "preview", "lease": "" }), "bad_request"),
            (json!({ "v": 1, "op": "preview", "frame": 12 }), "bad_request"),
            (json!({ "v": 1, "op": "preview", "window": "x".repeat(MOST_ID + 1) }), "bad_request"),
            (json!({ "v": 1, "op": "preview", "thread": "t".repeat(MOST_REQUEST) }), "bad_request"),
        ];
        for (request, wanted) in cases {
            let reply = rig.ask(request.clone());
            assert_eq!(reply["ok"], false, "{request}");
            assert_eq!(code(&reply), wanted, "{request}: {reply}");
        }
        assert!(rig.fixture.pressed.is_empty());
    }

    #[test]
    fn the_fixture_window_is_looked_at_and_its_save_button_is_pressed_through_the_tree() {
        let mut rig = Rig::armed(true);
        let request = rig.request("preview", json!({ "selector": { "role": "AXButton", "label": "Save" } }));
        let reply = rig.ask(request);
        assert_eq!(reply["ok"], true, "{reply}");
        let tree = reply["tree"].as_str().expect("the elements as text");
        assert!(tree.contains("AXButton \"Save\""), "{tree}");
        assert!(!tree.contains("fixture-secret-value"), "the value of a password field is never given: {tree}");
        let element = &reply["evidence"]["element"];
        assert_eq!((element["role"].as_str(), element["label"].as_str()), (Some("AXButton"), Some("Save")));
        assert_eq!(element["at"], json!([20.0, 160.0, 80.0, 28.0]), "in the points of the window");

        let reply = rig.act(json!({ "role": "AXButton", "label": "Save" }));
        assert_eq!(reply["ok"], true, "{reply}");
        // The group is the first element of the window, and Save its fourth child.
        assert_eq!(rig.fixture.pressed, vec![(FIXTURE_WINDOW, vec![0, 3])]);
        assert!(rig.fixture.log.iter().any(|line| line.starts_with("attended press [5] AXButton \"Save\"")), "{:?}", rig.fixture.log);
        let by_number = rig.act(json!({ "ref": 5 }));
        assert_eq!(by_number["ok"], true, "{by_number}");
        assert_eq!(rig.fixture.pressed.len(), 2);
    }

    #[test]
    fn looking_only_is_not_acting() {
        let mut rig = Rig::armed(false);
        let reply = rig.act(json!({ "ref": 5 }));
        assert_eq!(code(&reply), "view_only", "{reply}");
        assert!(rig.fixture.pressed.is_empty());
        let request = rig.request("preview", json!({}));
        assert_eq!(rig.ask(request)["ok"], true, "a look is still allowed");
    }

    #[test]
    fn a_look_that_is_not_the_window_as_it_is_now_is_stale_and_nothing_is_pressed() {
        let mut rig = Rig::armed(true);
        let frame = rig.frame();
        let sent = |rig: &mut Rig, frame: Value| {
            let request = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
            rig.ask(request)
        };
        assert_eq!(code(&sent(&mut rig, json!("f1.not-a-look"))), "stale_frame");
        let request = rig.request("act", json!({ "selector": { "ref": 5 }, "action": "press" }));
        assert_eq!(code(&rig.ask(request)), "stale_frame", "a request with no look is the same as a wrong one");
        // The app puts another label on the button after the agent looked.
        rig.fixture.trees.get_mut(&FIXTURE_WINDOW).expect("the tree")[0].children[3].title = "Save and quit".into();
        assert_eq!(code(&sent(&mut rig, json!(frame))), "stale_frame");
        assert!(rig.fixture.pressed.is_empty());
    }

    #[test]
    // Replacing a value now depends on the exact text and the focus reviewed
    // by the person. Caret movement alone still leaves the look usable.
    fn an_ordinary_edit_and_a_focus_transfer_each_retire_the_field_reference() {
        let mut rig = Rig::armed(true);
        let before = rig.frame();
        rig.fixture.trees.get_mut(&FIXTURE_WINDOW).unwrap()[0].children[1].focused = true;
        let focused = rig.frame();
        assert_ne!(focused, before);
        rig.fixture.trees.get_mut(&FIXTURE_WINDOW).unwrap()[0].children[1].value = Some("Δэ".into());
        assert_ne!(rig.frame(), focused);
    }

    #[test]
    fn the_context_of_a_request_is_compared_with_what_was_approved_not_believed() {
        let mut rig = Rig::armed(true);
        let frame = rig.frame();
        for (key, wrong, what) in [
            ("thread", "thread-2", "thread"),
            ("lease", "lease-2", "lease"),
            ("window", "w1.99.1", "window"),
            ("generation", "g1.2", "generation"),
        ] {
            let mut request = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
            request[key] = json!(wrong);
            let reply = rig.ask(request);
            assert_eq!(code(&reply), "context_mismatch", "{key}: {reply}");
            assert!(reply["reason"].as_str().is_some_and(|words| words.contains(what)), "{reply}");
            let mut request = rig.request("preview", json!({}));
            request.as_object_mut().expect("an object").remove(key);
            assert_eq!(code(&rig.ask(request)), "context_mismatch", "a request that leaves out the {key} is refused");
        }
        assert!(rig.fixture.pressed.is_empty());
    }

    #[test]
    fn an_element_says_whether_it_is_a_secret_field_and_never_what_the_field_holds() {
        let mut rig = Rig::armed(true);
        let looked_at = |rig: &mut Rig, role: &str, label: &str| {
            let request = rig.request("preview", json!({ "selector": { "role": role, "label": label } }));
            rig.ask(request)
        };
        let save = looked_at(&mut rig, "AXButton", "Save");
        assert_eq!(save["evidence"]["element"]["secure"], json!(false), "{save}");
        let passphrase = looked_at(&mut rig, "AXSecureTextField", "Passphrase");
        assert_eq!(passphrase["evidence"]["element"]["secure"], json!(true), "{passphrase}");
        assert!(!passphrase.to_string().contains("fixture-secret-value"), "{passphrase}");
    }

    #[test]
    fn an_element_that_is_off_secret_missing_or_not_pressable_is_refused_by_what_it_is() {
        let mut rig = Rig::armed(true);
        let refused = |rig: &mut Rig, selector: Value| code(&rig.act(selector)).to_string();
        assert_eq!(refused(&mut rig, json!({ "role": "AXButton", "label": "Remove" })), "disabled");
        assert_eq!(refused(&mut rig, json!({ "role": "AXSecureTextField", "label": "Passphrase" })), "secret_field");
        assert_eq!(refused(&mut rig, json!({ "role": "AXButton", "label": "More" })), "ambiguous");
        assert_eq!(refused(&mut rig, json!({ "role": "AXButton", "label": "Nothing" })), "no_element");
        assert_eq!(refused(&mut rig, json!({ "ref": 99 })), "no_element");
        assert_eq!(refused(&mut rig, json!({ "role": "AXTextField", "label": "Name" })), "no_action");
        assert!(rig.fixture.pressed.is_empty());
        let second = rig.act(json!({ "role": "AXButton", "label": "More", "nth": 1 }));
        assert_eq!(second["ok"], true, "{second}");
        assert_eq!(rig.fixture.pressed, vec![(FIXTURE_WINDOW, vec![0, 6])]);
    }

    #[test]
    fn the_window_of_cursio_itself_is_never_the_target() {
        let mut fixture = Fixture::new();
        let mut session = Session::new(Arc::new(Interlock::new()));
        fixture.windows[0].pid = fixture.own_pid;
        fixture.started.insert(fixture.own_pid, FIXTURE_STARTED);
        assert!(matches!(bind_in(&mut session, &fixture, FIXTURE_WINDOW), Err(Refusal::OwnWindow)));
        fixture.windows[0].pid = FIXTURE_PID;
        fixture.windows[0].app = "Cursio".into();
        assert!(matches!(bind_in(&mut session, &fixture, FIXTURE_WINDOW), Err(Refusal::OwnWindow)));
        // The grant is refused as well, for a window that was picked before it turned out to be Cursio's.
        let grant = Grant {
            thread: "thread-1".into(),
            lease: "lease-1".into(),
            target: Target::Window { window: fixture_token(), generation: "g1.1".into() },
            acts: true,
            seconds: 60,
        };
        assert!(matches!(arm_in(&mut session, &mut fixture, grant), Err(Refusal::OwnWindow)));
        assert_eq!(session.state(), State::Idle);
    }

    #[test]
    fn a_pause_flushes_and_going_on_needs_the_person_and_a_new_look() {
        let mut rig = Rig::armed(true);
        let old = rig.frame();
        let paused = rig.ask(rig.request("pause", json!({})));
        assert_eq!((paused["ok"].as_bool(), paused["evidence"]["state"].as_str()), (Some(true), Some("paused")));
        let request = rig.request("act", json!({ "frame": old, "selector": { "ref": 5 }, "action": "press" }));
        assert_eq!(code(&rig.ask(request)), "paused");
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "paused", "not even a look while it is paused");
        // The agent cannot go on by itself.
        assert_eq!(code(&rig.ask(rig.request("resume", json!({})))), "paused");
        assert_eq!(state_of(&rig), State::Paused(Why::Asked));
        // The host says the person said go on.
        rig.session.interlock.allow_resume();
        let resumed = rig.ask(rig.request("resume", json!({})));
        assert_eq!(resumed["ok"], true, "{resumed}");
        assert!(resumed["evidence"].get("frame").is_none(), "no look is given with the go-on");
        // What was seen before the pause is not the look of now.
        let request = rig.request("act", json!({ "frame": old, "selector": { "ref": 5 }, "action": "press" }));
        assert_eq!(code(&rig.ask(request)), "stale_frame");
        assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
        assert_eq!(rig.fixture.pressed.len(), 1);
    }

    fn state_of(rig: &Rig) -> State {
        rig.session.state()
    }

    #[test]
    fn going_on_is_revalidated_and_a_window_that_went_keeps_the_lease_paused() {
        let mut rig = Rig::armed(true);
        rig.ask(rig.request("pause", json!({})));
        rig.session.interlock.allow_resume();
        rig.fixture.windows.clear();
        assert_eq!(code(&rig.ask(rig.request("resume", json!({})))), "window_gone");
        assert_eq!(state_of(&rig), State::Paused(Why::Asked), "it stays paused, and the person's go-on is not spent");
        assert!(rig.session.interlock.may_resume());
    }

    #[test]
    fn a_stop_ends_the_lease_and_a_new_one_needs_a_new_yes() {
        let mut rig = Rig::armed(true);
        let stopped = rig.ask(rig.request("stop", json!({})));
        assert_eq!(stopped["evidence"]["state"], "idle");
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "not_armed");
        assert!(rig.fixture.log.iter().any(|line| line == "attended: stopped"));
        let again = grant(&rig.bound, true);
        arm_in(&mut rig.session, &mut rig.fixture, again).expect("the host may arm again");
        assert!(rig.frame().starts_with("f1."), "the new lease is looked at afresh");
    }

    #[test]
    fn only_one_lease_at_a_time_and_a_lease_has_an_end() {
        let mut rig = Rig::armed(true);
        let second = grant(&rig.bound, true);
        assert!(matches!(arm_in(&mut rig.session, &mut rig.fixture, second), Err(Refusal::Busy)));
        rig.fixture.clock += 600 * 1000;
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "expired");
        assert_eq!(state_of(&rig), State::Idle);
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "not_armed");
    }

    #[test]
    fn a_lease_is_never_longer_than_the_longest_and_needs_a_time_a_thread_and_a_lease() {
        let mut rig = Rig::armed(true);
        rig.session.clear();
        let mut long = grant(&rig.bound, true);
        long.seconds = 24 * 3600;
        arm_in(&mut rig.session, &mut rig.fixture, long).expect("armed");
        rig.fixture.clock += LONGEST_LEASE * 1000;
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "expired");
        for broken in [
            Grant { seconds: 0, ..grant(&rig.bound, true) },
            Grant { thread: String::new(), ..grant(&rig.bound, true) },
            Grant { lease: String::new(), ..grant(&rig.bound, true) },
            Grant { target: Target::Window { window: "nonsense".into(), generation: rig.bound.generation.clone() }, ..grant(&rig.bound, true) },
            Grant { target: Target::Window { window: rig.bound.window.clone(), generation: "g1.9".into() }, ..grant(&rig.bound, true) },
        ] {
            assert!(arm_in(&mut rig.session, &mut rig.fixture, broken).is_err());
            assert_eq!(state_of(&rig), State::Idle, "a grant that is refused leaves nothing armed");
        }
    }

    #[test]
    fn a_window_that_is_gone_or_is_another_process_is_not_the_one_that_was_approved() {
        let mut rig = Rig::armed(true);
        let original = rig.fixture.windows.clone();
        rig.fixture.windows[0].pid = 7002;
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "window_gone");
        rig.fixture.windows[0] = Window { alpha: 0.0, ..original[0].clone() };
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "window_gone", "glass nobody can see is not a window");
        rig.fixture.windows.clear();
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "window_gone");
        rig.fixture.windows = original;
        assert_eq!(rig.ask(rig.request("preview", json!({})))["ok"], true);
    }

    #[test]
    fn without_accessibility_nothing_is_read_or_done() {
        let mut rig = Rig::armed(true);
        rig.fixture.control = false;
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "no_accessibility");
        assert_eq!(rig.fixture.trees_read.get(), 0);
        rig.fixture.control = true;
        assert_eq!(rig.ask(rig.request("preview", json!({})))["ok"], true);
    }

    #[test]
    fn a_window_has_nothing_to_say_of_a_display_and_no_scope_is_guessed() {
        let mut rig = Rig::armed(true);
        let request = rig.request("preview", json!({ "scope": "display" }));
        assert_eq!(code(&rig.ask(request)), "scope");
        let request = rig.request("preview", json!({ "scope": "window" }));
        assert_eq!(rig.ask(request)["ok"], true);
    }

    #[test]
    fn a_panic_ends_the_lease_and_is_answered_with_a_refusal() {
        struct Breaks(Fixture);
        impl Mac for Breaks {
            fn own_pid(&self) -> i32 {
                self.0.own_pid()
            }
            fn can_control(&self) -> bool {
                self.0.can_control()
            }
            fn windows(&self) -> Result<Vec<Window>, String> {
                self.0.windows()
            }
            fn front(&self) -> Option<Front> {
                self.0.front()
            }
            fn window_focused(&self, window: &Window) -> bool {
                self.0.window_focused(window)
            }
            fn bring_forward(&mut self, window: &Window, wanted: &dyn Fn() -> bool) -> Result<(), String> {
                self.0.bring_forward(window, wanted)
            }
            fn displays(&self) -> Result<Vec<Display>, String> {
                self.0.displays()
            }
            fn started(&self, pid: i32) -> Option<u64> {
                self.0.started(pid)
            }
            fn tree(&self, _: &Window, _: usize) -> Result<Vec<AxNode>, String> {
                panic!("a fault in the platform")
            }
            fn scroll(&mut self, _: &Window, _: &[usize], _: &AxNode, _: i64,
                _: &dyn Fn(&Self, bool) -> bool, _: &dyn Fn(&Self) -> bool) -> field::Delivery {
                panic!("unexpected scroll")
            }
            fn replace_field(&mut self, _: &Window, _: &[usize], _: &AxNode, _: &str,
                _: &dyn Fn(&Self, bool) -> bool, _: &dyn Fn(&Self) -> bool) -> field::Delivery {
                panic!("unexpected field edit")
            }
            fn press(&mut self, _: &Window, _: &[usize], _: &dyn Fn(&Self, &Found) -> bool) -> Result<Pressed, String> {
                // This fixture only allows preview. It fails while reading the tree, before a press can be requested.
                Err("a broken window cannot receive a press".into())
            }
            fn can_record(&self) -> bool {
                self.0.can_record()
            }
            fn picture_dir(&mut self) -> Result<PathBuf, String> {
                self.0.picture_dir()
            }
            fn window_picture(&mut self, window: &Window, out: &Path, widest: u32, wanted: &dyn Fn() -> bool) -> Result<(), String> {
                self.0.window_picture(window, out, widest, wanted)
            }
            fn window_png(&mut self, window: &Window, side: u32, bytes: u64, wanted: &dyn Fn() -> bool) -> Result<Vec<u8>, String> {
                self.0.window_png(window, side, bytes, wanted)
            }
            fn display_png(&mut self, display: &Display, side: u32, bytes: u64, wanted: &dyn Fn() -> bool) -> Result<Vec<u8>, String> {
                self.0.display_png(display, side, bytes, wanted)
            }
            fn secure_input(&self) -> Option<bool> {
                self.0.secure_input()
            }
            fn can_watch(&self) -> bool {
                self.0.can_watch()
            }
            fn watch(&self, interlock: &Arc<Interlock>, seconds: u64) -> Result<(), String> {
                self.0.watch(interlock, seconds)
            }
            fn unwatch(&self) {
                self.0.unwatch()
            }
            fn watching(&self) -> bool {
                self.0.watching()
            }
            fn note(&mut self, what: &str) {
                self.0.note(what)
            }
            fn now_ms(&self) -> u64 {
                self.0.now_ms()
            }
        }
        let mut rig = Rig::armed(true);
        let mut breaks = Breaks(std::mem::replace(&mut rig.fixture, Fixture::new()));
        let request = rig.request("preview", json!({}));
        let reply = guarded(&mut rig.session, &mut breaks, &request);
        assert_eq!((reply["ok"].as_bool(), code(&reply)), (Some(false), "internal"));
        assert_eq!(state_of(&rig), State::Idle);
    }

    #[test]
    fn a_pause_keeps_its_first_reason_and_a_take_back_needs_a_new_yes() {
        for why in [Why::Asked, Why::Manual, Why::Focus] {
            let mut rig = Rig::armed(true);
            assert_eq!(rig.session.interlock.pause(why), State::Paused(why));
            assert_eq!(rig.session.interlock.pause(Why::Asked), State::Paused(why), "a second reason does not take the first one's place");
            assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "paused", "{why:?}");
        }
        let mut rig = Rig::armed(true);
        let old = rig.frame();
        assert_eq!(rig.session.interlock.revoke(), State::Revoked);
        for op in ["preview", "act", "resume"] {
            assert_eq!(code(&rig.ask(rig.request(op, json!({})))), "revoked", "{op}");
        }
        rig.session.interlock.allow_resume();
        assert_eq!(code(&rig.ask(rig.request("resume", json!({})))), "revoked", "a take-back is not a pause that can be gone on from");
        let again = grant(&rig.bound, true);
        arm_in(&mut rig.session, &mut rig.fixture, again).expect("a new yes arms it again");
        assert_eq!(state_of(&rig), State::Running);
        let request = rig.request("act", json!({ "frame": old, "selector": { "ref": 5 }, "action": "press" }));
        assert_eq!(code(&rig.ask(request)), "stale_frame", "a look from before the take-back is not good any more");
        assert!(rig.fixture.pressed.is_empty());
    }

    #[test]
    fn the_host_is_told_which_window_it_picked_and_what_it_is_called() {
        let mut rig = Rig::armed(true);
        let bound = &rig.bound;
        assert_eq!(bound.window, fixture_token());
        assert_eq!(bound.generation, "g1.1");
        assert_eq!((bound.app.as_str(), bound.title.as_str()), ("Fixture App", "Fixture Window"));
        assert!(matches!(bind_in(&mut rig.session, &rig.fixture, FIXTURE_WINDOW + 1), Err(Refusal::NoWindow)));
        assert!(matches!(bind_in(&mut rig.session, &rig.fixture, 0), Err(Refusal::NoWindow)));
    }

    #[test]
    fn the_hosts_own_door_turns_away_what_is_not_a_window_or_a_grant_before_it_touches_the_screen() {
        assert!(bind(0).is_err(), "0 is no window, so the screen is not even asked");
        let no_thread = Grant {
            thread: String::new(),
            lease: "lease-1".into(),
            target: Target::Window { window: "w1.1.1.1".into(), generation: "g1.1".into() },
            acts: true,
            seconds: 60,
        };
        assert!(arm(no_thread).is_err());
        allow_resume();
        disarm();
        assert_eq!(state(), State::Idle);
    }

    #[test]
    fn a_window_is_named_by_its_number_its_process_and_when_that_process_began() {
        let token = fixture_token();
        assert_eq!(token, "w1.41.7001.1700000000000000");
        assert_eq!(Identity::parse(&token), Some(Identity { window: FIXTURE_WINDOW, pid: FIXTURE_PID, started: FIXTURE_STARTED }));
        for broken in ["", "w1.41.7001", "w1.41.7001.1.2", "w2.41.7001.1", "w1.x.7001.1", "w1.41.-5.1", "w1.0.7001.1", "w1.41.0.1", "w1.41.7001.", "41.7001.1"] {
            assert_eq!(Identity::parse(broken), None, "{broken:?}");
        }
        assert_eq!((generation_number("g1.7"), generation_number("g2.7"), generation_number("g1.")), (Some(7), None, None));
    }

    #[test]
    fn the_start_of_a_process_can_be_read_for_this_one_and_not_for_one_that_is_not_there() {
        let own = std::process::id() as i32;
        let first = process_started(own).expect("this process began at some time");
        assert_eq!(process_started(own), Some(first), "it does not change while the process lives");
        assert!(first > 1_000_000_000_000_000, "microseconds since 1970, not seconds");
        for no_process in [0, -1, i32::MAX] {
            assert_eq!(process_started(no_process), None, "{no_process}");
        }
    }

    #[test]
    fn a_pid_that_another_process_came_to_have_is_not_the_process_that_was_approved() {
        let mut rig = Rig::armed(true);
        rig.fixture.started.insert(FIXTURE_PID, FIXTURE_STARTED + 5_000_000);
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "window_gone");
        rig.fixture.started.insert(FIXTURE_PID, FIXTURE_STARTED);
        assert_eq!(rig.ask(rig.request("preview", json!({})))["ok"], true);
        // Before a lease: the host picks the window, the pid is taken over, and the grant is refused.
        let mut session = Session::new(Arc::new(Interlock::new()));
        let bound = bind_in(&mut session, &rig.fixture, FIXTURE_WINDOW).expect("bound");
        rig.fixture.started.insert(FIXTURE_PID, FIXTURE_STARTED + 1);
        assert!(matches!(arm_in(&mut session, &mut rig.fixture, grant(&bound, true)), Err(Refusal::NoWindow)));
        // A process that cannot be asked when it began is not trusted either.
        rig.fixture.started.remove(&FIXTURE_PID);
        assert!(matches!(bind_in(&mut session, &rig.fixture, FIXTURE_WINDOW), Err(Refusal::NoWindow)));
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "window_gone");
    }

    #[test]
    fn the_same_window_keeps_its_creation_and_each_new_one_has_a_higher_number() {
        let mut fixture = Fixture::new();
        fixture.add_window(42, 7002, FIXTURE_STARTED + 10);
        let mut session = Session::new(Arc::new(Interlock::new()));
        let first = bind_in(&mut session, &fixture, 41).expect("bound");
        assert_eq!(bind_in(&mut session, &fixture, 41).expect("bound"), first, "picking the same window again gives the same words");
        let second = bind_in(&mut session, &fixture, 42).expect("bound");
        assert_eq!((first.generation.as_str(), second.generation.as_str()), ("g1.1", "g1.2"));
        assert_ne!(first.window, second.window);
        // Window number 41 comes to be the number of another process.
        fixture.windows[0].pid = 7003;
        fixture.started.insert(7003, FIXTURE_STARTED + 20);
        let third = bind_in(&mut session, &fixture, 41).expect("bound");
        assert_eq!((third.generation.as_str(), third.window.as_str()), ("g1.3", "w1.41.7003.1700000000000020"));
        assert_eq!(bind_in(&mut session, &fixture, 42).expect("bound"), second, "the other window is as it was");
    }

    #[test]
    fn what_was_approved_for_one_creation_of_a_window_number_is_not_good_for_the_next() {
        let mut fixture = Fixture::new();
        let mut session = Session::new(Arc::new(Interlock::new()));
        let old = bind_in(&mut session, &fixture, 41).expect("bound");
        fixture.windows[0].pid = 7003;
        fixture.started.insert(7003, FIXTURE_STARTED + 20);
        let new = bind_in(&mut session, &fixture, 41).expect("bound");
        assert_ne!(old.generation, new.generation);
        let mixed = Grant { target: Target::Window { window: new.window.clone(), generation: old.generation.clone() }, ..grant(&new, true) };
        assert!(matches!(arm_in(&mut session, &mut fixture, mixed), Err(Refusal::Mismatch("generation"))));
        assert!(matches!(arm_in(&mut session, &mut fixture, grant(&old, true)), Err(Refusal::NoWindow)), "the old words are of a process that is gone");
        assert_eq!(session.state(), State::Idle);
        arm_in(&mut session, &mut fixture, grant(&new, true)).expect("the new creation is approved by its own words");
        assert_eq!(session.state(), State::Running);
    }

    #[test]
    fn a_lease_is_not_served_once_the_host_has_been_given_a_newer_creation_of_its_window_number() {
        let mut rig = Rig::armed(true);
        let stranger = Identity { window: FIXTURE_WINDOW, pid: 7009, started: FIXTURE_STARTED + 7 };
        let newer = rig.session.registry.creation(stranger, None);
        assert!(newer > 1);
        let reply = rig.ask(rig.request("preview", json!({})));
        assert_eq!(code(&reply), "context_mismatch", "{reply}");
        assert!(reply["reason"].as_str().is_some_and(|words| words.contains("generation")), "{reply}");
        assert_eq!(rig.fixture.trees_read.get(), 0, "nothing of that window was read");
    }

    #[test]
    fn the_creations_that_are_kept_are_bounded_and_the_one_being_worked_on_stays() {
        let mut registry = Registry::new();
        let keep = Identity { window: 1, pid: 10, started: 1 };
        let kept = registry.creation(keep, Some(1));
        for window in 2..(Registry::MOST as u32 + 40) {
            registry.creation(Identity { window, pid: 10 + window as i32, started: 1 }, Some(1));
        }
        assert!(registry.seen.len() <= Registry::MOST);
        assert_eq!(registry.current(keep), Some(kept));
        assert_eq!(registry.current(Identity { window: 2, pid: 12, started: 1 }), None, "an old creation was let go");
    }

    #[test]
    fn a_replay_is_for_the_window_of_a_new_build_and_finds_its_elements_by_what_they_are() {
        let mut rig = Rig::armed(true);
        let first = rig.frame();
        let request = rig.request("replay", json!({ "frame": first, "selector": { "role": "AXButton", "label": "Save" }, "action": "press" }));
        assert_eq!(code(&rig.ask(request)), "no_earlier_run", "nothing was done in this Thread yet");
        assert_eq!(rig.act(json!({ "role": "AXButton", "label": "Save" }))["ok"], true);
        // The app is built again: a new process, with a window that the person approves for the same Thread.
        rig.ask(rig.request("stop", json!({})));
        rig.fixture.add_window(55, 7100, FIXTURE_STARTED + 90_000_000);
        rig.fixture.bring_to_front(55);
        let bound = bind_in(&mut rig.session, &rig.fixture, 55).expect("bound");
        arm_in(&mut rig.session, &mut rig.fixture, grant(&bound, true)).expect("armed");
        rig.bound = bound;
        let frame = rig.frame();
        let by_number = rig.request("replay", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
        assert_eq!(code(&rig.ask(by_number)), "needs_lookup");
        let step = rig.request("replay", json!({ "frame": frame, "selector": { "role": "AXButton", "label": "Save" }, "action": "press" }));
        let reply = rig.ask(step);
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(reply["evidence"]["acted"]["replay"], true);
        assert_eq!(rig.fixture.pressed, vec![(FIXTURE_WINDOW, vec![0, 3]), (55, vec![0, 3])]);
        // The next step goes on in the same lease, on the same new window.
        let frame = rig.frame();
        let step = rig.request("replay", json!({ "frame": frame, "selector": { "role": "AXButton", "label": "More", "nth": 1 }, "action": "press" }));
        assert_eq!(rig.ask(step)["ok"], true);
        assert_eq!(rig.fixture.pressed.last(), Some(&(55, vec![0, 6])));
    }

    #[test]
    fn a_replay_on_the_window_the_steps_were_done_on_or_in_another_thread_is_refused() {
        let mut rig = Rig::armed(true);
        assert_eq!(rig.act(json!({ "role": "AXButton", "label": "Save" }))["ok"], true);
        rig.ask(rig.request("stop", json!({})));
        let again = grant(&rig.bound, true);
        arm_in(&mut rig.session, &mut rig.fixture, again).expect("armed again on the same window");
        let frame = rig.frame();
        let step = rig.request("replay", json!({ "frame": frame, "selector": { "role": "AXButton", "label": "Save" }, "action": "press" }));
        assert_eq!(code(&rig.ask(step)), "same_window");
        // Another Thread has done nothing before, whatever window it is given.
        rig.ask(rig.request("stop", json!({})));
        rig.fixture.add_window(55, 7100, FIXTURE_STARTED + 90_000_000);
        rig.fixture.bring_to_front(55);
        let bound = bind_in(&mut rig.session, &rig.fixture, 55).expect("bound");
        let other = Grant { thread: "thread-2".into(), ..grant(&bound, true) };
        arm_in(&mut rig.session, &mut rig.fixture, other).expect("armed");
        let context = json!({ "v": 1, "thread": "thread-2", "lease": "lease-1", "window": bound.window, "generation": bound.generation });
        let say = |rig: &mut Rig, op: &str, rest: Value| {
            let mut request = context.clone();
            request["op"] = json!(op);
            if let (Some(into), Some(from)) = (request.as_object_mut(), rest.as_object()) {
                into.extend(from.clone());
            }
            handle_in(&mut rig.session, &mut rig.fixture, &request)
        };
        let looked = say(&mut rig, "preview", json!({}));
        let frame = looked["evidence"]["frame"].as_str().expect("a frame").to_string();
        let step = json!({ "frame": frame, "selector": { "role": "AXButton", "label": "Save" }, "action": "press" });
        assert_eq!(code(&say(&mut rig, "replay", step)), "no_earlier_run");
        assert_eq!(rig.fixture.pressed.len(), 1, "only the first step was ever done");
    }

    #[test]
    fn a_refused_act_is_written_down_by_its_code_and_never_by_the_words_of_the_agent() {
        let mut rig = Rig::armed(true);
        let reply = rig.act(json!({ "role": "AXButton", "label": "zz-the-agents-own-words-zz" }));
        assert_eq!(code(&reply), "no_element");
        assert!(rig.fixture.log.iter().any(|line| line == "attended: refused no_element"), "{:?}", rig.fixture.log);
        assert!(rig.fixture.log.iter().all(|line| !line.contains("zz-the-agents")), "{:?}", rig.fixture.log);
    }

    /// The Save button of the fixture form, to be changed by a test.
    fn save_of(fixture: &mut Fixture) -> &mut AxNode {
        &mut fixture.trees.get_mut(&FIXTURE_WINDOW).expect("the form of the fixture window")[0].children[3]
    }

    fn in_front(pid: i32) -> Option<Front> {
        Some(Front { name: "Made-up App".into(), bundle: None, pid: Some(pid) })
    }

    #[test]
    fn a_sibling_window_of_the_same_app_cannot_authorize_a_press_or_resume() {
        let mut rig = Rig::armed(true);
        rig.fixture.sibling_focused = true;
        assert_eq!(code(&rig.act(json!({ "ref": 5 }))), "paused");
        assert_eq!(state_of(&rig), State::Paused(Why::Focus));
        rig.session.interlock.allow_resume();
        assert_eq!(code(&rig.ask(rig.request("resume", json!({})))), "paused");
        assert!(rig.fixture.pressed.is_empty());
        rig.fixture.sibling_focused = false;
        assert_eq!(rig.ask(rig.request("resume", json!({})))["ok"], true);
        assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
        assert_eq!(rig.fixture.pressed.len(), 1);
    }

    #[test]
    fn an_action_is_sent_only_while_its_window_is_the_one_in_front() {
        // Another app has the keyboard, or Cursio itself (the Thread the person is reading).
        for other in [in_front(9000), in_front(4242)] {
            let mut rig = Rig::armed(true);
            rig.fixture.front = other;
            let reply = rig.act(json!({ "ref": 5 }));
            assert_eq!(code(&reply), "paused", "{reply}");
            assert_eq!(state_of(&rig), State::Paused(Why::Focus));
            assert!(rig.fixture.pressed.is_empty());
            assert!(rig.fixture.log.iter().all(|line| !line.starts_with("attended press")), "{:?}", rig.fixture.log);
            // Going on while the window still is not in front is turned away, and the person's yes is kept for when it is.
            rig.session.interlock.allow_resume();
            assert_eq!(code(&rig.ask(rig.request("resume", json!({})))), "paused");
            assert_eq!(state_of(&rig), State::Paused(Why::Focus));
            assert!(rig.session.interlock.may_resume());
            rig.fixture.front = in_front(FIXTURE_PID);
            assert_eq!(rig.ask(rig.request("resume", json!({})))["ok"], true);
            assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
            assert_eq!(rig.fixture.pressed.len(), 1);
        }
    }

    #[test]
    fn an_app_in_front_that_the_system_cannot_name_is_not_guessed_at() {
        let mut rig = Rig::armed(true);
        rig.fixture.front = None;
        assert_eq!(code(&rig.act(json!({ "ref": 5 }))), "platform");
        assert_eq!(state_of(&rig), State::Running, "nothing was seen that a pause could be for");
        rig.fixture.front = Some(Front { name: "Fixture App".into(), bundle: None, pid: None });
        assert_eq!(code(&rig.act(json!({ "ref": 5 }))), "platform", "a name alone is not the process");
        assert!(rig.fixture.pressed.is_empty());
        rig.fixture.front = in_front(FIXTURE_PID);
        assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
    }

    #[test]
    fn an_element_under_another_window_is_not_pressed_and_glass_or_a_window_behind_is_not_over_it() {
        let mut rig = Rig::armed(true);
        // A window of another app, in front, over where Save is.
        rig.fixture.put_in_front(90, (100.0, 200.0, 300.0, 100.0), 1.0);
        let reply = rig.act(json!({ "ref": 5 }));
        assert_eq!(code(&reply), "occluded", "{reply}");
        assert_eq!(state_of(&rig), State::Running, "a covered element is a refusal and not a pause");
        assert!(rig.fixture.pressed.is_empty());
        // A corner that is under a window is enough: the person could not see what is pressed.
        rig.fixture.windows[0].x = 170.0;
        rig.fixture.windows[0].y = 255.0;
        assert_eq!(code(&rig.act(json!({ "ref": 5 }))), "occluded");
        // Clear glass over it is nothing a person would see.
        rig.fixture.windows[0].alpha = 0.0;
        assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
        // And a window that is behind is not over it.
        rig.fixture.windows[0].alpha = 1.0;
        let cover = rig.fixture.windows.remove(0);
        rig.fixture.windows.push(cover);
        assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
        assert_eq!(rig.fixture.pressed.len(), 2);
    }

    #[test]
    fn an_element_with_no_place_or_outside_its_window_or_the_screen_is_not_pressed() {
        let mut rig = Rig::armed(true);
        let places = [
            (None, "occluded"),
            (Some((120.0, 240.0, 0.0, 0.0)), "occluded"),
            // On the screen, but not in the window: what is there is not this window.
            (Some((900.0, 600.0, 80.0, 28.0)), "occluded"),
            (Some((3000.0, 3000.0, 80.0, 28.0)), "off_screen"),
        ];
        for (frame, refused) in places {
            save_of(&mut rig.fixture).frame = frame;
            let reply = rig.act(json!({ "ref": 5 }));
            assert_eq!(code(&reply), refused, "{frame:?}: {reply}");
            assert_eq!(state_of(&rig), State::Running);
        }
        assert!(rig.fixture.pressed.is_empty());
        save_of(&mut rig.fixture).frame = Some((120.0, 240.0, 80.0, 28.0));
        assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
    }

    #[test]
    fn lost_access_during_the_walk_requires_a_new_frame_after_recovery() {
        let mut rig = Rig::armed(true);
        let frame = rig.frame();
        let request = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
        rig.fixture.while_the_path_is_walked = Some(Box::new(|fixture| fixture.control = false));
        let denied = rig.ask(request.clone());
        assert_eq!(code(&denied), "no_accessibility");
        assert!(denied.get("evidence").is_none());
        rig.fixture.control = true;
        assert_eq!(code(&rig.ask(request)), "stale_frame");
        assert!(rig.fixture.pressed.is_empty());
        assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
    }

    #[test]
    fn a_window_that_moved_while_it_was_looked_at_is_not_acted_on() {
        let mut rig = Rig::armed(true);
        // Finish both preview reads before scheduling movement at the final scene check.
        let frame = rig.frame();
        let reads = rig.fixture.windows_read.get();
        rig.fixture.window_moves_at.set(Some(reads + 2));
        let request = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
        let reply = rig.ask(request);
        assert_eq!(code(&reply), "stale_frame", "{reply}");
        assert_eq!(rig.fixture.windows_read.get(), reads + 2, "it was the screen just before the action that showed the move");
        assert!(rig.fixture.pressed.is_empty());
        // Where it is now is where the next look finds it.
        rig.fixture.window_moves_at.set(None);
        rig.fixture.move_window(FIXTURE_WINDOW, 30.0);
        assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
    }

    #[test]
    fn a_screen_that_changed_since_the_look_or_has_no_known_scale_stops_the_action() {
        // Another scale between the look and the action.
        let mut rig = Rig::armed(true);
        let reads = rig.fixture.displays_read.get();
        rig.fixture.displays_change_at.set(Some(reads + 3));
        let reply = rig.act(json!({ "ref": 5 }));
        assert_eq!(code(&reply), "display_changed", "{reply}");
        assert_eq!(rig.fixture.displays_read.get(), reads + 3, "it was the screen just before the action that showed the change");
        assert!(rig.fixture.pressed.is_empty());
        // A look from before the change is not a look of the screen there is now.
        let mut rig = Rig::armed(true);
        let old = rig.frame();
        rig.fixture.displays[0].scale = 1.0;
        let request = rig.request("act", json!({ "frame": old, "selector": { "ref": 5 }, "action": "press" }));
        assert_eq!(code(&rig.ask(request)), "stale_frame");
        // A scale that the system does not tell is not a scale of 1.
        rig.fixture.displays[0].scale = 0.0;
        assert_eq!(code(&rig.act(json!({ "ref": 5 }))), "display_changed");
        // With no screen on there is no place that a person could see.
        let screens = std::mem::take(&mut rig.fixture.displays);
        assert_eq!(code(&rig.act(json!({ "ref": 5 }))), "off_screen");
        assert!(rig.fixture.pressed.is_empty());
        rig.fixture.displays = screens;
        rig.fixture.displays[0].scale = 2.0;
        assert_eq!(rig.act(json!({ "ref": 5 }))["ok"], true);
    }

    #[test]
    fn a_window_that_cannot_be_seen_is_not_the_window_that_was_approved() {
        let mut rig = Rig::armed(true);
        rig.fixture.windows[0].alpha = 0.0;
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "window_gone");
        rig.fixture.windows[0].alpha = 1.0;
        rig.fixture.windows[0].width = 2.0;
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "window_gone");
    }

    #[test]
    fn the_screens_of_this_computer_can_be_read_and_each_has_a_size_and_a_scale_or_none() {
        for screen in read_displays().unwrap_or_default() {
            assert!(screen.width > 0.0 && screen.height > 0.0, "{screen:?}");
            assert!(screen.scale == 0.0 || screen.scale_is_known(), "{screen:?}");
        }
    }

    #[test]
    fn a_show_tells_where_the_element_is_and_does_nothing_to_it() {
        // A lease for looking only is enough.
        let mut rig = Rig::armed(false);
        assert_eq!(highlight(), None, "nothing is shown by an adapter that was not armed");
        let reply = rig.show(json!({ "role": "AXButton", "label": "Save" }));
        assert_eq!(reply["ok"], true, "{reply}");
        let shown = &reply["evidence"]["highlight"];
        assert_eq!(shown["screen"], json!([120.0, 240.0, 80.0, 28.0]));
        assert_eq!(shown["at"], json!([20.0, 160.0, 80.0, 28.0]));
        assert_eq!(shown["label"], "Save");
        assert!(rig.fixture.pressed.is_empty(), "a highlight sends nothing to the window");
        assert!(rig.fixture.log.iter().all(|line| !line.starts_with("attended press")), "{:?}", rig.fixture.log);
        let mark = highlight_in(&rig.session, &rig.fixture).expect("the host has a mark to draw");
        assert_eq!((mark.window, mark.label.as_str(), mark.at), (FIXTURE_WINDOW, "Save", (120.0, 240.0, 80.0, 28.0)));
        // It is gone after its few seconds.
        rig.fixture.clock += SHOWN_FOR_MS - 1;
        assert!(highlight_in(&rig.session, &rig.fixture).is_some());
        rig.fixture.clock += 1;
        assert_eq!(highlight_in(&rig.session, &rig.fixture), None);
    }

    #[test]
    fn a_highlight_goes_when_the_lease_is_paused_stopped_or_taken_back() {
        for end in ["pause", "stop", "revoke"] {
            let mut rig = Rig::armed(true);
            assert_eq!(rig.show(json!({ "ref": 5 }))["ok"], true);
            assert!(highlight_in(&rig.session, &rig.fixture).is_some());
            if end == "revoke" {
                rig.session.interlock.revoke();
            } else {
                rig.ask(rig.request(end, json!({})));
            }
            assert_eq!(highlight_in(&rig.session, &rig.fixture), None, "after {end}");
        }
        // A new one takes the place of the old.
        let mut rig = Rig::armed(true);
        for label in [5, 6] {
            rig.show(json!({ "ref": label }));
        }
        assert_eq!(highlight_in(&rig.session, &rig.fixture).map(|mark| mark.label), Some("Remove".to_string()));
    }

    #[test]
    fn a_show_needs_a_selector_and_an_element_that_can_be_seen() {
        let mut rig = Rig::armed(false);
        assert_eq!(code(&rig.ask(rig.request("show", json!({})))), "bad_request");
        assert_eq!(code(&rig.show(json!({ "ref": 99 }))), "no_element");
        rig.fixture.put_in_front(90, (100.0, 200.0, 300.0, 100.0), 1.0);
        let frame = rig.frame();
        let covered = rig.request("show", json!({ "frame": frame, "selector": { "ref": 5 } }));
        assert_eq!(code(&rig.ask(covered.clone())), "occluded");
        assert_eq!(highlight_in(&rig.session, &rig.fixture), None);
        // A window that does not have the keyboard can still be shown where it is seen, and is not paused for it.
        rig.fixture.windows.remove(0);
        rig.fixture.front = in_front(9000);
        assert_eq!(rig.ask(covered.clone())["ok"], true);
        assert_eq!(state_of(&rig), State::Running);
        rig.ask(rig.request("pause", json!({})));
        assert_eq!(code(&rig.ask(covered)), "paused");
    }

    #[test]
    fn a_show_tells_its_place_in_points_of_the_screens_as_one_whatever_the_screen_or_its_scale_and_refuses_a_scale_that_is_not_known() {
        for scale in [1.0, 2.0, 3.0] {
            // A screen to the left of the main one, with the window dragged onto it: the places there are negative, and the scale is the screen's own.
            let mut rig = Rig::armed(false);
            rig.fixture.displays.push(Display { id: 2, x: -2400.0, y: 0.0, width: 2400.0, height: 1080.0, scale });
            rig.fixture.move_window(FIXTURE_WINDOW, -2000.0);
            let reply = rig.show(json!({ "ref": 5 }));
            assert_eq!(reply["ok"], true, "scale {scale}: {reply}");
            let shown = &reply["evidence"]["highlight"];
            assert_eq!(shown["screen"], json!([-1880.0, 240.0, 80.0, 28.0]), "scale {scale}: points are points, whatever the pixels");
            assert_eq!(shown["at"], json!([20.0, 160.0, 80.0, 28.0]), "scale {scale}: its place in its window goes with the window");
        }
        // A screen whose scale the system cannot tell is not one that anything is pointed at on.
        let mut rig = Rig::armed(false);
        rig.fixture.displays.push(Display { id: 2, x: -2400.0, y: 0.0, width: 2400.0, height: 1080.0, scale: 0.0 });
        rig.fixture.move_window(FIXTURE_WINDOW, -2000.0);
        let frame = rig.frame();
        let reply = rig.ask(rig.request("show", json!({ "frame": frame, "selector": { "ref": 5 } })));
        assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), Refusal::DisplayChanged.code()), "{reply}");
        assert_eq!(highlight_in(&rig.session, &rig.fixture), None);
    }

    #[test]
    fn the_adapter_only_sends_reviewed_keys_to_the_focused_process() {
        let source = include_str!("attended_mac.rs");
        let code = source.split("#[cfg(test)]").next().expect("the code comes first");
        for word in [
            "CGEventPost",
            "CGEventCreateMouseEvent",
            "CGEventCreateKeyboardEvent",
            "CGWarpMouseCursorPosition",
            "osascript",
            "System Events",
            "cliclick",
            "enigo",
            "Desktop",
            "move_to",
            "type_text",
            "new_mouse_event",
            "new_keyboard_event",
            "CGEvent::new",
            ".post(",
        ] {
            assert!(!code.contains(word), "the adapter names `{word}`");
        }
        // Recognized review shortcuts must not also submit in the focused app.
        assert!(code.contains("CGEventTapOptions::Default"));
        assert!(code.contains("controls::approve()") && code.contains("controls::point_here("));
        // Of the platform it uses the list of windows, the app in front, the tree, the press of one element, and (for the pictures) the
        // permission, the capture and the shrinking of one. Keys have a separate checked AX receiver. The last three came with the
        // pictures. The three names of the listening (`watch`, `unwatch`, `watching`) in the list below came with the take-over: they hear the
        // person and do nothing to the computer. The press is `press_element_if`, which judges what it finds before it presses; the plain
        // `press_element` of the command line is not used.
        let mut used: Vec<&str> = code
            .split("platform::")
            .skip(1)
            .filter_map(|rest| rest.split(|letter: char| !(letter.is_alphanumeric() || letter == '_')).next())
            .collect();
        used.sort_unstable();
        used.dedup();
        // The host can raise the shared window and verify its focus. Bounded captures use capture::window, and trees read through super::tree::mac::read_shared_tree.
        assert_eq!(used, ["bring_forward", "can_control", "can_record", "front", "press_element_if", "resize", "window_focused", "windows"]);
        // And what it is given to do with the computer is only this. MENDED to the new fact (a screen is given as bytes and never as a file, and
        // nothing is pictured while a password may be being typed): `display_picture` is gone, `display_png` and `secure_input` are new, and
        // both only read: neither moves the mouse, types or posts anything. MENDED again for a window given as bytes: `window_png` is new and
        // is what `window_picture` is, a picture by the window's number that is returned and not left on the disk.
        let seam = code.split("trait Mac {").nth(1).and_then(|rest| rest.split("\n}\n").next()).expect("the seam of the platform");
        let mut names: Vec<&str> = seam
            .lines()
            .filter_map(|line| line.trim().strip_prefix("fn "))
            .filter_map(|rest| rest.split('(').next())
            .collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "bring_forward",
                "can_control",
                "can_record",
                "can_watch",
                "display_png",
                "displays",
                "front",
                // The focused AX receiver can now take one reviewed chord.
                "key",
                // Closed commands are read separately from the shared window tree.
                "menus",
                "note",
                "now_ms",
                "own_pid",
                "picture_dir",
                "press",
                // The native receiver also supports AX field writes and scroll steps.
                "replace_field",
                "scroll",
                "secure_input",
                // The first window read can wait for lazy controls. It adds no input capability.
                "settle_window_controls",
                "started",
                "tree",
                "unwatch",
                // Bounded once-per-launch AX wake for sparse browser or Electron windows. It adds no input capability.
                "wake_web",
                "watch",
                "watching",
                "window_focused",
                "window_picture",
                "window_png",
                "windows"
            ]
        );
    }

    #[test]
    fn a_window_that_has_a_twin_is_not_told_apart_and_nothing_is_done_in_it() {
        let mut rig = Rig::armed(true);
        let twin = Window { id: 61, ..rig.fixture.windows[0].clone() };
        rig.fixture.windows.push(twin);
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "window_ambiguous");
        let act = rig.request("act", json!({ "frame": "f1.0", "selector": { "ref": 5 }, "action": "press" }));
        assert_eq!(code(&rig.ask(act)), "window_ambiguous");
        assert!(rig.fixture.pressed.is_empty());
        assert_eq!(rig.fixture.trees_read.get(), 0, "not even a look at either of them");
        // The host cannot name it or arm it either.
        rig.ask(rig.request("stop", json!({})));
        assert!(matches!(bind_in(&mut rig.session, &rig.fixture, FIXTURE_WINDOW), Err(Refusal::TwinWindow)));
        let again = grant(&rig.bound, true);
        assert!(matches!(arm_in(&mut rig.session, &mut rig.fixture, again), Err(Refusal::TwinWindow)));
        // A window that differs by its title, by more than two points, by its app, or that cannot be seen is not a twin.
        type Change = fn(&mut Window);
        let cases: [(&str, Change); 4] = [
            ("title", |window| window.title = "Another Window".into()),
            ("place", |window| window.x += 3.0),
            ("app", |window| window.pid = 7500),
            ("glass", |window| window.alpha = 0.0),
        ];
        for (what, change) in cases {
            let mut rig = Rig::armed(true);
            let mut other = Window { id: 61, ..rig.fixture.windows[0].clone() };
            change(&mut other);
            rig.fixture.windows.push(other);
            assert_eq!(rig.ask(rig.request("preview", json!({})))["ok"], true, "a window that differs in its {what}");
        }
    }

    #[test]
    fn elements_that_are_not_in_the_approved_window_are_not_read() {
        let mut rig = Rig::armed(true);
        // The system guessed another window of the app: its elements are somewhere else on the screen.
        shift(rig.fixture.trees.get_mut(&FIXTURE_WINDOW).expect("the form"), 1000.0);
        let reply = rig.ask(rig.request("preview", json!({})));
        assert_eq!(code(&reply), "tree_mismatch", "{reply}");
        assert!(reply.get("tree").is_none_or(Value::is_null), "nothing of that window is shown: {reply}");
        let act = rig.request("act", json!({ "frame": "f1.0", "selector": { "ref": 5 }, "action": "press" }));
        assert_eq!(code(&rig.ask(act)), "tree_mismatch");
        assert_eq!(code(&rig.ask(rig.request("show", json!({ "selector": { "ref": 5 } })))), "tree_mismatch");
        // Elements that have no place cannot be told to be in the window.
        let mut rig = Rig::armed(true);
        rig.fixture.trees.get_mut(&FIXTURE_WINDOW).expect("the form")[0].frame = None;
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "tree_mismatch");
        // A window with nothing in it has nothing to give away.
        rig.fixture.trees.insert(FIXTURE_WINDOW, Vec::new());
        let reply = rig.ask(rig.request("preview", json!({})));
        assert_eq!((reply["ok"].as_bool(), reply["evidence"]["elements"].as_u64()), (Some(true), Some(0)), "{reply}");
        // Scrolled-away content is inside an element that is itself in the window: the roots are what count.
        let mut rig = Rig::armed(true);
        rig.fixture.trees.get_mut(&FIXTURE_WINDOW).expect("the form")[0].children[0].frame = Some((100.0, 3000.0, 300.0, 20.0));
        assert_eq!(rig.ask(rig.request("preview", json!({})))["ok"], true);
    }

    #[test]
    fn a_window_with_a_tree_to_work_with_is_not_pictured() {
        let mut rig = Rig::armed(true);
        let reply = rig.ask(rig.request("preview", json!({})));
        assert_eq!(reply["ok"], true, "{reply}");
        assert!(reply["evidence"].get("image").is_none(), "the tree is enough: {reply}");
        assert_eq!(rig.fixture.pictures_taken, 0);
    }

    // Mended to the new fact: a window used to be pictured by the adapter itself wherever its tree said little, which was a capture that no one had asked for.
    // A picture of a window is made now only for a look that asks for it, after the tree, and its absence is a refusal in a word and not a note.
    #[test]
    fn a_window_is_pictured_only_when_a_look_asks_for_the_picture_of_the_look_it_holds() {
        let mut rig = Rig::armed(true);
        // A canvas: one element with no name and nothing to press, so the tree says as little as a tree can.
        rig.fixture.trees.insert(FIXTURE_WINDOW, vec![node("AXGroup", "", (100.0, 100.0, 500.0, 300.0))]);
        let reply = rig.ask(rig.request("preview", json!({})));
        assert_eq!(reply["ok"], true, "{reply}");
        assert!(reply["evidence"].get("image").is_none(), "a look that did not ask for a picture is not given one: {reply}");
        assert_eq!(rig.fixture.pictures_taken, 0, "and nothing was captured for it");
        let frame = reply["evidence"]["frame"].as_str().expect("a frame").to_string();
        let asked = rig.request("preview", json!({ "frame": frame, "image": true }));
        let reply = rig.ask(asked.clone());
        assert_eq!(reply["ok"], true, "{reply}");
        assert!(reply["tree"].as_str().is_some(), "the tree comes first, and goes with the picture: {reply}");
        let image = &reply["evidence"]["image"];
        assert_eq!(image["available"], true, "{reply}");
        assert_eq!((image["width"].as_u64(), image["height"].as_u64()), (Some(600), Some(400)));
        let path = PathBuf::from(image["path"].as_str().expect("a path"));
        assert!(path.starts_with(&rig.fixture.pictures_in) && path.exists());
        assert_eq!((rig.fixture.pictures_taken, rig.fixture.pictured_ids.clone()), (1, vec![FIXTURE_WINDOW]));
        // Without the permission the look that asked is refused in the word for it, and nothing is made.
        rig.fixture.record = false;
        let reply = rig.ask(asked);
        assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), "no_recording"), "{reply}");
        assert!(reply.get("tree").is_none_or(Value::is_null) && reply["evidence"].get("image").is_none(), "{reply}");
        assert_eq!(rig.fixture.pictures_taken, 1);
    }

    /// A window whose tree is as little as a tree can be and holds no password field: what stands between a request for its picture and the picture is the request.
    fn a_canvas(rig: &mut Rig) {
        rig.fixture.trees.insert(FIXTURE_WINDOW, vec![node("AXGroup", "", (100.0, 100.0, 500.0, 300.0))]);
    }

    #[test]
    fn a_look_that_does_not_ask_for_a_picture_makes_none_whatever_its_tree_says() {
        // A full form, a canvas, and a window with nothing in it: none is pictured, whether the look says `image: false` or says nothing of it.
        for (what, tree) in [("a form", form()), ("a canvas", vec![node("AXGroup", "", (100.0, 100.0, 500.0, 300.0))]), ("nothing", Vec::new())] {
            let mut rig = Rig::armed(true);
            rig.fixture.trees.insert(FIXTURE_WINDOW, tree);
            let frame = rig.frame();
            for more in [json!({}), json!({ "frame": frame, "image": false })] {
                let reply = rig.ask(rig.request("preview", more));
                assert_eq!(reply["ok"], true, "{what}: {reply}");
                assert!(reply["evidence"].get("image").is_none(), "{what}: {reply}");
            }
            assert_eq!((rig.fixture.pictures_taken, rig.fixture.pictured_ids.len()), (0, 0), "{what}");
        }
    }

    #[test]
    fn a_picture_that_is_asked_for_in_a_way_that_is_not_understood_is_refused_and_nothing_is_captured() {
        let mut rig = Rig::armed(true);
        a_canvas(&mut rig);
        let frame = rig.frame();
        let no_frame = rig.request("preview", json!({ "image": true }));
        let reply = rig.ask(no_frame);
        assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), "bad_request"), "no frame to picture: {reply}");
        let table = [
            ("a word and not a flag", json!({ "image": "yes" })),
            ("a number and not a flag", json!({ "image": 1 })),
            ("nothing and not a flag", json!({ "image": null })),
            // MENDED to the new fact: a picture of a screen is asked for like this too, with a lease for a screen (`tests/display.rs`), so the
            // row that refused `scope: display` is gone; and a size and a weight are asked for a window now as well (it is given as bytes then,
            // `tests/window.rs`), so the row that refused them is gone too. What stays refused is a size that is not a number.
            ("a size that is not a number", json!({ "image": { "max_side": "big", "max_bytes": 1000 } })),
        ];
        for (what, more) in table {
            let mut asked = rig.request("preview", json!({ "frame": frame }));
            if let (Some(into), Some(from)) = (asked.as_object_mut(), more.as_object()) {
                into.extend(from.clone());
            }
            let reply = rig.ask(asked);
            assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), "bad_request"), "{what}: {reply}");
        }
        // Only a look takes a picture: the rest of the ops are refused for the key, and nothing is done by them.
        let save = json!({ "role": "AXButton", "label": "Save" });
        for op in ["show", "act", "replay"] {
            let asked = rig.request(op, json!({ "frame": frame, "image": true, "selector": save, "action": "press" }));
            assert_eq!(code(&rig.ask(asked)), "bad_request", "{op}");
        }
        assert!(rig.fixture.pressed.is_empty());
        assert_eq!((rig.fixture.pictures_taken, rig.fixture.pictured_ids.len()), (0, 0));
    }

    #[test]
    fn a_picture_of_a_look_that_is_old_or_of_a_window_that_shows_a_password_is_refused_and_nothing_is_captured() {
        let mut rig = Rig::armed(true);
        a_canvas(&mut rig);
        let old = rig.frame();
        // The window changed after the look that the agent holds the tree of, and a frame that was never given is not one either.
        rig.fixture.trees.get_mut(&FIXTURE_WINDOW).expect("a tree").push(button("New", (100.0, 100.0, 50.0, 20.0)));
        for frame in [old, "f1.000000000000000000000000".to_string()] {
            let reply = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
            assert_eq!(code(&reply), "stale_frame", "{reply}");
            assert!(reply.get("tree").is_none_or(Value::is_null), "no tree of a look that the agent did not ask about: {reply}");
        }
        assert_eq!(rig.fixture.pictures_taken, 0);
        // The look as it is now is pictured.
        let frame = rig.frame();
        assert_eq!(rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })))["ok"], true);
        assert_eq!(rig.fixture.pictures_taken, 1);
        // A password field anywhere in the tree, however deep, is in the picture: it cannot be hidden here, so the window is not pictured.
        let mut rig = Rig::armed(true);
        let deep = node("AXGroup", "", (100.0, 100.0, 300.0, 100.0));
        let mut field = node("AXSecureTextField", "", (120.0, 120.0, 100.0, 20.0));
        field.value = Some("fixture-secret-value".into());
        rig.fixture.trees.insert(FIXTURE_WINDOW, vec![AxNode { children: vec![AxNode { children: vec![field], ..deep.clone() }], ..deep }]);
        let frame = rig.frame();
        let reply = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
        assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), "secret_in_view"), "{reply}");
        assert!(!reply.to_string().contains("fixture-secret-value") && reply.get("tree").is_none_or(Value::is_null), "{reply}");
        assert_eq!(rig.fixture.pictures_taken, 0);
        // Looking goes on all the same, with the field in the tree and its value not in it.
        let reply = rig.ask(rig.request("preview", json!({})));
        assert_eq!(reply["ok"], true, "{reply}");
        assert!(!reply.to_string().contains("fixture-secret-value"), "{reply}");
    }

    #[test]
    fn a_picture_follows_the_window_and_the_lease_that_were_approved_and_nothing_is_captured_otherwise() {
        type Change = fn(&mut Rig);
        let cases: [(&str, Change, &str); 14] = [
            ("the window was closed", |r| r.fixture.windows.retain(|window| window.id != FIXTURE_WINDOW), "window_gone"),
            (
                "another process came to have its number",
                |r| {
                    r.fixture.windows[0].pid = 9100;
                    r.fixture.started.insert(9100, FIXTURE_STARTED);
                },
                "window_gone",
            ),
            ("its process was started again under the same pid", |r| { r.fixture.started.insert(FIXTURE_PID, FIXTURE_STARTED + 5); }, "window_gone"),
            ("it was made clear glass", |r| r.fixture.windows[0].alpha = 0.0, "window_gone"),
            (
                "a window of the same app, title and place came",
                |r| {
                    let twin = Window { id: 61, ..r.fixture.windows[0].clone() };
                    r.fixture.windows.push(twin);
                },
                "window_ambiguous",
            ),
            ("what is read of it is not in it", |r| shift(r.fixture.trees.get_mut(&FIXTURE_WINDOW).expect("a tree"), 5000.0), "tree_mismatch"),
            ("the screens were set up again", |r| r.fixture.displays[0].scale = 1.0, "stale_frame"),
            ("the person took the mouse", |r| { r.session.interlock.pause(Why::Manual); }, "paused"),
            ("the person took the lease back", |r| { r.session.interlock.revoke(); }, "revoked"),
            ("the lease ran out", |r| r.fixture.clock += 601_000, "expired"),
            ("accessibility was taken away", |r| r.fixture.control = false, "no_accessibility"),
            ("the permission to record was taken away", |r| r.fixture.record = false, "no_recording"),
            ("it is not the generation that was approved", |r| r.bound.generation = "c1.0000000000000000".into(), "context_mismatch"),
            ("it is not the window that was approved", |r| r.bound.window = "w9.9.9".into(), "context_mismatch"),
        ];
        for (what, change, wanted) in cases {
            let mut rig = Rig::armed(true);
            add_decoys(&mut rig.fixture);
            a_canvas(&mut rig);
            let frame = rig.frame();
            change(&mut rig);
            let reply = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
            assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), wanted), "{what}: {reply}");
            assert!(reply["evidence"].get("image").is_none() && reply.get("tree").is_none_or(Value::is_null), "{what}: {reply}");
            assert_eq!((rig.fixture.pictures_taken, rig.fixture.pictured_ids.len()), (0, 0), "{what}");
            only_the_approved_window_was_touched(&rig, what);
        }
        // The Thread and the lease are the host's too: another one that is said is not the one that was approved.
        for (what, more) in [("another Thread", json!({ "thread": "thread-9" })), ("another lease", json!({ "lease": "lease-9" }))] {
            let mut rig = Rig::armed(true);
            a_canvas(&mut rig);
            let frame = rig.frame();
            let mut asked = rig.request("preview", json!({ "frame": frame, "image": true }));
            if let (Some(into), Some(from)) = (asked.as_object_mut(), more.as_object()) {
                into.extend(from.clone());
            }
            let reply = rig.ask(asked);
            assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), "context_mismatch"), "{what}: {reply}");
            assert_eq!(rig.fixture.pictures_taken, 0, "{what}");
        }
        // The same request is given its picture when nothing has changed: it is what happened that refused it.
        let mut rig = Rig::armed(true);
        add_decoys(&mut rig.fixture);
        a_canvas(&mut rig);
        let frame = rig.frame();
        let reply = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!((rig.fixture.pictures_taken, rig.fixture.pictured_ids.clone()), (1, vec![FIXTURE_WINDOW]));
        only_the_approved_window_was_touched(&rig, "a picture that is given");
    }

    #[test]
    fn a_picture_is_given_only_while_the_window_is_the_one_that_was_looked_at() {
        // The system pictures a number and gives what has the number when it does: the window is found again after the picture is made, and what
        // was made of one that is not the window that was looked at is taken away.
        type Happens = fn(&mut Fixture);
        let cases: [(&str, Happens, &str); 7] = [
            ("it was closed", |f| f.windows.retain(|window| window.id != FIXTURE_WINDOW), "window_gone"),
            (
                "another process came to have its number",
                |f| {
                    f.windows[0].pid = 9100;
                    f.started.insert(9100, FIXTURE_STARTED);
                },
                "window_gone",
            ),
            ("its process was started again under the same pid", |f| { f.started.insert(FIXTURE_PID, FIXTURE_STARTED + 5); }, "window_gone"),
            ("it was made wider", |f| f.windows[0].width += 40.0, "stale_frame"),
            ("it was made lower", |f| f.windows[0].height -= 40.0, "stale_frame"),
            ("it was moved", |f| f.windows[0].x += 30.0, "stale_frame"),
            (
                "a window of the same app, title and place came",
                |f| {
                    let twin = Window { id: 61, ..f.windows[0].clone() };
                    f.windows.push(twin);
                },
                "window_ambiguous",
            ),
        ];
        for (what, happens, wanted) in cases {
            let mut rig = Rig::armed(true);
            a_canvas(&mut rig);
            let frame = rig.frame();
            rig.fixture.while_pictured = Some(Box::new(happens));
            let reply = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
            assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), wanted), "{what}: {reply}");
            assert!(reply["evidence"].get("image").is_none() && reply.get("tree").is_none_or(Value::is_null), "{what}: {reply}");
            assert_eq!(rig.fixture.pictures_taken, 1, "{what}: it was asked for, and not given");
            assert!(rig.session.pictures.kept.is_empty(), "{what}: none is kept");
            assert_eq!(std::fs::read_dir(&rig.fixture.pictures_in).map(Iterator::count).unwrap_or(0), 0, "{what}: nothing is left on the disk");
            only_the_approved_window_was_touched(&rig, what);
        }
        // A window that moved while its elements were read is found out before anything is made.
        let mut rig = Rig::armed(true);
        a_canvas(&mut rig);
        let frame = rig.frame();
        let reads = rig.fixture.windows_read.get();
        rig.fixture.window_moves_at.set(Some(reads + 2));
        let reply = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
        assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), "stale_frame"), "{reply}");
        assert_eq!(rig.fixture.pictures_taken, 0, "nothing was made of a window that was not where it was looked at");
        // Where it is now is where the next look finds it, and that look is pictured.
        rig.fixture.window_moves_at.set(None);
        rig.fixture.move_window(FIXTURE_WINDOW, 30.0);
        let frame = rig.frame();
        let reply = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!((rig.fixture.pictures_taken, rig.session.pictures.kept.len()), (1, 1));
    }

    #[test]
    fn a_window_that_is_covered_is_pictured_by_itself_and_is_not_pointed_at_or_pressed() {
        let mut rig = Rig::armed(true);
        rig.fixture.trees.insert(FIXTURE_WINDOW, vec![node("AXGroup", "", (100.0, 100.0, 500.0, 300.0)), button("Save", (120.0, 240.0, 80.0, 28.0))]);
        // A window of another app over all of it.
        rig.fixture.put_in_front(90, (100.0, 80.0, 600.0, 400.0), 1.0);
        let frame = rig.frame();
        let reply = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
        assert_eq!(reply["ok"], true, "{reply}");
        let image = &reply["evidence"]["image"];
        assert_eq!((image["width"].as_u64(), image["height"].as_u64()), (Some(600), Some(400)), "the window's own size, whatever is over it");
        assert_eq!(rig.fixture.pictured_ids, vec![FIXTURE_WINDOW], "it is asked for by its number, and nothing else is pictured");
        // What a person could not see is not pointed at, and is not pressed.
        let save = json!({ "role": "AXButton", "label": "Save" });
        let show = rig.request("show", json!({ "frame": frame, "selector": save }));
        assert_eq!(code(&rig.ask(show)), "occluded");
        assert_eq!(highlight_in(&rig.session, &rig.fixture), None);
        let act = rig.request("act", json!({ "frame": frame, "selector": save, "action": "press" }));
        assert_eq!(code(&rig.ask(act)), "occluded");
        assert!(rig.fixture.pressed.is_empty());
    }

    #[test]
    fn what_was_seen_of_a_window_before_a_press_is_not_on_offer_after_it() {
        let mut rig = Rig::armed(true);
        rig.fixture.trees.insert(FIXTURE_WINDOW, vec![node("AXGroup", "", (100.0, 100.0, 500.0, 300.0)), button("Save", (120.0, 240.0, 80.0, 28.0))]);
        let save = json!({ "role": "AXButton", "label": "Save" });
        let frame = rig.frame();
        let before = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
        let old = PathBuf::from(before["evidence"]["image"]["path"].as_str().expect("a path"));
        assert!(old.exists(), "{before}");
        let show = rig.request("show", json!({ "frame": frame, "selector": save }));
        assert_eq!(rig.ask(show)["ok"], true);
        assert!(highlight_in(&rig.session, &rig.fixture).is_some());
        let press = rig.request("act", json!({ "frame": frame, "selector": save, "action": "press" }));
        let reply = rig.ask(press);
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(rig.fixture.pressed.len(), 1);
        // The press is made: the window is not what the picture shows, and nothing points at what was pressed.
        assert!(!old.exists(), "the picture from before the press is gone");
        assert!(rig.session.pictures.kept.is_empty());
        assert_eq!(highlight_in(&rig.session, &rig.fixture), None);
        // The window shows something new. The look from before is no look to picture it by, and a new one is.
        rig.fixture.trees.get_mut(&FIXTURE_WINDOW).expect("a tree").push(node("AXStaticText", "Saved", (120.0, 300.0, 80.0, 20.0)));
        let stale = rig.request("preview", json!({ "frame": frame, "image": true }));
        assert_eq!(code(&rig.ask(stale)), "stale_frame");
        let fresh = rig.frame();
        assert_ne!(fresh, frame);
        let after = rig.ask(rig.request("preview", json!({ "frame": fresh, "image": true })));
        assert_eq!(after["ok"], true, "{after}");
        let new = PathBuf::from(after["evidence"]["image"]["path"].as_str().expect("a path"));
        assert!(new.exists() && new != old);
        assert_eq!(rig.session.pictures.kept, vec![new]);
    }

    #[test]
    fn a_screen_is_looked_at_only_under_a_lease_of_its_own_and_never_worked_on() {
        let mut rig = Rig::on_shown_screen();
        let reply = rig.ask(rig.request("preview", json!({ "scope": "display" })));
        assert_eq!(reply["ok"], true, "{reply}");
        assert!(reply.get("tree").is_none(), "a screen has no tree");
        let evidence = &reply["evidence"];
        assert_eq!(evidence["display"], json!({ "at": [0.0, 0.0, 1440.0, 900.0], "scale": 2.0 }));
        // MENDED to the new fact: a look at a screen says which screen it is and gives the word for the look, and no picture; a picture is a
        // second ask for that word, and only after the person's yes (`tests/display.rs`). It used to be a picture, as a file, on the first look.
        assert!(evidence.get("image").is_none(), "{reply}");
        assert!(evidence["frame"].as_str().is_some_and(|frame| frame.starts_with("f1.")), "{reply}");
        // The lease is for the screen: not for a window, and nothing in it acts.
        let window = rig.request("preview", json!({}));
        assert_eq!(code(&rig.ask(window)), "scope");
        for op in ["act", "replay"] {
            let request = rig.request(op, json!({ "scope": "display", "frame": "f1.0", "selector": { "ref": 1 }, "action": "press" }));
            assert_eq!(code(&rig.ask(request)), "view_only", "{op}");
        }
        let show = rig.request("show", json!({ "scope": "display", "selector": { "ref": 1 } }));
        assert_eq!(code(&rig.ask(show)), "scope");
        assert!(rig.fixture.pressed.is_empty());
        assert_eq!(rig.fixture.trees_read.get(), 0, "no window was read");
        // A grant for a screen that says it may act is not taken for one that may.
        let mut fixture = Fixture::new();
        let mut session = Session::new(Arc::new(Interlock::new()));
        let bound = bind_display_in(&fixture, 1).expect("bound");
        let target = Target::Display { display: bound.window.clone(), generation: bound.generation.clone() };
        let acts = Grant { thread: "thread-1".into(), lease: "lease-1".into(), target, acts: true, seconds: 600 };
        assert!(matches!(arm_in(&mut session, &mut fixture, acts), Err(Refusal::BadRequest(_))));
        assert_eq!(session.state(), State::Idle);
        // Going on after a pause is for the screen too, and needs no window in front.
        rig.fixture.front = in_front(9000);
        rig.ask(rig.request("pause", json!({})));
        rig.session.interlock.allow_resume();
        assert_eq!(rig.ask(rig.request("resume", json!({ "scope": "display" })))["ok"], true);
        assert_eq!(rig.ask(rig.request("preview", json!({ "scope": "display" })))["ok"], true);
    }

    #[test]
    fn a_window_lease_does_not_look_at_the_screen_and_a_screen_lease_does_not_name_a_window() {
        let mut rig = Rig::armed(true);
        let request = rig.request("preview", json!({ "scope": "display" }));
        assert_eq!(code(&rig.ask(request)), "scope");
        assert_eq!(rig.fixture.pictures_taken, 0);
        assert_eq!(display_id("d1.1"), Some(1));
        for token in ["d1.0", "d1.x", "d1.", "w1.1.2.3", "1", ""] {
            assert_eq!(display_id(token), None, "{token}");
        }
        let window = Rig::on_screen();
        assert_eq!(window.bound.window, "d1.1");
        assert!(window.bound.generation.starts_with("c1."));
        assert!(bind_display(u32::MAX).is_err(), "no screen of this computer has that number");
    }

    #[test]
    fn a_screen_that_was_set_up_again_or_cannot_be_recorded_is_not_pictured() {
        // MENDED to the new fact: a change of the screens ends the person's yes, so a look is refused for the change and then for the missing
        // yes, until the person says yes again; and a look needs no permission to record, while a picture does.
        let mut rig = Rig::on_shown_screen();
        let look = |rig: &mut Rig| {
            let request = rig.request("preview", json!({ "scope": "display" }));
            rig.ask(request)
        };
        rig.fixture.displays[0].scale = 1.0;
        assert_eq!(code(&look(&mut rig)), "display_changed");
        rig.fixture.displays[0].scale = 2.0;
        assert_eq!(code(&look(&mut rig)), "needs_approval", "the yes was to the screen as it was, and does not come back with it");
        rig.agree();
        assert_eq!(look(&mut rig)["ok"], true, "back as it was, and said yes to again");
        // A screen plugged in is another setup, and so is one taken out.
        rig.fixture.displays.push(Display { id: 2, x: 1440.0, y: 0.0, width: 1920.0, height: 1080.0, scale: 1.0 });
        assert_eq!(code(&look(&mut rig)), "display_changed");
        rig.fixture.displays.pop();
        rig.agree();
        rig.fixture.displays.clear();
        assert_eq!(code(&look(&mut rig)), "off_screen");
        assert_eq!(code(&look(&mut rig)), "needs_approval");
        // The host cannot name a screen that is not there, or one whose scale is not told.
        let fixture = Fixture::new();
        assert!(matches!(bind_display_in(&fixture, 9), Err(Refusal::OffScreen)));
        let mut blind = Fixture::new();
        blind.displays[0].scale = 0.0;
        assert!(matches!(bind_display_in(&blind, 1), Err(Refusal::DisplayChanged)));
        // A screen that has no permission to be recorded is looked at all the same: a picture of it is refused with its own word, and nothing
        // is made.
        let mut rig = Rig::on_shown_screen();
        rig.fixture.record = false;
        let frame = rig.screen_frame();
        assert_eq!(code(&rig.screen_picture(&frame, json!(true))), "no_recording");
        assert_eq!(rig.fixture.pictures_taken, 0);
        // A generation that is not the one of the screens as they are is not armed.
        let mut session = Session::new(Arc::new(Interlock::new()));
        let mut fixture = Fixture::new();
        let target = Target::Display { display: "d1.1".into(), generation: "c1.0000000000000000".into() };
        let grant = Grant { thread: "thread-1".into(), lease: "lease-1".into(), target, acts: false, seconds: 600 };
        assert!(matches!(arm_in(&mut session, &mut fixture, grant), Err(Refusal::Mismatch("generation"))));
    }

    #[test]
    fn pictures_are_few_and_go_when_the_lease_is_paused_or_ends() {
        // MENDED to the new fact: a screen is never given as a file, so the pictures that are kept are the window's. The test used a screen.
        let mut rig = Rig::armed(true);
        a_canvas(&mut rig);
        let frame = rig.frame();
        let mut paths = Vec::new();
        for _ in 0..5 {
            let reply = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
            paths.push(PathBuf::from(reply["evidence"]["image"]["path"].as_str().expect("a path")));
        }
        let alive: Vec<bool> = paths.iter().map(|path| path.exists()).collect();
        assert_eq!(alive, [false, false, true, true, true], "the last {} are kept", Pictures::MOST);
        rig.ask(rig.request("pause", json!({})));
        assert!(paths.iter().all(|path| !path.exists()), "a pause takes them away");
        rig.session.interlock.allow_resume();
        assert_eq!(rig.ask(rig.request("resume", json!({})))["ok"], true);
        let frame = rig.frame();
        let reply = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
        let one = PathBuf::from(reply["evidence"]["image"]["path"].as_str().expect("a path"));
        assert!(one.exists());
        rig.ask(rig.request("stop", json!({})));
        assert!(!one.exists(), "and so does the end of the lease");
    }

    #[test]
    fn the_folder_of_pictures_is_looked_at_again_for_every_picture_and_one_that_was_taken_is_refused() {
        // MENDED to the new fact: a screen is never given as a file, so the folder is the window's. The test used a screen.
        let mut rig = Rig::armed(true);
        a_canvas(&mut rig);
        let frame = rig.frame();
        for _ in 0..2 {
            let reply = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
            assert_eq!(reply["ok"], true, "{reply}");
        }
        assert_eq!(rig.fixture.picture_dirs_asked, 2, "the folder is asked for with each picture and not kept from the first");
        // Someone has made the name theirs since the lease began: the next picture is refused, and nothing is written there.
        rig.fixture.picture_dir_taken = true;
        let reply = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
        assert_eq!(reply["ok"], false, "{reply}");
        assert_eq!(code(&reply), "platform", "{reply}");
        assert!(reply["evidence"].get("image").is_none(), "{reply}");
        assert_eq!(rig.fixture.pictures_taken, 2, "no picture was made in it");
        assert_eq!(rig.session.pictures.kept.len(), 2, "and the two before it are as they were");
    }

    #[test]
    fn a_picture_made_while_the_person_took_over_is_dropped_and_not_given() {
        // MENDED to the new fact: the same for a screen is in `tests/display.rs`, where the picture is made after the person's yes; this one is the
        // window's, which a look asked to have pictured.
        let mut rig = Rig::armed(true);
        rig.fixture.trees.insert(FIXTURE_WINDOW, vec![node("AXGroup", "", (100.0, 100.0, 500.0, 300.0))]);
        let frame = rig.frame();
        rig.fixture.takes_over = Some(rig.session.interlock.clone());
        let reply = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
        assert_eq!(code(&reply), "interrupted", "{reply}");
        assert!(reply["evidence"].get("image").is_none() && reply.get("tree").is_none_or(Value::is_null), "{reply}");
        assert_eq!(std::fs::read_dir(&rig.fixture.pictures_in).map(Iterator::count).unwrap_or(0), 0);
    }

    #[test]
    fn the_folder_of_pictures_is_the_persons_own_and_closed_to_others() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("cursio-attended-test-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir(&base).expect("a folder to try in");
        let dir = base.join("pictures");
        private_dir(&dir).expect("made");
        assert_eq!(std::fs::metadata(&dir).expect("there").permissions().mode() & 0o777, 0o700);
        private_dir(&dir).expect("one that is there already, and is the person's own, is used");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).expect("opened");
        assert!(private_dir(&dir).is_err(), "one that others can open is not used");
        let link = base.join("link");
        std::os::unix::fs::symlink(&dir, &link).expect("a link");
        assert!(private_dir(&link).is_err(), "a link is not a folder of one's own");
        let _ = std::fs::remove_dir_all(&base);
    }

    // ---- the person's hands ---------------------------------------------------------------------------------

    fn heard(kind: Kind) -> Input {
        Input { kind, from_pid: 0, mark: 0, key: 0, moved: 0.0 }
    }

    fn drift(by: f64) -> Input {
        Input { moved: by, ..heard(Kind::Move) }
    }

    /// What listens to the person's hands, when the lease of the rig has been running for a good while.
    fn settled(rig: &mut Rig) -> Takeover {
        rig.fixture.clock += 10_000;
        Takeover::new(i64::from(rig.fixture.own_pid))
    }

    #[test]
    fn a_button_a_key_a_drag_or_a_scroll_by_the_person_pauses_the_lease_and_what_was_asked_is_dropped() {
        for kind in [Kind::Press, Kind::KeyDown, Kind::Drag, Kind::Scroll] {
            let mut rig = Rig::armed(true);
            let old = rig.frame();
            let mut takeover = settled(&mut rig);
            assert_eq!(takeover.hear(heard(kind), rig.fixture.clock, &rig.session.interlock), Heard::Took, "{kind:?}");
            assert_eq!(state_of(&rig), State::Paused(Why::Manual), "{kind:?}");
            let request = rig.request("act", json!({ "frame": old, "selector": { "ref": 5 }, "action": "press" }));
            assert_eq!(code(&rig.ask(request)), "paused", "{kind:?}");
            assert!(rig.fixture.pressed.is_empty(), "{kind:?}");
        }
    }

    #[test]
    fn a_bump_of_the_mouse_is_not_a_hand_on_it_but_a_long_move_is() {
        let mut rig = Rig::armed(true);
        let mut takeover = settled(&mut rig);
        let at = rig.fixture.clock;
        // Nine points stay below the new ten-point takeover threshold.
        for n in 0..9 {
            assert_eq!(takeover.hear(drift(1.0), at + n * 90, &rig.session.interlock), Heard::Nothing);
        }
        assert_eq!(state_of(&rig), State::Running);
        assert_eq!(takeover.hear(drift(1.0), at + 950, &rig.session.interlock), Heard::Took, "ten points inside a second");
        assert_eq!(state_of(&rig), State::Paused(Why::Manual));
        // A mouse that creeps never adds up: each second begins afresh.
        let mut rig = Rig::armed(true);
        let mut takeover = settled(&mut rig);
        let mut now = rig.fixture.clock;
        for _ in 0..200 {
            now += DRIFT_MS + 100;
            assert_eq!(takeover.hear(drift(9.0), now, &rig.session.interlock), Heard::Nothing);
        }
        assert_eq!(state_of(&rig), State::Running);
    }

    #[test]
    fn what_lets_go_and_the_first_moments_of_a_lease_are_no_take_over() {
        let mut rig = Rig::armed(true);
        let mut takeover = Takeover::new(i64::from(rig.fixture.own_pid));
        let armed_at = rig.fixture.clock;
        // The yes was a click or a key that may still be letting go: the first moments are not judged.
        assert_eq!(takeover.hear(heard(Kind::KeyDown), armed_at + GRACE_MS - 1, &rig.session.interlock), Heard::Nothing);
        assert_eq!(state_of(&rig), State::Running);
        let release = heard(Kind::Release);
        assert_eq!(takeover.hear(release, armed_at + 5_000, &rig.session.interlock), Heard::Nothing, "a let-go says nothing new");
        assert_eq!(state_of(&rig), State::Running);
        assert_eq!(takeover.hear(heard(Kind::KeyDown), armed_at + GRACE_MS, &rig.session.interlock), Heard::Took);
        // A go on after a pause is a new yes, and a new moment that is not judged.
        rig.session.interlock.allow_resume();
        rig.fixture.clock = 20_000;
        assert_eq!(rig.ask(rig.request("resume", json!({})))["ok"], true);
        assert_eq!(takeover.hear(heard(Kind::Press), 20_000 + GRACE_MS - 1, &rig.session.interlock), Heard::Nothing);
        assert_eq!(takeover.hear(heard(Kind::Press), 20_000 + GRACE_MS, &rig.session.interlock), Heard::Took);
    }

    #[test]
    fn an_event_that_cursio_posted_is_not_the_persons_but_a_look_alike_is() {
        let own = Input { from_pid: 4242, mark: OWN_INPUT_MARK, ..heard(Kind::Press) };
        let mut rig = Rig::armed(true);
        let mut takeover = settled(&mut rig);
        assert_eq!(takeover.hear(own, rig.fixture.clock, &rig.session.interlock), Heard::Own);
        assert_eq!(state_of(&rig), State::Running);
        // The mark alone is a thing that another program can write, and a process alone says nothing of who is typing.
        for liar in [Input { from_pid: 4243, ..own }, Input { mark: 0, ..own }, Input { mark: OWN_INPUT_MARK + 1, ..own }] {
            let mut rig = Rig::armed(true);
            let mut takeover = settled(&mut rig);
            assert_eq!(takeover.hear(liar, rig.fixture.clock, &rig.session.interlock), Heard::Took, "{liar:?}");
            assert_eq!(state_of(&rig), State::Paused(Why::Manual), "{liar:?}");
        }
    }

    #[test]
    fn nothing_is_heard_for_a_lease_that_is_not_running() {
        let mut rig = Rig::armed(true);
        rig.session.interlock.pause(Why::Asked);
        let mut takeover = settled(&mut rig);
        assert_eq!(takeover.hear(heard(Kind::KeyDown), rig.fixture.clock, &rig.session.interlock), Heard::Nothing);
        assert_eq!(state_of(&rig), State::Paused(Why::Asked), "the first reason stays");
        let idle = Interlock::new();
        assert_eq!(takeover.hear(heard(Kind::KeyDown), 99_000, &idle), Heard::Nothing);
        assert_eq!(idle.read().0, State::Idle);
    }

    #[test]
    fn a_hand_on_the_mouse_in_the_last_instant_before_an_action_drops_it() {
        let mut rig = Rig::armed(true);
        let frame = rig.frame();
        rig.fixture.takes_over_at_front = Some(rig.session.interlock.clone());
        let request = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
        let reply = rig.ask(request);
        assert_eq!(code(&reply), "interrupted", "{reply}");
        assert!(rig.fixture.pressed.is_empty(), "the press that was asked for was never made");
        assert_eq!(state_of(&rig), State::Paused(Why::Manual));
        rig.fixture.takes_over_at_front = None;
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "paused", "and what comes after it waits");
    }

    #[test]
    fn a_pause_that_the_hands_made_takes_the_pictures_away_at_the_next_request() {
        // MENDED to the new fact: a screen is never given as a file, so the picture is the window's. The test used a screen.
        let mut rig = Rig::armed(true);
        a_canvas(&mut rig);
        let frame = rig.frame();
        let reply = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
        let path = PathBuf::from(reply["evidence"]["image"]["path"].as_str().expect("a path"));
        assert!(path.exists());
        let mut takeover = settled(&mut rig);
        assert_eq!(takeover.hear(heard(Kind::KeyDown), rig.fixture.clock, &rig.session.interlock), Heard::Took);
        assert!(path.exists(), "the thread that listens does not reach them");
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "paused");
        assert!(!path.exists());
    }

    #[test]
    fn a_lease_that_acts_is_armed_only_while_the_keyboard_and_the_mouse_can_be_watched() {
        let mut fixture = Fixture::new();
        fixture.watch_works = false;
        let mut session = Session::new(Arc::new(Interlock::new()));
        let bound = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect("the fixture window is there");
        let refused = arm_in(&mut session, &mut fixture, grant(&bound, true)).expect_err("nobody can be watched for");
        assert_eq!(refused.code(), "no_input_watch");
        assert!(session.armed.is_none());
        assert_eq!(session.state(), State::Idle, "nothing stays half armed");
        // To look only is to act on nothing, and needs no watching.
        arm_in(&mut session, &mut fixture, grant(&bound, false)).expect("a lease to look only");
        assert_eq!(fixture.watches.get(), 0);
    }

    #[test]
    fn the_watching_goes_with_the_lease_and_ends_with_it() {
        let mut rig = Rig::armed(true);
        assert_eq!((rig.fixture.watches.get(), rig.fixture.watching.get()), (1, true));
        rig.ask(rig.request("stop", json!({})));
        assert!(!rig.fixture.watching.get());
        // A lease that ran out ends it too.
        let mut rig = Rig::armed(true);
        rig.fixture.clock += 601_000;
        assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "expired");
        assert!(!rig.fixture.watching.get());
    }

    #[test]
    fn if_the_watching_stops_nothing_is_done_until_it_is_back() {
        let mut rig = Rig::armed(true);
        let frame = rig.frame();
        let act = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
        rig.fixture.watching.set(false);
        assert_eq!(code(&rig.ask(act.clone())), "no_input_watch");
        assert!(rig.fixture.pressed.is_empty());
        assert_eq!(rig.ask(rig.request("preview", json!({})))["ok"], true, "to read is still allowed");
        rig.fixture.watching.set(true);
        assert_eq!(rig.ask(act)["ok"], true, "the same look is good again, since nothing happened to the window");
        assert_eq!(rig.fixture.pressed.len(), 1);
    }

    fn escape() -> Input {
        Input { key: KEY_ESCAPE, ..heard(Kind::KeyDown) }
    }

    #[test]
    fn esc_twice_takes_everything_back_and_one_esc_only_pauses() {
        let mut rig = Rig::armed(true);
        let mut takeover = settled(&mut rig);
        let at = rig.fixture.clock;
        let interlock = rig.session.interlock.clone();
        assert_eq!(takeover.hear(escape(), at, &interlock), Heard::Took, "a first Esc is a hand on the keyboard");
        assert_eq!(state_of(&rig), State::Paused(Why::Manual));
        assert_eq!(takeover.hear(escape(), at + DOUBLE_ESCAPE_MS, &interlock), Heard::Revoked);
        assert_eq!(state_of(&rig), State::Revoked);
        // Three presses are a pair and a first of the next: the third takes back nothing more.
        assert_eq!(takeover.hear(escape(), at + DOUBLE_ESCAPE_MS + 10, &interlock), Heard::Nothing);
        assert_eq!(state_of(&rig), State::Revoked);
        // Two that are far apart are two first ones.
        let mut rig = Rig::armed(true);
        let mut takeover = settled(&mut rig);
        let at = rig.fixture.clock;
        let interlock = rig.session.interlock.clone();
        assert_eq!(takeover.hear(escape(), at, &interlock), Heard::Took);
        assert_eq!(takeover.hear(escape(), at + DOUBLE_ESCAPE_MS + 1, &interlock), Heard::Nothing);
        assert_eq!(state_of(&rig), State::Paused(Why::Manual), "still only a pause");
        // The late one began a new pair, and one more soon after it takes everything back.
        assert_eq!(takeover.hear(escape(), at + DOUBLE_ESCAPE_MS + 100, &interlock), Heard::Revoked);
    }

    #[test]
    fn how_the_lease_was_taken_back_stays_with_it_so_that_esc_twice_and_the_stop_button_are_told_apart() {
        let mut rig = Rig::armed(true);
        let interlock = rig.session.interlock.clone();
        assert_eq!(interlock.read_with_cause(), (State::Running, false));
        interlock.pause(Why::Manual);
        assert_eq!(interlock.read_with_cause(), (State::Paused(Why::Manual), false), "a hold is not a way of being taken back");

        let mut takeover = settled(&mut rig);
        let at = rig.fixture.clock;
        takeover.hear(escape(), at, &interlock);
        assert_eq!(takeover.hear(escape(), at + 100, &interlock), Heard::Revoked);
        assert_eq!(interlock.read_with_cause(), (State::Revoked, true), "Esc twice");
        interlock.revoke();
        assert_eq!(interlock.read_with_cause(), (State::Revoked, true), "the first way it was taken back is the one that stays");

        // A new yes is a new lease with no cause, and the stop button takes that one back as the stop button.
        arm_in(&mut rig.session, &mut rig.fixture, grant(&rig.bound, true)).expect("a new yes arms it again");
        assert_eq!(interlock.read_with_cause(), (State::Running, false));
        assert_eq!(interlock.revoke(), State::Revoked);
        assert_eq!(interlock.read_with_cause(), (State::Revoked, false), "the stop button");
        assert_eq!(interlock.revoke_by_escape(), State::Revoked);
        assert_eq!(interlock.read_with_cause(), (State::Revoked, false), "Esc twice after the stop button does not make it one");

        // Ending the lease takes the cause away with it, and with nothing armed there is nothing to be taken back.
        let mut rig = Rig::armed(true);
        let interlock = rig.session.interlock.clone();
        assert_eq!(interlock.revoke_by_escape(), State::Revoked);
        rig.ask(rig.request("stop", json!({})));
        assert_eq!(interlock.read_with_cause(), (State::Idle, false));
        let idle = Interlock::new();
        assert_eq!(idle.revoke_by_escape(), State::Idle);
        assert_eq!(idle.read_with_cause(), (State::Idle, false));
    }

    #[test]
    fn esc_twice_works_for_any_pause_in_the_first_moments_and_whichever_app_has_the_keyboard() {
        for why in [Why::Asked, Why::Manual, Why::Focus] {
            let mut rig = Rig::armed(true);
            rig.session.interlock.pause(why);
            // The keyboard went to another app, and to a window that is not the lease's: nothing of it is asked.
            rig.fixture.front = Some(Front { name: "Other App".into(), bundle: None, pid: Some(9999) });
            let mut takeover = settled(&mut rig);
            let at = rig.fixture.clock;
            assert_eq!(takeover.hear(escape(), at, &rig.session.interlock), Heard::Nothing, "{why:?}");
            assert_eq!(takeover.hear(escape(), at + 50, &rig.session.interlock), Heard::Revoked, "{why:?}");
            assert_eq!(state_of(&rig), State::Revoked, "{why:?}");
        }
        // Not even the first quarter of a second after the yes is a time of no listening for it.
        let rig = Rig::armed(true);
        let mut takeover = Takeover::new(i64::from(rig.fixture.own_pid));
        let armed_at = rig.fixture.clock;
        assert_eq!(takeover.hear(escape(), armed_at + 10, &rig.session.interlock), Heard::Nothing);
        assert_eq!(takeover.hear(escape(), armed_at + 20, &rig.session.interlock), Heard::Revoked);
        // A lease that is not there has nothing to take back, and an Esc of Cursio's own is nobody's.
        let idle = Interlock::new();
        assert_eq!(takeover.hear(escape(), 90_000, &idle), Heard::Nothing);
        assert_eq!(takeover.hear(escape(), 90_010, &idle), Heard::Nothing);
        assert_eq!(idle.read().0, State::Idle);
        let mut rig = Rig::armed(true);
        let mut takeover = settled(&mut rig);
        let own = Input { from_pid: 4242, mark: OWN_INPUT_MARK, ..escape() };
        assert_eq!(takeover.hear(own, rig.fixture.clock, &rig.session.interlock), Heard::Own);
        assert_eq!(takeover.hear(own, rig.fixture.clock + 10, &rig.session.interlock), Heard::Own);
        assert_eq!(state_of(&rig), State::Running);
    }

    #[test]
    fn what_was_asked_and_is_waiting_is_dropped_when_everything_is_taken_back() {
        let mut rig = Rig::armed(true);
        let frame = rig.frame();
        let shown = rig.request("show", json!({ "frame": frame.clone(), "selector": { "ref": 5 } }));
        assert_eq!(rig.ask(shown)["ok"], true);
        assert!(highlight_in(&rig.session, &rig.fixture).is_some());
        let queued: Vec<Value> = (0..3)
            .map(|_| rig.request("act", json!({ "frame": frame.clone(), "selector": { "ref": 5 }, "action": "press" })))
            .collect();
        let mut takeover = settled(&mut rig);
        let at = rig.fixture.clock;
        takeover.hear(escape(), at, &rig.session.interlock);
        assert_eq!(takeover.hear(escape(), at + 100, &rig.session.interlock), Heard::Revoked);
        for request in queued {
            assert_eq!(code(&rig.ask(request)), "revoked");
        }
        assert!(rig.fixture.pressed.is_empty(), "not one of them was made");
        assert_eq!(highlight_in(&rig.session, &rig.fixture), None, "and the mark on the screen is gone");
        // A new yes is a new lease, and what was waiting for the old one is not good for it.
        let again = grant(&rig.bound, true);
        arm_in(&mut rig.session, &mut rig.fixture, again).expect("a new yes arms it again");
        let request = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
        assert_eq!(code(&rig.ask(request)), "stale_frame");
        assert!(rig.fixture.pressed.is_empty());
    }

    #[test]
    fn a_press_that_is_being_written_down_when_the_person_takes_everything_back_is_not_made() {
        let mut rig = Rig::armed(true);
        let frame = rig.frame();
        rig.fixture.takes_back_at_note = Some(rig.session.interlock.clone());
        let request = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
        let reply = rig.ask(request);
        assert_eq!(code(&reply), "interrupted", "{reply}");
        assert!(rig.fixture.pressed.is_empty());
        assert_eq!(state_of(&rig), State::Revoked);
    }

    #[test]
    fn a_hand_that_comes_while_the_path_to_the_element_is_walked_stops_the_press_that_is_about_to_be_made() {
        for (hands, left) in [(Hands::Click, State::Paused(Why::Manual)), (Hands::EscapeTwice, State::Revoked)] {
            let mut rig = Rig::armed(true);
            let frame = rig.frame();
            let takeover = Arc::new(Mutex::new(Takeover::new(i64::from(rig.fixture.own_pid))));
            rig.fixture.while_the_path_is_walked = Some(the_hands(&takeover, &rig.session.interlock, hands));
            let request = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
            let reply = rig.ask(request);
            assert_eq!(code(&reply), "interrupted", "{hands:?}: {reply}");
            assert!(rig.fixture.pressed.is_empty(), "{hands:?}: the press was made after the person's hands had come in");
            assert_eq!(state_of(&rig), left, "{hands:?}");
        }
    }

    #[test]
    fn a_pause_or_a_stop_that_comes_while_a_press_is_being_made_does_not_wait_for_it_and_the_press_is_not_made() {
        for (op, left) in [("pause", "paused"), ("stop", "idle")] {
            let stage = Stage::new();
            let bound = stage.pick(STAGE_WINDOW).expect("the window is there");
            stage.arm(grant(&bound, true)).expect("armed");
            let looked = stage.call(&staged_request(&bound, "preview", json!({})));
            let frame = looked["evidence"]["frame"].as_str().expect("a frame").to_string();
            let press = staged_request(&bound, "act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
            let (reached, held) = std::sync::mpsc::channel();
            let (go, wait) = std::sync::mpsc::channel();
            stage.hold_the_next_press(reached, wait);
            let (pressed, said, heard) = std::thread::scope(|scope| {
                let pressing = scope.spawn(|| stage.call(&press));
                held.recv_timeout(crate::testkit::slack_for(std::time::Duration::from_secs(10))).expect("the press is held at the path");
                let saying = scope.spawn(|| stage.call(&json!({ "v": 1, "op": op })));
                // What was said takes its effect while the press is still held: the lease is not running any more.
                let heard = becomes(|| stage.state_and_cause().0 != State::Running);
                go.send(()).expect("the press is waiting");
                (pressing.join().expect("the press ended"), saying.join().expect("the word was answered"), heard)
            });
            assert!(heard, "{op}: the word waited for the press that was being made");
            assert_eq!(code(&pressed), "interrupted", "{op}: {pressed}");
            assert_eq!((said["ok"].clone(), said["evidence"]["state"].clone()), (json!(true), json!(left)), "{op}: {said}");
            assert!(stage.pressed().is_empty(), "{op}: the press was made after the word");
        }
    }

    #[test]
    fn a_pause_or_a_stop_takes_power_away_before_the_wait_and_nothing_else_that_is_asked_gives_any_back() {
        let said = |op: &str| json!({ "v": 1, "op": op });
        // Nothing is armed: nothing is held back or ended, and there is nothing to tell the person's log.
        for op in ["pause", "stop"] {
            let interlock = Interlock::new();
            assert!(!take_power_away(&interlock, &said(op)), "{op}");
            assert_eq!(interlock.read().0, State::Idle, "{op}");
        }
        // A lease that runs: the pause holds it back and says so, the stop ends it, and what was begun on it is old at that moment.
        for (op, left, told) in [("pause", State::Paused(Why::Asked), true), ("stop", State::Idle, false)] {
            let interlock = Interlock::new();
            interlock.arm(1_000).expect("armed");
            let (_, begun) = interlock.read();
            assert_eq!(take_power_away(&interlock, &said(op)), told, "{op}");
            assert_eq!(interlock.read().0, left, "{op}");
            assert!(!interlock.unchanged_since(begun), "{op}: what was begun is good after it");
            // Said again it is the same: the person's log is not told twice, and nothing makes the lease run.
            assert!(!take_power_away(&interlock, &said(op)), "{op}");
            assert_eq!(interlock.read().0, left, "{op}");
        }
        // A person's go on to a held back lease is not taken back by a pause that comes after it, which is no new power either.
        let interlock = Interlock::new();
        interlock.arm(1_000).expect("armed");
        interlock.pause(Why::Manual);
        interlock.allow_resume();
        assert!(!take_power_away(&interlock, &said("pause")));
        assert_eq!((interlock.read().0, interlock.may_resume()), (State::Paused(Why::Manual), true));
        // Whatever else is asked leaves the lease as it is, whether it runs, is held back or was taken back: a look, a press, a go on and what is not understood alike.
        let others = [said("preview"), said("show"), said("act"), said("resume"), said("replay"), said("dance"), json!({ "op": 5 }), json!(null)];
        for request in &others {
            for lease in ["running", "held back", "taken back"] {
                let interlock = Interlock::new();
                interlock.arm(1_000).expect("armed");
                match lease {
                    "held back" => {
                        interlock.pause(Why::Asked);
                    }
                    "taken back" => {
                        interlock.revoke();
                    }
                    _ => {}
                }
                let before = (interlock.read(), interlock.may_resume());
                assert!(!take_power_away(&interlock, request), "{lease}: {request}");
                assert_eq!((interlock.read(), interlock.may_resume()), before, "{lease}: {request}");
            }
        }
    }

    #[test]
    fn a_person_in_a_password_field_is_typing_and_nothing_is_done_in_that_window() {
        let mut rig = Rig::armed(true);
        let frame = rig.frame();
        let group = &mut rig.fixture.trees.get_mut(&FIXTURE_WINDOW).expect("the tree")[0].children;
        group[2].focused = true;
        let request = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
        assert_eq!(code(&rig.ask(request.clone())), "secret_field");
        assert!(rig.fixture.pressed.is_empty());
        let group = &mut rig.fixture.trees.get_mut(&FIXTURE_WINDOW).expect("the tree")[0].children;
        group[2].focused = false;
        assert_eq!(rig.ask(request)["ok"], true, "the same look is good again once the cursor has left the field");
        assert_eq!(rig.fixture.pressed.len(), 1);
    }

    #[test]
    fn the_host_can_take_the_control_back_at_any_time_and_with_nothing_armed_it_changes_nothing() {
        assert_eq!(revoke(), State::Idle);
        assert_eq!(state(), State::Idle);
        let interlock = Interlock::new();
        assert_eq!(interlock.revoke(), State::Idle);
        interlock.arm(0).expect("armed");
        assert_eq!(interlock.revoke(), State::Revoked);
    }

    #[test]
    fn a_go_on_starts_the_listening_again_or_leaves_the_lease_as_it_was() {
        let mut rig = Rig::armed(true);
        rig.session.interlock.pause(Why::Manual);
        rig.session.interlock.allow_resume();
        rig.fixture.watching.set(false);
        rig.fixture.watch_works = false;
        assert_eq!(code(&rig.ask(rig.request("resume", json!({})))), "no_input_watch");
        assert_eq!(state_of(&rig), State::Paused(Why::Manual));
        assert!(rig.session.interlock.may_resume(), "the person's yes is not used up by a refusal");
        rig.fixture.watch_works = true;
        assert_eq!(rig.ask(rig.request("resume", json!({})))["ok"], true);
        assert_eq!((rig.fixture.watches.get(), rig.fixture.watching.get()), (2, true));
        assert_eq!(state_of(&rig), State::Running);
    }

    // ---- a missing permission, and a target that is not the approved one any more ----------------------------------

    /// Windows that are not the approved one: a look-alike of another process (the same app, title and place) and a window of another
    /// app. A look, a picture or a press that lands on either of them is a fault.
    fn add_decoys(fixture: &mut Fixture) {
        fixture.add_window(71, 7100, FIXTURE_STARTED + 1);
        let first = fixture.windows[0].clone();
        fixture.windows.push(Window { id: 72, pid: 7200, app: "Decoy App".into(), title: "Decoy".into(), x: 800.0, ..first });
        fixture.started.insert(7200, FIXTURE_STARTED + 2);
        fixture.trees.insert(72, form());
    }

    /// What holds after any request, whatever it was answered with: of all the windows, only the approved one was read, pictured or pressed.
    fn only_the_approved_window_was_touched(rig: &Rig, what: &str) {
        let read = rig.fixture.read_ids.borrow();
        assert!(read.iter().all(|id| *id == FIXTURE_WINDOW), "{what}: read {read:?}");
        let pictured = &rig.fixture.pictured_ids;
        assert!(pictured.iter().all(|id| *id == FIXTURE_WINDOW), "{what}: pictured {pictured:?}");
        let pressed = &rig.fixture.pressed;
        assert!(pressed.iter().all(|(id, _)| *id == FIXTURE_WINDOW), "{what}: pressed {pressed:?}");
    }

    /// One request of each kind that reads or acts, as an agent writes it, for the look (`frame`) that it has.
    fn each_op(rig: &Rig, frame: &str) -> Vec<(&'static str, Value)> {
        let save = json!({ "role": "AXButton", "label": "Save" });
        vec![
            ("preview", rig.request("preview", json!({}))),
            ("show", rig.request("show", json!({ "frame": frame, "selector": { "ref": 5 } }))),
            ("act", rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }))),
            ("replay", rig.request("replay", json!({ "frame": frame, "selector": save, "action": "press" }))),
        ]
    }

    #[test]
    fn the_host_can_see_which_permission_is_missing_and_nothing_here_asks_for_any() {
        let mut fixture = Fixture::new();
        assert_eq!(permissions_of(&fixture), Permissions { accessibility: true, screen_recording: true, input_monitoring: true });
        fixture.control = false;
        fixture.watch_works = false;
        assert_eq!(permissions_of(&fixture), Permissions { accessibility: false, screen_recording: true, input_monitoring: false });
        fixture.record = false;
        assert_eq!(permissions_of(&fixture), Permissions { accessibility: false, screen_recording: false, input_monitoring: false });
        // On the real computer it only reads what macOS says (the answer is the person's, so none is asserted), and never asks.
        let _ = permissions();
    }

    #[test]
    fn without_accessibility_nothing_is_armed_read_or_done_and_a_pause_and_a_stop_still_work() {
        let mut fixture = Fixture::new();
        let mut session = Session::new(Arc::new(Interlock::new()));
        let bound = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect("a window");
        fixture.control = false;
        let refused = arm_in(&mut session, &mut fixture, grant(&bound, false)).expect_err("nothing is approved without it");
        assert_eq!(refused.code(), "no_accessibility");
        assert_eq!(session.state(), State::Idle);
        // And one that was approved loses it: every op that reads or acts is refused before any window is looked at.
        let mut rig = Rig::armed(true);
        add_decoys(&mut rig.fixture);
        let frame = rig.frame();
        let reads = rig.fixture.read_ids.borrow().len();
        rig.fixture.control = false;
        for (op, request) in each_op(&rig, &frame) {
            assert_eq!(code(&rig.ask(request)), "no_accessibility", "{op}");
        }
        assert_eq!(rig.fixture.read_ids.borrow().len(), reads, "nothing was read once it was gone");
        assert!(rig.fixture.pressed.is_empty());
        only_the_approved_window_was_touched(&rig, "no accessibility");
        for op in ["pause", "stop"] {
            assert_eq!(rig.ask(rig.request(op, json!({})))["ok"], true, "{op} always works");
        }
    }

    #[test]
    fn without_screen_recording_a_screen_is_not_approved_and_a_window_is_told_it_has_no_picture() {
        let mut fixture = Fixture::new();
        fixture.record = false;
        let bound = bind_display_in(&fixture, 1).expect("the fixture screen is there");
        let target = Target::Display { display: bound.window, generation: bound.generation };
        let grant = Grant { thread: "thread-1".into(), lease: "lease-1".into(), target, acts: false, seconds: 600 };
        let refused = arm_in(&mut Session::new(Arc::new(Interlock::new())), &mut fixture, grant);
        assert_eq!(refused.expect_err("a screen is looked at by a picture").code(), "no_recording");
        assert_eq!(fixture.pictures_taken, 0);
        // A screen that was approved and then lost the permission gives none either (mended to the new fact: the look still says which screen it
        // is, and the picture, which is a second ask, is the one that is refused).
        let mut rig = Rig::on_shown_screen();
        let frame = rig.screen_frame();
        rig.fixture.record = false;
        assert_eq!(code(&rig.screen_picture(&frame, json!(true))), "no_recording");
        assert_eq!(rig.fixture.pictures_taken, 0);
        // A window goes on being read by its tree, and says nothing of a picture that no one asked for; a look that asks for one is told, in the word for the
        // permission, that there is none (mended to the new fact: it used to be a note in a look that had not asked).
        let mut rig = Rig::armed(true);
        add_decoys(&mut rig.fixture);
        rig.fixture.trees.insert(FIXTURE_WINDOW, vec![node("AXGroup", "", (100.0, 100.0, 500.0, 300.0))]);
        rig.fixture.record = false;
        let frame = rig.frame();
        let reply = rig.ask(rig.request("preview", json!({})));
        assert_eq!(reply["ok"], true, "{reply}");
        assert!(reply["evidence"].get("image").is_none(), "{reply}");
        let asked = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
        assert_eq!((asked["ok"].clone(), code(&asked)), (json!(false), "no_recording"), "{asked}");
        assert!(rig.fixture.pictured_ids.is_empty());
        only_the_approved_window_was_touched(&rig, "no screen recording");
    }

    #[test]
    fn without_input_monitoring_a_person_cannot_be_heard_so_nothing_is_done_though_looking_goes_on() {
        let mut rig = Rig::armed(true);
        add_decoys(&mut rig.fixture);
        let frame = rig.frame();
        rig.fixture.watching.set(false);
        let answers: Vec<(&str, String)> =
            each_op(&rig, &frame).into_iter().take(3).map(|(op, request)| (op, code(&rig.ask(request)).to_string())).collect();
        assert_eq!(answers, [("preview", String::new()), ("show", String::new()), ("act", "no_input_watch".to_string())]);
        assert!(rig.fixture.pressed.is_empty());
        only_the_approved_window_was_touched(&rig, "no input monitoring");
    }

    #[test]
    fn a_target_that_is_not_the_approved_one_any_more_is_refused_and_no_other_window_is_touched() {
        type Change = fn(&mut Fixture);
        // What happened to the window after the agent looked at it, and what a look, a show and an action are each answered with
        // ("" is an answer that is not a refusal).
        let cases: [(&str, Change, [&str; 3]); 10] = [
            ("it was closed", |f| f.windows.retain(|window| window.id != FIXTURE_WINDOW), ["window_gone"; 3]),
            (
                "another process came to have its number",
                |f| {
                    f.windows[0].pid = 9100;
                    f.started.insert(9100, FIXTURE_STARTED);
                },
                ["window_gone"; 3],
            ),
            (
                "its process was started again under the same pid",
                |f| {
                    f.started.insert(FIXTURE_PID, FIXTURE_STARTED + 5);
                },
                ["window_gone"; 3],
            ),
            ("it was made clear glass", |f| f.windows[0].alpha = 0.0, ["window_gone"; 3]),
            (
                "a window of the same app, title and place came",
                |f| {
                    let twin = Window { id: 61, ..f.windows[0].clone() };
                    f.windows.push(twin);
                },
                ["window_ambiguous"; 3],
            ),
            ("what is read of it is not in it", |f| shift(f.trees.get_mut(&FIXTURE_WINDOW).expect("a tree"), 5000.0), ["tree_mismatch"; 3]),
            // The elements are told by where they are IN the window, so a window that is the same window and was only moved is still it.
            ("it was moved", |f| f.move_window(FIXTURE_WINDOW, 40.0), ["", "", ""]),
            ("another window was put over it", |f| f.put_in_front(90, (100.0, 80.0, 600.0, 400.0), 1.0), ["", "occluded", "occluded"]),
            (
                "another app was given the keyboard",
                |f| f.front = Some(Front { name: "Other App".into(), bundle: None, pid: Some(9999) }),
                ["", "", "paused"],
            ),
            // A point is of the look that was read, as a press is: the screens that are not the ones of that look are refused for both.
            ("the screens were set up again", |f| f.displays[0].scale = 1.0, ["", "stale_frame", "stale_frame"]),
        ];
        for (what, change, wanted) in cases {
            let mut rig = Rig::armed(true);
            add_decoys(&mut rig.fixture);
            let frame = rig.frame();
            change(&mut rig.fixture);
            let answers: Vec<String> =
                each_op(&rig, &frame).into_iter().take(3).map(|(_, request)| code(&rig.ask(request)).to_string()).collect();
            assert_eq!(answers, wanted, "{what}");
            // A press was made only where the action was answered with no refusal.
            assert_eq!(rig.fixture.pressed.len(), usize::from(answers[2].is_empty()), "{what}");
            only_the_approved_window_was_touched(&rig, what);
        }
    }

    #[test]
    fn nothing_a_password_field_holds_is_in_a_reply_a_note_or_a_picture_of_a_whole_session() {
        let mut rig = Rig::armed(true);
        add_decoys(&mut rig.fixture);
        let frame = rig.frame();
        let mut said = String::new();
        for (_, request) in each_op(&rig, &frame) {
            said.push_str(&rig.ask(request).to_string());
        }
        said.push_str(&rig.act(json!({ "role": "AXSecureTextField", "label": "Passphrase" })).to_string());
        rig.session.interlock.pause(Why::Manual);
        said.push_str(&rig.ask(rig.request("preview", json!({}))).to_string());
        rig.session.interlock.allow_resume();
        said.push_str(&rig.ask(rig.request("resume", json!({}))).to_string());
        said.push_str(&rig.ask(rig.request("stop", json!({}))).to_string());
        said.push_str(&rig.fixture.log.join("\n"));
        assert!(!said.is_empty());
        assert!(!said.contains("fixture-secret-value"), "{said}");
        // A window that holds a password field is not pictured at all, and what is said of it holds no word of the secret.
        let mut rig = Rig::armed(true);
        let frame = rig.frame();
        let reply = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
        assert_eq!(code(&reply), "secret_in_view", "{reply}");
        assert!(!reply.to_string().contains("fixture-secret-value"), "{reply}");
        assert_eq!(rig.fixture.pictures_taken, 0);
        // One that holds none is, and what is made is a picture of nothing but a size.
        let mut rig = Rig::armed(true);
        rig.fixture.trees.insert(FIXTURE_WINDOW, vec![node("AXGroup", "", (100.0, 100.0, 500.0, 300.0))]);
        let frame = rig.frame();
        let reply = rig.ask(rig.request("preview", json!({ "frame": frame, "image": true })));
        let path = PathBuf::from(reply["evidence"]["image"]["path"].as_str().expect("a path"));
        let bytes = std::fs::read(&path).expect("the picture");
        assert!(!String::from_utf8_lossy(&bytes).contains("fixture-secret-value"));
    }

    #[test]
    fn what_the_host_reads_and_does_in_a_hurry_never_waits_for_a_request_that_is_being_served() {
        let busy = lock_session();
        let (told, heard) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            allow_resume();
            let _ = told.send((state(), highlight(), revoke()));
        });
        let answer = heard.recv_timeout(crate::testkit::slack_for(std::time::Duration::from_secs(10)));
        drop(busy);
        assert_eq!(answer.expect("they did not wait"), (State::Idle, None, State::Idle));
    }

    #[test]
    fn a_lease_armed_while_the_listening_goes_on_pushes_its_end_out_and_one_that_has_stopped_is_not_used() {
        use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
        let one = |alive: bool| listen::Going {
            stop: Arc::new(AtomicBool::new(false)),
            alive: Arc::new(AtomicBool::new(alive)),
            deadline: Arc::new(AtomicU64::new(10_000)),
        };
        assert!(!listen::reuse(&None, 50_000), "nothing is going");
        let stopped = Some(one(false));
        assert!(!listen::reuse(&stopped, 50_000), "one that is over is not used");
        let going = Some(one(true));
        assert!(listen::reuse(&going, 50_000));
        let end = || going.as_ref().map(|one| one.deadline.load(Ordering::Acquire));
        assert_eq!(end(), Some(50_000), "its end is pushed out to the new lease's");
        assert!(listen::reuse(&going, 20_000));
        assert_eq!(end(), Some(50_000), "and never brought in: the lease that goes on is still served");
    }

    // ---- what is pressed is what was approved ---------------------------------------------------------------------------

    /// The children of the group of the form: the text, the name, the password, then `Save`, `Remove` and two buttons called `More`.
    fn the_group(fixture: &mut Fixture, window: u32) -> &mut Vec<AxNode> {
        &mut fixture.trees.get_mut(&window).expect("the tree of the window")[0].children
    }

    /// What was wrong with one case, if anything: it was to be refused as stale and nothing was to be pressed anywhere.
    fn wrong_with(what: &str, rig: &Rig, reply: &Value) -> Option<String> {
        let pressed = &rig.fixture.pressed_objects;
        (!pressed.is_empty() || code(reply) != "stale_frame").then(|| format!("{what}: answered `{}` and pressed {pressed:?}", code(reply)))
    }

    #[test]
    fn an_element_that_became_another_after_the_last_check_is_not_pressed() {
        // The path is the same and so is the place: only what stands there is another thing by now.
        type Edit = fn(&mut AxNode);
        let cases: [(&str, Edit); 3] = [
            ("another name", |node| node.title = "Delete everything".into()),
            ("another kind", |node| node.role = "AXCheckBox".into()),
            ("another kind and name", |node| {
                node.role = "AXPopUpButton".into();
                node.title = "Delete everything".into();
            }),
        ];
        let mut wrong = Vec::new();
        for (what, change) in cases {
            let mut rig = Rig::armed(true);
            rig.fixture.after_the_last_check = Some(Box::new(move |fixture: &mut Fixture| change(&mut the_group(fixture, FIXTURE_WINDOW)[3])));
            let reply = rig.act(json!({ "ref": 5 }));
            wrong.extend(wrong_with(what, &rig, &reply));
            if reply.to_string().contains("Delete everything") {
                wrong.push(format!("{what}: what stands there now is told to the agent: {reply}"));
            }
            if state_of(&rig) != State::Running {
                wrong.push(format!("{what}: the lease did not go on"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn siblings_that_trade_places_after_the_last_check_do_not_put_another_element_under_the_press() {
        // What is meant is told by its kind, its name and its place, and not by its number among its neighbours.
        let cases = [("a button of another name comes to its place", 5, (3, 5)), ("a button of the same name comes to its place", 7, (5, 6))];
        let mut wrong = Vec::new();
        for (what, meant, trade) in cases {
            let mut rig = Rig::armed(true);
            rig.fixture.after_the_last_check = Some(Box::new(move |fixture: &mut Fixture| the_group(fixture, FIXTURE_WINDOW).swap(trade.0, trade.1)));
            let reply = rig.act(json!({ "ref": meant }));
            wrong.extend(wrong_with(what, &rig, &reply));
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_window_that_closed_after_the_last_check_is_not_taken_for_another_window_of_the_app() {
        // The platform has no way of saying that the window it is asked for is gone while the app has another: it takes the nearest.
        // (what happens, whether the app names its windows, the title of another window of the app if there is one, whether that window
        // has a button where the first one's was, whether the same window is opened again as a new one at the same place)
        let cases = [
            ("another window of an app that names its windows", true, Some("Fixture Window"), false, false),
            ("another window of an app that does not", false, Some("Notes"), false, false),
            ("another window of an app that does not, with a button where the first one's was", false, Some("Notes"), true, false),
            ("the same window opened again as a new one", true, None, false, true),
        ];
        let mut wrong = Vec::new();
        for (what, numbers, other, button_in_place, comes_back) in cases {
            let mut rig = Rig::armed(true);
            rig.fixture.ax_numbers = numbers;
            if let Some(title) = other {
                rig.fixture.add_window_of_the_app(42, title, 700.0);
                if button_in_place {
                    rig.fixture.trees.insert(42, form());
                }
            }
            let old = rig.fixture.windows[0].clone();
            rig.fixture.after_the_last_check = Some(Box::new(move |fixture: &mut Fixture| {
                fixture.windows.retain(|window| window.id != FIXTURE_WINDOW);
                fixture.trees.remove(&FIXTURE_WINDOW);
                if comes_back {
                    fixture.windows.push(Window { id: 43, ..old });
                    fixture.trees.insert(43, form());
                }
            }));
            let reply = rig.act(json!({ "ref": 5 }));
            wrong.extend(wrong_with(what, &rig, &reply));
            if !rig.fixture.pressed.is_empty() {
                wrong.push(format!("{what}: a press was made"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_window_that_closed_with_no_other_window_of_the_app_left_is_refused_and_nothing_is_pressed() {
        let mut rig = Rig::armed(true);
        rig.fixture.after_the_last_check = Some(Box::new(|fixture: &mut Fixture| {
            fixture.windows.clear();
            fixture.trees.clear();
        }));
        let reply = rig.act(json!({ "ref": 5 }));
        assert_eq!((reply["ok"].as_bool(), code(&reply)), (Some(false), "platform"), "{reply}");
        assert!(rig.fixture.pressed_objects.is_empty() && rig.fixture.pressed.is_empty());
    }

    #[test]
    fn what_did_not_change_is_pressed_once_and_what_changed_before_the_last_check_is_refused_as_ever() {
        let mut rig = Rig::armed(true);
        let reply = rig.act(json!({ "role": "AXButton", "label": "Save" }));
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(rig.fixture.pressed_objects, [(FIXTURE_WINDOW, "AXButton".to_string(), "Save".to_string())]);
        assert_eq!(rig.fixture.pressed, [(FIXTURE_WINDOW, vec![0, 3])]);
        // A change that came before the last check is not in the look that the agent has: the refusal that has always been given for it.
        let mut rig = Rig::armed(true);
        let frame = rig.frame();
        the_group(&mut rig.fixture, FIXTURE_WINDOW)[3].title = "Delete everything".into();
        let request = rig.request("act", json!({ "frame": frame, "selector": { "ref": 5 }, "action": "press" }));
        let reply = rig.ask(request);
        assert_eq!(code(&reply), "stale_frame", "{reply}");
        assert!(rig.fixture.pressed_objects.is_empty());
    }

    #[test]
    fn the_window_and_the_element_that_were_found_are_judged_by_number_kind_name_and_place() {
        let window = Fixture::new().windows[0].clone();
        let here = Some((window.x, window.y, window.width, window.height));
        // A press now requires a verified server number and the current frame. The old number alone cannot confirm the target.
        assert!(!is_the_window(&window, Some(i64::from(window.id)), None));
        assert!(is_the_window(&window, Some(i64::from(window.id)), here));
        assert!(!is_the_window(&window, Some(i64::from(window.id)), here.map(|(x, y, w, h)| (x + 3.0, y, w, h))));
        assert!(!is_the_window(&window, Some(i64::from(window.id) + 1), here));
        assert!(!is_the_window(&window, None, here));
        assert!(!is_the_window(&window, None, here.map(|(x, y, width, height)| (x + 1.5, y, width, height - 1.0))));
        assert!(!is_the_window(&window, None, here.map(|(x, y, width, height)| (x + 3.0, y, width, height))));
        assert!(!is_the_window(&window, None, None));
        // An element is the one that was looked at by its kind, its name and its place, to within half a point.
        let place = (120.0, 240.0, 80.0, 28.0);
        let entry = TreeRef { index: 5, path: vec![0, 3], role: "AXButton".into(), label: "Save".into(), frame: Some(place), can_press: true };
        let found = button("Save", place);
        assert!(is_the_element(&entry, &found));
        assert!(is_the_element(&entry, &button("Save", (120.3, 240.0, 80.0, 28.4))));
        assert!(!is_the_element(&entry, &button("Save", (121.0, 240.0, 80.0, 28.0))), "another place");
        assert!(!is_the_element(&entry, &button("Delete", place)), "another name");
        assert!(!is_the_element(&entry, &AxNode { role: "AXCheckBox".into(), ..found.clone() }), "another kind");
        assert!(!is_the_element(&entry, &AxNode { frame: None, ..found.clone() }), "no place is not the place");
        // A name that is given as a description is read as the look read it, and a kind that is not given is the unknown kind.
        assert!(is_the_element(&entry, &AxNode { title: String::new(), description: " Save ".into(), ..found.clone() }));
        let unknown = TreeRef { role: "AXUnknown".into(), ..entry.clone() };
        assert!(is_the_element(&unknown, &AxNode { role: " ".into(), ..found.clone() }));
        // A password field is never the one, even when it is what was looked at.
        let secret = AxNode { role: "AXSecureTextField".into(), ..found };
        assert!(!is_the_element(&TreeRef { role: "AXSecureTextField".into(), ..entry }, &secret));
    }

    #[test]
    fn a_press_that_found_another_element_is_a_refusal_in_the_log_and_not_a_run_to_replay() {
        let mut rig = Rig::armed(true);
        rig.fixture.after_the_last_check = Some(Box::new(|fixture: &mut Fixture| the_group(fixture, FIXTURE_WINDOW)[3].title = "Delete everything".into()));
        let reply = rig.act(json!({ "ref": 5 }));
        assert_eq!(code(&reply), "stale_frame", "{reply}");
        // The person's log says what was about to be done and then that it was refused, and nothing of what stands there now.
        let log = &rig.fixture.log;
        assert!(log[log.len() - 2].starts_with("attended press [5] AXButton \"Save\""), "{log:?}");
        assert_eq!(log[log.len() - 1], "attended: refused stale_frame", "{log:?}");
        assert!(!log.iter().any(|line| line.contains("Delete everything")), "{log:?}");
        assert!(rig.session.ran.last("thread-1").is_none(), "a press that was not made is no run to replay");
        // The next look finds the app as it is now, and the lease goes on.
        let reply = rig.act(json!({ "role": "AXButton", "label": "Delete everything" }));
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(rig.fixture.pressed_objects, [(FIXTURE_WINDOW, "AXButton".to_string(), "Delete everything".to_string())]);
    }
}
