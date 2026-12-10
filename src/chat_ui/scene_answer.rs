//! How a scene answers the person and the work: the session behind it and the hand beside it.
//!
//! THE SESSION. The window tells every scene six slow states of the Thread it stands behind (`Session`): `busy` (a turn runs and is not stopped for the person), `pace` (how much goes on at once, 0 to
//! 4), `waiting` (a question or a permission is waited on), `making` (a file is being written), `trouble` (the newest thing that ended was a failure, and nothing after it mended it) and `helpers`
//! (how many helpers work, up to 4). They are made from what the pane already knows (the kinds and states of its steps, its asks and how its turns ended) and from no text: never a message, never what
//! a command printed. A state does not jump a scene: `Levels` ease towards it (up over a second or two, back over several), so the layers come to speed, glow and dim slowly and ease home some seconds after
//! the state has cleared. What a layer does with them is its own data (`plugin_proto::LayerAnswer`): it goes quicker or slower at the full pace of work, and shows more of itself in a slow breath while the
//! person is waited for. What no layer's data says, the window does for every scene: while the person is waited for the scene opens a little (never past what the words bear), in trouble it dims and cools.
//!
//! THE HAND. A scene may name one thing that the window draws over it where the hand is in the margins beside the reading column (`PointerAnswer`): rings that spread, cross and fade from a press
//! or a drag (`Wave`: a small grid of water on the CPU, drawn as one picture), a morsel that the creatures of the scene lean towards, grains poured by a press that fall and settle, or points of light
//! that the pointer wakes. The words are never touched: nothing is painted, and no press is taken, over the column and a gutter beside it, and a press that a control took is not heard. Nothing
//! is drawn or asked for while the hand is away and nothing moves, and what is on its way asks for thirty frames a second at the most.

use super::{ChatView, COLUMN};
use crate::chat::{How, Item, ToolState};
use crate::plugin_proto::{LayerAnswer, PointerAnswer};
use crate::plugin_scenes::SceneLayer;
use crate::plugin_scenes::motion::Pose;
use crate::scale;
use crate::theme::{Appearance, Theme};
use gpui_kit::{App, Bounds, ContentMask, Corners, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, RenderImage, Rgba, WeakEntity, Window, fill, linear_color_stop, linear_gradient, point, px, size};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

// ---- the session -----------------------------------------------------------------------------------------------

/// The most pace and the most helpers that are told.
pub const MOST_PACE: u8 = 4;
pub const MOST_HELPERS: u8 = 4;
/// How many of the newest items are looked at: the turn that is going on is in them, a pathological one is not read to its start.
const TAIL: usize = 400;

/// The six slow states of a session, as a scene is told them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Session {
    /// A turn runs and the agent is not stopped for the person.
    pub busy: bool,
    /// How much goes on at once, 0 (nothing) to `MOST_PACE`.
    pub pace: u8,
    /// A question or a permission waits for the person.
    pub waiting: bool,
    /// A file is being written now.
    pub making: bool,
    /// The newest step or turn that ended failed, and nothing after it ended well.
    pub trouble: bool,
    /// How many helpers work, 0 to `MOST_HELPERS`.
    pub helpers: u8,
}

/// Whether a step of this kind writes a file.
fn writes(kind: &str) -> bool {
    matches!(kind, "edit" | "write" | "delete" | "move")
}

impl Session {
    /// The states of a session from its items and whether its turn is running. Only the turn that is going on (or the last one) is read: the walk from the end stops at the person's last message.
    pub fn of(items: &[Item], working: bool) -> Session {
        let mut session = Session::default();
        let mut running = 0u8;
        let mut outcome: Option<bool> = None;
        for item in items.iter().rev().take(TAIL) {
            match item {
                Item::User { .. } => break,
                Item::Ask(ask) if ask.answer.is_none() => session.waiting = true,
                Item::Tool(tool) => match tool.state {
                    ToolState::Running if tool.kind == crate::activity::SUBAGENT => session.helpers = (session.helpers + 1).min(MOST_HELPERS),
                    ToolState::Running => {
                        running = running.saturating_add(1);
                        session.making |= writes(&tool.kind);
                    }
                    ToolState::Failed => {
                        outcome.get_or_insert(true);
                    }
                    ToolState::Done => {
                        outcome.get_or_insert(false);
                    }
                    ToolState::Stopped => {}
                },
                Item::Footer { how, .. } => {
                    outcome.get_or_insert(matches!(how, How::Failed));
                }
                // An agent's record that says only `warning` is no trouble: the operation can still succeed and the turn goes on (`Failure::error`), as the sound of the scene takes it (`scene_sound`).
                Item::Note { bad: true, .. } => {
                    outcome.get_or_insert(true);
                }
                Item::Failure(failure) if failure.error => {
                    outcome.get_or_insert(true);
                }
                _ => {}
            }
        }
        session.trouble = outcome == Some(true);
        // The agent that is stopped for the person is not at work: its scene calms and glows instead of hurrying.
        session.busy = working && !session.waiting;
        session.pace = if session.busy { (1 + running.min(2) + u8::from(session.helpers > 0) + u8::from(session.making)).min(MOST_PACE) } else { 0 };
        session
    }
}

/// How long each level takes to come to its whole and to go back to nothing, in seconds.
const BUSY_UP: f32 = 1.2;
const BUSY_DOWN: f32 = 6.0;
const WAITING_UP: f32 = 1.5;
const WAITING_DOWN: f32 = 3.0;
const TROUBLE_UP: f32 = 1.0;
const TROUBLE_DOWN: f32 = 8.0;
/// The most seconds one step of the levels takes: a window that was not drawn for a minute does not jump them.
const LONGEST: f32 = 0.25;
/// How much quicker the layers go at the full pace of work at the least, as a share of the pace (a little work already shows).
const WORK_FLOOR: f32 = 0.35;
/// The seconds of one breath of the glow while the person is waited for.
const BREATH: f32 = 5.0;
/// How much more of the scene shows, at the most, at the peak of a breath of waiting (as a share of what shows), and how much less it shows in trouble.
const OPEN: f32 = 0.35;
const DIM: f32 = 0.30;
/// How much more of the scene shows at the full pace of work (as a share of what shows): a scene whose layers drift too slowly to be seen still says that work goes on by being a little more there.
const WORK_LIFT: f32 = 0.18;

/// The states as the scene shows them: each eases to its target, so nothing jumps and the scene comes home some seconds after a state has cleared.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Levels {
    pub busy: f32,
    pub pace: f32,
    pub waiting: f32,
    pub trouble: f32,
    /// The seconds of the breath of waiting, which goes on only while it shows.
    pub breath: f32,
}

fn toward(value: f32, target: f32, seconds: f32, up: f32, down: f32) -> f32 {
    let step = seconds / if target > value { up } else { down };
    if target > value { (value + step).min(target) } else { (value - step).max(target) }
}

impl Levels {
    /// Lets `seconds` go by with the session at `now`.
    pub fn step(&mut self, now: Session, seconds: f32) {
        let seconds = if seconds.is_finite() { seconds.clamp(0.0, LONGEST) } else { 0.0 };
        self.busy = toward(self.busy, f32::from(u8::from(now.busy)), seconds, BUSY_UP, BUSY_DOWN);
        self.pace = toward(self.pace, f32::from(now.pace) / f32::from(MOST_PACE), seconds, BUSY_UP, BUSY_DOWN);
        self.waiting = toward(self.waiting, f32::from(u8::from(now.waiting)), seconds, WAITING_UP, WAITING_DOWN);
        self.trouble = toward(self.trouble, f32::from(u8::from(now.trouble)), seconds, TROUBLE_UP, TROUBLE_DOWN);
        self.breath = if self.waiting > 0.0 { (self.breath + seconds) % BREATH } else { 0.0 };
    }

    /// How fast the extra clock goes, 0 to 1.
    pub fn rate(&self) -> f32 {
        self.busy * (WORK_FLOOR + (1.0 - WORK_FLOOR) * self.pace)
    }

    /// Whether the levels are exactly at what `now` asks: nothing is on its way, and a scene that shows nothing of the session asks for no frame for it. (The breath of waiting goes on at its own slow pace: `breathes`.)
    pub fn is_at(&self, now: Session) -> bool {
        self.busy == f32::from(u8::from(now.busy))
            && self.pace == f32::from(now.pace) / f32::from(MOST_PACE)
            && self.waiting == f32::from(u8::from(now.waiting))
            && self.trouble == f32::from(u8::from(now.trouble))
    }

    /// Whether the glow of waiting is breathing: it changes as the seconds go and asks for a frame at its own slow pace.
    pub fn breathes(&self) -> bool {
        self.waiting > 0.0
    }

    /// The glow of waiting now, 0 to 1: a slow breath that comes in with the level.
    pub fn glow(&self) -> f32 {
        self.waiting * (0.5 - 0.5 * (self.breath / BREATH * std::f32::consts::TAU).cos())
    }

    /// What the whole scene shows more (positive) or less (negative) of, as a share of what shows: it is a little more there while the agent works (the more so the more goes on), opens in a breath while
    /// the person is waited for and dims in trouble.
    pub fn lift(&self) -> f32 {
        WORK_LIFT * self.rate() + OPEN * self.glow() - DIM * self.trouble
    }

    /// Whether any part of the session shows in the scene: it is not at its plain composed picture.
    #[cfg(test)]
    pub fn shows(&self) -> bool {
        self.busy > 0.0 || self.waiting > 0.0 || self.trouble > 0.0
    }
}

/// How fast a layer's own clock goes against the scene's now: one where it says nothing of work, never below the floor and never backwards.
pub fn rate_of(answer: LayerAnswer, levels: &Levels) -> f32 {
    (1.0 + answer.busy * levels.rate()).max(0.15)
}

/// How many seconds a layer's own clock gains (positive) or loses against the scene's when the scene's clock goes `step` seconds on: a layer's clock is the scene's and what has been added up here, so it
/// goes `rate_of` times as fast as the scene's and, as that is never below its floor, never stands still or goes back while the scene's runs; and it stands where the scene's clock stands.
pub fn extra_of(answer: LayerAnswer, step: f64, levels: &Levels) -> f64 {
    step.max(0.0) * f64::from(rate_of(answer, levels) - 1.0)
}

/// The pose of a layer once the session and a morsel have had their say on the pose that its table gives: it shows more in the breath of waiting where its data says so, and leans towards the morsel.
pub fn answered(layer: &SceneLayer, pose: Pose, levels: &Levels, lean: [f32; 2]) -> Pose {
    let answer = layer.answer;
    let mut pose = pose;
    if answer.waiting != 0.0 {
        pose.opacity = (pose.opacity + answer.waiting * levels.glow()).clamp(0.0, 1.0);
    }
    if answer.lure > 0.0 {
        pose.x += answer.lure * lean[0];
        pose.y += answer.lure * lean[1];
    }
    pose
}

// ---- the hand --------------------------------------------------------------------------------------------------

/// How far beside the reading column the answer keeps off, in points, and the least a margin may be to have one.
const GUTTER: f32 = 16.0;
const MIN_MARGIN: f32 = 24.0;

/// The margins beside the reading column, in points from the room's corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Margins {
    pub room: (f32, f32),
    /// How wide each margin is, the gutter taken off: 0 where the room is too narrow for one.
    pub side: f32,
}

impl Margins {
    pub fn of(room: (f32, f32), column: f32) -> Margins {
        let side = (room.0 - column) / 2.0 - GUTTER;
        Margins { room, side: if side >= MIN_MARGIN { side } else { 0.0 } }
    }

    /// Whether the point is in a margin.
    pub fn holds(&self, x: f32, y: f32) -> bool {
        self.side > 0.0 && x.is_finite() && y.is_finite() && (0.0..=self.room.1).contains(&y) && (x <= self.side && x >= 0.0 || x >= self.room.0 - self.side && x <= self.room.0)
    }

    /// `x` brought into the margin that holds `anchor`, at least `pad` points from its inner edge: a thing that is born beside the point that was pressed (a point of light) must not land over the words.
    pub fn keep_inside(&self, x: f32, anchor: f32, pad: f32) -> f32 {
        if !x.is_finite() || self.side <= 0.0 {
            return anchor;
        }
        if anchor < self.room.0 / 2.0 {
            x.clamp(0.0, (self.side - pad).max(0.0))
        } else {
            x.clamp((self.room.0 - self.side + pad).min(self.room.0), self.room.0)
        }
    }
}

/// What the hand did that the field answers, in points from the room's corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    Press(f32, f32),
    Drag(f32, f32),
    Hover(f32, f32),
}

/// What the listeners of a frame have heard and the field has not yet taken: shared with them, since they live for one frame and the Thread's life is longer.
#[derive(Default)]
pub struct Touches {
    events: Vec<Touch>,
    down: bool,
    last: Option<(f32, f32)>,
    /// The press that is down: when it began, where across the room it was (0 to 1) and how far the pointer has gone since, in points.
    held: Option<Held>,
    /// The short presses that have been let go and not yet taken, each with where it was (0 to 1 across the room) and when it was let go.
    taps: Vec<(f32, Instant)>,
}

/// A press that is down.
#[derive(Clone, Copy, Debug)]
struct Held {
    at: Instant,
    share: f32,
    travelled: f32,
}

/// A press is a tap when it is let go within this many seconds and the pointer has gone no further than `TAP_SLOP` points since it began: a long press or a drag is none (the sound of a scene is made by a tap).
pub const TAP_SECONDS: f32 = 0.35;
pub const TAP_SLOP: f32 = 6.0;
/// The most taps kept, and how many seconds one is worth: a tap that nobody took in that time is not a sound that is late, it is none.
const MOST_TAPS: usize = 8;
const TAP_GOOD_FOR: f32 = 0.5;

/// The most events kept between two frames, and the least a pointer goes, in points, to be a new event.
const MOST_EVENTS: usize = 48;
const HOVER_STEP: f32 = 6.0;
const DRAG_STEP: f32 = 2.5;

impl Touches {
    fn push(&mut self, touch: Touch) {
        if self.events.len() >= MOST_EVENTS {
            self.events.remove(0);
        }
        self.events.push(touch);
    }

    /// A press at `x`, `y`: heard where it is in a margin, and then the hand is down until it lets go.
    pub fn pressed(&mut self, x: f32, y: f32, margins: &Margins) {
        self.pressed_at(x, y, margins, Instant::now());
    }

    /// The same at the moment `at`, which is what a tap is timed from.
    pub fn pressed_at(&mut self, x: f32, y: f32, margins: &Margins, at: Instant) {
        if margins.holds(x, y) {
            self.down = true;
            self.last = Some((x, y));
            self.held = Some(Held { at, share: (x / margins.room.0.max(1.0)).clamp(0.0, 1.0), travelled: 0.0 });
            self.push(Touch::Press(x, y));
        }
    }

    /// The pointer went to `x`, `y`: a drag where the hand is down, else a hover that only counts once it has gone some way.
    pub fn moved(&mut self, x: f32, y: f32, margins: &Margins) {
        if !margins.holds(x, y) {
            self.last = None;
            // A press that goes in among the words is not a tap.
            self.held = None;
            return;
        }
        let gone = self.last.map_or(f32::INFINITY, |(from_x, from_y)| (x - from_x).hypot(y - from_y));
        let least = if self.down { DRAG_STEP } else { HOVER_STEP };
        if gone >= least {
            if let (Some(held), true) = (self.held.as_mut(), self.down) {
                held.travelled += gone;
            }
            self.last = Some((x, y));
            self.push(if self.down { Touch::Drag(x, y) } else { Touch::Hover(x, y) });
        }
    }

    pub fn released(&mut self) {
        self.released_at(Instant::now());
    }

    /// The hand let go at `at`: a press that was short and did not move was a tap, and is kept for the sound of the scene.
    pub fn released_at(&mut self, at: Instant) {
        self.down = false;
        if let Some(held) = self.held.take()
            && held.travelled <= TAP_SLOP
            && at.saturating_duration_since(held.at).as_secs_f32() <= TAP_SECONDS
        {
            if self.taps.len() >= MOST_TAPS {
                self.taps.remove(0);
            }
            self.taps.push((held.share, at));
        }
    }

    /// The taps since the last time, taken, each where it landed across the room (0 to 1): those that are older than they are good for are not among them.
    pub fn take_taps(&mut self, now: Instant) -> Vec<f32> {
        std::mem::take(&mut self.taps).into_iter().filter(|(_, at)| now.saturating_duration_since(*at).as_secs_f32() <= TAP_GOOD_FOR).map(|(share, _)| share).collect()
    }

    /// Whether the hand is down in a margin.
    pub fn is_down(&self) -> bool {
        self.down
    }

    /// What was heard since the last time, taken.
    pub fn take(&mut self) -> Vec<Touch> {
        std::mem::take(&mut self.events)
    }
}

/// Puts up the ears of the hand for one frame over the room `pane`: the pointer's going about and the let-go are heard before anything below can stop them; a press only where nothing took it (a control that
/// took it has said so by preventing the default), and only in a margin. A press asks for a frame at once; the going about asks for none (the pointer's own follow does, at its pace).
pub fn listen(window: &mut Window, pane: Bounds<Pixels>, touches: &Rc<RefCell<Touches>>, view: &WeakEntity<ChatView>) {
    let room = (scale::design(f32::from(pane.size.width)), scale::design(f32::from(pane.size.height)));
    let margins = Margins::of(room, COLUMN);
    let at = move |x: Pixels, y: Pixels| (scale::design(f32::from(x - pane.origin.x)), scale::design(f32::from(y - pane.origin.y)));
    let moved = touches.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, _| {
        if phase.capture() && pane.contains(&event.position) {
            let (x, y) = at(event.position.x, event.position.y);
            moved.borrow_mut().moved(x, y, &margins);
        }
    });
    let (pressed, pressed_view) = (touches.clone(), view.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase.capture() || event.button != MouseButton::Left || window.default_prevented() || !pane.contains(&event.position) {
            return;
        }
        let (x, y) = at(event.position.x, event.position.y);
        let mut touches = pressed.borrow_mut();
        touches.pressed(x, y, &margins);
        if touches.is_down() {
            drop(touches);
            let _ = pressed_view.update(cx, |_, cx| cx.notify());
        }
    });
    let released = touches.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, _| {
        if phase.capture() && event.button == MouseButton::Left {
            released.borrow_mut().released();
        }
    });
}

/// A small deterministic stream of numbers 0 to 1, so a field is the same for the same hand.
#[derive(Clone, Copy, Debug)]
struct Dice(u32);

impl Dice {
    fn next(&mut self) -> f32 {
        let mut x = self.0.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }
}

// ---- the water -------------------------------------------------------------------------------------------------

/// How many points a cell of the water is, and the most cells it has across and down: a screen of any size is a few thousand cells.
const CELL: f32 = 8.0;
const MOST_CELLS: usize = 200;
/// A step of the water is a thirtieth of a second, and a frame that comes late takes no more than this many of them.
const WAVE_STEP: f32 = 1.0 / 30.0;
const MOST_STEPS: u32 = 3;
/// How fast a ring spreads (the square of the share of a cell it goes in a step), how much of its height each step keeps, and how many cells from the edge the water is held down so that nothing comes back.
/// A ring that is slower and kept longer is one the eye can follow across a margin: at the old 0.22 and 0.978 a ring was a tenth of a drop's height after a second and nobody saw it.
const SPEED2: f32 = 0.10;
const KEEP: f32 = 0.986;
const SPONGE: f32 = 7.0;
/// Below this height everywhere the water is at rest.
const CALM: f32 = 0.004;
/// How wide a drop is, as the width of the soft dent it makes (in cells; a drop of one cell and its neighbours spread into a ring too thin to see), and how many cells from its middle it reaches.
const BUMP: f32 = 1.5;
const REACH: i32 = 4;
/// How much of its height the eye is given: a height of a tenth is shown as three fifths of the ink, so that the rings of the last seconds are seen and the water that is all but still is not.
const GAIN: f32 = 9.0;

/// A small grid of water on the CPU: a height and the height before it for every cell, stepped as a wave goes (each cell is pulled towards the mean of its neighbours and carries its own motion on), held to
/// the range -1 to 1 and damped, with its edges held at nothing. It is drawn as one picture and stretched over the margins, as the effect of a scene is.
#[derive(Clone, Debug)]
pub struct Wave {
    pub across: usize,
    pub down: usize,
    now: Vec<f32>,
    before: Vec<f32>,
    owed: f32,
    peak: f32,
}

impl Wave {
    /// How many cells the water of a room of `room` points has across and down: one cell to `CELL` points, at least four and at most `MOST_CELLS` each way.
    fn cells_for(room: (f32, f32)) -> (usize, usize) {
        let cells = |points: f32| if points.is_finite() { ((points / CELL).ceil() as usize).clamp(4, MOST_CELLS) } else { 4 };
        (cells(room.0), cells(room.1))
    }

    /// The water for a room of `room` points.
    pub fn for_room(room: (f32, f32)) -> Wave {
        let (across, down) = Wave::cells_for(room);
        Wave { across, down, now: vec![0.0; across * down], before: vec![0.0; across * down], owed: 0.0, peak: 0.0 }
    }

    /// Whether this water is the size of the one that `room` asks for. The frame asks it every time, so it asks for the size and does not make the water to compare (two grids of up to
    /// `MOST_CELLS` squared, made and let go at every frame).
    pub fn fits(&self, room: (f32, f32)) -> bool {
        Wave::cells_for(room) == (self.across, self.down)
    }

    /// Lets the surface down (negative) or up (positive) by `amount` where the room's share `u`, `v` is (0 to 1 across and down): a point outside the room, or a number that is not one, does nothing.
    pub fn poke(&mut self, u: f32, v: f32, amount: f32) {
        if !(u.is_finite() && v.is_finite() && amount.is_finite()) || !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
            return;
        }
        let x = ((u * self.across as f32) as usize).min(self.across - 1);
        let y = ((v * self.down as f32) as usize).min(self.down - 1);
        // The cells at the edge are held at nothing, and a drop reaches `REACH` cells: a press that close to the edge does nothing.
        let reach = REACH as usize;
        if x <= reach || y <= reach || x + reach + 2 > self.across || y + reach + 2 > self.down {
            return;
        }
        // A soft dent of a few cells, so that a press is a drop and not a spike that the grid cannot carry; it is let go from rest (the height before it is the height now), so it spreads as a ring and does not jump.
        for dy in -REACH..=REACH {
            for dx in -REACH..=REACH {
                let share = (-((dx * dx + dy * dy) as f32) / (2.0 * BUMP * BUMP)).exp();
                if share < 0.03 {
                    continue;
                }
                let at = ((y as i32 + dy) as usize) * self.across + (x as i32 + dx) as usize;
                self.now[at] = (self.now[at] + amount * share).clamp(-1.0, 1.0);
                self.before[at] = self.now[at];
            }
        }
        self.peak = self.peak.max(amount.abs().min(1.0));
    }

    /// Lets `seconds` go by: whole steps of `WAVE_STEP`, no more than `MOST_STEPS` of them, the rest owed to the next frame (and dropped when it is more than a step over). True while any of the water moves.
    pub fn advance(&mut self, seconds: f32) -> bool {
        self.owed += if seconds.is_finite() { seconds.max(0.0) } else { 0.0 };
        let mut steps = 0;
        while self.owed >= WAVE_STEP && steps < MOST_STEPS {
            self.step();
            self.owed -= WAVE_STEP;
            steps += 1;
        }
        self.owed = self.owed.min(WAVE_STEP);
        self.is_moving()
    }

    fn step(&mut self) {
        let (across, down) = (self.across, self.down);
        let mut next = std::mem::take(&mut self.before);
        let mut peak = 0.0f32;
        for y in 1..down - 1 {
            for x in 1..across - 1 {
                let at = y * across + x;
                let height = self.now[at];
                let around = self.now[at - 1] + self.now[at + 1] + self.now[at - across] + self.now[at + across];
                let edge = (x.min(across - 1 - x).min(y).min(down - 1 - y) as f32 / SPONGE).min(1.0);
                let keep = KEEP * (0.88 + 0.12 * edge);
                // `next` still holds the height one step before this one in this cell, until it is overwritten by the height of the step after.
                let value = ((2.0 * height - next[at]) + SPEED2 * (around - 4.0 * height)) * keep;
                let value = if value.abs() < 0.0005 { 0.0 } else { value.clamp(-1.0, 1.0) };
                peak = peak.max(value.abs());
                next[at] = value;
            }
        }
        // The edges stay at nothing, and the grid that was the one before is the one the next step writes over.
        self.before = std::mem::replace(&mut self.now, next);
        self.peak = peak;
        // Water that has fallen below the calm is let go of entirely: rest is exactly nothing, so no faint ink is left that the eye (with `GAIN` on it) could find, and none meets the next drop.
        if peak <= CALM {
            self.now.fill(0.0);
            self.before.fill(0.0);
        }
    }

    /// Whether any cell is above the calm.
    pub fn is_moving(&self) -> bool {
        self.peak > CALM
    }

    /// The highest any cell has been in the last step.
    #[cfg(test)]
    pub fn peak(&self) -> f32 {
        self.peak
    }

    /// The height of the cell at the room's share `u`, `v`.
    #[cfg(test)]
    pub fn height_at(&self, u: f32, v: f32) -> f32 {
        let x = ((u.clamp(0.0, 1.0) * self.across as f32) as usize).min(self.across - 1);
        let y = ((v.clamp(0.0, 1.0) * self.down as f32) as usize).min(self.down - 1);
        self.now[y * self.across + x]
    }

    /// The water as a picture, blue, green, red and alpha for each cell. The colours are PLAIN, not multiplied by the alpha: the window's renderer blends a picture by its alpha as a plain colour over what lies below
    /// (`build_pipeline_state` of `gpui-pre-apple` blends by the source alpha), so a colour that was multiplied once here would be taken down twice, and on a light window the white of a crest became a grey smear.
    /// The ink that the eye finds is the one that stands out from the ground: on a dark window the crest is light and the trough dark, on a light one the crest is a cool shade and the trough a faint white, each as
    /// plain as the height says once `GAIN` has been put on it (a ring spreads and thins, and its height alone would leave the last seconds of it unseen).
    /// `keep` is how much of the ink each column keeps, 0 to 1 (empty: all of it everywhere): a ring that crosses the inner edge of a margin thins out and does not end in a line.
    pub fn bgra(&self, dark: bool, keep: &[f32]) -> Vec<u8> {
        let (crest, trough, crest_alpha, trough_alpha) = if dark { ([0.90, 0.94, 1.0], [0.02, 0.05, 0.10], 0.16, 0.34) } else { ([0.20, 0.36, 0.50], [1.0, 1.0, 1.0], 0.20, 0.50) };
        let seen = |height: f32| 1.0 - (-GAIN * height.abs().min(1.0)).exp();
        let mut out = Vec::with_capacity(self.now.len() * 4);
        for (at, height) in self.now.iter().enumerate() {
            let kept = keep.get(at % self.across.max(1)).copied().unwrap_or(1.0).clamp(0.0, 1.0);
            let (ink, alpha): ([f32; 3], f32) = if *height >= 0.0 { (crest, seen(*height) * crest_alpha * kept) } else { (trough, seen(*height) * trough_alpha * kept) };
            let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
            out.extend_from_slice(&[byte(ink[2]), byte(ink[1]), byte(ink[0]), byte(alpha)]);
        }
        out
    }
}

/// The points over which the water's ink thins to nothing before the inner edge of a margin.
const EDGE_FADE: f32 = 64.0;

/// How much of its ink each of `across` columns of water keeps when the water is drawn over the margins of a room that is `room_width` points across, `side` points each: all of it in the open, and less and
/// less (to none) over the last `EDGE_FADE` points before the reading column.
pub fn kept_across(across: usize, room_width: f32, side: f32) -> Vec<f32> {
    if !(room_width.is_finite() && side.is_finite()) {
        return vec![0.0; across];
    }
    (0..across)
        .map(|x| {
            let at = (x as f32 + 0.5) / across.max(1) as f32 * room_width;
            let inside = if at < room_width / 2.0 { side - at } else { at - (room_width - side) };
            let t = (inside / EDGE_FADE).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        })
        .collect()
}

// ---- grains, a morsel, sparks ------------------------------------------------------------------------------------

/// How many grains fall at once at the most, how many a tap pours and how many a second a held press does, the columns of the heap, how high it may stand (points) and how steep (points of difference
/// between two columns), and how long it is left before it melts away and how fast it does.
const MOST_GRAINS: usize = 360;
const TAP_GRAINS: usize = 28;
const POUR_PER_SECOND: f32 = 70.0;
const HEAP_COLUMNS: usize = 120;
const HEAP_MOST: f32 = 54.0;
const HEAP_STEEP: f32 = 4.0;
const HEAP_LEFT: f32 = 5.0;
const HEAP_MELT: f32 = 4.0;
/// The speed a grain starts with at the most sideways, and how fast it falls (points a second, and the most of it).
const SIDEWAYS: f32 = 14.0;
const GRAVITY: f32 = 420.0;
const FASTEST: f32 = 520.0;

#[derive(Clone, Copy, Debug)]
struct Grain {
    x: f32,
    y: f32,
    side: f32,
    fall: f32,
}

/// Grains that fall and settle into a heap on the floor of the room.
#[derive(Clone, Debug)]
pub struct Grains {
    live: Vec<Grain>,
    heap: Vec<f32>,
    pouring: Option<(f32, f32)>,
    owed: f32,
    still_for: f32,
    dice: Dice,
}

impl Grains {
    pub fn new() -> Grains {
        Grains { live: Vec::new(), heap: vec![0.0; HEAP_COLUMNS], pouring: None, owed: 0.0, still_for: 0.0, dice: Dice(0x9e37_79b9) }
    }

    pub fn live(&self) -> usize {
        self.live.len()
    }

    pub fn heap_total(&self) -> f32 {
        self.heap.iter().sum()
    }

    #[cfg(test)]
    pub fn tallest(&self) -> f32 {
        self.heap.iter().copied().fold(0.0, f32::max)
    }

    /// The heap's heights as they are drawn: each column is the mean of itself and its neighbours (a binomial of five columns), so that the top is round and the sides are not ruled lines. The edges of the
    /// room count as nothing beyond them.
    pub fn profile(&self) -> Vec<f32> {
        let at = |index: isize| -> f32 {
            if (0..HEAP_COLUMNS as isize).contains(&index) { self.heap[index as usize] } else { 0.0 }
        };
        (0..HEAP_COLUMNS as isize).map(|index| (at(index - 2) + 4.0 * at(index - 1) + 6.0 * at(index) + 4.0 * at(index + 1) + at(index + 2)) / 16.0).collect()
    }

    fn pour(&mut self, x: f32, y: f32, count: usize) {
        for _ in 0..count {
            if self.live.len() >= MOST_GRAINS {
                return;
            }
            let side = (self.dice.next() - 0.5) * 2.0 * SIDEWAYS;
            let jitter = (self.dice.next() - 0.5) * 10.0;
            self.live.push(Grain { x: x + jitter, y: y + (self.dice.next() - 0.5) * 6.0, side, fall: 40.0 * self.dice.next() });
        }
    }

    /// One grain at rest on the heap at `x`: the column it lands in takes it, and it topples to the lower neighbour while it stands too steep, so a heap is a heap and not a tower.
    fn settle(&mut self, x: f32, room_width: f32) {
        let mut at = ((x / room_width.max(1.0)) * HEAP_COLUMNS as f32).clamp(0.0, HEAP_COLUMNS as f32 - 1.0) as usize;
        for _ in 0..12 {
            let left = if at > 0 { self.heap[at - 1] } else { f32::INFINITY };
            let right = if at + 1 < HEAP_COLUMNS { self.heap[at + 1] } else { f32::INFINITY };
            let lower = if left <= right { at.wrapping_sub(1) } else { at + 1 };
            let low = left.min(right);
            if low.is_finite() && self.heap[at] - low > HEAP_STEEP {
                at = lower;
            } else {
                break;
            }
        }
        self.heap[at] = (self.heap[at] + 1.4).min(HEAP_MOST);
    }

    fn advance(&mut self, seconds: f32, room: (f32, f32), touches: &[Touch], margins: &Margins) -> bool {
        let seconds = if seconds.is_finite() { seconds.clamp(0.0, 0.1) } else { 0.0 };
        for touch in touches {
            match *touch {
                Touch::Press(x, y) => {
                    self.pour(x, y, TAP_GRAINS);
                    self.pouring = Some((x, y));
                }
                Touch::Drag(x, y) => self.pouring = Some((x, y)),
                Touch::Hover(..) => {}
            }
        }
        if let Some((x, y)) = self.pouring
            && margins.holds(x, y)
        {
            self.owed += POUR_PER_SECOND * seconds;
            let whole = self.owed.floor();
            self.owed -= whole;
            self.pour(x, y, whole as usize);
        }
        let floor = room.1;
        let mut landed = Vec::new();
        for grain in &mut self.live {
            grain.fall = (grain.fall + GRAVITY * seconds).min(FASTEST);
            grain.y += grain.fall * seconds;
            grain.x += grain.side * seconds;
            grain.side *= 1.0 - 0.8 * seconds;
            let column = ((grain.x / room.0.max(1.0)) * HEAP_COLUMNS as f32).clamp(0.0, HEAP_COLUMNS as f32 - 1.0) as usize;
            if grain.y >= floor - self.heap[column] {
                landed.push(grain.x);
                grain.y = f32::INFINITY;
            }
        }
        self.live.retain(|grain| grain.y.is_finite());
        for x in landed {
            self.settle(x, room.0);
        }
        // The heap that nobody pours on melts away, so the scene comes home to its picture.
        if self.live.is_empty() && self.pouring.is_none() && self.heap_total() > 0.0 {
            self.still_for += seconds;
            if self.still_for > HEAP_LEFT {
                for column in &mut self.heap {
                    *column = (*column - HEAP_MELT * seconds).max(0.0);
                }
            }
        } else {
            self.still_for = 0.0;
        }
        !self.live.is_empty() || self.heap_total() > 0.0 || self.pouring.is_some()
    }

    fn let_go(&mut self) {
        self.pouring = None;
    }
}

impl Default for Grains {
    fn default() -> Self {
        Grains::new()
    }
}

/// How long a morsel sinks, in seconds, how long the layers take to lean towards it, hold, and let go, and how fast the lean follows.
const MORSEL_LIFE: f32 = 3.4;
const LEAN_IN: f32 = 0.7;
const LEAN_HELD: f32 = 2.2;

/// A morsel that the creatures of a scene lean towards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Morsel {
    pub x: f32,
    pub y: f32,
    pub age: f32,
}

impl Morsel {
    /// How much of the lean the morsel has at its age, 0 to 1: it comes in over `LEAN_IN`, holds, and lets go by the end of its life.
    pub fn lean(&self) -> f32 {
        let rise = (self.age / LEAN_IN).clamp(0.0, 1.0);
        let fall = ((MORSEL_LIFE - self.age) / (MORSEL_LIFE - LEAN_HELD)).clamp(0.0, 1.0);
        let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
        smooth(rise) * smooth(fall)
    }
}

/// How many points of light there are at most, how long each lives, and how far from the reading column one is kept (its glow and arms reach about so far).
const MOST_SPARKS: usize = 56;
const SPARK_LIFE: (f32, f32) = (0.7, 1.5);
const SPARK_PAD: f32 = 14.0;

/// The ring that a press draws at once, so that the hand is answered in the first frame (the water takes a moment to show a ring of its own): how long it lasts, how far it spreads (points), how many there
/// are at once, and how thick its line is.
const RING_LIFE: f32 = 0.55;
const RING_REACH: f32 = 36.0;
const MOST_RINGS: usize = 4;
const RING_LINE: f32 = 1.5;

/// A ring that a press draws where it was made.
#[derive(Clone, Copy, Debug)]
struct PressRing {
    x: f32,
    y: f32,
    age: f32,
}

#[derive(Clone, Copy, Debug)]
struct Spark {
    x: f32,
    y: f32,
    age: f32,
    life: f32,
    size: f32,
}

// ---- the field -------------------------------------------------------------------------------------------------

/// What the hand has raised in one Thread's scene: the one thing that the scene names (`PointerAnswer`).
#[derive(Debug, Default)]
pub struct Field {
    kind: Option<PointerAnswer>,
    wave: Option<Wave>,
    grains: Grains,
    morsel: Option<Morsel>,
    sparks: Vec<Spark>,
    rings: Vec<PressRing>,
    /// Where the water was last pressed by the drag that is going on: the next press of the stroke is measured from it.
    stroke: Option<(f32, f32)>,
    dice: Option<Dice>,
    /// The picture of the water that is held, so that the window's atlas gets it back when the next one comes.
    picture: Option<Arc<RenderImage>>,
    /// When the field was last moved on, and the room it was moved on for (points): the lean of a morsel is a share of it.
    at: Option<Instant>,
    room: (f32, f32),
}

/// How hard a drop, one press of a stroke (one every `STROKE_STEP` points of a drag), the same over the water of a lure (a wake) and a hover press the water.
const DROP: f32 = -1.0;
const DRAG: f32 = -0.12;
const WAKE: f32 = -0.07;
const HOVER: f32 = -0.04;
/// How far apart along a drag the water is pressed, whatever the steps of the hand were, and how many presses one step of the hand may make: a pointer that jumped further than that left no wake between.
const STROKE_STEP: f32 = 6.0;
const MOST_STROKE: usize = 60;
/// How many round layers the glow under a point of light is made of.
const GLOW_LAYERS: usize = 5;

impl Field {
    /// Makes the field the scene's own: another kind of answer starts it over, and the same one keeps what it has.
    pub fn keep_for(&mut self, kind: Option<PointerAnswer>) {
        if self.kind != kind {
            *self = Field { kind, ..Field::default() };
        }
    }

    #[cfg(test)]
    pub fn wave(&self) -> Option<&Wave> {
        self.wave.as_ref()
    }

    #[cfg(test)]
    pub fn morsel(&self) -> Option<&Morsel> {
        self.morsel.as_ref()
    }

    #[cfg(test)]
    pub fn sparks_alive(&self) -> usize {
        self.sparks.len()
    }

    #[cfg(test)]
    pub fn rings_alive(&self) -> usize {
        self.rings.len()
    }

    #[cfg(test)]
    pub fn spark_xs(&self) -> Vec<f32> {
        self.sparks.iter().map(|spark| spark.x).collect()
    }

    /// The lean towards the morsel, in shares of a layer's own width and height: where it lies from the middle of the room, as much of it as its age gives.
    pub fn lean(&self) -> [f32; 2] {
        let room = self.room;
        match self.morsel {
            Some(morsel) if room.0 > 0.0 && room.1 > 0.0 => {
                let lean = morsel.lean();
                [((morsel.x / room.0 - 0.5) * 2.0).clamp(-1.0, 1.0) * lean, ((morsel.y / room.1 - 0.5) * 2.0).clamp(-1.0, 1.0) * lean]
            }
            _ => [0.0; 2],
        }
    }

    /// Whether anything of the field is still going: a frame is asked for while it is, and none when it is not.
    pub fn is_alive(&self) -> bool {
        self.wave.as_ref().is_some_and(Wave::is_moving) || self.morsel.is_some() || !self.sparks.is_empty() || !self.rings.is_empty() || self.grains.live() > 0 || self.grains.heap_total() > 0.0 || self.grains.pouring.is_some()
    }

    /// Takes what the hand did and lets the time since the last frame go by (no more than a tenth of a second of it: a window that was not drawn for a minute does not pour a minute of grains). `room` is
    /// in points; the water is made for it, and made again where the room changed size.
    pub fn advance(&mut self, now: Instant, room: (f32, f32), touches: &mut Touches) {
        let heard = touches.take();
        let seconds = self.at.map_or(0.0, |last| now.saturating_duration_since(last).as_secs_f32()).min(0.1);
        self.at = Some(now);
        self.room = room;
        let Some(kind) = self.kind else { return };
        let margins = Margins::of(room, COLUMN);
        if !touches.is_down() {
            self.grains.let_go();
        }
        let share = |x: f32, y: f32| (x / room.0.max(1.0), y / room.1.max(1.0));
        if matches!(kind, PointerAnswer::Ripples | PointerAnswer::Lure) && self.wave.as_ref().is_none_or(|wave| !wave.fits(room)) {
            self.wave = Some(Wave::for_room(room));
        }
        match kind {
            PointerAnswer::Ripples | PointerAnswer::Lure => {
                if let Some(wave) = self.wave.as_mut() {
                    for touch in &heard {
                        match *touch {
                            Touch::Press(x, y) if margins.holds(x, y) => {
                                let (u, v) = share(x, y);
                                wave.poke(u, v, DROP);
                                self.stroke = Some((x, y));
                                if kind == PointerAnswer::Lure {
                                    self.morsel = Some(Morsel { x, y, age: 0.0 });
                                } else {
                                    self.rings.push(PressRing { x, y, age: 0.0 });
                                    if self.rings.len() > MOST_RINGS {
                                        self.rings.remove(0);
                                    }
                                }
                            }
                            Touch::Drag(x, y) if margins.holds(x, y) => {
                                // A drag scrubs the water every `STROKE_STEP` points of its path, whether the steps of the hand were many and short or few and long: a slow drag and a quick flick leave one wake, and a flick is
                                // no row of beads. The ripples' scene is the water itself; the water of a lure's scene takes the stroke softer, as a wake that the creatures swim through.
                                let strength = if kind == PointerAnswer::Lure { WAKE } else { DRAG };
                                let from = self.stroke.unwrap_or((x, y));
                                let gap = (x - from.0).hypot(y - from.1);
                                if gap > STROKE_STEP * MOST_STROKE as f32 || self.stroke.is_none() {
                                    self.stroke = Some((x, y));
                                } else {
                                    for step in 1..=((gap / STROKE_STEP) as usize) {
                                        let along = step as f32 * STROKE_STEP / gap;
                                        let (at_x, at_y) = (from.0 + (x - from.0) * along, from.1 + (y - from.1) * along);
                                        if margins.holds(at_x, at_y) {
                                            let (u, v) = share(at_x, at_y);
                                            wave.poke(u, v, strength);
                                        }
                                        self.stroke = Some((at_x, at_y));
                                    }
                                }
                            }
                            Touch::Hover(x, y) if margins.holds(x, y) => {
                                // The pointer going over the water is felt by it, in a lure's scene as in the ripples': a pointer that is moved and gets no answer is a pointer that is not heard.
                                let (u, v) = share(x, y);
                                wave.poke(u, v, HOVER);
                            }
                            _ => {}
                        }
                    }
                    wave.advance(seconds);
                }
                if let Some(morsel) = self.morsel.as_mut() {
                    morsel.age += seconds.clamp(0.0, 0.1);
                    if morsel.age >= MORSEL_LIFE {
                        self.morsel = None;
                    }
                }
                for ring in &mut self.rings {
                    ring.age += seconds.clamp(0.0, 0.1);
                }
                self.rings.retain(|ring| ring.age < RING_LIFE);
            }
            PointerAnswer::Grains => {
                self.grains.advance(seconds, room, &heard, &margins);
            }
            PointerAnswer::Sparkle => {
                let dice = self.dice.get_or_insert(Dice(0x1234_5679));
                for touch in &heard {
                    let (x, y, count) = match *touch {
                        Touch::Press(x, y) => (x, y, 10),
                        Touch::Drag(x, y) => (x, y, 2),
                        Touch::Hover(x, y) => (x, y, 2),
                    };
                    for _ in 0..count {
                        if self.sparks.len() >= MOST_SPARKS || !margins.holds(x, y) {
                            break;
                        }
                        let angle = dice.next() * std::f32::consts::TAU;
                        let reach = 6.0 + dice.next() * 26.0;
                        // A point born beside the reading column is kept in the margin that was pressed: nothing of the hand lies over the words.
                        let born = margins.keep_inside(x + angle.cos() * reach, x, SPARK_PAD);
                        self.sparks.push(Spark { x: born, y: y + angle.sin() * reach, age: 0.0, life: SPARK_LIFE.0 + dice.next() * (SPARK_LIFE.1 - SPARK_LIFE.0), size: 1.6 + dice.next() * 2.4 });
                    }
                }
                for spark in &mut self.sparks {
                    spark.age += seconds.clamp(0.0, 0.1);
                }
                self.sparks.retain(|spark| spark.age < spark.life);
            }
        }
        // A hand that is up ends the stroke: the next drag begins where it is put down, not where the last one ended.
        if !touches.is_down() {
            self.stroke = None;
        }
    }

    /// Gives the window the picture it held, once the field has none to draw.
    pub fn let_go_of_picture(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(old) = self.picture.take() {
            cx.drop_image(old, Some(window));
        }
    }

    /// The picture of the water now, made when it moves; the one that was held goes back to the window's atlas.
    fn water(&mut self, dark: bool, room_width: f32, side: f32, window: &mut Window, cx: &mut App) -> Option<Arc<RenderImage>> {
        let wave = self.wave.as_ref().filter(|wave| wave.is_moving())?;
        let keep = kept_across(wave.across, room_width, side);
        let buffer = image::RgbaImage::from_raw(wave.across as u32, wave.down as u32, wave.bgra(dark, &keep))?;
        let image = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
        self.let_go_of_picture(window, cx);
        self.picture = Some(image.clone());
        Some(image)
    }

    /// Paints what the hand raised, over the margins only: the water as one picture clipped to each margin, the grains, the morsel and the points of light as small quads.
    pub fn paint(&mut self, bounds: Bounds<Pixels>, room: (f32, f32), theme: &Theme, window: &mut Window, cx: &mut App) {
        let margins = Margins::of(room, COLUMN);
        if margins.side <= 0.0 {
            return;
        }
        let dark = theme.appearance == Appearance::Dark;
        let k = scale::factor();
        let at = |x: f32, y: f32, w: f32, h: f32| Bounds::new(point(bounds.origin.x + px(x * k), bounds.origin.y + px(y * k)), size(px(w * k), px(h * k)));
        let sides = [(0.0, margins.side), (room.0 - margins.side, margins.side)];
        if let Some(image) = self.water(dark, room.0, margins.side, window, cx) {
            for (from, width) in sides {
                let _ = window.paint_image(at(from, 0.0, width, room.1), at(0.0, 0.0, room.0, room.1), Corners::all(px(0.0)), image.clone(), 0, false);
            }
        } else if self.wave.as_ref().is_some_and(|wave| !wave.is_moving()) {
            self.let_go_of_picture(window, cx);
        }
        let ink = |r: f32, g: f32, b: f32, a: f32| -> Hsla { Rgba { r, g, b, a: a.clamp(0.0, 1.0) }.into() };
        // What is drawn round a point near the reading column is cut at the margin's edge: nothing of the hand is painted over the words.
        let clip_of = |x: f32| -> ContentMask<Pixels> {
            let (from, width) = if x < room.0 / 2.0 { sides[0] } else { sides[1] };
            ContentMask { bounds: at(from, 0.0, width, room.1) }
        };
        // The ring of a press is there in the first frame: the water raises its own ring in a moment, and a hand that is not answered at once is a hand that is not answered.
        let (ring_r, ring_g, ring_b) = if dark { (0.90, 0.94, 1.0) } else { (0.20, 0.36, 0.50) };
        for ring in &self.rings {
            let t = (ring.age / RING_LIFE).clamp(0.0, 1.0);
            let reach = 5.0 + RING_REACH * (1.0 - (1.0 - t) * (1.0 - t));
            let alpha = 0.55 * (1.0 - t).powf(1.3);
            window.with_content_mask(Some(clip_of(ring.x)), |window| {
                window.paint_quad(fill(at(ring.x - reach, ring.y - reach, reach * 2.0, reach * 2.0), ink(ring_r, ring_g, ring_b, 0.0)).border_widths(px(RING_LINE * k)).border_color(ink(ring_r, ring_g, ring_b, alpha)).corner_radii(Corners::all(px(reach * k))));
            });
        }
        match self.kind {
            Some(PointerAnswer::Grains) => {
                let sand = if dark { (0.93, 0.88, 0.76) } else { (0.52, 0.40, 0.26) };
                for grain in &self.grains.live {
                    if margins.holds(grain.x, grain.y) {
                        window.paint_quad(fill(at(grain.x - 1.5, grain.y - 1.5, 3.0, 3.0), ink(sand.0, sand.1, sand.2, 0.9)));
                    }
                }
                // The heap is one soft shape for each margin and not a row of bars: bars that are a few points wide show a seam where two meet, and sand does not lie in steps. It thins out over the last
                // points before the reading column as the water does, so that it does not end in a wall where the margin does.
                let column = room.0 / HEAP_COLUMNS as f32;
                let keep = kept_across(HEAP_COLUMNS, room.0, margins.side);
                let corner = |x: f32, y: f32| point(bounds.origin.x + px(x * k), bounds.origin.y + px(y * k));
                // The profile that is drawn is the heap's own, smoothed over five columns: a heap of sand is round on top and its edge is no ruled line (the heap itself stays as the grains made it).
                let profile = self.grains.profile();
                for (from, width) in sides {
                    let first = (from / column).ceil() as usize;
                    let last = (((from + width) / column).floor() as usize).min(HEAP_COLUMNS);
                    if first >= last || (first..last).all(|index| profile[index] * keep[index] < 0.5) {
                        continue;
                    }
                    let mut path = PathBuilder::fill();
                    path.move_to(corner(first as f32 * column, room.1));
                    for index in first..last {
                        path.line_to(corner((index as f32 + 0.5) * column, room.1 - profile[index] * keep[index]));
                    }
                    path.line_to(corner(last as f32 * column, room.1));
                    path.close();
                    // The top of the heap is the faintest part of it and the foot the strongest, so that the heap has no hard lid.
                    if let Ok(built) = path.build() {
                        window.paint_path(built, linear_gradient(180.0, linear_color_stop(ink(sand.0, sand.1, sand.2, 0.10), 0.0), linear_color_stop(ink(sand.0, sand.1, sand.2, 0.60), 1.0)));
                    }
                }
            }
            Some(PointerAnswer::Lure) => {
                if let Some(morsel) = self.morsel {
                    let sink = morsel.age / MORSEL_LIFE;
                    let alpha = (1.0 - sink).powf(1.4);
                    let (r, g, b) = if dark { (0.98, 0.84, 0.55) } else { (0.62, 0.36, 0.12) };
                    // A faint ring of light that goes in the first half second, so that the place of the drop is found by the eye before the crumb is.
                    let halo = (1.0 - morsel.age / 0.6).clamp(0.0, 1.0);
                    if halo > 0.0 {
                        let reach = 9.0 + 9.0 * (1.0 - halo);
                        window.with_content_mask(Some(clip_of(morsel.x)), |window| {
                            window.paint_quad(fill(at(morsel.x - reach, morsel.y - reach, reach * 2.0, reach * 2.0), ink(r, g, b, 0.0)).border_widths(px(1.0 * k)).border_color(ink(r, g, b, 0.45 * halo)).corner_radii(Corners::all(px(reach * k))));
                        });
                    }
                    window.paint_quad(fill(at(morsel.x - 3.5, morsel.y - 3.5 + sink * 10.0, 7.0, 7.0), ink(r, g, b, alpha)).corner_radii(Corners::all(px(3.5 * k))));
                }
            }
            Some(PointerAnswer::Sparkle) => {
                let (r, g, b) = if dark { (1.0, 0.96, 0.82) } else { (0.78, 0.52, 0.08) };
                for spark in &self.sparks {
                    let life = (1.0 - spark.age / spark.life).clamp(0.0, 1.0);
                    let alpha = life * life * 0.95;
                    let reach = spark.size * 3.6 * (0.55 + 0.45 * life);
                    // A soft glow under a four-pointed star: the glow is what is seen from the side of the eye, the arms what is seen when it is looked at. It is a few round layers, each a little smaller than the
                    // one under it and every step too faint to be found, so that its edge is a fall and not a rim (one disc of one tone was seen as a grey puck under every point).
                    for layer in 0..GLOW_LAYERS {
                        let glow = spark.size * 2.8 * (1.0 - layer as f32 / GLOW_LAYERS as f32 * 0.8);
                        window.paint_quad(fill(at(spark.x - glow, spark.y - glow, glow * 2.0, glow * 2.0), ink(r, g, b, 0.026 * life)).corner_radii(Corners::all(px(glow * k))));
                    }
                    window.paint_quad(fill(at(spark.x - reach / 2.0, spark.y - 0.6, reach, 1.2), ink(r, g, b, alpha)));
                    window.paint_quad(fill(at(spark.x - 0.6, spark.y - reach / 2.0, 1.2, reach), ink(r, g, b, alpha)));
                    window.paint_quad(fill(at(spark.x - spark.size / 3.0, spark.y - spark.size / 3.0, spark.size / 1.5, spark.size / 1.5), ink(r, g, b, alpha)).corner_radii(Corners::all(px(spark.size * k))));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "scene_answer_tests.rs"]
mod tests;
