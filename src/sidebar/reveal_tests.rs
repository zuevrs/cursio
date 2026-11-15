//! The rule of the pill that shows the window's top buttons under the pointer while the list is away (`reveal.rs`, design40): what brings it, what holds it, what ends it,
//! and the glide that it comes and goes on. No window: a pointer, a clock and the moment.

use super::reveal::*;
use std::time::{Duration, Instant};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// The capsule of the window's own buttons for the size that a window which cannot be asked takes (12 across on a pitch of 20), in real points.
fn usual() -> Option<f32> {
    Some(LightsSize::USUAL.capsule())
}

/// The usual strip for the pill at the usual scale, 44 high.
fn zone() -> Zone {
    Zone::of(shape(1.0, 2, usual()).right, 44.0)
}

/// A moment in which the pill may come: the window is in front, nothing is down, nothing is held, nothing covers it.
fn free() -> Moment {
    Moment { zone: zone(), free: true, pressed: false, held: false, covered: false }
}

/// A pill that the pointer brought, with the pointer still in the strip at `t0`.
fn up_at(t0: Instant) -> Pill {
    let mut pill = Pill::default();
    pill.point(Some((40.0, 20.0)));
    assert!(pill.settle(&free(), t0), "the pointer in the strip brings it");
    pill
}

#[test]
fn the_three_numbers_are_the_ones_to_try_and_are_named_in_the_designs_table() {
    // Rex's motion is in no still, so these are the numbers to try; each is a name of `design::motion`, so a change of the table moves them together.
    assert_eq!((COME.time, GO.time, WAIT), (ms(150), ms(300), ms(1200)));
    assert_eq!((COME.time, GO.time, WAIT), (crate::design::motion::NORMAL, crate::design::motion::SLOWER, crate::design::motion::HOLD));
    assert!(GO.time > COME.time, "what leaves takes longer than what comes");
    assert_eq!(NARROW, 700.0);
}

#[test]
fn the_pointer_in_the_strip_brings_the_pill_and_a_pointer_elsewhere_does_not() {
    let now = Instant::now();
    let mut pill = Pill::default();
    assert!(!pill.is_up(), "at rest it is down");
    for place in [(200.0, 20.0), (40.0, 60.0), (600.0, 10.0), (-1.0, 20.0), (40.0, -1.0), (400.0, 400.0)] {
        pill.point(Some(place));
        assert!(!pill.settle(&free(), now), "{place:?} is outside the strip");
    }
    for place in [(0.0, 0.0), (40.0, 20.0), (100.0, 43.9), (159.0, 20.0)] {
        let mut pill = Pill::default();
        pill.point(Some(place));
        assert!(pill.settle(&free(), now), "{place:?} is in the strip");
    }
    let mut pill = Pill::default();
    pill.point(None);
    assert!(!pill.settle(&free(), now), "a pointer that is not in the window brings nothing");
    pill.point(Some((f32::NAN, 10.0)));
    assert!(!pill.settle(&free(), now), "a pointer with no number for a place is nowhere");
}

#[test]
fn the_pointer_does_not_bring_it_while_the_window_is_not_in_front_a_button_is_down_or_something_covers_the_window() {
    let now = Instant::now();
    for (name, moment) in [
        ("not free", Moment { free: false, ..free() }),
        ("a button is down", Moment { pressed: true, ..free() }),
        ("covered", Moment { covered: true, ..free() }),
    ] {
        let mut pill = Pill::default();
        pill.point(Some((40.0, 20.0)));
        assert!(!pill.settle(&moment, now), "{name}");
    }
    // A pointer that arrives with a button down and lets it go in the strip brings it then.
    let mut pill = Pill::default();
    pill.point(Some((40.0, 20.0)));
    assert!(!pill.settle(&Moment { pressed: true, ..free() }, now));
    assert!(pill.settle(&free(), now + ms(10)), "the button is up and the pointer is where it was");
}

#[test]
fn it_goes_the_wait_after_the_pointer_has_left_and_not_before() {
    let t0 = Instant::now();
    let mut pill = up_at(t0);
    pill.point(Some((300.0, 300.0)));
    assert!(pill.settle(&free(), t0), "the pointer has just left: it stays");
    assert_eq!(pill.leaves_in(t0), Some(WAIT), "and the clock begins");
    assert!(pill.settle(&free(), t0 + ms(1199)), "a millisecond short of 1.2 s it is still there");
    assert_eq!(pill.leaves_in(t0 + ms(1199)), Some(ms(1)));
    assert!(!pill.settle(&free(), t0 + ms(1200)), "at 1.2 s it goes");
    assert_eq!(pill.leaves_in(t0 + ms(1200)), None, "and no clock runs for a pill that is down");
}

#[test]
fn a_pointer_that_comes_back_in_time_keeps_it_and_the_wait_begins_again_from_the_next_leaving() {
    let t0 = Instant::now();
    let mut pill = up_at(t0);
    pill.point(Some((300.0, 300.0)));
    assert!(pill.settle(&free(), t0));
    pill.point(Some((100.0, 20.0)));
    assert!(pill.settle(&free(), t0 + ms(1000)), "back in the strip at 1.0 s");
    assert_eq!(pill.leaves_in(t0 + ms(1000)), None, "no clock runs while it is over the strip");
    pill.point(Some((300.0, 300.0)));
    assert!(pill.settle(&free(), t0 + ms(1500)));
    assert!(pill.settle(&free(), t0 + ms(2600)), "the wait began at 1.5 s, not at 0");
    assert!(!pill.settle(&free(), t0 + ms(2700)));
}

#[test]
fn a_pointer_that_leaves_the_window_begins_the_wait_too() {
    let t0 = Instant::now();
    let mut pill = up_at(t0);
    pill.point(None);
    assert!(pill.settle(&free(), t0));
    assert!(!pill.settle(&free(), t0 + WAIT));
}

#[test]
fn an_open_menu_of_the_corner_holds_it_for_as_long_as_it_is_open_and_the_wait_begins_when_it_is_shut() {
    let t0 = Instant::now();
    let mut pill = up_at(t0);
    pill.point(Some((300.0, 300.0)));
    let held = Moment { held: true, ..free() };
    assert!(pill.settle(&held, t0), "the pointer left, a menu is open");
    assert!(pill.settle(&held, t0 + ms(60_000)), "a minute later the menu is still open: so is the pill");
    assert_eq!(pill.leaves_in(t0 + ms(60_000)), None, "no clock runs while something holds it");
    assert!(pill.settle(&free(), t0 + ms(60_001)), "the menu is shut: the wait begins now");
    assert!(pill.settle(&free(), t0 + ms(61_200)));
    assert!(!pill.settle(&free(), t0 + ms(61_201)));
}

#[test]
fn something_that_covers_the_window_puts_it_away_at_once_and_it_does_not_come_back_by_itself() {
    let t0 = Instant::now();
    let mut pill = up_at(t0);
    assert!(!pill.settle(&Moment { covered: true, ..free() }, t0 + ms(5)), "the palette opened over a pill that the pointer holds");
    assert_eq!(pill.leaves_in(t0 + ms(5)), None);
    assert!(pill.settle(&free(), t0 + ms(10)), "what covered it is gone and the pointer is in the strip: it comes again, as it does for a pointer that arrives");
}

#[test]
fn a_press_outside_the_strip_puts_it_away_at_once_and_a_press_in_the_strip_or_in_a_menu_of_its_own_does_not() {
    let t0 = Instant::now();
    let mut pill = up_at(t0);
    pill.point(Some((300.0, 300.0)));
    assert!(pill.settle(&free(), t0));
    pill.press(&free());
    assert!(!pill.is_up(), "a press in a pane: the person is working there");
    // A press in the strip is on a button, or on the head in the pill's gap: the pill stays.
    let mut pill = up_at(t0);
    pill.press(&free());
    assert!(pill.is_up());
    // A press that dismisses a menu of the corner is that menu's.
    let mut pill = up_at(t0);
    pill.point(Some((300.0, 300.0)));
    pill.press(&Moment { held: true, ..free() });
    assert!(pill.is_up());
    // Down, a press changes nothing.
    let mut pill = Pill::default();
    pill.press(&free());
    assert!(!pill.is_up());
}

#[test]
fn forgetting_puts_it_away_and_keeps_where_the_pointer_is() {
    let t0 = Instant::now();
    let mut pill = up_at(t0);
    pill.point(Some((300.0, 300.0)));
    pill.settle(&free(), t0);
    pill.forget();
    assert!(!pill.is_up());
    assert_eq!(pill.leaves_in(t0), None);
    assert_eq!(pill.pointer(), Some((300.0, 300.0)), "the pointer's place is the window's to know, whatever the pill does");
}

#[test]
fn the_glide_begins_where_it_was_ends_exactly_where_it_goes_and_comes_faster_than_it_goes() {
    let t0 = Instant::now();
    let coming = Glide::new(0.0, 1.0, t0);
    assert_eq!(coming.at(t0), 0.0);
    assert_eq!(coming.at(t0 + COME.time), 1.0, "all in, to the last bit, when its time is over");
    assert_eq!(coming.at(t0 + ms(10_000)), 1.0, "and no more than that");
    assert!(!coming.over(t0 + ms(149)) && coming.over(t0 + ms(150)));
    let going = Glide::new(1.0, 0.0, t0);
    assert_eq!(going.at(t0), 1.0);
    assert_eq!(going.at(t0 + GO.time), 0.0);
    assert!(!going.over(t0 + ms(299)) && going.over(t0 + ms(300)));
    // Both only ever move one way.
    let mut last = 0.0;
    for step in 0..=15 {
        let now = coming.at(t0 + ms(10 * step));
        assert!(now >= last, "the way in does not go back at {step}0 ms");
        last = now;
    }
    let mut last = 1.0;
    for step in 0..=30 {
        let now = going.at(t0 + ms(10 * step));
        assert!(now <= last, "the way out does not come back at {step}0 ms");
        last = now;
    }
    // A glide that is turned half way begins from where the pill was, and takes the time of its own direction.
    let turned = Glide::new(0.4, 1.0, t0);
    assert_eq!((turned.at(t0), turned.at(t0 + COME.time)), (0.4, 1.0));
    assert_eq!(Glide::new(0.4, 0.0, t0).tempo(), GO);
}

#[test]
fn the_strip_is_never_narrower_than_the_pill_and_a_margin() {
    let plain = shape(1.0, 2, usual());
    assert!(plain.right + ZONE_MARGIN <= ZONE_WIDTH, "the usual pill ends at {} inside a strip of {ZONE_WIDTH}", plain.right);
    assert_eq!(Zone::of(plain.right, 44.0), Zone { width: ZONE_WIDTH, height: 44.0 });
    // The buttons the system draws on this Mac (14 across on a pitch of 23, fix422) make the pill 8 points wider, and the strip is made for it: it grows with the pill, to 166.
    let drawn = shape(1.0, 2, Some(LightsSize { diameter: 14.0, pitch: 23.0 }.capsule()));
    assert_eq!(drawn.right, plain.right + 8.0, "the capsule is 76 wide and not 68");
    assert_eq!(Zone::of(drawn.right, 44.0).width, drawn.right + ZONE_MARGIN, "{drawn:?} is past what the usual strip holds");
    // A window drawn smaller (an interface scale of 0.8) has the window's own buttons wider in design points: the strip grows with the pill.
    let small = shape(0.8, 2, usual());
    let strip = Zone::of(small.right, 44.0);
    assert!(small.right > plain.right, "{} then {}", plain.right, small.right);
    assert!(strip.width >= small.right + ZONE_MARGIN, "{strip:?} for a pill that ends at {}", small.right);
    // The pointer on the last point of the pill is in the strip.
    assert!(strip.holds(Some((small.right - 0.5, 20.0))));
    // The look's own row is the height; a compact look has less.
    assert_eq!(Zone::of(plain.right, 38.0).height, 38.0);
}

#[test]
fn the_capsules_stand_clear_of_each_other_and_the_buttons_have_their_room() {
    let one = shape(1.0, 2, usual());
    let (left, lights) = one.lights.expect("the window's own buttons have a capsule");
    // Mended to the new fact by fix422 (rule 8): the width was a constant 70 (`LIGHTS_END` 80 less `EDGE`), which fitted no size of the system's buttons; it is made for them now, two pitches,
    // a button and `PAD` at each end: 68 for the usual 12 across on a pitch of 20 and 76 for the 14 on 23 that this Mac draws.
    assert_eq!((left, lights), (EDGE, 68.0), "10 points from the edge, 68 wide, at the usual scale");
    let (at, width) = one.buttons.expect("two buttons have a capsule");
    assert_eq!(at, left + lights + BETWEEN, "the second capsule begins a gap after the first");
    // Two buttons of the bar's size, the room of INSIDE between them and round them.
    assert_eq!(width, 2.0 * crate::design::rhythm::CONTROL + 3.0 * INSIDE);
    assert_eq!(one.right, at + width);
    // A button that the person hid (Sessions) leaves one button.
    let (_, narrow) = shape(1.0, 1, usual()).buttons.unwrap();
    assert_eq!(narrow, crate::design::rhythm::CONTROL + 2.0 * INSIDE);
    // Where there are no buttons of the window's own (not a Mac's window) the first capsule is the buttons'.
    let bare = shape(1.0, 2, None);
    assert!(bare.lights.is_none());
    assert_eq!(bare.buttons.unwrap().0, EDGE, "the buttons' capsule takes the window's own place");
    // Nothing at all has no capsule.
    let none = shape(1.0, 0, None);
    assert!(none.lights.is_none() && none.buttons.is_none());
    // The capsule is the bar's button and its room: 32, as tall as the row's buttons need.
    assert_eq!(CAPSULE, crate::design::rhythm::CONTROL + 2.0 * INSIDE);
}
