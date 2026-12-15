//! Which ends of the strip of tabs fade. An end fades only where the strip's edge CUTS a chip: a chip that runs past the edge, so that the fade says "this tab goes on". A strip that
//! shows whole chips (the ones that fill it exactly, with the rest behind the list of all tabs) has nothing cut, and a fade there lay over the tab that is the only one in view, and over its x
//! (b4535). The reference window's strip does the same: its fade is on the surface that the edge cuts and on no other (the leading one is on where the offset is past a hundredth of a
//! point, the trailing one where the content is wider than the viewport by that much beyond the offset), so nothing is faded where nothing is cut.

/// Whether a chip that stands from `from` to `to` is cut by the strip's left edge (`at_start`) or by its right edge, the strip being the span `view` (`left`, `right`), all in the same
/// points and with the scroll already added. A chip is cut when it runs past the edge by more than a point and still stands in the strip by more than a point. A chip that stands whole
/// against the edge (what scrolling a tab into view leaves) is not cut, and neither is the next one, which stands wholly past it.
pub(super) fn cut_by((left, right): (f32, f32), (from, to): (f32, f32), at_start: bool) -> bool {
    if at_start { from < left - 1.0 && to > left + 1.0 } else { to > right + 1.0 && from < right - 1.0 }
}

/// The ends of the strip that are drawn with a fade, `(start, end)`: an end that the strip goes on past (`goes_on`), that cuts a chip (`cut`), and where a fade can lie (`covers`: the
/// ground it ends in is solid, which the Glass's is not, so it has none, unless the tabs are in a capsule, whose fill is). The same in a capsule and in the flat strip.
pub(super) fn faded_ends(goes_on: (bool, bool), cut: (bool, bool), covers: bool) -> (bool, bool) {
    (covers && goes_on.0 && cut.0, covers && goes_on.1 && cut.1)
}

/// Which faded ends of the strip lie at an end of their capsule, `(start, end)`: there the fade's outer corners are the capsule's own round ones (`bar::edge_fade`). The strip begins the
/// capsule unless the row of pinned tabs or the machines' chips stand before it (`tabs_before`), and it ends it unless the list of all tabs stands after it (`list_after`). Where the strip
/// is cut in the middle of the capsule the fade is square: a round one leaves the corners of what lies under it showing there, and the plate of a Manager's group stood out of the end of a
/// crowded strip as a block with square corners.
pub(super) fn round_ends(in_capsule: bool, tabs_before: bool, list_after: bool) -> (bool, bool) {
    (in_capsule && !tabs_before, in_capsule && !list_after)
}

/// One chip of the strip as the layout put it, in the same points as the strip's view and with the scroll already added: where it begins and ends, and how many tabs it stands for (a project
/// folded into one chip stands for all of its own tabs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Chip {
    pub from: f32,
    pub to: f32,
    pub tabs: usize,
}

/// What lies out of sight past one end of the strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Beyond {
    /// How many tabs.
    pub tabs: usize,
    /// The chip nearest to the edge, which is the one that scrolling that way shows next.
    pub nearest: Option<usize>,
}

impl Beyond {
    /// Whether anything is said at this end at all: there is a chip out of sight there.
    pub fn told(self) -> bool {
        self.nearest.is_some() && self.tabs > 0
    }
}

/// What is out of sight at each end of the strip, `(start, end)`, for chips laid out as `chips` in the order the strip has them and a view from `left` to `right`. A chip is out of sight when less
/// of it than `seen` stands in the view: what is left of it under the fade at the edge is a piece that cannot be read, so it is told with the ones that are gone (a chip narrower than `seen` is in
/// sight when all of it is). Which end it is told at is the one it is nearer to. A view that has no width yet (the strip is not laid out) has nothing out of sight.
pub(super) fn out_of_sight((left, right): (f32, f32), chips: &[Chip], seen: f32) -> (Beyond, Beyond) {
    let (mut start, mut end) = (Beyond::default(), Beyond::default());
    if right - left <= 0.0 {
        return (start, end);
    }
    let middle = (left + right) / 2.0;
    for (at, chip) in chips.iter().enumerate() {
        let least = seen.min(chip.to - chip.from);
        let shown = chip.to.min(right) - chip.from.max(left);
        if shown >= least - 1.0 {
            continue;
        }
        if (chip.from + chip.to) / 2.0 < middle {
            // The chips come in order, so the last one found at the start is the nearest to it.
            start.tabs += chip.tabs;
            start.nearest = Some(at);
        } else {
            end.tabs += chip.tabs;
            end.nearest = end.nearest.or(Some(at));
        }
    }
    (start, end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fade_is_round_only_at_an_end_of_the_capsule() {
        assert_eq!(round_ends(true, false, false), (true, true), "the strip alone in its capsule: both ends are the capsule's");
        assert_eq!(round_ends(true, false, true), (true, false), "the list of all tabs after it: the right end is cut in the middle of the capsule");
        assert_eq!(round_ends(true, true, false), (false, true), "pinned tabs before it: so is the left end");
        assert_eq!(round_ends(true, true, true), (false, false));
        assert_eq!(round_ends(false, false, false), (false, false), "no capsule, no round end");
    }

    /// A strip from 250 to 452 that holds exactly one chip of 202 points, as a window of 700 does, with the next chip four points past its end.
    const VIEW: (f32, f32) = (250.0, 452.0);

    #[test]
    fn a_chip_that_fills_the_strip_exactly_is_cut_by_neither_end_and_the_next_one_past_the_edge_is_not_cut() {
        assert!(!cut_by(VIEW, (250.0, 452.0), false), "the chip that fills the strip stands whole against the right end");
        assert!(!cut_by(VIEW, (250.0, 452.0), true), "and whole against the left one");
        assert!(!cut_by(VIEW, (456.0, 658.0), false), "the next chip stands wholly past the right end: it is out of sight and nothing of it is cut");
        assert!(!cut_by(VIEW, (46.0, 248.0), true), "the one before the first stands wholly past the left end");
    }

    #[test]
    fn a_chip_that_runs_past_an_end_is_cut_by_it_and_only_by_that_end() {
        assert!(cut_by(VIEW, (400.0, 602.0), false), "a chip that begins inside and ends past the right end is cut by it");
        assert!(!cut_by(VIEW, (400.0, 602.0), true), "and not by the left one");
        assert!(cut_by(VIEW, (150.0, 352.0), true), "a chip that begins before the left end and ends inside is cut by it");
        assert!(!cut_by(VIEW, (150.0, 352.0), false));
    }

    #[test]
    fn a_chip_past_an_end_by_a_hair_is_the_rounding_of_a_layout_and_no_cut() {
        assert!(!cut_by(VIEW, (251.0, 452.9), false), "a point over is the rounding of the layout");
        assert!(!cut_by(VIEW, (249.1, 451.0), true));
        assert!(!cut_by(VIEW, (451.5, 600.0), false), "a chip with half a point of itself in the strip is not in it");
    }

    #[test]
    fn an_end_fades_where_the_strip_goes_on_and_a_chip_is_cut_and_the_ground_covers_and_in_no_other_case() {
        for goes_on in [(false, false), (true, false), (false, true), (true, true)] {
            for cut in [(false, false), (true, false), (false, true), (true, true)] {
                let want = (goes_on.0 && cut.0, goes_on.1 && cut.1);
                assert_eq!(faded_ends(goes_on, cut, true), want, "goes on {goes_on:?}, cut {cut:?}");
                assert_eq!(faded_ends(goes_on, cut, false), (false, false), "no ground to fade into: no fade at all (goes on {goes_on:?}, cut {cut:?})");
            }
        }
    }

    #[test]
    fn the_only_chip_in_view_with_the_rest_behind_the_list_of_all_tabs_has_no_fade_over_it() {
        // 700 points wide: one whole chip in a strip of its width, five tabs, the strip goes on at the right end.
        let goes_on = (false, true);
        let cut = (cut_by(VIEW, (250.0, 452.0), true), (0..5).any(|ix| cut_by(VIEW, (250.0 + 206.0 * ix as f32, 452.0 + 206.0 * ix as f32), false)));
        assert_eq!(faded_ends(goes_on, cut, true), (false, false));
        // Scrolled by half a chip: the chip is cut by both ends, and both fade where the strip goes on past them.
        let cut = (cut_by(VIEW, (147.0, 349.0), true), cut_by(VIEW, (353.0, 555.0), false));
        assert_eq!(faded_ends((true, true), cut, true), (true, true));
    }

    /// `count` chips of 100 points with four between them, the first at `first`, each standing for one tab.
    fn row(count: usize, first: f32) -> Vec<Chip> {
        (0..count).map(|ix| Chip { from: first + 104.0 * ix as f32, to: first + 104.0 * ix as f32 + 100.0, tabs: 1 }).collect()
    }

    /// What `out_of_sight` says as `(tabs and nearest chip at the start, tabs and nearest chip at the end)`.
    fn told(view: (f32, f32), chips: &[Chip], seen: f32) -> ((usize, Option<usize>), (usize, Option<usize>)) {
        let (start, end) = out_of_sight(view, chips, seen);
        ((start.tabs, start.nearest), (end.tabs, end.nearest))
    }

    #[test]
    fn what_is_out_of_sight_at_each_end_is_counted_in_tabs_with_the_nearest_chip_named() {
        // The view is 520 wide: five whole chips of the fourteen stand in it when it is at the start, and a chip stands in it when more than a fade's worth (28) of it does.
        let chips = row(14, 0.0);
        type Case<'a> = (&'a str, (f32, f32), ((usize, Option<usize>), (usize, Option<usize>)));
        let cases: [Case<'_>; 8] = [
            ("at the start: the nine past the right end are told there, the nearest first", (0.0, 520.0), ((0, None), (9, Some(5)))),
            ("at the end: the nine before the left end are told there, the nearest to it is the last of them", (936.0, 1456.0), ((9, Some(8)), (0, None))),
            ("in the middle with chips cut at both ends: a cut chip with more than the fade showing is in sight", (150.0, 670.0), ((1, Some(0)), (7, Some(7)))),
            ("a chip with only a sliver in the view, under the fade, is told with the ones that are gone, at either end", (190.0, 742.0), ((2, Some(1)), (7, Some(7)))),
            ("a chip with a little less than the fade showing is told", (178.0, 698.0), ((2, Some(1)), (7, Some(7)))),
            ("a chip with a little more than the fade showing is in sight", (176.0, 696.0), ((1, Some(0)), (7, Some(7)))),
            ("scrolled a little: the first chip stands almost whole and the sixth has only a sliver past the edge", (4.0, 524.0), ((0, None), (9, Some(5)))),
            ("scrolled so that the sixth chip is cut by the right end with much more than the fade showing", (60.0, 580.0), ((0, None), (8, Some(6)))),
        ];
        for (name, view, want) in cases {
            assert_eq!(told(view, &chips, 28.0), want, "{name}: view {view:?}");
        }
    }

    #[test]
    fn a_strip_that_holds_all_of_its_chips_tells_nothing_and_so_does_one_that_has_no_width_yet() {
        assert_eq!(told((0.0, 520.0), &row(5, 0.0), 28.0), ((0, None), (0, None)), "five whole chips in five chips' room");
        assert_eq!(told((0.0, 520.0), &[], 28.0), ((0, None), (0, None)), "no chip at all");
        assert_eq!(told((300.0, 300.0), &row(14, 0.0), 28.0), ((0, None), (0, None)), "the strip is not laid out: its view has no width");
    }

    #[test]
    fn a_chip_that_stands_for_several_tabs_counts_them_all_where_it_is_out_of_sight() {
        let mut chips = row(8, 0.0);
        chips[5].tabs = 4;
        chips[7].tabs = 2;
        // Chips 5, 6 and 7 are past the right end of a view of 520: four, one and two tabs, and the nearest chip is the sixth.
        assert_eq!(told((0.0, 520.0), &chips, 28.0), ((0, None), (7, Some(5))));
        // Scrolled to the end, the first three are before the left end and the folded one stands in view.
        assert_eq!(told((312.0, 832.0), &chips, 28.0), ((3, Some(2)), (0, None)));
        // A folded one before the left end counts all of its tabs there as well: five chips are gone, and the sixth (four tabs) has 20 points in the view, under the fade.
        assert_eq!(told((600.0, 1120.0), &chips, 28.0), ((9, Some(5)), (0, None)));
    }

    #[test]
    fn a_chip_wider_than_the_view_is_in_sight_and_a_chip_narrower_than_the_fade_is_in_sight_when_all_of_it_is() {
        let lone = [Chip { from: -10.0, to: 600.0, tabs: 1 }];
        assert_eq!(told((0.0, 500.0), &lone, 28.0), ((0, None), (0, None)), "one chip that runs over both ends is the one in view");
        let small = [Chip { from: 0.0, to: 20.0, tabs: 1 }, Chip { from: 24.0, to: 44.0, tabs: 1 }];
        assert_eq!(told((0.0, 300.0), &small, 28.0), ((0, None), (0, None)), "two small chips that stand whole in the view");
        assert_eq!(told((24.0, 300.0), &small, 28.0), ((1, Some(0)), (0, None)), "the first has left the view and the second stands whole");
        assert_eq!(told((10.0, 300.0), &small, 28.0), ((1, Some(0)), (0, None)), "half of the first shows, and a chip narrower than the fade is in sight only when all of it is");
    }

    #[test]
    fn an_end_is_told_only_where_there_is_a_chip_out_of_sight() {
        assert!(!Beyond::default().told());
        assert!(Beyond { tabs: 3, nearest: Some(4) }.told());
        assert!(!Beyond { tabs: 0, nearest: Some(4) }.told(), "a chip that stands for no tab is nothing to count");
    }
}
