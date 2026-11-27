//! Where the strip of the windows that are put away stands (`put_away_at`, b4149; after the corner that Rex Beta lets a person choose for its minimized floating windows):
//! ONE corner for the strip of every tab, the foot at the left until it is moved, so that nothing is different before a person asks. The strip is laid along that corner
//! (`strip::plan_at`); a chip that is carried and let go over a quarter of the panes takes the strip to the corner of that quarter; the row `Put-away windows` of Settings and
//! the command `Move put-away windows...` of the palette choose among the four. What is arithmetic is at the top and tested by its own tests; the window's side is below it.

use super::model::{Corner, corner_at};
use super::*;
use crate::config::PutAwayAt;
use crate::design;

/// The corner of the tab that a strip stands in when the setting says `at`.
pub(in crate::workspace) fn corner_of(at: PutAwayAt) -> Corner {
    match at {
        PutAwayAt::BottomLeft => Corner::BottomLeft,
        PutAwayAt::TopLeft => Corner::TopLeft,
        PutAwayAt::TopRight => Corner::TopRight,
        PutAwayAt::BottomRight => Corner::BottomRight,
    }
}

/// The word of the setting for a corner of the tab.
pub(in crate::workspace) fn put_away_of(corner: Corner) -> PutAwayAt {
    match corner {
        Corner::BottomLeft => PutAwayAt::BottomLeft,
        Corner::TopLeft => PutAwayAt::TopLeft,
        Corner::TopRight => PutAwayAt::TopRight,
        Corner::BottomRight => PutAwayAt::BottomRight,
    }
}

/// Where the strip goes when a chip is let go at `x`, `y` over the panes `area`: the corner of the quarter that the point is in (`model::corner_at`, the rule that a float let go
/// near a corner follows). A point outside the panes is in the quarter that it is nearest to.
pub(in crate::workspace) fn snap(area: Rect, x: f32, y: f32) -> PutAwayAt {
    put_away_of(corner_at(area, x, y))
}

/// The quarter of `area` that `corner` has: the box in which a drop is the choice of that corner, and the box that is washed while a chip is over it.
pub(in crate::workspace) fn quarter(area: Rect, corner: Corner) -> Rect {
    let (across, down) = (area.w / 2.0, area.h / 2.0);
    Rect::new(if corner.at_left() { area.x } else { area.x + across }, if corner.at_top() { area.y } else { area.y + down }, across, down)
}

/// A chip that is carried: what it says, for the card that follows the pointer. The strip is what the drag moves, so the drag holds no pane: no pane is lifted by it and no zone of a pane
/// takes its drop (the zones of a pane take a `DraggedPane`).
#[derive(Clone)]
pub(in crate::workspace) struct DraggedChip {
    pub label: SharedString,
}

impl Workspace {
    /// The strip goes to `at`: what the drop of a chip and a pick in the list of the palette do. It is the setting that Settings writes (`WorkspaceEvent::Setting`), so that the file, a page
    /// of Settings that is open and every window follow as they do for a press there. The corner that the strip is in already asks for nothing.
    pub(in crate::workspace) fn put_away_to(&mut self, at: PutAwayAt, cx: &mut Context<Self>) {
        if at != self.config.put_away_at {
            cx.emit(WorkspaceEvent::Setting(Pick::PutAwayAt(at)));
        }
    }

    /// A chip was let go over another chip of the strip, or over the `+N` one: the corner is read from where the pointer is, as it is for a drop on the panes.
    pub(in crate::workspace) fn drop_chip(&mut self, area: Rect, window: &mut Window, cx: &mut Context<Self>) {
        let at = window.mouse_position();
        let (x, y) = (crate::scale::design(f32::from(at.x)), crate::scale::design(f32::from(at.y)));
        self.put_away_to(snap(area, x, y), cx);
    }

    /// The four quarters of the panes that take a chip that is carried. They stand only while something is carried (`has_active_drag`) and only for a strip that is drawn, under its chips; each
    /// has no paint of its own and is washed while the chip is over it, and a drop on it is the choice of its corner.
    pub(in crate::workspace) fn render_put_away_zones(&self, area: Rect, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        if !cx.has_active_drag() {
            return Vec::new();
        }
        let theme = self.theme;
        Corner::ALL
            .into_iter()
            .map(|corner| {
                let zone = quarter(area, corner);
                let at = put_away_of(corner);
                probe::named(
                    div()
                        .absolute()
                        .left(px(zone.x))
                        .top(px(zone.y))
                        .w(px(zone.w))
                        .h(px(zone.h))
                        .drag_over::<DraggedChip>(move |style, _, _, _| style.bg(design::drop_wash(&theme, design::DROP_BOX_WASH)))
                        .on_drop(cx.listener(move |this, _: &DraggedChip, _, cx| this.put_away_to(at, cx))),
                    move || format!("put-away-zone-{}", corner.word()),
                )
                .into_any_element()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::model::INSET;
    use super::super::strip::{CHIP_GAP, CHIP_MIN_W, MORE_W, plan_at, row_at};
    use super::*;

    fn area() -> Rect {
        Rect::new(40.0, 50.0, 1000.0, 700.0)
    }

    /// Whether the boxes lie in one row: the same top and the same height.
    fn is_one_row(rects: &[Rect]) -> bool {
        rects.windows(2).all(|pair| (pair[0].y - pair[1].y).abs() < 0.001 && (pair[0].h - pair[1].h).abs() < 0.001)
    }

    #[test]
    fn the_four_words_and_the_four_corners_are_the_same_four() {
        let all = [PutAwayAt::BottomLeft, PutAwayAt::TopLeft, PutAwayAt::TopRight, PutAwayAt::BottomRight];
        for at in all {
            assert_eq!(put_away_of(corner_of(at)), at, "{at:?} and back");
        }
        let corners: Vec<Corner> = all.into_iter().map(corner_of).collect();
        assert!(Corner::ALL.iter().all(|corner| corners.contains(corner)), "every corner is the strip's place for one of the four words");
        assert_eq!(corner_of(PutAwayAt::default()), Corner::BottomLeft, "the foot at the left is the place the strip always had");
    }

    #[test]
    fn a_chip_let_go_takes_the_strip_to_the_corner_of_the_quarter_it_is_let_go_in() {
        let area = area();
        for (x, y, wanted) in [
            (60.0, 70.0, PutAwayAt::TopLeft),
            (1000.0, 80.0, PutAwayAt::TopRight),
            (100.0, 700.0, PutAwayAt::BottomLeft),
            (900.0, 650.0, PutAwayAt::BottomRight),
            // The middle of the panes is in the quarter that is right and under it, and a point outside the panes is in the quarter it is nearest to.
            (540.0, 400.0, PutAwayAt::BottomRight),
            (539.9, 399.9, PutAwayAt::TopLeft),
            (-30.0, -30.0, PutAwayAt::TopLeft),
            (5000.0, -30.0, PutAwayAt::TopRight),
            (-30.0, 5000.0, PutAwayAt::BottomLeft),
            (5000.0, 5000.0, PutAwayAt::BottomRight),
        ] {
            assert_eq!(snap(area, x, y), wanted, "let go at {x}, {y}");
        }
    }

    #[test]
    fn the_quarters_cover_the_panes_once_and_each_holds_the_points_that_choose_its_corner() {
        let area = area();
        let quarters: Vec<(Corner, Rect)> = Corner::ALL.into_iter().map(|corner| (corner, quarter(area, corner))).collect();
        let sum: f32 = quarters.iter().map(|(_, rect)| rect.w * rect.h).sum();
        assert!((sum - area.w * area.h).abs() < 0.01, "four quarters make the whole: {sum}");
        for (corner, rect) in &quarters {
            let (x, y) = rect.center();
            assert_eq!(snap(area, x, y), put_away_of(*corner), "the middle of the quarter of {corner:?}");
            assert!(rect.x >= area.x && rect.right() <= area.right() + 0.01 && rect.y >= area.y && rect.bottom() <= area.bottom() + 0.01, "{corner:?} is inside the panes");
        }
        for (ix, (_, one)) in quarters.iter().enumerate() {
            for (_, other) in &quarters[ix + 1..] {
                let overlap = one.x < other.right() - 0.01 && other.x < one.right() - 0.01 && one.y < other.bottom() - 0.01 && other.y < one.bottom() - 0.01;
                assert!(!overlap, "{one:?} and {other:?} lie over each other");
            }
        }
    }

    #[test]
    fn a_strip_at_the_left_begins_at_the_corner_and_goes_right_and_the_heads_move_only_a_strip_at_the_top() {
        let area = area();
        let at_the_foot = plan_at(area, 3, &[], Corner::BottomLeft, 0.0).expect("a plan");
        assert!(at_the_foot.row.y > area.y + area.h / 2.0, "the foot of the panes is the lower half: {:?}", at_the_foot.row);
        assert!(at_the_foot.row.x >= area.x && at_the_foot.row.bottom() <= area.bottom(), "and the row is inside the panes: {:?}", at_the_foot.row);
        assert!(at_the_foot.chips[0].x.abs() < 0.001, "its first chip is at the corner: {:?}", at_the_foot.chips);
        assert!(at_the_foot.chips.windows(2).all(|pair| pair[1].x >= pair[0].right()), "and the others follow it to the right: {:?}", at_the_foot.chips);
        assert!(is_one_row(&at_the_foot.chips));
        // The room that the heads of the panes take is the room of a strip at the top: a strip at the foot is the same for any heads.
        for heads in [0.0, 37.0, 90.0] {
            assert_eq!(plan_at(area, 3, &[], Corner::BottomLeft, heads), Some(at_the_foot.clone()), "{heads} of heads");
        }
    }

    #[test]
    fn a_strip_at_the_right_stands_against_the_right_edge_with_the_first_chip_at_the_corner() {
        let area = area();
        let left = plan_at(area, 3, &[], Corner::BottomLeft, 0.0).expect("a plan");
        let right = plan_at(area, 3, &[], Corner::BottomRight, 0.0).expect("a plan");
        let band = row_at(area, Corner::BottomRight, 0.0);
        assert_eq!(right.row.w, left.row.w, "the same row, laid at the other end");
        assert!((right.row.right() - band.right()).abs() < 0.001, "the row ends where the room along the foot ends: {:?} in {band:?}", right.row);
        assert!((right.row.y - left.row.y).abs() < 0.001, "and stands on the same line");
        // The first chip is the one at the corner, the next one beside it towards the middle: the order of the chips is the order of the corner.
        assert!((right.chips[0].right() - right.row.w).abs() < 0.001, "the first chip is at the right end of the row: {:?}", right.chips);
        assert!(right.chips.windows(2).all(|pair| pair[1].right() <= pair[0].x + 0.001), "the chips follow each other leftwards: {:?}", right.chips);
        assert!(is_one_row(&right.chips));
        assert_eq!(right.more, None);
    }

    #[test]
    fn what_has_no_room_is_the_plus_chip_at_the_far_end_of_the_row_whichever_end_that_is() {
        let narrow = Rect::new(0.0, 0.0, 2.0 * INSET + 2.0 * CHIP_MIN_W + CHIP_GAP + MORE_W + 4.0, 400.0);
        let left = plan_at(narrow, 5, &[], Corner::TopLeft, 37.0).expect("a plan");
        let right = plan_at(narrow, 5, &[], Corner::TopRight, 37.0).expect("a plan");
        let ((count, plus), (also, there)) = (left.more.expect("some have no room"), right.more.expect("some have no room"));
        assert_eq!((count, left.chips.len()), (also, right.chips.len()), "the same chips have room at either end");
        assert!(left.chips.iter().all(|chip| chip.right() <= plus.x), "at the left the `+N` chip is the last: {plus:?} after {:?}", left.chips);
        assert!(right.chips.iter().all(|chip| chip.x >= there.right()), "at the right the `+N` chip is the last: {there:?} before {:?}", right.chips);
        assert!(there.x.abs() < 0.001, "and it is the end of the row that is farthest from the corner: {there:?}, {:?}", right.row);
        assert!(right.row.right() <= narrow.right(), "the row is inside the panes: {:?}", right.row);
    }

    #[test]
    fn a_strip_at_the_top_stands_under_the_heads_of_the_panes_and_in_one_row() {
        let area = area();
        let heads = 37.0;
        for corner in [Corner::TopLeft, Corner::TopRight] {
            let plan = plan_at(area, 3, &[], corner, heads).expect("a plan");
            assert!(plan.row.y >= area.y + heads, "{corner:?}: below the heads of the panes, which it covers none of: {:?}", plan.row);
            assert!(plan.row.bottom() <= area.bottom(), "{corner:?}: inside the panes");
            assert!(plan.row.y < area.y + area.h / 2.0, "{corner:?}: and it is the upper half that it stands in: {:?}", plan.row);
            assert!(is_one_row(&plan.chips));
            assert!(plan.chips.iter().all(|chip| chip.y == 0.0), "{corner:?}: the boxes of the chips are the row's own");
            let taller = plan_at(area, 3, &[], corner, heads + 20.0).expect("a plan");
            assert!((taller.row.y - plan.row.y - 20.0).abs() < 0.001, "{corner:?}: the row goes down with the heads");
        }
    }

    #[test]
    fn a_float_that_is_drawn_in_the_way_leaves_the_widest_free_stretch_to_the_strip_at_either_side() {
        let area = area();
        // A float in the middle of the room along the foot: the stretch at its left is wider than the one at its right.
        let float = Rect::new(600.0, 400.0, 380.0, 340.0);
        for corner in [Corner::BottomLeft, Corner::BottomRight] {
            let plan = plan_at(area, 2, &[float], corner, 0.0).expect("a plan");
            assert!(plan.row.right() <= float.x + 0.001 || plan.row.x >= float.right() - 0.001, "{corner:?}: the row is clear of the float: {:?}", plan.row);
        }
        // A float that lies across the middle of the room leaves two stretches of the same width: the strip takes the one at its own corner.
        let band = row_at(area, Corner::BottomLeft, 0.0);
        let middle = Rect::new(band.x + band.w / 2.0 - 88.0, 400.0, 176.0, 340.0);
        let left = plan_at(area, 1, &[middle], Corner::BottomLeft, 0.0).expect("a plan");
        let right = plan_at(area, 1, &[middle], Corner::BottomRight, 0.0).expect("a plan");
        assert!(left.row.right() <= middle.x, "at the left corner the strip is at the left of the float: {:?} and {middle:?}", left.row);
        assert!(right.row.x >= middle.right(), "at the right corner it is at the right of it: {:?} and {middle:?}", right.row);
    }
}
