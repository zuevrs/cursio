//! The ground under the field: what gives the pane of an empty Thread a surface, where the setting `Thread background` is Glyphs.
//!
//! The field of letters is quiet by law (a few per cent of the text's ink, nothing that is a hard bright circle), and on its own it left the room one flat
//! near-black with the greeting on it: the owner (2026-11-17, A949h) said that the background was "simple". Three things are laid under the letters, each ONE
//! primitive of the window, and every one of them is the ink of the pane (the text's colour at a few per cent of alpha: it takes the pane's own hue and has none
//! of its own, and it is right on a pane that is see-through):
//!
//! - THE LIFT: a ramp of ink that is `LIFT` of alpha at the top of the card and none at its foot, so the top is lighter than the foot by two to three per cent (a
//!   light look, whose ink is dark, has it the other way about: the foot is a little deeper, which is the same step; `Inks::of`). It lies over the whole card of the
//!   pane, the strip of its head and the margin round the Thread included (`reach`), with the card's own round corners: over the room alone it is a lighter rectangle
//!   with hard edges inside the card (the first picture of it was exactly that).
//! - THE RIM: one line of ink along the top edge of the card, a point high, as the edge of a card that catches the light (Rex's cards have it). It comes up from
//!   nothing over its first and last `RIM_FADE` points, so that it does not stick out past the card's rounded corners.
//! - THE GLOW: a soft light behind the composer, `Inks::glow` of alpha at its middle and none at `GLOW_REACH` of the pane's width from it. It is a drop shadow of
//!   the window with no offset: ONE blurred rectangle, so one blend (many layers of a few per cent of alpha would each round to a whole level of the screen,
//!   the outer ones to none, and the glow would come up in steps). Its hue is the field's own (`Inks::of`): the agent's colour where `agent_icons` is `colour`,
//!   the text's ink where it is `plain`.
//!
//! None of it knows the time, the keyboard or whether the window is in front, so a window that may not move, a scripted run, the picture of the Thread kept still
//! under a card and a field that rests show the SAME ground (design63); only the letters are motion's. `plan` is the arithmetic and `layer` the canvas; the tests
//! read the plan (`Plan::over`), which is what the canvas paints.

use super::paint::{Inks, MIN_WIDTH};
use crate::layout::Rect;
use crate::scale;
#[cfg(test)]
use crate::theme::over;
use crate::workspace::CARD_RADIUS;
use gpui_kit::{AnyElement, Bounds, BoxShadow, Corners, Hsla, IntoElement, Pixels, Styled, Window, canvas, fill, linear_color_stop, linear_gradient, point, px, size};

/// The alpha of the text's ink at the lighter end of the room's lift (the top in a dark look, the foot in a light one is the other end): two to three per cent
/// of it, the step the owner's desk measured as missing between the top of the room and its foot.
pub const LIFT: f32 = 0.025;

/// The alpha of the rim: the text's own ink in a dark look, and white in a light one (the same rule as a raised control's top line, `glass_style`: nothing is
/// lighter than the paper but white, and a dark line at the top of a light card would be an outline, which the light look does not have).
pub const RIM_DARK: f32 = 0.06;
pub const RIM_LIGHT: f32 = 0.80;
/// How high the rim is, in points, and how far from each end of the pane it comes up from nothing to its whole alpha (a little over two corners of a card).
const RIM_HIGH: f32 = 1.0;
const RIM_FADE: f32 = 28.0;

/// How far from its middle the glow is gone, as a share of the pane's width.
pub const GLOW_REACH: f32 = 0.40;
/// The glow's blur (the sigma of the gaussian), as a share of the pane's width and at most so many points (a wide pane's glow is wider, not taller: the words over
/// and under the composer stand in the same light in a pane of any width), and how many sigmas of it a tail is counted to: the blurred rectangle is `GLOW_REACH`
/// less that many sigmas from its middle to its edge, so that at the reach it is under a thousandth of its alpha.
const GLOW_BLUR: f32 = 0.05;
const GLOW_BLUR_MOST: f32 = 48.0;
const GLOW_TAIL: f32 = 3.4;
/// Half of the height of the rectangle that is blurred, in points: about the height of the composer's card, so that the glow stands out from its top and its
/// foot and not from its sides.
const GLOW_CORE_HALF: f32 = 40.0;
/// How much of the glow's alpha at its middle the words that stand nearest to the composer (the foot line and what is over the card) are under, as a share: the
/// words are asked of the lift and of this much of the glow, and of the letters over both (`Inks::of`). The tests hold the glow to it.
pub const WORDS_GLOW: f32 = 0.65;

/// Where the middle of the composer is when it stands in the middle of the pane, as a share of the pane's height (the room is a block between two equal
/// spaces, and the card stands a little over the middle of the block, since the foot line is under it), and, at the foot, what is kept of the room it was
/// not told: the card and the line under it.
const MIDDLE_AT: f32 = 0.52;
const FOOT_ROOM: f32 = 150.0;
/// Half of the height of the composer's card, in points, to turn the top of the foot's room into the card's middle.
const CARD_HALF: f32 = 48.0;

/// How far the card of a pane reaches past the room of its Thread, at the most, in points: the pane keeps 12 points at each side and 10 at the foot round a Thread
/// (`pane_body`), its head is 36 high and the line of the card is one more. A clip that lets more than that be seen is not this card (a window that holds the Thread
/// with no card round it), and the ground is not laid over what the Thread does not stand in.
const REACH_SIDE_MOST: f32 = 13.0;
const REACH_TOP_MOST: f32 = 37.0;
const REACH_FOOT_MOST: f32 = 11.0;

/// Where the composer stands in the pane, which is where the glow is behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stand {
    /// In the middle of the pane (the empty room).
    Middle,
    /// At its foot, with this much room from the top of the composer down (`ChatView::field_room`), or none known yet.
    Foot(Option<f32>),
}

/// The middle of the glow in a pane of `size` points: across the middle of the pane, at the height the composer stands.
fn heart(stand: Stand, (width, height): (f32, f32)) -> (f32, f32) {
    let y = match stand {
        Stand::Middle => height * MIDDLE_AT,
        Stand::Foot(room) => height - room.unwrap_or(FOOT_ROOM) + CARD_HALF,
    };
    (width / 2.0, y.clamp(0.0, height))
}

/// How far the card the Thread stands in reaches past the Thread's room on each side, in points: nothing at all where the room is the whole of what can be seen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reach {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

/// The reach of the card past `room`, read off `clip`: the area the pane's card lets what is in it be seen in (it hides what lies past its edge), held to what a card
/// can have round a Thread (`REACH_*_MOST`) and never less than nothing.
pub fn reach(room: Bounds<Pixels>, clip: Bounds<Pixels>) -> Reach {
    let past = |from: Pixels, to: Pixels, most: f32| scale::design(f32::from(from - to)).clamp(0.0, most);
    let (room_end, clip_end) = (room.bottom_right(), clip.bottom_right());
    Reach {
        left: past(room.origin.x, clip.origin.x, REACH_SIDE_MOST),
        top: past(room.origin.y, clip.origin.y, REACH_TOP_MOST),
        right: past(clip_end.x, room_end.x, REACH_SIDE_MOST),
        bottom: past(clip_end.y, room_end.y, REACH_FOOT_MOST),
    }
}

/// A ramp of one ink: its alpha at the top of the pane and at its foot, and the straight way between.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ramp {
    pub ink: Hsla,
    pub top: f32,
    pub foot: f32,
}

/// The line along the top edge: its ink (the alpha is its whole), how high it is and how far from each end it comes up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rim {
    pub ink: Hsla,
    pub high: f32,
    pub fade: f32,
}

/// The glow: the rectangle that is blurred (in points from the pane's corner), the blur, the alpha that the rectangle is painted with (`ink.a`) and the alpha it
/// comes to at its middle once blurred (`peak`), which is what the settings of the ink speak of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    pub ink: Hsla,
    pub core: Rect,
    pub blur: f32,
    pub peak: f32,
}

/// What the ground is, in a room of `size` points, with `fade` of it showing (the field's arrival and departure): the pieces that `layer` paints. The glow stands in
/// the room (the composer is in it); the lift and the rim lie over `card`, the room and what the card has round it (in points from the room's corner: it is the room
/// itself until `on_card` says otherwise), with `radius` for the corners of the lift.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub size: (f32, f32),
    pub card: Rect,
    pub radius: f32,
    pub lift: Ramp,
    pub rim: Rim,
    pub glow: Glow,
}

/// The error function (Abramowitz and Stegun 7.1.26, off by under 1.5e-7).
fn erf(x: f32) -> f32 {
    let t = 1.0 / (1.0 + 0.327_591_1 * x.abs());
    let tail = ((((1.061_405_4 * t - 1.453_152_1) * t + 1.421_413_7) * t - 0.284_496_72) * t + 0.254_829_6) * t * (-x * x).exp();
    (1.0 - tail).copysign(x)
}

/// How much of a rectangle's own alpha a blur of `sigma` leaves at `u` from its middle along one axis, the rectangle being `half` either side of it: the
/// two axes are one at a time (a blurred rectangle is the product of them), which is how the window's shader does it.
fn spread(u: f32, half: f32, sigma: f32) -> f32 {
    let scale = sigma * std::f32::consts::SQRT_2;
    0.5 * (erf((u + half) / scale) - erf((u - half) / scale))
}

/// The ground of a pane of `size` points for `inks`, the composer standing at `stand`, `fade` of it showing (0 to 1).
pub fn plan(inks: &Inks, size: (f32, f32), stand: Stand, fade: f32) -> Plan {
    let width = size.0;
    let (heart_x, heart_y) = heart(stand, size);
    let blur = (GLOW_BLUR * width).min(GLOW_BLUR_MOST);
    let half = GLOW_REACH * width - GLOW_TAIL * blur;
    let core = Rect::new(heart_x - half, heart_y - GLOW_CORE_HALF, 2.0 * half, 2.0 * GLOW_CORE_HALF);
    // The rectangle is a little fainter at its middle than it is painted (it is not wider than a few blurs), so it is painted with what makes its middle `peak`.
    let middle = spread(0.0, half, blur) * spread(0.0, GLOW_CORE_HALF, blur);
    let peak = inks.glow.a * fade;
    Plan {
        size,
        card: Rect::new(0.0, 0.0, size.0, size.1),
        radius: 0.0,
        lift: Ramp { ink: inks.neutral, top: inks.lift.0 * fade, foot: inks.lift.1 * fade },
        rim: Rim { ink: Hsla { a: inks.rim.a * fade, ..inks.rim }, high: RIM_HIGH, fade: RIM_FADE },
        glow: Glow { ink: Hsla { a: (peak / middle.max(1e-3)).min(1.0), ..inks.glow }, core, blur, peak },
    }
}

impl Plan {
    /// The same ground laid over the card that `reach` says the room stands in: the lift runs from the top of the card to its foot, the rim is along the card's top
    /// edge, and the lift has the card's own corners (its line takes one point of the card's radius) where it has gone past the room at all.
    pub fn on_card(mut self, reach: Reach) -> Plan {
        self.card = Rect::new(-reach.left, -reach.top, self.size.0 + reach.left + reach.right, self.size.1 + reach.top + reach.bottom);
        self.radius = if reach == Reach::default() { 0.0 } else { CARD_RADIUS - 1.0 };
        self
    }

    /// The alpha of the lift at the height `y` (from the room's top): `top` at the top of the card, `foot` at its foot.
    #[cfg(test)]
    pub fn lift_at(&self, y: f32) -> f32 {
        let share = ((y - self.card.y) / self.card.h.max(1.0)).clamp(0.0, 1.0);
        self.lift.top + (self.lift.foot - self.lift.top) * share
    }

    /// The alpha of the glow at the point `x`, `y`, as the blurred rectangle is at it.
    #[cfg(test)]
    pub fn glow_at(&self, x: f32, y: f32) -> f32 {
        let core = self.glow.core;
        self.glow.ink.a * spread(x - (core.x + core.w / 2.0), core.w / 2.0, self.glow.blur) * spread(y - (core.y + core.h / 2.0), core.h / 2.0, self.glow.blur)
    }

    /// The alpha of the rim at the point `x`, `y`: none but in its own line along the top edge of the card, and less than whole within `fade` of either end.
    #[cfg(test)]
    pub fn rim_at(&self, x: f32, y: f32) -> f32 {
        if !(self.card.y..self.card.y + self.rim.high).contains(&y) {
            return 0.0;
        }
        let from_end = (x - self.card.x).min(self.card.x + self.card.w - x).max(0.0);
        self.rim.ink.a * (from_end / self.rim.fade).min(1.0)
    }

    /// What the point `x`, `y` of a pane whose own tone is `ground` looks like once the lift, the glow and the rim (in that order, as they are painted) are on it.
    #[cfg(test)]
    pub fn over(&self, ground: Hsla, x: f32, y: f32) -> Hsla {
        let lifted = over(Hsla { a: self.lift_at(y), ..self.lift.ink }, ground);
        let glowing = over(Hsla { a: self.glow_at(x, y), ..self.glow.ink }, lifted);
        over(Hsla { a: self.rim_at(x, y), ..self.rim.ink }, glowing)
    }
}

#[cfg(test)]
std::thread_local! {
    /// The plan of the last frame of the layer on this thread (a window is one thread), or none where it painted nothing.
    pub static LAST: std::cell::RefCell<Option<Plan>> = const { std::cell::RefCell::new(None) };
}

/// Forgets what the layer painted (the Thread has no ground in this frame).
pub fn forget() {
    #[cfg(test)]
    LAST.with(|last| *last.borrow_mut() = None);
}

/// Paints the plan: the points of it are from the corner of the room, `bounds`.
fn paint(plan: &Plan, bounds: Bounds<Pixels>, window: &mut Window) {
    let k = scale::factor();
    let area = |at: Rect| Bounds::new(point(bounds.origin.x + px(at.x * k), bounds.origin.y + px(at.y * k)), size(px(at.w * k), px(at.h * k)));
    let card = plan.card;
    if plan.lift.top > 0.0 || plan.lift.foot > 0.0 {
        let tone = |alpha: f32| Hsla { a: alpha, ..plan.lift.ink };
        let ramp = linear_gradient(180.0, linear_color_stop(tone(plan.lift.top), 0.0), linear_color_stop(tone(plan.lift.foot), 1.0));
        window.paint_quad(fill(area(card), ramp).corner_radii(Corners::all(px(plan.radius * k))));
    }
    if plan.glow.peak > 0.0 {
        let shadow = BoxShadow { color: plan.glow.ink, offset: point(px(0.0), px(0.0)), blur_radius: px(plan.glow.blur * k), spread_radius: px(0.0), inset: false };
        window.paint_drop_shadows(area(plan.glow.core), Corners::all(px(0.0)), &[shadow]);
    }
    if plan.rim.ink.a > 0.0 {
        let (high, fade) = (plan.rim.high, plan.rim.fade.min(card.w / 2.0));
        let clear = Hsla { a: 0.0, ..plan.rim.ink };
        let along = |from: Hsla, to: Hsla| linear_gradient(90.0, linear_color_stop(from, 0.0), linear_color_stop(to, 1.0));
        window.paint_quad(fill(area(Rect::new(card.x, card.y, fade, high)), along(clear, plan.rim.ink)));
        window.paint_quad(fill(area(Rect::new(card.x + fade, card.y, card.w - 2.0 * fade, high)), plan.rim.ink));
        window.paint_quad(fill(area(Rect::new(card.x + card.w - fade, card.y, fade, high)), along(plan.rim.ink, clear)));
    }
}

/// The layer: a canvas over the whole room that paints the ground if the room is wide enough for it (`MIN_WIDTH`, as the field is), over the card the room stands in
/// as far as the card lets it be seen (`reach`, read off the window's clip). It takes no room, and it is first in the Thread's root, so the field and the room are
/// painted over it.
pub fn layer(inks: Inks, stand: Stand, fade: f32) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let pane = (scale::design(f32::from(bounds.size.width)), scale::design(f32::from(bounds.size.height)));
            if pane.0 < MIN_WIDTH {
                forget();
                return;
            }
            let plan = plan(&inks, pane, stand, fade).on_card(reach(bounds, window.content_mask().bounds));
            paint(&plan, bounds, window);
            #[cfg(test)]
            LAST.with(|last| *last.borrow_mut() = Some(plan));
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::super::engine::BREATH;
    use super::super::paint::{luma, stack, words_hold};
    use super::*;
    use crate::chat_ui::pane;
    use crate::theme::{Appearance, Theme, schemes};

    const SIZES: [(f32, f32); 5] = [(300.0, 500.0), (640.0, 600.0), (900.0, 700.0), (1440.0, 900.0), (2200.0, 1200.0)];
    const STANDS: [Stand; 3] = [Stand::Middle, Stand::Foot(Some(150.0)), Stand::Foot(None)];
    const AGENT: u32 = 0xD97757;

    fn themes() -> Vec<(String, Theme)> {
        schemes::all().iter().map(|scheme| (scheme.name.to_string(), Theme::from_scheme(scheme))).collect()
    }

    fn the_house() -> [Theme; 2] {
        [Theme::new(Appearance::Dark), Theme::new(Appearance::Light)]
    }

    /// Where the middle of the glow is.
    fn middle_of(plan: &Plan) -> (f32, f32) {
        (plan.glow.core.x + plan.glow.core.w / 2.0, plan.glow.core.y + plan.glow.core.h / 2.0)
    }

    fn rgb_of(ink: Hsla) -> (f32, f32, f32) {
        let ink = ink.to_rgb();
        (ink.r, ink.g, ink.b)
    }

    #[test]
    fn the_error_function_is_the_error_function() {
        assert!(erf(0.0).abs() < 1e-6);
        assert!((erf(1.0) - 0.842_700_8).abs() < 1e-5 && (erf(-1.0) + 0.842_700_8).abs() < 1e-5);
        assert!((erf(3.0) - 0.999_977_9).abs() < 1e-5);
        // A blurred segment is whole at its middle when it is long, half at its end, and gone far from it.
        assert!((spread(0.0, 1000.0, 10.0) - 1.0).abs() < 1e-5 && (spread(1000.0, 1000.0, 10.0) - 0.5).abs() < 1e-5 && spread(1100.0, 1000.0, 10.0) < 1e-5);
    }

    #[test]
    fn the_top_of_the_room_is_lighter_than_its_foot_by_two_to_three_per_cent_of_the_ink_in_both_looks_of_the_house() {
        for theme in the_house() {
            let inks = Inks::of(&theme, None);
            let plan = plan(&inks, (900.0, 700.0), Stand::Middle, 1.0);
            let step = (plan.lift_at(0.0) - plan.lift_at(700.0)).abs();
            assert!((0.02..=0.03).contains(&step), "{:?}: the lift is {step}", theme.appearance);
            let ground = pane(theme);
            let (top, foot) = (luma(plan.over(ground, 40.0, 4.0)), luma(plan.over(ground, 40.0, 696.0)));
            assert!(top - foot >= 4.0, "{:?}: the top reads {top:.1} and the foot {foot:.1}", theme.appearance);
        }
    }

    #[test]
    fn the_rim_is_a_point_along_the_top_edge_and_comes_up_from_nothing_at_the_corners() {
        for theme in the_house() {
            let inks = Inks::of(&theme, None);
            let plan = plan(&inks, (900.0, 700.0), Stand::Middle, 1.0);
            let ground = pane(theme);
            assert_eq!(plan.rim.high, 1.0, "one point");
            assert!((plan.rim_at(450.0, 0.5) - inks.rim.a).abs() < 1e-6, "whole in the middle of the edge");
            assert_eq!(plan.rim_at(450.0, 1.5), 0.0, "and one point high");
            assert_eq!(plan.rim_at(0.0, 0.5), 0.0, "nothing at the corner itself");
            assert!(plan.rim_at(7.0, 0.5) < 0.3 * inks.rim.a, "and under a third of it where the corner of a card is still round");
            assert!((plan.rim_at(plan.rim.fade, 0.5) - inks.rim.a).abs() < 1e-6, "whole from `fade` points in");
            let line = luma(plan.over(ground, 450.0, 0.5)) - luma(plan.over(ground, 450.0, 3.0));
            if theme.appearance == Appearance::Dark {
                assert!((inks.rim.a - RIM_DARK).abs() < 1e-6 && line >= 5.0, "a dark look's rim is the text's ink at six per cent, {line:.1} levels over the ground below it");
            } else {
                assert!(line >= 0.0, "a light look's rim is white, never a dark line: {line:.1}");
            }
        }
    }

    #[test]
    fn the_ground_lies_over_the_card_the_room_stands_in_as_far_as_the_card_lets_it_be_seen_and_no_further() {
        let at = |x: f32, y: f32, w: f32, h: f32| Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
        // The Thread of a window's pane: 12 points in from the card's sides, 10 above its foot, and the 36 points of the head between it and the card's top.
        let (room, card) = (at(21.0, 81.0, 858.0, 600.0), at(9.0, 45.0, 882.0, 646.0));
        assert_eq!(reach(room, card), Reach { left: 12.0, top: 36.0, right: 12.0, bottom: 10.0 });
        assert_eq!(reach(room, room), Reach::default(), "a room that is the whole of its clip has no card round it");
        assert_eq!(reach(room, at(30.0, 90.0, 800.0, 560.0)), Reach::default(), "a clip inside the room reaches nothing past it");
        let window = at(0.0, 0.0, 900.0, 700.0);
        let most = Reach { left: REACH_SIDE_MOST, top: REACH_TOP_MOST, right: REACH_SIDE_MOST, bottom: REACH_FOOT_MOST };
        assert_eq!(reach(room, window), most, "a window that has no card round the Thread is held to what a card can have");
        for theme in the_house() {
            let inks = Inks::of(&theme, None);
            let alone = plan(&inks, (858.0, 600.0), Stand::Middle, 1.0);
            let on_card = alone.on_card(reach(room, card));
            assert_eq!(on_card.card, Rect::new(-12.0, -36.0, 882.0, 646.0), "{:?}: the card, from the room's corner", theme.appearance);
            assert_eq!(on_card.radius, CARD_RADIUS - 1.0, "the card's own corner less its line");
            assert_eq!((alone.card, alone.radius), (Rect::new(0.0, 0.0, 858.0, 600.0), 0.0), "on the room alone there is no card and no corner");
            // The lift runs from the card's top to its foot, the rim is the line along the card's top edge and not along the room's, and the glow, which stands where the
            // composer does, is what it was.
            assert!((on_card.lift_at(-36.0) - on_card.lift.top).abs() < 1e-6 && (on_card.lift_at(610.0) - on_card.lift.foot).abs() < 1e-6);
            assert!(on_card.rim_at(429.0, -35.5) > 0.0 && on_card.rim_at(429.0, -34.5) == 0.0 && on_card.rim_at(429.0, 0.5) == 0.0);
            assert!(on_card.rim_at(-12.0, -35.5) == 0.0 && on_card.rim_at(-5.0, -35.5) < 0.3 * inks.rim.a, "and it comes up from nothing at the card's corner");
            assert_eq!(on_card.glow, alone.glow);
        }
    }

    #[test]
    fn the_glow_is_the_inks_alpha_at_its_middle_and_nothing_at_forty_per_cent_of_the_width() {
        for theme in the_house() {
            for agent in [None, Some(AGENT)] {
                let inks = Inks::of(&theme, agent);
                // In the two looks of the house the words leave room for the whole of it: four to six per cent.
                assert!((0.04 - 1e-6..=0.06 + 1e-6).contains(&inks.glow.a), "{:?} ({agent:?}): the glow is {} at its middle", theme.appearance, inks.glow.a);
                for (width, height) in SIZES {
                    for stand in STANDS {
                        let plan = plan(&inks, (width, height), stand, 1.0);
                        let (x, y) = middle_of(&plan);
                        assert!((plan.glow_at(x, y) - inks.glow.a).abs() < 1e-5, "{width}x{height}: {} at the middle", plan.glow_at(x, y));
                        for turn in 0..32 {
                            let angle = turn as f32 * std::f32::consts::TAU / 32.0;
                            let there = plan.glow_at(x + 0.40 * width * angle.cos(), y + 0.40 * width * angle.sin());
                            assert!(there < 1e-4, "{width}x{height} ({stand:?}): {there} of alpha at 40 per cent of the width, at {turn}/32 of a turn");
                        }
                        let (mut across, mut down) = (plan.glow_at(x, y), plan.glow_at(x, y));
                        for step in 1..=60 {
                            let (to_the_side, below) = (plan.glow_at(x + step as f32 * 0.01 * width, y), plan.glow_at(x, y + step as f32 * 0.01 * width));
                            assert!(to_the_side <= across + 1e-7 && below <= down + 1e-7, "{width}x{height}: the glow only falls away from its middle");
                            (across, down) = (to_the_side, below);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_glow_is_the_lights_ink_the_texts_where_it_is_plain_and_the_agents_where_it_is_colour_and_the_rest_is_the_panes_own() {
        for theme in the_house() {
            let (plain, colour) = (Inks::of(&theme, None), Inks::of(&theme, Some(AGENT)));
            let (p, c) = (plan(&plain, (900.0, 700.0), Stand::Middle, 1.0), plan(&colour, (900.0, 700.0), Stand::Middle, 1.0));
            assert_eq!(rgb_of(p.glow.ink), rgb_of(plain.neutral), "plain: the text's ink and no hue of its own");
            assert_eq!(rgb_of(c.glow.ink), rgb_of(Hsla::from(gpui_kit::rgb(AGENT))), "colour: the agent's own");
            assert_eq!(rgb_of(plain.neutral), rgb_of(colour.neutral));
            // The lift is the pane's ink in both looks, and the rim too (white in a light look); neither takes the agent's colour.
            for plan in [p, c] {
                assert_eq!(rgb_of(plan.lift.ink), rgb_of(plain.neutral), "{:?}", theme.appearance);
            }
            let rim = if theme.appearance == Appearance::Dark { plain.neutral } else { Hsla::from(gpui_kit::rgb(0xFFFFFF)) };
            assert_eq!((rgb_of(p.rim.ink), rgb_of(c.rim.ink)), (rgb_of(rim), rgb_of(rim)), "{:?}", theme.appearance);
        }
    }

    #[test]
    fn the_ground_comes_and_goes_with_its_fade() {
        let inks = Inks::of(&Theme::new(Appearance::Dark), Some(AGENT));
        let (whole, half, gone) = (plan(&inks, (900.0, 700.0), Stand::Middle, 1.0), plan(&inks, (900.0, 700.0), Stand::Middle, 0.5), plan(&inks, (900.0, 700.0), Stand::Middle, 0.0));
        assert!((half.lift.top * 2.0 - whole.lift.top).abs() < 1e-6 && (half.glow.peak * 2.0 - whole.glow.peak).abs() < 1e-6 && (half.rim.ink.a * 2.0 - whole.rim.ink.a).abs() < 1e-6);
        assert!(gone.lift.top == 0.0 && gone.lift.foot == 0.0 && gone.glow.peak == 0.0 && gone.rim.ink.a == 0.0 && gone.glow_at(450.0, 364.0) == 0.0, "gone is no ink at all");
    }

    #[test]
    fn the_ground_and_the_strongest_glyph_together_leave_the_words_what_the_look_asks_of_them_in_every_scheme() {
        // The words that stand nearest the composer (over its card and under it, at its middle and to the side), the greeting at the top left, and the strongest
        // glyph of the whole show over the ground, at each place; the glow's ink is counted as the text's, which only ever asks more of a light look and of a dark one.
        for (name, theme) in &themes() {
            for agent in [None, Some(AGENT)] {
                let inks = Inks::of(theme, agent);
                let glyph = inks.neutral_alpha.1 * (1.0 + BREATH);
                for (width, height) in SIZES {
                    for stand in STANDS {
                        let plan = plan(&inks, (width, height), stand, 1.0);
                        let (x, y) = middle_of(&plan);
                        let places = [("over the card", (x, y - 56.0), true), ("under the card", (x, y + 56.0), true), ("beside the card", (x - 200.0, y + 56.0), true), ("the greeting", (60.0, 40.0), false)];
                        for (place, (at_x, at_y), near) in places {
                            let ground = stack(plan.lift_at(at_y), plan.glow_at(at_x, at_y));
                            assert!(ground <= inks.under_words() + 1e-6, "{name} ({agent:?}) {width}x{height}: {ground} lies under the words {place}, over the {}", inks.under_words());
                            if near {
                                assert!(plan.glow_at(at_x, at_y) <= WORDS_GLOW * inks.glow.a + 1e-6, "{name} {width}x{height}: the glow {place} is over its share for the words");
                            }
                            assert!(words_hold(theme, stack(ground, glyph)), "{name} ({agent:?}) {width}x{height}: the words {place} do not hold under the ground and the strongest glyph");
                        }
                    }
                }
            }
        }
    }
}
