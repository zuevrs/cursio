//! The ground under the field: what gives the pane of an empty Thread a surface, where the setting `Thread background` is Glyphs.
//!
//! The field of letters is quiet by law (a few per cent of the text's ink, nothing that is a hard bright circle), and on its own it left the room one flat
//! near-black with the greeting on it: the owner (2026-11-17, A949h) said that the background was "simple". Two things are laid under the letters, each ONE
//! primitive of the window, and every one of them is the ink of the pane (the text's colour at a few per cent of alpha: it takes the pane's own hue and has none
//! of its own, and it is right on a pane that is see-through):
//!
//! - THE LIFT: a ramp of ink that is `LIFT` of alpha at the top of the card and none at its foot, so the top is lighter than the foot by two to three per cent (a
//!   light look, whose ink is dark, has it the other way about: the foot is a little deeper, which is the same step; `Inks::of`). It lies over the whole card of the
//!   pane, the strip of its head and the margin round the Thread included (`reach`), with the card's own round corners: over the room alone it is a lighter rectangle
//!   with hard edges inside the card (the first picture of it was exactly that).
//! - THE RIM: one line of ink along the top edge of the card, a point high, as the edge of a card that catches the light (Rex's cards have it). It comes up from
//!   nothing over its first and last `RIM_FADE` points, so that it does not stick out past the card's rounded corners.
//!
//! There is no light behind the composer: the ground had a soft glow there for a day, and the owner (2026-11-18, A998b) did not see what it was for. So nothing in
//! the ground is lighter near the composer than at the same height at the pane's edge, and the words round the card stand under the lift alone.
//!
//! None of it knows the time, the keyboard or whether the window is in front, so a window that may not move, a scripted run, the picture of the Thread kept still
//! under a card and a field that rests show the SAME ground (design63); only the letters are motion's. `plan` is the arithmetic and `layer` the canvas; the tests
//! read the plan (`Plan::over`), which is what the canvas paints.

use super::paint::{Inks, MIN_WIDTH};
use crate::design::continuous::Radii;
use crate::layout::Rect;
use crate::scale;
#[cfg(test)]
use crate::theme::over;
use gpui_kit::{AnyElement, Bounds, Corners, Hsla, IntoElement, Pixels, Styled, Window, canvas, fill, linear_color_stop, linear_gradient, point, px, size};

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

/// How far the card of a pane reaches past the room of its Thread, at the most, in points: the pane keeps 12 points at each side and 10 at the foot round a Thread
/// (`pane_body`), its head is 36 high and the line of the card is one more. A clip that lets more than that be seen is not this card (a window that holds the Thread
/// with no card round it), and the ground is not laid over what the Thread does not stand in.
const REACH_SIDE_MOST: f32 = 13.0;
const REACH_TOP_MOST: f32 = 37.0;
const REACH_FOOT_MOST: f32 = 11.0;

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

/// What the ground is, in a room of `size` points, with `fade` of it showing (the field's arrival and departure): the pieces that `layer` paints. The lift and the
/// rim lie over `card`, the room and what the card has round it (in points from the room's corner: it is the room itself until `on_card` says otherwise), with
/// `radii` for the corners of the lift, each its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub size: (f32, f32),
    pub card: Rect,
    pub radii: Radii,
    pub lift: Ramp,
    pub rim: Rim,
}

/// The ground of a pane of `size` points for `inks`, `fade` of it showing (0 to 1).
pub fn plan(inks: &Inks, size: (f32, f32), fade: f32) -> Plan {
    Plan {
        size,
        card: Rect::new(0.0, 0.0, size.0, size.1),
        radii: Radii::default(),
        lift: Ramp { ink: inks.neutral, top: inks.lift.0 * fade, foot: inks.lift.1 * fade },
        rim: Rim { ink: Hsla { a: inks.rim.a * fade, ..inks.rim }, high: RIM_HIGH, fade: RIM_FADE },
    }
}

/// The corners that the lift and the pictures of a Thread have over the card that `reach` says its room stands in: those of the card, `card` (the pane's own, in points: round at all four on a card
/// and on a sheet only at the corners that are the sheet's, `Workspace::card_radii`), each less the one point that the card's line takes, where the card has gone past the room at all and square where it has not.
pub fn corners_over(reach: Reach, card: Radii) -> Radii {
    if reach == Reach::default() { Radii::default() } else { card.less(1.0) }
}

/// The corners of a quad as the painter takes them, for a point drawn `k` pixels long: each its own radius.
pub fn painter_corners(radii: Radii, k: f32) -> Corners<Pixels> {
    Corners { top_left: px(radii.top_left * k), top_right: px(radii.top_right * k), bottom_right: px(radii.bottom_right * k), bottom_left: px(radii.bottom_left * k) }
}

impl Plan {
    /// The same ground laid over the card that `reach` says the room stands in: the lift runs from the top of the card to its foot, the rim is along the card's top
    /// edge, and the lift has the card's own corners, `card` (`corners_over`), where it has gone past the room at all.
    pub fn on_card(mut self, reach: Reach, card: Radii) -> Plan {
        self.card = Rect::new(-reach.left, -reach.top, self.size.0 + reach.left + reach.right, self.size.1 + reach.top + reach.bottom);
        self.radii = corners_over(reach, card);
        self
    }

    /// The alpha of the lift at the height `y` (from the room's top): `top` at the top of the card, `foot` at its foot.
    #[cfg(test)]
    pub fn lift_at(&self, y: f32) -> f32 {
        let share = ((y - self.card.y) / self.card.h.max(1.0)).clamp(0.0, 1.0);
        self.lift.top + (self.lift.foot - self.lift.top) * share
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

    /// What the point `x`, `y` of a pane whose own tone is `ground` looks like once the lift and the rim (in that order, as they are painted) are on it.
    #[cfg(test)]
    pub fn over(&self, ground: Hsla, x: f32, y: f32) -> Hsla {
        let lifted = over(Hsla { a: self.lift_at(y), ..self.lift.ink }, ground);
        over(Hsla { a: self.rim_at(x, y), ..self.rim.ink }, lifted)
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
        window.paint_quad(fill(area(card), ramp).corner_radii(painter_corners(plan.radii, k)));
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
pub fn layer(inks: Inks, fade: f32, card: Radii) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let pane = (scale::design(f32::from(bounds.size.width)), scale::design(f32::from(bounds.size.height)));
            if pane.0 < MIN_WIDTH {
                forget();
                return;
            }
            let plan = plan(&inks, pane, fade).on_card(reach(bounds, window.content_mask().bounds), card);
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
    const AGENT: u32 = 0xD97757;

    fn themes() -> Vec<(String, Theme)> {
        schemes::all().iter().map(|scheme| (scheme.name.to_string(), Theme::from_scheme(scheme))).collect()
    }

    fn the_house() -> [Theme; 2] {
        [Theme::new(Appearance::Dark), Theme::new(Appearance::Light)]
    }

    fn rgb_of(ink: Hsla) -> (f32, f32, f32) {
        let ink = ink.to_rgb();
        (ink.r, ink.g, ink.b)
    }

    #[test]
    fn the_rim_is_a_point_along_the_top_edge_and_comes_up_from_nothing_at_the_corners() {
        for theme in the_house() {
            let inks = Inks::of(&theme, None);
            let plan = plan(&inks, (900.0, 700.0), 1.0);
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
            let alone = plan(&inks, (858.0, 600.0), 1.0);
            let round = Radii::all(crate::design::Form::Card.corner().points());
            let on_card = alone.on_card(reach(room, card), round);
            assert_eq!(on_card.card, Rect::new(-12.0, -36.0, 882.0, 646.0), "{:?}: the card, from the room's corner", theme.appearance);
            assert_eq!(on_card.radii, round.less(1.0), "the card's own corners, each less its line");
            assert_eq!((alone.card, alone.radii), (Rect::new(0.0, 0.0, 858.0, 600.0), Radii::default()), "on the room alone there is no card and no corner");
            assert_eq!(alone.on_card(reach(room, room), round).radii, Radii::default(), "a room that is the whole of its clip has no corner either");
            // The lift runs from the card's top to its foot, and the rim is the line along the card's top edge and not along the room's.
            assert!((on_card.lift_at(-36.0) - on_card.lift.top).abs() < 1e-6 && (on_card.lift_at(610.0) - on_card.lift.foot).abs() < 1e-6);
            assert!(on_card.rim_at(429.0, -35.5) > 0.0 && on_card.rim_at(429.0, -34.5) == 0.0 && on_card.rim_at(429.0, 0.5) == 0.0);
            assert!(on_card.rim_at(-12.0, -35.5) == 0.0 && on_card.rim_at(-5.0, -35.5) < 0.3 * inks.rim.a, "and it comes up from nothing at the card's corner");
        }
    }

    #[test]
    fn the_lift_is_round_only_at_the_corners_that_the_card_is_round_at_and_on_a_sheet_that_is_the_sheets_own() {
        let at = |x: f32, y: f32, w: f32, h: f32| Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
        let (room, card) = (at(21.0, 81.0, 858.0, 600.0), at(9.0, 45.0, 882.0, 646.0));
        let (reach, line) = (reach(room, card), 1.0);
        let inks = Inks::of(&Theme::new(Appearance::Dark), None);
        let point_of = crate::design::Form::Card.corner().points();
        // The pane at the left of a sheet is round at the two corners that are the sheet's and square where it meets its neighbour; the one at the right the other way about.
        let left = Radii { top_left: point_of, top_right: 0.0, bottom_right: 0.0, bottom_left: point_of };
        let right = Radii { top_left: 0.0, top_right: point_of, bottom_right: point_of, bottom_left: 0.0 };
        for pane in [left, right, Radii::all(0.0), Radii::all(point_of)] {
            let plan = plan(&inks, (858.0, 600.0), 1.0).on_card(reach, pane);
            assert_eq!(plan.radii, pane.less(line), "each corner of the lift is the pane's own, less the card's line: {pane:?}");
            assert!((plan.radii.top_left > 0.0, plan.radii.top_right > 0.0, plan.radii.bottom_right > 0.0, plan.radii.bottom_left > 0.0) == (pane.top_left > 0.0, pane.top_right > 0.0, pane.bottom_right > 0.0, pane.bottom_left > 0.0), "round where the pane is round and square where it is square");
        }
        assert_eq!(corners_over(Reach::default(), left), Radii::default(), "a room with no card round it has no corner, whatever the pane's are");
        // And the painter takes each as its own: a point is `k` pixels long.
        let corners = painter_corners(left.less(line), 2.0);
        assert_eq!((corners.top_left, corners.top_right, corners.bottom_right, corners.bottom_left), (px((point_of - line) * 2.0), px(0.0), px(0.0), px((point_of - line) * 2.0)));
    }

    #[test]
    fn the_lift_and_the_rim_are_the_panes_own_ink_in_both_looks_of_the_marks_and_never_the_agents_colour() {
        for theme in the_house() {
            let (plain, colour) = (Inks::of(&theme, None), Inks::of(&theme, Some(AGENT)));
            let (p, c) = (plan(&plain, (900.0, 700.0), 1.0), plan(&colour, (900.0, 700.0), 1.0));
            assert_eq!(rgb_of(plain.neutral), rgb_of(colour.neutral));
            // The lift is the pane's ink in both looks, and the rim too (white in a light look); neither takes the agent's colour, so the ground is the same in both.
            for plan in [p, c] {
                assert_eq!(rgb_of(plan.lift.ink), rgb_of(plain.neutral), "{:?}", theme.appearance);
            }
            let rim = if theme.appearance == Appearance::Dark { plain.neutral } else { Hsla::from(gpui_kit::rgb(0xFFFFFF)) };
            assert_eq!((rgb_of(p.rim.ink), rgb_of(c.rim.ink)), (rgb_of(rim), rgb_of(rim)), "{:?}", theme.appearance);
            assert_eq!(p, c, "{:?}: the look of the marks changes nothing in the ground", theme.appearance);
        }
    }

    #[test]
    fn the_ground_comes_and_goes_with_its_fade() {
        let inks = Inks::of(&Theme::new(Appearance::Dark), Some(AGENT));
        let (whole, half, gone) = (plan(&inks, (900.0, 700.0), 1.0), plan(&inks, (900.0, 700.0), 0.5), plan(&inks, (900.0, 700.0), 0.0));
        assert!((half.lift.top * 2.0 - whole.lift.top).abs() < 1e-6 && (half.rim.ink.a * 2.0 - whole.rim.ink.a).abs() < 1e-6);
        assert!(gone.lift.top == 0.0 && gone.lift.foot == 0.0 && gone.rim.ink.a == 0.0, "gone is no ink at all");
    }

    #[test]
    fn the_ground_and_the_strongest_glyph_together_leave_the_words_what_the_look_asks_of_them_in_every_scheme() {
        // The ground is the lift alone since the glow went (the owner, 2026-11-18, A998b), so what lies under the words is the lift at the height they stand at, never
        // more than its stronger end (`Inks::under_words`), and the same bar is asked of them as before: with the strongest glyph of the whole show over the ground,
        // at the top of the card, at the foot, at the heights where the greeting and the composer stand and in between, they keep what the look asks of them.
        for (name, theme) in &themes() {
            for agent in [None, Some(AGENT)] {
                let inks = Inks::of(theme, agent);
                let glyph = inks.neutral_alpha.1 * (1.0 + BREATH);
                for (width, height) in SIZES {
                    let plan = plan(&inks, (width, height), 1.0);
                    for (place, at) in [("at the top", 0.0), ("at the greeting", 40.0), ("over the composer", 0.52 * height - 56.0), ("under the composer", 0.52 * height + 56.0), ("at the foot", height)] {
                        let ground = plan.lift_at(at);
                        assert!(ground <= inks.under_words() + 1e-6, "{name} ({agent:?}) {width}x{height}: {ground} lies under the words {place}, over the {}", inks.under_words());
                        assert!(words_hold(theme, stack(ground, glyph)), "{name} ({agent:?}) {width}x{height}: the words {place} do not hold under the ground and the strongest glyph");
                    }
                }
            }
        }
    }
}
