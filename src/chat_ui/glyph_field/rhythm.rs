//! The field's rhythm: when it moves, when it stands still, and when the window is asked for a frame.
//!
//! The picture of a moment is the engine's (`engine::Field`); this file decides WHICH moment is shown and what asks for the next frame. The field moves
//! only while the window is the one in front, this pane has the keyboard and motion is allowed (`widgets::moves`), and it rests after `REST_AFTER` seconds
//! in which nothing was typed, moved over the pane or scrolled in it. A frame is asked for by ONE task that sleeps until the field's next tick and is set
//! again by the frame it asked for: while the field rests, or is not drawn, no task is asleep and nothing asks for anything, so a window that nobody
//! touches draws nothing at all.
//!
//! Two rules go with that: the light is not switched on and off, it comes up over `RISE` seconds when the field is born and when a person comes back
//! to a rest, and goes down over `FALL` seconds before the rest, so the field is the neutral layer alone, frozen at the tick it stopped at, when it asks
//! for nothing (and an input that comes while the light goes down takes it up again from where it was, never from nothing and never in a jump); and
//! the field's own clock stops while it rests, so that a person who comes back finds the field where it was left and not a minute on. When the Thread
//! is no longer empty the field is not cut: the last picture is dissolved over `DISSOLVE` seconds (a short timer of its own, the one place that asks for
//! frames faster than the field's ticks).
//!
//! The rings of the clicks (`wake`, the owner's video) are told to the engine at a finer step than the picture's tick: while any is alive the one task
//! sleeps until the next of thirty a second (`FINE_A_SECOND`) and not of the twelve of the picture, which still changes only at its ticks. A click is read
//! in the layer's own listeners (a press that nothing took, and its release a few points from it), which store where it was and when and ask for one frame
//! at once, so that the ring begins as the hand lifts; the pointer's going about is only an input (it keeps the field awake and wakes it from its rest) and
//! makes no ring and asks for no frame (a frame is the Thread's whole render, and a hand reports itself ninety times a second), but for the one that wakes a
//! field that rests and, where the background of the Thread is one that follows the pointer (`backdrops`: the dot grid), for one a thirtieth of a second after the
//! last that the pointer asked for (`FOLLOW_A_SECOND`) and for the one in which the pointer leaves the pane (`Heard::follow`).
//!
//! The clock is the executor's (`BackgroundExecutor::now`), the same clock that the task's timer sleeps by, so a frame that a task asked for never reads a
//! time before the one the task was set for. In a scripted run that steps motion by hand (`CURSIO_MOTION=step`) it is the motion clock that `tick` steps
//! (`widgets::now`) and no task is made: each `tick` draws a frame.
//!
//! The pointer and the wheel are heard by listeners that the layer puts up in each frame. The keys are NOT: a key listener sits on the dispatch node of the
//! element that puts it up, and only the nodes between the root and the focused field are asked, so the listener of a canvas that is a sibling of the field
//! would never hear a key. The keys come through the app's keystroke observer instead, which is told of every key of the window, one that runs an action (an
//! arrow, Backspace, Enter, a command key) as well as one that is typed, and the field keeps it only while it is on the screen.

use super::engine::{self, Moment, TICKS_A_SECOND, Wake};
use super::paint::Cache;
use super::wake::Track;
use crate::chat_ui::ChatView;
use crate::scale;
use crate::widgets;
use gpui_kit::{App, Bounds, Context, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, ScrollEvent, Subscription, Task, WeakEntity, Window};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

#[cfg(test)]
std::thread_local! {
    /// How many frames the field has asked the window for on this thread: the tests that say that the field asks for nothing read it, since a window
    /// has other reasons for frames (the working line's) that they must not be blamed for.
    pub static ASKED: Cell<u32> = const { Cell::new(0) };
    /// How many of those the pointer asked for, for a background that follows it (`Heard::follow`): the tests of the dot grid read it.
    pub static FOLLOWED: Cell<u32> = const { Cell::new(0) };
}

/// Asks the window for a frame, as the field's: the one place that the field does it from.
fn ask(cx: &mut Context<ChatView>) {
    #[cfg(test)]
    ASKED.with(|asked| asked.set(asked.get() + 1));
    cx.notify();
}

/// What time it is for the field: the executor's clock, or, in a run that steps motion by hand, the motion clock that `tick` steps. A picture that is worked out by time since its last frame (a
/// plugin's scene on its spring, `chat_ui::scene_paint`) reads the same clock, so that it keeps the field's time wherever the field is told.
pub(in crate::chat_ui) fn clock(cx: &App) -> Instant {
    if widgets::step_mode() { widgets::now() } else { cx.background_executor().now() }
}

/// Whether the keyboard is in this pane: in the Thread's own focus or in one of its tab stops.
pub fn keyboard_is_here(view: &ChatView, window: &Window, cx: &App) -> bool {
    view.focus.contains_focused(window, cx) || view.stops.borrow().values().any(|stop| stop.is_focused(window))
}

/// How long the field goes on after the last input, in seconds: twenty. Then it is drawn once at rest and the window is asked for
/// nothing more until the next input.
pub const REST_AFTER: f32 = 20.0;

/// How long the light takes to come up from where it was, and how long it takes to go down before the rest, in seconds.
pub const RISE: f32 = 1.5;
pub const FALL: f32 = 3.0;

/// How long the field takes to go when the Thread is no longer empty, and to come when it is born, in seconds.
pub const DISSOLVE: f32 = 0.4;
pub const ARRIVE: f32 = 0.4;

/// How often a frame is asked for while the field goes, in seconds: about 30 a second, for 400 ms.
const DISSOLVE_STEP: f32 = 0.033;

/// How much of a tick a moment may be short of it and still be that tick's: a timer wakes a hair early, and a frame that is for a tick must not be drawn
/// as the one before it.
const TICK_SLACK: f64 = 0.02;

/// How near the rest a quiet may be and still be it, in seconds: the frame that the end of the quiet asked for reads the time a hair short of it.
const REST_SLACK: f32 = 0.01;

/// The tick that `seconds` of the field's clock fall in, with the slack of a timer.
fn tick_at(seconds: f32) -> u32 {
    ((f64::from(seconds) * f64::from(TICKS_A_SECOND) + TICK_SLACK).floor()).max(0.0) as u32
}

/// How many times a second the clicks' rings are drawn while any is alive: an edge that travels five hundred points a second moves seventeen between two
/// frames of thirty a second, a step that the eye does not see, and forty between two of the picture's twelve, which it does.
pub const FINE_A_SECOND: u32 = 30;

/// How many frames a second the pointer may ask for while a background follows it (`Heard::follow`): a hand reports itself ninety times a second and a frame is the
/// Thread's whole render, so a thirtieth of a second is what the eye needs of a dot that comes up as the pointer goes near.
pub const FOLLOW_A_SECOND: u32 = 30;

/// How far a press may go before the release is the end of a drag and not a click, in points: a hand that selects text, or only slides, throws no ring.
pub const CLICK_SLOP: f32 = 6.0;

/// The time of the fine step that `seconds` of the field's clock fall in, with the slack of a timer: what the clicks' rings are told at.
pub fn fine_at(seconds: f32) -> f32 {
    ((f64::from(seconds) * f64::from(FINE_A_SECOND) + TICK_SLACK).floor().max(0.0) / f64::from(FINE_A_SECOND)) as f32
}

/// When the fine step after the one that `seconds` fall in begins.
fn fine_end(seconds: f32) -> f32 {
    (((f64::from(seconds) * f64::from(FINE_A_SECOND) + TICK_SLACK).floor().max(0.0) + 1.0) / f64::from(FINE_A_SECOND)) as f32
}

/// How the person has been with the field, as the light is told it: all in seconds, as of the frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mood {
    /// Since the last input.
    pub quiet: f32,
    /// Since the light last began to come up.
    pub rising: f32,
    /// How much of the light there was when it began to come up (0 to 1).
    pub from: f32,
}

impl Mood {
    /// A field that has just come: awake, with no light yet.
    pub const BORN: Mood = Mood { quiet: 0.0, rising: 0.0, from: 0.0 };
}

/// How much of the light there is for this mood, 0 to 1: it comes up in a straight line from where it was over `RISE` seconds (a straight line, because a
/// start that has no slope would never rise for a pointer that moves all the time and starts it over at each input), and goes down along a smooth
/// curve over the last `FALL` seconds before the rest.
pub fn level(mood: Mood) -> f32 {
    let up = mood.from + (1.0 - mood.from) * (mood.rising / RISE).clamp(0.0, 1.0);
    let down = engine::smooth((REST_AFTER - mood.quiet) / FALL);
    up.min(down)
}

/// What the field does in one frame, and what asks for the next one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    /// What is drawn.
    pub moment: Moment,
    pub next: Next,
}

/// What asks for the frame after this one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Next {
    /// A frame at this time of the field's clock, in seconds.
    At(f32),
    /// Nothing, until the person types, moves the pointer over the pane or scrolls in it: the quiet of `REST_AFTER` has come.
    OnInput,
    /// Nothing: it may not move now (motion is off, the window is not in front, or the pane has not the keyboard). What lets it move again is a frame of
    /// the window's own, which asks again.
    Nothing,
}

/// The beat at `time` of the field's clock for a person who is as `mood` says, when the field may move (`moving`). The picture is the tick's: the light
/// is worked out for the beginning of the tick, so that two frames in one tick draw the same. `fine` is whether a ring of a click's is alive: its next
/// frame is the next fine step and not only the next tick.
pub fn beat(moving: bool, time: f32, mood: Mood, fine: bool) -> Beat {
    if !moving {
        return Beat { moment: Moment::STILL, next: Next::Nothing };
    }
    if mood.quiet >= REST_AFTER - REST_SLACK {
        // The rest is the picture of the tick in which the quiet reached its end, with no light: the one that the fall ended in.
        let began = time - (mood.quiet - REST_AFTER).max(0.0);
        return Beat { moment: Moment { tick: tick_at(began), lit: 0.0 }, next: Next::OnInput };
    }
    let tick = tick_at(time);
    // How far into the tick the time is; a hair under nothing where the slack of a timer has taken a frame into a tick that has not quite begun.
    let into = time - engine::seconds_of(tick);
    let then = Mood { quiet: (mood.quiet - into).max(0.0), rising: (mood.rising - into).max(0.0), from: mood.from };
    // The light is given in thirty-seconds, so that two moments are equal when they draw the same.
    let lit = (level(then) * 32.0).round() / 32.0;
    // The rest is a change too: the frame at its time is the one that draws it.
    let mut at = engine::seconds_of(tick + 1).min(time + (REST_AFTER - mood.quiet));
    if fine {
        at = at.min(fine_end(time));
    }
    Beat { moment: Moment { tick, lit }, next: Next::At(at) }
}

/// How much of the field is shown by the arrival and the departure: 0 to 1.
pub fn arrival(since: f32) -> f32 {
    engine::smooth(since / ARRIVE)
}

/// What the pane remembers of the person, in instants of the executor's clock.
#[derive(Clone, Copy, Debug)]
struct Memory {
    /// When the last input was.
    last: Instant,
    /// When the light last began to come up, and how much of it there was then.
    since: Instant,
    from: f32,
    /// When the field was born: the time 0 of its clock, less what it has slept.
    born: Instant,
}

/// What the pane heard, shared with the listeners that the layer puts up in each frame (they live one frame and the pane's life is longer).
pub struct Heard {
    /// None until the field has come on the screen (it comes awake, so its first input is its birth).
    memory: Cell<Option<Memory>>,
    /// How long the field has slept, in seconds: its clock does not count it.
    slept: Cell<f32>,
    /// Whether the field rests for the quiet and an input must ask for a frame to wake it.
    wake_on_input: Cell<bool>,
    /// Whether the last frame drew the field: a wake that finds it hidden asks for nothing.
    drawn: Cell<bool>,
    /// The rings that the clicks on the pane have sent, which its listeners store and the frame reads.
    track: RefCell<Track>,
    /// Where the press that nothing took was, in points from the pane's corner, until it is let go: the click is made when the hand lifts.
    down: Cell<Option<(f32, f32)>>,
    /// Whether the last frame let the field move (the window in front, the pane with the keyboard, motion wanted): a click where it may not makes no ring.
    moving: Cell<bool>,
    /// The pane's size in points, as the last frame that painted the layer had it: what the frame of the field says of whether a ring has left the pane.
    pane: Cell<(f32, f32)>,
    /// Whether the last frame drew a background that follows the pointer (the dot grid) in a pane that may move: only then does the pointer's going about ask for frames.
    follows: Cell<bool>,
    /// Where the pointer is over the pane, in points from its corner, as the last move heard says; none where it is out of the pane or the background does not follow it.
    pointer: Cell<Option<(f32, f32)>>,
    /// When the pointer last asked for a frame, which is what keeps it to `FOLLOW_A_SECOND` a second.
    pointed: Cell<Option<Instant>>,
    /// The moment that the last frame of a pane that could move drew: a pane that cannot move (the window behind another, the keyboard elsewhere) draws it again, so that a
    /// picture that drifts (`backdrops`: Aurora) does not jump back to its first moment.
    kept: Cell<Option<Moment>>,
    /// The frame that a picture which is still on its way (a plugin's scene whose spring has not come to rest) has asked for, with when it is due: one at a time, dropped when it has been.
    settling: RefCell<Option<(Instant, Task<()>)>>,
    /// How many inputs were heard, for the tests that say which of them were.
    #[cfg(test)]
    count: Cell<u32>,
}

impl Default for Heard {
    fn default() -> Self {
        Heard {
            memory: Cell::new(None),
            slept: Cell::new(0.0),
            wake_on_input: Cell::new(false),
            drawn: Cell::new(false),
            track: RefCell::new(Track::default()),
            down: Cell::new(None),
            moving: Cell::new(false),
            pane: Cell::new((0.0, 0.0)),
            follows: Cell::new(false),
            pointer: Cell::new(None),
            pointed: Cell::new(None),
            kept: Cell::new(None),
            settling: RefCell::new(None),
            #[cfg(test)]
            count: Cell::new(0),
        }
    }
}

fn since(from: Instant, to: Instant) -> f32 {
    to.saturating_duration_since(from).as_secs_f32()
}

impl Heard {
    /// Told by the layer's painter whether this frame drew the field.
    pub fn set_drawn(&self, yes: bool) {
        self.drawn.set(yes);
    }

    /// Told by the layer's painter of a background whether this frame drew one that follows the pointer, in a pane that may move. Where it did not, no pointer is kept.
    pub fn set_follows(&self, yes: bool) {
        self.follows.set(yes);
        if !yes {
            self.pointer.set(None);
        }
    }

    /// Where the pointer is over the pane, in points from its corner: none where it is out of it, or the background does not follow it.
    pub fn pointer(&self) -> Option<(f32, f32)> {
        self.pointer.get()
    }

    /// Keeps the moment that a pane that could move has drawn.
    pub fn keep(&self, moment: Moment) {
        self.kept.set(Some(moment));
    }

    /// The moment that the last frame of a pane that could move drew, since the picture began.
    pub fn kept(&self) -> Option<Moment> {
        self.kept.get()
    }

    /// Asks for the next frame of a picture that is still on its way, a thirtieth of a second from now (`FOLLOW_A_SECOND`, the pace of the pointer), and for one only: a frame that was asked for
    /// and is not yet due is the one that comes. The picture's own frame says again, if it is still not at rest. A run that steps motion by hand draws a frame at each step, and a timer of the
    /// wall clock would be nobody's time there.
    pub fn settle(self: &Rc<Self>, view: &WeakEntity<ChatView>, cx: &mut App) {
        self.settle_in(view, cx, Duration::from_secs_f32(1.0 / FOLLOW_A_SECOND as f32));
    }

    /// The same, `wait` from now: a plugin's scene that moves by itself asks for its next frame when some layer's pose is due to show a step (`scene_paint`), which is a thirtieth of a second away at the
    /// soonest and some seconds at the latest. One frame is asked for at a time, and the soonest asked for is the one that comes: a frame that is asked for later than the one that waits is not, and one
    /// that is asked for sooner takes its place.
    pub fn settle_in(self: &Rc<Self>, view: &WeakEntity<ChatView>, cx: &mut App, wait: Duration) {
        if widgets::step_mode() {
            return;
        }
        let now = clock(cx);
        if self.settling.borrow().as_ref().is_some_and(|(due, _)| *due > now && *due <= now + wait) {
            return;
        }
        let view = view.clone();
        let task = cx.spawn(async move |cx| {
            cx.background_executor().timer(wait).await;
            let _ = view.update(cx, |_, cx| ask(cx));
        });
        *self.settling.borrow_mut() = Some((now + wait, task));
    }

    /// The pointer went to `at` (points from the pane's corner; none: it is out of the pane) at `now`. True when the frame that shows it must be asked for: the background follows
    /// the pointer, the pane may move, and a thirtieth of a second has gone since the last frame that the pointer asked for, or the pointer has just gone out of the pane (the frame
    /// that puts the dots back is not kept waiting). Where a frame is not asked for, the place is kept all the same, and the next frame (a tick's, or an input's) draws it.
    fn follow(&self, at: Option<(f32, f32)>, now: Instant) -> bool {
        if !self.follows.get() || !self.moving.get() || !self.drawn.get() {
            return false;
        }
        let ask = match (self.pointer.replace(at), at) {
            (None, None) => false,
            (Some(_), None) => true,
            (_, Some(_)) => self.pointed.get().is_none_or(|last| since(last, now) >= 1.0 / FOLLOW_A_SECOND as f32),
        };
        if ask {
            self.pointed.set(Some(now));
            #[cfg(test)]
            FOLLOWED.with(|followed| followed.set(followed.get() + 1));
        }
        ask
    }

    /// The field's own time at `now`: seconds since it was born, less what it has slept. None before it has come on the screen.
    fn time(&self, now: Instant) -> Option<f32> {
        self.memory.get().map(|memory| since(memory.born, now) - self.slept.get())
    }

    /// A click at `x`, `y` points from the pane's corner at `now`: a ring, which the next frame of the field takes. False where the field may not move
    /// (the window is behind another, or the pane has not the keyboard), where the last frame drew none (a pane too narrow for it) and where it has not come
    /// on the screen: such a click is no ring and asks for nothing.
    fn click(&self, x: f32, y: f32, now: Instant) -> bool {
        if !self.moving.get() || !self.drawn.get() {
            return false;
        }
        let Some(time) = self.time(now) else { return false };
        self.track.borrow_mut().clicked(x, y, time);
        true
    }

    /// The pane's size in points, told by the layer's painter in each frame.
    fn set_pane(&self, size: (f32, f32)) {
        self.pane.set(size);
    }

    /// How the person has been at `now`.
    fn mood(&self, now: Instant) -> Option<Mood> {
        self.memory.get().map(|memory| Mood { quiet: since(memory.last, now), rising: since(memory.since, now), from: memory.from })
    }

    /// One input came, `now` by the executor's clock: the field has another `REST_AFTER` seconds. True when it was resting, and so the pane must be asked
    /// for a frame. The light that there is now is where its next rise begins, so that nothing jumps.
    fn input(&self, now: Instant) -> bool {
        #[cfg(test)]
        self.count.set(self.count.get() + 1);
        let (Some(mut memory), Some(mood)) = (self.memory.get(), self.mood(now)) else { return false };
        let resting = self.wake_on_input.replace(false);
        if resting {
            // The rest began `REST_AFTER` after the input before this one, and the clock of the field stopped there.
            self.slept.set(self.slept.get() + (mood.quiet - REST_AFTER).max(0.0));
        }
        let there = level(mood);
        if there < 1.0 {
            memory.since = now;
            memory.from = there;
        }
        memory.last = now;
        self.memory.set(Some(memory));
        resting
    }
}

/// What the pane's frame has to draw of the field: the moment, and how much of it shows (the arrival and the departure).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub moment: Moment,
    pub fade: f32,
    /// What the clicks have sent out, at the fine step of this frame.
    pub wake: Wake,
}

/// The field going, after the Thread is no longer empty.
#[derive(Clone, Copy, Debug)]
struct Leaving {
    since: Instant,
    shown: Shown,
}

/// The pointer and the wheel over the pane count as input. Each is heard before anything below it can stop it, and neither asks for a frame unless the
/// field is at rest. (The keys are `Glyphs::frame`'s.) The pointer's going about makes no ring: what answers a hand is the click, which is the press that
/// nothing took and its release a few points from it (below).
pub fn listen(window: &mut Window, pane: Bounds<Pixels>, heard: &Rc<Heard>, view: &WeakEntity<ChatView>) {
    heard.set_pane((scale::design(f32::from(pane.size.width)), scale::design(f32::from(pane.size.height))));
    let (moved, moved_view) = (heard.clone(), view.clone());
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if !phase.capture() {
            return;
        }
        let inside = pane.contains(&event.position);
        let now = clock(cx);
        // A pointer over the pane is an input; where the background follows it the place is kept too, and a frame is asked for at the pointer's pace (`Heard::follow`).
        let woke = inside && moved.input(now);
        let at = inside.then(|| (scale::design(f32::from(event.position.x - pane.origin.x)), scale::design(f32::from(event.position.y - pane.origin.y))));
        let followed = moved.follow(at, now);
        if woke || followed {
            let _ = moved_view.update(cx, |_, cx| ask(cx));
        }
    });
    // A click is a press that nothing took and the release of it near the place of the press (`CLICK_SLOP`: a drag that selects text, or a hand that
    // slides, is no click). The layer is under everything, so its listener of the bubble phase is the last that a press reaches: a control that took the
    // press (a button or a chip, which keep the keyboard where it is, `controls`) has said so by preventing the default, and one that stopped it (the
    // field, a button of the library) is not asked, so the place is not kept and the release makes no ring. The capture phase of each press forgets the
    // one before, so that a press that was never let go (the pointer left the window) cannot turn a later release into a click.
    let (pressed, pressed_view) = (heard.clone(), view.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase.capture() {
            pressed.down.set(None);
            return;
        }
        if event.button != MouseButton::Left || window.default_prevented() || !pane.contains(&event.position) {
            return;
        }
        let resting = pressed.input(clock(cx));
        pressed.down.set(Some((scale::design(f32::from(event.position.x - pane.origin.x)), scale::design(f32::from(event.position.y - pane.origin.y)))));
        if resting {
            let _ = pressed_view.update(cx, |_, cx| ask(cx));
        }
    });
    let (released, released_view) = (heard.clone(), view.clone());
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if !phase.capture() || event.button != MouseButton::Left {
            return;
        }
        let Some((x, y)) = released.down.take() else { return };
        let (up_x, up_y) = (scale::design(f32::from(event.position.x - pane.origin.x)), scale::design(f32::from(event.position.y - pane.origin.y)));
        if !pane.contains(&event.position) || (up_x - x).hypot(up_y - y) > CLICK_SLOP {
            return;
        }
        let now = clock(cx);
        released.input(now);
        // One frame at once, so that the ring begins as the hand lifts and not at the next tick; the frame's own task goes on from there.
        if released.click(x, y, now) {
            let _ = released_view.update(cx, |_, cx| ask(cx));
        }
    });
    let (scrolled, scrolled_view) = (heard.clone(), view.clone());
    window.on_mouse_event(move |event: &ScrollEvent, phase, _, cx| {
        if phase.capture() && pane.contains(&event.position) && scrolled.input(clock(cx)) {
            let _ = scrolled_view.update(cx, |_, cx| ask(cx));
        }
    });
}

/// The field's life in one Thread: what it has heard, when it came on the screen, and the task that is asleep until its next tick.
#[derive(Default)]
pub struct Glyphs {
    heard: Rc<Heard>,
    /// The time of its clock that the task is asleep until, and the task: dropping it is how it is called off.
    asleep: Option<(f32, Task<()>)>,
    /// The ear for the window's keys, kept while the field is on the screen.
    keys: Option<Subscription>,
    /// What was shown last, which is what the departure dissolves.
    shown: Option<Shown>,
    leaving: Option<Leaving>,
    /// What the layer keeps from one frame to the next: the shaped letters and the statics of the cells.
    cache: Rc<RefCell<Cache>>,
    /// What the painter of a plugin's scene keeps from one frame to the next: its spring, when its pictures were ready and how much of them the words bear (`chat_ui::scene_paint`).
    scene: Rc<RefCell<crate::chat_ui::scene_paint::State>>,
}

impl Glyphs {
    /// What the listeners of the layer share with this.
    pub fn heard(&self) -> Rc<Heard> {
        self.heard.clone()
    }

    /// What the painter of a plugin's scene keeps between its frames.
    pub fn scene(&self) -> Rc<RefCell<crate::chat_ui::scene_paint::State>> {
        self.scene.clone()
    }

    /// What the layer keeps between its frames.
    pub fn cache(&self) -> Rc<RefCell<Cache>> {
        self.cache.clone()
    }

    /// What to draw in this frame, and (as a side effect) the one task that will ask for the next. `on` is whether the room wants the field at all;
    /// `soft` whether a field that was on is dissolved when it is not (and not simply gone: the setting was turned off, or motion was); `key_pane` whether
    /// the window is in front and this pane has the keyboard.
    pub fn frame(&mut self, on: bool, soft: bool, key_pane: bool, cx: &mut Context<ChatView>) -> Option<Shown> {
        if !on {
            return self.frame_off(soft, cx);
        }
        self.leaving = None;
        if self.keys.is_none() {
            let heard = self.heard.clone();
            self.keys = Some(cx.observe_keystrokes(move |this, _, window, cx| {
                if keyboard_is_here(this, window, cx) && heard.input(clock(cx)) {
                    ask(cx);
                }
            }));
        }
        let now = clock(cx);
        let memory = match self.heard.memory.get() {
            Some(memory) => memory,
            None => {
                // A field that comes onto the screen is awake: the time it came is the first input, and it has no light yet.
                let memory = Memory { last: now, since: now, from: 0.0, born: now };
                self.heard.memory.set(Some(memory));
                self.heard.slept.set(0.0);
                memory
            }
        };
        let time = since(memory.born, now) - self.heard.slept.get();
        let mood = self.heard.mood(now).unwrap_or(Mood::BORN);
        let moving = widgets::moves() && key_pane;
        self.heard.moving.set(moving);
        // What the clicks have sent out, as of this frame's fine step and in the pane's size: nothing at the rest (it is the neutral layer alone, whatever
        // was clicked) and nothing where the field may not move.
        let wake = if moving && mood.quiet < REST_AFTER - REST_SLACK { self.heard.track.borrow_mut().wake(fine_at(time), self.heard.pane.get()) } else { Wake::NONE };
        let beat = beat(moving, time, mood, !wake.rings().is_empty());
        self.heard.wake_on_input.set(beat.next == Next::OnInput);
        match beat.next {
            Next::At(at) => {
                if self.asleep.as_ref().map(|(due, _)| *due) != Some(at) {
                    self.sleep_until(at, time, cx);
                }
            }
            Next::OnInput | Next::Nothing => self.asleep = None,
        }
        let shown = Shown { moment: beat.moment, fade: arrival(since(memory.born, now)), wake };
        self.shown = Some(shown);
        Some(shown)
    }

    /// The frame of a room that has no field now: nothing, unless a field was on and is let go softly, which is dissolved over `DISSOLVE` seconds.
    fn frame_off(&mut self, soft: bool, cx: &mut Context<ChatView>) -> Option<Shown> {
        // Every Thread asks this in every frame: one that has no field, and none going, reads no clock.
        if self.shown.is_none() && self.leaving.is_none() {
            return None;
        }
        let now = clock(cx);
        if let Some(shown) = self.shown.take() {
            self.keys = None;
            self.heard.memory.set(None);
            self.heard.track.borrow_mut().reset();
            self.heard.down.set(None);
            self.heard.moving.set(false);
            self.heard.wake_on_input.set(false);
            self.heard.follows.set(false);
            self.heard.pointer.set(None);
            self.heard.pointed.set(None);
            self.heard.kept.set(None);
            self.asleep = None;
            if soft && shown.fade > 0.0 {
                self.leaving = Some(Leaving { since: now, shown });
            }
        }
        let leaving = self.leaving?;
        let gone = since(leaving.since, now) / DISSOLVE;
        if gone >= 1.0 {
            self.leaving = None;
            self.asleep = None;
            self.heard.drawn.set(false);
            return None;
        }
        // The next step of the dissolve; a scripted run steps the clock by hand and a timer would be nobody's time there.
        if self.asleep.is_none() && !widgets::step_mode() {
            let task = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_secs_f32(DISSOLVE_STEP)).await;
                let _ = this.update(cx, |this, cx| this.glyphs.woke(cx));
            });
            self.asleep = Some((-1.0, task));
        }
        Some(Shown { moment: leaving.shown.moment, fade: leaving.shown.fade * (1.0 - engine::smooth(gone)), wake: leaving.shown.wake })
    }

    /// Sets the one task: it sleeps `at - time`, and then asks for a frame, if the field is on the screen to be moved.
    fn sleep_until(&mut self, at: f32, time: f32, cx: &mut Context<ChatView>) {
        // A run that steps motion by hand draws a frame at each step, and a timer of the wall clock would be nobody's time there.
        if widgets::step_mode() {
            return;
        }
        let wait = Duration::from_secs_f32((at - time).max(0.0));
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| this.glyphs.woke(cx));
        });
        self.asleep = Some((at, task));
    }

    /// The task's time has come. It is spent, and the frame it asks for sets the next one; a field that was not drawn (the pane is too small) asks for
    /// nothing, and the first frame of the window after that sets the task again.
    fn woke(&mut self, cx: &mut Context<ChatView>) {
        self.asleep = None;
        if self.heard.drawn.get() {
            ask(cx);
        }
    }

    /// Whether a task is asleep: the proof that a field that must not move has made no timer.
    #[cfg(test)]
    pub(in crate::chat_ui) fn is_asleep(&self) -> bool {
        self.asleep.is_some()
    }

    /// How many inputs the pane has told it of.
    #[cfg(test)]
    pub(in crate::chat_ui) fn inputs(&self) -> u32 {
        self.heard.count.get()
    }

    /// Whether the field is on the screen or going from it.
    #[cfg(test)]
    pub(in crate::chat_ui) fn is_on(&self) -> bool {
        self.shown.is_some() || self.leaving.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STILL: Beat = Beat { moment: Moment::STILL, next: Next::Nothing };

    #[test]
    fn a_field_that_may_not_move_is_the_neutral_layer_and_asks_for_nothing() {
        for seconds in [0.0, 3.0, 19.0, 21.0, 500.0] {
            let mood = Mood { quiet: seconds, rising: seconds, from: 0.0 };
            assert_eq!(beat(false, seconds, mood, false), STILL, "at {seconds} s");
        }
    }

    #[test]
    fn the_light_comes_up_from_nothing_over_the_rise_and_stays_until_the_fall() {
        let at = |seconds: f32| level(Mood { quiet: seconds, rising: seconds, from: 0.0 });
        assert_eq!(at(0.0), 0.0, "a field that is born has no light yet");
        assert!((at(RISE / 2.0) - 0.5).abs() < 1e-5);
        assert_eq!(at(RISE), 1.0);
        assert_eq!(at(10.0), 1.0);
        assert_eq!(at(REST_AFTER - FALL), 1.0, "the fall begins FALL seconds before the rest");
        assert!(at(REST_AFTER - FALL / 2.0) < 1.0 && at(REST_AFTER - FALL / 2.0) > 0.0);
        assert_eq!(at(REST_AFTER), 0.0, "and ends at it");
        assert_eq!(at(REST_AFTER + 40.0), 0.0);
        let falling: Vec<f32> = (0..=30).map(|step| at(REST_AFTER - FALL + FALL * step as f32 / 30.0)).collect();
        assert!(falling.windows(2).all(|pair| pair[1] <= pair[0] + 1e-6), "the light only goes down while it falls");
    }

    #[test]
    fn the_rest_is_the_picture_of_the_tick_it_began_in_with_no_light_and_asks_for_nothing() {
        // A field that was born at 0 and heard nothing since: its quiet is its time.
        let rest = |time: f32| beat(true, time, Mood { quiet: time, rising: time, from: 0.0 }, false);
        let first = rest(20.0);
        assert_eq!(first, Beat { moment: Moment { tick: 240, lit: 0.0 }, next: Next::OnInput });
        // The quiet goes on and the clock with it, but the picture is the tick that the rest began at, so a window that is drawn for another reason shows the same.
        assert_eq!(rest(35.0), first);
        assert_eq!(rest(500.0), first);
        // The last awake frames before it have the light down to nothing, so the rest is no change of picture but the tick's.
        for time in [19.5, 19.9, 19.92] {
            let awake = rest(time);
            assert!(matches!(awake.next, Next::At(_)), "at {time} s");
            assert!(awake.moment.lit <= 0.1 && awake.moment.tick < 240, "{:?} at {time} s", awake.moment);
        }
        assert_eq!(rest(19.999), first, "a quiet that is a hair short of its end is its end: the timer woke early");
    }

    #[test]
    fn an_awake_field_asks_for_its_next_tick_and_never_past_its_rest() {
        let mood = |quiet: f32| Mood { quiet, rising: quiet, from: 0.0 };
        let beat_at = beat(true, 3.05, mood(3.05), false);
        assert_eq!(beat_at.moment.tick, 36);
        assert_eq!(beat_at.next, Next::At(37.0 / 12.0));
        // From anywhere in a tick the next change is the same time: a frame that sets the task never sets it again.
        for into in [0.0, 0.01, 0.04, 0.08] {
            let time = 36.0 / 12.0 + into;
            let moved = beat(true, time, mood(time), false);
            assert_eq!(moved.moment.tick, 36, "at {into} into the tick");
            assert_eq!(moved.next, Next::At(37.0 / 12.0));
        }
        let near = beat(true, 19.98, mood(19.98), false);
        assert!(matches!(near.next, Next::At(at) if (at - 20.0).abs() < 1e-3), "the rest is a change: the frame at its time draws it, {:?}", near.next);
    }

    #[test]
    fn two_frames_in_one_tick_draw_the_same_light() {
        let mood = |time: f32| Mood { quiet: time, rising: time, from: 0.0 };
        for tick in [0u32, 5, 12, 40, 200] {
            let start = engine::seconds_of(tick);
            let first = beat(true, start, mood(start), false).moment;
            for into in [0.01, 0.03, 0.06, 0.08] {
                let later = beat(true, start + into, mood(start + into), false).moment;
                assert_eq!(later, first, "tick {tick} at {into} into it");
            }
        }
    }

    #[test]
    fn the_field_never_changes_more_than_twelve_times_a_second() {
        // Walk a minute of a field that is touched now and then, a millisecond at a time, as `Heard::input` and `Glyphs::frame` keep it, and count the
        // moments that differ from the one before, second by second.
        let (mut quiet, mut rising, mut from, mut slept) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let mut last: Option<Moment> = None;
        let mut changes = vec![0u32; 61];
        let mut moments = Vec::with_capacity(60_000);
        let mut ticks = std::collections::BTreeSet::new();
        for ms in 0..60_000u32 {
            let time = ms as f32 / 1000.0;
            // An input at 25 s (the field has rested since 20), one at 26 s, one at 50 s.
            if [25_000, 26_000, 50_000].contains(&ms) {
                let mood = Mood { quiet, rising, from };
                if quiet >= REST_AFTER {
                    slept += quiet - REST_AFTER;
                }
                let there = level(mood);
                if there < 1.0 {
                    rising = 0.0;
                    from = there;
                }
                quiet = 0.0;
            }
            let moment = beat(true, time - slept, Mood { quiet, rising, from }, false).moment;
            // An input moves where the light begins to rise from by up to a tick's worth, the instant it is heard; the picture that is drawn changes at ticks.
            let heard = [25_000, 26_000, 50_000].contains(&ms);
            if !heard && last.is_some_and(|before| before != moment) {
                changes[(ms / 1000) as usize] += 1;
            }
            ticks.insert(moment.tick);
            moments.push(moment);
            last = Some(moment);
            quiet += 0.001;
            rising += 0.001;
        }
        assert!(changes.iter().all(|&count| count <= TICKS_A_SECOND), "{changes:?}");
        assert!(changes.iter().sum::<u32>() > 100, "the field does change");
        assert_eq!(moments[24_999], moments[25_000], "the wake at 25 s is no change of picture: the clock stood still while the field rested, and the light is where it was");
        assert!(ticks.len() < 60 * 12 - 12 * 5 + 2, "five seconds of the minute were slept, so the clock is that much behind");
    }

    #[test]
    fn an_input_while_the_light_goes_down_takes_it_up_again_from_where_it_was() {
        // At 18.5 s of quiet the light is part of the way down; an input there must not make it jump.
        let before = Mood { quiet: 18.5, rising: 18.5, from: 0.0 };
        let there = level(before);
        assert!(there > 0.0 && there < 1.0, "{there}");
        let after = Mood { quiet: 0.0, rising: 0.0, from: there };
        assert!((level(after) - there).abs() < 1e-6, "the light is the same the instant after the input");
        assert!(level(Mood { quiet: 0.5, rising: 0.5, from: there }) > there, "and then it comes up");
        assert_eq!(level(Mood { quiet: 1.6, rising: 1.6, from: there }), 1.0);
        // An input that comes while the light is full leaves it so.
        assert_eq!(level(Mood { quiet: 0.0, rising: 100.0, from: 0.0 }), 1.0);
    }

    #[test]
    fn the_arrival_comes_over_its_time_and_a_timer_a_hair_early_is_in_its_tick() {
        assert_eq!(arrival(0.0), 0.0);
        assert_eq!(arrival(ARRIVE), 1.0);
        assert_eq!(arrival(10.0), 1.0);
        assert!(arrival(ARRIVE / 2.0) > 0.4 && arrival(ARRIVE / 2.0) < 0.6);
        assert_eq!(tick_at(0.0), 0);
        assert_eq!(tick_at(1.0 / 12.0 - 0.001), 1, "a timer that wakes a hair early is in the tick it was set for");
        assert_eq!(tick_at(1.0 / 12.0 - 0.01), 0, "but a frame ten milliseconds short of it is not");
        assert_eq!(tick_at(-1.0), 0);
    }

    #[test]
    fn a_ring_that_lives_asks_for_the_next_fine_step_and_never_past_the_next_tick_or_the_rest() {
        let mood = |quiet: f32| Mood { quiet, rising: quiet, from: 0.0 };
        // At 3.05 s the next tick is at 3.0833 and the next fine step at 3.0667: the ring's step is the sooner.
        let ring = beat(true, 3.05, mood(3.05), true);
        assert!(matches!(ring.next, Next::At(at) if (at - 92.0 / 30.0).abs() < 1e-5), "{:?}", ring.next);
        // At 3.07 the next fine step (3.1) is past the next tick (3.0833): the tick comes first, for the letters change there.
        let letters = beat(true, 3.07, mood(3.07), true);
        assert!(matches!(letters.next, Next::At(at) if (at - 37.0 / 12.0).abs() < 1e-5), "{:?}", letters.next);
        // The rest is a change too, and nothing is asked for past it.
        let near = beat(true, 19.98, mood(19.98), true);
        assert!(matches!(near.next, Next::At(at) if (at - 20.0).abs() < 1e-3), "{:?}", near.next);
        // What is drawn is the tick's whatever asked for it: a ring changes the frames, not the picture of the letters.
        for time in [0.0, 1.0, 3.05, 3.07, 9.99, 19.5, 19.98] {
            assert_eq!(beat(true, time, mood(time), true).moment, beat(true, time, mood(time), false).moment, "at {time} s");
        }
        // With no ring alive the next frame is the next tick alone, as it was.
        assert_eq!(beat(true, 3.05, mood(3.05), false).next, Next::At(37.0 / 12.0));
    }

    #[test]
    fn a_field_at_rest_or_that_may_not_move_asks_for_nothing_whatever_a_ring_does() {
        let rested = |fine: bool| beat(true, 21.0, Mood { quiet: 21.0, rising: 21.0, from: 0.0 }, fine);
        assert_eq!(rested(true), rested(false), "a ring has no say once the field has rested");
        assert_eq!(rested(true).next, Next::OnInput);
        for seconds in [0.0, 3.0, 19.0, 21.0, 500.0] {
            let mood = Mood { quiet: seconds, rising: seconds, from: 0.0 };
            assert_eq!(beat(false, seconds, mood, true), STILL, "no motion, at {seconds} s");
        }
    }

    #[test]
    fn the_fine_step_is_a_thirtieth_of_a_second_with_the_slack_of_a_timer_and_never_goes_back() {
        assert_eq!(fine_at(0.0), 0.0);
        assert!((fine_at(1.0 / 30.0 - 0.0005) - 1.0 / 30.0).abs() < 1e-6, "a timer that wakes a hair early is in the step it was set for");
        assert_eq!(fine_at(1.0 / 30.0 - 0.002), 0.0, "but a frame two milliseconds short of it is not");
        assert_eq!(fine_at(-1.0), 0.0);
        let mut last = 0.0f32;
        for ms in 0..2000u32 {
            let seconds = ms as f32 / 1000.0;
            let (at, end) = (fine_at(seconds), fine_end(seconds));
            assert!(at >= last, "the wake's time went back at {seconds} s");
            assert!(at <= seconds + 0.001 && end > seconds - 0.001 && end - at <= 1.0 / 30.0 + 1e-5, "{at} {end} at {seconds} s");
            last = at;
        }
    }
}
