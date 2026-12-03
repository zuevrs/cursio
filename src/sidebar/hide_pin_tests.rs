//! The pin of the drawer (his A1212c, «при ховер ... вертикальный тоже, но кнопка при этом там ничего не регулирует»): the one hold that the pointer, Escape and a press in a pane cannot end. Arithmetic of a
//! pointer, a moment and a clock, as `hide_tests.rs` is, so none of it needs a window; what the pin looks like and where it stands is the window's (`workspace/tab_list_hide_tests.rs`).

use super::hide::*;
use crate::testkit::small::ms;
use std::time::Instant;

const WIDTH: f32 = 280.0;
const TOP: f32 = 44.0;

/// A moment in which nothing special holds: the window is in front, no button is down, nothing of the drawer's is open, nothing covers it.
fn plain() -> Moment {
    Moment { width: WIDTH, top: TOP, reach: Reach::LIST, free: true, pressed: false, held: false, covered: false }
}

/// A drawer that the pointer at the left edge brought at `t0`, with the pointer then moved into it, where the pin is.
fn brought(t0: Instant) -> Drawer {
    let mut drawer = Drawer::default();
    drawer.point(Some((2.0, 300.0)));
    assert!(drawer.settle(&plain(), t0), "the edge brings it");
    drawer.point(Some((100.0, 300.0)));
    drawer
}

/// A drawer that the pointer brought and a press on the pin holds.
fn pinned(t0: Instant) -> Drawer {
    let mut drawer = brought(t0);
    drawer.pin();
    assert!(drawer.settle(&plain(), t0 + ms(1)));
    drawer
}

#[test]
fn a_press_on_the_pin_holds_the_drawer_whoever_brought_it() {
    let t0 = Instant::now();
    let mut drawer = pinned(t0);
    assert!(drawer.is_pinned() && drawer.is_up());
    assert_eq!(drawer.cause(), Some(Cause::Pin));
    // A hand's drawer and a peek are held the same way.
    let mut by_hand = Drawer::default();
    by_hand.bring();
    by_hand.pin();
    assert_eq!(by_hand.cause(), Some(Cause::Pin));
    let mut peek = Drawer::default();
    peek.peek(t0);
    peek.pin();
    assert_eq!(peek.leaves_in(t0), None, "a peek that is pinned has no clock: it does not go by itself");
    assert!(peek.settle(&plain(), t0 + ms(60_000)));
    drawer.point(None);
    assert!(drawer.settle(&plain(), t0 + ms(60_000)), "nothing the clock does reaches it");
}

#[test]
fn the_pointer_going_away_does_not_end_a_pinned_drawer_and_no_clock_runs_for_it() {
    let t0 = Instant::now();
    let mut drawer = pinned(t0);
    drawer.point(Some((900.0, 300.0)));
    assert!(drawer.settle(&plain(), t0 + ms(10_000)), "the pointer is in the panes, far past the 400 ms");
    assert_eq!(drawer.leaves_in(t0 + ms(10_000)), None, "no clock");
    drawer.point(None);
    assert!(drawer.settle(&plain(), t0 + ms(20_000)), "and out of the window altogether");
}

#[test]
fn escape_and_a_press_in_a_pane_leave_a_pinned_drawer_where_it_is() {
    let t0 = Instant::now();
    let mut drawer = pinned(t0);
    drawer.put_away(&plain());
    assert!(drawer.is_up(), "Escape is put_away: it does not reach the pin");
    drawer.point(Some((900.0, 300.0)));
    drawer.press(&plain());
    assert!(drawer.settle(&plain(), t0 + ms(5)), "a press in a pane is not the drawer's while it is held");
    assert!(drawer.is_pinned());
}

#[test]
fn the_pin_again_lets_go_and_the_drawer_is_the_pointers_from_then_on() {
    let t0 = Instant::now();
    let mut drawer = pinned(t0);
    drawer.unpin();
    assert!(!drawer.is_pinned());
    assert_eq!(drawer.cause(), Some(Cause::Pointer));
    assert!(drawer.settle(&plain(), t0 + ms(1_000)), "the pointer is in it: it stays while the pointer is");
    drawer.point(Some((900.0, 300.0)));
    assert!(drawer.settle(&plain(), t0 + ms(1_001)), "the pointer left: the 400 ms begin");
    assert!(!drawer.settle(&plain(), t0 + ms(1_001) + LEAVE + ms(1)), "and it goes after them, as the pointer's drawer does");
}

#[test]
fn the_key_lets_go_of_the_pin_and_puts_the_drawer_away_in_one_press() {
    let t0 = Instant::now();
    let mut drawer = pinned(t0);
    drawer.toggle(&plain());
    assert!(!drawer.is_pinned());
    assert!(!drawer.settle(&plain(), t0 + ms(5)), "the key that puts the drawer away is the one hand that can end a pin");
    drawer.toggle(&plain());
    assert_eq!(drawer.cause(), Some(Cause::Hand), "and the next press brings it by hand, with no pin");
}

#[test]
fn a_hand_a_peek_and_a_glance_leave_a_pin_as_it_is() {
    let t0 = Instant::now();
    let mut drawer = pinned(t0);
    drawer.bring();
    drawer.peek(t0 + ms(10));
    drawer.glance();
    assert!(drawer.settle(&plain(), t0 + ms(20)));
    assert_eq!(drawer.cause(), Some(Cause::Pin), "none of them takes the hold for its own");
}

#[test]
fn a_cover_hides_a_pinned_drawer_for_as_long_as_it_is_there_and_the_pin_is_where_it_was_left() {
    let t0 = Instant::now();
    let mut drawer = pinned(t0);
    let covered = Moment { covered: true, ..plain() };
    assert!(!drawer.settle(&covered, t0 + ms(10)), "the palette is over the window: no drawer");
    assert!(drawer.is_pinned(), "but the pin is not forgotten");
    assert!(drawer.settle(&plain(), t0 + ms(20)), "the palette is gone: the drawer is there again");
    assert_eq!(drawer.cause(), Some(Cause::Pin));
}

#[test]
fn a_window_with_no_room_forgets_the_pin() {
    let t0 = Instant::now();
    let mut drawer = pinned(t0);
    let none = Moment { width: 0.0, ..plain() };
    assert!(!drawer.settle(&none, t0 + ms(10)));
    assert!(!drawer.is_pinned(), "there is no drawer to hold, and none is waiting to come back");
    assert!(!drawer.settle(&plain(), t0 + ms(20)), "and a window that grows again starts from the rule's own beginning");
}

#[test]
fn a_hostile_width_cannot_keep_a_pin() {
    let t0 = Instant::now();
    for width in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -5.0] {
        let mut drawer = pinned(t0);
        let hostile = Moment { width, ..plain() };
        assert!(!drawer.settle(&hostile, t0 + ms(10)), "width {width}: no room is no drawer");
        assert!(!drawer.is_pinned(), "width {width}: and no pin");
    }
}

#[test]
fn an_unpinned_drawer_that_nobody_holds_goes_with_the_pointer_and_a_pin_that_was_never_pressed_changes_nothing() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    assert!(!drawer.is_pinned());
    drawer.unpin();
    assert_eq!(drawer.cause(), Some(Cause::Pointer), "`unpin` on a drawer that is not pinned leaves it as it is");
}

#[test]
fn a_drawer_that_a_hand_took_away_under_the_pointer_stays_down_until_the_pointer_has_left_the_edge_once() {
    let t0 = Instant::now();
    // The bar's button stands inside the band that brings the bar, so a hand that puts the bar away has the pointer in the band: the first sound of the pointer latches the drawer.
    let mut drawer = Drawer::default();
    drawer.point(Some((2.0, 300.0)));
    drawer.latch();
    assert!(!drawer.settle(&plain(), t0), "the pointer is at the edge and the hand has just sent the drawer away: it does not spring back");
    assert!(!drawer.settle(&plain(), t0 + ms(5_000)), "however long the pointer stays");
    drawer.point(Some((900.0, 300.0)));
    assert!(!drawer.settle(&plain(), t0 + ms(5_010)), "the pointer leaves");
    drawer.point(Some((2.0, 300.0)));
    assert!(drawer.settle(&plain(), t0 + ms(5_020)), "and the edge brings the drawer again");
    // A drawer that is up has no use for it: `put_away` is the latch of an up drawer.
    drawer.latch();
    assert!(drawer.is_up(), "`latch` leaves an up drawer as it is");
}
