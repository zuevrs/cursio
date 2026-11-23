//! What the one rule says of the drawer of the tab list (`tabs_hide = "auto"`, `build124` t3): when the pointer brings it, what keeps it,
//! when it goes, and what a hand asks of it. All of it is arithmetic of a pointer, a moment and a clock, so none of it needs a window.

use super::hide::*;
use std::time::{Duration, Instant};

const WIDTH: f32 = 280.0;
const TOP: f32 = 44.0;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// A moment in which nothing special holds: the window is in front, no button is down, nothing of the drawer's is open, nothing covers it.
fn plain() -> Moment {
    Moment { width: WIDTH, top: TOP, reach: Reach::LIST, free: true, pressed: false, held: false, covered: false }
}

/// A drawer that the pointer at the left edge brought, at `t0`.
fn brought(t0: Instant) -> Drawer {
    let mut drawer = Drawer::default();
    drawer.point(Some((2.0, 300.0)));
    assert!(drawer.settle(&plain(), t0), "the edge brings it");
    drawer
}

#[test]
fn nothing_is_up_before_the_pointer_comes() {
    let mut drawer = Drawer::default();
    assert!(!drawer.is_up());
    assert!(!drawer.settle(&plain(), Instant::now()));
    drawer.point(Some((400.0, 300.0)));
    assert!(!drawer.settle(&plain(), Instant::now()), "a pointer in the panes brings nothing");
}

#[test]
fn a_pointer_at_the_left_edge_brings_the_drawer() {
    let t0 = Instant::now();
    let drawer = brought(t0);
    assert!(drawer.is_up());
    assert_eq!(drawer.cause(), Some(Cause::Pointer));
}

#[test]
fn the_edge_is_six_points_wide_and_stands_under_the_top_row() {
    let t0 = Instant::now();
    for (x, y, up) in [
        (0.0, 300.0, true),
        (5.9, 300.0, true),
        (6.0, 300.0, false),
        (EDGE, 300.0, false),
        (2.0, TOP, true),
        (2.0, TOP - 0.5, false),
        (2.0, 0.0, false),
        (2.0, 900.0, true),
    ] {
        let mut drawer = Drawer::default();
        drawer.point(Some((x, y)));
        assert_eq!(drawer.settle(&plain(), t0), up, "pointer at ({x}, {y})");
    }
    assert_eq!(EDGE, 6.0);
}

#[test]
fn an_edge_that_a_program_or_a_window_in_the_back_has_is_not_taken() {
    let mut drawer = Drawer::default();
    drawer.point(Some((2.0, 300.0)));
    let away = Moment { free: false, ..plain() };
    assert!(!drawer.settle(&away, Instant::now()), "the pointer is not the app's here (the window is behind, or a program has the mouse)");
    assert!(drawer.settle(&plain(), Instant::now()), "and it is the moment it is");
}

#[test]
fn a_button_that_is_down_brings_nothing() {
    // A text selection, a pane's divider or the window itself being dragged to the edge is no wish for the list.
    let mut drawer = Drawer::default();
    drawer.point(Some((2.0, 300.0)));
    let dragging = Moment { pressed: true, ..plain() };
    assert!(!drawer.settle(&dragging, Instant::now()));
    assert!(drawer.settle(&plain(), Instant::now()), "the button goes up at the edge: it was asked for");
}

#[test]
fn no_room_means_no_drawer() {
    // A window under 480 points has no list, and with the tabs along the top there is none to bring.
    let mut drawer = Drawer::default();
    drawer.point(Some((2.0, 300.0)));
    let none = Moment { width: 0.0, ..plain() };
    assert!(!drawer.settle(&none, Instant::now()));
    drawer.bring();
    assert!(!drawer.settle(&none, Instant::now()), "not even by a hand");
    assert!(!drawer.is_up());
}

#[test]
fn the_drawer_stays_while_the_pointer_is_in_it() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    for (x, y) in [(2.0, 300.0), (100.0, 300.0), (279.9, 700.0), (100.0, 5.0)] {
        drawer.point(Some((x, y)));
        assert!(drawer.settle(&plain(), t0 + ms(30_000)), "pointer at ({x}, {y}) is in the drawer");
    }
}

#[test]
fn it_goes_four_hundred_ms_after_the_pointer_has_left_it() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    drawer.point(Some((500.0, 300.0)));
    assert!(drawer.settle(&plain(), t0), "the moment it leaves it is still there");
    assert!(drawer.settle(&plain(), t0 + ms(399)));
    assert!(!drawer.settle(&plain(), t0 + ms(400)), "at 400 ms it goes");
    assert!(!drawer.is_up());
    assert_eq!(LEAVE, ms(400));
}

#[test]
fn a_pointer_that_grazes_the_border_and_comes_back_keeps_it_and_starts_again_at_the_next_leave() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    drawer.point(Some((300.0, 300.0)));
    assert!(drawer.settle(&plain(), t0));
    drawer.point(Some((200.0, 300.0)));
    assert!(drawer.settle(&plain(), t0 + ms(300)), "back inside after 300 ms");
    drawer.point(Some((300.0, 300.0)));
    assert!(drawer.settle(&plain(), t0 + ms(600)), "out again: the 400 ms count from this time, not from the first one");
    assert!(drawer.settle(&plain(), t0 + ms(999)));
    assert!(!drawer.settle(&plain(), t0 + ms(1000)));
}

#[test]
fn a_pointer_that_left_the_window_counts_as_gone() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    drawer.point(None);
    // The window asks right after the pointer's event, so the 400 ms count from that first question.
    assert!(drawer.settle(&plain(), t0 + ms(100)));
    assert!(drawer.settle(&plain(), t0 + ms(499)));
    assert!(!drawer.settle(&plain(), t0 + ms(500)));
}

#[test]
fn leaves_in_says_how_long_the_drawer_has_left_for_the_timer() {
    let t0 = Instant::now();
    let mut drawer = Drawer::default();
    assert_eq!(drawer.leaves_in(t0), None, "nothing is up");
    drawer.point(Some((2.0, 300.0)));
    drawer.settle(&plain(), t0);
    assert_eq!(drawer.leaves_in(t0), None, "the pointer is in it");
    drawer.point(Some((500.0, 300.0)));
    drawer.settle(&plain(), t0 + ms(100));
    assert_eq!(drawer.leaves_in(t0 + ms(100)), Some(ms(400)));
    assert_eq!(drawer.leaves_in(t0 + ms(350)), Some(ms(150)));
    assert_eq!(drawer.leaves_in(t0 + ms(900)), Some(Duration::ZERO), "never a negative time");
}

#[test]
fn a_menu_or_a_rename_or_a_drag_or_a_card_that_is_open_holds_it_and_the_count_starts_when_it_ends() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    drawer.point(Some((900.0, 300.0)));
    let held = Moment { held: true, ..plain() };
    assert!(drawer.settle(&held, t0 + ms(1)));
    assert!(drawer.settle(&held, t0 + ms(10_000)), "a menu that stays open keeps it for as long as it is open");
    assert_eq!(drawer.leaves_in(t0 + ms(10_000)), None, "no clock runs while it is held");
    assert!(drawer.settle(&plain(), t0 + ms(10_000)), "the menu is closed: the count begins");
    assert!(drawer.settle(&plain(), t0 + ms(10_399)));
    assert!(!drawer.settle(&plain(), t0 + ms(10_400)));
}

#[test]
fn something_that_covers_the_window_puts_it_away_and_nothing_is_left_to_come_back() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    let covered = Moment { covered: true, ..plain() };
    assert!(!drawer.settle(&covered, t0 + ms(10)), "the palette, the overview or a sheet is over the window");
    assert!(!drawer.is_up());
    // The cover goes while the pointer is still at the edge: it is a new visit, so the drawer may come.
    assert!(drawer.settle(&plain(), t0 + ms(2000)));
}

#[test]
fn no_edge_brings_it_while_something_covers_the_window() {
    let mut drawer = Drawer::default();
    drawer.point(Some((2.0, 300.0)));
    let covered = Moment { covered: true, ..plain() };
    assert!(!drawer.settle(&covered, Instant::now()));
}

#[test]
fn a_hand_keeps_it_until_it_is_put_away() {
    let t0 = Instant::now();
    let mut drawer = Drawer::default();
    drawer.point(Some((900.0, 300.0)));
    drawer.bring();
    assert!(drawer.settle(&plain(), t0));
    assert_eq!(drawer.cause(), Some(Cause::Hand));
    assert!(drawer.settle(&plain(), t0 + ms(60_000)), "a key or a swipe asked: the pointer is not what ends it");
    assert_eq!(drawer.leaves_in(t0 + ms(60_000)), None);
    drawer.put_away(&plain());
    assert!(!drawer.settle(&plain(), t0 + ms(60_001)));
}

#[test]
fn a_hand_that_asks_while_the_pointer_has_it_makes_it_the_hands() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    drawer.bring();
    drawer.point(Some((900.0, 300.0)));
    assert!(drawer.settle(&plain(), t0 + ms(5_000)));
    assert_eq!(drawer.cause(), Some(Cause::Hand));
}

#[test]
fn put_away_at_the_edge_stays_down_until_the_pointer_has_left_the_edge_once() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    drawer.put_away(&plain());
    assert!(!drawer.is_up());
    assert!(!drawer.settle(&plain(), t0 + ms(10)), "Escape with the pointer resting at the edge: it does not spring back");
    drawer.point(Some((3.0, 320.0)));
    assert!(!drawer.settle(&plain(), t0 + ms(20)), "still at the edge");
    drawer.point(Some((40.0, 320.0)));
    assert!(!drawer.settle(&plain(), t0 + ms(30)), "left it: nothing comes");
    drawer.point(Some((2.0, 320.0)));
    assert!(drawer.settle(&plain(), t0 + ms(40)), "and back at it: it is a new wish");
}

#[test]
fn put_away_with_the_pointer_elsewhere_leaves_no_latch() {
    let t0 = Instant::now();
    let mut drawer = Drawer::default();
    drawer.bring();
    drawer.point(Some((700.0, 300.0)));
    drawer.put_away(&plain());
    drawer.point(Some((2.0, 300.0)));
    assert!(drawer.settle(&plain(), t0), "the first visit to the edge after a put-away from elsewhere brings it");
}

#[test]
fn a_pointer_that_leaves_the_window_lifts_the_latch() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    drawer.put_away(&plain());
    drawer.point(None);
    assert!(!drawer.settle(&plain(), t0 + ms(10)));
    drawer.point(Some((1.0, 300.0)));
    assert!(drawer.settle(&plain(), t0 + ms(20)));
}

#[test]
fn a_press_outside_the_drawer_puts_it_away_and_a_press_in_it_does_not() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    drawer.point(Some((100.0, 300.0)));
    drawer.press(&plain());
    assert!(drawer.settle(&plain(), t0 + ms(1)), "a press on a row of the list is the list's own");
    drawer.point(Some((600.0, 300.0)));
    drawer.press(&plain());
    assert!(!drawer.settle(&plain(), t0 + ms(2)), "a press in a pane puts it away at once, with no 400 ms");
}

#[test]
fn a_press_in_a_pane_puts_a_hands_drawer_away_too() {
    let t0 = Instant::now();
    let mut drawer = Drawer::default();
    drawer.bring();
    drawer.point(Some((600.0, 300.0)));
    drawer.press(&plain());
    assert!(!drawer.settle(&plain(), t0));
}

#[test]
fn a_press_while_something_of_the_drawers_is_open_leaves_it_to_that_thing() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    drawer.point(Some((600.0, 300.0)));
    // A menu of a tab is open, or the card of a tab with a link in it: the press that dismisses or follows it is not the pane's.
    drawer.press(&Moment { held: true, ..plain() });
    assert!(drawer.settle(&Moment { held: true, ..plain() }, t0 + ms(1)));
}

#[test]
fn a_toggle_brings_the_drawer_by_hand_and_the_next_one_puts_it_away() {
    let t0 = Instant::now();
    let mut drawer = Drawer::default();
    drawer.point(Some((300.0, 300.0)));
    drawer.toggle(&plain());
    assert_eq!(drawer.cause(), Some(Cause::Hand));
    assert!(drawer.settle(&plain(), t0 + ms(10_000)), "the list button asked: the pointer being in the panes does not end it");
    drawer.toggle(&plain());
    assert!(!drawer.settle(&plain(), t0 + ms(10_001)));
}

#[test]
fn a_toggle_puts_away_a_drawer_the_pointer_brought_and_holds_it_down_while_the_pointer_is_at_the_edge() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    drawer.toggle(&plain());
    assert!(!drawer.settle(&plain(), t0 + ms(10)));
    drawer.point(Some((300.0, 300.0)));
    drawer.toggle(&plain());
    assert_eq!(drawer.cause(), Some(Cause::Hand), "from elsewhere a toggle brings it by hand again");
}

#[test]
fn a_press_when_nothing_is_up_does_nothing() {
    let t0 = Instant::now();
    let mut drawer = Drawer::default();
    drawer.point(Some((2.0, 300.0)));
    drawer.press(&Moment { pressed: true, ..plain() });
    assert!(!drawer.is_up());
    // The latch is for a drawer that was put away: a press on nothing leaves the edge as free as it was.
    assert!(drawer.settle(&plain(), t0));
}

#[test]
fn a_press_at_the_edge_with_the_drawer_up_is_inside_it() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    drawer.press(&plain());
    assert!(drawer.settle(&plain(), t0 + ms(1)));
}

#[test]
fn a_hostile_width_cannot_break_the_rule() {
    let t0 = Instant::now();
    for width in [f32::NAN, f32::INFINITY, -5.0, 0.0] {
        let mut drawer = Drawer::default();
        drawer.point(Some((2.0, 300.0)));
        let moment = Moment { width, ..plain() };
        let up = drawer.settle(&moment, t0);
        assert!(!up || width > 0.0, "width {width}");
    }
    let mut drawer = Drawer::default();
    drawer.point(Some((f32::NAN, f32::NAN)));
    assert!(!drawer.settle(&plain(), t0), "a pointer with no place is nowhere");
}

// ---- the peek (b3171): `Reveal the tabs` of `tabs_hide = "hidden"` ----------------------------------------------------------------------------------

/// A drawer that a peek brought at `t0`, with the pointer nowhere.
fn peeked(t0: Instant) -> Drawer {
    let mut drawer = Drawer::default();
    drawer.peek(t0);
    assert!(drawer.settle(&plain(), t0), "the peek brings it");
    drawer
}

#[test]
fn a_peek_is_up_for_its_time_and_goes_by_itself() {
    let t0 = Instant::now();
    let mut drawer = peeked(t0);
    assert_eq!(drawer.cause(), Some(Cause::Peek));
    assert!(PEEK >= ms(2000) && PEEK <= ms(5000), "a few seconds: long enough to read the tabs and reach one, short enough not to lie over the panes");
    assert!(drawer.settle(&plain(), t0 + PEEK - ms(1)), "up until its time is over");
    assert!(!drawer.settle(&plain(), t0 + PEEK), "and gone when it is");
    assert!(!drawer.is_up());
    assert_eq!(drawer.cause(), None);
    assert!(!drawer.settle(&plain(), t0 + PEEK * 3), "it does not come back by itself");
}

#[test]
fn the_clock_of_a_peek_is_what_is_left_of_its_time() {
    let t0 = Instant::now();
    let mut drawer = peeked(t0);
    assert_eq!(drawer.leaves_in(t0), Some(PEEK));
    assert_eq!(drawer.leaves_in(t0 + ms(1000)), Some(PEEK - ms(1000)));
    assert_eq!(drawer.leaves_in(t0 + PEEK * 2), Some(Duration::ZERO), "a time that is over is no time left");
    assert!(!drawer.settle(&plain(), t0 + PEEK));
    assert_eq!(drawer.leaves_in(t0 + PEEK), None, "no clock runs for a drawer that is down");
}

#[test]
fn a_pointer_that_comes_into_a_peek_makes_it_the_pointers_and_it_goes_400_ms_after_the_pointer_has_left() {
    let t0 = Instant::now();
    let mut drawer = peeked(t0);
    drawer.point(Some((100.0, 300.0)));
    assert!(drawer.settle(&plain(), t0 + ms(1)));
    assert_eq!(drawer.cause(), Some(Cause::Pointer), "what the pointer is in is the pointer's");
    assert!(drawer.settle(&plain(), t0 + PEEK * 10), "the pointer is in it: the time of the peek is not counted any more");
    assert_eq!(drawer.leaves_in(t0 + PEEK * 10), None, "and no clock runs while it is in");
    let later = t0 + PEEK * 10;
    drawer.point(Some((600.0, 300.0)));
    assert!(drawer.settle(&plain(), later), "the moment it leaves it is still there");
    assert!(drawer.settle(&plain(), later + LEAVE - ms(1)));
    assert!(!drawer.settle(&plain(), later + LEAVE), "and it goes 400 ms after, as the drawer of `auto` does");
}

#[test]
fn a_pointer_in_the_margin_or_outside_a_peek_leaves_it_to_its_time() {
    let t0 = Instant::now();
    let mut drawer = peeked(t0);
    // The strip's reach has a margin past the row; a peek only turns into the pointer's drawer for a pointer that is IN it.
    let strip = Moment { reach: Reach { edge: 0.0, margin: 12.0, leave: Duration::ZERO }, ..plain() };
    drawer.point(Some((WIDTH + 6.0, 300.0)));
    assert!(drawer.settle(&strip, t0 + ms(1)));
    assert_eq!(drawer.cause(), Some(Cause::Peek), "the margin keeps what the pointer brought and is not the drawer");
    drawer.point(None);
    assert!(drawer.settle(&strip, t0 + PEEK - ms(1)), "a pointer that is not in the window does not end it");
    assert!(!drawer.settle(&strip, t0 + PEEK));
}

#[test]
fn something_that_holds_the_drawer_makes_a_peek_the_pointers_and_it_goes_when_the_hold_is_let_go() {
    let t0 = Instant::now();
    let mut drawer = peeked(t0);
    let held = Moment { held: true, ..plain() };
    drawer.point(Some((600.0, 300.0)));
    assert!(drawer.settle(&held, t0 + PEEK * 2), "a menu of a tab is open: the time of the peek does not take the drawer from under it");
    assert_eq!(drawer.cause(), Some(Cause::Pointer));
    let later = t0 + PEEK * 3;
    assert!(drawer.settle(&held, later));
    assert!(drawer.settle(&plain(), later), "the menu is closed and the pointer is away: the 400 ms begin");
    assert!(!drawer.settle(&plain(), later + LEAVE));
}

#[test]
fn escape_and_a_press_in_a_pane_put_a_peek_away_at_once_and_a_press_in_it_does_not() {
    let t0 = Instant::now();
    let mut drawer = peeked(t0);
    drawer.put_away(&plain());
    assert!(!drawer.settle(&plain(), t0 + ms(1)), "Escape");
    assert_eq!(drawer.leaves_in(t0 + ms(1)), None, "and no time of the peek is left to run");
    let mut drawer = peeked(t0);
    drawer.point(Some((600.0, 300.0)));
    drawer.press(&plain());
    assert!(!drawer.settle(&plain(), t0 + ms(1)), "a press in a pane");
    // A press on the drawer itself is its own, and it was the pointer that was in it already.
    let mut drawer = peeked(t0);
    drawer.point(Some((100.0, 300.0)));
    drawer.press(&plain());
    assert!(drawer.settle(&plain(), t0 + ms(1)));
}

#[test]
fn a_hand_is_not_taken_by_the_time_of_a_peek_and_a_peek_does_not_take_a_hands_drawer() {
    let t0 = Instant::now();
    // A peek that a hand then asks for stays: the hand's drawer has no time.
    let mut drawer = peeked(t0);
    drawer.bring();
    assert_eq!(drawer.cause(), Some(Cause::Hand));
    assert!(drawer.settle(&plain(), t0 + PEEK * 5));
    assert_eq!(drawer.leaves_in(t0 + PEEK * 5), None);
    // A peek asked for while a hand's drawer is up is a look at what is on show already.
    let mut drawer = Drawer::default();
    drawer.bring();
    drawer.peek(t0);
    assert_eq!(drawer.cause(), Some(Cause::Hand));
    assert!(drawer.settle(&plain(), t0 + PEEK * 5));
    // And the one the pointer brought is left as it is.
    let mut drawer = brought(t0);
    drawer.peek(t0);
    assert_eq!(drawer.cause(), Some(Cause::Pointer));
}

#[test]
fn a_peek_asked_for_again_while_it_is_up_begins_again() {
    let t0 = Instant::now();
    let mut drawer = peeked(t0);
    drawer.peek(t0 + ms(2000));
    assert!(drawer.settle(&plain(), t0 + ms(2000) + PEEK - ms(1)));
    assert!(!drawer.settle(&plain(), t0 + ms(2000) + PEEK));
}

#[test]
fn a_peek_has_nothing_to_show_in_a_window_with_no_room_or_one_that_something_covers() {
    let t0 = Instant::now();
    for moment in [Moment { width: 0.0, ..plain() }, Moment { covered: true, ..plain() }] {
        let mut drawer = Drawer::default();
        drawer.peek(t0);
        assert!(!drawer.settle(&moment, t0), "{moment:?}");
        assert!(!drawer.settle(&plain(), t0 + ms(1)), "a peek that was let go of is not waiting to come back");
    }
}

#[test]
fn an_edge_of_no_depth_brings_nothing_and_leaves_the_rest_of_the_rule_as_it_is() {
    let t0 = Instant::now();
    // `tabs_hide = "hidden"`: the edge that brings the drawer has no depth, so a pointer at it (or anywhere) brings nothing.
    let hidden = Moment { reach: Reach { edge: 0.0, ..Reach::LIST }, ..plain() };
    for (x, y) in [(0.0, 300.0), (2.0, 300.0), (5.9, 900.0)] {
        let mut drawer = Drawer::default();
        drawer.point(Some((x, y)));
        assert!(!drawer.settle(&hidden, t0), "the pointer at ({x}, {y}) brings nothing");
    }
    // A put-away at such a place does not latch the edge: there is none to latch.
    let mut drawer = Drawer::default();
    drawer.point(Some((2.0, 300.0)));
    drawer.bring();
    drawer.put_away(&hidden);
    drawer.point(Some((300.0, 300.0)));
    drawer.point(Some((2.0, 300.0)));
    assert!(!drawer.settle(&hidden, t0 + ms(1)));
    // What a hand brought is read as it is with `auto`: a press outside it puts it away.
    let mut drawer = Drawer::default();
    drawer.bring();
    drawer.point(Some((600.0, 300.0)));
    drawer.press(&hidden);
    assert!(!drawer.settle(&hidden, t0 + ms(2)));
}
