//! The two-finger swipe that shows and hides the list of vertical tabs (`sidebar_swipe`, build118 t4), read from the scroll events that the
//! trackpad sends while the fingers are on it.
//!
//! GPUI 0.3.9 on the Mac does know a swipe (`NSEventTypeSwipe`, `gpui-pre-macos/src/events.rs`), but it makes it a Back or Forward mouse button
//! that comes once, when the fingers are up, with no travel and no place: no use for a swipe that has to begin at an edge and go a way. So the
//! swipe is read here from the scroll events themselves, which carry a phase (the fingers came down, move, lifted) and the pointer's place.
//!
//! Which way is which follows the CONTENT, as the Mac scrolls it: with natural scrolling (the Mac's default) the fingers going right is a
//! positive `dx`, and that opens the list from the left edge; fingers going left closes it. GPUI does not tell us that a person turned natural
//! scrolling off, and for such a person the two are the other way about.
//!
//! Nothing here reads a clock or a window: a gesture is a run of `Hand`s and what the window knows about the moment is the `Rules`, so
//! each of the ways it can go wrong is a test of numbers. The numbers are a draft (`TRAVEL`, `MOSTLY`, `EDGE`) for the owner to say.

/// Where an event is in the gesture of the fingers (GPUI's `TouchPhase`; it has no word for a cancelled gesture, the Mac's `Cancelled` comes as
/// `Moved`). The system's momentum, which goes on after the fingers lift, comes as `Moved` with no gesture under way, and is ignored for that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Started,
    Moved,
    Ended,
}

/// One scroll event: its phase, whether it is a trackpad's (a wheel with notches is not, and never swipes), how far the content moved in
/// points, where the pointer is (across the window, from its left edge) and whether ⌥ is down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    pub phase: Phase,
    pub precise: bool,
    pub dx: f32,
    pub dy: f32,
    pub x: f32,
    pub alt: bool,
}

/// What a swipe asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Show,
    Hide,
}

/// What the window knows about this moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    /// ⌥ must be down for the whole gesture (`sidebar_swipe = option`).
    pub need_alt: bool,
    /// Whether the list is on the screen now.
    pub list_shown: bool,
    /// How wide the list is when it is shown, in points.
    pub list_width: f32,
    /// Whether a gesture may begin here: false over a program that has the mouse, with a sheet or the palette open, and the like.
    pub here: bool,
}

/// How far the fingers must go along the way, in points, for a swipe: a hand that only rests on the pad or wanders is not one.
pub const TRAVEL: f32 = 60.0;
/// How much more the fingers must go along the way than across it (2 is within about 27 degrees of the level).
pub const MOSTLY: f32 = 2.0;
/// How near the window's left edge a gesture that shows the list must begin, in points.
pub const EDGE: f32 = 28.0;

/// A gesture under way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Under {
    along: f32,
    across: f32,
    /// What the list was when the fingers came down: a gesture is judged by that and not by what the list became meanwhile.
    shown: bool,
}

/// The reader of the swipe: one for the window.
#[derive(Default, Debug)]
pub struct Swipe {
    under: Option<Under>,
}

impl Swipe {
    /// Whether a gesture is being followed now. Only the tests ask: the window lets go of a gesture (`forget`) and never needs to know.
    #[cfg(test)]
    pub fn is_under_way(&self) -> bool {
        self.under.is_some()
    }

    /// Lets go of a gesture that is being followed: a sheet came, the window lost the keys, the setting changed.
    pub fn forget(&mut self) {
        self.under = None;
    }

    /// One event. Gives the ask when the fingers lift after a swipe, and only then.
    pub fn hear(&mut self, hand: Hand, rules: Rules) -> Option<Ask> {
        if !hand.precise {
            self.under = None;
            return None;
        }
        if rules.need_alt && !hand.alt {
            // ⌥ was not down, or was let go half way: this gesture is void, and what is left of it counts for nothing.
            self.under = None;
            return None;
        }
        match hand.phase {
            Phase::Started => {
                self.under = begins(hand, rules);
                None
            }
            Phase::Moved => {
                if let Some(under) = self.under.as_mut() {
                    under.along += hand.dx;
                    under.across += hand.dy;
                }
                None
            }
            Phase::Ended => {
                let mut under = self.under.take()?;
                under.along += hand.dx;
                under.across += hand.dy;
                judge(under)
            }
        }
    }
}

/// The gesture that begins with this event, if it may: over the list when it is shown (to hide it), and at the left edge when it is not (to show it).
fn begins(hand: Hand, rules: Rules) -> Option<Under> {
    if !rules.here {
        return None;
    }
    let place = if rules.list_shown { hand.x < rules.list_width } else { hand.x < EDGE };
    place.then_some(Under { along: hand.dx, across: hand.dy, shown: rules.list_shown })
}

/// Whether the fingers went far enough, level enough and the right way for what the list was.
fn judge(under: Under) -> Option<Ask> {
    if under.along.abs() < TRAVEL || under.along.abs() < MOSTLY * under.across.abs() {
        return None;
    }
    match (under.shown, under.along > 0.0) {
        (false, true) => Some(Ask::Show),
        (true, false) => Some(Ask::Hide),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIDDEN: Rules = Rules { need_alt: false, list_shown: false, list_width: 260.0, here: true };
    const SHOWN: Rules = Rules { list_shown: true, ..HIDDEN };
    const WITH_ALT: Rules = Rules { need_alt: true, ..HIDDEN };

    fn hand(phase: Phase, dx: f32, dy: f32, x: f32) -> Hand {
        Hand { phase, precise: true, dx, dy, x, alt: false }
    }

    /// A swipe of `total` points along, `across` across, in `steps` events, from `x`, ended by a lift that moves nothing.
    fn swipe(reader: &mut Swipe, rules: Rules, from: f32, total: f32, across: f32, steps: usize) -> Option<Ask> {
        let mut ask = reader.hear(hand(Phase::Started, 0.0, 0.0, from), rules);
        for _ in 0..steps {
            ask = ask.or(reader.hear(hand(Phase::Moved, total / steps as f32, across / steps as f32, from), rules));
        }
        ask.or(reader.hear(hand(Phase::Ended, 0.0, 0.0, from), rules))
    }

    #[test]
    fn fingers_going_right_from_the_edge_show_the_list_when_they_lift_and_not_before() {
        let mut reader = Swipe::default();
        reader.hear(hand(Phase::Started, 0.0, 0.0, 6.0), HIDDEN);
        for _ in 0..8 {
            assert_eq!(reader.hear(hand(Phase::Moved, 12.0, 1.0, 6.0), HIDDEN), None);
        }
        assert!(reader.is_under_way());
        assert_eq!(reader.hear(hand(Phase::Ended, 0.0, 0.0, 6.0), HIDDEN), Some(Ask::Show));
        assert!(!reader.is_under_way());
    }

    #[test]
    fn fingers_going_left_over_the_list_hide_it() {
        assert_eq!(swipe(&mut Swipe::default(), SHOWN, 120.0, -90.0, 4.0, 6), Some(Ask::Hide));
    }

    #[test]
    fn the_travel_is_sixty_points_and_sixty_is_enough() {
        assert_eq!(swipe(&mut Swipe::default(), HIDDEN, 6.0, 59.0, 0.0, 5), None);
        assert_eq!(swipe(&mut Swipe::default(), HIDDEN, 6.0, 60.0, 0.0, 5), Some(Ask::Show));
        assert_eq!(swipe(&mut Swipe::default(), SHOWN, 6.0, -59.0, 0.0, 5), None);
        assert_eq!(swipe(&mut Swipe::default(), SHOWN, 6.0, -60.0, 0.0, 5), Some(Ask::Hide));
    }

    #[test]
    fn a_swipe_that_is_not_mostly_level_is_not_one() {
        assert_eq!(swipe(&mut Swipe::default(), HIDDEN, 6.0, 80.0, 50.0, 8), None, "80 along and 50 across is a diagonal");
        assert_eq!(swipe(&mut Swipe::default(), HIDDEN, 6.0, 80.0, 40.0, 8), Some(Ask::Show), "twice as far along is level enough");
        assert_eq!(swipe(&mut Swipe::default(), HIDDEN, 6.0, 20.0, 200.0, 8), None, "a vertical scroll with a little drift is no swipe");
        assert_eq!(swipe(&mut Swipe::default(), HIDDEN, 6.0, 80.0, -40.0, 8), Some(Ask::Show), "up or down makes no difference");
    }

    #[test]
    fn a_swipe_that_shows_the_list_must_begin_at_its_edge() {
        assert_eq!(swipe(&mut Swipe::default(), HIDDEN, EDGE - 0.5, 90.0, 0.0, 6), Some(Ask::Show));
        assert_eq!(swipe(&mut Swipe::default(), HIDDEN, EDGE, 90.0, 0.0, 6), None, "the edge is a place of {EDGE} points");
        assert_eq!(swipe(&mut Swipe::default(), HIDDEN, 400.0, 90.0, 0.0, 6), None, "in the middle of a pane it is the pane's");
    }

    #[test]
    fn a_swipe_that_hides_the_list_must_begin_over_it() {
        assert_eq!(swipe(&mut Swipe::default(), SHOWN, 259.0, -90.0, 0.0, 6), Some(Ask::Hide));
        assert_eq!(swipe(&mut Swipe::default(), SHOWN, 260.0, -90.0, 0.0, 6), None, "beside the list it is the pane's");
    }

    #[test]
    fn the_way_has_to_fit_what_the_list_was() {
        assert_eq!(swipe(&mut Swipe::default(), HIDDEN, 6.0, -90.0, 0.0, 6), None, "going left at the edge of a hidden list shows nothing");
        assert_eq!(swipe(&mut Swipe::default(), SHOWN, 6.0, 90.0, 0.0, 6), None, "going right over a shown list hides nothing");
    }

    #[test]
    fn a_wheel_with_notches_never_swipes() {
        let mut reader = Swipe::default();
        let wheel = |phase, dx| Hand { phase, precise: false, dx, dy: 0.0, x: 6.0, alt: false };
        reader.hear(wheel(Phase::Started, 0.0), HIDDEN);
        reader.hear(wheel(Phase::Moved, 200.0), HIDDEN);
        assert_eq!(reader.hear(wheel(Phase::Ended, 0.0), HIDDEN), None);
    }

    #[test]
    fn the_momentum_after_the_fingers_lift_is_not_a_swipe() {
        let mut reader = Swipe::default();
        assert_eq!(swipe(&mut reader, HIDDEN, 6.0, 20.0, 0.0, 2), None, "20 points is no swipe");
        // The system goes on with `Moved` events that have no `Started` before them, and then ends them.
        for _ in 0..12 {
            assert_eq!(reader.hear(hand(Phase::Moved, 30.0, 0.0, 6.0), HIDDEN), None);
        }
        assert_eq!(reader.hear(hand(Phase::Ended, 0.0, 0.0, 6.0), HIDDEN), None);
    }

    #[test]
    fn a_lift_with_no_gesture_under_way_ends_nothing_and_the_next_gesture_is_a_fresh_start() {
        let mut reader = Swipe::default();
        assert_eq!(reader.hear(hand(Phase::Ended, 30.0, 0.0, 6.0), HIDDEN), None, "no gesture is left to end");
        assert!(!reader.is_under_way());
        assert_eq!(swipe(&mut reader, HIDDEN, 6.0, 90.0, 0.0, 6), Some(Ask::Show));
        assert_eq!(swipe(&mut reader, SHOWN, 100.0, -90.0, 0.0, 6), Some(Ask::Hide));
    }

    #[test]
    fn two_starts_in_a_row_are_one_gesture_from_the_second() {
        // The system sends one when the fingers touch and one when they begin to move.
        let mut reader = Swipe::default();
        reader.hear(hand(Phase::Started, 0.0, 0.0, 6.0), HIDDEN);
        reader.hear(hand(Phase::Moved, 40.0, 0.0, 6.0), HIDDEN);
        reader.hear(hand(Phase::Started, 0.0, 0.0, 6.0), HIDDEN);
        reader.hear(hand(Phase::Moved, 30.0, 0.0, 6.0), HIDDEN);
        assert_eq!(reader.hear(hand(Phase::Ended, 0.0, 0.0, 6.0), HIDDEN), None, "30 points after the last start");
    }

    #[test]
    fn where_a_program_has_the_mouse_or_a_sheet_is_open_no_gesture_begins() {
        let barred = Rules { here: false, ..HIDDEN };
        assert_eq!(swipe(&mut Swipe::default(), barred, 6.0, 90.0, 0.0, 6), None);
        assert_eq!(swipe(&mut Swipe::default(), Rules { here: false, ..SHOWN }, 100.0, -90.0, 0.0, 6), None);
        // A gesture already under way is not cut by the rule changing at its end: it is judged by how it began.
        let mut reader = Swipe::default();
        reader.hear(hand(Phase::Started, 0.0, 0.0, 6.0), HIDDEN);
        reader.hear(hand(Phase::Moved, 90.0, 0.0, 6.0), HIDDEN);
        assert_eq!(reader.hear(hand(Phase::Ended, 0.0, 0.0, 6.0), Rules { here: false, ..HIDDEN }), Some(Ask::Show));
    }

    #[test]
    fn the_list_changing_during_a_gesture_does_not_turn_it_into_the_other() {
        // It began at the edge of a hidden list, and the list was shown by a button while the fingers were down.
        let mut reader = Swipe::default();
        reader.hear(hand(Phase::Started, 0.0, 0.0, 6.0), HIDDEN);
        reader.hear(hand(Phase::Moved, 90.0, 0.0, 6.0), SHOWN);
        assert_eq!(reader.hear(hand(Phase::Ended, 0.0, 0.0, 6.0), SHOWN), Some(Ask::Show), "its way was right for the list it began with");
    }

    fn alt(phase: Phase, dx: f32) -> Hand {
        Hand { alt: true, ..hand(phase, dx, 0.0, 6.0) }
    }

    #[test]
    fn with_option_a_swipe_needs_option_down_from_start_to_lift() {
        let mut reader = Swipe::default();
        reader.hear(alt(Phase::Started, 0.0), WITH_ALT);
        reader.hear(alt(Phase::Moved, 50.0), WITH_ALT);
        reader.hear(alt(Phase::Moved, 50.0), WITH_ALT);
        assert_eq!(reader.hear(alt(Phase::Ended, 0.0), WITH_ALT), Some(Ask::Show));

        // Never down.
        assert_eq!(swipe(&mut Swipe::default(), WITH_ALT, 6.0, 90.0, 0.0, 6), None);

        // Down at the start and let go half way: void, and what follows does not bring it back.
        let mut reader = Swipe::default();
        reader.hear(alt(Phase::Started, 0.0), WITH_ALT);
        reader.hear(alt(Phase::Moved, 40.0), WITH_ALT);
        reader.hear(hand(Phase::Moved, 40.0, 0.0, 6.0), WITH_ALT);
        reader.hear(alt(Phase::Moved, 40.0), WITH_ALT);
        assert_eq!(reader.hear(alt(Phase::Ended, 0.0), WITH_ALT), None);

        // Pressed half way: it was not down at the start, so the gesture was never followed.
        let mut reader = Swipe::default();
        reader.hear(hand(Phase::Started, 0.0, 0.0, 6.0), WITH_ALT);
        reader.hear(alt(Phase::Moved, 90.0), WITH_ALT);
        assert_eq!(reader.hear(alt(Phase::Ended, 0.0), WITH_ALT), None);
    }

    #[test]
    fn without_the_option_rule_option_makes_no_difference() {
        let mut reader = Swipe::default();
        reader.hear(alt(Phase::Started, 0.0), HIDDEN);
        reader.hear(alt(Phase::Moved, 90.0), HIDDEN);
        assert_eq!(reader.hear(alt(Phase::Ended, 0.0), HIDDEN), Some(Ask::Show));
    }

    #[test]
    fn forget_lets_go_of_a_gesture_under_way() {
        let mut reader = Swipe::default();
        reader.hear(hand(Phase::Started, 0.0, 0.0, 6.0), HIDDEN);
        reader.hear(hand(Phase::Moved, 90.0, 0.0, 6.0), HIDDEN);
        reader.forget();
        assert_eq!(reader.hear(hand(Phase::Ended, 0.0, 0.0, 6.0), HIDDEN), None);
    }
}
