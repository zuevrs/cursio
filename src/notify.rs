//! What is worth telling the user while they are somewhere else, how it is
//! told, and a record of it.
//!
//! Cursio speaks up when a program rang the bell, asked for a notification
//! itself (coding agents do), when a command that ran for a while has
//! finished, and when a coding agent that was busy has gone quiet: it is
//! done, or waiting for an answer. Only while the window is not in front: in
//! the window, a dot on the tab says it.

use gpui_kit::{App, Context, SharedString, SystemNotification, SystemNotificationAction};
use std::collections::{HashMap, VecDeque};
use std::io::Write as _;
use std::path::PathBuf;
#[cfg(not(test))]
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The bell.
    Bell,
    /// A program asked for a notification, with its own words.
    Message,
    /// A command ended after a while.
    Finished,
    /// A coding agent stopped, and wants something.
    Waiting,
    /// A coding agent stopped because something went wrong.
    Failed,
    /// A Thread that stopped for its agent's limit can go on: the limit has reset (`workspace::limit_resume`).
    Reset,
    /// A program asked for a banner with `cursio notify`, in its own words. The session server counted it (5 a minute for a pane,
    /// `notify_verb::Pace`) and told the command that it was shown, so the 1 s `GAP` that spaces the other kinds does not apply: a banner that
    /// the command was told of is not dropped here without a word.
    Told,
    /// A coding agent began to work. Told only where a person turned that on (the grid's Working row); it asks for nothing.
    Working,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Bell => "bell",
            Kind::Message => "message",
            Kind::Finished => "finished",
            Kind::Waiting => "waiting",
            Kind::Failed => "failed",
            Kind::Reset => "limit-reset",
            Kind::Told => "told",
            Kind::Working => "working",
        }
    }

    /// The row of the notification grid that this kind is told under: what asks is Needs you, what failed is Error, what finished (an agent,
    /// or a command that ran a while) is Done. The bell, a program's own message and a limit that has reset are not states of an agent: each
    /// has the switch it always had.
    pub fn grid_state(self) -> Option<crate::config::grid::State> {
        use crate::config::grid::State;
        match self {
            Kind::Waiting => Some(State::Needs),
            Kind::Failed => Some(State::Error),
            Kind::Finished => Some(State::Done),
            Kind::Working => Some(State::Working),
            Kind::Bell | Kind::Message | Kind::Reset | Kind::Told => None,
        }
    }
}

/// Something to tell the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// The machine the pane is on; `None` for this Mac.
    pub machine: Option<String>,
    pub pane: u32,
    pub kind: Kind,
    pub title: String,
    pub body: String,
    /// The project and the Thread that the pane held when this was told, which a press on the banner looks for again (`address::arrive`). None for what is about
    /// no pane, and for a pane that has no project and no Thread to name.
    pub anchor: Option<address::Anchor>,
}

impl Note {
    pub fn tag(&self) -> String {
        tag(self.machine.as_deref(), self.pane)
    }
}

/// What identifies a pane to the system: a click on a notification brings
/// the pane back, and a pane has only the newest one on show.
pub fn tag(machine: Option<&str>, pane: u32) -> String {
    format!("cursio:{}:{}", machine.unwrap_or(""), pane)
}

/// The pane a tag, or the name of a notification, is about.
pub fn untag(tag: &str) -> Option<(Option<String>, u32)> {
    // A notification has a number after the tag of its pane, `#`, and digits.
    let tag = match tag.rsplit_once('#') {
        Some((tag, number)) if crate::notify::assistant::serial(number) => tag,
        _ => tag,
    };
    let rest = tag.strip_prefix("cursio:")?;
    let (machine, pane) = rest.rsplit_once(':')?;
    let machine = (!machine.is_empty()).then(|| machine.to_string());
    Some((machine, pane.parse().ok()?))
}

// ---- the buttons of a banner ----------------------------------------------------------------------------------------------

/// A button that a banner offers. What the system is told of one is its id and its label. The id is the same on every banner (the system
/// keeps one category for each list of buttons, and a list that differs in an id only makes another), so it never names an ask or a pane:
/// those are in the banner's own name, which comes back with the press.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    /// The pane comes to the front, as a click on the banner does (a press of a button does not bring the app forward by itself).
    Open,
    /// Answers the permission that the banner shows with yes, once: never `always`.
    Allow,
    /// Answers it with no.
    Deny,
    /// Says `continue` to the Thread whose limit has reset, as the person's own Send would, and brings nothing to the front.
    Continue,
    /// Says `continue` to every Thread that was stopped by the same limit as this banner's and still stands there, each as its own `Continue` would,
    /// one after the other (`workspace/continue_all.rs`). Only the banner of a reset that has company has it (`Continue all 3`).
    ContinueAll,
}

impl Action {
    const EVERY: [Action; 5] = [Action::Open, Action::Allow, Action::Deny, Action::Continue, Action::ContinueAll];

    /// What comes back with a press: one word for each button, the same on every banner.
    pub fn id(self) -> &'static str {
        match self {
            Action::Open => "open",
            Action::Allow => "allow",
            Action::Deny => "deny",
            Action::Continue => "continue",
            Action::ContinueAll => "continue_all",
        }
    }

    /// The words on the button.
    pub fn label(self) -> &'static str {
        match self {
            Action::Open => tr!("Open"),
            Action::Allow => tr!("Allow"),
            Action::Deny => tr!("Deny"),
            Action::Continue => tr!("Continue"),
            Action::ContinueAll => tr!("Continue all"),
        }
    }

    /// The button that an id on a press stands for; none for an id that no list of ours has.
    pub fn of_id(id: &str) -> Option<Action> {
        Action::EVERY.into_iter().find(|action| action.id() == id)
    }

    fn for_system(self) -> SystemNotificationAction {
        SystemNotificationAction { id: SharedString::from(self.id()), label: SharedString::from(self.label()) }
    }
}

/// The most characters of the one line that a banner says of what its Allow says yes to: `Run `cargo test``, `Edit src/main.rs`. The
/// Thread's own card cuts a command at 70 characters and puts the rest of what it asks in a block under the question; a banner has no
/// such block, and a yes is never to be pressed for what the banner does not show whole. So a permission that takes more than this, or
/// more than a line, is `Open` only.
pub const ALLOWS_MOST: usize = 80;

/// Whether this line is what a banner can say whole of what a yes would be for: something, on one line, within `ALLOWS_MOST`.
pub fn fits_a_banner(line: &str) -> bool {
    let line = line.trim();
    !line.is_empty() && line.chars().count() <= ALLOWS_MOST && !line.contains(['\n', '\r'])
}

/// What a banner knows of the ask it is told for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AskFacts<'a> {
    /// The queue's name for the ask (`waiting::Id`), which the banner is named by.
    pub id: &'a str,
    /// The one line that a yes would be given to, for an ask that can be answered from a banner at all (a permission in a Thread, with a
    /// yes and a no to press): none for every other ask, a question and a plan among them.
    pub allows: Option<&'a str>,
}

/// The buttons of one banner, in the order they are told to the system. The same facts always give the same list, so a banner that is
/// updated keeps its category.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Actions {
    list: Vec<Action>,
    /// How many Threads `ContinueAll` goes to: the system is told its label as `Continue all 3`. None (0) where the list has not that button.
    all: usize,
}

impl Actions {
    fn of(list: Vec<Action>) -> Actions {
        Actions { list, all: 0 }
    }

    /// Which buttons a note of this kind has, for the ask it was told for when it is one (`on` is the person's switch, "Buttons on banners"):
    ///
    /// - switched off, or a note that is not about an ask of a pane (the bell, a program's own words, a command that ended, an agent
    ///   that failed or ended, an agent outside Cursio): none, exactly as banners were;
    /// - an agent that waits: `Open`, and before it `Allow` and `Deny` when its ask is one that a banner can say whole (`fits_a_banner`).
    pub fn for_note(kind: Kind, ask: Option<AskFacts<'_>>, on: bool) -> Actions {
        let Some(ask) = ask.filter(|_| on && kind == Kind::Waiting) else {
            return Actions::default();
        };
        match ask.allows {
            Some(line) if fits_a_banner(line) => Actions::of(vec![Action::Allow, Action::Deny, Action::Open]),
            _ => Actions::of(vec![Action::Open]),
        }
    }

    /// The buttons of the banner that says a limit has reset: `Continue` and `Open`, and none when the person's switch is off (a banner
    /// that is only its words, as every banner was before buttons). `with` is how many Threads stand stopped by the same limit, this one
    /// among them: from two on the banner has `Continue all` between the two, which says the number (`build230`).
    pub fn for_limit_reset(on: bool, with: usize) -> Actions {
        match (on, with) {
            (false, _) => Actions::default(),
            (true, 0 | 1) => Actions::of(vec![Action::Continue, Action::Open]),
            (true, all) => Actions { list: vec![Action::Continue, Action::ContinueAll, Action::Open], all },
        }
    }

    pub fn list(&self) -> &[Action] {
        &self.list
    }

    pub fn has(&self, action: Action) -> bool {
        self.list.contains(&action)
    }

    fn for_system(&self) -> Vec<SystemNotificationAction> {
        self.list
            .iter()
            .map(|action| match action {
                Action::ContinueAll => SystemNotificationAction {
                    id: SharedString::from(action.id()),
                    label: SharedString::from(format!("{} {}", action.label(), self.all)),
                },
                _ => action.for_system(),
            })
            .collect()
    }
}

/// A press on a banner that is one of ours and, for a button that acts, still on show with that button: what the window is asked to do
/// (`workspace::notify_actions`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    /// The banner's name; the pane it is about is in it (`untag`).
    pub tag: String,
    /// The button that was pressed. A click on the banner itself is `Open`.
    pub action: Action,
    /// The queue's name for the ask that the banner was told for, when it is one of an ask.
    pub ask_id: Option<String>,
    /// The line the banner said it would allow when it was told: a yes is for THAT, and the window checks that it is still what the
    /// pane asks before it says it.
    pub said: Option<String>,
    /// The Thread (its session's id) that a banner of a limit's reset was told for: `Continue` is for THAT conversation, and the window
    /// checks that the pane still holds it before it says anything.
    pub thread: Option<String>,
    /// What the banner was about (`Note::anchor`), for a click that brings its pane up: kept for the last banners that were told, whether or not they are still on show.
    pub anchor: Option<address::Anchor>,
}

/// What a banner on show offers, kept for the press to be checked against.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Offer {
    actions: Actions,
    ask_id: Option<String>,
    said: Option<String>,
    thread: Option<String>,
}

/// Where a banner is told to and taken back from: the system through GPUI, or a recorder in a test.
pub trait Poster {
    fn post(&mut self, notification: SystemNotification);
    /// `post` for a banner that wears the picture of the agent it is about (`picture`, b3508): the tile of `look` with the dot of how the agent stands, where the system can show one. The default is the
    /// banner as it was, which is what a recorder in a test and a platform that has no such picture do.
    fn post_pictured(&mut self, notification: SystemNotification, _look: &picture::Look, _dot: Option<crate::mark::Status>) {
        self.post(notification);
    }
    fn dismiss(&mut self, name: &str);
}

// On Windows the platform shows the banner as a toast, under the identity that `os_identity` gives the program: the document it reads, and the limits that
// its words are held to, are written out in `toast.rs`, with a test for each.
impl Poster for App {
    fn post(&mut self, notification: SystemNotification) {
        self.show_system_notification(notification);
    }

    // The picture is posted beside GPUI's own post (`picture::post`); a banner that cannot have one is GPUI's, as it always was.
    fn post_pictured(&mut self, notification: SystemNotification, look: &picture::Look, dot: Option<crate::mark::Status>) {
        if !picture::post(self, &notification, look, dot) {
            self.show_system_notification(notification);
        }
    }

    fn dismiss(&mut self, name: &str) {
        self.dismiss_system_notification(name);
    }
}

impl<T: 'static> Poster for Context<'_, T> {
    fn post(&mut self, notification: SystemNotification) {
        self.show_system_notification(notification);
    }

    fn post_pictured(&mut self, notification: SystemNotification, look: &picture::Look, dot: Option<crate::mark::Status>) {
        if !picture::post(self, &notification, look, dot) {
            self.show_system_notification(notification);
        }
    }

    fn dismiss(&mut self, name: &str) {
        self.dismiss_system_notification(name);
    }
}

/// The number on the Dock icon for this many asks: nothing for none, the number itself up to 99, and `99+` past that (a badge has no room
/// for more, and nobody counts that far).
pub fn badge_text(asks: usize) -> String {
    match asks {
        0 => String::new(),
        1..=99 => asks.to_string(),
        _ => "99+".to_string(),
    }
}

/// What the Dock icon carries: the number of asks while the window is away, when the person wants one. Nothing when they do not (at once,
/// asks or none: turning the setting off takes the number away), nor when the window is in front, nor when nothing asks.
pub fn dock_label(wanted: bool, asks: usize, window_active: bool) -> Option<String> {
    (wanted && !window_active && asks > 0).then(|| badge_text(asks))
}

/// Which notification kind an agent's state maps to: waiting and error want attention, finished is a completion note, and working asks for
/// nothing.
pub fn agent_kind(state: crate::wire::AgentState) -> Option<Kind> {
    match state {
        crate::wire::AgentState::Waiting => Some(Kind::Waiting),
        crate::wire::AgentState::Done => Some(Kind::Finished),
        crate::wire::AgentState::Error => Some(Kind::Failed),
        crate::wire::AgentState::Working => None,
    }
}

/// Minimum gap between two Dock attention bounces so a burst of waiting or failing agents bounces once.
pub const BOUNCE_COOLDOWN: Duration = Duration::from_secs(30);

/// Whether an event of `kind` should bounce the Dock icon: only when notifications are on, Cursio is not the active app, the pane is not
/// being watched, and an agent is waiting or has failed (never when finished, working, ringing the bell, or sending a general note).
pub fn should_bounce_dock(kind: Option<Kind>, notifications_enabled: bool, active_app: bool, watched: bool) -> bool {
    notifications_enabled
        && !active_app
        && !watched
        && matches!(kind, Some(Kind::Waiting | Kind::Failed))
}

/// One candidate attention event at `at` after a reference instant, for deciding whether to bounce the Dock icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BounceCandidate {
    pub at: Duration,
    pub kind: Option<Kind>,
    pub notifications_enabled: bool,
    pub active_app: bool,
    pub watched: bool,
}

/// Rate-limits Dock attention requests to at most one bounce per [`BOUNCE_COOLDOWN`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DockBounce {
    last: Option<Instant>,
}

impl DockBounce {
    /// Evaluates `event` at `epoch + event.at` and invokes `request` at most once per [`BOUNCE_COOLDOWN`].
    pub fn poll(&mut self, epoch: Instant, event: BounceCandidate, request: impl FnOnce()) -> bool {
        if !should_bounce_dock(event.kind, event.notifications_enabled, event.active_app, event.watched) {
            return false;
        }
        let now = epoch + event.at;
        if self.last.is_some_and(|last| now.saturating_duration_since(last) < BOUNCE_COOLDOWN) {
            return false;
        }
        self.last = Some(now);
        request();
        true
    }
}

fn system_dock_bounce() {
    #[cfg(target_os = "macos")]
    crate::macos::request_user_attention_once();
}

fn noop_dock_bounce() {}

/// Plays a tone at a volume with the system's sound service: the Mac's, or the one of Windows (`os_sound::play`, the same tone). Tests and
/// scripted runs never reach it (`Notifier::new`), and an offscreen build has no sound to play (`macos::play_tone`). On any other system there is nothing to
/// play it with. The tone is the one that a state was given (b3507: `notifications.working_tone` and the three like it), or the one that Play was pressed for.
fn system_tone(tone: crate::config::SoundTone, volume: crate::config::SoundVolume) {
    #[cfg(target_os = "macos")]
    crate::macos::play_tone(&tone::wav(tone, volume));
    #[cfg(windows)]
    play_tone_with(tone, volume, crate::os_sound::play);
    #[cfg(not(any(target_os = "macos", windows)))]
    let _ = (tone, volume);
}

/// Plays `tone` at `volume` through `play`, which takes the bytes of a whole WAV file that stay for the run (`tone::kept`) and says whether the
/// sound service took them. The service is the argument so that a test stands a fake in its place.
#[cfg(any(windows, test))]
fn play_tone_with(tone: crate::config::SoundTone, volume: crate::config::SoundVolume, play: impl FnOnce(&'static [u8]) -> bool) -> bool {
    play(tone::kept(tone, volume))
}

fn noop_tone(_: crate::config::SoundTone, _: crate::config::SoundVolume) {}

/// Whether a Focus of the Mac is on, as the Mac says it to an app that the person allowed to ask (`macos::focus_is_on`). Tests and scripted runs never
/// reach it (`Notifier::new`), and a system with no Focus has no answer: the tone plays there.
fn system_focus_is_on() -> bool {
    #[cfg(target_os = "macos")]
    {
        crate::macos::focus_is_on()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

fn noop_focus() -> bool {
    false
}

/// Plays the tone of a capture of a window with the Mac's sound service (`window_capture`, b2604): the service that plays the tones of the grid. The shell holds it behind a seam, so
/// that a test and a scripted run never reach it.
#[cfg(any(target_os = "macos", test))]
pub fn system_capture_tone(volume: crate::config::SoundVolume) {
    #[cfg(target_os = "macos")]
    crate::macos::play_tone(&tone::capture_wav(volume));
    #[cfg(not(target_os = "macos"))]
    let _ = volume;
}

/// `8s`, `2m 14s`, `1h 5m`.
pub fn how_long(took: Duration) -> String {
    crate::elapsed::took(took)
}

/// A command has finished if what was in the foreground was a program and
/// now is the shell again. The name is of the program that ended.
pub fn program_finished<'a>(
    before: Option<&'a str>,
    now: &str,
    is_shell: impl Fn(&str) -> bool,
) -> Option<&'a str> {
    let before = before?;
    (!is_shell(before) && is_shell(now)).then_some(before)
}

/// A pause in the output shorter than this is the same stretch of work.
const BREAK: Duration = Duration::from_secs(2);

/// When a program printed, to tell an agent that is working from one that
/// has stopped: working shows as output, a spinner at the least, for a while;
/// stopped is quiet after that.
#[derive(Default)]
pub struct Activity {
    last: Option<Instant>,
    since: Option<Instant>,
    said: bool,
}

impl Activity {
    pub fn output(&mut self, now: Instant) {
        match self.last {
            Some(last) if now.saturating_duration_since(last) <= BREAK && self.since.is_some() => {}
            _ => self.since = Some(now),
        }
        self.last = Some(now);
        self.said = false;
    }

    /// Someone has already been told, by the program itself, that it is
    /// waiting.
    pub fn said(&mut self) {
        self.said = true;
        self.since = None;
    }

    /// How long it has been since the program printed anything; `born` is
    /// when the terminal began to be watched, for one that has not yet.
    pub fn silent_for(&self, now: Instant, born: Instant) -> Duration {
        now.saturating_duration_since(self.last.unwrap_or(born).max(born))
    }

    /// Whether the program has printed anything since `at`.
    pub fn printed_since(&self, at: Instant) -> bool {
        self.last.is_some_and(|last| last > at)
    }

    /// Whether the program worked for `work` and has been quiet for `quiet`
    /// since. It says yes once per stretch of work.
    pub fn went_quiet(&mut self, now: Instant, quiet: Duration, work: Duration) -> bool {
        let (Some(since), Some(last)) = (self.since, self.last) else {
            return false;
        };
        if self.said
            || last.saturating_duration_since(since) < work
            || now.saturating_duration_since(last) < quiet
        {
            return false;
        }
        self.said = true;
        self.since = None;
        true
    }
}

/// What the window is told about being in front, or not, by a script: for
/// the tests, which never get the keyboard.
#[cfg(not(test))]
static PRETEND: AtomicU8 = AtomicU8::new(0);

#[cfg(test)]
std::thread_local! {
    static PRETEND: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

pub fn pretend_active(active: Option<bool>) {
    let value = match active {
        None => 0,
        Some(true) => 1,
        Some(false) => 2,
    };
    #[cfg(not(test))]
    PRETEND.store(value, Ordering::Relaxed);
    #[cfg(test)]
    PRETEND.with(|slot| slot.set(value));
}

/// What a script has told the window about being in front (`active yes`, `active no`), or none where it has told nothing.
pub fn pretended_active() -> Option<bool> {
    #[cfg(not(test))]
    let told = PRETEND.load(Ordering::Relaxed);
    #[cfg(test)]
    let told = PRETEND.with(std::cell::Cell::get);
    match told {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

/// Whether the window is the one the user is working in.
pub fn window_active(window: &gpui_kit::Window) -> bool {
    pretended_active().unwrap_or_else(|| window.is_window_active())
}

/// How soon a pane may speak again: a program in a loop must not fill the
/// screen with banners.
const GAP: Duration = Duration::from_millis(1000);

/// How soon after one tone another may begin, whichever pane it is for.
const TONE_GAP: Duration = Duration::from_millis(700);

/// How many banners keep what they were about for a late click (`Notifier::anchors`): more than a person leaves in the notification center.
const ANCHORS_KEPT: usize = 64;

/// The names of the notifications on show. Every one has a name of its own:
/// the system treats a notification that takes the name of one still in the
/// notification center as an update of it, and shows no banner. A pane has
/// only its newest on show; the one before is taken away.
struct Ledger {
    serial: u64,
    /// For each pane, the name of the notification on show.
    on_show: HashMap<String, String>,
    /// For each name that has buttons, what it offered when it was told: a press is checked against it.
    offers: HashMap<String, Offer>,
    /// For each Manager, the name of the notification that says what its helpers did together (`Notifier::group`), by the Manager's tag. It is a place of its own: it takes
    /// the place of nothing that the Manager's own pane is on show with (an ask), and nothing the Manager says takes its place.
    groups: HashMap<String, String>,
}

impl Ledger {
    /// The numbers start from the time, so that a name is not the name of one
    /// that an earlier run left in the notification center.
    fn new() -> Ledger {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        Ledger::starting_at(now.as_millis() as u64)
    }

    fn starting_at(serial: u64) -> Ledger {
        Ledger {
            serial,
            on_show: HashMap::new(),
            offers: HashMap::new(),
            groups: HashMap::new(),
        }
    }

    /// The name of a new notification about the pane, and that of the one it
    /// takes the place of.
    fn post(&mut self, tag: &str, bound: bool) -> (String, Option<String>) {
        self.post_named(tag, bound, None)
    }

    fn post_named(&mut self, tag: &str, bound: bool, saved: Option<String>) -> (String, Option<String>) {
        self.serial += 1;
        let name = saved.unwrap_or_else(|| crate::notify::assistant::banner_name(tag, self.serial, bound));
        let before = self.on_show.insert(tag.to_string(), name.clone());
        if let Some(before) = &before {
            self.offers.remove(before);
        }
        (name, before)
    }

    /// Every name on show, which are no longer.
    fn clear(&mut self) -> Vec<String> {
        self.offers.clear();
        let singles = self.on_show.drain().map(|(_, name)| name);
        singles.chain(self.groups.drain().map(|(_, name)| name)).collect()
    }

    /// The name that the notice of a Manager's helpers is told under, and whether it is new. One that is on show already is told again under its name, which the system shows as
    /// an update: no banner and no sound.
    fn group(&mut self, tag: &str) -> (String, bool) {
        if let Some(name) = self.groups.get(tag) {
            return (name.clone(), false);
        }
        self.serial += 1;
        let name = format!("{tag}#{}", self.serial);
        self.groups.insert(tag.to_string(), name.clone());
        (name, true)
    }

    /// The banner on show for a pane, taken from the ledger when it is the line of an end and no ask: the Manager's notice speaks for that end from now on, and one line is enough
    /// for it. The name is given back, to be taken away.
    fn take_end(&mut self, tag: &str) -> Option<String> {
        let name = self.on_show.get(tag)?;
        if self.offers.get(name).is_some_and(|offer| offer.ask_id.is_some()) {
            return None;
        }
        let name = self.on_show.remove(tag)?;
        self.offers.remove(&name);
        Some(name)
    }

    /// Everything on show for a pane that is closed: what its own banner is, and, where it is a Manager, what its helpers' notice is.
    fn take_all(&mut self, tag: &str) -> Vec<String> {
        let own = self.on_show.remove(tag);
        if let Some(name) = &own {
            self.offers.remove(name);
        }
        own.into_iter().chain(self.groups.remove(tag)).collect()
    }

    /// An ask is told under its own name: it is on show for its pane from now on, and the notification it takes the place of is
    /// the one to take away (none, when it is the same).
    fn raise_ask(&mut self, tag: &str, name: &str) -> Option<String> {
        let before = self.on_show.insert(tag.to_string(), name.to_string()).filter(|before| before != name);
        if let Some(before) = &before {
            self.offers.remove(before);
        }
        before
    }

    /// Whether this ask is the one on show for its pane.
    fn shows_ask(&self, tag: &str, name: &str) -> bool {
        self.on_show.get(tag).is_some_and(|shown| shown == name)
    }

    /// An ask is not asked any more; whether it was on show.
    fn lower_ask(&mut self, name: &str) -> bool {
        self.offers.remove(name);
        let before = self.on_show.len();
        self.on_show.retain(|_, shown| shown != name);
        self.on_show.len() != before
    }

    /// What the banner of this name offers from now on: what it offered before is replaced (an ask told again in other words is told
    /// under its name once more), and a banner that offers nothing is not kept.
    fn offer(&mut self, name: &str, offer: Offer) {
        if offer.actions.list().is_empty() {
            self.offers.remove(name);
        } else {
            self.offers.insert(name.to_string(), offer);
        }
    }

    /// Whether the notification of this name is the one on show for the pane that its name is about.
    fn is_on_show(&self, name: &str) -> bool {
        untag(name).is_some_and(|(machine, pane)| self.shows_ask(&tag(machine.as_deref(), pane), name))
    }

    /// The buttons of this banner are used up: a press on one of them asks nothing of the window any more (the banner itself still brings
    /// its pane up).
    fn spend(&mut self, name: &str) {
        self.offers.remove(name);
    }

    /// A press of a button that acts: the response to give, when the banner is still on show and has that button. A banner that was taken
    /// away, or told again without the button, is not pressed.
    fn press(&self, name: &str, action: Action) -> Option<Response> {
        if !self.is_on_show(name) {
            return None;
        }
        let offer = self.offers.get(name).filter(|offer| offer.actions.has(action))?;
        Some(Response {
            tag: name.to_string(),
            action,
            ask_id: offer.ask_id.clone(),
            said: offer.said.clone(),
            thread: offer.thread.clone(),
            anchor: None,
        })
    }
}

/// Tells the system, and keeps a record.
pub struct Notifier {
    /// Whether to really tell the system. A script only writes the record.
    system: bool,
    /// Where the record is kept, for the tests.
    log: Option<PathBuf>,
    recent: HashMap<String, Instant>,
    ledger: Ledger,
    bounce: DockBounce,
    bounce_seam: fn(),
    count: usize,
    last: Option<Note>,
    withdrawn: usize,
    /// The person's switch, "Buttons on banners" (`notifications.banner_buttons`): off, every banner is told as it was before buttons.
    buttons: bool,
    /// The name and the offer of the last banner that was told with the chance of buttons (an ask's, or a limit's reset), kept for a
    /// script: it cannot press a banner of the system, so it presses this one through the same function (`Shell::press_banner`) and
    /// reads what it offered (`Shell::report`).
    last_banner: Option<(String, Offer)>,
    /// Whether the words of a banner are told with every email address taken out (`hide_private`, `set_hidden`): said by the window when the file says it, as the buttons and the volume are.
    hide: bool,
    /// What the last banners that were told were about, by the banner's name, so that a click on one that is no longer on show (a late one, or one that the center kept) still
    /// finds its Thread (`Note::anchor`). The oldest goes first when `ANCHORS_KEPT` are held.
    anchors: VecDeque<(String, address::Anchor)>,
    /// What the picture of the next banner of a pane is drawn from, told by the caller just before it asks for the banner (`dress`), as it tells the buttons and the volume: the pane's name (`tag`) and the look. The banner that is
    /// told takes it, and what it did not take is let go of with it (a banner that a gap held back is no reason for the next one to wear the tile of a pane that may have changed).
    dressed: Option<(String, picture::Look)>,
    /// What the last banner that was told wore, for the tests: its tile and its dot, and none where it wore none.
    #[cfg(test)]
    last_picture: Option<(picture::Look, Option<crate::mark::Status>)>,
    /// What plays a tone: the system's sound service, or nothing where nothing may be heard. It is given the tone and the volume of the tone.
    tone_seam: fn(crate::config::SoundTone, crate::config::SoundVolume),
    /// How loud the tones are from now on (`notifications.sound_volume`): the caller tells it before it asks for a tone (`set_volume`), as the buttons are told.
    volume: crate::config::SoundVolume,
    /// Which sound each state plays, in the order of `config::grid::STATES` (`notifications.working_tone` and the three like it, b3507): the caller tells it
    /// before it asks for a tone (`set_tones`), as it tells the volume. Until it does, each state has the sound it always had.
    picks: [crate::config::SoundTone; 4],
    /// The last sound that was handed to the speaker, by a state's tone or by Play, and how many times Play was pressed: for the tests and the scripts.
    last_played: Option<crate::config::SoundTone>,
    previews: usize,
    /// When the last tone began, so that a burst of agents that stop together is one tone and not a chord.
    last_tone: Option<Instant>,
    /// How many tones were played, and the state of the last one, for the tests and the scripts.
    tones: usize,
    last_tone_state: Option<crate::config::grid::State>,
    /// The person's switch, "Mute in Focus" (`notifications.focus_mute`): on, a tone is not played while a Focus of the Mac is on.
    focus_mute: bool,
    /// What says whether a Focus is on: the Mac's own answer (`macos::focus_is_on`), and never where nothing may be asked of the system.
    focus_seam: fn() -> bool,
    /// How many tones a Focus kept quiet, for the tests (a script cannot have a Focus: its seam says none).
    muted: usize,
    /// Whether the taskbar button of the window is due to flash: what a bounce of the Dock is where the system has a taskbar (Windows). The same asks
    /// and failures, no more often than `BOUNCE_COOLDOWN`, for whoever tells the system (the callers keep to the window being away). The notifier has
    /// no window to flash, so it keeps the word and the window takes it (`take_attention`); as with the Dock's bounce, whether the system is touched is
    /// the seam's (`Shell::flash`), and a script's is empty.
    #[cfg(any(windows, test))]
    attention: bool,
}

impl Notifier {
    pub fn new(system: bool) -> Notifier {
        Notifier {
            system,
            log: std::env::var_os("CURSIO_NOTIFY_LOG").map(PathBuf::from),
            recent: HashMap::new(),
            ledger: Ledger::new(),
            bounce: DockBounce::default(),
            bounce_seam: if system && !cfg!(test) { system_dock_bounce } else { noop_dock_bounce },
            count: 0,
            last: None,
            withdrawn: 0,
            buttons: true,
            last_banner: None,
            hide: false,
            anchors: VecDeque::new(),
            dressed: None,
            #[cfg(test)]
            last_picture: None,
            tone_seam: if system && !cfg!(test) { system_tone } else { noop_tone },
            volume: crate::config::SoundVolume::Normal,
            picks: crate::config::grid::STATES.map(crate::config::SoundTone::default_of),
            last_played: None,
            previews: 0,
            last_tone: None,
            tones: 0,
            last_tone_state: None,
            focus_mute: true,
            focus_seam: if system && !cfg!(test) { system_focus_is_on } else { noop_focus },
            muted: 0,
            #[cfg(any(windows, test))]
            attention: false,
        }
    }

    /// Whether a tone is kept quiet while a Focus of the Mac is on (`notifications.focus_mute`): the window says it before a tone is asked for.
    pub fn set_focus_mute(&mut self, on: bool) {
        self.focus_mute = on;
    }

    /// How many tones a Focus has kept quiet.
    #[cfg(test)]
    pub fn muted(&self) -> usize {
        self.muted
    }

    /// Whether the banners that are told from now on have buttons. What is on show keeps what it was told with.
    pub fn set_buttons(&mut self, on: bool) {
        self.buttons = on;
    }

    /// Whether the banners that are told from now on have every email address in their words taken out for a mask (`hide_private`): the window says it
    /// before it asks for a banner, as it says the buttons. The banner is told, recorded and kept as what the person sees, so that a platform that shows
    /// only two lines and one that shows a subtitle as well say the same.
    pub fn set_hidden(&mut self, hide: bool) {
        self.hide = hide;
    }

    /// The note as the system is to be told it: its title and its body without what the person keeps private.
    fn masked(&self, mut note: Note) -> Note {
        if self.hide {
            note.title = address::masked(true, &note.title).into_owned();
            note.body = address::masked(true, &note.body).into_owned();
        }
        note
    }

    /// Keeps what the banner of this name was about, for a click on it later; a banner about nothing keeps nothing.
    fn keep_anchor(&mut self, name: &str, anchor: Option<&address::Anchor>) {
        let Some(anchor) = anchor else { return };
        self.anchors.retain(|(kept, _)| kept != name);
        self.anchors.push_back((name.to_string(), anchor.clone()));
        while self.anchors.len() > ANCHORS_KEPT {
            self.anchors.pop_front();
        }
    }

    /// Says whose picture the next banner of the pane named `tag` wears (b3508, `picture`): the tile of `look`, which the caller reads from the rail's own tile of the pane, or none for a pane that has no agent's tile. It holds for
    /// that one banner and for no other: a banner of another pane, and a later banner of this one, are told plain until the caller says again.
    pub fn dress(&mut self, tag: String, look: Option<picture::Look>) {
        self.dressed = look.map(|look| (tag, look));
    }

    /// The look that was said for the banner of `tag`, taken: a look said for another pane is let go of, and none is left for a banner after this.
    fn take_dress(&mut self, tag: &str) -> Option<picture::Look> {
        self.dressed.take().filter(|(said_for, _)| said_for == tag).map(|(_, look)| look)
    }

    /// What the last banner that was told wore: its tile and the dot of its kind, or none where it wore none.
    #[cfg(test)]
    pub fn last_picture(&self) -> Option<(&picture::Look, Option<crate::mark::Status>)> {
        self.last_picture.as_ref().map(|(look, dot)| (look, *dot))
    }

    /// How loud the tones that are asked for from now on are (`notifications.sound_volume`). A tone that is playing keeps the volume it began with.
    pub fn set_volume(&mut self, volume: crate::config::SoundVolume) {
        self.volume = volume;
    }

    /// Which sound each state plays from now on, in the order of `config::grid::STATES` (`notifications.working_tone` and the three like it, b3507). A tone
    /// that is playing keeps the sound it began with.
    pub fn set_tones(&mut self, picks: [crate::config::SoundTone; 4]) {
        self.picks = picks;
    }

    /// Plays `tone` once at the volume that was told last, for the Play button of Settings (b3507): what a person asks to hear is heard whatever the switches of the
    /// grid say, the gaps between tones and a Focus, and it takes no place in them (the next tone of a state is held back by none of it). Nothing is recorded in
    /// the log: no pane is told about.
    pub fn preview(&mut self, tone: crate::config::SoundTone) {
        (self.tone_seam)(tone, self.volume);
        self.previews += 1;
        self.last_played = Some(tone);
    }

    /// The last sound that was handed to the speaker (a state's tone or Play), and how many times Play was pressed.
    pub fn played(&self) -> (Option<crate::config::SoundTone>, usize) {
        (self.last_played, self.previews)
    }

    /// What a press on a banner asks of the window, for the banner of this name and the id that the system gave back (none for a click on
    /// the banner itself). A click, and the button `Open`, always bring the pane to the front, whatever became of the banner: a pane
    /// is never lost for being clicked late. A button that acts is taken only while the banner is on show with it: a press on one that was
    /// taken away (the ask was answered, the person came back), or told again without it, asks nothing of the window. An id that no list of
    /// ours has asks nothing either.
    pub fn respond(&self, name: &str, action_id: Option<&str>) -> Option<Response> {
        let action = match action_id {
            None => Action::Open,
            Some(id) => Action::of_id(id)?,
        };
        match action {
            Action::Open => {
                let anchor = self.anchors.iter().find(|(kept, _)| kept == name).map(|(_, anchor)| anchor.clone());
                let bound = anchor.as_ref().is_some_and(|place| place.recipient.is_some());
                if !crate::notify::assistant::can_open(name, bound) { return None }
                if bound {
                    let (machine, pane) = untag(name)?;
                    if !self.ledger.shows_ask(&tag(machine.as_deref(), pane), name) {
                        return None;
                    }
                }
                Some(Response { tag: name.to_string(), action, ask_id: None, said: None, thread: None, anchor })
            }
            _ => self.ledger.press(name, action),
        }
    }

    /// What a button of this banner did cannot be done twice: it is used up, and the system has taken the banner away with the press. The
    /// banner's own click still brings its pane up.
    pub fn spend(&mut self, name: &str) {
        self.ledger.spend(name);
    }

    /// Bounces the Dock icon once when an agent is waiting or has failed while Cursio is in the background, rate-limited by
    /// [`BOUNCE_COOLDOWN`]. Callers have already gated on notifications being enabled, the window being away, and the pane not being
    /// watched. Where there is a taskbar instead of a Dock (Windows) the same decision makes the button flash: it is kept as due, for the window
    /// to take (`take_attention`).
    pub fn bounce_if_needed(&mut self, kind: Kind) -> bool {
        let seam = self.bounce_seam;
        let bounced = self.bounce.poll(
            Instant::now(),
            BounceCandidate {
                at: Duration::ZERO,
                kind: Some(kind),
                notifications_enabled: true,
                active_app: false,
                watched: false,
            },
            seam,
        );
        #[cfg(any(windows, test))]
        if bounced {
            self.attention = true;
        }
        bounced
    }

    /// Whether the taskbar button is due to flash since this was last asked. Asking takes the word, so one bounce is one flash. The window asks
    /// after each thing that was told (`Shell::flash_if_asked`) and calls GPUI's own `request_attention`, which leaves a window in front alone.
    #[cfg(any(windows, test))]
    pub fn take_attention(&mut self) -> bool {
        std::mem::take(&mut self.attention)
    }

    /// Plays the tone of `state` for what happened to the pane of `note`, unless this pane said something a moment ago or any tone began
    /// within `TONE_GAP` (agents that stop together make one tone). A script has no speaker: it reads the record, which says
    /// `tone-needs`, `tone-error`, `tone-done` or `tone-working` for each tone that was played. The caller has already asked
    /// `config::grid::fires` and kept to the quiet rules (the window is away and the pane is not watched). Whether it was played.
    pub fn tone(&mut self, state: crate::config::grid::State, note: &Note) -> bool {
        // A pane may play each tone once in `GAP`, and any tone begins no sooner than `TONE_GAP` after the one before it, unless it is for
        // something that wants the person more (an ask after the beginning of work, a failure after a finish): that is never lost to a
        // quieter tone that came a moment before it.
        let tag = format!("{}#tone-{}", note.tag(), state.word());
        let now = Instant::now();
        let outranked = self.last_tone_state.is_some_and(|last| state.urgency() < last.urgency());
        if self.recent.get(&tag).is_some_and(|last| now.saturating_duration_since(*last) < GAP)
            || (!outranked && self.last_tone.is_some_and(|last| now.saturating_duration_since(last) < TONE_GAP))
        {
            return false;
        }
        // The banners of the system are quiet in a Focus, and so is the tone, unless the person said it should play there. It is asked last, so
        // that the Mac is asked (and, the first time, asks the person) only about a tone that would have been played; a tone that a Focus kept
        // quiet takes no place in the gaps, and the one that comes after the Focus is not held back by it.
        if self.focus_mute && (self.focus_seam)() {
            self.muted += 1;
            return false;
        }
        self.recent.insert(tag, now);
        self.play_tone(state, note, now);
        true
    }

    /// Begins the tone of `state` for `note` at `now`: the gaps that `tone` keeps are read from it, the record has it, and the player (the seam) is asked. Whether a tone is asked for is
    /// decided before this (`tone` by the gaps and a Focus, `test` by a Focus alone).
    fn play_tone(&mut self, state: crate::config::grid::State, note: &Note, now: Instant) {
        self.last_tone = Some(now);
        self.record_as(&format!("tone-{}", state.word()), note);
        let pick = self.picks[crate::config::grid::STATES.iter().position(|each| *each == state).expect("a state is one of the four")];
        (self.tone_seam)(pick, self.volume);
        self.last_played = Some(pick);
        self.tones += 1;
        self.last_tone_state = Some(state);
    }

    /// How many tones were played, and which was the last.
    pub fn tones(&self) -> (usize, Option<crate::config::grid::State>) {
        (self.tones, self.last_tone_state)
    }

    /// Says it, unless this pane said something a moment ago. Whether it
    /// was said.
    pub fn deliver(&mut self, note: Note, cx: &mut dyn Poster) -> bool {
        let actions = Actions::for_note(note.kind, None, self.buttons);
        self.deliver_with(note, actions, None, cx)
    }

    /// Says that a Thread's limit has reset, with `Continue` and `Open` (or as plain words, when the person has switched the buttons off), and
    /// `Continue all` between them when `with` Threads, this one among them, stand stopped by the same limit and `with` is two or more.
    /// `thread` is the id of the conversation the banner is about: the press carries it back, so that `Continue` is never said to a pane
    /// that holds another one by then. Whether it was said.
    pub fn limit_reset(&mut self, note: Note, thread: &str, with: usize, cx: &mut dyn Poster) -> bool {
        let actions = Actions::for_limit_reset(self.buttons, with);
        self.deliver_with(note, actions, Some(thread.to_string()), cx)
    }

    fn deliver_with(&mut self, note: Note, actions: Actions, thread: Option<String>, cx: &mut dyn Poster) -> bool {
        let note = self.masked(note);
        let tag = note.tag();
        let look = self.take_dress(&tag);
        let now = Instant::now();
        // Work that begins has a gap of its own: a banner for it must not use up the pane's gap, or the ask, the failure or the finish that
        // follows in the same second would be the one that is lost. (The ledger still has one banner on show for each pane: the newest.)
        let gap_key = if note.kind == Kind::Working { format!("{tag}#working") } else { tag.clone() };
        if note.kind != Kind::Told
            && self
                .recent
                .get(&gap_key)
                .is_some_and(|last| now.saturating_duration_since(*last) < GAP)
        {
            return false;
        }
        self.recent.insert(gap_key, now);
        self.bounce_if_needed(note.kind);
        self.record(&note);
        // A banner with buttons, or one of a Thread's (which a click can still bring up), is on the ledger whether the system is told or not,
        // so that a script, which has no banner to press, presses it through the same door (`Shell::press_banner`); any other without
        // buttons is on it only while the system shows it.
        let tracked = !actions.list().is_empty() || thread.is_some();
        if self.system || tracked {
            let bound = note.anchor.as_ref().is_some_and(|place| place.recipient.is_some());
            let saved = note.anchor.as_ref().and_then(|place| place.recipient.as_ref())
                .filter(|_| self.system && note.machine.is_none())
                .and_then(|recipient| crate::assistant_notifications::Banner::issue(&tag, note.pane, recipient));
            let (name, before) = match saved {
                Some(name) => self.ledger.post_named(&tag, bound, Some(name)),
                None => self.ledger.post(&tag, bound),
            };
            self.keep_anchor(&name, note.anchor.as_ref());
            if let Some(before) = before
                && self.system
            {
                cx.dismiss(&before);
            }
            if tracked {
                let offer = Offer { actions: actions.clone(), ask_id: None, said: None, thread };
                self.last_banner = Some((name.clone(), offer.clone()));
                self.ledger.offer(&name, offer);
            }
            if self.system {
                let notification = SystemNotification {
                    tag: SharedString::from(name),
                    title: SharedString::from(note.title.clone()),
                    body: SharedString::from(note.body.clone()),
                    actions: actions.for_system(),
                };
                match &look {
                    Some(look) => cx.post_pictured(notification, look, picture::dot_of(note.kind)),
                    None => cx.post(notification),
                }
            }
        }
        self.count += 1;
        #[cfg(test)]
        {
            self.last_picture = look.map(|look| (look, picture::dot_of(note.kind)));
        }
        self.last = Some(note);
        true
    }

    /// Something about Cursio itself, which the user cannot see anywhere else:
    /// said whether the window is in front or not.
    pub fn announce(&mut self, title: &str, body: &str, cx: &mut dyn Poster) -> bool {
        self.deliver(
            Note {
                machine: None,
                pane: 0,
                kind: Kind::Message,
                title: title.to_string(),
                body: body.to_string(),
                anchor: None,
            },
            cx,
        )
    }

    /// What `Send a test` of the Notifications page does: one notification of Cursio's own, told now whatever the window is doing and whatever the gaps say (a second
    /// press is a second one), as a banner where `banner` says banners are on, and the tone of Done at the volume that was told (`set_volume`), whether the grid has a
    /// sound for Done or not (the volume is what the row above the button is for). A Focus of the Mac keeps the tone quiet when the person said it should, as it keeps any
    /// tone. Whether anything was told or played.
    pub fn test(&mut self, banner: bool, cx: &mut dyn Poster) -> bool {
        let note = Note {
            machine: None,
            pane: 0,
            kind: Kind::Told,
            title: tr!("This is a test").to_string(),
            body: tr!("A real one looks and sounds like this").to_string(),
            anchor: None,
        };
        let told = banner && self.deliver(note.clone(), cx);
        // The tone asks nothing of the gaps, but a Focus keeps it quiet where the person said so, and what a Focus kept quiet is counted as that and not as played.
        let played = if self.focus_mute && (self.focus_seam)() {
            self.muted += 1;
            false
        } else {
            self.play_tone(crate::config::grid::State::Done, &note, Instant::now());
            true
        };
        told || played
    }

    /// The user is back: what was said while they were away is out of date.
    pub fn retract(&mut self, cx: &mut dyn Poster) {
        for name in self.ledger.clear() {
            if self.system {
                cx.dismiss(&name);
            }
        }
    }

    /// What a Manager's helpers did together, told as ONE notice in the Manager's name (`helpers`): `note` is the Manager's own, with the words of the count, and `helpers` are the panes
    /// it speaks for. The first time it is a banner, and the line that the first of the helpers was told under its own name is taken away, since this notice speaks for that end now. Every
    /// time after, it is the same notice told again under its name, which the system shows as an update, with no banner and no sound. It has a place of its own, so that what the
    /// Manager's own pane is on show with (an ask) is never taken away by it. Whether anything was told.
    pub fn group(&mut self, note: Note, helpers: &[u32], cx: &mut dyn Poster) -> bool {
        let note = self.masked(note);
        let slot = note.tag();
        let look = self.take_dress(&slot);
        let (name, fresh) = self.ledger.group(&slot);
        self.keep_anchor(&name, note.anchor.as_ref());
        if fresh {
            for helper in helpers {
                if let Some(before) = self.ledger.take_end(&tag(note.machine.as_deref(), *helper))
                    && self.system
                {
                    cx.dismiss(&before);
                }
            }
            self.count += 1;
            self.record(&note);
        } else {
            self.record_as("update", &note);
        }
        if self.system {
            let notification = SystemNotification {
                tag: SharedString::from(name),
                title: SharedString::from(note.title.clone()),
                body: SharedString::from(note.body.clone()),
                actions: Actions::default().for_system(),
            };
            match &look {
                Some(look) => cx.post_pictured(notification, look, picture::dot_of(note.kind)),
                None => cx.post(notification),
            }
        }
        #[cfg(test)]
        {
            self.last_picture = look.map(|look| (look, picture::dot_of(note.kind)));
        }
        self.last = Some(note);
        true
    }

    /// A pane is closed: whatever is on show for it goes with it (what it told, and where it is a Manager what its helpers' notice told), since a press on it could only come to nothing.
    /// What the system lets us take back is what this run told and has not been taken away since; a banner that the person put away, or that an earlier run of the program left in
    /// the notification centre, is not ours to reach. How many were taken away.
    pub fn forget_pane(&mut self, machine: Option<&str>, pane: u32, cx: &mut dyn Poster) -> usize {
        let names = self.ledger.take_all(&tag(machine, pane));
        for name in &names {
            if self.system {
                cx.dismiss(name);
            }
        }
        self.withdrawn += names.len();
        names.len()
    }

    pub fn last(&self) -> Option<&Note> {
        self.last.as_ref()
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// How many notifications were taken away because what they told of was answered or withdrawn.
    pub fn withdrawn(&self) -> usize {
        self.withdrawn
    }

    /// The name of the last banner that was told with the chance of buttons (an ask's, or a limit's reset), whether it is still on show or
    /// not (a script presses it late on purpose).
    pub fn last_banner_name(&self) -> Option<&str> {
        self.last_banner.as_ref().map(|(name, _)| name.as_str())
    }

    /// What that banner offered: the labels of its buttons in order, and the line a yes would allow when it has one.
    pub fn last_banner_offer(&self) -> Option<(Vec<&'static str>, Option<&str>)> {
        let (_, offer) = self.last_banner.as_ref()?;
        Some((offer.actions.list().iter().map(|action| action.label()).collect(), offer.said.as_deref()))
    }

    /// Where the numbers of the asks of this run begin (`waiting::Queue::starting_at`). A banner of an ask is named after the ask (`ask`), and the system may keep a banner after
    /// the run that told it is gone and hand a press on it to the next run, by its name: a name that this run gave to another ask would be taken for that one. So for a run that
    /// tells the system the numbers begin from the clock, in microseconds, as those of the other banners begin from it in milliseconds (`Ledger::new`), which they never meet.
    /// A run that tells nobody (a script's) has nothing left behind it, and numbers its asks from nought, as they always were.
    pub fn first_ask_number(&self) -> u64 {
        if !self.system {
            return 0;
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        now.as_micros() as u64
    }

    /// Tells the system of an ask under the ask's own name (`waiting::Id`). A new ask is a banner, and the notification of the pane
    /// that it takes the place of is taken away. The same ask told again, in other words, is an update under the same name, which the
    /// system shows without a banner and without a sound. Whether anything was told.
    ///
    /// `allows` is the one line that a yes would be given to, when the ask is one that a banner can be answered for (see `AskFacts`): the
    /// banner has `Allow` and `Deny` only when its own words say that line whole, so a banner whose body lacks it has `Open` only.
    pub fn ask(&mut self, id: &str, note: Note, fresh: bool, allows: Option<&str>, cx: &mut dyn Poster) -> bool {
        // The words are masked before the line that a yes would allow is looked for in them: a line with an address in it is not said whole, and so it has no yes.
        let note = self.masked(note);
        let tag = note.tag();
        let bound = note.anchor.as_ref().is_some_and(|place| place.recipient.is_some());
        let name = crate::notify::assistant::ask_name(id, bound);
        if !crate::notify::assistant::accept_ask(fresh, self.ledger.shows_ask(&tag, &name)) { return false }
        self.keep_anchor(&name, note.anchor.as_ref());
        let look = self.take_dress(&tag);
        let allows = allows.filter(|line| note.body.contains(*line));
        let actions = Actions::for_note(note.kind, Some(AskFacts { id, allows }), self.buttons);
        if fresh {
            if let Some(before) = self.ledger.raise_ask(&tag, &name)
                && self.system
            {
                cx.dismiss(&before);
            }
            self.bounce_if_needed(note.kind);
            self.count += 1;
            self.record_as(note.kind.word(), &note);
        } else {
            if !self.ledger.shows_ask(&tag, &name) {
                return false;
            }
            self.record_as("update", &note);
        }
        // What is on show is what it was last told with, which is what a press is checked against.
        let said = allows.filter(|_| actions.has(Action::Allow)).map(str::to_string);
        let offer = Offer { actions: actions.clone(), ask_id: Some(id.to_string()), said, thread: None };
        self.last_banner = Some((name.clone(), offer.clone()));
        self.ledger.offer(&name, offer);
        if self.system {
            let notification = SystemNotification {
                tag: SharedString::from(name),
                title: SharedString::from(note.title.clone()),
                body: SharedString::from(note.body.clone()),
                actions: actions.for_system(),
            };
            match &look {
                Some(look) => cx.post_pictured(notification, look, picture::dot_of(note.kind)),
                None => cx.post(notification),
            }
        }
        #[cfg(test)]
        {
            self.last_picture = look.map(|look| (look, picture::dot_of(note.kind)));
        }
        self.last = Some(note);
        true
    }

    /// An ask is not asked any more (it was answered, or the agent gave it up): what told of it is taken away.
    pub fn withdraw_ask(&mut self, id: &str, cx: &mut dyn Poster) {
        let mut name = crate::notify::assistant::ask_name(id, false);
        if !self.ledger.lower_ask(&name) {
            name = crate::notify::assistant::ask_name(id, true);
            if !self.ledger.lower_ask(&name) { return }
        }
        self.withdrawn += 1;
        if let Some((machine, pane)) = untag(&name) {
            let note = Note { machine, pane, kind: Kind::Waiting, title: id.to_string(), body: String::new(), anchor: None };
            self.record_as("withdrawn", &note);
        }
        if self.system {
            cx.dismiss(&name);
        }
    }

    fn record(&self, note: &Note) {
        self.record_as(note.kind.word(), note);
    }

    fn record_as(&self, word: &str, note: &Note) {
        let Some(path) = &self.log else {
            return;
        };
        let line = format!(
            "{}\t{}\t{}\t{}\t{}\n",
            word,
            note.machine.as_deref().unwrap_or("-"),
            note.pane,
            note.title,
            note.body
        );
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = file.write_all(line.as_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn shell(name: &str) -> bool {
        matches!(name, "zsh" | "bash" | "fish")
    }

    #[test]
    fn the_number_on_the_dock_is_empty_for_none_exact_to_ninety_nine_and_then_ninety_nine_plus() {
        assert_eq!(badge_text(0), "");
        assert_eq!(badge_text(1), "1");
        assert_eq!(badge_text(42), "42");
        assert_eq!(badge_text(99), "99");
        assert_eq!(badge_text(100), "99+");
        assert_eq!(badge_text(100_000), "99+");
    }

    #[test]
    fn the_dock_carries_the_number_only_while_the_window_is_away_and_the_person_wants_it() {
        assert_eq!(dock_label(true, 3, false), Some("3".to_string()));
        assert_eq!(dock_label(true, 250, false), Some("99+".to_string()));
        // Nothing asks, or the window is in front: no number.
        assert_eq!(dock_label(true, 0, false), None);
        assert_eq!(dock_label(true, 3, true), None);
        // Switched off: the number is taken away at once, with asks waiting and the window away.
        assert_eq!(dock_label(false, 3, false), None);
        assert_eq!(dock_label(false, 250, false), None);
    }

    #[test]
    fn durations_are_said_the_way_a_person_would() {
        assert_eq!(how_long(secs(0)), "<1s");
        assert_eq!(how_long(secs(8)), "8s");
        assert_eq!(how_long(secs(59)), "59s");
        assert_eq!(how_long(secs(60)), "1m");
        assert_eq!(how_long(secs(134)), "2m 14s");
        assert_eq!(how_long(secs(599)), "9m 59s");
        assert_eq!(how_long(secs(3599)), "59m");
        assert_eq!(how_long(secs(3900)), "1h 5m");
        assert_eq!(how_long(secs(7 * 3600 + 20 * 60)), "7h 20m");
    }

    #[test]
    fn a_pane_is_known_by_its_tag() {
        assert_eq!(tag(None, 7), "cursio::7");
        assert_eq!(tag(Some("dev box"), 12), "cursio:dev box:12");
        assert_eq!(untag("cursio::7"), Some((None, 7)));
        assert_eq!(untag("cursio:dev box:12"), Some((Some("dev box".into()), 12)));
        // A name with a colon in it still comes apart at the last one.
        assert_eq!(untag(&tag(Some("a:b"), 3)), Some((Some("a:b".into()), 3)));
        assert_eq!(untag("other:1"), None);
        assert_eq!(untag("cursio:x:y"), None);
        assert_eq!(untag("cursio:"), None);
    }

    #[test]
    fn a_notification_is_known_by_the_pane_it_is_about() {
        assert_eq!(untag("cursio::7#1790000000123"), Some((None, 7)));
        assert_eq!(untag("cursio:dev box:12#5"), Some((Some("dev box".into()), 12)));
        // A `#` that is part of a machine's name is no number.
        assert_eq!(untag("cursio:dev#2:4"), Some((Some("dev#2".into()), 4)));
        assert_eq!(untag("cursio:dev#2:4#9"), Some((Some("dev#2".into()), 4)));
        assert_eq!(untag("cursio::7#"), None);
        assert_eq!(untag("cursio::7#x"), None);
    }

    #[test]
    fn every_notification_has_a_name_of_its_own() {
        let mut ledger = Ledger::starting_at(100);
        let pane = tag(None, 1);
        let (first, before) = ledger.post(&pane, false);
        assert_eq!(first, "cursio::1#101");
        assert_eq!(before, None);
        // The next one for the pane is named otherwise, and takes the first's
        // place.
        let (second, before) = ledger.post(&pane, false);
        assert_ne!(second, first);
        assert_eq!(before.as_deref(), Some(first.as_str()));
        // Both are still about the pane.
        assert_eq!(untag(&first), Some((None, 1)));
        assert_eq!(untag(&second), Some((None, 1)));
    }

    #[test]
    fn a_pane_has_one_on_show_and_the_user_coming_back_takes_them_all() {
        let mut ledger = Ledger::starting_at(0);
        let (a, _) = ledger.post(&tag(None, 1), false);
        let (_, before) = ledger.post(&tag(Some("devbox"), 1), false);
        assert_eq!(before, None, "another machine's pane 1 is another pane");
        let (b, before) = ledger.post(&tag(None, 1), false);
        assert_eq!(before.as_deref(), Some(a.as_str()));
        let mut on_show = ledger.clear();
        on_show.sort();
        assert_eq!(on_show.len(), 2);
        assert!(on_show.contains(&b));
        assert!(!on_show.contains(&a), "the one that was taken away is not on show");
        assert!(ledger.clear().is_empty());
    }

    #[test]
    fn an_ask_is_on_show_under_its_own_name_and_told_again_it_is_an_update() {
        let mut ledger = Ledger::starting_at(0);
        let pane = tag(None, 3);
        assert_eq!(ledger.raise_ask(&pane, "cursio::3#7"), None);
        assert!(ledger.shows_ask(&pane, "cursio::3#7"));
        // Told again, it has the same name: nothing is taken away, and the system takes it for an update.
        assert_eq!(ledger.raise_ask(&pane, "cursio::3#7"), None);
        // The next ask of the pane takes its place, and the one before is the one to take away.
        assert_eq!(ledger.raise_ask(&pane, "cursio::3#9").as_deref(), Some("cursio::3#7"));
        assert!(!ledger.shows_ask(&pane, "cursio::3#7"));
        // One that is answered is not on show any more; one that was not on show is not either.
        assert!(!ledger.lower_ask("cursio::3#7"));
        assert!(ledger.lower_ask("cursio::3#9"));
        assert!(!ledger.shows_ask(&pane, "cursio::3#9"));
        // The name of an ask is a name that tells which pane it is about, as every notification's is.
        assert_eq!(untag("cursio::3#9"), Some((None, 3)));
        assert_eq!(untag("cursio:devbox:3#9"), Some((Some("devbox".to_string()), 3)));
    }

    #[test]
    fn a_run_does_not_reuse_the_names_of_an_earlier_one() {
        let first = Ledger::new();
        std::thread::sleep(Duration::from_millis(3));
        let later = Ledger::new();
        assert!(later.serial > first.serial);
    }

    #[test]
    fn a_command_finished_when_the_shell_is_back() {
        assert_eq!(program_finished(Some("cargo"), "zsh", shell), Some("cargo"));
        assert_eq!(program_finished(Some("zsh"), "zsh", shell), None);
        assert_eq!(program_finished(Some("cargo"), "rustc", shell), None);
        assert_eq!(program_finished(None, "zsh", shell), None);
        assert_eq!(program_finished(Some("zsh"), "cargo", shell), None);
    }

    #[test]
    fn an_agent_that_worked_and_stopped_is_waiting() {
        let start = Instant::now();
        let mut activity = Activity::default();
        // Output every second for six seconds: a spinner.
        for second in 0..=6 {
            activity.output(start + secs(second));
        }
        assert!(!activity.went_quiet(start + secs(8), secs(10), secs(3)));
        assert!(activity.went_quiet(start + secs(17), secs(10), secs(3)));
        // Once per stretch of work.
        assert!(!activity.went_quiet(start + secs(60), secs(10), secs(3)));
    }

    #[test]
    fn a_program_that_only_started_is_not_waiting() {
        let start = Instant::now();
        let mut activity = Activity::default();
        // A screen drawn in one go.
        activity.output(start);
        activity.output(start + Duration::from_millis(400));
        assert!(!activity.went_quiet(start + secs(30), secs(10), secs(3)));
    }

    #[test]
    fn a_pause_starts_a_new_stretch_of_work() {
        let start = Instant::now();
        let mut activity = Activity::default();
        for second in 0..=5 {
            activity.output(start + secs(second));
        }
        // Quiet for a minute, then a short burst of output.
        activity.output(start + secs(65));
        activity.output(start + secs(66));
        assert!(!activity.went_quiet(start + secs(100), secs(10), secs(3)));
    }

    #[test]
    fn what_the_program_said_itself_is_not_said_again() {
        let start = Instant::now();
        let mut activity = Activity::default();
        for second in 0..=5 {
            activity.output(start + secs(second));
        }
        activity.said();
        assert!(!activity.went_quiet(start + secs(30), secs(10), secs(3)));
        // Output afterwards that is not much of a stretch does not undo it.
        activity.output(start + secs(31));
        assert!(!activity.went_quiet(start + secs(60), secs(10), secs(3)));
        // New work does.
        for second in 70..=75 {
            activity.output(start + secs(second));
        }
        assert!(activity.went_quiet(start + secs(90), secs(10), secs(3)));
    }

    #[test]
    fn silence_is_counted_from_the_last_output_or_from_when_it_began_to_be_watched() {
        let born = Instant::now();
        let mut activity = Activity::default();
        assert_eq!(activity.silent_for(born + secs(40), born), secs(40));
        activity.output(born + secs(5));
        assert_eq!(activity.silent_for(born + secs(40), born), secs(35));
        // Output from before it was watched does not count.
        let mut earlier = Activity::default();
        earlier.output(born);
        assert_eq!(earlier.silent_for(born + secs(3), born + secs(2)), secs(1));
    }

    #[test]
    fn silence_alone_is_nothing() {
        let mut activity = Activity::default();
        assert!(!activity.went_quiet(Instant::now() + secs(100), secs(10), secs(3)));
    }

    #[test]
    fn short_settings_work_for_tests() {
        let start = Instant::now();
        let mut activity = Activity::default();
        for step in 0..=4 {
            activity.output(start + Duration::from_millis(step * 300));
        }
        assert!(!activity.went_quiet(start + Duration::from_millis(1500), secs(1), secs(1)));
        assert!(activity.went_quiet(start + Duration::from_millis(2300), secs(1), secs(1)));
    }

    fn run_bounces(epoch: Instant, events: &[BounceCandidate]) -> (Vec<usize>, usize) {
        let mut seam_calls = 0usize;
        let mut gate = DockBounce::default();
        let mut bounced = Vec::new();
        for (idx, &event) in events.iter().enumerate() {
            if gate.poll(epoch, event, || seam_calls += 1) {
                bounced.push(idx);
            }
        }
        (bounced, seam_calls)
    }

    #[test]
    fn no_dock_bounce_while_cursio_is_the_active_app() {
        let epoch = Instant::now();
        let events = [
            BounceCandidate {
                at: secs(0),
                kind: agent_kind(crate::wire::AgentState::Waiting),
                notifications_enabled: true,
                active_app: true,
                watched: false,
            },
            BounceCandidate {
                at: secs(45),
                kind: agent_kind(crate::wire::AgentState::Error),
                notifications_enabled: true,
                active_app: true,
                watched: false,
            },
        ];
        let (bounced, calls) = run_bounces(epoch, &events);
        assert!(bounced.is_empty());
        assert_eq!(calls, 0);
    }

    #[test]
    fn no_dock_bounce_for_a_pane_the_person_is_looking_at() {
        let epoch = Instant::now();
        let events = [
            BounceCandidate {
                at: secs(0),
                kind: agent_kind(crate::wire::AgentState::Waiting),
                notifications_enabled: true,
                active_app: false,
                watched: true,
            },
            BounceCandidate {
                at: secs(45),
                kind: agent_kind(crate::wire::AgentState::Error),
                notifications_enabled: true,
                active_app: false,
                watched: true,
            },
        ];
        let (bounced, calls) = run_bounces(epoch, &events);
        assert!(bounced.is_empty());
        assert_eq!(calls, 0);
    }

    #[test]
    fn five_agents_that_wait_within_thirty_seconds_make_one_dock_bounce() {
        let epoch = Instant::now();
        let waiting = |at| BounceCandidate {
            at,
            kind: agent_kind(crate::wire::AgentState::Waiting),
            notifications_enabled: true,
            active_app: false,
            watched: false,
        };
        let events = [
            waiting(secs(0)),
            waiting(secs(4)),
            waiting(secs(11)),
            waiting(secs(19)),
            waiting(secs(29)),
            // Once the 30-second window has elapsed, a new waiting agent bounces again.
            waiting(secs(30)),
        ];
        let (bounced, calls) = run_bounces(epoch, &events[..5]);
        assert_eq!(bounced, vec![0]);
        assert_eq!(calls, 1);

        let (bounced_with_after, calls_with_after) = run_bounces(epoch, &events);
        assert_eq!(bounced_with_after, vec![0, 5]);
        assert_eq!(calls_with_after, 2);
    }

    #[test]
    fn no_dock_bounce_for_a_finished_or_working_agent_or_when_notifications_are_off() {
        let epoch = Instant::now();
        let events = [
            // Finished (`AgentState::Done`) never bounces.
            BounceCandidate {
                at: secs(0),
                kind: agent_kind(crate::wire::AgentState::Done),
                notifications_enabled: true,
                active_app: false,
                watched: false,
            },
            // Working (`AgentState::Working`) never bounces.
            BounceCandidate {
                at: secs(40),
                kind: agent_kind(crate::wire::AgentState::Working),
                notifications_enabled: true,
                active_app: false,
                watched: false,
            },
            // Bell and general messages never bounce.
            BounceCandidate {
                at: secs(80),
                kind: Some(Kind::Bell),
                notifications_enabled: true,
                active_app: false,
                watched: false,
            },
            BounceCandidate {
                at: secs(120),
                kind: Some(Kind::Message),
                notifications_enabled: true,
                active_app: false,
                watched: false,
            },
            // Waiting or failing when notifications are off never bounces.
            BounceCandidate {
                at: secs(160),
                kind: agent_kind(crate::wire::AgentState::Waiting),
                notifications_enabled: false,
                active_app: false,
                watched: false,
            },
            BounceCandidate {
                at: secs(200),
                kind: agent_kind(crate::wire::AgentState::Error),
                notifications_enabled: false,
                active_app: false,
                watched: false,
            },
        ];
        let (bounced, calls) = run_bounces(epoch, &events);
        assert!(bounced.is_empty());
        assert_eq!(calls, 0);
    }

    #[test]
    fn pretend_active_is_isolated_per_test_thread() {
        std::thread::scope(|s| {
            let a = s.spawn(|| {
                for _ in 0..200 {
                    pretend_active(Some(true));
                    assert_eq!(pretended_active(), Some(true));
                }
                pretend_active(None);
            });
            let b = s.spawn(|| {
                for _ in 0..200 {
                    pretend_active(Some(false));
                    assert_eq!(pretended_active(), Some(false));
                }
                pretend_active(None);
            });
            a.join().unwrap();
            b.join().unwrap();
        });
    }
}

#[cfg(test)]
mod buttons_tests;
#[cfg(test)]
mod limit_buttons_tests;
#[cfg(test)]
mod dock_count_tests;
#[cfg(test)]
mod told_tests;
// The taskbar button flashes where the Dock icon bounces (`build209`, n4).
#[cfg(test)]
mod flash_tests;
// The tones are played on Windows too (`build209`, n3).
#[cfg(test)]
mod sound_tests;

#[cfg(any(target_os = "macos", windows, test))]
pub mod tone;
pub mod marks;
// The picture on a banner: the tile of the agent it is about, with a dot for how the agent stands (b3508).
pub mod picture;
#[cfg(test)]
mod picture_tests;
#[cfg(test)]
mod banner_dress_tests;
#[cfg(test)]
mod grid_tests;
// The tone that a Focus of the Mac keeps quiet (`notifications.focus_mute`, b2336).
#[cfg(test)]
mod focus_mute_tests;
// `Send a test` of the Notifications page: a banner and a tone that no gap holds back.
#[cfg(test)]
mod test_notification_tests;
// The sound that each state plays is picked, and Play lets a person hear one (`notifications.working_tone` and the three like it, b3507).
#[cfg(test)]
mod tone_pick_tests;
// The ends of a Manager's helpers that come together are one notice (`workspace::helper_notice`), and what the system is told of it and of a pane that is closed.
pub mod helpers;
#[cfg(test)]
mod helpers_tests;

mod assistant;
pub(crate) mod choices;
pub(crate) mod assistant_rows;
pub(crate) use assistant::{allowed as assistant_allowed, body as assistant_body};
pub mod address;
#[cfg(test)]
mod address_tests;
// What tells a project from another that is called alike, in the first line of a banner: the computer and the folder, and what is kept of each in so few letters.
#[cfg(test)]
mod place_tests;
#[cfg(test)]
mod route_tests;
// The name of an ask's banner and a press that comes after the run that told it (`Notifier::first_ask_number`).
#[cfg(test)]
mod ask_names_tests;
