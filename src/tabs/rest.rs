//! Where a strip that scrolls comes to rest, so that it begins on a whole tab. The tabs of a crowd are cells of one width, made so that a whole number of them fill the strip, and the chips of
//! a Manager's helpers stand among them with a room of their own (`Workspace::helper_chips_room`). That room is kept back when the cells are made, so that the first view shows whole cells;
//! a view that is past the chips has it to spare, and a strip that is scrolled to its end begins on the tail of a cell, with the first seventy to a hundred points of the capsule empty. The two
//! answers are here, from where the chips really stand and with no window in it, so that every case is a test: `free_end` is the room the strip's end leaves free after its last chip so that the
//! view that shows the last chip begins on a whole one, and `rest_at` is the place a strip is put at when it settles: the left edge of a chip, with the tab in front whole in the view.

/// A chip of the strip as the layout put it: its left and its right edge, from the left edge of the first chip, in the window's own points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub left: f32,
    pub right: f32,
}

/// How far a place may be from an edge and still stand on it: the layout rounds each box to a whole point.
const SLACK: f32 = 0.5;

/// What a chip may show of itself at the strip's edge and still be taken for the rounding of the layout, in points: cells that were made a few points short of the strip leave the view's
/// edge in the gap before a cell or over the last points of the one before it, and nothing there is worth a room of its own.
const SLIVER: f32 = 8.0;

/// How far the strip's chips must pass its view before it scrolls at all, in points: the strip's own measure, which `Workspace::shadow_room`, the list of all tabs and the room kept free
/// after the last chip all ask. The layout rounds each box to a whole point, so a row that fits can measure a point past its view; a gap between two chips (3.5) is a scroll, and nothing in
/// the strip adds one to a row that fits (the picture of a closed tab takes its gap back from its left edge for that reason: `Workspace::chip_leaving`).
pub const SCROLLS: f32 = 2.0;

/// The room to leave free after the last chip, in points, so that the strip's end is the left edge of a chip: nothing where the strip does not scroll, and nothing where the view at its
/// end already begins on a chip, in the gap before one, or over no more than a sliver of the chip before. `chips` is every child of the strip but that room, `view` how wide the strip is.
///
/// The strip at its end shows the last `view` points of its chips. If the first of them falls inside a chip, that chip shows its tail, which is empty, and the strip begins on it. It is
/// let go on to the left edge of the next chip instead, and that is what is returned: how far that edge is past the one the end of the chips gave. Where the chips are all cells of one
/// width that fill the strip, the view begins on a cell by itself and this is nothing, so a strip of plain tabs is laid out as it was. A strip that scrolls by less than that way keeps none
/// either: the room would be more than the scroll, and with it in the strip it would not scroll at all.
pub fn free_end(chips: &[Span], view: f32) -> f32 {
    let Some(end) = chips.iter().map(|chip| chip.right).reduce(f32::max) else { return 0.0 };
    if view.is_nan() || view <= 0.0 || end <= view + SCROLLS {
        return 0.0;
    }
    let begins = end - view;
    if !chips.iter().any(|chip| chip.left < begins - 1.0 && chip.right > begins + SLIVER) {
        return 0.0;
    }
    let next = chips.iter().map(|chip| chip.left).filter(|left| *left >= begins - 1.0).reduce(f32::min);
    let room = next.map_or(0.0, |left| (left - begins).floor().max(0.0));
    // A room as large as the scroll itself is no room at all: with it in the strip it would not scroll, the room would go, and the strip would scroll again, frame after frame.
    if room >= begins { 0.0 } else { room }
}

/// The place to put a strip at when it settles, as how far it is scrolled from its start: the left edge of a chip, the nearest to `at` (where it is now). The end of the strip counts as
/// one, `most` being how far the strip scrolls and `view` how wide it is. Of the places that show the chip in front whole (`keep`, its place among `chips`), only those are asked, as long as
/// there is one: a tab in front that is in view stays in view, and one that is not is brought in with the strip standing on a whole tab, which a scroll to the nearest edge would not do.
pub fn rest_at(chips: &[Span], most: f32, view: f32, at: f32, keep: Option<usize>) -> f32 {
    if chips.is_empty() || most.is_nan() || most <= 0.0 {
        return 0.0;
    }
    let at = if at.is_nan() { 0.0 } else { at.clamp(0.0, most) };
    let mut places: Vec<f32> = chips.iter().map(|chip| chip.left).filter(|left| *left <= most + SLACK).map(|left| left.clamp(0.0, most)).collect();
    places.push(most);
    if let Some(front) = keep.and_then(|ix| chips.get(ix)) {
        let whole: Vec<f32> = places.iter().copied().filter(|place| *place <= front.left + SLACK && *place + view >= front.right - SLACK).collect();
        if !whole.is_empty() {
            places = whole;
        }
    }
    places.into_iter().min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs())).unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chips from `(left, width)` pairs.
    fn row(chips: &[(f32, f32)]) -> Vec<Span> {
        chips.iter().map(|(left, width)| Span { left: *left, right: left + width }).collect()
    }

    /// Twelve cells of 144 points with 4 between them: a whole number of them (four, 588 points) fill a strip.
    fn cells() -> Vec<Span> {
        (0..12).map(|ix| Span { left: ix as f32 * 148.0, right: ix as f32 * 148.0 + 144.0 }).collect()
    }

    /// Four cells, a chip of 70 points a gap after them (a Manager's helpers), and four cells after that: the cells were made for a strip that has the chip in it, so a strip of 610 points
    /// that is past the chip shows its last cells and a piece of the chip.
    fn with_a_chip() -> Vec<Span> {
        row(&[(0.0, 144.0), (148.0, 144.0), (296.0, 144.0), (444.0, 144.0), (592.0, 70.0), (666.0, 144.0), (814.0, 144.0), (962.0, 144.0), (1110.0, 144.0)])
    }

    #[test]
    fn cells_that_fill_the_view_begin_on_a_cell_at_the_end_and_need_no_free_end() {
        // 12 cells end at 1772; a view of 588 begins at 1184, the left edge of the ninth.
        assert_eq!(free_end(&cells(), 588.0), 0.0);
    }

    #[test]
    fn a_view_that_begins_in_the_gap_or_a_few_points_over_the_cell_before_is_the_rounding_of_the_layout() {
        // 594 begins at 1178, 2 points before the eighth cell's right edge (1180): a sliver of that cell shows, nothing to give a room for.
        assert_eq!(free_end(&cells(), 594.0), 0.0);
        // 590 begins at 1182, in the gap between the eighth cell and the ninth (which stands from 1184).
        assert_eq!(free_end(&cells(), 590.0), 0.0);
    }

    #[test]
    fn a_view_that_begins_inside_the_chip_before_the_last_cells_leaves_the_room_to_the_next_edge() {
        // The chips end at 1254; a view of 610 begins at 644, 52 points into the chip that stands from 592 to 662. The next edge is the cell at 666, 22 points on.
        assert_eq!(free_end(&with_a_chip(), 610.0), 22.0);
    }

    #[test]
    fn a_view_that_begins_on_the_tail_of_a_cell_leaves_the_room_to_the_next_edge() {
        // A cell, a chip of 100, five cells: they end at 988, a view of 620 begins at 368, inside the cell that stands from 252 to 396, and the next edge is the cell at 400.
        let chips = row(&[(0.0, 144.0), (148.0, 100.0), (252.0, 144.0), (400.0, 144.0), (548.0, 144.0), (696.0, 144.0), (844.0, 144.0)]);
        assert_eq!(free_end(&chips, 620.0), 32.0);
    }

    #[test]
    fn the_room_and_the_next_edge_make_the_end_of_the_strip_that_edge() {
        // What the strip scrolls to with the room (the chips' end, the room, less the view) is the left edge of the chip that begins the view.
        let (chips, view) = (with_a_chip(), 610.0);
        let free = free_end(&chips, view);
        assert_eq!(1254.0 + free - view, 666.0);
    }

    #[test]
    fn a_strip_that_scrolls_by_less_than_the_way_to_the_next_chip_keeps_nothing_free() {
        // Two chips and a sliver of a third end 3.5 points past a view of 220: the room to the next chip would be 100, far more than the scroll, and with it the strip would not scroll at all.
        let chips = row(&[(0.0, 100.0), (104.0, 100.0), (208.0, 15.5)]);
        assert_eq!(free_end(&chips, 220.0), 0.0);
    }

    #[test]
    fn a_strip_that_does_not_scroll_keeps_nothing_free() {
        assert_eq!(free_end(&with_a_chip(), 2000.0), 0.0, "all the chips are in the view");
        assert_eq!(free_end(&with_a_chip(), 1254.0), 0.0, "they fill it");
        // The line that followed this one (3.5 points past the view is a tolerance too) is gone with the tolerance it pinned: a row that fits no longer measures a gap.
        assert_eq!(free_end(&with_a_chip(), 1253.0), 0.0, "a point past the view is the strip's own tolerance (it scrolls from 2)");
    }

    #[test]
    fn a_strip_that_passes_its_view_by_three_points_rests_at_its_end_with_the_last_tab_whole_and_no_room_after_it() {
        // The chips end 3 points past a view of 1251. The last chip (1110 to 1254) is whole in the view only at the very end of the strip, which is a place of its own and not a chip's edge.
        assert_eq!(rest_at(&with_a_chip(), 3.0, 1251.0, 0.0, Some(8)), 3.0);
        // No room is kept free after it: the way to the next chip would be more than the scroll, and with the room in the strip it would not scroll at all.
        assert_eq!(free_end(&with_a_chip(), 1251.0), 0.0);
    }

    #[test]
    fn no_chips_and_no_view_keep_nothing_free() {
        assert_eq!(free_end(&[], 600.0), 0.0);
        assert_eq!(free_end(&with_a_chip(), 0.0), 0.0);
        assert_eq!(free_end(&with_a_chip(), f32::NAN), 0.0);
        assert_eq!(free_end(&with_a_chip(), -10.0), 0.0);
    }

    #[test]
    fn a_strip_rests_on_the_chip_nearest_to_where_it_is() {
        // 12 cells scroll 1184 points in a view of 588.
        assert_eq!(rest_at(&cells(), 1184.0, 588.0, 300.0, None), 296.0);
        assert_eq!(rest_at(&cells(), 1184.0, 588.0, 380.0, None), 444.0);
        assert_eq!(rest_at(&cells(), 1184.0, 588.0, 0.0, None), 0.0);
    }

    #[test]
    fn a_strip_scrolled_past_its_end_rests_at_the_end() {
        assert_eq!(rest_at(&cells(), 1184.0, 588.0, 5000.0, None), 1184.0);
        // The end is a place of its own where no chip's edge stands on it (cells that were a few points short): the strip rests there and not a cell before.
        assert_eq!(rest_at(&cells(), 1180.0, 588.0, 1180.0, None), 1180.0);
    }

    #[test]
    fn a_strip_that_does_not_scroll_rests_at_its_start() {
        assert_eq!(rest_at(&cells(), 0.0, 2000.0, 300.0, None), 0.0);
        assert_eq!(rest_at(&[], 100.0, 600.0, 50.0, None), 0.0);
    }

    #[test]
    fn the_tab_in_front_is_in_the_view_whole_where_the_strip_can_be_put_so() {
        // The tenth cell stands from 1332 to 1476; of the places that show all of it in a view of 588 (from 888) the nearest to the start is the one that is asked.
        assert_eq!(rest_at(&cells(), 1184.0, 588.0, 0.0, Some(9)), 888.0);
        // From the end of the strip it is the one that stands nearest to it, and the front cell is in view there too.
        assert_eq!(rest_at(&cells(), 1184.0, 588.0, 1184.0, Some(9)), 1184.0);
        // A front cell that is in view where the strip is does not move it.
        assert_eq!(rest_at(&cells(), 1184.0, 588.0, 296.0, Some(3)), 296.0);
    }

    #[test]
    fn the_last_tab_in_front_puts_the_strip_at_its_end_beyond_the_chip_that_the_cells_were_made_for() {
        // With the room that `free_end` gives the strip scrolls 666 points; the last cell (1110 to 1254) is whole in the view only from 644, and the chip's own edge at 592 is not one of those.
        let chips = with_a_chip();
        assert_eq!(rest_at(&chips, 666.0, 610.0, 644.0, Some(8)), 666.0);
        assert_eq!(rest_at(&chips, 666.0, 610.0, 600.0, Some(8)), 666.0);
    }

    #[test]
    fn a_front_tab_that_no_place_shows_whole_does_not_hold_the_strip() {
        // A chip wider than the view is whole from no place; the strip rests on the nearest edge as if none were in front.
        let chips = row(&[(0.0, 2000.0), (2004.0, 144.0)]);
        assert_eq!(rest_at(&chips, 1548.0, 600.0, 10.0, Some(0)), 0.0);
        assert_eq!(rest_at(&cells(), 1184.0, 588.0, 300.0, Some(40)), 296.0, "a place that is not among the chips asks nothing");
    }
}
