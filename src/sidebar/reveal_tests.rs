//! The rule of the pill that shows the window's top buttons under the pointer while the list is away (`reveal.rs`, design40): what brings it, what holds it, what ends it,
//! and the glide that it comes and goes on. No window: a pointer and the moment. Mended to the new facts by his A1044a-b (2026-11-21, rule 8): Rex's top buttons take no wait, are
//! brought by a band as wide as the window, are kept by a margin of 12 points under it, come and go in 120 ms and slide eight points as they fade; the numbers themselves are
//! `zone_rex_tests`.

use super::reveal::*;
use std::time::{Instant};
use crate::testkit::small::ms;

/// The capsule of the window's own buttons for the size that a window which cannot be asked takes (12 across on a pitch of 20), in real points.
fn usual() -> Option<f32> {
    Some(LightsSize::USUAL.capsule())
}

/// The band of a window 900 wide: all of its width, 44 high, with the margin under it.
fn band() -> Zone {
    Zone::across(900.0, 44.0)
}

/// The usual band for the pill of a Windows window at the usual scale, 44 high: as far as the pill and a margin.
fn corner() -> Zone {
    Zone::of(shape(1.0, 2, usual()).right, 44.0)
}

/// A moment in which the pill may come: the window is in front, nothing is down, nothing is held, nothing covers it.
fn free() -> Moment {
    Moment { zone: band(), free: true, pressed: false, held: false, focus: false, covered: false }
}

/// A pill that the pointer brought, with the pointer still in the band.
fn up() -> Pill {
    let mut pill = Pill::default();
    pill.point(Some((40.0, 20.0)));
    assert!(pill.settle(&free()), "the pointer in the band brings it");
    pill
}

#[test]
fn the_numbers_are_those_of_rexs_own_top_buttons_and_are_named_in_the_designs_table() {
    // Each is a name of `design::motion`, so a change of the table moves them together.
    assert_eq!((COME.time, GO.time), (ms(120), ms(120)));
    assert_eq!((COME, GO), (crate::design::motion::CHROME_IN, crate::design::motion::CHROME_OUT));
    assert_eq!((COME.curve, GO.curve), (crate::design::motion::Curve::EASE_OUT, crate::design::motion::Curve::EASE_IN), "an ease-out coming in and an ease-in going out");
    assert_eq!((SLIDE, ZONE_MARGIN), (8.0, 12.0));
    assert_eq!(NARROW, 700.0);
    assert_eq!(LEAVE, ms(0), "Rex's row has no timer: it goes the moment the pointer is past the margin, and the strip of tabs reads this very number");
}

/// His A1144d (`pack_top_bar_like_rex_1127`): the whole row of the bar that hides with its strip (`workspace/strip_hide.rs`) and the pill are ONE rule at the top of the window, so what they share is written once. The time,
/// the slide and the margin of the strip are the very items that the pill reads (a change of one moves both), and the strip's glide is this file's `Glide`: the same curves, the same start from what was drawn.
#[test]
fn the_pill_and_the_row_that_hides_with_the_strip_share_their_numbers_and_their_glide() {
    use crate::design::{self, motion};
    assert_eq!((COME.time, GO.time), (motion::STRIP, motion::STRIP), "one time for all that hides at the top");
    assert_eq!((SLIDE, ZONE_MARGIN), (design::STRIP_SLIDE, design::STRIP_MARGIN), "one slide and one margin");
    let start = Instant::now();
    let turned = Glide::new(0.4, 0.0, start);
    assert_eq!(turned.at(start), 0.4, "a glide that was turned round begins from what was drawn");
    assert_eq!(turned.at(start + motion::STRIP), 0.0, "and ends in the time of the strip");
}

#[test]
fn the_pointer_in_the_band_brings_the_pill_and_a_pointer_elsewhere_does_not() {
    let mut pill = Pill::default();
    assert!(!pill.is_up(), "at rest it is down");
    // Past the foot of the band (44), past either edge of the window, and in the margin that only keeps a pill: none of these brings it.
    for place in [(40.0, 44.0), (40.0, 50.0), (40.0, 55.9), (40.0, 60.0), (900.0, 20.0), (-1.0, 20.0), (40.0, -1.0), (400.0, 400.0)] {
        pill.point(Some(place));
        assert!(!pill.settle(&free()), "{place:?} is outside the band");
    }
    // The band is the width of the window: the right end of it brings the pill as the left does.
    for place in [(0.0, 0.0), (40.0, 20.0), (100.0, 43.9), (159.0, 20.0), (450.0, 20.0), (600.0, 10.0), (880.0, 10.0), (899.5, 20.0)] {
        let mut pill = Pill::default();
        pill.point(Some(place));
        assert!(pill.settle(&free()), "{place:?} is in the band");
    }
    let mut pill = Pill::default();
    pill.point(None);
    assert!(!pill.settle(&free()), "a pointer that is not in the window brings nothing");
    pill.point(Some((f32::NAN, 10.0)));
    assert!(!pill.settle(&free()), "a pointer with no number for a place is nowhere");
}

#[test]
fn the_pointer_does_not_bring_it_while_the_window_is_not_in_front_a_button_is_down_or_something_covers_the_window() {
    for (name, moment) in [
        ("not free", Moment { free: false, ..free() }),
        ("a button is down", Moment { pressed: true, ..free() }),
        ("covered", Moment { covered: true, ..free() }),
    ] {
        let mut pill = Pill::default();
        pill.point(Some((40.0, 20.0)));
        assert!(!pill.settle(&moment), "{name}");
    }
    // A pointer that arrives with a button down and lets it go in the band brings it then.
    let mut pill = Pill::default();
    pill.point(Some((40.0, 20.0)));
    assert!(!pill.settle(&Moment { pressed: true, ..free() }));
    assert!(pill.settle(&free()), "the button is up and the pointer is where it was");
}

#[test]
fn it_goes_the_moment_the_pointer_is_past_the_margin_under_the_band_and_not_before() {
    let mut pill = up();
    // The margin is the 12 points under the band's 44: the pill is kept there, up to the last point of it.
    for place in [(40.0, 44.0), (300.0, 50.0), (900.0 - 1.0, 55.9)] {
        pill.point(Some(place));
        assert!(pill.settle(&free()), "{place:?} is in the margin: the pill stays");
    }
    // Past it the pill goes in the answer to that very pointer, with nothing to wait for.
    pill.point(Some((300.0, 56.0)));
    assert!(!pill.settle(&free()), "56 is past the margin (44 and 12)");
    assert!(!pill.is_up());
    // The margin only holds: a pointer that comes back into it does not bring the pill again.
    pill.point(Some((300.0, 50.0)));
    assert!(!pill.settle(&free()), "the margin brings nothing");
    pill.point(Some((300.0, 20.0)));
    assert!(pill.settle(&free()), "the band does");
}

#[test]
fn a_pointer_that_leaves_the_window_puts_it_away_at_once() {
    let mut pill = up();
    pill.point(None);
    assert!(!pill.settle(&free()), "the pointer is not in the window: the pill is gone with no wait");
}

#[test]
fn an_open_menu_of_the_corner_holds_it_for_as_long_as_it_is_open_and_it_goes_when_it_is_shut_if_the_pointer_is_past_the_margin() {
    let mut pill = up();
    pill.point(Some((300.0, 300.0)));
    let held = Moment { held: true, ..free() };
    assert!(pill.settle(&held), "the pointer left, a menu is open");
    assert!(pill.settle(&held), "and as long as the menu is open so is the pill");
    assert!(!pill.settle(&free()), "the menu is shut and the pointer is far from the band: it goes now, with no wait");
    // A menu shut with the pointer in the margin leaves the pill, as the pointer does.
    let mut pill = up();
    pill.point(Some((300.0, 50.0)));
    assert!(pill.settle(&held));
    assert!(pill.settle(&free()), "the menu is shut and the pointer is in the margin: the pill stays");
}

/// His A1374: the head's menu holds the row that its head is drawn with, as the corner's does, and a name that is being typed in the row holds it too: the window's buttons and the head came and
/// went by two rules, and a pointer that moved from a head into its menu lost the buttons. What the window knows of that is `held` and `focus`; the rule is one.
#[test]
fn a_name_being_typed_holds_it_as_a_menu_does_each_alone_and_both_and_neither_brings_it() {
    let (menu, typing) = (Moment { held: true, ..free() }, Moment { focus: true, ..free() });
    let both = Moment { held: true, focus: true, ..free() };
    // Far from the band, a pill that is up stays for each of the two, and goes the moment the last is let go.
    for (name, moment) in [("a menu", menu), ("a name being typed", typing), ("both", both)] {
        let mut pill = up();
        pill.point(Some((300.0, 300.0)));
        assert!(pill.settle(&moment), "{name}: the pointer left and it stays");
        assert!(pill.settle(&moment), "{name}: and as long as it lasts");
        assert!(!pill.settle(&free()), "{name}: it is let go and the pointer is far from the band: gone at once");
    }
    let mut pill = up();
    pill.point(Some((300.0, 300.0)));
    assert!(pill.settle(&both));
    assert!(pill.settle(&typing), "the menu is shut while the name is typed: it stays");
    assert!(pill.settle(&menu), "the name is done while the menu is open: it stays");
    assert!(!pill.settle(&free()), "the last is let go");
    // Neither brings a pill that is away: only the band does.
    for (name, moment) in [("a menu", menu), ("a name being typed", typing), ("both", both)] {
        let mut pill = Pill::default();
        pill.point(Some((300.0, 300.0)));
        assert!(!pill.settle(&moment), "{name}: the pointer is far from the band");
        pill.point(Some((300.0, 50.0)));
        assert!(!pill.settle(&moment), "{name}: the margin keeps and brings nothing");
        pill.point(Some((300.0, 20.0)));
        assert!(pill.settle(&moment), "{name}: the band brings it");
    }
}

#[test]
fn something_that_covers_the_window_puts_it_away_at_once_and_it_comes_again_for_a_pointer_in_the_band() {
    let mut pill = up();
    assert!(!pill.settle(&Moment { covered: true, ..free() }), "the palette opened over a pill that the pointer holds");
    assert!(pill.settle(&free()), "what covered it is gone and the pointer is in the band: it comes again, as it does for a pointer that arrives");
}

#[test]
fn a_press_outside_the_band_puts_it_away_at_once_and_a_press_in_the_band_or_in_a_menu_of_its_own_does_not() {
    let mut pill = up();
    pill.point(Some((300.0, 300.0)));
    pill.press(&free());
    assert!(!pill.is_up(), "a press in a pane: the person is working there");
    // The margin under the band is part of a pane too: a press there is the pane's.
    let mut pill = up();
    pill.point(Some((300.0, 50.0)));
    assert!(pill.settle(&free()), "the margin keeps the pill");
    pill.press(&free());
    assert!(!pill.is_up(), "and a press in it puts the pill away");
    // A press in the band is on a button, or on the head in the pill's gap: the pill stays.
    let mut pill = up();
    pill.press(&free());
    assert!(pill.is_up());
    // A press that dismisses a menu of the corner is that menu's.
    let mut pill = up();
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
    let mut pill = up();
    pill.point(Some((300.0, 300.0)));
    pill.forget();
    assert!(!pill.is_up());
    assert_eq!(pill.pointer(), Some((300.0, 300.0)), "the pointer's place is the window's to know, whatever the pill does");
}

#[test]
fn the_glide_begins_where_it_was_ends_exactly_where_it_goes_and_each_way_is_120_ms() {
    let t0 = Instant::now();
    let coming = Glide::new(0.0, 1.0, t0);
    assert_eq!(coming.at(t0), 0.0);
    assert_eq!(coming.at(t0 + COME.time), 1.0, "all in, to the last bit, when its time is over");
    assert_eq!(coming.at(t0 + ms(10_000)), 1.0, "and no more than that");
    assert!(!coming.over(t0 + ms(119)) && coming.over(t0 + ms(120)));
    let going = Glide::new(1.0, 0.0, t0);
    assert_eq!(going.at(t0), 1.0);
    assert_eq!(going.at(t0 + GO.time), 0.0);
    assert!(!going.over(t0 + ms(119)) && going.over(t0 + ms(120)));
    // Both only ever move one way.
    let mut last = 0.0;
    for step in 0..=12 {
        let now = coming.at(t0 + ms(10 * step));
        assert!(now >= last, "the way in does not go back at {step}0 ms");
        last = now;
    }
    let mut last = 1.0;
    for step in 0..=12 {
        let now = going.at(t0 + ms(10 * step));
        assert!(now <= last, "the way out does not come back at {step}0 ms");
        last = now;
    }
    // An ease-out coming in is quick at first, an ease-in going out is slow at first: half way through its time one is well past half way and the other has hardly left.
    assert!(coming.at(t0 + ms(60)) > 0.6 && going.at(t0 + ms(60)) > 0.6, "{} and {}", coming.at(t0 + ms(60)), going.at(t0 + ms(60)));
    assert!(coming.at(t0 + ms(12)) > 0.15, "the way in has done a sixth of it in a tenth of its time: {}", coming.at(t0 + ms(12)));
    assert!(1.0 - going.at(t0 + ms(12)) < 0.05, "the way out has hardly begun after a tenth of its time: {}", going.at(t0 + ms(12)));
    // A glide that is turned half way begins from where the pill was, and takes the time of its own direction.
    let turned = Glide::new(0.4, 1.0, t0);
    assert_eq!((turned.at(t0), turned.at(t0 + COME.time)), (0.4, 1.0));
    assert_eq!(Glide::new(0.4, 0.0, t0).tempo(), GO);
}

#[test]
fn the_pill_stands_eight_points_toward_the_top_edge_when_it_is_away_and_comes_down_to_its_place_as_it_fades_in() {
    assert_eq!(lift(0.0), -8.0, "away: eight points up");
    assert_eq!(lift(1.0), 0.0, "in: at its place");
    assert_eq!(lift(0.5), -4.0, "the slide is as far along as the fade is");
    assert_eq!((lift(-1.0), lift(2.0)), (-8.0, 0.0), "a share out of its range is held to it");
}

#[test]
fn the_band_is_the_width_of_the_window_and_the_corners_is_never_narrower_than_the_pill_and_a_margin() {
    // Mended to the new fact (his A1283i, rule 8): the title row of a shown list is never brought by a strip of its own any more, so a band is the whole of its width and height again (`Zone` has no `bring`).
    assert_eq!(Zone::across(900.0, 44.0), Zone { width: 900.0, height: 44.0, margin: ZONE_MARGIN }, "all the window across, the row down, and the margin under it");
    assert_eq!(Zone::across(0.0, 0.0), Zone { width: 1.0, height: 1.0, margin: ZONE_MARGIN }, "a window with no size has a band of a point and not none");
    let plain = shape(1.0, 2, usual());
    assert!(plain.right + ZONE_MARGIN <= ZONE_WIDTH, "the usual pill ends at {} inside a strip of {ZONE_WIDTH}", plain.right);
    assert_eq!(corner(), Zone { width: ZONE_WIDTH, height: 44.0, margin: ZONE_MARGIN });
    // The buttons the system draws on this Mac (14 across on a pitch of 23, fix422) make the pill wider by two pitches' difference, and the strip is made for it: it grows with the pill.
    // Mended to the new fact (the capsule-size pack, rule 8): the capsule is two pitches and its own thickness wide, so the size of a button no longer adds to it (it added 2 more).
    let drawn = shape(1.0, 2, Some(LightsSize::square(14.0, 23.0).capsule()));
    assert_eq!(drawn.right, plain.right + 2.0 * (23.0 - 20.0), "the capsule is wider by the two pitches' difference and by nothing else");
    // Mended to the new fact (the capsule-size pack, rule 8): the pill is narrower now, and with the buttons of a Mac (142 across and its margin, 154) it still fits the usual strip of 160, so the strip
    // is as wide as ever there and grows with the pill only past it.
    assert_eq!(Zone::of(drawn.right, 44.0).width, ZONE_WIDTH.max(drawn.right + ZONE_MARGIN), "{drawn:?} is what the strip holds: the usual width, and more only for a pill that is wider");
    // A window drawn smaller (an interface scale of 0.8) has the window's own buttons wider in design points: the strip grows with the pill.
    let small = shape(0.8, 2, usual());
    let strip = Zone::of(small.right, 44.0);
    assert!(small.right > plain.right, "{} then {}", plain.right, small.right);
    assert!(strip.width >= small.right + ZONE_MARGIN, "{strip:?} for a pill that ends at {}", small.right);
    // The pointer on the last point of the pill is in the strip.
    assert!(strip.in_band(Some((small.right - 0.5, 20.0))));
    // The look's own row is the height; a compact look has less.
    assert_eq!(Zone::of(plain.right, 38.0).height, 38.0);
    // The margin is under the band and no wider than the band: it keeps a pill that is up and takes no part of the band's width.
    assert!(strip.in_reach(Some((10.0, 44.0 + ZONE_MARGIN - 0.5))) && !strip.in_band(Some((10.0, 44.0 + 0.5))));
    assert!(!strip.in_reach(Some((strip.width, 20.0))) && !strip.in_reach(Some((10.0, 44.0 + ZONE_MARGIN))));
}

#[test]
fn the_capsules_stand_clear_of_each_other_and_the_buttons_have_their_room() {
    let one = shape(1.0, 2, usual());
    let (left, lights) = one.lights.expect("the window's own buttons have a capsule");
    // Mended to the new fact by fix422 (rule 8): the width was a constant 70 (`LIGHTS_END` 80 less `EDGE`), which fitted no size of the system's buttons; it is made for them now. Mended again by the
    // capsule-size pack: two pitches and the capsule's own thickness, so that the first button is as far from the end as from the top, whatever the system draws.
    assert_eq!((left, lights), (EDGE, 2.0 * LightsSize::USUAL.pitch + CAPSULE), "from the edge, two pitches and the capsule's thickness wide, at the usual scale");
    let (at, width) = one.buttons.expect("two buttons have a capsule");
    assert_eq!(at, left + lights + crate::design::rhythm::BETWEEN_PILL, "the second capsule begins a gap after the first");
    // Two buttons, each a disc of the plate, side by side, and the hairline round them (`rhythm::plate_width`).
    assert_eq!(width, crate::design::rhythm::plate_width(2, CAPSULE));
    assert_eq!(one.right, at + width);
    // A button that the person hid (Sessions) leaves one button.
    let (_, narrow) = shape(1.0, 1, usual()).buttons.unwrap();
    assert_eq!(narrow, crate::design::rhythm::plate_width(1, CAPSULE));
    // Where there are no buttons of the window's own (not a Mac's window) the first capsule is the buttons'.
    let bare = shape(1.0, 2, None);
    assert!(bare.lights.is_none());
    assert_eq!(bare.buttons.unwrap().0, EDGE, "the buttons' capsule takes the window's own place");
    // Nothing at all has no capsule.
    let none = shape(1.0, 0, None);
    assert!(none.lights.is_none() && none.buttons.is_none());
    // Deleted by the capsule-size pack (rule 8, a pin of LOOK): `CAPSULE == CONTROL + 2 * INSIDE` said the capsule was 32, as tall as a control and two rooms; it is a disc and its hairline now.
    // What is logic is that a button's disc fits it, and that is in `design::plate_tests`.
}

#[test]
fn the_capsule_of_the_windows_buttons_is_two_pitches_and_its_thickness_wide_and_centres_the_first_button_whatever_the_system_draws() {
    for (diameter, height, pitch) in [(12.0, 12.0, 20.0), (14.0, 16.0, 20.0), (14.0, 14.0, 23.0), (16.0, 16.0, 26.0)] {
        let size = LightsSize { diameter, height, pitch };
        assert_eq!(size.capsule(), 2.0 * pitch + CAPSULE, "{size:?}: two pitches and the thickness, so the width does not depend on the size of one button");
        // The first button stands as far from the end of the capsule as its middle is from the top: its middle is half the capsule's thickness from the end, so that it is concentric with it.
        assert_eq!(size.pad() + diameter / 2.0, CAPSULE / 2.0, "{size:?}: the first button's middle is concentric with the capsule's end");
        // And the last button is as far from the other end: the span of the three and the room at each end are the capsule.
        assert_eq!(size.pad() + (2.0 * pitch + diameter) + size.pad(), size.capsule(), "{size:?}");
    }
    // A button as large as the capsule leaves no room and the room is never negative.
    assert_eq!(LightsSize::square(CAPSULE + 4.0, 30.0).pad(), 0.0);
}
