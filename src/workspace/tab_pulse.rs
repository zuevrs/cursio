//! A tab that is at work breathes (t5, `build65_tabs_park_splits_dnd`; Tern's tnFaceLive, 0.9.2). The tile of the tab (its plate and the picture on
//! it) fades from clear to a fifth and back over 2.4 s, and each tab is 200 ms ahead of the one before it, so the pulse runs along the row (the
//! strip and the sidebar's list alike) and does not go in every tab at once. Tern steps the fade, 12 steps in each half of the cycle, and so does
//! this. The dots that say the tab is at work do not fade: they are the one thing that must stay in sight. The clock is the motion clock that the
//! dot grid reads (`widgets::clock_elapsed`), so the tabs of a row stay in step, and the grid asks for the frames. Where motion is not wanted, and in
//! the stepped pictures (`CURSIO_MOTION=step`, which draw every animation at rest, as `widgets::breathing` does), nothing pulses.

use super::*;
use crate::mark::Status;
use std::time::Duration;

/// The cycle, how clear the tile is at the lowest, and the steps in one half of a cycle.
const CYCLE: Duration = Duration::from_millis(2400);
const LOW: f32 = 0.2;
const STEPS: f32 = 12.0;

/// How clear the tile of the tab at place `ix` of the row is, `since` the motion clock began: 1 at the start of its cycle, `LOW` half a cycle on,
/// back to 1 at the end, in steps. A tab at place `ix` is `ix` times `glide::PULSE_STEP` ahead of the first.
pub(super) fn opacity(ix: usize, since: Duration) -> f32 {
    let ahead = glide::PULSE_STEP * u32::try_from(ix).unwrap_or(u32::MAX);
    // Whole nanoseconds, so that a cycle comes round exactly.
    let at = (since + ahead).as_nanos() % CYCLE.as_nanos();
    let half = CYCLE.as_nanos() / 2;
    let (part, falling) = if at < half { (at as f32 / half as f32, true) } else { ((at - half) as f32 / half as f32, false) };
    let step = (part * STEPS).floor() / STEPS;
    if falling { 1.0 - (1.0 - LOW) * step } else { LOW + (1.0 - LOW) * step }
}

/// The tile of the tab at place `ix` of the row as it is drawn: `mark::tile` itself while the tab is not at work, or where motion is not wanted,
/// else the plate breathing at its moment of the wave, with the dots of `mark::tile_with` (the same size, the same corner) over it. `colour` is
/// whether the icon shows its colour (`tab_icon_colour`: `mark::colour_shows`).
#[allow(clippy::too_many_arguments)]
pub(super) fn tile(
    size: f32,
    tint: impl Into<widgets::Tint>,
    face: widgets::Face,
    status: Option<Status>,
    theme: Theme,
    id: impl Into<gpui_kit::ElementId>,
    ix: usize,
    colour: bool,
) -> gpui_kit::Div {
    tile_at(widgets::Place::square(size, widgets::tile_corner(size)), tint, face, status, theme, id, ix, colour)
}

/// `tile` for a card of `place` (`build147`: the front card of a stack is 24 x 20 and the one of a pile in the list is 20 x 20 with cards behind it): the same
/// breath and the same dots, over the card that the place describes. A card that breathes fades whole, its rim and its lift with it.
#[allow(clippy::too_many_arguments)]
pub(super) fn tile_at(
    place: widgets::Place,
    tint: impl Into<widgets::Tint>,
    face: widgets::Face,
    status: Option<Status>,
    theme: Theme,
    id: impl Into<gpui_kit::ElementId>,
    ix: usize,
    colour: bool,
) -> gpui_kit::Div {
    // The grid's Mark column: a state whose mark is turned off has no dot on the tile (`notify::marks`).
    let status = crate::notify::marks::keep(status);
    if status != Some(Status::Working) || !widgets::moves() || widgets::step_mode() {
        let id = id.into();
        return mark::tile_at(place, tint, face, status, theme, colour, move || widgets::dot_grid(12.0, theme.working(), id));
    }
    let plate = widgets::brand_card_in(place, tint, face, None, colour, theme).opacity(opacity(ix, widgets::clock_elapsed()));
    let working = div().absolute().top(px(-mark::WORKING_OUT)).right(px(-mark::WORKING_OUT)).child(widgets::dot_grid(12.0, theme.working(), id));
    div().relative().flex_none().w(px(place.w)).h(px(place.h)).rounded(px(place.radius)).child(plate).child(working)
}

impl Workspace {
    /// Whether the icon of the pane that is (`front_pane`) or is not the one with the keyboard in the tab at `ix` shows its colour: the rule
    /// of `tab_icon_colour` (`mark::colour_shows`), asked for the strip, the list of tabs and the overview alike.
    pub(super) fn tab_in_colour(&self, ix: usize, front_pane: bool) -> bool {
        mark::colour_shows(self.config.tab_icon_colour, ix == self.active, front_pane)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_cycle_begins_clear_falls_to_a_fifth_at_the_middle_and_is_clear_again_at_its_end() {
        assert_eq!(opacity(0, ms(0)), 1.0);
        assert!((opacity(0, ms(1200)) - LOW).abs() < 1e-6, "the middle of the cycle is the lowest: {}", opacity(0, ms(1200)));
        assert_eq!(opacity(0, ms(2400)), 1.0, "the cycle comes round");
        assert_eq!(opacity(0, ms(2400 * 5)), 1.0);
    }

    #[test]
    fn it_never_goes_below_the_lowest_or_above_clear() {
        for ix in [0, 1, 7] {
            for at in (0..5000).step_by(7) {
                let value = opacity(ix, ms(at));
                assert!((LOW - 1e-6..=1.0 + 1e-6).contains(&value), "{value} at {at} ms for place {ix}");
            }
        }
    }

    #[test]
    fn the_fade_is_in_twelve_steps_in_each_half_of_a_cycle() {
        let mut seen: Vec<u32> = Vec::new();
        for at in 0..2400 {
            let value = opacity(0, ms(at));
            let key = (value * 1000.0).round() as u32;
            if seen.last() != Some(&key) {
                seen.push(key);
            }
        }
        // Twelve levels going down (the first is clear), twelve going up (the first is the lowest): 24 changes in a cycle.
        assert_eq!(seen.len(), 24, "{seen:?}");
        // And a level holds for a tenth of a second.
        assert_eq!(opacity(0, ms(10)), opacity(0, ms(90)));
        assert_ne!(opacity(0, ms(90)), opacity(0, ms(110)));
    }

    #[test]
    fn the_dots_of_a_tab_at_work_are_whole_in_the_room_the_strip_and_the_list_leave_round_a_card() {
        // The grid is 12 points with a point of air round its dots, and stands `WORKING_OUT` out of the corner: what is seen of it reaches one point less than that.
        let reach = mark::WORKING_OUT - 1.0;
        // The strip: a chip of `tabs::HEIGHT` holds the front card of 24 x 20 in the middle, and its row clips what lies outside the chip.
        let above_in_strip = (tabs::HEIGHT - mark::stack::STRIP.h) / 2.0;
        assert!(reach <= above_in_strip, "the dots reach {reach} points over the card and the chip leaves {above_in_strip}: the capsule would cut them");
        // The list: a row holds the front card of the pile (20 x 20) in the middle; the compact density is the lower row, so the one that is asked.
        let above_in_list = (crate::config::Density::Compact.row_height(crate::scale::Row::Tab) - mark::stack::LIST.h) / 2.0;
        assert!(reach <= above_in_list, "the dots reach {reach} points over the card and the row leaves {above_in_list}");
    }

    #[test]
    fn each_tab_is_two_hundred_milliseconds_ahead_of_the_one_before() {
        for at in (0..4800).step_by(13) {
            assert_eq!(opacity(1, ms(at)), opacity(0, ms(at + 200)), "{at}");
            assert_eq!(opacity(3, ms(at)), opacity(0, ms(at + 600)), "{at}");
        }
        // So the row is never all in one place of the wave: the first three tabs differ at the start.
        assert_ne!(opacity(0, ms(0)), opacity(1, ms(0)));
        assert_ne!(opacity(1, ms(0)), opacity(2, ms(0)));
    }
}
