//! What a divider does under the hand (the numbers are Rex Beta's): it takes the middle of its room when it is
//! dragged near it, and it keeps the cursor of a divider for as long as it is held, wherever the pointer goes.
//!
//! The middle: a divider that is dragged to within ten points of the middle of the room its split divides is put there, and once this drag has put it there it stays
//! until the pointer is sixteen points off, so a half is easy to find and a small shake of the hand does not lose it. A room whose half is ten points or less has no
//! middle to find. What the drag has done is one flag of each divider it holds (`Held::at_middle`): a divider picked up at an even split is not yet held.
//!
//! The tap (b3438): Rex Beta gives one soft tap on the trackpad (`NSHapticFeedbackManager`, the alignment pattern) each time a dragged divider snaps to the middle. GPUI has no
//! haptic call of its own, so the tap is the one that the rail's pull makes (`macos::tap`), asked on the move that takes the divider to the middle and moves it there, once for
//! each time (`takes_the_middle`), where the rail's `haptics` switch allows it. A Mac with no Force Touch trackpad feels nothing, as it does for the rail.
//!
//! The zone: the gap between two panes is eight points and is all the room a divider takes, but the place that takes hold of it is sixteen points across, the
//! gap and four points of each pane that borders it. The zone lies under the panes, so whatever a pane draws over its edge (a scrollbar, a button of its head, a
//! card) still takes its own press, and the divider has what they leave. Where dividers of the two ways meet there is one place more, over the places of the dividers
//! that meet, that takes hold of all of them (`junction_rect`, `Layout::junctions`): the pointer then pulls each along its own way.
//!
//! The cursor: the strip of a divider is eight points wide and a pointer that is quicker than a frame leaves it, so the pane it came to gave its own (the I-beam of
//! a terminal) in the middle of the drag. While a divider is held one layer that paints nothing and takes nothing from what lies under it covers the window and
//! carries the resize cursor of the divider's axis, and the cursor that GPUI has nearest to a frame's corner while dividers of both ways are held at a point.

use super::*;

/// How near the middle, in points of the room a split divides (its gap taken off), a dragged divider is taken to it.
pub(super) const CAPTURE: f32 = 10.0;
/// How near the middle a divider that this drag has taken there stays.
pub(super) const STAY: f32 = 16.0;
/// How many points across the place that takes hold of a divider is: wider than the eight points that the divider takes room for, so that it is easier to find.
pub(super) const HIT: f32 = 16.0;
/// How far the place reaches over each pane that borders the gap, in points: what `HIT` has over the gap, shared by its two sides.
pub(super) const REACH: f32 = (HIT - GAP) / 2.0;

/// The place that takes hold of the divider whose gap is `gap`: the gap widened by `reach` points on both sides, across the divider only (along it, it is the gap's own
/// length). A reach of nothing, or less, is the gap as it is.
pub(super) fn hit_rect(gap: Rect, axis: Axis, reach: f32) -> Rect {
    let by = reach.max(0.0);
    match axis {
        Axis::Columns => Rect::new(gap.x - by, gap.y, gap.w + 2.0 * by, gap.h),
        Axis::Rows => Rect::new(gap.x, gap.y - by, gap.w, gap.h + 2.0 * by),
    }
}

/// The place that takes hold of the dividers that meet at `at` (`layout::Junction::at`): a square of `HIT` points about it, which is the places of the dividers where
/// they cross and as much of each of them as that is.
pub(super) fn junction_rect((x, y): (f32, f32)) -> Rect {
    Rect::new(x - HIT / 2.0, y - HIT / 2.0, HIT, HIT)
}

/// The middle (`0.5`), when the pointer asks for `wanted` in a room of `usable` points and is near enough to it: within `CAPTURE` points, or `STAY` where the drag has
/// taken the divider there already (`held`). None where it is not, and where half the room is `CAPTURE` points or less.
pub(super) fn snapped(wanted: f32, usable: f32, held: bool) -> Option<f32> {
    if usable / 2.0 <= CAPTURE {
        return None;
    }
    let reach = if held { STAY } else { CAPTURE };
    ((wanted - 0.5).abs() * usable <= reach).then_some(0.5)
}

/// How far the share of a divider has to move for a move to be a snap: less than this is where it was.
const MOVED_LEAST: f32 = 0.001;

/// Whether a move of a drag has just taken the divider to the middle (b3438): the drag did not hold it there before the move (`held_before`), it does now (`held_now`), and the
/// share is not where it was already (`before` and `now`). A divider that is picked up at an even split is where it was, and one that stays at the middle while the hand shakes
/// is held already: neither is a snap, and a tap says that something moved.
pub(super) fn takes_the_middle(held_before: bool, held_now: bool, before: f32, now: f32) -> bool {
    held_now && !held_before && (now - before).abs() > MOVED_LEAST
}

/// The share that the first side of the split `parent` divides along `axis` takes when the pointer is at `position` (a window coordinate along the axis), and whether
/// the drag has taken the divider to the middle: the pointer's own share (`layout::ratio_for`, which keeps both sides over the least a pane may be), or the middle
/// where the pointer is near it. `held` is whether the drag had taken it there at the last move.
pub(super) fn dragged(parent: Rect, axis: Axis, position: f32, held: bool) -> (f32, bool) {
    let total = match axis {
        Axis::Columns => parent.w,
        Axis::Rows => parent.h,
    };
    let gap = pane_gap();
    let wanted = layout::ratio_for(parent, axis, gap, position);
    match snapped(wanted, (total - gap).max(1.0), held) {
        Some(middle) => (middle, true),
        None => (wanted, false),
    }
}

impl Workspace {
    /// How far the place that takes hold of a divider that runs `axis` reaches over the panes beside it, in points: `REACH`, and no more than the margin that a pane keeps round its
    /// content (`terminal.padding_x` at the sides, `padding_y` under the last row). Where a terminal's own view comes up to the edge it takes a press for a selection and does not
    /// stop it, so a divider that reached over it would be taken hold of and a selection begun by the same press.
    pub(super) fn divider_reach(&self, axis: Axis) -> f32 {
        REACH.min(match axis {
            Axis::Columns => self.config.terminal.room_x(),
            Axis::Rows => self.config.terminal.room_y(),
        })
    }

    /// The layer that carries the cursor of a divider that is held, or none while no divider is: it lies over the whole window, paints nothing and is no hit that the
    /// panes under it miss (it takes no mouse of its own, so the pointer's moves and its release go where they always went).
    pub(super) fn divider_shield(&self) -> Option<gpui_kit::AnyElement> {
        let Some(drag) = &self.drag else {
            probe::forget_exact("divider-shield");
            return None;
        };
        let shield = div().id("divider-shield").absolute().top_0().left_0().size_full();
        // GPUI has no cursor of four arrows for a frame's corner: the crosshair is the nearest, and it is what the point's place shows too.
        let shield = match drag.holds.first().map(|held| held.axis) {
            _ if drag.at_a_point() => shield.cursor_crosshair(),
            Some(Axis::Columns) => shield.cursor_col_resize(),
            Some(Axis::Rows) => shield.cursor_row_resize(),
            None => shield,
        };
        Some(probe::named(shield, || "divider-shield".to_string()).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A room of 800 points: a share of a half plus `points / 800` is that many points past the middle.
    fn at(points: f32) -> f32 {
        0.5 + points / 800.0
    }

    #[test]
    fn a_divider_dragged_to_within_ten_points_of_the_middle_takes_it() {
        for points in [0.0, 3.0, -3.0, 9.9, -9.9] {
            assert_eq!(snapped(at(points), 800.0, false), Some(0.5), "{points} points off");
        }
        for points in [10.5, -10.5, 40.0, -300.0] {
            assert_eq!(snapped(at(points), 800.0, false), None, "{points} points off is the pointer's own");
        }
    }

    #[test]
    fn a_divider_that_the_drag_took_there_keeps_the_middle_to_sixteen_points() {
        for points in [10.5, -12.0, 15.9, -15.9] {
            assert_eq!(snapped(at(points), 800.0, true), Some(0.5), "{points} points off, held");
        }
        for points in [16.5, -17.0, 60.0] {
            assert_eq!(snapped(at(points), 800.0, true), None, "{points} points off, held: let go");
        }
    }

    #[test]
    fn a_room_whose_half_is_ten_points_or_less_has_no_middle_to_find() {
        assert_eq!(snapped(0.55, 20.0, false), None, "half of 20 is 10");
        assert_eq!(snapped(0.55, 19.0, true), None, "and held makes no difference");
        assert_eq!(snapped(0.55, 21.0, false), Some(0.5), "half of 21 is a little over ten, and 0.55 of it is a point off the middle");
    }

    #[test]
    fn the_least_a_pane_may_be_still_rules_where_the_pointer_is_far_out() {
        let parent = Rect::new(0.0, 0.0, 808.0, 600.0);
        let (share, held) = dragged(parent, Axis::Columns, 5000.0, true);
        assert!(!held, "far out the divider is let go");
        assert!((share - (1.0 - layout::MIN_PANE / 800.0)).abs() < 1e-4, "and stops where the second pane is the least it may be: {share}");
        let (share, held) = dragged(parent, Axis::Columns, 4.0 + 400.0 + 6.0, false);
        assert!(held && share == 0.5, "the middle of an 808 point room (gap 8) is at 404, and 6 points past it is taken: {share} {held}");
    }
}
