//! The foot of the panes as parking uses it (`design44_park_calm`, his A788: «парк не красиво сделан»): the slot that a carried pane is dropped in to park it,
//! and the row of chips that stand for the panes that are parked. Plain arithmetic of counts and sizes, so that the tests below pin each number; `pile.rs`
//! only draws what is said here and `drop_preview.rs` asks `over_slot` where the pointer is.
//!
//! Both are quiet things that lie over the foot of the panes, 28 points tall (`design::rhythm::CONTROL`, the height of a chip of the bar) and between the
//! insets that the floats and the strip of their chips keep (`float::model::INSET`), so that the three stand on one line along the foot. The slot is there
//! while a pane that is not parked is carried. The row is there while a pane is parked; it stands over the foot, one lane higher where the slot is (the slot
//! has the foot while a pane is carried) and where the strip of the floats that are put away is (the row stands over it, not on it). A lane is a chip and
//! the air between two.

use super::super::float::model::INSET;
use super::super::float::strip::CHIP_H as STRIP_H;
use crate::layout::Rect;

/// How tall the slot and a chip of the row are: a chip of the bar. At this height the ladder of corners gives the shape a control's (`R_CONTROL`).
pub(in crate::workspace) const H: f32 = crate::design::rhythm::CONTROL;
/// How wide a chip is. A name that is longer is cut with an ellipsis; the room is the mark, the name, and the dot of how the pane stands.
pub(in crate::workspace) const CHIP_W: f32 = 148.0;
/// The air between two chips, and between two lanes (the strip of the floats keeps the same).
pub(in crate::workspace) const GAP: f32 = 6.0;
/// How wide the `+N` chip is: a sign and a digit or two.
pub(in crate::workspace) const MORE_W: f32 = 40.0;
/// The room that the box of the row keeps over its chips, so that a chip that rises under the pointer (`RISE`) is not cut by the edge of the row.
pub(in crate::workspace) const HEADROOM: f32 = 4.0;
/// How far a chip rises while the pointer is on it.
pub(in crate::workspace) const RISE: f32 = 2.0;
/// How far under its place a chip that has just come into the row sets out; it clears as it comes.
pub(in crate::workspace) const ARRIVE_FROM: f32 = 10.0;
/// How far over the slot a carried pane is already over it: the box that takes the drop is the slot, the air that the foot keeps under it, and this much over
/// it, so that a pane that is carried to the foot need not be put exactly on a strip of 28 points.
pub(in crate::workspace) const PULL: f32 = 8.0;
/// How many chips the row draws: the newest ones. Before 0.6.3 Tern drew every card and many parked panes kept the GPU busy; the rest is one `+N` chip, which
/// opens the hand where all of them are. No person parks this many, so the row is the whole of what is parked.
pub(in crate::workspace) const MOST_CHIPS: usize = 24;
/// How many graphemes of a pane's name go to a chip (`graphemes::head`): the chip shows the room it has and cuts the rest with an ellipsis, and a name of a
/// thousand letters is not shaped for it.
pub(in crate::workspace) const NAME_CUT: usize = 32;

/// The slot: along the foot of the panes' `area`, as wide as the area less the inset on each side, with the same air under it that a float in a bottom corner
/// has.
pub(in crate::workspace) fn slot_in(area: Rect) -> Rect {
    Rect::new(area.x + INSET, area.bottom() - INSET - H, (area.w - 2.0 * INSET).max(0.0), H)
}

/// The box that takes a drop for the slot: the slot, the air that the foot keeps under it, and `PULL` over it. It is also where the pointer lights the slot.
pub(in crate::workspace) fn slot_takes(area: Rect) -> Rect {
    let slot = slot_in(area);
    Rect::new(slot.x, slot.y - PULL, slot.w, area.bottom() - (slot.y - PULL))
}

/// Whether the point `x`, `y` is over the box that takes a drop for the slot.
pub(in crate::workspace) fn over_slot(area: Rect, x: f32, y: f32) -> bool {
    let takes = slot_takes(area);
    x >= takes.x && x <= takes.right() && y >= takes.y && y <= takes.bottom()
}

/// What stands on the foot under the row, which says how high the row stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Below {
    /// Nothing: the row has the foot.
    Nothing,
    /// The strip of the floats that are put away (30 points tall).
    Strip,
    /// The slot, while a pane is carried to it.
    Slot,
}

/// The top of the chips of the row standing over `below`: the line the foot stands on, less the chip, less what is under the row and the air between.
pub(in crate::workspace) fn row_top(area: Rect, below: Below) -> f32 {
    let under = match below {
        Below::Nothing => 0.0,
        Below::Strip => STRIP_H + GAP,
        Below::Slot => H + GAP,
    };
    area.bottom() - INSET - under - H
}

/// Where the row stands and what it holds. The boxes of the chips are in the coordinates of what the scroller holds (its left is 0 and its top is the row's
/// own `HEADROOM` over the chips), so that a chip's place does not change as the row is taken along.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::workspace) struct Plan {
    /// The box of the scroller in the window: from the inset at the left, as wide as its chips need and the foot lets, `HEADROOM` over the chips.
    pub band: Rect,
    /// One box for each chip that is drawn, oldest first: the newest `MOST_CHIPS` of the parked panes.
    pub chips: Vec<Rect>,
    /// How many panes are older than the ones drawn, and where the chip that says so stands (before the others).
    pub more: Option<(usize, Rect)>,
    /// How wide what the scroller holds is, and how far it can be taken along (0 when it all fits).
    pub content: f32,
    pub most: f32,
}

impl Plan {
    /// The chip `at` (of the drawn ones) in the window, as it stands with the row at rest.
    pub(in crate::workspace) fn chip_at(&self, at: usize) -> Option<Rect> {
        self.chips.get(at).map(|chip| Rect::new(self.band.x + chip.x, self.band.y + chip.y, chip.w, chip.h))
    }
}

/// How many chips of `count` parked panes the row draws (the newest), and how many are older than those and are the `+N` chip's.
pub(in crate::workspace) fn drawn(count: usize) -> (usize, usize) {
    let shown = count.min(MOST_CHIPS);
    (shown, count - shown)
}

/// The row of `count` parked panes in the panes' `area`, standing over `below`. One chip each, oldest first, from the left inset; as many as the foot holds are
/// seen and the rest are taken along sideways. None for no pane parked. Past `MOST_CHIPS` the oldest are a `+N` chip before the others.
pub(in crate::workspace) fn plan(area: Rect, count: usize, below: Below) -> Option<Plan> {
    if count == 0 {
        return None;
    }
    let (shown, more) = drawn(count);
    let room = slot_in(area).w;
    let mut at = 0.0;
    let more = (more > 0).then(|| {
        let rect = Rect::new(at, HEADROOM, MORE_W, H);
        at += MORE_W + GAP;
        (more, rect)
    });
    let chips: Vec<Rect> = (0..shown)
        .map(|_| {
            let rect = Rect::new(at, HEADROOM, CHIP_W, H);
            at += CHIP_W + GAP;
            rect
        })
        .collect();
    let content = at - GAP;
    let width = content.min(room);
    let band = Rect::new(area.x + INSET, row_top(area, below) - HEADROOM, width, H + HEADROOM);
    Some(Plan { band, chips, more, content, most: (content - width).max(0.0) })
}

/// Whether the row steps back (turns see-through, `PILE_DODGE_OPACITY`): it is not standing clear (`Workspace::pile_is_clear`) and it lies over the line that
/// is typed on, which is the cursor's cell of a terminal and the foot of a Thread (`Workspace::typing_box`). A row that lies over nothing that is typed on
/// stays whole, as it does over an empty page.
pub(in crate::workspace) fn steps_back(clear: bool, row: Rect, typing: Option<Rect>) -> bool {
    !clear && typing.is_some_and(|typing| super::super::float::model::covers(row, typing))
}

/// The top of the chips while the row goes from where it stood to where it stands now: `from` and `to` are tops (`row_top`), `along` how far the move is (0 to 1).
pub(in crate::workspace) fn hop_top(from: f32, to: f32, along: f32) -> f32 {
    from + (to - from) * along
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The panes' area of a window of 1000 by 700 (a card on every side but the tab bar's): 984 wide, its foot at 692.
    fn area() -> Rect {
        Rect::new(8.0, 44.0, 984.0, 648.0)
    }

    #[test]
    fn the_slot_is_a_strip_of_a_chip_along_the_foot_between_the_insets_that_the_floats_keep() {
        let slot = slot_in(area());
        assert_eq!((slot.x, slot.w, slot.h), (8.0 + INSET, 984.0 - 2.0 * INSET, 28.0));
        assert_eq!(slot.bottom(), area().bottom() - INSET, "it stands on the line that a float in a bottom corner stands on");
        assert_eq!(slot_in(Rect::new(0.0, 0.0, 10.0, 100.0)).w, 0.0, "an area that is narrower than its insets has no width, never a negative one");
    }

    #[test]
    fn the_drop_is_taken_by_the_slot_the_air_under_it_and_a_pull_over_it_and_by_nothing_else() {
        let (area, slot) = (area(), slot_in(area()));
        let middle = slot.x + slot.w / 2.0;
        assert!(over_slot(area, middle, slot.y + 1.0) && over_slot(area, middle, slot.bottom() - 1.0), "on the slot");
        assert!(over_slot(area, middle, slot.bottom() + 6.0) && over_slot(area, middle, area.bottom()), "on the air that the foot keeps under it");
        assert!(over_slot(area, middle, slot.y - PULL + 0.5), "within the pull over it");
        assert!(!over_slot(area, middle, slot.y - PULL - 1.0), "and not further up");
        assert!(!over_slot(area, slot.x - 1.0, slot.y + 4.0) && !over_slot(area, slot.right() + 1.0, slot.y + 4.0), "not beside it");
        assert!(!over_slot(area, middle, area.bottom() + 1.0), "not under the area");
        let takes = slot_takes(area);
        assert_eq!((takes.y, takes.bottom()), (slot.y - PULL, area.bottom()), "the box of the element is the box the pointer lights");
    }

    #[test]
    fn the_row_has_no_box_for_no_pane_and_one_chip_of_one() {
        assert_eq!(plan(area(), 0, Below::Nothing), None);
        let one = plan(area(), 1, Below::Nothing).expect("one chip");
        assert_eq!((one.chips.len(), one.more, one.content, one.most), (1, None, CHIP_W, 0.0));
        let chip = one.chip_at(0).expect("the chip");
        assert_eq!((chip.x, chip.w, chip.h), (area().x + INSET, CHIP_W, 28.0), "from the left inset, a chip tall");
        assert_eq!(chip.bottom(), area().bottom() - INSET, "on the line of the foot");
        assert_eq!(one.band.h, 28.0 + HEADROOM, "the box has room over the chip for it to rise");
        assert_eq!((one.band.x, one.band.w), (chip.x, CHIP_W), "and is as wide as the chips, so that a press beside it reaches the panes");
    }

    #[test]
    fn the_row_draws_the_newest_most_chips_and_counts_the_rest() {
        assert_eq!((drawn(0), drawn(1), drawn(MOST_CHIPS)), ((0, 0), (1, 0), (MOST_CHIPS, 0)));
        assert_eq!(drawn(MOST_CHIPS + 3), (MOST_CHIPS, 3));
        let many = plan(area(), MOST_CHIPS + 3, Below::Nothing).expect("a row");
        assert_eq!(many.chips.len(), MOST_CHIPS);
        let (more, chip) = many.more.expect("the count is a chip of its own");
        assert_eq!((more, chip.w, chip.h, chip.x), (3, MORE_W, H, 0.0), "the first chip of the row, a chip tall");
        assert_eq!(many.chips[0].x, MORE_W + GAP, "the chips stand after it");
    }

    #[test]
    fn eight_chips_are_longer_than_the_foot_and_are_taken_along_sideways() {
        let eight = plan(area(), 8, Below::Nothing).expect("eight chips");
        assert_eq!(eight.chips.len(), 8);
        assert_eq!(eight.content, 8.0 * CHIP_W + 7.0 * GAP);
        assert_eq!(eight.band.w, slot_in(area()).w, "the row is as wide as the foot lets, no more");
        assert_eq!(eight.most, eight.content - eight.band.w, "and can be taken along by the rest");
        assert!(eight.most > 0.0);
        for pair in eight.chips.windows(2) {
            assert_eq!(pair[1].x - pair[0].right(), GAP, "chips stand apart by the air of a lane");
        }
        // Six of them are what a window of 1000 holds: there is nothing to take along.
        let six = plan(area(), 6, Below::Nothing).expect("six chips");
        assert_eq!((six.most, six.band.w), (0.0, 6.0 * CHIP_W + 5.0 * GAP));
        // A window of 600 holds three and a part.
        let narrow = plan(Rect::new(8.0, 44.0, 584.0, 500.0), 8, Below::Nothing).expect("eight chips");
        assert_eq!(narrow.band.w, 584.0 - 2.0 * INSET);
        assert!(narrow.most > eight.most);
    }

    #[test]
    fn the_newest_are_drawn_and_the_older_ones_are_a_count_before_them() {
        let all = plan(area(), MOST_CHIPS, Below::Nothing).expect("the most");
        assert_eq!((all.chips.len(), all.more), (MOST_CHIPS, None), "as many as it draws are all of them");
        let past = plan(area(), MOST_CHIPS + 1, Below::Nothing).expect("one over");
        let (count, rect) = past.more.expect("a count");
        assert_eq!((past.chips.len(), count), (MOST_CHIPS, 1));
        assert_eq!((rect.x, rect.w), (0.0, MORE_W), "the count stands first");
        assert_eq!(past.chips[0].x, MORE_W + GAP, "and the chips after it");
        assert_eq!(past.content, MORE_W + GAP + MOST_CHIPS as f32 * CHIP_W + (MOST_CHIPS - 1) as f32 * GAP);
        assert_eq!(plan(area(), 100, Below::Nothing).and_then(|plan| plan.more).map(|(count, _)| count), Some(100 - MOST_CHIPS));
    }

    #[test]
    fn the_row_stands_one_lane_over_what_is_under_it() {
        let foot = area().bottom() - INSET;
        assert_eq!(row_top(area(), Below::Nothing), foot - H, "it has the foot");
        assert_eq!(row_top(area(), Below::Slot), foot - H - (H + GAP) , "over the slot, a lane up");
        assert_eq!(row_top(area(), Below::Strip), foot - H - (STRIP_H + GAP), "over the strip of the floats that are put away, a lane of its own up");
        // Over the slot it never stands on it: the least air between them is the air between two chips.
        let (chips, slot) = (plan(area(), 1, Below::Slot).and_then(|plan| plan.chip_at(0)).expect("a chip"), slot_in(area()));
        assert_eq!(slot.y - chips.bottom(), GAP);
        // The strip of the floats is at the same inset and 30 tall: the chips stand clear of it.
        let strip_top = area().bottom() - INSET - STRIP_H;
        let over_strip = plan(area(), 1, Below::Strip).and_then(|plan| plan.chip_at(0)).expect("a chip");
        assert_eq!(strip_top - over_strip.bottom(), GAP);
    }

    #[test]
    fn the_row_steps_back_only_over_the_line_that_is_typed_on_and_only_while_it_is_not_clear() {
        let row = plan(area(), 3, Below::Nothing).expect("three chips").band;
        let under = Rect::new(row.x + 20.0, row.y + 10.0, 8.0, 16.0);
        let away = Rect::new(row.x + 20.0, 100.0, 8.0, 16.0);
        assert!(steps_back(false, row, Some(under)), "over the cell of the cursor and not clear");
        assert!(!steps_back(true, row, Some(under)), "the pointer on it, a pane carried or a chip that came lately bring it back");
        assert!(!steps_back(false, row, Some(away)), "over an empty page it is whole");
        assert!(!steps_back(false, row, None), "and where nothing is known of where the person types");
        // The foot of a Thread is a band across the pane: any row along the foot lies over it.
        let thread = Rect::new(area().x, area().bottom() - 110.0, area().w, 110.0);
        assert!(steps_back(false, row, Some(thread)));
    }

    #[test]
    fn the_hop_goes_from_where_the_row_stood_to_where_it_stands() {
        assert_eq!(hop_top(100.0, 66.0, 0.0), 100.0);
        assert_eq!(hop_top(100.0, 66.0, 1.0), 66.0);
        assert_eq!(hop_top(100.0, 66.0, 0.5), 83.0);
    }

    #[test]
    fn what_the_chips_are_sized_in_is_the_ladder_of_the_frame() {
        assert_eq!(H, crate::design::rhythm::CONTROL);
        // The shape that a chip of this height has is the control's corner: the ladder goes from 6 to 10 at 28.
        const { assert!(H >= 28.0) };
        // Mended to the new fact (his A1046d, Rex Beta's numbers for the strip of the floats: chips 30 high and 8 apart): the two rows were one family at 6, and the strip's air is 8 now
        // while this row keeps its 6, as the item moved the strip and not this row. Whether this row follows it (H 28 to 30, GAP 6 to 8) is not decided.
        assert_eq!((GAP, super::super::super::float::strip::CHIP_GAP), (6.0, 8.0), "the air of the row of parked panes and the air of the strip of the floats");
    }
}
