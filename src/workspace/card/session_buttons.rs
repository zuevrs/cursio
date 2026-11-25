//! Which buttons a pointed row of the Sessions panel shows, and how much of the row's title they leave in view.
//!
//! The buttons are at the end of the row, where the time is at rest. The slot of the time keeps its width, and so does the title: at the
//! 244 points the panel begins at it has 128 (112 with a pin before it) pointed at or not. A pointed row (or one that a key has) shows
//! its buttons as ONE piece in the tone of the row, which lies over the END of the title with a short fade at its start (build4_left_sidebar;
//! it was a slot that grew, and cut the title again where it then ended). There are two buttons, Archive and Pin, and then the menu (the
//! three dots): 80 points, 28 more than the slot has at rest, so that at 244 the title stays in view for 100 (84 with a pin before it) and
//! the last of that is the fade. Going back to a session as a thread is a line of the menu and no button (the owner, 2026-10-19: two
//! buttons and the dots). A title that is left 56 in view is about its first word, and that is the least the buttons may leave of it, so
//! a narrow panel gives up the Pin button first (below 200 points, 216 with a pin before the title); Archive and the menu stay at any
//! width. A button that is not drawn is in the menu, always: the menu has a line for each.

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

    /// The narrowest the column was made (`FILES_LEAST`) and the width the old panel at the left began at (244; the panel is gone since his A1089a, the numbers stay as two widths to measure the buttons at).
    const NARROWEST: f32 = 180.0;
    const BEGINS: f32 = 244.0;
    /// A pin before the title: its 12 points and the gap.
    const PIN_LEAD: f32 = controls::ICON_SMALL + design::XS;

    #[test]
    fn three_controls_are_three_buttons_and_two_gaps() {
        assert_eq!(width_of(3), 80.0);
        assert_eq!(width_of(2), calm::SLOT, "the slot at rest is the room of two");
        assert_eq!(width_of(0), 0.0);
    }

    #[test]
    fn a_row_shows_two_buttons_on_hover_archive_and_pin_and_then_the_menu_at_the_width_the_panel_begins_at() {
        assert_eq!(row_buttons(BEGINS, calm::SLOT, 0.0), [Archive, Pin, More]);
        assert_eq!(row_buttons(BEGINS, calm::SLOT, PIN_LEAD), [Archive, Pin, More], "a pinned row too");
        assert_eq!(row_buttons(600.0, 76.0, PIN_LEAD), [Archive, Pin, More]);
        assert_eq!(row_buttons(340.0, calm::SLOT, 0.0), [Archive, Pin, More], "the widest the panel is made");
    }

    #[test]
    fn a_narrower_panel_gives_up_the_pin_first_and_keeps_archive_and_the_menu() {
        assert_eq!(row_buttons(200.0, calm::SLOT, 0.0), [Archive, Pin, More], "200 is the least that has the Pin button and a title of 56");
        assert_eq!(row_buttons(199.0, calm::SLOT, 0.0), [Archive, More]);
        assert_eq!(row_buttons(200.0, calm::SLOT, PIN_LEAD), [Archive, More], "a pin before the title takes its room from the buttons");
        assert_eq!(row_buttons(216.0, calm::SLOT, PIN_LEAD), [Archive, Pin, More]);
        assert_eq!(row_buttons(215.0, calm::SLOT, PIN_LEAD), [Archive, More]);
        assert_eq!(row_buttons(NARROWEST, calm::SLOT, 0.0), [Archive, More]);
        assert_eq!(row_buttons(NARROWEST, calm::SLOT, PIN_LEAD), [Archive, More], "never fewer than two, whatever is left");
    }

    // the cover (build4_left_sidebar): `title_room` of a pointed row is what stays IN VIEW of the title before the cover's fade, not the width
    // of the title's box (that keeps `calm::title_room` of the slot at rest, pointed or not); the rule that the least is 56 is about the view.
    #[test]
    fn the_buttons_never_leave_a_title_less_than_the_least_unless_it_had_less_at_rest() {
        for panel in (NARROWEST as i32..=640).map(|width| width as f32) {
            for lead in [0.0, PIN_LEAD] {
                for rest in [calm::SLOT, 64.0, 76.0] {
                    let buttons = row_buttons(panel, rest, lead);
                    let at_rest = calm::title_room(panel, rest, lead);
                    let pointed = title_room(panel, rest, lead, buttons.len());
                    assert!(pointed >= TITLE_LEAST.min(at_rest), "{panel} wide, lead {lead}, rest {rest}: {buttons:?} leave {pointed} of {at_rest}");
                    assert!(buttons.contains(&Archive) && buttons.contains(&More), "{panel}: {buttons:?}");
                    assert_eq!(buttons.contains(&Pin), buttons.len() == 3, "{panel}: the Pin button is the first to go");
                }
            }
        }
    }

    // the cover (build4_left_sidebar): the figures are what stays in view of the title at 244 (100, and 84 behind a pin), the same as when the
    // slot grew; the title's own box is 128 (112 behind a pin) and the cover lies over the end of it.
    #[test]
    fn the_title_is_not_cut_where_it_fits_at_the_width_the_panel_begins_at() {
        // The owner's figure for the usual panel: about 96 points of title with the two buttons and the dots, not the 56 of four buttons.
        let room = title_room(BEGINS, calm::SLOT, 0.0, 3);
        assert_eq!(room, 100.0);
        assert!(room >= 96.0, "{room}");
        assert_eq!(title_room(BEGINS, calm::SLOT, PIN_LEAD, 3), 84.0, "a pin before the title takes its 16 points");
        assert_eq!(room, title_room(BEGINS, calm::SLOT, 0.0, 4) + 28.0, "the four buttons that were left 72: a title of the first word and a half");
    }

    // the cover (build4_left_sidebar): "room pointed" is the room in view; the cover reaches into the title by the 28 that the buttons take
    // beyond the slot at rest, less nothing here (the gap before the fade is the cover test's).
    #[test]
    fn a_title_has_the_same_room_pointed_as_at_rest_when_the_buttons_fit_in_the_slot() {
        assert_eq!(title_room(NARROWEST, calm::SLOT, 0.0, 2), calm::title_room(NARROWEST, calm::SLOT, 0.0));
        assert_eq!(title_room(BEGINS, calm::SLOT, 0.0, 3), calm::title_room(BEGINS, calm::SLOT, 0.0) - 28.0, "the three take 28 more than the slot at rest");
        assert_eq!(title_room(BEGINS, 76.0, 0.0, 2), calm::title_room(BEGINS, 76.0, 0.0), "a long time already took more than two buttons");
        assert_eq!(title_room(BEGINS, 80.0, 0.0, 3), calm::title_room(BEGINS, 80.0, 0.0), "and as much as three");
    }

    // the cover (build4_left_sidebar): how far the cover reaches into the title's box is what the buttons take beyond the slot at rest; two
    // buttons are the slot, so the cover then lies over the gap and nothing of the title's room.
    #[test]
    fn the_cover_reaches_into_the_title_by_what_the_buttons_take_beyond_the_slot() {
        let reach = |panel: f32, rest: f32, lead: f32, count: usize| calm::title_room(panel, rest, lead) - title_room(panel, rest, lead, count);
        assert_eq!(reach(BEGINS, calm::SLOT, 0.0, 3), 28.0);
        assert_eq!(reach(BEGINS, calm::SLOT, PIN_LEAD, 3), 28.0, "a pin before the title moves both rooms alike");
        assert_eq!(reach(BEGINS, calm::SLOT, 0.0, 2), 0.0);
        assert_eq!(reach(NARROWEST, calm::SLOT, 0.0, 2), 0.0);
    }
}
