//! The net under every place that takes the keyboard (`fix114`, q2). A control that took the keyboard with the Tab key (a button of a card, a
//! stop of a strip, a row) and then leaves the tree leaves the keyboard on a handle that is not in the frame: GPUI keeps the focus as it
//! was, the path of the keyboard through the window is empty, and a key pressed is heard by nothing at all, shortcuts too. Each place that is
//! known to do it has a mend of its own (`panels_keep_keyboard`, `card_keep_keyboard`, `ship_keep`, the update card, the task sheets, the
//! history rail: each knows what it takes away and when); this is for the places that have none, the ones nobody has met yet: a button of a
//! card that closes, a row that is built again, a strip that another one replaces. When the keyboard has been nowhere for two frames in a
//! row, it goes where it goes when a card is put away: to the pane in front (`focus_current`), or to the window itself when no tab is open.
//!
//! Two frames, not one: a control that was given the keyboard in the same moment that it is put on the screen is not in the frame that
//! was drawn before, and for that one frame the keyboard is nowhere too. A lost keyboard stays lost, so waiting a frame costs nothing.
//! Only a window that is in front is looked after (a window behind has no keyboard to lose and is not to take it from the one in front),
//! and only one whose keyboard has been somewhere since it opened (a window just opened has none yet, and what gives it its first is the
//! window's own business).

use super::*;

/// What the window has seen of where its keyboard is, from one frame to the next.
#[derive(Default)]
pub(super) struct Watch {
    /// The keyboard has been where a key is heard, and has not been given back since it was lost.
    reached: bool,
    /// For how many frames in a row it has been nowhere.
    lost_for: u8,
}

/// The frames of nowhere that are let pass before the keyboard is given back.
const LOST_FOR: u8 = 2;

/// What one look at the keyboard's path makes of what was seen before it: where the watch stands after it, and whether the keyboard is to
/// be given back now. `reaches` is whether the path through the window has anything in it (it is empty when the keyboard is on a handle
/// that is not in the frame); `in_front` is whether the window is the one the person works in.
pub(super) fn after_a_look(seen: &Watch, reaches: bool, in_front: bool) -> (Watch, Step) {
    if reaches {
        return (Watch { reached: true, lost_for: 0 }, Step::Rest);
    }
    if !seen.reached || !in_front {
        return (Watch { reached: seen.reached, lost_for: 0 }, Step::Rest);
    }
    let lost_for = seen.lost_for.saturating_add(1);
    if lost_for < LOST_FOR {
        return (Watch { reached: true, lost_for }, Step::LookAgain);
    }
    (Watch::default(), Step::GiveBack)
}

/// What a look at the keyboard asks of the window.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// The keyboard is where it is heard, or there is nothing to keep.
    Rest,
    /// It is nowhere for the first frame: draw one more and look again.
    LookAgain,
    /// It has been nowhere for good: to the pane in front.
    GiveBack,
}

impl Workspace {
    /// Looks at where the keyboard is once the frame that is being drawn is on the screen. Called with every frame.
    pub(super) fn keys_kept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.defer_in(window, |this, window, cx| {
            let (seen, step) = after_a_look(&this.keys, !window.context_stack().is_empty(), notify::window_active(window));
            this.keys = seen;
            match step {
                Step::Rest => {}
                Step::LookAgain => cx.notify(),
                Step::GiveBack => this.focus_current(window, cx),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watch(reached: bool, lost_for: u8) -> Watch {
        Watch { reached, lost_for }
    }

    #[test]
    fn a_keyboard_that_is_where_a_key_is_heard_is_left_alone_and_is_remembered_to_have_been() {
        let (seen, step) = after_a_look(&watch(false, 0), true, true);
        assert_eq!((seen.reached, seen.lost_for, step), (true, 0, Step::Rest));
        let (seen, step) = after_a_look(&watch(true, 1), true, true);
        assert_eq!((seen.reached, seen.lost_for, step), (true, 0, Step::Rest), "the count of lost frames starts again");
    }

    #[test]
    fn a_keyboard_that_was_never_anywhere_is_not_given_back_for_there_is_nothing_to_keep() {
        let (seen, step) = after_a_look(&watch(false, 0), false, true);
        assert_eq!((seen.reached, seen.lost_for, step), (false, 0, Step::Rest));
    }

    #[test]
    fn the_first_frame_of_nowhere_is_waited_out_and_the_second_gives_the_keyboard_back() {
        let (seen, step) = after_a_look(&watch(true, 0), false, true);
        assert_eq!((seen.reached, seen.lost_for, step), (true, 1, Step::LookAgain), "a control that is given the keyboard as it appears is not drawn yet");
        let (seen, step) = after_a_look(&seen, false, true);
        assert_eq!(step, Step::GiveBack, "two frames in a row is a keyboard that is lost");
        assert!(!seen.reached, "and it is not given back again until it has been somewhere");
        let (_, step) = after_a_look(&seen, false, true);
        assert_eq!(step, Step::Rest, "so a pane that cannot take it does not make a loop of frames");
    }

    #[test]
    fn a_frame_in_between_that_has_the_keyboard_in_it_starts_the_count_again() {
        let (seen, _) = after_a_look(&watch(true, 0), false, true);
        let (seen, _) = after_a_look(&seen, true, true);
        let (_, step) = after_a_look(&seen, false, true);
        assert_eq!(step, Step::LookAgain, "one frame of nowhere after a frame of somewhere is the first again");
    }

    #[test]
    fn a_window_that_is_behind_is_not_looked_after_and_does_not_count() {
        let (seen, step) = after_a_look(&watch(true, 1), false, false);
        assert_eq!((seen.reached, seen.lost_for, step), (true, 0, Step::Rest), "it has its keyboard back to give when it comes to the front");
    }
}
