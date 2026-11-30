//! Which buttons a pointed row of the Sessions panel shows, and how much of the row's title they leave in view.
//!
//! The buttons are at the end of the row, where the time is at rest. The end of the row keeps the width of its time, and so does the title.
//! A pointed row (or one that a key has) shows its buttons as ONE piece in the tone of the row, which lies over the END of the title with a
//! short fade at its start (build4_left_sidebar; it was a slot that grew, and cut the title again where it then ended). There are two buttons,
//! Archive and Pin, and then the menu (the three dots): they take more than a time does, so the title stays in view for what the row has less
//! that, and the last of it is the fade. Going back to a session as a thread is a line of the menu and no button (the owner, 2026-10-19: two
//! buttons and the dots). A title that is left 56 in view is about its first word, and that is the least the buttons may leave of it, so
//! a narrow panel gives up the Pin button first; Archive and the menu stay at any width. A button that is not drawn is in the menu, always:
//! the menu has a line for each.

use super::calm;
use crate::{controls, design};
use std::time::Duration;

/// A button of a pointed row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Button {
    /// Puts the session away, or takes it out of the fold.
    Archive,
    /// Pins it to the top, or lets go of its pin.
    Pin,
    /// The menu, which every line there is has a place in.
    More,
}

/// The least of a title that stays in view of a pointed row, in points: about its first word, then the fade. A row that has less than
/// that already at rest (the narrowest panel, with a pin before the title) keeps what it has.
pub(super) const TITLE_LEAST: f32 = 56.0;

/// How wide `count` buttons are, with the gap between each two.
pub(super) fn width_of(count: usize) -> f32 {
    count as f32 * controls::ICON_BUTTON + count.saturating_sub(1) as f32 * design::XS
}

/// The buttons of a pointed row, left to right, in a panel `panel` points wide. `rest` is the width of the row's slot at rest (the room
/// of its time or its folder) and `lead` is what stands before the title (a pin). Archive, Pin and the menu where they leave the title
/// `TITLE_LEAST`; Archive and the menu where they do not.
pub(super) fn row_buttons(panel: f32, rest: f32, lead: f32) -> Vec<Button> {
    let full = vec![Button::Archive, Button::Pin, Button::More];
    if title_room(panel, rest, lead, full.len()) >= TITLE_LEAST { full } else { vec![Button::Archive, Button::More] }
}

/// How far from the end of the row the buttons of a pointed row reach, and so how much of the row the title shares with them: the room of
/// the buttons, or what the slot had at rest when that is more. The slot itself does not grow; the buttons lie over the title.
pub(super) fn pointed_slot(rest: f32, count: usize) -> f32 {
    rest.max(width_of(count))
}

/// What stays in view of a title when the row is pointed at and shows `count` buttons: the row less where the buttons reach
/// (`calm::title_room`). The title has more than that, `calm::title_room` of the slot at rest; the buttons lie over the rest.
pub(super) fn title_room(panel: f32, rest: f32, lead: f32, count: usize) -> f32 {
    calm::title_room(panel, pointed_slot(rest, count), lead)
}

/// How long the buttons of the rows are held back after a press of Archive or Pin has moved the rows (`held`).
pub(super) const HOLD: Duration = Duration::from_millis(400);

/// How far the pointer may drift in that time and still be the same hand on the same spot, in points: the second press of a double
/// click lands a point or two from the first.
pub(super) const DRIFT: f32 = 6.0;

/// Whether the buttons of the rows are held back: a press of Archive or Pin moved the rows `since` that long ago, so the row that now
/// stands under the pointer is not the one the hand aimed at, and the pointer has `drifted` points from where it was. A press that comes
/// on the same spot now is the second of a double click, and what it would do to the row that slid under it is not what anyone meant:
/// the buttons are clear and take no press (that is the whole of the rule, and it is here) until the hand has moved on, or has rested
/// for `HOLD`.
pub(super) fn held(since: Duration, drifted: f32) -> bool {
    since < HOLD && drifted <= DRIFT
}

/// How long after the pointer came onto a row a press on one of its buttons is still the hand going to the row. The buttons come where the
/// time of the row was, and a hand that goes there to open the row is on its way when they appear: the press lands on whatever stands there
/// by then (the menu, for the end of the row). A hand that went for a button has seen it first, and that takes longer than this.
pub(super) const ARRIVAL: Duration = Duration::from_millis(150);

/// Whether a press on a button of a row means the row: the pointer came onto the row `since` ago. A script's pointer moves and presses in
/// the same breath and never slips, so a script's press is always for the button it names (`scripted`).
pub(super) fn meant_for_the_row(since: Duration, scripted: bool) -> bool {
    !scripted && since < ARRIVAL
}

#[cfg(test)]
mod tests {
    use super::*;
    use Button::{Archive, More, Pin};

    /// A pin before the title: its 12 points and the gap.
    const PIN_LEAD: f32 = controls::ICON_SMALL + design::XS;
    /// The widths of a list that are measured: the narrowest the column was made (`FILES_LEAST`) to one a person may drag it to, and the ends of a row (a short time, a folder).
    const PANELS: std::ops::RangeInclusive<i32> = 180..=640;
    const ENDS: [f32; 4] = [0.0, 22.0, 64.0, 76.0];

    #[test]
    fn three_controls_are_three_buttons_and_two_gaps() {
        assert_eq!(width_of(3), 3.0 * controls::ICON_BUTTON + 2.0 * design::XS);
        assert_eq!(width_of(2), 2.0 * controls::ICON_BUTTON + design::XS);
        assert_eq!(width_of(0), 0.0);
    }

    #[test]
    fn every_pointed_row_has_archive_and_the_menu_at_any_width_and_the_pin_where_the_title_keeps_its_least() {
        for panel in PANELS.map(|width| width as f32) {
            for lead in [0.0, PIN_LEAD] {
                for end in ENDS {
                    let buttons = row_buttons(panel, end, lead);
                    assert!(buttons.contains(&Archive) && buttons.contains(&More), "{panel}: {buttons:?}");
                    let full = title_room(panel, end, lead, 3) >= TITLE_LEAST;
                    assert_eq!(buttons.contains(&Pin), full, "{panel} wide, lead {lead}, end {end}: the Pin button stays where the title keeps its least");
                }
            }
        }
    }

    #[test]
    fn a_narrower_panel_gives_up_the_pin_first_and_never_gets_it_back_below_a_wider_one() {
        for lead in [0.0, PIN_LEAD] {
            for end in ENDS {
                let mut had_pin = true;
                for panel in PANELS.rev().map(|width| width as f32) {
                    let has_pin = row_buttons(panel, end, lead).contains(&Pin);
                    assert!(had_pin || !has_pin, "{panel}: a narrower panel has the Pin button that a wider one gave up (lead {lead}, end {end})");
                    had_pin = has_pin;
                }
                assert!(!row_buttons(180.0, end, lead).contains(&Pin), "the narrowest panel keeps Archive and the menu only (end {end})");
            }
        }
    }

    // the cover (build4_left_sidebar): `title_room` of a pointed row is what stays IN VIEW of the title before the cover's fade, not the width
    // of the title's box (that keeps `calm::title_room` of the end at rest, pointed or not); the rule that the least is 56 is about the view, and it is the Pin button that
    // gives way for it: Archive and the menu stay at any width, so a panel too narrow for them leaves the title what they leave.
    #[test]
    fn the_pin_goes_before_the_buttons_leave_a_title_less_than_the_least_unless_it_had_less_at_rest() {
        for panel in PANELS.map(|width| width as f32) {
            for lead in [0.0, PIN_LEAD] {
                for rest in ENDS {
                    let buttons = row_buttons(panel, rest, lead);
                    let at_rest = calm::title_room(panel, rest, lead);
                    let pointed = title_room(panel, rest, lead, buttons.len());
                    assert!(pointed >= TITLE_LEAST.min(at_rest) || buttons == [Archive, More], "{panel} wide, lead {lead}, rest {rest}: {buttons:?} leave {pointed} of {at_rest}");
                    assert_eq!(buttons.contains(&Pin), buttons.len() == 3, "{panel}: the Pin button is the first to go");
                }
            }
        }
    }

    // the cover (build4_left_sidebar): the cover reaches into the title's box by what the buttons take beyond the end of the row at rest, and the room in view is the rest less that.
    #[test]
    fn the_cover_reaches_into_the_title_by_what_the_buttons_take_beyond_the_end_at_rest() {
        let reach = |panel: f32, rest: f32, lead: f32, count: usize| calm::title_room(panel, rest, lead) - title_room(panel, rest, lead, count);
        for panel in [220.0, 244.0, 340.0] {
            for lead in [0.0, PIN_LEAD] {
                assert_eq!(reach(panel, 22.0, lead, 3), width_of(3) - 22.0, "{panel}: the three take what a time does not");
                assert_eq!(reach(panel, 22.0, lead, 2), width_of(2) - 22.0);
                assert_eq!(reach(panel, 90.0, lead, 3), 0.0, "a long end already took as much as three buttons");
                assert_eq!(reach(panel, 22.0, lead, 0), 0.0);
            }
        }
    }
}
