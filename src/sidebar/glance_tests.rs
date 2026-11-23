//! A glance at what hides (`glance.rs`): the clock of it, and what the two rules that it holds do with it (`hide::Drawer::glance`, `reveal::Pill::glance`). No window: a moment and a clock.

use super::glance::*;
use super::hide::{self, Cause, Drawer};
use super::reveal::{Pill, Zone};
use std::time::{Duration, Instant};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// What the list's drawer is asked with: `held` says whether a glance (or a menu) holds it.
fn drawer_at(held: bool) -> hide::Moment {
    hide::Moment { width: 280.0, top: 44.0, reach: hide::Reach::LIST, free: true, pressed: false, held, covered: false }
}

/// What the pill is asked with: a band as wide as a window of 900 points and 44 high, with its margin.
fn pill_at(held: bool, covered: bool) -> super::reveal::Moment {
    super::reveal::Moment { zone: Zone::across(900.0, 44.0), free: true, pressed: false, held, covered }
}

#[test]
fn a_glance_holds_for_its_span_and_not_a_moment_longer() {
    let t0 = Instant::now();
    let mut glance = Glance::default();
    assert!(!glance.holds(t0), "none was asked for");
    assert_eq!(glance.ends_in(t0), None);
    glance.begin(t0);
    assert!(glance.holds(t0));
    assert!(glance.holds(t0 + SPAN - ms(1)));
    assert!(!glance.holds(t0 + SPAN), "at the end of its span it holds nothing");
    assert_eq!(glance.ends_in(t0 + ms(500)), Some(SPAN - ms(500)));
    assert_eq!(glance.ends_in(t0 + SPAN + ms(10)), Some(Duration::ZERO), "one whose time has come waits to be forgotten");
    assert!(glance.settle(t0 + SPAN), "it was over and is forgotten");
    assert_eq!(glance.ends_in(t0 + SPAN), None);
    assert!(!glance.settle(t0 + SPAN), "and only once");
}

#[test]
fn a_second_press_starts_the_span_again_and_a_glance_ended_by_hand_holds_nothing() {
    let t0 = Instant::now();
    let mut glance = Glance::default();
    glance.begin(t0);
    glance.begin(t0 + ms(2000));
    assert!(glance.holds(t0 + SPAN + ms(500)), "the second press gave another span from its own moment");
    assert!(!glance.holds(t0 + ms(2000) + SPAN));
    glance.end();
    assert!(!glance.holds(t0 + ms(2100)), "a glance that was ended holds nothing at once");
    assert_eq!(glance.ends_in(t0 + ms(2100)), None);
}

#[test]
fn a_drawer_that_a_glance_brought_stays_while_it_holds_it_and_goes_the_way_a_pointers_goes_after() {
    let t0 = Instant::now();
    let mut drawer = Drawer::default();
    // The pointer is in the panes, far from the drawer: only the glance has it up.
    drawer.point(Some((600.0, 300.0)));
    assert!(!drawer.is_up());
    drawer.glance();
    assert!(drawer.is_up(), "the key brings it");
    assert_eq!(drawer.cause(), Some(Cause::Pointer), "it is a drawer that goes by itself, as the pointer's does, and not a hand's that stays");
    assert!(drawer.settle(&drawer_at(true), t0));
    assert!(drawer.settle(&drawer_at(true), t0 + SPAN - ms(1)), "held, a pointer that is far away does not take it");
    assert!(drawer.settle(&drawer_at(false), t0 + SPAN), "the span is over: it waits as a drawer that the pointer has just left waits");
    assert_eq!(drawer.leaves_in(t0 + SPAN), Some(hide::LEAVE));
    assert!(!drawer.settle(&drawer_at(false), t0 + SPAN + hide::LEAVE), "and goes after that");
}

#[test]
fn a_pointer_that_is_in_the_drawer_when_the_glance_ends_keeps_it() {
    let t0 = Instant::now();
    let mut drawer = Drawer::default();
    drawer.point(Some((100.0, 300.0)));
    drawer.glance();
    assert!(drawer.settle(&drawer_at(true), t0));
    assert!(drawer.settle(&drawer_at(false), t0 + SPAN + hide::LEAVE * 4), "the pointer is on it: nothing ends it");
}

#[test]
fn a_glance_leaves_a_drawer_alone_that_is_up_already_and_brings_one_that_was_put_away_under_the_pointer() {
    let mut by_hand = Drawer::default();
    by_hand.bring();
    by_hand.glance();
    assert_eq!(by_hand.cause(), Some(Cause::Hand), "a drawer that a hand brought stays one that stays: a glance does not make it one that goes");
    // A drawer put away while the pointer is at the edge stays down until the pointer leaves the edge; a key is a hand and does not wait for that.
    let t0 = Instant::now();
    let mut away = Drawer::default();
    away.point(Some((2.0, 300.0)));
    assert!(away.settle(&drawer_at(false), t0));
    away.put_away(&drawer_at(false));
    assert!(!away.settle(&drawer_at(false), t0 + ms(10)), "latched under the pointer");
    away.glance();
    assert!(away.is_up(), "the key asks, and the latch is for the pointer's own springing back");
}

#[test]
fn a_pill_that_a_glance_brought_stays_while_it_holds_it_and_goes_the_moment_it_ends() {
    let mut pill = Pill::default();
    // The pointer is in the panes, past the margin under the band.
    pill.point(Some((450.0, 400.0)));
    assert!(!pill.is_up());
    pill.glance();
    assert!(pill.is_up(), "the key brings it");
    assert!(pill.settle(&pill_at(true, false)), "held, it stays");
    assert!(!pill.settle(&pill_at(false, false)), "nothing waits: the rule's own way out is at once");
}

#[test]
fn a_pointer_in_the_band_keeps_a_pill_after_the_glance_and_a_cover_takes_it() {
    let mut pill = Pill::default();
    pill.point(Some((40.0, 20.0)));
    pill.glance();
    assert!(pill.settle(&pill_at(false, false)), "the pointer holds it as it holds any pill");
    let mut covered = Pill::default();
    covered.glance();
    assert!(!covered.settle(&pill_at(true, true)), "a sheet over the window leaves no pill, glance or not");
}
