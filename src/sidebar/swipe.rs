//! The two-finger swipe that shows and hides the list of vertical tabs (`sidebar_swipe`, build118 t4), read from the scroll events that the
//! trackpad sends while the fingers are on it.
//!
//! GPUI 0.3.9 on the Mac does know a swipe (`NSEventTypeSwipe`, `gpui-pre-macos/src/events.rs`), but it makes it a Back or Forward mouse button
//! that comes once, when the fingers are up, with no travel and no place: no use for a swipe that has to go a way and far enough. So the
//! swipe is read here from the scroll events themselves, which carry a phase (the fingers came down, move, lifted) and the pointer's place.
//!
//! Which way is which follows the FINGERS: the fingers going right is a positive `dx`, and that opens the list from the left edge; fingers going left
//! closes it. GPUI hands over the way the CONTENT went, which is the fingers' way only with natural scrolling (the Mac's default) and the other way
//! about for a person who turned it off in the System Settings. So the window asks the system which it is, once for each gesture
//! (`scroll_direction::natural`), and turns the sign with `fingers_dx` before it makes a `Hand`: the reader below never sees the content's way.
//!
//! Nothing here reads a clock, a window or the system: a gesture is a run of `Hand`s and what the window knows about the moment is the `Rules`, so
//! each of the ways it can go wrong is a test of numbers. `TRAVEL` and `MOSTLY` are the numbers of Rex's own swipe (44 points, level within 1.6 to 1: his A1044a-b of 2026-11-21, read
//! from its code), and so is the place it begins: anywhere, since the one thing its begin test asks is that the fingers come down inside the content (his word of 2026-12-09). What a swipe
//! leaves alone is the window's to say (`Rules::here`): a program that has the mouse, a sheet, and a box that goes sideways by itself (`crate::sideways`), which is Rex's one guard.

/// How far the fingers went sideways, from how far the system says the content went. With natural scrolling the content follows the fingers and the
/// two are one number; with it off the content goes the other way and the sign is turned, so that a swipe that shows the list is the fingers going
/// right for every person, whatever the system's setting is. It takes the setting as an argument so that a test says both without a system.
pub fn fingers_dx(content_dx: f32, natural: bool) -> f32 {
    if natural { content_dx } else { -content_dx }
}

/// Where an event is in the gesture of the fingers (GPUI's `TouchPhase`; it has no word for a cancelled gesture, the Mac's `Cancelled` comes as
/// `Moved`). The system's momentum, which goes on after the fingers lift, comes as `Moved` with no gesture under way, and is ignored for that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Started,
    Moved,
    Ended,
}

/// One scroll event: its phase, whether it is a trackpad's (a wheel with notches is not, and never swipes), how far the FINGERS moved in
/// points (`fingers_dx`: right is positive whatever the system's scroll direction is), where the pointer is (across the window, from its left
/// edge) and whether ⌥ is down.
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
    /// Whether a gesture may begin where the fingers are: false over a program that has the mouse, over a box that goes sideways by itself (a block of code, a table), with a sheet or the palette open, and the like.
    pub here: bool,
}

/// How far the fingers must go along the way, in points, for a swipe: a hand that only rests on the pad or wanders is not one. 44, as Rex's swipe takes it (it was 60).
pub const TRAVEL: f32 = 44.0;
/// How much more the fingers must go along the way than across it: 1.6 is within about 32 degrees of the level, as Rex's swipe takes it (it was 2, within about 27).
pub const MOSTLY: f32 = 1.6;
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

/// The gesture that begins with this event, if it may: anywhere the window lets it (`Rules::here`), to put the list away when it is shown and to bring it back when it is not. The place of the hand
/// says nothing more: it was the list's own width when the list was shown and a band of 28 points at the left edge when it was not, and Rex's begin test asks only that the fingers are inside the content.
fn begins(hand: Hand, rules: Rules) -> Option<Under> {
    rules.here.then_some(Under { along: hand.dx, across: hand.dy, shown: rules.list_shown })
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

    // Mended to the new fact (his A1044a-b, rule 8): the travel was sixty points; it is the forty-four of Rex's swipe.
    #[test]
    fn the_travel_is_forty_four_points_and_forty_four_is_enough() {
        assert_eq!(swipe(&mut Swipe::default(), HIDDEN, 6.0, 43.0, 0.0, 5), None);
        assert_eq!(swipe(&mut Swipe::default(), HIDDEN, 6.0, 44.0, 0.0, 5), Some(Ask::Show));
        assert_eq!(swipe(&mut Swipe::default(), SHOWN, 6.0, -43.0, 0.0, 5), None);
        assert_eq!(swipe(&mut Swipe::default(), SHOWN, 6.0, -44.0, 0.0, 5), Some(Ask::Hide));
    }

    // Mended to the new fact (his A1044a-b, rule 8): 80 along and 50 across was a diagonal at 2 to 1, and is level enough at 1.6 to 1; the diagonal is 60 across now.
    #[test]
    fn a_swipe_that_is_not_mostly_level_is_not_one() {
        assert_eq!(swipe(&mut Swipe::default(), HIDDEN, 6.0, 80.0, 60.0, 8), None, "80 along and 60 across is a diagonal");
        assert_eq!(swipe(&mut Swipe::default(), HIDDEN, 6.0, 80.0, 40.0, 8), Some(Ask::Show), "twice as far along is level enough");
        assert_eq!(swipe(&mut Swipe::default(), HIDDEN, 6.0, 20.0, 200.0, 8), None, "a vertical scroll with a little drift is no swipe");
        assert_eq!(swipe(&mut Swipe::default(), HIDDEN, 6.0, 80.0, -40.0, 8), Some(Ask::Show), "up or down makes no difference");
    }

    // Mended to the new fact (his word of 2026-12-09, rule 8): the swipe was read only from a band of 28 points at the edge to show the list and over the list to put it away, and it begins anywhere now, as Rex's does.
    #[test]
    fn a_swipe_begins_anywhere_over_the_window_to_show_the_list_and_to_put_it_away() {
        for from in [0.0, 6.0, 28.0, 400.0, 1200.0] {
            assert_eq!(swipe(&mut Swipe::default(), HIDDEN, from, 90.0, 0.0, 6), Some(Ask::Show), "from {from} points, to the right, with the list away");
        }
        for from in [0.0, 120.0, 259.0, 260.0, 400.0, 1200.0] {
            assert_eq!(swipe(&mut Swipe::default(), SHOWN, from, -90.0, 0.0, 6), Some(Ask::Hide), "from {from} points, to the left, with the list shown");
        }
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

    /// New with fix434: the sign of the system's scroll direction, said for both values of the setting and with no system asked.
    #[test]
    fn the_fingers_way_is_the_contents_with_natural_scrolling_and_the_other_way_without_it() {
        assert_eq!(fingers_dx(84.0, true), 84.0);
        assert_eq!(fingers_dx(-31.0, true), -31.0);
        assert_eq!(fingers_dx(84.0, false), -84.0);
        assert_eq!(fingers_dx(-31.0, false), 31.0);
        assert_eq!(fingers_dx(0.0, true), 0.0);
        assert_eq!(fingers_dx(0.0, false), 0.0, "no travel is no travel either way");
        assert_eq!(fingers_dx(fingers_dx(12.5, false), false), 12.5, "turning twice is not turning");
    }

    /// The same fingers, going right from the edge: with natural scrolling the system says the content went right (positive), with it off it
    /// says the content went left (negative). Once the window turns the sign, the reader shows the list for both, and for neither when the
    /// sign is not turned for the person with it off: that is the fault this pins.
    #[test]
    fn a_person_with_natural_scrolling_off_swipes_right_to_show_the_list_as_one_with_it_on_does() {
        let gesture = |natural: bool, content_dx: f32, turned: bool| {
            let mut reader = Swipe::default();
            let seen = |dx: f32| if turned { fingers_dx(dx, natural) } else { dx };
            reader.hear(hand(Phase::Started, 0.0, 0.0, 6.0), HIDDEN);
            for _ in 0..6 {
                reader.hear(hand(Phase::Moved, seen(content_dx / 6.0), 1.0, 6.0), HIDDEN);
            }
            reader.hear(hand(Phase::Ended, 0.0, 0.0, 6.0), HIDDEN)
        };
        assert_eq!(gesture(true, 90.0, true), Some(Ask::Show), "natural scrolling on: the content went right with the fingers");
        assert_eq!(gesture(false, -90.0, true), Some(Ask::Show), "natural scrolling off: the content went left, the fingers right");
        assert_eq!(gesture(false, -90.0, false), None, "and the content's way read as the fingers' shows nothing: the fault");
        // And the way back: the fingers going left over the list put it away for both.
        let hide = |natural: bool, content_dx: f32| {
            let mut reader = Swipe::default();
            reader.hear(hand(Phase::Started, 0.0, 0.0, 120.0), SHOWN);
            for _ in 0..6 {
                reader.hear(hand(Phase::Moved, fingers_dx(content_dx / 6.0, natural), 1.0, 120.0), SHOWN);
            }
            reader.hear(hand(Phase::Ended, 0.0, 0.0, 120.0), SHOWN)
        };
        assert_eq!(hide(true, -90.0), Some(Ask::Hide));
        assert_eq!(hide(false, 90.0), Some(Ask::Hide));
    }
}
