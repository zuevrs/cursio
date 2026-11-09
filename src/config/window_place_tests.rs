//! Where a window that was saved comes back on Windows (`WindowState::placed`): on its own screen when that screen is still there, whole inside the part
//! of it that the task bar leaves; on the main screen, whole and in the middle, when its screen was unplugged; cut to the screen when it was bigger than
//! the screen; and a window that was maximized stays maximized, with the place it returns to when it is made normal kept as it was. The file says
//! `maximized` only when it is true, so what a Mac writes is what it wrote before and a file from before reads as a window that is not maximized.

use super::*;

const SMALLEST: (f32, f32) = (560.0, 360.0);

/// The work area of the main monitor: 1920 by 1080 with a task bar of 40 along the bottom.
const MAIN: Screen = (0.0, 0.0, 1920.0, 1040.0);
/// A second, smaller monitor to the right of it.
const RIGHT: Screen = (1920.0, 0.0, 1280.0, 984.0);
/// A monitor to the left of the main one and higher than its top: the origin is negative both ways.
const LEFT: Screen = (-2560.0, -400.0, 2560.0, 1400.0);

fn at(x: f32, y: f32, width: f32, height: f32) -> WindowState {
    WindowState { x, y, width, height, maximized: false }
}

fn rect(state: WindowState) -> (f32, f32, f32, f32) {
    (state.x, state.y, state.width, state.height)
}

/// The window lies inside the screen, all of it.
fn assert_whole(state: WindowState, (sx, sy, sw, sh): Screen) {
    assert!(
        state.x >= sx && state.y >= sy && state.x + state.width <= sx + sw && state.y + state.height <= sy + sh,
        "{state:?} is not whole inside {:?}",
        (sx, sy, sw, sh)
    );
}

#[test]
fn a_window_on_a_screen_that_is_still_there_comes_back_where_it_was() {
    let on_second = at(2100.0, 120.0, 1000.0, 700.0);
    assert_eq!(on_second.placed(&[MAIN, RIGHT], 0, SMALLEST), Some((on_second, 1)));
    let on_main = at(100.0, 80.0, 1180.0, 760.0);
    assert_eq!(on_main.placed(&[MAIN, RIGHT], 0, SMALLEST), Some((on_main, 0)));
    // The order of the list says nothing: the window's screen is found by where the window is.
    assert_eq!(on_second.placed(&[RIGHT, MAIN], 1, SMALLEST), Some((on_second, 0)));
}

#[test]
fn a_window_whose_screen_was_unplugged_comes_back_whole_in_the_middle_of_the_main_screen() {
    let saved = at(2100.0, 120.0, 1000.0, 700.0);
    let (back, screen) = saved.placed(&[MAIN], 0, SMALLEST).unwrap();
    assert_eq!((rect(back), screen), ((460.0, 170.0, 1000.0, 700.0), 0));
    assert_whole(back, MAIN);
    // The main screen is the one that is named, not the first of the list.
    let (back, screen) = at(9000.0, 100.0, 800.0, 600.0).placed(&[RIGHT, MAIN], 1, SMALLEST).unwrap();
    assert_eq!((rect(back), screen), ((560.0, 220.0, 800.0, 600.0), 1));
    assert_whole(back, MAIN);
}

#[test]
fn a_screen_with_a_negative_origin_keeps_its_window_and_gives_it_to_the_main_screen_when_it_goes() {
    let saved = at(-2400.0, -300.0, 1200.0, 800.0);
    assert_eq!(saved.placed(&[MAIN, LEFT], 0, SMALLEST), Some((saved, 1)));
    let (back, screen) = saved.placed(&[MAIN], 0, SMALLEST).unwrap();
    assert_eq!((rect(back), screen), ((360.0, 120.0, 1200.0, 800.0), 0));
    assert_whole(back, MAIN);
    // Of two screens that are left of the origin, the window goes to the one that shows more of it.
    let far = (-5120.0, 0.0, 2560.0, 1400.0);
    let straddling = at(-2700.0, 100.0, 1000.0, 700.0);
    let (back, screen) = straddling.placed(&[MAIN, far, LEFT], 0, SMALLEST).unwrap();
    assert_eq!((screen, back.x), (2, -2560.0), "{back:?}: 860 of its 1000 points are over the monitor at the right, 140 over the far one");
    assert_whole(back, LEFT);
}

#[test]
fn a_window_that_hangs_off_the_edge_of_a_screen_that_is_there_is_pulled_in_whole() {
    let (back, screen) = at(1700.0, 900.0, 800.0, 600.0).placed(&[MAIN], 0, SMALLEST).unwrap();
    assert_eq!((rect(back), screen), ((1120.0, 440.0, 800.0, 600.0), 0));
    // On the monitor with the negative origin, past its left and its top.
    let (back, screen) = at(-2700.0, -500.0, 900.0, 700.0).placed(&[MAIN, LEFT], 0, SMALLEST).unwrap();
    assert_eq!((rect(back), screen), ((-2560.0, -400.0, 900.0, 700.0), 1));
    assert_whole(back, LEFT);
    // The bar above the top of the screen is not out of reach.
    let (back, _) = at(300.0, -200.0, 900.0, 700.0).placed(&[MAIN], 0, SMALLEST).unwrap();
    assert_eq!((back.x, back.y), (300.0, 0.0));
}

#[test]
fn a_window_that_was_bigger_than_its_screen_is_cut_to_the_screen() {
    let (back, screen) = at(-300.0, -200.0, 5000.0, 3000.0).placed(&[MAIN], 0, SMALLEST).unwrap();
    assert_eq!((rect(back), screen), ((0.0, 0.0, 1920.0, 1040.0), 0));
    let (back, screen) = at(2000.0, 10.0, 4000.0, 3000.0).placed(&[MAIN, RIGHT], 0, SMALLEST).unwrap();
    assert_eq!((rect(back), screen), ((1920.0, 0.0, 1280.0, 984.0), 1), "cut to the smaller monitor that it is on");
    // Its screen gone as well: cut to the main one, which is the middle of it.
    let (back, screen) = at(2100.0, 0.0, 5000.0, 3000.0).placed(&[MAIN], 0, SMALLEST).unwrap();
    assert_eq!((rect(back), screen), ((0.0, 0.0, 1920.0, 1040.0), 0));
}

#[test]
fn a_screen_that_is_smaller_than_the_least_the_window_works_at_does_not_make_it_smaller() {
    let tiny = (0.0, 0.0, 500.0, 300.0);
    let (back, screen) = at(10.0, 10.0, 900.0, 600.0).placed(&[tiny], 0, SMALLEST).unwrap();
    assert_eq!((rect(back), screen), ((0.0, 0.0, 560.0, 360.0), 0));
    let (back, _) = at(5000.0, 10.0, 20.0, 20.0).placed(&[tiny], 0, SMALLEST).unwrap();
    assert_eq!(rect(back), (0.0, 0.0, 560.0, 360.0));
}

#[test]
fn a_window_that_was_maximized_is_maximized_again_and_the_place_under_it_is_fitted_like_any_other() {
    let saved = WindowState { maximized: true, ..at(2100.0, 120.0, 1000.0, 700.0) };
    assert_eq!(saved.placed(&[MAIN, RIGHT], 0, SMALLEST), Some((saved, 1)));
    let (back, screen) = saved.placed(&[MAIN], 0, SMALLEST).unwrap();
    assert!(back.maximized, "the screen that went does not make it a window that is not maximized");
    assert_eq!((rect(back), screen), ((460.0, 170.0, 1000.0, 700.0), 0), "it comes back to the middle of the main screen when it is made normal");
    let plain = at(2100.0, 120.0, 1000.0, 700.0);
    assert!(!plain.placed(&[MAIN], 0, SMALLEST).unwrap().0.maximized);
}

#[test]
fn what_is_not_a_place_or_not_a_screen_gives_no_place() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(at(bad, 0.0, 900.0, 600.0).placed(&[MAIN], 0, SMALLEST), None);
        assert_eq!(at(0.0, bad, 900.0, 600.0).placed(&[MAIN], 0, SMALLEST), None);
        assert_eq!(at(0.0, 0.0, bad, 600.0).placed(&[MAIN], 0, SMALLEST), None);
        assert_eq!(at(0.0, 0.0, 900.0, bad).placed(&[MAIN], 0, SMALLEST), None);
        assert_eq!(at(0.0, 0.0, 900.0, 600.0).placed(&[(0.0, 0.0, bad, 1040.0)], 0, SMALLEST), None, "a main screen that is not a number");
    }
    let saved = at(100.0, 100.0, 900.0, 600.0);
    assert_eq!(saved.placed(&[], 0, SMALLEST), None, "no screen at all");
    assert_eq!(saved.placed(&[MAIN], 1, SMALLEST), None, "a main screen that is not in the list");
}

#[test]
fn the_file_says_maximized_only_when_it_is_and_a_file_from_before_says_the_window_is_not() {
    let plain = at(10.0, 20.0, 900.0, 700.0);
    let four_words = r#"{"x":10.0,"y":20.0,"width":900.0,"height":700.0}"#;
    assert_eq!(serde_json::to_string(&plain).unwrap(), four_words, "what a window that is not maximized writes is what it wrote before");
    let maximized = WindowState { maximized: true, ..plain };
    let written = serde_json::to_string(&maximized).unwrap();
    assert_eq!(written, r#"{"x":10.0,"y":20.0,"width":900.0,"height":700.0,"maximized":true}"#);
    assert_eq!(serde_json::from_str::<WindowState>(&written).unwrap(), maximized);
    assert_eq!(serde_json::from_str::<WindowState>(four_words).unwrap(), plain, "a file from before has no word of it");
}

#[test]
fn a_layout_file_keeps_that_the_window_was_maximized() {
    let dir = crate::atomic_file::kit::folder("window-place-state");
    let path = dir.join("state.json");
    let window = WindowState { maximized: true, ..at(40.0, 60.0, 1500.0, 900.0) };
    State { window: Some(window), ..State::default() }.save_to(&path).unwrap();
    assert_eq!(State::load_from(&path).window, Some(window));
    let _ = std::fs::remove_dir_all(dir);
}
