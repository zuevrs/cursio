//! The one path between the Thread's strip and window control: what the screen button and the strip ask for reaches the assembly (`attended::Live`), and what the controller
//! tells comes back to the strip as the strip's own events (`attended_ui`).
//!
//! Nothing else joins them. The strip's own boundary (`attended_ui::handle`) is not installed, so what an agent says reaches the strip only through the controller, which has
//! checked it already; and the strip decides nothing of authority: a press is a request here, and the controller says yes or no. Where the controller cannot do what the strip asks, the
//! strip is told it did not happen (a share that did not begin ends as one that was refused), never that it did.
//!
//! What waits on the platform (a yes, a stop, a go-on) runs off the interface thread, one thread for each press, so that a stop never queues behind a yes that is still being made:
//! a stop is counted first, and a yes that began before it takes back what it made as soon as it is made. A pause that the strip shows once a yes is made is held for the lease that it made.

use super::risk::{Risk, risk_of};
use crate::screen::attended::{self, Authority, Code, Live};
use crate::screen::attended_ui as ui;
use crate::unpoisoned::Locked as _;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

pub mod focus;

// The strip's microphone is the Thread's own dictation, asked for by the person's press and lit only when the window says its microphone is open.
mod mic;
pub use mic::{Ending, Press, Stage, Talks};

/// How long one yes lasts: what the guard allows at the most. A person who wants longer says yes again.
pub const LEASE_MS: u64 = crate::screen::attended_guard::MOST_LEASE_MS;

/// The number that the first question of the controller is given on the strip. The strip numbers its own questions from one, and the two never meet.
const FIRST_ASK: u64 = 1 << 32;

/// The last number given to a question of any controller. Each share has a controller and a table of questions of its own, so the count is the program's and not the table's: a press that
/// was meant for a question of a share that is over finds no question in the share that is open now, where it would find the first one if every share began at the same number.
static LAST_ASK: AtomicU64 = AtomicU64::new(FIRST_ASK - 1);

/// The most characters of an element's name that the strip is told.
const MOST_LABEL: usize = 80;

/// Where the strip is reached: the one strip of the app in the program (`Desktop`), one of its own in a test.
pub trait Face: Send + Sync {
    fn with(&self, change: &mut dyn FnMut(&mut ui::Ui));
}

/// The strip of the app: what the windows draw from.
pub struct Desktop;

impl Face for Desktop {
    fn with(&self, change: &mut dyn FnMut(&mut ui::Ui)) {
        ui::with(|strip| change(strip));
    }
}

/// The strip, as one share reaches it. When the next Go takes the place of a share that is still open, what that share tells from then on (as it is closed, or from a job of its own that
/// was still waiting) is no word for the strip, which shows the share that follows: the end of the one is not the end of the other.
struct ShareFace {
    /// The strip itself.
    face: Arc<dyn Face>,
    /// A Go has taken the share's place.
    left: AtomicBool,
}

impl Face for ShareFace {
    fn with(&self, change: &mut dyn FnMut(&mut ui::Ui)) {
        if !self.left.load(Ordering::SeqCst) {
            self.face.with(change);
        }
    }
}

/// Where what waits on the platform is run.
pub type Runner = Arc<dyn Fn(Box<dyn FnOnce() + Send>) + Send + Sync>;

/// A thread for each job, so that the interface thread is never held.
pub fn threads() -> Runner {
    Arc::new(|job| {
        if std::thread::Builder::new().name("window-control".to_string()).spawn(job).is_err() {
            crate::window_log::note("window control could not start a thread for a press of the person");
        }
    })
}

/// The questions that stand on the strip: the number the strip knows each by, the Thread it is of and the controller's own id for it.
#[derive(Default)]
struct Asks {
    open: Vec<(u64, String, String)>,
    /// The right to work was asked of the person once for this lease, because an agent that only looks tried to work: it is not asked for again until another lease.
    work_asked: bool,
    /// The screen that the ring on the strip was drawn for: the frame the point that rang it named. None where no ring was put on, or where the point named no frame.
    ring: Option<String>,
    /// Where the window of the share stands as the word that is being told was heard (`Bridge::heard`), set for the two words that draw an outline and for no other: what they stamp the outline with.
    window_at: Option<attended::Rect>,
    /// Where the window stood when the ring that stands was drawn, as the platform said it then. None where it did not say, and the ring is then never taken off for a move, for nothing says it is over the old place.
    ring_at: Option<attended::Rect>,
    /// The number of the question that stands and where the window stood when its outline was drawn: the same, for the outline of a question.
    ask_at: Option<(u64, attended::Rect)>,
}

impl Asks {
    fn unmark(&mut self, strip: &mut ui::Ui) {
        self.ring = None;
        self.ring_at = None;
        strip.apply(ui::Event::Unmarked);
    }

    fn put(&mut self, thread: &str, id: &str) -> u64 {
        if let Some((number, ..)) = self.open.iter().find(|(_, _, held)| held == id) {
            return *number;
        }
        let number = LAST_ASK.fetch_add(1, Ordering::SeqCst) + 1;
        self.open.push((number, thread.to_string(), id.to_string()));
        // The controller has one question at a time; a few more than that is a fault elsewhere, and the oldest goes.
        if self.open.len() > 4 {
            self.open.remove(0);
        }
        number
    }

    fn take(&mut self, number: u64) -> Option<(String, String)> {
        let at = self.open.iter().position(|(held, ..)| *held == number)?;
        let (_, thread, id) = self.open.remove(at);
        Some((thread, id))
    }

    fn forget(&mut self, id: &str) -> Option<u64> {
        let at = self.open.iter().position(|(_, _, held)| held == id)?;
        Some(self.open.remove(at).0)
    }

    fn forget_thread(&mut self, thread: &str) {
        self.open.retain(|(_, held, _)| held != thread);
    }
}

/// The reach that the controller's authority is, as the strip words it.
fn reach_of(authority: Authority) -> ui::Reach {
    match authority {
        Authority::View => ui::Reach::Look,
        Authority::Do => ui::Reach::Work,
    }
}

/// Why a lease is held back, as the strip words it.
fn pause_of(pause: attended::Pause) -> ui::PauseWhy {
    match pause {
        attended::Pause::Manual => ui::PauseWhy::Typing,
        attended::Pause::Question => ui::PauseWhy::Speaking,
        attended::Pause::Focus => ui::PauseWhy::Away,
        attended::Pause::Agent => ui::PauseWhy::Agent,
        attended::Pause::Person => ui::PauseWhy::Person,
    }
}

/// How a lease ended, as the strip words it. An end by `Replaced` is none: it is followed at once by the lease that replaced it.
fn end_of(why: attended::Ended) -> Option<ui::EndWhy> {
    Some(match why {
        attended::Ended::Stopped => ui::EndWhy::Person,
        attended::Ended::Expired => ui::EndWhy::Lost("the time that was given is over".to_string()),
        attended::Ended::ThreadEnded => ui::EndWhy::ThreadClosed,
        attended::Ended::Replaced => return None,
        attended::Ended::WindowGone => ui::EndWhy::WindowGone,
        attended::Ended::Escape => ui::EndWhy::DoubleEscape,
        attended::Ended::Agent => ui::EndWhy::Agent,
    })
}

fn rect_of(rect: attended::Rect) -> ui::Rect {
    ui::Rect::new(rect.x, rect.y, rect.w, rect.h)
}

/// What the look at the window after a step came to, as the strip tells it.
fn came_of(came: attended::Came) -> ui::Came {
    match came {
        attended::Came::Changed => ui::Came::Changed,
        attended::Came::Unchanged => ui::Came::Unchanged,
        attended::Came::Gone => ui::Came::Gone,
        attended::Came::Unseen => ui::Came::Unseen,
    }
}

/// What an element is called to the person: its name, or what kind of element it is where it has none.
fn label_of(target: &attended::Target) -> String {
    if target.secure { return String::new() }
    let name = target.name.trim();
    let said = if name.is_empty() { target.role.trim() } else { name };
    crate::graphemes::head(said, MOST_LABEL).to_string()
}

/// The question that a step is, as the strip puts it: one of the kinds that cannot be taken back, or the step on its own.
fn question_of(target: &attended::Target) -> ui::AskKind {
    if target.secure { return ui::AskKind::Manual(ui::Manual::Protected) }
    match risk_of(&target.role, &target.name) {
        Some(Risk::Send) => ui::AskKind::Risky(ui::Risk::Send),
        Some(Risk::Delete) => ui::AskKind::Risky(ui::Risk::Delete),
        Some(Risk::Permission) => ui::AskKind::Risky(ui::Risk::Permission),
        Some(Risk::Payment) => ui::AskKind::Risky(ui::Risk::Payment),
        None => ui::AskKind::Target,
    }
}

/// What the controller told, as the strip's own events, applied to the strip. What is told of a Thread that does not hold the strip's share is none of the strip's business, and the
/// questions that were asked for it are forgotten.
fn tell(strip: &mut ui::Ui, asks: &mut Asks, event: &attended::Event) {
    tell_of(strip, asks, event, None, None);
}

/// The same, where the controller's word of how a share ended is not the whole story: `ended_as` is how the strip is to say it (a screen that went is never a window that was closed, and a yes that
/// the platform could not be armed for is never the person's own stop). `held` is the screen that the controller holds for the lease now (`held_by`), which a refusal that says a screen is old is
/// weighed against.
fn tell_of(strip: &mut ui::Ui, asks: &mut Asks, event: &attended::Event, ended_as: Option<ui::EndWhy>, held: Option<&str>) {
    use attended::Event as Heard;
    let thread = event.thread();
    if !strip.is_of(thread) {
        asks.forget_thread(thread);
        return;
    }
    match event {
        Heard::Lent { authority, .. } => {
            asks.forget_thread(thread);
            asks.work_asked = false;
            asks.unmark(strip);
            let reach = reach_of(*authority);
            let (starting, going) = (matches!(strip.step(), ui::Step::Starting(_)), matches!(strip.step(), ui::Step::Live(_)));
            if starting {
                strip.apply(ui::Event::Granted { frame: None });
            }
            if (starting && reach == ui::Reach::Work) || going {
                strip.apply(ui::Event::Reach(reach));
            }
        }
        Heard::Held { why, .. } => {
            asks.forget_thread(thread);
            asks.ask_at = None;
            asks.unmark(strip);
            // The click on Pause can also trip the native input monitor.
            // Its late notification must not turn a deliberate pause into a transient one.
            if !strip.live().is_some_and(|l| l.paused == Some(ui::PauseWhy::Person)) {
                strip.apply(ui::Event::Paused(pause_of(*why)));
            }
        }
        Heard::Resumed { .. } => strip.apply(ui::Event::Resumed),
        Heard::Ended { why, .. } => {
            let said = match ended_as {
                Some(known) => Some(known),
                None => end_of(*why),
            };
            if said.is_some() || asks.ring.is_some() { asks.unmark(strip); }
            if let Some(why) = said {
                asks.forget_thread(thread);
                asks.work_asked = false;
                strip.apply(ui::Event::Ended(why));
            }
        }
        Heard::Pointed { target, frame, .. } => match target.rect {
            Some(rect) => {
                asks.ring = frame.clone();
                asks.ring_at = asks.window_at;
                // The ring is bound to the frame that the point named: the Voice screen draws it only over the picture of that frame.
                let highlight = ui::Highlight { rect: rect_of(rect), label: label_of(target), says: String::new(), doing: false };
                strip.apply_at(ui::Event::Pointed { frame: frame.clone(), highlight }, asks.window_at.map(rect_of));
            }
            // The window named no place for this element, and the ring that stands is over the one that was pointed at before: it is taken off, not left to point at the wrong thing.
            None => {
                asks.unmark(strip);
            }
        },
        // The platform answered that the step was carried out (the controller says it only then): the person is told what was done and to what, and what the window came to after it (`came`, which is not
        // the same thing: a press that went out may have done nothing). What the panels over the screen ring goes with it, and the
        // picture on the Voice screen keeps its ring as the record of the step (`ui::Event::Worked`), but only where it is over the element that was worked: where the window changed under the ring and
        // another element was worked, the ring is taken off.
        Heard::Worked { target, kind, came, .. } => {
            asks.ring = None;
            asks.ring_at = None;
            let over_it = strip.live().and_then(|live| live.marking.as_ref()).zip(target.rect).is_some_and(|(ring, rect)| ring.rect == rect_of(rect));
            if !over_it {
                strip.apply(ui::Event::Unmarked);
            }
            strip.apply(ui::Event::Worked(ui::Done { label: label_of(target), action: (*kind).to_string(), came: (*came).map(came_of) }));
        }
        Heard::Approval { id, target, kind, .. } => {
            if strip.live().and_then(|l| l.marking.as_ref()).is_some_and(|mark| {
                mark.label != label_of(target) || Some(mark.rect) != target.rect.map(rect_of)
            }) { asks.unmark(strip); }
            let number = asks.put(thread, id);
            asks.ask_at = asks.window_at.map(|at| (number, at));
            let rect = target.rect.map(rect_of).unwrap_or_default();
            let step = ui::Target { selector: String::new(), label: label_of(target), action: (*kind).to_string(), rect };
            strip.apply(ui::Event::Asks(ui::Ask { id: number, kind: question_of(target), target: step }));
        }
        Heard::Approved { id, .. } | Heard::Declined { id, .. } | Heard::Withdrawn { id, .. } => {
            if let Some(number) = asks.forget(id) {
                strip.apply(ui::Event::Unasked(number));
            }
        }
        // An agent that only looks tried to work: the person is asked once whether it may, as a person's words that wait for the same right are.
        Heard::Refused { code: Code::ViewOnly, .. } => {
            if !asks.work_asked {
                asks.work_asked = true;
                strip.needs(ui::Needs { authority: true, approval: false });
            }
        }
        // A point or a press was refused because the window is not as the agent saw it, or the element it named is not there as it named it: the ring that stands was drawn for a screen that is gone
        // and may be over another thing now, so it is taken off as it is for a point that names no place. Not when the refusal is of an older screen than the ring's (`ring_is_outdated`), as one
        // that comes late is: it says nothing of a ring that was drawn after it. A question that waits for the person is the controller's to take back, and stays.
        Heard::Refused { code, frame, .. } if outdates_ring(*code) && ring_is_outdated(asks.ring.as_deref(), frame.as_deref(), held) => {
            asks.unmark(strip);
        }
        Heard::Refused { op: attended::Op::Act, code: Code::Occluded, .. } => {
            // Feedback only. Focus, pending approvals and the lease belong to the controller.
            strip.apply(ui::Event::Covered);
        }
        Heard::Looked { .. } => {
            if asks.ring.as_deref() != held { asks.unmark(strip); }
        }
        Heard::Refused { .. } => {}
    }
}

/// Whether the ring that stands is over a screen that a refusal says is old. A refusal is about the screen its request named (`claimed`): the ring is outdated where that is the screen the
/// ring was drawn for (`ring`), and where the ring was drawn for a screen other than the one that the controller holds now (`held`), for the screen has been seen again since and nothing
/// says that the place is still right. A refusal of another screen than the ring's, while the ring is of the screen that the controller holds, is a request made on an older look, which
/// reached the controller late, and it says nothing of a ring that was drawn after it. Where the ring or the held screen is not known, the ring is taken off, as it was before a
/// refusal named a screen.
fn ring_is_outdated(ring: Option<&str>, claimed: Option<&str>, held: Option<&str>) -> bool {
    let (Some(ring), Some(held)) = (ring, held) else { return true };
    claimed == Some(ring) || ring != held
}

/// Read the live frame before taking bridge locks, including on a new tree or point.
fn held_by(controller: &attended::Controller, event: &attended::Event) -> Option<String> {
    match event {
        attended::Event::Looked { thread } | attended::Event::Pointed { thread, .. } => {
            controller.lease_facts(thread).filter(|facts| !facts.paused).and_then(|facts| facts.frame)
        }
        attended::Event::Refused { thread, code, .. } if outdates_ring(*code) => controller.lease_facts(thread).and_then(|facts| facts.frame),
        _ => None,
    }
}

/// Whether a refusal says that the screen a ring was drawn for is not as the agent saw it (it changed, or the window is gone), or that the element the agent named is not there as it named it (gone, or
/// there more than once). Any other refusal is about the request or what the lease allows, and says nothing of the screen, so the ring that stands is still right.
fn outdates_ring(code: Code) -> bool {
    matches!(code, Code::Stale | Code::WindowGone | Code::NotFound | Code::Ambiguous)
}

/// The platform's word that the mark it drew for a point at `place` was left behind (the window was seen elsewhere since), as it concerns the strip of `thread`: the ring that stands over that very place
/// is taken off, for the element is not there any more. A ring over another place is a point that was made after the window moved, which rings the element where it is, and a word that comes late
/// does not touch it. The strip of another Thread, and a strip with no ring, are left as they are.
fn tell_left_behind(strip: &mut ui::Ui, asks: &mut Asks, thread: &str, place: attended::Rect) {
    if !strip.is_of(thread) {
        return;
    }
    let over_it = strip.live().and_then(|live| live.marking.as_ref()).is_some_and(|ring| ring.rect == rect_of(place));
    if over_it {
        asks.unmark(strip);
    }
}

/// The window of the lease of `thread` was seen at `now` and not where it stood (`Live::poll`), whoever moved it and whether or not the platform left a mark behind: the ring and the outline of the question that
/// were drawn while the window stood anywhere else are taken off, for what they are over is not there any more. What was drawn once it stood at `now` is left, and so is what no place was known for when it was
/// drawn, which nothing says is old. The question itself stays and waits for the person, a pause stays as it is, and so does a strip of another Thread. Nothing is asked of the controller or the platform for it.
fn tell_moved(strip: &mut ui::Ui, asks: &mut Asks, thread: &str, now: attended::Rect) {
    if !strip.is_of(thread) {
        return;
    }
    // A ring that is no longer drawn (a step took it off, and the Voice screen keeps its record of the step) is not what a move is about.
    let ringed = strip.live().is_some_and(|live| live.marking.is_some());
    if ringed && asks.ring_at.is_some_and(|at| !at.is_same_place(&now)) {
        asks.unmark(strip);
    }
    if let Some((number, at)) = asks.ask_at
        && !at.is_same_place(&now)
    {
        asks.ask_at = None;
        strip.apply(ui::Event::Unringed(number));
    }
}

/// The strip's controller: what the person presses goes to window control, and what window control tells goes to the strip.
pub struct Bridge {
    me: Weak<Bridge>,
    live: Arc<Live>,
    /// The strip, as this share reaches it: `joined` is the same strip, and it can be shut to this share alone.
    face: Arc<dyn Face>,
    joined: Arc<ShareFace>,
    run: Runner,
    asks: Mutex<Asks>,
    /// Counts the person's stops: a yes that began before the latest one is taken back as soon as it has been made.
    stops: AtomicU64,
    /// What is done once a share is over, however it ended or did not begin: its owner closes what it opened for it.
    over: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    /// The press of the strip's microphone that is going on, and the Thread's own dictation that it asks (`mic.rs`).
    mic: mic::Mic,
    /// The share that was asked for last is of a whole screen: a lease of it that ends as a window that went is a screen that went, and the strip says so.
    screen: AtomicBool,
}

impl Bridge {
    /// The bridge over an open assembly, listening to its controller. It joins nothing to the app's strip until `plug` does.
    pub fn new(live: Arc<Live>, face: Arc<dyn Face>, run: Runner) -> Arc<Bridge> {
        let joined = Arc::new(ShareFace { face, left: AtomicBool::new(false) });
        let bridge = Arc::new_cyclic(|me| Bridge {
            me: me.clone(),
            live,
            face: joined.clone(),
            joined,
            run,
            asks: Mutex::new(Asks::default()),
            stops: AtomicU64::new(0),
            over: Mutex::new(None),
            mic: mic::Mic::default(),
            screen: AtomicBool::new(false),
        });
        let weak = Arc::downgrade(&bridge);
        bridge.live.controller().subscribe(move |event| {
            if let Some(bridge) = weak.upgrade() {
                // A controller point must name a frame. An unbound target
                // can only remove an outline, never put one on the desktop.
                if let attended::Event::Pointed { thread, frame: None, .. } = event {
                    let mut asks = bridge.asks.locked();
                    bridge.face.with(&mut |strip| {
                        if strip.is_of(thread) { asks.unmark(strip); }
                    });
                    return;
                }
                bridge.heard(event);
            }
        });
        let weak = Arc::downgrade(&bridge);
        bridge.live.on_mark_left_behind(move |thread, place| {
            if let Some(bridge) = weak.upgrade() {
                bridge.left_behind(thread, place);
            }
        });
        let weak = Arc::downgrade(&bridge);
        bridge.live.on_window_moved(move |thread, now| {
            if let Some(bridge) = weak.upgrade() {
                bridge.window_moved(thread, now);
            }
        });
        let weak = Arc::downgrade(&bridge);
        bridge.live.on_handed_back(move |thread| {
            if let Some(bridge) = weak.upgrade() {
                bridge.handed_back(thread);
            }
        });
        bridge
    }

    /// The strip of the app is joined to it: the screen button is offered, and what the person presses reaches the controller.
    pub fn plug(self: &Arc<Self>) {
        ui::connect(self.clone());
    }

    /// The switch is turned off: the strip is told that nothing is shown any more and is not offered the button, and window control closes.
    pub fn close(&self) {
        ui::disconnect();
        self.live.close();
    }

    /// A Go takes this share's place: from now on nothing that this share tells reaches the strip, which shows the share that follows. The end of this one, as its assembly is closed, is no
    /// word for that strip.
    pub fn leave_the_strip(&self) {
        self.joined.left.store(true, Ordering::SeqCst);
    }

    /// The Thread's own dictation is joined to the strip's microphone: a press of it asks for a talk there. Until it is, the microphone asks nothing and stays dark.
    pub fn join_talks(&self, talks: Arc<dyn Talks>) {
        self.mic.join(talks);
    }

    /// How the strip is to say that a share ended, where the controller's word is not it: the person is told why, in the words that were given.
    /// - A screen that went (it was unplugged, set up another way, or may not be recorded now), and a window whose leave was taken back, are not a window that was closed.
    /// - A yes that the platform could not be armed for is taken back by the controller on its way out, as a stop, and is not the person's own stop.
    fn ended_as(&self, event: &attended::Event) -> Option<ui::EndWhy> {
        match event {
            attended::Event::Ended { why: attended::Ended::WindowGone, .. } => {
                let lost = self.live.screen_lost();
                if lost.is_none() && !self.screen.load(Ordering::SeqCst) {
                    return None;
                }
                Some(ui::EndWhy::Lost(lost.unwrap_or_else(|| "the screen is not the one that was chosen any more".to_string())))
            }
            attended::Event::Ended { why: attended::Ended::Stopped, .. } => self.live.refused_yes().map(ui::EndWhy::Refused),
            _ => None,
        }
    }

    pub(super) fn with_steps<R>(&self, thread: &str, count: usize, run: impl FnOnce() -> R) -> R {
        let mut batch = None;
        self.face.with(&mut |strip| batch = strip.begin_steps(thread, count));
        let result = run();
        if let Some(serial) = batch {
            self.face.with(&mut |strip| strip.end_steps(serial));
        }
        result
    }

    fn heard(&self, event: &attended::Event) {
        if matches!(event, attended::Event::Held { why: attended::Pause::Manual, .. }) {
            self.stops.fetch_add(1, Ordering::SeqCst);
        }
        let ended_as = self.ended_as(event);
        // What the controller holds is read before the strip or the questions are, so that no lock of the bridge is held while the controller is asked.
        let held = held_by(self.live.controller(), event);
        let review = if let attended::Event::Approval { id, .. } = event {
            let state = self.live.controller().state(event.thread());
            state.review.filter(|_| state.asking.as_ref().is_some_and(|ask| ask.id == *id))
        } else { None };
        // So is the place of the window, for the two words that draw an outline over it: the outline is stamped with where the window stood as it was drawn, which a move is told against (`tell_moved`).
        let at = matches!(event, attended::Event::Pointed { .. } | attended::Event::Approval { .. }).then(|| self.live.window_place_of(event.thread())).flatten();
        {
            let mut asks = self.asks.locked();
            asks.window_at = at;
            self.face.with(&mut |strip| {
                // Late point notifications must never restore a revoked frame
                // or replace a newer highlight, even at the same coordinates.
                if let attended::Event::Pointed { frame: Some(frame), .. } = event
                    && (Some(frame) != held.as_ref() || strip.live().is_none_or(|l| l.paused.is_some()))
                {
                    if strip.is_of(event.thread()) && (held.is_none() || asks.ring != held) { asks.unmark(strip); }
                    return;
                }
                tell_of(strip, &mut asks, event, ended_as.clone(), held.as_deref());
                if review.is_some() { strip.set_review(review.clone()); }
            });
        }
        // Another app in front takes the screen back from the app that the person handed it to: what they said to the agent from the strip is heard no more. The person's hands do not: pressing the strip's own
        // microphone is a hand on the mouse, and the lease is held back for it as it is for any (`Takeover`), which stops what the agent does and is not the end of what the person chose to say from there.
        if let attended::Event::Held { why: attended::Pause::Focus, .. } = event {
            self.live.hand_back(event.thread());
        }
        // An end by `Replaced` is the share going on under a new yes; every other end is the end of what the person said yes to.
        if let attended::Event::Ended { why, .. } = event
            && end_of(*why).is_some()
        {
            // No talk that the strip's microphone began outlives the share it was for.
            self.mic.end(Some(event.thread()), Ending::Cancel);
            self.is_over();
        }
    }

    /// The platform's word that the window of the lease of `thread` was seen elsewhere since the point that made the mark at `place` (`Live::poll`): the ring that was drawn from that mark is taken off the
    /// strip, as it is for a point that names no place, so that it does not point at what is not there. Nothing is asked of the controller or the platform for it.
    fn left_behind(&self, thread: &str, place: attended::Rect) {
        let mut asks = self.asks.locked();
        self.face.with(&mut |strip| tell_left_behind(strip, &mut asks, thread, place));
    }

    /// The window of the lease of `thread` was seen at `now`, elsewhere than it was (`Live::poll`): what the strip drew for the place it had is taken off (`tell_moved`), so that nothing points at what is not
    /// there, whoever moved the window and whether or not the agent asked for anything.
    fn window_moved(&self, thread: &str, now: attended::Rect) {
        let mut asks = self.asks.locked();
        self.face.with(&mut |strip| tell_moved(strip, &mut asks, thread, now));
    }

    /// The screen that the person handed to the app of the window of `thread` is handed back (`Live::hand_back`): the microphone that the strip opened for it is shut and nothing that it heard is written, and the
    /// strip says no more that the screen is handed. The lease is not touched here, and nothing is gone on with: the person's next "Switch to" is a press of its own.
    fn handed_back(&self, thread: &str) {
        self.mic.end(Some(thread), Ending::Cancel);
        self.face.with(&mut |strip| {
            if strip.is_of(thread) {
                strip.apply(ui::Event::Handed(false));
            }
        });
    }

    /// Tells whoever opened the assembly for this share that it is over. It is told off the thread that noticed: that thread may be inside the controller.
    pub fn on_over(&self, hook: impl Fn() + Send + Sync + 'static) {
        *self.over.locked() = Some(Arc::new(hook));
    }

    fn is_over(&self) {
        let hook = self.over.locked().clone();
        if let Some(hook) = hook {
            self.job(move |_| hook());
        }
    }

    /// Runs `work` where the platform may be waited for.
    fn job(&self, work: impl FnOnce(&Bridge) + Send + 'static) {
        let Some(bridge) = self.me.upgrade() else { return };
        (self.run)(Box::new(move || work(&bridge)));
    }

    /// The Thread that holds the strip's share, as the strip names it.
    fn owner(&self) -> Option<String> {
        let mut owner = None;
        self.face.with(&mut |strip| owner = strip.owner().map(str::to_string));
        owner
    }

    /// The share did not begin, or is not what the person asked for: the strip is told, in the words the controller has.
    fn ended(&self, owner: &str, why: ui::EndWhy) {
        self.face.with(&mut |strip| {
            if strip.is_of(owner) {
                strip.apply(ui::Event::Ended(why.clone()));
            }
        });
    }

    /// A submitted turn can return the keyboard to the existing Act window.
    /// Use the same pending press and native checks as the strip. A new
    /// pause, grant, switch or stop invalidates the press during the switch.
    pub(super) fn return_for_turn(&self, owner: &str, window: u32, stamp: (u64, u64), paused: bool, current: impl Fn() -> bool) {
        let mut requested = false;
        self.face.with(&mut |ui| {
            if !ui.is_of(owner) || !ui.strip_up() || ui.fronting() || ui.control_stamp() != stamp { return }
            let Some(live) = ui.live() else { return };
            if live.reach != ui::Reach::Work || live.asking.is_some() || live.paused.is_some() != paused
                || !matches!(live.scope, ui::Scope::Window { id, .. } if id == window) { return }
            requested = ui.intend(if paused { ui::Intent::Resume } else { ui::Intent::Front }).is_some();
        });
        if !requested { return }
        let Some(press) = focus::Press::capture(self, paused).filter(|p| p.owner == owner) else { return };
        let valid = || current() && press.current(self);
        if paused {
            let result = self.live.front_and_resume(owner, window, valid);
            match result {
                Ok(()) if self.live.is_handed(owner) => self.face.with(&mut |ui| {
                    if ui.is_of(owner) && ui.control_stamp().0 == stamp.0 && ui.live().is_some_and(|l| l.paused.is_none()) {
                        ui.apply(ui::Event::Handed(true));
                    }
                }),
                Err(why) => press.deliver(self, ui::Event::Turned(ui::Turned::Resume(why.reason))),
                _ => {}
            }
        } else {
            self.live.switch_if(owner, false, valid, |result| {
                press.deliver(self, match result {
                    Ok(()) => ui::Event::Handed(self.live.is_handed(owner)),
                    Err(why) => ui::Event::Turned(ui::Turned::Front(why.reason)),
                });
            });
        }
    }

    /// The person's yes to a window, for a look or for work, or to a whole screen, for a look: the one lease of the desktop is made for it, a stop that came while it was being made undoes it,
    /// and a pause that came while it was being made is kept (`keep_the_pause`). A screen is looked at and never worked: a yes to work one is not taken, and what is shown goes on as it was. A
    /// screen is lent for the picture that the person was shown of it (`picture`, which the yes names) and for no press that names none: the picture is the station's, made before anything is lent.
    fn lend(&self, owner: String, scope: ui::Scope, authority: Authority, picture: Option<String>) {
        // A window is lent as it was chosen: its number and its app, so that another window that has come to have the number is not lent in its place. Its title is not kept for that: it changes
        // while a person works, and is no word of which window it is.
        let (screen, id, app) = match scope {
            ui::Scope::Window { id, app, .. } => (false, id, app),
            ui::Scope::Display { .. } if authority == Authority::Do => {
                crate::window_log::note("window control: a whole screen is looked at and never worked");
                return;
            }
            ui::Scope::Display { id, .. } => (true, id, String::new()),
        };
        self.screen.store(screen, Ordering::SeqCst);
        let began = self.stops.load(Ordering::SeqCst);
        self.job(move |bridge| {
            let shared = match (screen, picture) {
                (true, Some(picture)) => bridge.live.share_display(&owner, id, &picture, LEASE_MS),
                (true, None) => Err(attended::Refusal::new(Code::Failed, "a whole screen is lent only after you were shown it and said yes to what you were shown: choose it again")),
                (false, _) => bridge.live.share_chosen(&owner, id, &app, authority, LEASE_MS),
            };
            match shared {
                Ok(_) => {
                    if bridge.stops.load(Ordering::SeqCst) != began {
                        bridge.live.take_back();
                    } else {
                        bridge.keep_the_pause(&owner);
                    }
                }
                Err(refusal) => {
                    bridge.ended(&owner, ui::EndWhy::Refused(refusal.reason));
                    bridge.is_over();
                }
            }
        });
    }

    /// A yes was made while the strip shows a pause, and the lease that it made runs. The strip does not take a yes while it shows a pause, so the person pressed Pause while the
    /// yes was being made, and the press reached the lease that this one took the place of (or came to the platform before this one was armed): it is the new lease's too. The new
    /// lease is held back as the person's own, so that the strip, the controller and the platform say one thing, and only the person's go on lets it go. A strip that shows no
    /// pause, a lease that is held back already and a yes that a stop took back are left as they are.
    fn keep_the_pause(&self, owner: &str) {
        let mut shown = false;
        self.face.with(&mut |strip| shown = strip.is_of(owner) && strip.live().is_some_and(|live| live.paused.is_some()));
        if shown && self.live.controller().state(owner).lent.is_some_and(|lent| lent.held.is_none()) {
            self.live.hold(owner);
        } else if !shown && !self.screen.load(Ordering::SeqCst) {
            // Lent is published before the platform is armed. Start only
            // after a successful arm and the last check for a concurrent stop.
            super::station::prime_window(&self.live, owner);
        }
    }

    pub(super) fn describe_work(&self, owner: &str, action: &str, label: &str) {
        let mut asks = self.asks.locked();
        self.face.with(&mut |strip| {
            if !strip.is_of(owner) || !strip.live().is_some_and(|l| l.reach == ui::Reach::Look
                && l.paused.is_none() && !l.scope.is_display()) { return }
            if !asks.work_asked {
                asks.work_asked = true;
                strip.needs(ui::Needs { authority: true, approval: false });
            }
            strip.describe_work(action, label);
        });
    }

    fn answer(&self, number: u64, allow: bool) {
        let Some((thread, id)) = self.asks.locked().take(number) else { return };
        self.job(move |bridge| {
            let controller = bridge.live.controller();
            let said = if allow { controller.approve(&thread, &id) } else { controller.decline(&thread, &id) };
            if let Err(refusal) = said {
                crate::window_log::note(&format!("window control: the person's answer was not taken ({})", refusal.code.word()));
            }
        });
    }
}

impl ui::Controller for Bridge {
    fn request(&self, request: ui::Request) {
        // A stop ends the strip's microphone first, before the platform is waited for, so that a talk that is still being asked for is never begun.
        if matches!(request, ui::Request::Stop(_)) {
            self.mic.end(None, Ending::Cancel);
        }
        match request {
            ui::Request::Grant { owner, scope, picture, .. } => self.lend(owner, scope, Authority::View, picture),
            ui::Request::WorkAndFront { owner, scope, epoch } => {
                let began = self.stops.load(Ordering::SeqCst);
                self.job(move |bridge| {
                    let ui::Scope::Window { id, app, .. } = &scope else { return };
                    let current = |authority| {
                        if began != bridge.stops.load(Ordering::SeqCst) {
                            return false;
                        }
                        let mut valid = false;
                        bridge.face.with(&mut |strip| {
                            // Only the Reach(Work) of this exact grant may intervene. Never switch in response to a generic Reach event.
                            valid = match authority {
                                Authority::View => strip.access_matches(&owner, &scope, epoch, ui::Reach::Look),
                                Authority::Do => strip.access_matches(&owner, &scope, epoch + 1, ui::Reach::Work)
                                    && strip.intend(ui::Intent::Front) == Some(ui::Request::Front),
                            };
                        });
                        valid
                    };
                    bridge.live.work_and_front(&owner, *id, app, LEASE_MS, current, |outcome| {
                        let mut delivered = false;
                        bridge.face.with(&mut |strip| {
                            let event = match &outcome {
                                Ok(()) => ui::Event::Handed(bridge.live.is_handed(&owner)),
                                Err(why) => ui::Event::Turned(ui::Turned::Front(why.reason.clone())),
                            };
                            delivered = strip.finish_work_front(&owner, epoch, event);
                        });
                        if !delivered && outcome.is_ok() {
                            bridge.live.hand_back(&owner);
                        }
                    });
                    bridge.keep_the_pause(&owner);
                });
            }
            ui::Request::Work { scope } => {
                let Some(owner) = self.owner() else { return };
                self.lend(owner, scope, Authority::Do, None);
            }
            // The right to work taken back to a look: the same window is lent again for a look alone, so the lease that could work it is replaced, and nothing that was said yes to under it goes with it.
            ui::Request::Look { scope } => {
                let Some(owner) = self.owner() else { return };
                self.lend(owner, scope, Authority::View, None);
            }
            ui::Request::Pause => {
                let Some(owner) = self.owner() else { return };
                self.job(move |bridge| bridge.live.hold(&owner));
            }
            ui::Request::FrontAndResume { owner, scope, epoch } => {
                let began = self.stops.load(Ordering::SeqCst);
                self.job(move |bridge| {
                    let ui::Scope::Window { id, .. } = &scope else { return };
                    let current = || {
                        let mut valid = false;
                        bridge.face.with(&mut |strip| valid = strip.resuming(&owner, &scope, epoch));
                        valid && began == bridge.stops.load(Ordering::SeqCst)
                    };
                    let result = bridge.live.front_and_resume(&owner, *id, current);
                    bridge.face.with(&mut |strip| match &result {
                        Ok(()) if strip.is_of(&owner) && bridge.live.is_handed(&owner) => strip.apply(ui::Event::Handed(true)),
                        Err(why) if strip.resuming(&owner, &scope, epoch) => {
                            strip.apply(ui::Event::Turned(ui::Turned::Resume(why.reason.clone())));
                        }
                        _ => {}
                    });
                    bridge.keep_the_pause(&owner);
                });
            }
            ui::Request::Resume => {
                let Some(press) = focus::Press::capture(self, true) else { return };
                self.job(move |bridge| {
                    let owner = &press.owner;
                    bridge.live.switch_if(owner, true, || press.current(bridge), |result| {
                        if let Err(refusal) = result {
                            crate::window_log::note(&format!("window control: resume refused ({})", refusal.code.word()));
                            if refusal.code == Code::Paused {
                                press.deliver(bridge, ui::Event::Paused(ui::PauseWhy::Away));
                                bridge.live.hand_back(owner);
                            } else {
                                press.deliver(bridge, ui::Event::Turned(ui::Turned::Resume(refusal.reason)));
                            }
                        }
                    });
                });
            }
            // The person's press of "Switch to": the app of the lent window, and no other, is asked to come in front. The lease is not touched: the person's go on is a press of its own, and the platform lets it
            // through only once that app has the keyboard. A refusal is written down and the screen stays as it is: an app that did not come in front is seen not to have, and a window that is gone or a leave
            // that was taken back ends the lease at the next tick, as it does for any press.
            ui::Request::Front => {
                let Some(press) = focus::Press::capture(self, false) else { return };
                self.job(move |bridge| {
                    let owner = &press.owner;
                    bridge.live.switch_if(owner, false, || press.current(bridge), |result| {
                        let event = match result {
                            Ok(()) => ui::Event::Handed(bridge.live.is_handed(owner)),
                            Err(refusal) => {
                                crate::window_log::note(&format!("window control: switch refused ({})", refusal.code.word()));
                                ui::Event::Turned(ui::Turned::Front(refusal.reason))
                            }
                        };
                        press.deliver(bridge, event);
                    });
                });
            }
            // The screen is handed back: the strip's microphone is shut before anything is waited for, so that nothing is heard once it is asked, and the lease is held back as the person's own pause, which only their go on
            // lets go of. Nothing here brings the app to the front, goes on or asks for a thing.
            ui::Request::Back => {
                let Some(owner) = self.owner() else { return };
                self.mic.end(Some(&owner), Ending::Cancel);
                self.job(move |bridge| {
                    bridge.live.hand_back(&owner);
                    bridge.live.hold(&owner);
                });
            }
            ui::Request::Stop(_) => {
                self.stops.fetch_add(1, Ordering::SeqCst);
                self.job(|bridge| bridge.live.take_back());
            }
            ui::Request::Answer { ask, allow } => self.answer(ask, allow),
            // The strip's microphone asks the Thread's own dictation for a talk and is lit only when that says its microphone is open (`mic.rs`); a press that shuts it hands over what was said.
            ui::Request::Listen(true) => {
                let owner = self.owner();
                self.mic.listen(&self.face, owner);
            }
            ui::Request::Listen(false) => self.mic.end(None, Ending::Finish),
        }
    }

    // The screens that the platform lends to be looked at, each as the strip names a share of one, the main one first: none where it lends none.
    fn displays(&self) -> Vec<ui::Scope> {
        self.live.displays().into_iter().map(|(id, name)| ui::Scope::Display { id, name }).collect()
    }
}

#[cfg(all(test, target_os = "macos"))]
mod access_tests;
#[cfg(test)]
mod ask_numbers_tests;
#[cfg(test)]
mod front_tests;
#[cfg(test)]
mod marks_tests;
#[cfg(test)]
mod mic_tests;
#[cfg(test)]
mod pause_tests;
#[cfg(all(test, target_os = "macos"))]
mod screen_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod voice_tests;
#[cfg(test)]
mod window_tests;

#[cfg(test)]
#[test]
fn a_new_frame_or_permission_change_clears_the_highlight_without_another_point() {
    use crate::screen::attended_host::tests::THREAD;
    let mut strip = ui::Ui::new();
    let recipient = ui::Recipient { agent: "Claude".into(), computer: None };
    strip.choose(THREAD, recipient, super::station::tests::window(), ui::Asked::Person).unwrap();
    strip.intend(ui::Intent::Share).unwrap();
    strip.apply(ui::Event::Granted { frame: None });
    let mut asks = Asks::default();
    let target = attended::Target { role: "AXButton".into(), name: "Settings".into(), secure: false,
        rect: Some(attended::Rect { x: 2., y: 3., w: 40., h: 20. }) };
    let point = attended::Event::Pointed { thread: THREAD.into(), frame: Some("initial".into()), target };
    let look = attended::Event::Looked { thread: THREAD.into() };
    tell_of(&mut strip, &mut asks, &point, None, Some("initial"));
    tell_of(&mut strip, &mut asks, &look, None, Some("initial"));
    assert!(strip.live().unwrap().marking.is_some());
    tell_of(&mut strip, &mut asks, &look, None, Some("replacement"));
    assert!(strip.live().unwrap().marking.is_none());
    tell_of(&mut strip, &mut asks, &point, None, Some("initial"));
    tell(&mut strip, &mut asks, &attended::Event::Held { thread: THREAD.into(), why: attended::Pause::Person });
    assert!(strip.live().unwrap().marking.is_none() && asks.ring.is_none());
}
