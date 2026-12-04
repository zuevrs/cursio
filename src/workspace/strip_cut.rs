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
}
