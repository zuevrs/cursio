//! The shuffle of a tab's stack in the strip (`build147`, t5; MonoCode's `60409504`): when the keyboard moves from one pane of the tab to another, the card that was in
//! front and the one that comes in front are pulled apart, swap places at the widest point and are pushed back together, in about a third of a second (`mark::shuffle` is the
//! arithmetic, tested at the quarters). What it never does: run where motion is not wanted (`widgets::moves()`: the cards jump to their new places, as they did), ask for a
//! frame when nothing shuffles, or turn a card that has no picture to turn (see below). A tab that is hopping (`tab_bounce`) lifts the whole stack as before, and the cards
//! swing inside it: the hop is the box's and the shuffle is the cards', so neither wins and a test pins that they add.
//!
//! A card that is turned cannot be a box of the kit: its ground is a path (the rounded outline of the card, turned, filled with the card's gradient, with its rim as a line round
//! it) painted by a canvas, and its picture is the same glyph turned about its own middle (`Svg::with_transformation`). A card whose face is letters has no glyph to turn, and its
//! letters stay level on the turned ground. Where nothing is turned (the start, the end, a card that only slides) the card is the ordinary box.

use super::*;
use crate::mark::{shuffle, stack};
use crate::widgets::Place;
use gpui_kit::{Hsla, PathBuilder, Transformation, canvas, point, radians};
use std::cell::RefCell;
use std::collections::HashMap;

/// How long a shuffle takes.
pub(super) const DURATION: Duration = Duration::from_millis(shuffle::MS);

/// The steps of the arc at each corner of a turned card's outline: five, as MonoCode's, is smooth at the size of a tile.
const CORNER_STEPS: usize = 5;

/// A shuffle that is going: which tab, the order of its panes (the pane in front first) before and after, and when it began by the motion clock.
struct Going {
    tab: u64,
    from: Vec<PaneId>,
    to: Vec<PaneId>,
    began: Duration,
}

/// The order each tab's stack was drawn in at its last frame, and the shuffles that go on. The strip is built from `&self`, so the bookkeeping is in cells: it is only
/// what the last frame saw, never what is saved, and a tab that closes is swept out (`sweep`).
#[derive(Default)]
pub(super) struct Shuffles {
    seen: RefCell<HashMap<u64, Vec<PaneId>>>,
    going: RefCell<Vec<Going>>,
}

/// Whether two orders of one tab's panes show the same cards in another order: the same number of panes and the same panes among the cards that are drawn. A pane that
/// came or went, or a move to a pane that has no card (past the third), is no swap of two cards and the stack only jumps.
fn same_cards(before: &[PaneId], after: &[PaneId]) -> bool {
    if before.len() != after.len() {
        return false;
    }
    let shown = stack::shown(before.len());
    let (mut a, mut b) = (before[..shown].to_vec(), after[..shown].to_vec());
    a.sort_unstable();
    b.sort_unstable();
    a == b
}

impl Shuffles {
    /// Told in every frame the order that the stack of `tab` has now (`order`, the pane in front first). When it is another order of the same cards a shuffle begins,
    /// if motion is wanted (`moves`); the first time a tab is seen nothing begins.
    pub(super) fn note(&self, tab: u64, order: &[PaneId], now: Duration, moves: bool) {
        let before = self.seen.borrow_mut().insert(tab, order.to_vec());
        let Some(before) = before else { return };
        if !moves || before == order || !same_cards(&before, order) {
            return;
        }
        let mut going = self.going.borrow_mut();
        // What is over is forgotten, and a new shuffle of a tab takes the place of one that was not over.
        going.retain(|each| each.tab != tab && (now < each.began || now - each.began < DURATION));
        going.push(Going { tab, from: before, to: order.to_vec(), began: now });
    }

    /// The shuffle of `tab` at `now`, if one goes on: the order before, the order after, and how far it is (0 to 1).
    pub(super) fn at(&self, tab: u64, now: Duration) -> Option<(Vec<PaneId>, Vec<PaneId>, f32)> {
        let going = self.going.borrow();
        let each = going.iter().rev().find(|each| each.tab == tab && now >= each.began && now - each.began < DURATION)?;
        let part = (now - each.began).as_secs_f32() / DURATION.as_secs_f32();
        Some((each.from.clone(), each.to.clone(), part.clamp(0.0, 1.0)))
    }

    /// Whether any shuffle goes on at `now`: only then the window asks for frames.
    pub(super) fn busy(&self, now: Duration) -> bool {
        self.going.borrow().iter().any(|each| now >= each.began && now - each.began < DURATION)
    }

    /// Forgets the tabs that are not in `live` (closed): their orders hold panes that are gone.
    pub(super) fn sweep(&self, live: impl IntoIterator<Item = u64>) {
        let live: Vec<u64> = live.into_iter().collect();
        self.seen.borrow_mut().retain(|tab, _| live.contains(tab));
        self.going.borrow_mut().retain(|each| live.contains(&each.tab));
    }

    /// The tabs whose order is held, in the order of their numbers. The orders hold panes, and are not in the window's walk of what it keeps for panes that are gone
    /// (`panes_kept`): they are rewritten at every frame of the strip, so a pane that closes is gone from them one frame later, and a tab that closes is swept out.
    #[cfg(test)]
    pub(super) fn tabs_kept(&self) -> Vec<u64> {
        let mut tabs: Vec<u64> = self.seen.borrow().keys().copied().collect();
        tabs.sort_unstable();
        tabs
    }
}

/// The outline of a rounded box `w` by `h`, its corners `radius` round, turned `turn` degrees about its middle (clockwise is more), as points from the middle: `steps` + 1
/// points at each corner, clockwise from the top left. Nothing is cut: a turn of 0 has its extremes at half the width and half the height.
pub(super) fn outline(w: f32, h: f32, radius: f32, turn: f32, steps: usize) -> Vec<(f32, f32)> {
    let (half_w, half_h) = (w / 2.0, h / 2.0);
    let r = radius.min(half_w).min(half_h).max(0.0);
    let (sin, cos) = turn.to_radians().sin_cos();
    let steps = steps.max(1);
    // Each corner: the middle of its arc and the angle the arc begins at (the arc runs a quarter turn on from there).
    let corners = [(-half_w + r, -half_h + r, 180.0_f32), (half_w - r, -half_h + r, 270.0), (half_w - r, half_h - r, 0.0), (-half_w + r, half_h - r, 90.0)];
    let mut points = Vec::with_capacity(4 * (steps + 1));
    for (x, y, from) in corners {
        for step in 0..=steps {
            let angle = (from + 90.0 * step as f32 / steps as f32).to_radians();
            let (px, py) = (x + r * angle.cos(), y + r * angle.sin());
            points.push((px * cos - py * sin, px * sin + py * cos));
        }
    }
    points
}

/// The card `slot` of a stack as the arithmetic of the shuffle has it.
fn card_of(slot: stack::Slot) -> shuffle::Card {
    shuffle::Card::at(slot.x, slot.y, slot.place.w, slot.place.h)
}

impl Workspace {
    /// Tells the shuffles the order the stack of the tab `tab_id` has in this frame (`badges`, the pane in front first) and gives the shuffle that goes on for it, if one does.
    pub(super) fn shuffle_of(&self, tab_id: u64, badges: &[Badge]) -> Option<(Vec<PaneId>, Vec<PaneId>, f32)> {
        let order: Vec<PaneId> = badges.iter().map(|badge| badge.pane).collect();
        let now = widgets::clock_elapsed();
        self.sidebar.shuffles.note(tab_id, &order, now, widgets::moves());
        self.sidebar.shuffles.at(tab_id, now)
    }

    /// Asks for the next frame while a shuffle goes on (a window that draws only when something changes would stop in the middle of it).
    pub(super) fn keep_shuffling(&self, window: &mut Window) {
        if self.sidebar.shuffles.busy(widgets::clock_elapsed()) {
            window.request_animation_frame();
        }
    }

    /// The box of a stack while its cards shuffle (`from` and `to` are the orders of the panes before and after, `t` how far the shuffle is): the box `stack::stack` makes, with
    /// each card where `mark::shuffle::swing` puts it, the card that comes over the one that goes from halfway on, and the one dot of how the tab stands on the card that is on top.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn shuffling_stack(
        &self,
        shape: stack::Shape,
        badges: &[Badge],
        from: &[PaneId],
        to: &[PaneId],
        t: f32,
        status: Option<mark::Status>,
        colour_front: bool,
        colour_behind: bool,
    ) -> gpui_kit::Div {
        let theme = self.theme;
        let panes = to.len();
        let slots = stack::slots(shape, panes);
        let slot_at = |depth: usize| slots.iter().find(|slot| slot.depth == depth).copied();
        let mut cards: Vec<(usize, gpui_kit::AnyElement)> = Vec::new();
        for (depth_to, pane_to) in to.iter().enumerate().take(stack::shown(panes)) {
            let Some(badge) = badges.iter().find(|badge| badge.pane == *pane_to) else { continue };
            let Some(depth_from) = from.iter().position(|pane| *pane == badge.pane) else { continue };
            let (Some(was), Some(will)) = (slot_at(depth_from), slot_at(depth_to)) else { continue };
            let part = if depth_from == 0 {
                shuffle::Part::Leaving
            } else if depth_to == 0 {
                shuffle::Part::Arriving
            } else {
                shuffle::Part::Sliding
            };
            let card = shuffle::swing(card_of(was), card_of(will), part, t);
            // The two that change places swap which is over which at the widest point; the others keep their order throughout.
            let depth_now = if shuffle::arriving_on_top(t) { depth_to } else { depth_from };
            let place = Place { w: card.w, h: card.h, radius: will.place.radius, depth: depth_now, lifted: depth_now == 0 };
            let colour = if depth_now == 0 { colour_front } else { colour_behind };
            let dot = if depth_now == 0 { status.map(|status| status.colour(theme)) } else { None };
            let drawn = shuffled_card(card, place, badge, colour, dot, theme);
            cards.push((depth_now, div().absolute().left(px(card.x)).top(px(card.y)).child(drawn).into_any_element()));
        }
        // The one farthest behind is painted first, the one in front last.
        cards.sort_by_key(|(depth, _)| std::cmp::Reverse(*depth));
        div().relative().flex_none().w(px(stack::width(shape, panes))).h(px(shape.h)).children(cards.into_iter().map(|(_, card)| card))
    }
}

/// One card in the shuffle: the ordinary box where it is not turned, and where it is, a path with its glyph turned the same way.
fn shuffled_card(card: shuffle::Card, place: Place, badge: &Badge, colour: bool, dot: Option<Hsla>, theme: Theme) -> gpui_kit::AnyElement {
    if card.turn.abs() < 0.05 {
        return widgets::brand_card_in(place, badge.tint, badge.face.clone(), dot, colour, theme).into_any_element();
    }
    let paint = widgets::card_painted(place.depth, badge.tint, &badge.face, colour, theme);
    let (w, h, radius, turn) = (place.w, place.h, place.radius, card.turn);
    let (ground, rim) = (paint.fill(), paint.card.map(|look| look.rim));
    // The ground and the rim are painted turned about the middle of the box the canvas fills; the sizes are read from that box, so that the scale of the window is not asked for.
    let path = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let (across, down) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let k = if w > 0.0 { across / w } else { 1.0 };
            let middle = bounds.center();
            let points: Vec<_> = outline(across, down, radius * k, turn, CORNER_STEPS)
                .into_iter()
                .map(|(x, y)| point(middle.x + gpui_kit::px(x), middle.y + gpui_kit::px(y)))
                .collect();
            let mut fill = PathBuilder::fill();
            for (ix, at) in points.iter().enumerate() {
                if ix == 0 {
                    fill.move_to(*at);
                } else {
                    fill.line_to(*at);
                }
            }
            fill.close();
            if let Ok(path) = fill.build() {
                window.paint_path(path, ground);
            }
            if let Some(rim) = rim {
                let mut line = PathBuilder::stroke(gpui_kit::px(1.0));
                for (ix, at) in points.iter().enumerate() {
                    if ix == 0 {
                        line.move_to(*at);
                    } else {
                        line.line_to(*at);
                    }
                }
                line.close();
                if let Ok(path) = line.build() {
                    window.paint_path(path, rim);
                }
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    let size = w.min(h);
    let picture = match &badge.face {
        widgets::Face::Glyph(path) | widgets::Face::Logo(path) => {
            glyph(path, crate::controls::in_tile(size), paint.on).with_transformation(Transformation::rotate(radians(turn.to_radians()))).into_any_element()
        }
        widgets::Face::Initials(letters) => widgets::plain_face(widgets::Face::Initials(letters.clone()), size * 0.5, paint.on).into_any_element(),
    };
    div()
        .relative()
        .w(px(w))
        .h(px(h))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(path)
        .child(picture)
        .children(dot.map(|colour| widgets::status_dot(size, colour)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_tab_seen_for_the_first_time_does_not_shuffle_and_another_order_of_the_same_cards_does() {
        let shuffles = Shuffles::default();
        shuffles.note(1, &[10, 11, 12], ms(1000), true);
        assert!(!shuffles.busy(ms(1000)), "the first sight of a tab begins nothing");
        shuffles.note(1, &[10, 11, 12], ms(1100), true);
        assert!(!shuffles.busy(ms(1100)), "the same order begins nothing");
        shuffles.note(1, &[11, 10, 12], ms(1200), true);
        assert!(shuffles.busy(ms(1200)), "the keyboard moved to the second pane");
        let (from, to, part) = shuffles.at(1, ms(1200)).expect("it goes on");
        assert_eq!((from, to), (vec![10, 11, 12], vec![11, 10, 12]));
        assert_eq!(part, 0.0);
        let (_, _, half) = shuffles.at(1, ms(1200 + shuffle::MS / 2)).expect("and goes on");
        assert!((half - 0.5).abs() < 1e-4, "half way is half: {half}");
        assert!(shuffles.at(2, ms(1200)).is_none(), "another tab has none");
        assert!(shuffles.at(1, ms(1200 + shuffle::MS)).is_none() && !shuffles.busy(ms(1200 + shuffle::MS)), "it is over after its time and asks for no frame");
        assert!(shuffles.at(1, ms(1100)).is_none(), "and a clock that is before its beginning has none");
    }

    #[test]
    fn where_motion_is_not_wanted_and_for_a_pane_that_came_or_went_or_has_no_card_nothing_shuffles() {
        let shuffles = Shuffles::default();
        shuffles.note(1, &[10, 11, 12], ms(0), false);
        shuffles.note(1, &[11, 10, 12], ms(10), false);
        assert!(shuffles.at(1, ms(10)).is_none(), "no motion, no shuffle: the cards jump");
        // A pane that came: the number of cards is another.
        shuffles.note(1, &[11, 10, 12, 13], ms(20), true);
        assert!(shuffles.at(1, ms(20)).is_none());
        // The keyboard moved to the fourth pane of six, which has no card: the cards shown are not the same ones.
        shuffles.note(2, &[1, 2, 3, 4, 5, 6], ms(30), true);
        shuffles.note(2, &[4, 1, 2, 3, 5, 6], ms(40), true);
        assert!(shuffles.at(2, ms(40)).is_none());
        // Two of the cards that are drawn change places: a swap, whatever stands past them.
        shuffles.note(2, &[2, 1, 4, 3, 5, 6], ms(50), true);
        assert!(shuffles.at(2, ms(50)).is_some());
        // The third pane came in front of the first two: all three cards are drawn.
        shuffles.note(3, &[1, 2, 3, 4, 5, 6], ms(60), true);
        shuffles.note(3, &[3, 1, 2, 4, 5, 6], ms(70), true);
        assert!(shuffles.at(3, ms(70)).is_some());
    }

    #[test]
    fn a_new_shuffle_takes_the_place_of_one_that_was_not_over_and_a_closed_tab_is_swept_out() {
        let shuffles = Shuffles::default();
        shuffles.note(1, &[10, 11], ms(0), true);
        shuffles.note(1, &[11, 10], ms(100), true);
        shuffles.note(1, &[10, 11], ms(150), true);
        let (from, to, _) = shuffles.at(1, ms(160)).expect("the second goes on");
        assert_eq!((from, to), (vec![11, 10], vec![10, 11]), "from where the first had come to");
        shuffles.sweep([2]);
        assert!(shuffles.at(1, ms(160)).is_none() && shuffles.tabs_kept().is_empty(), "tab 1 is closed: its order is not kept");
    }

    #[test]
    fn the_outline_of_a_card_has_its_extremes_at_its_half_sizes_and_turns_about_its_middle() {
        let flat = outline(24.0, 20.0, 5.0, 0.0, CORNER_STEPS);
        assert_eq!(flat.len(), 4 * (CORNER_STEPS + 1));
        let (xs, ys): (Vec<f32>, Vec<f32>) = flat.iter().copied().unzip();
        let (max_x, min_x) = (xs.iter().cloned().fold(f32::MIN, f32::max), xs.iter().cloned().fold(f32::MAX, f32::min));
        let (max_y, min_y) = (ys.iter().cloned().fold(f32::MIN, f32::max), ys.iter().cloned().fold(f32::MAX, f32::min));
        assert!((max_x - 12.0).abs() < 1e-4 && (min_x + 12.0).abs() < 1e-4 && (max_y - 10.0).abs() < 1e-4 && (min_y + 10.0).abs() < 1e-4, "{max_x} {min_x} {max_y} {min_y}");
        // Turned a quarter, the width and the height change places.
        let quarter = outline(24.0, 20.0, 5.0, 90.0, CORNER_STEPS);
        let reach_x = quarter.iter().map(|(x, _)| x.abs()).fold(0.0, f32::max);
        let reach_y = quarter.iter().map(|(_, y)| y.abs()).fold(0.0, f32::max);
        assert!((reach_x - 10.0).abs() < 1e-3 && (reach_y - 12.0).abs() < 1e-3, "{reach_x} {reach_y}");
        // A turn of twelve degrees is wider than the box, but by a few points only, and the middle stays where it was.
        let tilted = outline(24.0, 20.0, 5.0, 12.0, CORNER_STEPS);
        let (sum_x, sum_y): (f32, f32) = tilted.iter().fold((0.0, 0.0), |(a, b), (x, y)| (a + x, b + y));
        assert!((sum_x / tilted.len() as f32).abs() < 0.5 && (sum_y / tilted.len() as f32).abs() < 0.5, "centred");
        let reach = tilted.iter().map(|(x, _)| x.abs()).fold(0.0, f32::max);
        assert!(reach > 12.0 && reach < 15.0, "{reach}");
    }
}
