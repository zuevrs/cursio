//! A tab that is at work breathes (t5, `build65_tabs_park_splits_dnd`; Tern's tnFaceLive, 0.9.2). The tile of the tab (its plate and the picture on
//! it) fades from clear to a fifth and back over 2.4 s, and each tab is 200 ms ahead of the one before it, so the pulse runs along the row (the
//! strip and the sidebar's list alike) and does not go in every tab at once. Tern steps the fade, 12 steps in each half of the cycle, and so does
//! this. The dots that say the tab is at work do not fade: they are the one thing that must stay in sight. The clock is the motion clock that the
//! dot grid reads (`widgets::clock_elapsed`), so the tabs of a row stay in step, and the grid asks for the frames. Where motion is not wanted, and in
//! the stepped pictures (`CURSIO_MOTION=step`, which draw every animation at rest, as `widgets::breathing` does), nothing pulses.

use super::*;
use crate::mark::Status;
use crate::progress::Shown;
use crate::progress_bar::pie;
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

/// What stands at the corner of a tab's card while its agent is at work: the pie of the number that a program of the tab says, where one does (b3330), else the dots of the work
/// (`work_motion::dots` for a tab). A number is a fact and not a motion, so the pie is drawn for the tab in front and where motion is not wanted too.
fn at_work(in_front: bool, shown: Option<Shown>, theme: Theme, id: gpui_kit::ElementId) -> gpui_kit::AnyElement {
    use crate::work_motion::{self, Place};
    match shown.filter(|shown| pie::fraction(*shown).is_some()) {
        Some(shown) => div().flex_none().child(pie::view(shown, &theme, &id.to_string(), work_motion::MARK)).into_any_element(),
        None => work_motion::dots(Place::Tab, in_front, theme, id),
    }
}

/// The tile of the tab at place `ix` of the row as it is drawn, for a card of `place` (`build147`: the front card of a stack is 24 x 20 and the one of a pile in the
/// list is 20 x 20 with cards behind it): `mark::tile_at` itself while the tab is not at work, or where motion is not wanted, else the plate breathing at its moment of
/// the wave, with the dots of `mark::tile_with` (the same size, the same corner) over it. A card that breathes fades whole, its rim with it. `colour` is whether the
/// icon shows its colour (`tab_icon_colour`: `mark::colour_shows`). `in_front` is whether the Thread of the tab is the one in front with its live line up
/// (`Workspace::line_up_in_front`, A829): then its mark is a still dot and its plate does not breathe, because the one line of the Thread tells the work; a
/// tab that is not in front keeps the loader turning and its plate in the wave (`work_motion::moves_for`). `shown` is how far a program of the tab says it has got, where one does: the
/// pie of it takes the place of the dots at the corner (b3330). Only the list gives one; the strip gives none, since it says the number with the ring on the card (b3328).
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
    in_front: bool,
    shown: Option<Shown>,
) -> gpui_kit::Div {
    use crate::work_motion::{self, Place};
    // The grid's Mark column: a state whose mark is turned off has no dot on the tile, and with `tab_status` off no tab has one (`notify::marks`).
    let status = crate::notify::marks::keep_on_tab(status);
    let id = id.into();
    let breathes = status == Some(Status::Working) && widgets::moves() && !widgets::step_mode() && work_motion::moves_for(Place::Tab, in_front);
    if !breathes {
        return mark::tile_at(place, tint, face, status, theme, colour, move || at_work(in_front, shown, theme, id));
    }
    let plate = widgets::brand_card_in(place, tint, face, None, colour, theme).opacity(opacity(ix, widgets::clock_elapsed()));
    let working = div().absolute().top(px(-mark::WORKING_OUT)).right(px(-mark::WORKING_OUT)).child(at_work(in_front, shown, theme, id));
    div().relative().flex_none().w(px(place.w)).h(px(place.h)).rounded(px(place.radius)).child(plate).child(working)
}

impl Workspace {
    /// Whether the icon of the pane that is (`front_pane`) or is not the one with the keyboard in the tab at `ix` shows its colour: the rule
    /// of `tab_icon_colour` (`mark::colour_shows`), asked for the strip, the list of tabs and the overview alike.
    pub(super) fn tab_in_colour(&self, ix: usize, front_pane: bool) -> bool {
        mark::colour_shows(self.config.tab_icon_colour, ix == self.active, front_pane)
    }

    /// How far the programs of a tab say they have got (`OSC 9;4`): what the first of them that says a number shows, the pane that speaks for the tab (`lead`) first, then the others.
    /// None where no program of it says a number: a program that goes round and cannot say how far has the dots of the work, not a pie.
    pub(super) fn tab_progress(&self, leaves: &[PaneId], lead: Option<PaneId>, cx: &gpui_kit::App) -> Option<Shown> {
        lead.into_iter()
            .chain(leaves.iter().copied())
            .find_map(|id| self.panes.get(&id)?.terminal.read(cx).progress().map(|(shown, _)| shown).filter(|shown| shown.number().is_some()))
    }

    /// How far the programs of the tab at `ix` say they have got, for the head of its card (`tab_facts`): the card is a view of its own and asks the window each time it is drawn.
    pub(super) fn card_progress(&self, ix: usize, cx: &gpui_kit::App) -> Option<Shown> {
        let tab = self.tabs.get(ix)?;
        self.tab_progress(&self.float.panes(tab), Some(self.naming_pane(tab)), cx)
    }

    /// Whether the Thread in `pane` has its live line up (`chat_ui::line_stands`): at work, ready, not asking, not waiting to try again, its computer
    /// there. Where it has, the line is what tells the work of that pane, and the marks that stand before the person for the same work stand still
    /// (`work_motion`, A829). A pane that is no Thread, or whose Thread is not what it shows (the agent's own screen is), has no line.
    pub(super) fn pane_line_up(&self, pane: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&pane).is_some_and(|view| {
            let terminal = view.terminal.read(cx);
            view.shows_chat() && terminal.chat().is_some_and(|log| crate::chat_ui::line_stands(log, terminal.reconnecting || terminal.lost))
        })
    }

    /// Whether the work of the tab at `ix` is told by a live line in front of the person: the tab is the one in front, and every pane of it that is at work is a
    /// Thread whose line is up. A pane that works with no line (an agent in its own screen, a Thread that waits to try again) keeps the mark of its tab turning,
    /// since nothing else says that it works, and so does every tab behind.
    pub(super) fn line_up_in_front(&self, ix: usize, cx: &gpui_kit::App) -> bool {
        ix == self.active
            && self.tabs.get(ix).is_some_and(|tab| self.float.panes(tab).iter().all(|pane| self.pane_line_up(*pane, cx) || !self.pane_at_work(*pane, cx)))
    }

    /// Whether anything says that the agent in `pane` is at work: the log of its Thread, or the word of an agent in its own screen.
    fn pane_at_work(&self, pane: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&pane).is_some_and(|view| {
            let terminal = view.terminal.read(cx);
            terminal.chat().is_some_and(|log| log.working.is_some())
                || terminal.status.as_ref().is_some_and(|status| status.state == AgentState::Working)
        })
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
