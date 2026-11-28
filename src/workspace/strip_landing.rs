//! The landing of a pane that was let go on the strip (b3338). Rex Beta's carried pane is a chip over the place of the new tab, and when it is let go it shrinks to a capsule that lands in the slot of
//! the new chip and fills with the chip's colour: the landing is 0.3 s in all (none where motion is reduced), the first 0.2 s of it the way down to the slot, on the system's own curve (`ease`), and the
//! capsule that lands is 0.4 of a tab's height across. Ours had the card of the pane vanish where it was let go and the new chip fade in where the strip put it (`arrived`). Here the box of the
//! card is where a plate begins, the plate comes down to a dot at the middle of the new chip's slot, grows to the chip's own box and takes the look of the tab in front as it grows, and the chip is not
//! drawn until the plate is down. Where motion is not wanted, on the list, or when the strip never says where the chip stands, none of it runs and the chip comes in as it always did.

use super::glide::{along, lerp_rect};
use super::*;
use crate::design::motion::{Curve, Move, ms};
use crate::design::{self, Surface as _, Tone};

/// The system's own curve, for a move that has none of its own (CSS `ease`): the one the reference's landing runs on.
const SYSTEM: Curve = Curve(0.25, 0.1, 0.25, 1.0);
/// The plate comes down from the card's box to a dot at the middle of the new chip's slot.
const LAND: Move = Move { time: ms(200), curve: SYSTEM };
/// The dot grows to the chip's own box and takes the tab's look: with `LAND` the 0.3 s of the whole.
const FILL: Move = Move { time: ms(100), curve: SYSTEM };
/// How wide the dot is, as a share of the height of a chip.
const DOT: f32 = 0.4;
/// How long the plate waits for the strip to say where the new chip stands, before it gives up and the chip comes in as it always did.
const WAIT: Duration = ms(400);
/// The whole landing.
pub(super) const TOTAL: Duration = LAND.time.saturating_add(FILL.time);

/// Where the plate is, and how much of the tab's own look it has (0 to 1), `elapsed` after it set out from `from` (the box of the card) for `to` (the box of the chip).
pub(super) fn plate_at(from: Rect, to: Rect, elapsed: Duration) -> (Rect, f32) {
    let side = DOT * to.h;
    let (x, y) = to.center();
    let dot = Rect::new(x - side / 2.0, y - side / 2.0, side, side);
    if elapsed < LAND.time {
        return (lerp_rect(from, dot, along(LAND, elapsed)), 0.0);
    }
    let grown = along(FILL, elapsed - LAND.time);
    (lerp_rect(dot, to, grown), grown)
}

/// How a landing stands in one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    /// The strip has not said where the chip stands yet.
    Waiting,
    /// The plate is on its way (`Landing::plate` says where it is).
    Flying,
    /// It is down, or it never could come down: the chip is drawn as any chip is.
    Over,
}

/// A card that was let go on the strip, and the tab that it made.
#[derive(Clone, Debug)]
pub(super) struct Landing {
    /// The tab whose chip the plate lands in.
    pub tab: u64,
    /// Where the card was when it was let go.
    from: Rect,
    /// The time of the drop, and the time the strip first said where the chip stands (the plate sets out then).
    asked: Duration,
    began: Option<Duration>,
    /// Where the plate is in this frame and how much of the tab's look it has, as `step` last said.
    pub plate: Option<(Rect, f32)>,
}

impl Landing {
    pub(super) fn new(tab: u64, from: Rect, now: Duration) -> Self {
        Landing { tab, from, asked: now, began: None, plate: None }
    }

    /// One frame at `now`: `slot` is where the strip drew the chip of the tab in the frame before, when it did.
    pub(super) fn step(&mut self, now: Duration, slot: Option<Rect>) -> Stage {
        let Some(slot) = slot else {
            self.plate = None;
            return if now.saturating_sub(self.asked) > WAIT { Stage::Over } else { Stage::Waiting };
        };
        let began = *self.began.get_or_insert(now);
        let elapsed = now.saturating_sub(began);
        if elapsed >= TOTAL {
            self.plate = None;
            return Stage::Over;
        }
        self.plate = Some(plate_at(self.from, slot, elapsed));
        Stage::Flying
    }
}

impl Workspace {
    /// A pane was let go on the strip and has a tab of its own (`break_pane_out_at`): the card that was in the hand, whose box was `from`, lands in the place of the new chip. Nothing lands where
    /// motion is not wanted, where the drop was not on the strip's row, or when no card was seen; then the chip fades in as it did.
    pub(super) fn begin_landing(&mut self, tab: u64, from: Option<Rect>, on_the_strip: bool) {
        let Some(from) = from.filter(|_| on_the_strip && widgets::moves()) else {
            return;
        };
        self.landing = Some(Landing::new(tab, from, widgets::clock_elapsed()));
        // The chip does not fade in by itself: the plate fills it.
        self.arrived = None;
    }

    /// Whether the chip of the tab `tab` is held back because a plate is coming down in its place.
    pub(super) fn landing_holds(&self, tab: u64) -> bool {
        self.landing.as_ref().is_some_and(|landing| landing.tab == tab)
    }

    /// Where the strip drew the chip of the tab at `ix` in the last frame, in the window's points; none when it drew the tab in no chip of its own (a closed strip, or a project's folded chip).
    pub(super) fn chip_box(&self, ix: usize) -> Option<Rect> {
        let slot = self.pane_place.chip_slot(ix)?;
        let bounds = self.tab_scroll.bounds_for_item(slot)?;
        // The scroll lays the chips out as if it stood at its start, as `pane_spot` reads them.
        let slid = self.tab_scroll.offset().x;
        let design = |real: gpui_kit::Pixels| crate::scale::design(f32::from(real));
        Some(Rect::new(design(bounds.origin.x + slid), design(bounds.origin.y), design(bounds.size.width), design(bounds.size.height)))
    }

    /// Before the strip is drawn: where the plate is in this frame, and the ask for the next frame while it is on its way. The chip is let go of in the same frame that the plate is over, so that
    /// there is no frame with neither.
    pub(super) fn landing_frame(&mut self, window: &mut Window) {
        let Some(tab) = self.landing.as_ref().map(|landing| landing.tab) else {
            return;
        };
        let slot = self.tabs.iter().position(|candidate| candidate.id == tab).and_then(|ix| self.chip_box(ix));
        let stage = match self.landing.as_mut() {
            Some(landing) if widgets::moves() => landing.step(widgets::clock_elapsed(), slot),
            _ => Stage::Over,
        };
        match stage {
            Stage::Over => self.landing = None,
            Stage::Waiting | Stage::Flying if !widgets::step_mode() => window.request_animation_frame(),
            Stage::Waiting | Stage::Flying => {}
        }
    }

    /// The plate that comes down over the strip, or nothing: two coats, the tone of what floats, which a card of the hand has, and the look of the tab in front, which the chip it lands in has;
    /// the second comes over the first as the plate grows.
    pub(super) fn render_landing(&self) -> Option<gpui_kit::AnyElement> {
        let Some((rect, fill)) = self.landing.as_ref().and_then(|landing| landing.plate) else {
            probe::forget_named("strip-landing");
            return None;
        };
        let theme = self.theme;
        let corner = px(design::capsule_corner(rect.h));
        let coat = |face: gpui_kit::Div, clearness: f32| face.absolute().top_0().left_0().size_full().rounded(corner).opacity(clearness);
        Some(
            probe::named(
                div()
                    .absolute()
                    .left(px(rect.x))
                    .top(px(rect.y))
                    .w(px(rect.w))
                    .h(px(rect.h))
                    .child(coat(div().tone(&theme, Tone::Floating), 1.0 - fill))
                    .child(coat(if self.strip_in_capsules() { div().picked_pill_in_plate(&theme) } else { div().picked_pill(&theme) }, fill)),
                || "strip-landing".to_string(),
            )
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// Where a card was let go, and where the chip of the new tab stands.
    fn card() -> Rect {
        Rect::new(300.0, 120.0, 180.0, 28.0)
    }

    fn slot() -> Rect {
        Rect::new(520.0, 4.0, 150.0, 34.0)
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    fn same(a: Rect, b: Rect) -> bool {
        near(a.x, b.x) && near(a.y, b.y) && near(a.w, b.w) && near(a.h, b.h)
    }

    #[test]
    fn the_plate_begins_as_the_card_and_ends_as_the_chip_and_has_the_tabs_look_only_at_the_end() {
        let (start, fill) = plate_at(card(), slot(), ms(0));
        assert!(same(start, card()) && fill == 0.0, "it sets out from the box of the card, as bare as the card: {start:?} {fill}");
        let (end, fill) = plate_at(card(), slot(), TOTAL);
        assert!(same(end, slot()) && near(fill, 1.0), "it ends in the box of the chip, whole in the tab's look: {end:?} {fill}");
        let (down, fill) = plate_at(card(), slot(), LAND.time);
        let (at, to) = (down.center(), slot().center());
        assert!(near(at.0, to.0) && near(at.1, to.1), "after its way down it is at the middle of the slot: {down:?} {to:?}");
        assert!(down.w < slot().w && down.h < slot().h && fill == 0.0, "and it is a dot, smaller than the chip, with none of the chip's look yet: {down:?} {fill}");
    }

    #[test]
    fn the_plate_stays_between_the_card_and_the_slot_and_only_takes_more_of_the_look() {
        let hull = (card().x.min(slot().x), card().y.min(slot().y), card().right().max(slot().right()), card().bottom().max(slot().bottom()));
        let mut last = 0.0;
        for step in 0..=60 {
            let (plate, fill) = plate_at(card(), slot(), ms(step * 5));
            assert!(plate.x >= hull.0 - 1e-3 && plate.y >= hull.1 - 1e-3 && plate.right() <= hull.2 + 1e-3 && plate.bottom() <= hull.3 + 1e-3, "at {} ms it is outside both boxes: {plate:?}", step * 5);
            assert!(fill >= last && (0.0..=1.0 + 1e-4).contains(&fill), "the look only grows, from 0 to 1: {last} then {fill} at {} ms", step * 5);
            last = fill;
        }
    }

    #[test]
    fn a_landing_waits_for_the_strip_to_say_where_the_chip_stands_and_gives_up_after_a_moment() {
        let mut landing = Landing::new(7, card(), ms(1000));
        assert_eq!(landing.step(ms(1000), None), Stage::Waiting);
        assert_eq!(landing.step(ms(1300), None), Stage::Waiting, "the strip may need a frame or two");
        assert!(landing.plate.is_none(), "there is no plate to draw before the place is known");
        assert_eq!(landing.step(ms(1500), None), Stage::Over, "a strip that never says is not waited for: the chip comes in as it did");
    }

    #[test]
    fn the_plate_sets_out_when_the_place_is_first_known_runs_its_time_and_is_gone() {
        let mut landing = Landing::new(7, card(), ms(1000));
        assert_eq!(landing.step(ms(1000), None), Stage::Waiting);
        assert_eq!(landing.step(ms(1200), Some(slot())), Stage::Flying);
        assert!(same(landing.plate.expect("a plate").0, card()), "it is still at the card in the frame that finds the place");
        assert_eq!(landing.step(ms(1300), Some(slot())), Stage::Flying);
        let (half, fill) = landing.plate.expect("a plate");
        assert!(!same(half, card()) && !same(half, slot()) && fill < 1.0, "it is on its way a tenth of a second on: {half:?} {fill}");
        assert_eq!(landing.step(ms(1200) + TOTAL, Some(slot())), Stage::Over);
        assert!(landing.plate.is_none(), "once it is down the chip is what is drawn");
    }

    #[test]
    fn a_chip_that_is_gone_in_the_middle_of_the_landing_ends_it_and_the_two_parts_of_it_make_the_whole() {
        let mut landing = Landing::new(7, card(), ms(0));
        assert_eq!(landing.step(ms(10), Some(slot())), Stage::Flying);
        assert_eq!(landing.step(ms(100), None), Stage::Waiting, "a frame that does not know the chip waits");
        assert_eq!(landing.step(ms(450), None), Stage::Over, "and a strip that does not come back ends the landing");
        assert_eq!(TOTAL, LAND.time + FILL.time, "the two parts are the whole");
    }
}
