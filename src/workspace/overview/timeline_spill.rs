//! How far the second line of a lane's label may run on past its column. A lane that asks says what it asks under its name ("Needs approval:
//! Run cargo test --locked --release"), and the column is 176 points: the question was cut to "Needs approval:..." while the lane's own
//! stretch of the track beside it was empty (a lane that asks has one live pill at the far right). The line runs on over that stretch, up to
//! the first thing that is drawn on it, so the chip stays where it was and the whole question can be read; where something is drawn near the
//! column, the line is cut as before and the lane's tooltip holds the rest.

use super::*;
use crate::timeline::Link;

/// How near to what is drawn on the track the end of a line that runs on is let come.
const SPILL_MARGIN: f32 = design::MD;

/// The design points that the line of lane `lane` may run on past the right edge of its column: the gap between the column and the track,
/// and the track up to the first pill of the lane (`placed`, in points from the track's left edge) or the first hand-off that crosses the lane
/// (`links`: it goes down between the end of the run it comes from and the start of the one it goes to), less `SPILL_MARGIN`. Nothing for the
/// first lane when the veil of what is not kept says its words at the left of the track (`veil_words`), where the line would run over them.
pub(super) fn run_on(lane: usize, track_w: f32, placed: &[Placed], links: &[Link], veil_words: bool) -> f32 {
    if lane == 0 && veil_words {
        return 0.0;
    }
    let mut free = placed.iter().filter(|place| place.lane == lane).map(|place| place.x0).fold(track_w, f32::min);
    for link in links {
        if lane < link.from.0.min(link.to.0) || lane > link.from.0.max(link.to.0) {
            continue;
        }
        let at = |end: (usize, usize)| placed.iter().find(|place| (place.lane, place.run) == end);
        if let (Some(from), Some(to)) = (at(link.from), at(link.to)) {
            // The second point of a hand-off's path is where it turns down (or up) across the lanes between.
            free = free.min(link_path((from.x1, 0.0), (to.x0, 0.0))[1].0);
        }
    }
    (GAP + free - SPILL_MARGIN).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::LinkKind;

    fn at(lane: usize, run: usize, (x0, x1): (f32, f32)) -> Placed {
        Placed { lane, run, x0, x1, text_fits: true, open_left: false, fade_pt: 0.0, in_fade: false }
    }

    #[test]
    fn a_lane_with_one_pill_at_the_far_right_runs_on_up_to_it() {
        let placed = [at(0, 0, (400.0, 488.0))];
        let room = run_on(0, 500.0, &placed, &[], false);
        assert_eq!(room, GAP + 400.0 - SPILL_MARGIN);
        // The same lane's neighbour with no pill at all has the whole track, whatever the window.
        assert_eq!(run_on(1, 500.0, &placed, &[], false), GAP + 500.0 - SPILL_MARGIN);
    }

    #[test]
    fn a_pill_at_the_left_leaves_nothing_but_what_the_gap_has_over_the_margin() {
        // A run that began before the window (its edge fades in at 0) and a later one: the first of them is at the column, and the gap
        // between the column and the track is no more than the margin that the end of the line keeps from a pill.
        let placed = [at(0, 0, (0.0, 120.0)), at(0, 1, (400.0, 488.0))];
        assert_eq!(run_on(0, 500.0, &placed, &[], false), (GAP - SPILL_MARGIN).max(0.0));
        // A pill a few points in leaves just those points.
        assert_eq!(run_on(0, 500.0, &[at(0, 0, (4.0, 90.0))], &[], false), GAP + 4.0 - SPILL_MARGIN);
    }

    #[test]
    fn a_hand_off_that_crosses_the_lane_stops_the_line_before_it() {
        // Lane 0 hands off to lane 2 at x = 300..340, so the dashes go down at 220 (the middle of 100 and 340) through lane 1.
        let placed = [at(0, 0, (20.0, 100.0)), at(1, 0, (400.0, 488.0)), at(2, 0, (340.0, 420.0))];
        let links = [Link { from: (0, 0), to: (2, 0), kind: LinkKind::Started }];
        // Lane 1 has its pill at 400, but the dashes cross it at 220.
        assert_eq!(run_on(1, 500.0, &placed, &links, false), GAP + 220.0 - SPILL_MARGIN);
        // A lane that the hand-off does not touch is not held back by it.
        let far = [at(0, 0, (20.0, 100.0)), at(1, 0, (340.0, 420.0)), at(2, 0, (400.0, 488.0))];
        let links = [Link { from: (0, 0), to: (1, 0), kind: LinkKind::Started }];
        assert_eq!(run_on(2, 500.0, &far, &links, false), GAP + 400.0 - SPILL_MARGIN);
    }

    #[test]
    fn the_first_lane_does_not_run_over_the_words_of_the_veil() {
        let placed = [at(0, 0, (400.0, 488.0)), at(1, 0, (400.0, 488.0))];
        assert_eq!(run_on(0, 500.0, &placed, &[], true), 0.0);
        assert_eq!(run_on(1, 500.0, &placed, &[], true), GAP + 400.0 - SPILL_MARGIN, "only the first lane has the words beside it");
    }
}
