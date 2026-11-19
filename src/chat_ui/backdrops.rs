//! The backgrounds of an empty Thread besides the field of letters (b2636, the row `Empty Thread background`): Plain, Aurora, Dot grid and Dusk, and the LIST that holds all
//! five (`LIST`: for each its word in the file, its name in the row of Settings and how it is drawn), so that the row is made from the list and a background that a plugin adds later is
//! one line more in it. That side is NOT built: the setting is still a closed list of words (`config::ThreadBackground`), and a plugin's word would need it opened.
//!
//! The three that draw are made of the same few PIECES (`Piece`: a ramp of one ink down the card, a soft light, a dot) that a PLAN gives out of a SCENE (the look, the size of the room, the
//! field's clock, how awake the person is and where the pointer is), and ONE painter gives them to the window (`paint`). The plan is arithmetic, so the tests read it (`Plan::over`) as the
//! field's ground is read (`surface`), in every scheme, and the pictures that show the backgrounds are drawn from it. Nothing here is an image: a piece is a ramp, a blurred rectangle or a rounded one.
//!
//! THE INKS are the look's own: the colours of Projects (`Theme::project`, which are fitted to read on every surface) for the three that have a hue, and the text's own ink for the dots; no
//! colour is typed in this file. All of it is ink UNDER the words, so it is held to what the words need (`bearable`): the strongest a picture may be is the one under which the text, the dim
//! and the faint words of the Thread still read what the look lint asks of them (`FAINT_LEAST`, or what they read on the bare pane where that is less), at the place where it is strongest. A
//! scheme whose words bear little has a quieter picture, never an unreadable one. The share is of the look alone, never of the time or of the size of the pane, so a picture does not breathe.
//!
//! THE CLOCK is the field's (`rhythm`): they come over 0.4 s, are dissolved over 0.4 s by the first message, move only while the window is in front and this pane has the keyboard, rest after
//! twenty seconds without a key, the pointer or a scroll, and take `widgets::moves()` first: a window that asked for less motion and a scripted run draw the still picture (the moment 0,
//! no pointer), the same in every frame. Aurora is the one that drifts (a few points in a second at the most) and keeps where it was when the pane cannot move, so that it does not jump
//! back when the window goes behind another; Dusk never changes; the dots change with the pointer, which asks for a frame thirty times a second at the most while it goes over the
//! room (a frame is the Thread's whole render, and a hand reports itself ninety times a second).

use super::glyph_field::engine::{Moment, TICKS_A_SECOND};
use super::glyph_field::paint::MIN_WIDTH;
use super::glyph_field::rhythm::{self, Heard, Shown};
use super::glyph_field::surface::{Reach, reach, spread};
use super::{ChatView, pane};
use crate::config::ThreadBackground;
use crate::layout::Rect;
use crate::probe;
use crate::scale;
use crate::theme::{FAINT_LEAST, PROJECT_NAMES, Theme, contrast, over};
use crate::workspace::CARD_RADIUS;
use gpui_kit::{AnyElement, Bounds, BoxShadow, Context, Corners, Hsla, IntoElement, Pixels, Styled, WeakEntity, Window, canvas, fill, linear_color_stop, linear_gradient, point, px, size};
use std::f32::consts::TAU;
use std::rc::Rc;

/// The name that a scripted run knows the picture's box by (`probe`): it is there while a background of the list that draws is on the screen, and gone in the very frame that it is not.
pub const MARK: &str = "chat-backdrop";

/// How a background is drawn.
#[derive(Clone, Copy)]
pub enum Draw {
    /// The field of letters: its own ground, letters and rings (`glyph_field`).
    Field,
    /// Nothing: the plain ground.
    Nothing,
    /// Pieces out of a plan, which the painter of this file gives to the window. `follows` is whether the picture changes with the pointer, so that the pointer's going about over the
    /// room asks for frames (`Heard::pointed`).
    Pieces { plan: fn(&Scene) -> Plan, follows: bool },
}

/// One background of the list: what the row of Settings is made of, and what a plugin's later one is made of too.
pub struct Backdrop {
    /// The setting that picks it.
    pub setting: ThreadBackground,
    /// The word of the file for it (`thread_background = "aurora"`): the key of the entry.
    pub key: &'static str,
    /// What the row of Settings calls it.
    pub name: &'static str,
    /// How it is drawn.
    pub draw: Draw,
}

/// The backgrounds, in the order the row has them: the field of glyphs (the one a file that says nothing gets), the plain ground, and the three that are drawn here.
pub static LIST: [Backdrop; 5] = [
    Backdrop { setting: ThreadBackground::Glyphs, key: "glyphs", name: tr_const!("Glyphs"), draw: Draw::Field },
    Backdrop { setting: ThreadBackground::Off, key: "off", name: tr_const!("Plain"), draw: Draw::Nothing },
    Backdrop { setting: ThreadBackground::Aurora, key: "aurora", name: tr_const!("Aurora"), draw: Draw::Pieces { plan: aurora, follows: false } },
    Backdrop { setting: ThreadBackground::Dots, key: "dots", name: tr_const!("Dot grid"), draw: Draw::Pieces { plan: dots, follows: true } },
    Backdrop { setting: ThreadBackground::Dusk, key: "dusk", name: tr_const!("Dusk"), draw: Draw::Pieces { plan: dusk, follows: false } },
];

/// The entry of a setting: the list has one for each word the setting can be (a test holds it to that), the first where it does not.
pub fn of(setting: ThreadBackground) -> &'static Backdrop {
    LIST.iter().find(|entry| entry.setting == setting).unwrap_or(&LIST[0])
}

/// What a plan is made from.
#[derive(Clone, Copy)]
pub struct Scene {
    pub theme: Theme,
    /// The room's size in points.
    pub size: (f32, f32),
    /// The field's clock, in seconds: 0 for a picture that stands still.
    pub seconds: f32,
    /// How awake the person is, 0 to 1 (`Moment::lit`): the light of the field comes up while a hand is at the window and goes down before the rest.
    pub awake: f32,
    /// How much of the picture shows, 0 to 1: the arrival and the dissolving.
    pub fade: f32,
    /// Where the pointer is over the room, in points from its corner; none where it is out of it or the pane may not move.
    pub pointer: Option<(f32, f32)>,
}

/// One piece of a picture, in points from the room's corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    /// A ramp of one ink over the card the room stands in, from `top` of alpha at the card's top to `foot` at its foot.
    Ramp { ink: Hsla, top: f32, foot: f32 },
    /// A soft light: the rectangle `core` blurred by `blur` (the sigma of the gaussian). `ink.a` is what the rectangle is painted with and `peak` is what its middle comes to once blurred,
    /// which is what the settings of the ink speak of.
    Light { core: Rect, ink: Hsla, blur: f32, peak: f32 },
    /// A round dot, `ink.a` of alpha.
    Dot { at: (f32, f32), radius: f32, ink: Hsla },
}

/// What a picture is: its pieces, in the order they are painted, and the card they lie over (`on_card`).
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub size: (f32, f32),
    pub card: Rect,
    pub radius: f32,
    pub pieces: Vec<Piece>,
}

impl Plan {
    fn new(size: (f32, f32), pieces: Vec<Piece>) -> Plan {
        Plan { size, card: Rect::new(0.0, 0.0, size.0, size.1), radius: 0.0, pieces }
    }

    /// The same picture laid over the card that `reach` says the room stands in: a ramp runs from the top of the card to its foot, with the card's own corners (its line takes one point
    /// of the card's radius) where the card is more than the room at all, as the ground of the field does (`surface::Plan::on_card`).
    pub fn on_card(mut self, reach: Reach) -> Plan {
        self.card = Rect::new(-reach.left, -reach.top, self.size.0 + reach.left + reach.right, self.size.1 + reach.top + reach.bottom);
        self.radius = if reach == Reach::default() { 0.0 } else { CARD_RADIUS - 1.0 };
        self
    }

    /// What the point `x`, `y` of a room whose own tone is `ground` looks like once the pieces are on it, in the order they are painted. A dot has an edge of half a point.
    #[cfg(test)]
    pub fn over(&self, ground: Hsla, x: f32, y: f32) -> Hsla {
        self.pieces.iter().fold(ground, |under, piece| match *piece {
            Piece::Ramp { ink, top, foot } => {
                let share = ((y - self.card.y) / self.card.h.max(1.0)).clamp(0.0, 1.0);
                over(Hsla { a: top + (foot - top) * share, ..ink }, under)
            }
            Piece::Light { core, ink, blur, .. } => {
                let (middle_x, middle_y) = (core.x + core.w / 2.0, core.y + core.h / 2.0);
                over(Hsla { a: ink.a * spread(x - middle_x, core.w / 2.0, blur) * spread(y - middle_y, core.h / 2.0, blur), ..ink }, under)
            }
            Piece::Dot { at, radius, ink } => {
                let cover = (radius + 0.5 - (x - at.0).hypot(y - at.1)).clamp(0.0, 1.0);
                over(Hsla { a: ink.a * cover, ..ink }, under)
            }
        })
    }
}

/// 0 up to 1 along a curve with no slope at either end.
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The colour of a Project by its name, whole: the look's own hue, fitted to read on every surface.
fn hue(theme: &Theme, name: &str) -> Hsla {
    let at = PROJECT_NAMES.iter().position(|known| *known == name).unwrap_or(0);
    Hsla { a: 1.0, ..theme.project[at] }
}

/// What a word of `ink` (it may let some through, as the quiet words do) reads over `under`, as the web counts contrast.
fn reads(word: Hsla, under: Hsla) -> f32 {
    contrast(over(word, under), under)
}

/// How much of what a picture wants of its ink the words of the Thread bear, 1 down to 0 in twentieths: `places` are the inks that lie over one another at the worst places of the picture
/// (each with the alpha it is wanted at, at its strongest), and the share is the most of them under which the text, the dim and the faint words still read `FAINT_LEAST` over the pane with the
/// inks laid on it, or what they read on the bare pane where that is less (a word that is under it already is never made to read less).
fn bearable(theme: &Theme, places: &[Vec<Hsla>]) -> f32 {
    let ground = pane(*theme);
    let holds = |share: f32| {
        places.iter().all(|inks| {
            let under = inks.iter().fold(ground, |under, ink| over(Hsla { a: ink.a * share, ..*ink }, under));
            [theme.text, theme.text_dim, theme.text_faint].into_iter().all(|word| reads(word, under) + 0.01 >= reads(word, ground).min(FAINT_LEAST))
        })
    };
    (0..=20).map(|step| 1.0 - step as f32 * 0.05).find(|share| holds(*share)).unwrap_or(0.0)
}

/// One of the soft lights of Aurora: the swatch of the Project it takes, where its middle is at home and how far it drifts from there (shares of the room's width and height), the periods
/// of the drift along each axis in seconds and where in each it begins, the half of its rectangle (shares of the room) and the alpha it comes to at its middle once blurred.
struct Wanderer {
    hue: &'static str,
    home: (f32, f32),
    reach: (f32, f32),
    periods: (f32, f32),
    phase: (f32, f32),
    half: (f32, f32),
    peak: f32,
}

/// The three lights: teal at the top left, purple at the right, blue at the foot. Their homes and the room they drift in (`home` less and plus `reach`) never meet: the nearest two are a
/// quarter of the room's height apart, so that where one is at its peak the others are at two fifths of theirs or less (`OVERLAP`; a test holds it over the whole of their way).
const WANDERERS: [Wanderer; 3] = [
    Wanderer { hue: "teal", home: (0.24, 0.30), reach: (0.10, 0.07), periods: (97.0, 131.0), phase: (0.0, 1.3), half: (0.12, 0.10), peak: 0.10 },
    Wanderer { hue: "blue", home: (0.52, 0.74), reach: (0.12, 0.05), periods: (139.0, 103.0), phase: (4.0, 2.6), half: (0.14, 0.08), peak: 0.08 },
    Wanderer { hue: "purple", home: (0.76, 0.36), reach: (0.09, 0.07), periods: (113.0, 89.0), phase: (2.1, 0.4), half: (0.12, 0.10), peak: 0.09 },
];

/// How much of its peak another light may have at the place where one is at its own, as a share: what `bearable` is asked about, and what the test over the whole of their way holds the
/// lights to.
pub const OVERLAP: f32 = 0.4;

/// The blur of a light, as a share of the room's width and at most and at least so many points: a wide room's light is wider, not taller.
const AURORA_BLUR: f32 = 0.10;
const AURORA_BLUR_LEAST: f32 = 48.0;
const AURORA_BLUR_MOST: f32 = 150.0;

/// Aurora: three soft lights of the look's own hues that drift very slowly (a period of one and a half to two and a half minutes), so that the colour behind the room is never the same
/// and never seen to move.
fn aurora(scene: &Scene) -> Plan {
    let (width, height) = scene.size;
    let theme = &scene.theme;
    let blur = (AURORA_BLUR * width).clamp(AURORA_BLUR_LEAST, AURORA_BLUR_MOST);
    let places: Vec<Vec<Hsla>> = (0..WANDERERS.len())
        .map(|strong| {
            WANDERERS
                .iter()
                .enumerate()
                .map(|(at, light)| Hsla { a: if at == strong { light.peak } else { light.peak * OVERLAP }, ..hue(theme, light.hue) })
                .collect()
        })
        .collect();
    let strength = bearable(theme, &places) * scene.fade;
    let pieces = WANDERERS
        .iter()
        .map(|light| {
            let x = width * (light.home.0 + light.reach.0 * (TAU * scene.seconds / light.periods.0 + light.phase.0).sin());
            let y = height * (light.home.1 + light.reach.1 * (TAU * scene.seconds / light.periods.1 + light.phase.1).sin());
            let (half_w, half_h) = (light.half.0 * width, light.half.1 * height);
            let core = Rect::new(x - half_w, y - half_h, 2.0 * half_w, 2.0 * half_h);
            // The rectangle is fainter at its middle than it is painted (it is not wider than a blur or two), so it is painted with what makes its middle `peak`.
            let middle = spread(0.0, half_w, blur) * spread(0.0, half_h, blur);
            let peak = light.peak * strength;
            Piece::Light { core, ink: Hsla { a: (peak / middle.max(1e-3)).min(1.0), ..hue(theme, light.hue) }, blur, peak }
        })
        .collect();
    Plan::new(scene.size, pieces)
}

/// Dusk: the top of the card is violet and its foot is warm, one ramp of each hue, the alpha of one going down as the other's comes up. It has no clock and no pointer.
const DUSK_TOP: (&str, f32) = ("purple", 0.11);
const DUSK_FOOT: (&str, f32) = ("orange", 0.08);
/// The places along the card that the words are asked at (the two ramps are one over the other, the sum is the worst at each).
const DUSK_STEPS: u32 = 10;

fn dusk(scene: &Scene) -> Plan {
    let theme = &scene.theme;
    let (top, foot) = (hue(theme, DUSK_TOP.0), hue(theme, DUSK_FOOT.0));
    let places: Vec<Vec<Hsla>> = (0..=DUSK_STEPS)
        .map(|step| {
            let share = step as f32 / DUSK_STEPS as f32;
            vec![Hsla { a: DUSK_TOP.1 * (1.0 - share), ..top }, Hsla { a: DUSK_FOOT.1 * share, ..foot }]
        })
        .collect();
    let strength = bearable(theme, &places) * scene.fade;
    Plan::new(scene.size, vec![Piece::Ramp { ink: top, top: DUSK_TOP.1 * strength, foot: 0.0 }, Piece::Ramp { ink: foot, top: 0.0, foot: DUSK_FOOT.1 * strength }])
}

/// The dot grid: a lattice of small dots in the text's ink, `DOT_PITCH` apart and centred in the room, a little fainter where the words stand (the middle wears `DOT_MIDDLE` of the rim's
/// alpha), that come up and grow within `DOT_REACH` of the pointer as it goes over the room.
const DOT_PITCH: f32 = 26.0;
const DOT_REST_RADIUS: f32 = 1.1;
const DOT_NEAR_RADIUS: f32 = 2.2;
const DOT_REACH: f32 = 150.0;
/// The alpha of a dot at the rim of the room, and of one at the pointer, as the words allow (`bearable`, `lit_alpha`).
const DOT_REST: f32 = 0.07;
const DOT_NEAR: f32 = 0.24;
const DOT_MIDDLE: f32 = 0.5;
/// What the text and the dim words read over a dot at the pointer, at the least: the lit glyph of the field is held to the same (`legibility_tests`).
const DOT_NEAR_LEAST: f32 = 3.0;
/// How fast the pointer's reach comes up with how awake the person is: whole from a third of the light on, so that a hand that comes to a field at rest is answered at once and the highlight
/// still goes down over the last second or so before the rest.
const DOT_RISE: f32 = 3.0;

/// The alpha of the dot at the pointer for `theme`: `DOT_NEAR` or the most of it under which the text and the dim words still read `DOT_NEAR_LEAST` over the dot on the pane.
fn lit_alpha(theme: &Theme, ink: Hsla) -> f32 {
    let ground = pane(*theme);
    (0..=20)
        .map(|step| DOT_NEAR * (1.0 - step as f32 * 0.05))
        .find(|alpha| {
            let under = over(Hsla { a: *alpha, ..ink }, ground);
            [theme.text, theme.text_dim].into_iter().all(|word| reads(word, under) >= DOT_NEAR_LEAST.min(reads(word, ground)))
        })
        .unwrap_or(0.0)
}

fn dots(scene: &Scene) -> Plan {
    let theme = &scene.theme;
    let (width, height) = scene.size;
    let ink = Hsla { a: 1.0, ..theme.text };
    let rest = DOT_REST * bearable(theme, &[vec![Hsla { a: DOT_REST, ..ink }]]) * scene.fade;
    let lit = lit_alpha(theme, ink) * scene.fade;
    let follow = (scene.awake * DOT_RISE).min(1.0);
    let cols = ((width / DOT_PITCH).floor() as u32).max(1);
    let rows = ((height / DOT_PITCH).floor() as u32).max(1);
    let (left, top) = ((width - (cols - 1) as f32 * DOT_PITCH) / 2.0, (height - (rows - 1) as f32 * DOT_PITCH) / 2.0);
    let mut pieces = Vec::with_capacity((cols * rows) as usize);
    for row in 0..rows {
        for col in 0..cols {
            let at = (left + col as f32 * DOT_PITCH, top + row as f32 * DOT_PITCH);
            let away = ((at.0 - width / 2.0) / (width / 2.0)).hypot((at.1 - height / 2.0) / (height / 2.0)).min(1.0);
            let mut alpha = rest * (DOT_MIDDLE + (1.0 - DOT_MIDDLE) * smooth(away));
            let mut radius = DOT_REST_RADIUS;
            if let Some((pointer_x, pointer_y)) = scene.pointer {
                let near = smooth(1.0 - (at.0 - pointer_x).hypot(at.1 - pointer_y) / DOT_REACH) * follow;
                alpha += (lit - alpha).max(0.0) * near;
                radius += (DOT_NEAR_RADIUS - DOT_REST_RADIUS) * near;
            }
            pieces.push(Piece::Dot { at, radius, ink: Hsla { a: alpha, ..ink } });
        }
    }
    Plan::new(scene.size, pieces)
}

/// The least alpha that is worth a quad: a dot that is going out or coming in has less than this for a few frames and is not drawn.
const MIN_ALPHA: f32 = 0.0025;

/// Paints the plan: the points of it are from the corner of the room, `bounds`.
fn paint(plan: &Plan, bounds: Bounds<Pixels>, window: &mut Window) {
    let k = scale::factor();
    let area = |at: Rect| Bounds::new(point(bounds.origin.x + px(at.x * k), bounds.origin.y + px(at.y * k)), size(px(at.w * k), px(at.h * k)));
    for piece in &plan.pieces {
        match *piece {
            Piece::Ramp { ink, top, foot } => {
                if top <= 0.0 && foot <= 0.0 {
                    continue;
                }
                let tone = |alpha: f32| Hsla { a: alpha, ..ink };
                let ramp = linear_gradient(180.0, linear_color_stop(tone(top), 0.0), linear_color_stop(tone(foot), 1.0));
                window.paint_quad(fill(area(plan.card), ramp).corner_radii(Corners::all(px(plan.radius * k))));
            }
            Piece::Light { core, ink, blur, peak } => {
                if peak <= 0.0 {
                    continue;
                }
                let shadow = BoxShadow { color: ink, offset: point(px(0.0), px(0.0)), blur_radius: px(blur * k), spread_radius: px(0.0), inset: false };
                window.paint_drop_shadows(area(core), Corners::all(px(0.0)), &[shadow]);
            }
            Piece::Dot { at, radius, ink } => {
                if ink.a < MIN_ALPHA {
                    continue;
                }
                window.paint_quad(fill(area(Rect::new(at.0 - radius, at.1 - radius, 2.0 * radius, 2.0 * radius)), ink).corner_radii(Corners::all(px(radius * k))));
            }
        }
    }
}

/// What the picture of the last frame was, for the window tests: the plan with the moment it was made at.
#[cfg(test)]
#[derive(Clone, Debug)]
pub struct Painted {
    pub plan: Plan,
    pub seconds: f32,
    pub awake: f32,
    pub fade: f32,
    pub pointer: Option<(f32, f32)>,
}

#[cfg(test)]
std::thread_local! {
    /// The last frame of the layer on this thread (a window is one thread), or none where it painted nothing.
    pub static LAST: std::cell::RefCell<Option<Painted>> = const { std::cell::RefCell::new(None) };
    /// How many frames of the layer this thread has painted since it started.
    pub static FRAMES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Forgets what the layer painted (the Thread has none of these backgrounds in this frame): its name and its record.
pub fn forget() {
    probe::forget_exact(MARK);
    #[cfg(test)]
    LAST.with(|last| *last.borrow_mut() = None);
}

/// What one frame of the layer is made of.
#[derive(Clone, Copy)]
struct Frame {
    plan: fn(&Scene) -> Plan,
    theme: Theme,
    seconds: f32,
    awake: f32,
    fade: f32,
    /// Whether the pointer counts: the pane may move now (the window in front, the keyboard here) and the picture follows the pointer.
    follows: bool,
}

/// The layer: a canvas over the whole room that paints the plan if the room is wide enough for it (`MIN_WIDTH`, as the field's is), over the card the room stands in as far as the card lets it
/// be seen, and puts up the listeners of the pointer, the clicks and the wheel (`rhythm::listen`) for the frame. It takes no room, and it is first in the Thread's root, so the room is painted over it.
fn layer(frame: Frame, heard: Rc<Heard>, view: WeakEntity<ChatView>) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            rhythm::listen(window, bounds, &heard, &view);
            let size = (scale::design(f32::from(bounds.size.width)), scale::design(f32::from(bounds.size.height)));
            let wide = size.0 >= MIN_WIDTH;
            heard.set_drawn(wide);
            heard.set_follows(wide && frame.follows);
            if !wide {
                forget();
                return;
            }
            let pointer = if frame.follows { heard.pointer() } else { None };
            let scene = Scene { theme: frame.theme, size, seconds: frame.seconds, awake: frame.awake, fade: frame.fade, pointer };
            let plan = (frame.plan)(&scene).on_card(reach(bounds, window.content_mask().bounds));
            paint(&plan, bounds, window);
            probe::note(MARK, bounds);
            #[cfg(test)]
            {
                LAST.with(|last| *last.borrow_mut() = Some(Painted { plan, seconds: frame.seconds, awake: frame.awake, fade: frame.fade, pointer }));
                FRAMES.with(|frames| frames.set(frames.get() + 1));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The layers of a background that is drawn here, for the frame the room's clock gave `shown` (none: the window may not move, so the picture is the still one, if the room is one that has it).
/// `on` is whether this frame is a room that has the background: a plain empty Thread whose agent is up; `keyed` whether the pane may move (`paint::room`). Where neither is so, no layer is
/// made (but for the 400 ms in which a background that was on dissolves).
pub fn layers(view: &mut ChatView, plan: fn(&Scene) -> Plan, follows: bool, on: bool, keyed: bool, shown: Option<Shown>, cx: &mut Context<ChatView>) -> Vec<AnyElement> {
    let heard = view.glyphs.heard();
    let (fade, moment) = match shown {
        Some(shown) => {
            // A pane that may not move keeps the picture it had, so that Aurora does not jump back to its first moment when the window goes behind another; one that is going keeps its last.
            let moment = if keyed {
                heard.keep(shown.moment);
                shown.moment
            } else if on {
                heard.kept().unwrap_or(shown.moment)
            } else {
                shown.moment
            };
            (shown.fade, moment)
        }
        None if on => (1.0, Moment::STILL),
        None => {
            forget();
            return Vec::new();
        }
    };
    let frame = Frame { plan, theme: view.theme, seconds: moment.tick as f32 / TICKS_A_SECOND as f32, awake: moment.lit, fade, follows: follows && keyed };
    vec![layer(frame, heard, cx.entity().downgrade())]
}
