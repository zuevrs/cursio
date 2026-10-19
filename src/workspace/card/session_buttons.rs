//! Which buttons a pointed row of the Sessions panel shows, and how much of the row's title they leave.
//!
//! The buttons are in the slot at the end of the row, where the time is at rest. The slot keeps its width until the row is
//! pointed at; then it is as wide as its buttons, and the title, which has the rest of the row, is cut again where it now ends
//! (an ellipsis, as it always is): nothing is laid over the title, and no plate is put behind the buttons. The panel's width says
//! how many buttons there is room for. Four are 108 points; a title that was left 56 is about its first word, and that is the
//! least the buttons may leave of it, so a narrow panel shows fewer: first the Thread button goes (the menu has the same line),
//! then the Pin button (so has the menu), and Archive and the menu stay at any width. A button that is not drawn is in the menu,
//! always: the menu has a line for each of them.

use super::calm;
use crate::{controls, design};

/// A button of a pointed row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Button {
    /// Puts the session away, or takes it out of the fold.
    Archive,
    /// Pins it to the top, or lets go of its pin.
    Pin,
    /// Opens it as a thread; only a session that can go back as one has it.
    Thread,
    /// The menu, which every line there is has a place in.
    More,
}

/// The least a title may be left of its row while the row is pointed at, in points: about its first word, cut with an ellipsis.
/// A row that has less than that already at rest (the narrowest panel, with a pin before the title) keeps what it has.
pub(super) const TITLE_LEAST: f32 = 56.0;

/// How wide `count` buttons are, with the gap between each two.
pub(super) fn width_of(count: usize) -> f32 {
    count as f32 * controls::ICON_BUTTON + count.saturating_sub(1) as f32 * design::XS
}

/// The buttons of a pointed row, left to right, in a panel `panel` points wide. `rest` is the width of the row's slot at rest (the room
/// of its time or its folder), `lead` is what stands before the title (a pin) and `thread` whether the session can go back as one.
/// As many as leave the title `TITLE_LEAST`, from all of them down to Archive and the menu.
pub(super) fn row_buttons(panel: f32, rest: f32, lead: f32, thread: bool) -> Vec<Button> {
    let all = [Button::Archive, Button::Pin, Button::Thread, Button::More];
    let sets: [Vec<Button>; 3] = [
        all.to_vec(),
        all.iter().copied().filter(|button| *button != Button::Thread).collect(),
        vec![Button::Archive, Button::More],
    ];
    for set in sets {
        let set: Vec<Button> = set.into_iter().filter(|button| thread || *button != Button::Thread).collect();
        if title_room(panel, rest, lead, set.len()) >= TITLE_LEAST {
            return set;
        }
    }
    vec![Button::Archive, Button::More]
}

/// How wide the slot of a pointed row is: the room of its buttons, or what it had at rest when that is more.
pub(super) fn pointed_slot(rest: f32, count: usize) -> f32 {
    rest.max(width_of(count))
}

/// What a title has of a pointed row that shows `count` buttons: the row less the slot as it is then (`calm::title_room`).
pub(super) fn title_room(panel: f32, rest: f32, lead: f32, count: usize) -> f32 {
    calm::title_room(panel, pointed_slot(rest, count), lead)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Button::{Archive, More, Pin, Thread};

    /// The narrowest the panel at the left is made (`FILES_LEAST`) and the width it begins at (`FILES_WIDTH`).
    const NARROWEST: f32 = 180.0;
    const BEGINS: f32 = 244.0;
    /// A pin before the title: its 12 points and the gap.
    const PIN_LEAD: f32 = controls::ICON_SMALL + design::XS;

    #[test]
    fn four_buttons_are_four_controls_and_three_gaps() {
        assert_eq!(width_of(4), 108.0);
        assert_eq!(width_of(2), calm::SLOT, "the slot at rest is the room of two");
        assert_eq!(width_of(0), 0.0);
    }

    #[test]
    fn a_panel_that_begins_at_its_usual_width_shows_all_four_for_every_row() {
        assert_eq!(row_buttons(BEGINS, calm::SLOT, 0.0, true), [Archive, Pin, Thread, More]);
        assert_eq!(row_buttons(BEGINS, calm::SLOT, PIN_LEAD, true), [Archive, Pin, Thread, More], "a pinned row too: it has just the least left");
        assert_eq!(row_buttons(BEGINS, calm::SLOT, 0.0, false), [Archive, Pin, More], "a session that cannot go back as a thread has no such button");
        assert_eq!(row_buttons(600.0, 76.0, PIN_LEAD, true), [Archive, Pin, Thread, More]);
    }

    #[test]
    fn a_narrower_panel_gives_up_the_thread_button_first_then_the_pin_and_keeps_archive_and_the_menu() {
        assert_eq!(row_buttons(200.0, calm::SLOT, 0.0, true), [Archive, Pin, More]);
        assert_eq!(row_buttons(200.0, calm::SLOT, PIN_LEAD, true), [Archive, More], "a pin before the title takes its room from the buttons");
        assert_eq!(row_buttons(NARROWEST, calm::SLOT, 0.0, true), [Archive, More]);
        assert_eq!(row_buttons(NARROWEST, calm::SLOT, PIN_LEAD, true), [Archive, More], "never fewer than two, whatever is left");
    }

    #[test]
    fn the_buttons_never_leave_a_title_less_than_the_least_unless_it_had_less_at_rest() {
        for panel in (NARROWEST as i32..=640).map(|width| width as f32) {
            for lead in [0.0, PIN_LEAD] {
                for rest in [calm::SLOT, 64.0, 76.0] {
                    for thread in [true, false] {
                        let buttons = row_buttons(panel, rest, lead, thread);
                        let at_rest = calm::title_room(panel, rest, lead);
                        let pointed = title_room(panel, rest, lead, buttons.len());
                        assert!(
                            pointed >= TITLE_LEAST.min(at_rest),
                            "{panel} wide, lead {lead}, rest {rest}: {buttons:?} leave {pointed} of {at_rest}"
                        );
                        assert!(buttons.contains(&Archive) && buttons.contains(&More), "{panel}: {buttons:?}");
                        assert_eq!(buttons.contains(&Thread), thread && buttons.len() == 4, "{panel}: the thread button is the first to go");
                    }
                }
            }
        }
    }

    #[test]
    fn a_title_has_the_same_room_pointed_as_at_rest_when_the_buttons_fit_in_the_slot() {
        assert_eq!(title_room(NARROWEST, calm::SLOT, 0.0, 2), calm::title_room(NARROWEST, calm::SLOT, 0.0));
        assert_eq!(title_room(BEGINS, calm::SLOT, 0.0, 4), calm::title_room(BEGINS, calm::SLOT, 0.0) - 56.0, "four buttons take 56 more than the slot at rest");
        assert_eq!(title_room(BEGINS, 76.0, 0.0, 2), calm::title_room(BEGINS, 76.0, 0.0), "a long time already took more than two buttons");
    }
}
