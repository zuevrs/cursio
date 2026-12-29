//! The cursor kit of a pane (`build68_cursor_kit`, the first question of `research18_tern_all_versions`, way A): the shape of the cursor, how it
//! blinks and how it fades. `element.rs` paints a frame and asks this file what to paint; everything that is arithmetic is here, so that the
//! numbers are pinned by tests that need no window.
//!
//! Three keys of `[terminal]` are behind it: `cursor_shape` (what is drawn: what the program asks for, or one shape that stays), `cursor_blink`
//! and `cursor_fade`; a fourth, `cursor_trail` (off unless it is asked for, `build186`, l3), lets a cursor that jumped leave a short trail of fading
//! cells (`trail.rs`), in the look that `cursor_trail_style` names (the cells, or a named look drawn as shapes: `effect.rs`); a fifth, `cursor_glow` (off unless it is asked for, b2511), puts a soft light in the cursor's own colour behind a cursor that is
//! drawn solid and brightens it for a moment when the keyboard comes to the pane (`glow.rs`); a sixth, `cursor_glide` (off unless it is asked for), lets a cursor that moves go from its cell to the next on the window's own ease and not stand
//! on one and then on the other (`glide.rs`). A pulse is not in the kit (the study's way B).
//!
//! The blink asks for a frame the way the field of glyphs behind an empty Thread does (`chat_ui/glyph_field/rhythm.rs`): ONE task sleeps until the cursor's
//! next change and asks for the frame that draws it, and the frame sets the next task. While the cursor does not blink (the setting says no, the
//! pane has not the keyboard, the window is not in front, motion is off, the cursor is hidden or drawn as an outline) no task is asleep and
//! nothing asks for anything.

use crate::cursor_kit::effect::TrailDuration as _;
use crate::config::{CursorBlink, CursorShapeSetting, TerminalConfig, TrailStyle};
use crate::design::motion::{self, Curve, Move};
use crate::view::TerminalView;
use crate::widgets;
use alacritty_terminal::vte::ansi::CursorShape;
use gpui_kit::{App, BorderStyle, BoxShadow, Bounds, Context, Corners, Hsla, Pixels, Task, Window, fill, outline, point, px, quad, size};
use std::time::{Duration, Instant};

pub mod demo;
pub mod effect;
pub mod glide;
pub mod glow;
pub mod ink;
pub mod trail;

/// The keys of `[terminal]` that are about the cursor, as the window hands them to each pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keys {
    pub shape: CursorShapeSetting,
    pub blink: CursorBlink,
    /// Whether a blink fades. It does nothing while the cursor does not blink.
    pub fade: bool,
    /// How long a blinking cursor is lit, and then dark (`cursor_blink_speed`, `cursor_blink_interval`): `HALF` unless the config says otherwise.
    pub half: Duration,
    /// Whether a cursor that jumped leaves a short trail (`cursor_trail`): off unless the file says on.
    pub trail: bool,
    /// The look of that trail (`cursor_trail_style`): the cells, which is how it always was, unless the file names another.
    pub style: TrailStyle,
    /// Whether a cursor that is drawn solid has a glow behind it, which brightens when the keyboard comes to the pane (`cursor_glow`): off unless the file says on.
    pub glow: bool,
    /// Whether a cursor that moves goes from its cell to the next on the window's own ease (`cursor_glide`): off unless the file says on.
    pub glide: bool,
}

impl Keys {
    /// What the config says.
    pub fn of(config: &TerminalConfig) -> Keys {
        Keys {
            shape: config.cursor_shape,
            blink: config.cursor_blink,
            fade: config.cursor_fade,
            half: Duration::from_millis(u64::from(config.blink_half_ms())),
            trail: config.cursor_trail,
            style: config.cursor_trail_style,
            glow: config.cursor_glow,
            glide: config.cursor_glide,
        }
    }
}

impl Default for Keys {
    /// What a config that says nothing says: the program's shape, no blink, and a fade for the day that one is asked for.
    fn default() -> Keys {
        Keys::of(&TerminalConfig::default())
    }
}

/// The forms that the cursor is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// The whole cell.
    Block,
    /// The whole cell with soft corners.
    Rounded,
    /// A thin line down the left of the cell, where the next letter goes.
    Bar,
    /// A thin line along the foot of the cell.
    Underline,
}

/// What is drawn for the cursor: a form, filled or as an outline (the outline is what a pane that has not the keyboard keeps).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paint {
    pub form: Form,
    pub hollow: bool,
}

impl Paint {
    /// Whether the cursor fills the cell under its glyph: the glyph is then drawn again in the colour of the text of the cursor, which is what
    /// can be read on it. An outline never does.
    pub fn fills_cell(self) -> bool {
        matches!(self.form, Form::Block | Form::Rounded) && !self.hollow
    }
}

/// What to draw for a cursor that the program asked for in the shape `asked`, when the setting is `setting` and the pane has the keyboard or
/// has not (`focused`). None draws nothing: a program that hides the cursor (a screen of its own draws its own) is believed, whatever the setting.
///
/// `auto` is what the panes have always done: the shape the program asked for, with the block of a pane that has lost the keyboard as an
/// outline; a bar or an underline is left as it is. A shape that is set wins over what the program asks, and a pane that has lost the keyboard
/// keeps an outline of that shape, whichever it is.
pub fn shape_to_paint(asked: CursorShape, setting: CursorShapeSetting, focused: bool) -> Option<Paint> {
    let paint = |form, hollow| Some(Paint { form, hollow });
    match (asked, setting) {
        (CursorShape::Hidden, _) => None,
        (CursorShape::Block, CursorShapeSetting::Auto) => paint(Form::Block, !focused),
        (CursorShape::HollowBlock, CursorShapeSetting::Auto) => paint(Form::Block, true),
        (CursorShape::Underline, CursorShapeSetting::Auto) => paint(Form::Underline, false),
        (CursorShape::Beam, CursorShapeSetting::Auto) => paint(Form::Bar, false),
        (_, CursorShapeSetting::Block) => paint(Form::Block, !focused),
        (_, CursorShapeSetting::Rounded) => paint(Form::Rounded, !focused),
        (_, CursorShapeSetting::Bar) => paint(Form::Bar, !focused),
        (_, CursorShapeSetting::Underline) => paint(Form::Underline, !focused),
    }
}

/// How thick a bar and an underline are, in points: what the panes have always drawn, and what Tern draws.
pub const THIN: f32 = 2.0;

/// The most of the cell's width that a corner of the soft block takes (b331): a fifth. Two corners then take two fifths of the top edge and
/// the other three fifths stay straight, so the block is a block with soft corners. Tern's own are wider (0.4 of the width across), but a
/// quad of ours has ONE radius for a corner, and the radius that has Tern's area is 3.7 points on a cell of 8 by 17: nearly half the
/// width, where the two corners meet and the block is a capsule.
pub const CORNER_MOST: f32 = 0.2;

/// The corners of the soft block, in points, for a cell of `cell_w` by `cell_h`. Tern rounds its block `40% / 25%`: a corner 0.4 of the width
/// across and a quarter of the height down. A quad of ours has one radius for a corner, so it takes the one that has the same area in the corner
/// as those two (their geometric mean), which for a cell of 8 by 17 is 3.7 against Tern's 3.2 by 4.3, and never more than `CORNER_MOST` of the
/// width (1.6 on that cell): past it the sides of a cell that is narrow beside its height are two arcs and the block reads as a capsule.
pub fn soft_radius(cell_w: f32, cell_h: f32) -> f32 {
    (0.4 * cell_w * 0.25 * cell_h).sqrt().min(cell_w * CORNER_MOST)
}

/// The part of `cell` that a form covers.
pub fn covers(form: Form, cell: Bounds<Pixels>) -> Bounds<Pixels> {
    match form {
        Form::Block | Form::Rounded => cell,
        Form::Bar => Bounds::new(cell.origin, size(px(THIN), cell.size.height)),
        Form::Underline => Bounds::new(point(cell.origin.x, cell.origin.y + cell.size.height - px(THIN)), size(cell.size.width, px(THIN))),
    }
}

/// One frame of the cursor, laid out: what `element.rs` has this file draw, before and after the text.
#[derive(Clone, Copy, Debug)]
pub struct Drawn {
    pub paint: Paint,
    /// The cell that the cursor is on (two cells for a wide character).
    pub cell: Bounds<Pixels>,
    /// The corner of a soft block; nothing for the other forms.
    pub radius: Pixels,
    /// The ink, with the opacity of this moment of the blink in it: none at all while the cursor is dark.
    pub color: Hsla,
    /// The glow behind the cursor (`cursor_glow`): none unless the key is on and the keyboard is in the pane.
    pub glow: Option<glow::Shine>,
}

impl Drawn {
    /// The glow of a cursor that is drawn solid goes first, over the page; a filled block goes under the text, which is drawn again over it in the colour of the cursor's text.
    pub fn paint_under(&self, window: &mut Window) {
        if let Some(shine) = self.glow.filter(|_| !self.paint.hollow && !self.is_dark()) {
            self.paint_glow(shine, window);
        }
        if self.paint.fills_cell() && !self.is_dark() {
            window.paint_quad(match self.paint.form {
                Form::Rounded => quad(self.cell, self.radius, self.color, 0.0, gpui_kit::transparent_black(), BorderStyle::Solid),
                _ => fill(self.cell, self.color),
            });
        }
    }

    /// The rest goes over the text: an outline, a bar, an underline. (The glyph of a filled block is the caller's, and goes after this.)
    pub fn paint_over(&self, window: &mut Window) {
        if self.is_dark() {
            return;
        }
        let area = covers(self.paint.form, self.cell);
        if self.paint.hollow {
            // A plain outline is the quad that `outline` draws; a soft one keeps the corner.
            window.paint_quad(match self.paint.form {
                Form::Rounded => quad(area, self.radius, gpui_kit::transparent_black(), 1.0, self.color, BorderStyle::Solid),
                _ => outline(area, self.color, BorderStyle::Solid),
            });
        } else if !self.paint.fills_cell() {
            window.paint_quad(fill(area, self.color));
        }
    }

    /// Whether the blink is at its dark: there is nothing of the cursor to draw (the text under a block is the text's own).
    fn is_dark(&self) -> bool {
        self.color.a <= 0.0
    }

    /// The glow: the window's own drop shadow of the part of the cell that the form covers (so no shader of ours), in the cursor's colour with the opacity of this moment of the blink in it,
    /// blurred by `shine.blur` and grown by `shine.spread`. It lies over the page and under the text, so nothing that is written is dimmed by it.
    fn paint_glow(&self, shine: glow::Shine, window: &mut Window) {
        let area = covers(self.paint.form, self.cell);
        let color = Hsla { a: self.color.a * shine.strength, ..self.color };
        let shadow = BoxShadow { color, offset: point(px(0.0), px(0.0)), blur_radius: px(shine.blur), spread_radius: px(shine.spread), inset: false };
        // The window puts what it draws in order by the box that each thing was given, and the box of a shadow is the rectangle it comes from and not the light round it: a thing that
        // was drawn before and lies only in that light (a run of coloured cells beside the cursor) is drawn over the glow, which then stands cut where that thing is. In a layer as large
        // as the whole reach of the light the glow is over everything that was drawn under it, and under the text, which is drawn after it.
        let reach = px(shine.reach());
        window.paint_layer(area.dilate(reach), |window| window.paint_drop_shadows(area, Corners::all(self.radius), &[shadow]));
        #[cfg(all(test, feature = "offscreen"))]
        GLOWED.with(|last| *last.borrow_mut() = Some(Glowed { area, radius: self.radius, color, blur: shine.blur, spread: shine.spread, reach }));
    }
}

/// What `Drawn::paint_glow` was given, for the tests of the window: the test platform keeps a record of the quads that were painted and none of a shadow.
#[cfg(all(test, feature = "offscreen"))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Glowed {
    pub area: Bounds<Pixels>,
    pub radius: Pixels,
    pub color: Hsla,
    pub blur: f32,
    pub spread: f32,
    /// How far past `area` the layer that the glow was painted in reaches.
    pub reach: Pixels,
}

#[cfg(all(test, feature = "offscreen"))]
std::thread_local! {
    /// The last glow that a frame painted on this thread (a window is one thread), until a test takes it.
    static GLOWED: std::cell::RefCell<Option<Glowed>> = const { std::cell::RefCell::new(None) };
}

/// What was painted as a glow since the last look, and forgotten: none where no frame painted one.
#[cfg(all(test, feature = "offscreen"))]
pub(crate) fn take_glowed() -> Option<Glowed> {
    GLOWED.with(|last| last.borrow_mut().take())
}

/// The whole period of the blink at the usual speed, there and back: a second and 60 thousandths, the caret of Tern's editor (`sf-blink 1.06s`). A
/// cursor is lit for half of it and dark for the other half. The tests pin it, and `HALF` is what `cursor_blink_speed = "normal"` is to the millisecond.
#[cfg(test)]
pub const PERIOD: Duration = Duration::from_millis(1060);

/// Half a period at the usual speed: how long the cursor is dark, and how long it is lit again, once it blinks. `cursor_blink_speed` and
/// `cursor_blink_interval` change it (`Keys::half`), and the functions below that end in `_by` take the half they are to count in.
pub const HALF: Duration = Duration::from_millis(530);

/// A half that is never nothing: the arithmetic below divides by it.
fn held(half: Duration) -> Duration {
    half.max(Duration::from_millis(1))
}

/// Whether a cursor of the setting `setting` blinks when the program asks for a blinking one (`asked`) or a steady one.
pub fn blinks(setting: CursorBlink, asked: bool) -> bool {
    match setting {
        CursorBlink::Off => false,
        CursorBlink::On => true,
        CursorBlink::Auto => asked,
    }
}

/// Whether a cursor that blinks is lit `since` the moment it was last made solid (a key, a paste, a move of the cursor, or the blink's own
/// beginning). It is solid for a whole period first, so that a person who types never sees it go while the keys come; then it goes dark for half a
/// period, is lit for half, and so on.
pub fn is_lit_by(half: Duration, since: Duration) -> bool {
    let half = held(half);
    match since.checked_sub(half * 2) {
        None => true,
        Some(after) => (after.as_nanos() / half.as_nanos()) % 2 == 1,
    }
}

/// `is_lit_by` at the usual speed.
#[cfg(test)]
pub fn is_lit(since: Duration) -> bool {
    is_lit_by(HALF, since)
}

/// How long it is from `since` to the next time that `is_lit_by` changes: the time that the next frame is asked for.
pub fn next_edge_by(half: Duration, since: Duration) -> Duration {
    let half = held(half);
    match since.checked_sub(half * 2) {
        None => half * 2 - since,
        Some(after) => half - Duration::from_nanos((after.as_nanos() % half.as_nanos()) as u64),
    }
}

/// `next_edge_by` at the usual speed.
#[cfg(test)]
pub fn next_edge(since: Duration) -> Duration {
    next_edge_by(HALF, since)
}

/// How the cursor comes back when it fades: Tern's smooth blink brings it in over a tenth of a second (`opacity 0.1s`), which is what the window's
/// own `COME` is (100 ms on the cubic that things arrive on).
pub const FADE_IN: Move = Move::COME;

/// How the cursor goes when it fades: over a quarter of a second (Tern's `opacity 0.25s`, the window's `DRAWER` time), on the same curve. Tern's own
/// curve is `cubic-bezier(0.2, 0.7, 0.2, 1)`, and the window's `OUT_CUBIC` is the nearest it has, so the kit invents none.
pub const FADE_OUT: Move = Move { time: motion::DRAWER, curve: Curve::OUT_CUBIC };

/// How often a frame is asked for while the cursor is easing: one in a frame of a 60 Hz screen, which shows a step of the ease at each. A cursor
/// that is not easing asks for none.
pub const FRAME: Duration = Duration::from_millis(16);

/// Where `since` is in the blink, once it blinks: the time since the last edge, and whether that edge brought the cursor back (`true`) or took it
/// away. None while the cursor is in its first, solid period.
fn last_edge_by(half: Duration, since: Duration) -> Option<(Duration, bool)> {
    let half = held(half);
    let after = since.checked_sub(half * 2)?;
    let into = Duration::from_nanos((after.as_nanos() % half.as_nanos()) as u64);
    Some((into, (after.as_nanos() / half.as_nanos()) % 2 == 1))
}

/// `last_edge_by` at the usual speed.
#[cfg(test)]
fn last_edge(since: Duration) -> Option<(Duration, bool)> {
    last_edge_by(HALF, since)
}

/// How long the fade's two eases (in, out) last in a blink of this half. From the usual half up they are what they always were; in a quicker blink
/// they are shorter in the same proportion, so that an ease is over before the next edge whatever the speed.
fn eases(half: Duration) -> (Duration, Duration) {
    if half >= HALF {
        return (FADE_IN.time, FADE_OUT.time);
    }
    let share = half.as_secs_f64() / HALF.as_secs_f64();
    (FADE_IN.time.mul_f64(share), FADE_OUT.time.mul_f64(share))
}

/// How much of a cursor that fades is drawn `since` it was last made solid: all of it for a period; then it eases out over `FADE_OUT` after the
/// edge that takes it away and stays dark for the rest of the half; it eases in over `FADE_IN` after the edge that brings it back and stays lit.
/// An ease ends exactly at 0 or at 1, so that a cursor never rests half drawn.
pub fn alpha_at_by(half: Duration, since: Duration) -> f32 {
    let (ease_in, ease_out) = eases(held(half));
    match last_edge_by(half, since) {
        None => 1.0,
        Some((into, true)) => FADE_IN.curve.at(into.as_secs_f32() / ease_in.as_secs_f32()),
        Some((into, false)) => 1.0 - FADE_OUT.curve.at(into.as_secs_f32() / ease_out.as_secs_f32()),
    }
}

/// `alpha_at_by` at the usual speed.
#[cfg(test)]
pub fn alpha_at(since: Duration) -> f32 {
    alpha_at_by(HALF, since)
}

/// How long it is from `since` to the next frame of a cursor that fades. While one of the two eases runs, frames are asked for at the steps of
/// `FRAME` counted from the edge that began it, and at its end, so that the last frame is the whole 1 or the whole 0; between the eases the wait is
/// to the first step after the next edge (nothing is drawn differently at the edge itself, so no frame is asked for there).
///
/// The steps are fixed by the edge, never by the time of the frame that asks: a frame that the window draws for another reason (output, a mouse, a
/// spinner elsewhere) asks for the same next time as the one before it, so it moves no timer and adds no frame.
pub fn next_frame_by(half: Duration, since: Duration) -> Duration {
    let half = held(half);
    let Some((into, back)) = last_edge_by(half, since) else { return half * 2 + FRAME - since };
    let (ease_in, ease_out) = eases(half);
    let ease = if back { ease_in } else { ease_out };
    if into >= ease {
        return half - into + FRAME;
    }
    let steps = into.as_nanos() / FRAME.as_nanos() + 1;
    let step = Duration::from_nanos((steps * FRAME.as_nanos()) as u64);
    step.min(ease) - into
}

/// `next_frame_by` at the usual speed.
#[cfg(test)]
pub fn next_frame(since: Duration) -> Duration {
    next_frame_by(HALF, since)
}

/// What a frame of the blink draws, and what asks for the next one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    /// How much of the cursor is drawn: all of it, none, or (while it fades) some.
    pub alpha: f32,
    pub next: Next,
}

/// What asks for the frame after this one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// A frame this long from now.
    After(Duration),
    /// Nothing: the cursor does not blink now, and what lets it blink again is a frame of the window's own, which asks again.
    Nothing,
}

/// The beat `since` the cursor was last made solid, when it may blink (`blinking`) and whether it fades (`fade`: the key does nothing for a cursor
/// that does not blink).
pub fn beat_by(half: Duration, blinking: bool, fade: bool, since: Duration) -> Beat {
    if !blinking {
        return Beat { alpha: 1.0, next: Next::Nothing };
    }
    if fade {
        return Beat { alpha: alpha_at_by(half, since), next: Next::After(next_frame_by(half, since)) };
    }
    Beat { alpha: if is_lit_by(half, since) { 1.0 } else { 0.0 }, next: Next::After(next_edge_by(half, since)) }
}

/// `beat_by` at the usual speed.
#[cfg(test)]
pub fn beat(blinking: bool, fade: bool, since: Duration) -> Beat {
    beat_by(HALF, blinking, fade, since)
}

/// What time it is for the blink: the executor's clock, the one that the task's timer sleeps by, so that a frame that a task asked for never reads
/// a time before the one it was set for (two clocks, one for the sleep and one for the reading, would make a task wake a hair early and ask again).
/// In a test it is the executor's virtual clock, which a test steps by hand. In a scripted run that steps motion by hand (`CURSIO_MOTION=step`)
/// it is the motion clock that `tick` steps (`widgets::now`) and no task is made: each `tick` draws a frame.
pub fn clock(cx: &App) -> Instant {
    if widgets::step_mode() { widgets::now() } else { cx.background_executor().now() }
}

/// What a frame of the pane knows that the blink needs.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    /// The cell of the screen that the cursor is on.
    pub cell: (usize, usize),
    /// Whether the program asked for a blinking cursor.
    pub asked_blinking: bool,
    /// Whether the cursor is drawn as an outline (the pane has not the keyboard): an outline stands still.
    pub hollow: bool,
    /// Whether this pane has the keyboard, and whether the window is the one in front.
    pub keyboard_here: bool,
    pub in_front: bool,
    /// Whether the program has a screen of its own (the alternate screen: an editor, a pager, a monitor). It draws all of it and moves the cursor about it as it likes, so the
    /// cursor shows no glide there, nor in the frame that the program comes to that screen or leaves it.
    pub own_screen: bool,
    /// How many rows the pane is scrolled back into its history. A pane that is scrolled carries its cursor with its text, and that is no move of the cursor: it shows no glide.
    pub scrolled: usize,
}

/// A trail that is fading: the cells the cursor crossed, the two cells it jumped between, the look it was given, and when it jumped.
#[derive(Clone, Debug)]
struct Lit {
    cells: Vec<trail::Cell>,
    from: (usize, usize),
    to: (usize, usize),
    style: TrailStyle,
    began: Instant,
}

/// A jump whose trail is a named look and still to be seen: what `effect::pieces` turns into shapes (`Cursor::jump_at`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jump {
    pub style: TrailStyle,
    /// The cell the cursor left and the one it came to, as (row, column).
    pub from: (usize, usize),
    pub to: (usize, usize),
    /// How long ago it jumped.
    pub age: Duration,
}

/// What a pane keeps for its cursor: the keys of the config, the blink's life, the trail that is fading, if one is, and the flash of the glow, if it is seen.
#[derive(Default)]
pub struct Cursor {
    pub keys: Keys,
    /// When the cursor was last made solid, which is where the blink counts from; none until the first frame that has a cursor.
    anchor: Option<Instant>,
    /// The cell that the last frame drew the cursor on: a cursor that is on another cell has moved, and is solid again.
    cell: Option<(usize, usize)>,
    /// Whether the last frame blinked: a blink that begins is solid for a period.
    running: bool,
    /// The trail of the last jump while it is still seen: none at rest, so a pane that has not jumped lately holds nothing and asks for nothing.
    trail: Option<Lit>,
    /// Whether the last frame that had a cursor had the keyboard in this pane with the window in front: a frame that has it when the one before had not is an arrival.
    here: bool,
    /// When the keyboard last came to the pane while a glow was wanted, which is where the flash of the glow counts from: none at rest, so a pane that has had no arrival lately holds nothing.
    flashed: Option<Instant>,
    /// The flight that the cursor is on while it glides (`cursor_glide`): none at rest, so a pane that has not moved lately holds nothing and asks for nothing.
    flight: Option<glide::Flight>,
    /// What the last frame that had a cursor said of the screen it was on: whether it was the program's own, and how far the pane was scrolled. A frame that says another
    /// is a screen that was redrawn, and a move of the cursor across it is not one that glides.
    screen: (bool, usize),
    /// The time of the clock that the task is asleep until, and the task: dropping it is how it is called off.
    asleep: Option<(Instant, Task<()>)>,
    /// How many times a task has woken to ask for a frame, for the tests that say that nothing else did.
    #[cfg(test)]
    wakes: u32,
}

impl Cursor {
    /// A key, or a paste, was heard at `now`: the cursor is solid for another period.
    pub fn touch(&mut self, now: Instant) {
        self.anchor = Some(now);
    }

    /// The cursor is not drawn in this frame (the program hid it, or it is scrolled out of view): nothing blinks, no trail is seen and no task sleeps.
    pub fn idle(&mut self) {
        self.cell = None;
        self.running = false;
        self.trail = None;
        self.flashed = None;
        self.flight = None;
        self.asleep = None;
    }

    /// The grid took another size in this frame (the size of the pane is being dragged, and the rows or the columns that it gained or lost carried the text, and the cursor on it, to other cells): the
    /// cursor did not jump, its text moved. The cell that the last frame drew it on is let go, so that this frame's is a cursor that came into view and leaves no trail (`leave_a_trail`) and no glide.
    pub fn text_moved(&mut self) {
        self.cell = None;
        self.flight = None;
    }

    /// How much of the cursor to draw in this frame (all of it, none, or some while it fades), and (as a side effect) the one task that will ask
    /// for the next frame: the blink's next change, the next step of a trail that is fading, the next step of the flash of the glow or the next step of a flight, whichever comes first.
    pub fn frame(&mut self, facts: Facts, cx: &mut Context<TerminalView>) -> f32 {
        let now = clock(cx);
        let blinking = widgets::moves() && facts.keyboard_here && facts.in_front && !facts.hollow && blinks(self.keys.blink, facts.asked_blinking);
        let from = self.cell.replace(facts.cell);
        let moved = from != Some(facts.cell);
        if moved || (blinking && !self.running) || self.anchor.is_none() {
            self.anchor = Some(now);
        }
        self.running = blinking;
        // A move that glides is shown by the glide, and the cells of a trail would draw it a second time: a trail is left by the jumps that the glide does not show.
        let flew = self.glide(from, moved, &facts, now);
        if moved && !flew {
            self.leave_a_trail(from, &facts, now);
        }
        self.arrive(&facts, now);
        let since = now.saturating_duration_since(self.anchor.unwrap_or(now));
        let beat = beat_by(self.keys.half, blinking, self.keys.fade, since);
        let blink_wait = match beat.next {
            Next::After(blink) => Some(blink),
            Next::Nothing => None,
        };
        let wait = [blink_wait, self.trail_wait(now), self.flash_wait(now), self.flight_wait(now)].into_iter().flatten().min();
        match wait {
            Some(wait) => {
                let due = now + wait;
                if self.asleep.as_ref().map(|(at, _)| *at) != Some(due) {
                    self.sleep_until(due, wait, cx);
                }
            }
            None => self.asleep = None,
        }
        beat.alpha
    }

    /// The cursor moved from `from` to where `facts` says it is now: if that is a jump, and a trail is wanted and can be seen, the cells it crossed
    /// are lit and begin to fade. A trail that is still fading is begun again by the new jump, never added to. No trail for a pane that has not the
    /// keyboard (its cursor is an outline that stands still), for a window that is not in front, where motion is not wanted, or for a cursor that
    /// had not been drawn before (`from` is none): that is a cursor that came into view, not one that jumped.
    fn leave_a_trail(&mut self, from: Option<(usize, usize)>, facts: &Facts, now: Instant) {
        let Some(from) = from else { return };
        if !self.keys.trail || !widgets::moves() || !facts.keyboard_here || !facts.in_front || facts.hollow || !trail::is_jump(from, facts.cell) {
            return;
        }
        let cells = trail::cells(from, facts.cell);
        if !cells.is_empty() {
            self.trail = Some(Lit { cells, from, to: facts.cell, style: self.keys.style, began: now });
        }
    }

    /// The cursor is on the cell that `facts` says in this frame, after `from` in the one before (`moved`: they differ): whether the move is one that glides, and sets the
    /// flight. A move that glides begins a flight from where the cursor is now, which is where the flight that it breaks off had brought it to (nothing is queued, and the
    /// cursor does not jump to a place it was not seen at). None of these glide: the cursor of a pane that has not the keyboard (an outline stands still), of a window that is
    /// not in front, a program's own screen and a screen that was redrawn (the program came to it, left it, or the pane was scrolled), where motion is not wanted or the key is
    /// off, a cursor that came into view (`from` is none), a move of more than `glide::MOST_ROWS` rows and a move to another row from far along its own (`glide::glides`); the flight that was on its way ends at once for each of them. Whether
    /// this move is a flight comes back, so that the trail does not draw it again.
    fn glide(&mut self, from: Option<(usize, usize)>, moved: bool, facts: &Facts, now: Instant) -> bool {
        let screen = (facts.own_screen, facts.scrolled);
        let redrawn = std::mem::replace(&mut self.screen, screen) != screen;
        let may = self.keys.glide && widgets::moves() && facts.keyboard_here && facts.in_front && !facts.hollow && !facts.own_screen;
        if !may || redrawn {
            self.flight = None;
            return false;
        }
        if !moved {
            return false;
        }
        match from.filter(|from| glide::glides(*from, facts.cell)) {
            Some(from) => {
                let here = self.flight.as_ref().map_or(glide::Spot::of(from), |flight| flight.at(now));
                self.flight = Some(glide::Flight::begin(here, facts.cell, now));
                true
            }
            None => {
                self.flight = None;
                false
            }
        }
    }

    /// How long it is to the next frame of the flight that is on its way, none when there is none. A flight that has run its time, or that the setting or the system's wish for
    /// less motion no longer allows, is let go here, so that a pane at rest holds nothing and asks for nothing.
    fn flight_wait(&mut self, now: Instant) -> Option<Duration> {
        let flight = self.flight.as_ref()?;
        let wait = if self.keys.glide && widgets::moves() { flight.next_frame(now) } else { None };
        if wait.is_none() {
            self.flight = None;
        }
        wait
    }

    /// Where the cursor is drawn in the frame at `now`, in cells, while it is on a flight (`glide::Flight::at`): none at rest, and none once the flight has run its time (the cursor
    /// is on its cell then, which is where the frame draws it), where the key is off, and where motion is not wanted.
    pub fn glide_at(&self, now: Instant) -> Option<glide::Spot> {
        let flight = self.flight.as_ref().filter(|flight| self.keys.glide && widgets::moves() && !flight.is_over(now))?;
        Some(flight.at(now))
    }

    /// How long it is to the next frame of the trail that is fading, none when there is none. A trail that has run out, or that the setting or the
    /// system's wish for less motion no longer allows, is let go here, so that a pane at rest holds nothing and asks for nothing.
    fn trail_wait(&mut self, now: Instant) -> Option<Duration> {
        let lit = self.trail.as_ref()?;
        let age = now.saturating_duration_since(lit.began);
        let wait = if self.keys.trail && widgets::moves() { trail::next_frame_within(lit.style.life(), age) } else { None };
        if wait.is_none() {
            self.trail = None;
        }
        wait
    }

    /// The cells of the trail that is fading, with how strong each is at `now` (`trail::alpha`, to be laid over the cursor's colour): none when
    /// there is no trail, the setting is off or motion is not wanted. The cells whose strength has run out are left out.
    pub fn trail_at(&self, now: Instant) -> Vec<(trail::Cell, f32)> {
        let Some(lit) = self.trail.as_ref().filter(|lit| self.keys.trail && widgets::moves() && lit.style == TrailStyle::Cells) else {
            return Vec::new();
        };
        let age = now.saturating_duration_since(lit.began);
        lit.cells.iter().map(|cell| (*cell, trail::alpha(cell.weight, age))).filter(|(_, alpha)| *alpha > 0.0).collect()
    }

    /// The jump that is fading in a named look, with how long ago it was: none when there is no trail, the setting is off, motion is not wanted, the look is the cells (which `trail_at` has)
    /// or the look has lived its life.
    pub fn jump_at(&self, now: Instant) -> Option<Jump> {
        let lit = self.trail.as_ref().filter(|lit| self.keys.trail && widgets::moves() && lit.style != TrailStyle::Cells)?;
        let age = now.saturating_duration_since(lit.began);
        (age < lit.style.life()).then_some(Jump { style: lit.style, from: lit.from, to: lit.to, age })
    }

    /// Whether the keyboard is in this pane in the frame that `facts` tells of: if it came in this one (the frame before had it not), and a glow is wanted that can be seen, the glow flashes.
    /// Every frame that has a cursor says whether the keyboard is here, whatever the key says, so that a glow that is turned on in a pane that already had the keyboard does not flash for
    /// it, and a program that hides its cursor and shows it again (the frames in between have none) does not flash at each showing. No flash for a cursor that is an outline (it has no light
    /// to brighten) or where motion is not wanted: the glow itself stays.
    fn arrive(&mut self, facts: &Facts, now: Instant) {
        let here = facts.keyboard_here && facts.in_front;
        let came = here && !self.here;
        self.here = here;
        if came && self.keys.glow && widgets::moves() && !facts.hollow {
            self.flashed = Some(now);
        }
    }

    /// How long it is to the next frame of the flash that is fading, none when there is none. A flash that has run out, or that the setting or the system's wish for less motion no longer
    /// allows, is let go here, so that a pane at rest holds nothing and asks for nothing.
    fn flash_wait(&mut self, now: Instant) -> Option<Duration> {
        let age = now.saturating_duration_since(self.flashed?);
        let wait = if self.keys.glow && widgets::moves() { glow::next_frame(age) } else { None };
        if wait.is_none() {
            self.flashed = None;
        }
        wait
    }

    /// The glow behind the cursor in the frame at `now` (`glow::shine`): none while the key is off, and none while the keyboard is not in the pane (a pane that lost it, or a window that is
    /// not in front, has no light). The flash is in it while it is seen and where motion is wanted.
    pub fn glow_at(&self, now: Instant) -> Option<glow::Shine> {
        if !self.keys.glow || !self.here {
            return None;
        }
        let age = self.flashed.filter(|_| widgets::moves()).map(|began| now.saturating_duration_since(began));
        Some(glow::shine(age))
    }

    /// Sets the one task: it sleeps `wait`, and then asks for a frame.
    fn sleep_until(&mut self, due: Instant, wait: Duration, cx: &mut Context<TerminalView>) {
        // A run that steps motion by hand draws a frame at each step, and a timer of the wall clock would be nobody's time there.
        if widgets::step_mode() {
            return;
        }
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| this.cursor.woke(cx));
        });
        self.asleep = Some((due, task));
    }

    /// The task's time has come. It is spent, and the frame it asks for sets the next one; a pane that is not drawn asks for nothing more, and the
    /// first frame of it that is drawn sets the task again.
    fn woke(&mut self, cx: &mut Context<TerminalView>) {
        self.asleep = None;
        #[cfg(test)]
        {
            self.wakes += 1;
        }
        cx.notify();
    }

    /// Whether a task is asleep: the proof that a cursor that must not blink has made no timer.
    #[cfg(test)]
    pub(crate) fn is_asleep(&self) -> bool {
        self.asleep.is_some()
    }

    /// How many frames the blink has asked for: the pane is told to draw for other reasons too (a scrollbar that fades, the terminal's own
    /// events), so a test that says what the blink asks for counts its own.
    #[cfg(test)]
    pub(crate) fn wakes(&self) -> u32 {
        self.wakes
    }

    /// Whether the cursor is on a flight: the proof that a cursor at rest holds none.
    #[cfg(test)]
    pub(crate) fn is_flying(&self) -> bool {
        self.flight.is_some()
    }
}

#[cfg(test)]
mod tests;
#[cfg(all(test, feature = "offscreen"))]
mod window_tests;
#[cfg(test)]
mod capsule_tests;
#[cfg(test)]
mod rex_blink_tests;
// The geometry of the short trail of a cursor that jumped (`build186`, l3), as data.
#[cfg(test)]
mod trail_tests;
// The numbers of the glow behind a cursor (`cursor_glow`, b2511), as data.
#[cfg(test)]
mod glow_tests;
// The ease and the flights of a cursor that glides (`cursor_glide`), as data.
#[cfg(test)]
mod glide_tests;
// The named looks of the cursor's trail (`cursor_trail_style`, b3458), as data.
#[cfg(test)]
mod effect_tests;
#[cfg(test)]
mod ink_tests;
