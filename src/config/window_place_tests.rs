//! Where a window that was saved comes back (`WindowState::placed`): on its own screen when that screen is still there, whole inside the part
//! of it that the menu bar, the Dock or the task bar leaves; on the main screen, whole and in the middle, when its screen was unplugged; cut to the screen when it was bigger than
//! the screen; and a window that was maximized stays maximized, with the place it returns to when it is made normal kept as it was. The file says
//! `maximized` only when it is true, so what a Mac writes is what it wrote before and a file from before reads as a window that is not maximized. The screens of Windows come before the last tests: the system
//! counts the place of a window from the corner of the work area of its display (`placement_screens`), so a task bar at the top or at the left moves the zero of every place. The screens of a Mac are the last
//! of the tests: each is counted from its own corner, so they lie over each other.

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

// Monitors of different scales. Each is laid out in the points of its own scale (its pixels divided by it), so monitors side by side lie over each other when the one at the right has the larger scale.
/// The main monitor, 100 percent, 1920 by 1080 pixels with a task bar of 40 along the foot.
const MAIN_100: Screen = (0.0, 0.0, 1920.0, 1040.0);
/// A 150 percent monitor at its right: 2880 pixels from the pixel 1920 on are 1920 points from the point 1280 on, so it lies over the main one from the point 1280 to the point 1920.
const RIGHT_150: Screen = (1280.0, 0.0, 1920.0, 1040.0);
/// A 200 percent monitor beyond that one: 3840 pixels from the pixel 4800 on, so from the point 2400 on, over the one before it in turn.
const FAR_200: Screen = (2400.0, 0.0, 1920.0, 1040.0);
/// A 125 percent monitor at the left of the main one, which ends where the main one begins and lies over nothing.
const LEFT_125: Screen = (-2048.0, 0.0, 2048.0, 1100.0);

/// Every order of the numbers in `of`.
fn orders(of: &[usize]) -> Vec<Vec<usize>> {
    if of.len() <= 1 {
        return vec![of.to_vec()];
    }
    let mut all = Vec::new();
    for (index, first) in of.iter().enumerate() {
        let mut rest = of.to_vec();
        rest.remove(index);
        for tail in orders(&rest) {
            let mut order = vec![*first];
            order.extend(tail);
            all.push(order);
        }
    }
    all
}

#[test]
fn a_window_that_screens_over_each_other_show_alike_goes_to_the_main_one_in_either_order() {
    // 600 by 700 points, inside the 640 that the main monitor and the one at its right have in common: each of them shows all of it.
    let between = at(1300.0, 100.0, 600.0, 700.0);
    let (first, on) = between.placed(&[MAIN_100, RIGHT_150], 0, SMALLEST).unwrap();
    assert_eq!((rect(first), on), (rect(between), 0), "the main one, which is the first of this list");
    let (second, then) = between.placed(&[RIGHT_150, MAIN_100], 1, SMALLEST).unwrap();
    assert_eq!((rect(second), then), (rect(between), 1), "and the main one, which is the last of this one: the order does not choose");
}

#[test]
fn the_order_the_system_lists_the_screens_in_never_changes_where_a_window_comes_back() {
    let desk = [MAIN_100, RIGHT_150, FAR_200, LEFT_125];
    let all = orders(&[0, 1, 2, 3]);
    assert_eq!(all.len(), 24);
    for x in (-2200..=4400).step_by(100) {
        for y in [0.0, 150.0, 400.0] {
            for (width, height) in [(560.0, 360.0), (900.0, 600.0), (1500.0, 900.0), (3000.0, 1200.0)] {
                let window = at(x as f32, y, width, height);
                let want = window.placed(&desk, 0, SMALLEST).map(|(back, on)| (rect(back), desk[on]));
                for order in &all {
                    let listed: Vec<Screen> = order.iter().map(|&index| desk[index]).collect();
                    let main = order.iter().position(|&index| index == 0).unwrap();
                    let got = window.placed(&listed, main, SMALLEST).map(|(back, on)| (rect(back), listed[on]));
                    assert_eq!(got, want, "{window:?} with the screens listed as {order:?}");
                }
            }
        }
    }
}

#[test]
fn a_window_comes_back_whole_in_what_the_task_bar_leaves_at_whichever_edge_it_is() {
    // A monitor of 1920 by 1080 pixels at 100 percent with the task bar at each edge in turn: what is left of it, as the system says it.
    let work_areas: [(&str, Screen); 4] = [
        ("foot", (0.0, 0.0, 1920.0, 1040.0)),
        ("top", (0.0, 40.0, 1920.0, 1040.0)),
        ("left", (48.0, 0.0, 1872.0, 1080.0)),
        ("right", (0.0, 0.0, 1872.0, 1080.0)),
    ];
    for (edge, work) in work_areas {
        let (sx, sy, sw, sh) = work;
        let (width, height) = (900.0, 600.0);
        // Flush to each corner of what is left, the window stays where it is.
        for (x, y) in [(sx, sy), (sx + sw - width, sy), (sx, sy + sh - height), (sx + sw - width, sy + sh - height)] {
            let flush = at(x, y, width, height);
            assert_eq!(flush.placed(&[work], 0, SMALLEST), Some((flush, 0)), "{edge}: flush at {x}, {y}");
        }
        // Over the task bar, past the monitor's own edge, or wholly outside: whole in what is left.
        for (x, y) in [(-50.0, -50.0), (sx - 1.0, sy - 1.0), (1900.0, 1070.0), (sx + sw, sy + sh)] {
            let (back, on) = at(x, y, width, height).placed(&[work], 0, SMALLEST).unwrap();
            assert_eq!(on, 0, "{edge}: {x}, {y}");
            assert_whole(back, work);
        }
    }
}

#[test]
fn a_screen_with_nothing_free_gives_the_least_window_at_its_corner_and_never_a_number_that_is_not_one() {
    for empty in [(100.0, 50.0, 0.0, 0.0), (0.0, 0.0, -100.0, -50.0), (-300.0, 20.0, 0.0, 300.0)] {
        let (back, on) = at(10.0, 10.0, 900.0, 600.0).placed(&[empty], 0, SMALLEST).unwrap();
        assert_eq!((on, back.x, back.y, back.width, back.height), (0, empty.0, empty.1, SMALLEST.0, SMALLEST.1), "{empty:?}");
    }
}

#[test]
fn numbers_of_any_size_in_the_file_give_a_window_whole_on_a_screen_or_none_and_never_stop_the_program() {
    let wild = [0.0, -0.0, 1.0, -1.0, f32::MIN_POSITIVE, 1e-30, 1e9, -1e9, 1e30, -1e30, f32::MAX, -f32::MAX];
    let desks: [(&[Screen], usize); 3] = [(&[MAIN], 0), (&[MAIN, RIGHT], 1), (&[RIGHT, LEFT, MAIN], 2)];
    for x in wild {
        for y in wild {
            for width in wild {
                for height in wild {
                    for (screens, main) in desks {
                        let Some((back, on)) = at(x, y, width, height).placed(screens, main, SMALLEST) else { continue };
                        assert!([back.x, back.y, back.width, back.height].iter().all(|number| number.is_finite()), "{x} {y} {width} {height}: {back:?}");
                        assert!(back.width >= SMALLEST.0 && back.height >= SMALLEST.1, "{x} {y} {width} {height}: {back:?}");
                        assert_whole(back, screens[on]);
                    }
                }
            }
        }
    }
}

/// What the numbers of a window go through between two runs at a scale: the system keeps a place in whole pixels (each of the four numbers to the nearest, as `to_device_pixels` does) and the next run reads the pixels as points.
fn through_the_pixels(state: WindowState, scale: f32) -> WindowState {
    let kept = |points: f32| (points * scale).round() / scale;
    WindowState { x: kept(state.x), y: kept(state.y), width: kept(state.width), height: kept(state.height), ..state }
}

#[test]
fn a_window_that_is_restored_again_and_again_stays_where_the_second_restart_put_it_at_any_scale() {
    let one_monitor = [MAIN];
    let two_monitors = [MAIN, RIGHT, LEFT];
    let different_scales = [MAIN_100, RIGHT_150, FAR_200, LEFT_125];
    let windows = [
        at(100.3, 80.7, 1180.0, 760.0),
        at(2100.4, 120.6, 1000.2, 700.9),
        at(-2400.7, -300.1, 1200.4, 800.3),
        at(1700.9, 900.2, 800.0, 600.0),
        at(-300.0, -200.0, 5000.0, 3000.0),
        at(1300.2, 100.4, 600.0, 700.0),
        at(2500.5, 200.5, 901.3, 811.1),
    ];
    for scale in [1.0, 1.1, 1.25, 4.0 / 3.0, 1.5, 1.75, 2.0, 2.25, 2.5, 3.0, 3.5] {
        for first in windows {
            for desk in [&one_monitor[..], &two_monitors[..], &different_scales[..]] {
                let mut state = first;
                let mut seen = Vec::new();
                for _ in 0..40 {
                    let Some((back, _)) = state.placed(desk, 0, SMALLEST) else { break };
                    state = through_the_pixels(back, scale);
                    seen.push(state);
                }
                if let Some(settled) = seen.get(2) {
                    assert!(seen[2..].iter().all(|later| later == settled), "{first:?} on {desk:?} at {scale}: it went on moving: {seen:?}");
                }
            }
        }
    }
}

// Screens as Windows says them. The place that the system keeps of a window is counted from the corner of the work area of its display and not from the corner of the desktop, so with the task bar at the top or at
// the left every place is that much nearer the corner than the pixels are: `placement_screens` gives the screens in that count, and a window comes back to the very place it was kept at.
/// A display of 1920 by 1080 points with the task bar along each edge in turn: the edge, the display as a whole and what the task bar leaves of it, all in the points of the desktop.
const WITH_TASK_BAR: [(&str, Screen, Screen); 4] = [
    ("foot", (0.0, 0.0, 1920.0, 1080.0), (0.0, 0.0, 1920.0, 1040.0)),
    ("top", (0.0, 0.0, 1920.0, 1080.0), (0.0, 40.0, 1920.0, 1040.0)),
    ("left", (0.0, 0.0, 1920.0, 1080.0), (48.0, 0.0, 1872.0, 1080.0)),
    ("right", (0.0, 0.0, 1920.0, 1080.0), (0.0, 0.0, 1872.0, 1080.0)),
];

/// Where the system puts a window that is opened at the place `back` of a display, on the desktop: the place is counted from the corner of what the task bar leaves of the display, which is `work` against the display `whole`.
fn on_the_desktop(back: WindowState, whole: Screen, work: Screen) -> WindowState {
    WindowState { x: back.x + (work.0 - whole.0), y: back.y + (work.1 - whole.1), ..back }
}

#[test]
fn the_screens_of_windows_start_where_the_display_does_and_those_of_a_mac_are_what_is_left_of_it() {
    for (edge, whole, work) in WITH_TASK_BAR {
        assert_eq!(placement_screens(&[(whole, work)], true), [(whole.0, whole.1, work.2, work.3)], "{edge}: from the corner of the display, as big as what is left");
        assert_eq!(placement_screens(&[(whole, work)], false), [work], "{edge}: a Mac counts against what is left");
    }
    // A monitor at the left of the main one and higher than it, with the task bar along its top: its corner is negative both ways, and its screen is as high as what is left.
    let at_the_left = ((-2560.0, -400.0, 2560.0, 1400.0), (-2560.0, -360.0, 2560.0, 1360.0));
    let main = (WITH_TASK_BAR[1].1, WITH_TASK_BAR[1].2);
    assert_eq!(placement_screens(&[main, at_the_left], true), [(0.0, 0.0, 1920.0, 1040.0), (-2560.0, -400.0, 2560.0, 1360.0)]);
    assert_eq!(placement_screens(&[main, at_the_left], false), [main.1, at_the_left.1]);
    assert!(placement_screens(&[], true).is_empty());
}

#[test]
fn a_window_that_was_whole_in_what_the_task_bar_leaves_comes_back_to_the_very_place_it_was_kept_at() {
    let (width, height) = (900.0, 600.0);
    for (edge, whole, work) in WITH_TASK_BAR {
        let screens = placement_screens(&[(whole, work)], true);
        let (_, _, wide, high) = screens[0];
        // Against each corner of what is left, and in the middle of it: the places that the system keeps for these are counted from the corner of the display.
        for (x, y) in [(0.0, 0.0), (wide - width, 0.0), (0.0, high - height), (wide - width, high - height), (300.0, 200.0)] {
            let kept = at(x, y, width, height);
            assert_eq!(kept.placed(&screens, 0, SMALLEST), Some((kept, 0)), "{edge}: kept at {x}, {y}");
            assert_whole(on_the_desktop(kept, whole, work), work);
        }
    }
}

#[test]
fn a_window_that_is_too_big_or_hangs_out_or_has_no_screen_left_comes_back_whole_in_what_the_task_bar_leaves() {
    for (edge, whole, work) in WITH_TASK_BAR {
        let screens = placement_screens(&[(whole, work)], true);
        for kept in [
            // Bigger than the display.
            at(0.0, 0.0, 5000.0, 3000.0),
            // Out at the right and at the foot, and out at the left and at the top.
            at(1500.0, 800.0, 1200.0, 900.0),
            at(-300.0, -200.0, 1200.0, 900.0),
            // Where a monitor that was unplugged had been.
            at(-2600.0, 100.0, 1200.0, 800.0),
        ] {
            let (back, on) = kept.placed(&screens, 0, SMALLEST).expect("a place, since a screen is there");
            assert_eq!(on, 0, "{edge}: {kept:?}");
            assert_whole(back, screens[0]);
            assert_whole(on_the_desktop(back, whole, work), work);
        }
    }
}

#[test]
fn a_window_kept_on_a_monitor_at_the_left_that_is_unplugged_comes_back_whole_on_the_main_display_with_its_task_bar_at_the_top() {
    let main = (WITH_TASK_BAR[1].1, WITH_TASK_BAR[1].2);
    let at_the_left = ((-2560.0, -400.0, 2560.0, 1440.0), (-2560.0, -400.0, 2560.0, 1440.0));
    let kept = at(-2400.0, -300.0, 1200.0, 800.0);
    // With both there it comes back to the one at the left.
    let both = placement_screens(&[main, at_the_left], true);
    assert_eq!(kept.placed(&both, 0, SMALLEST), Some((kept, 1)));
    // With that one gone it is whole in the middle of what is left of the main display, and on the desktop under its task bar, not over it.
    let alone = placement_screens(&[main], true);
    let (back, on) = kept.placed(&alone, 0, SMALLEST).expect("a place, since a screen is there");
    assert_eq!((rect(back), on), ((360.0, 120.0, 1200.0, 800.0), 0));
    assert_eq!(rect(on_the_desktop(back, main.0, main.1)), (360.0, 160.0, 1200.0, 800.0));
    assert_whole(on_the_desktop(back, main.0, main.1), main.1);
}

#[test]
fn the_zero_of_a_windows_place_is_moved_by_what_the_task_bar_takes_at_the_top_and_at_the_left_and_a_mac_has_none() {
    let shifts = [("foot", (0.0, 0.0)), ("top", (0.0, 40.0)), ("left", (48.0, 0.0)), ("right", (0.0, 0.0))];
    for ((edge, whole, work), (named, shift)) in WITH_TASK_BAR.into_iter().zip(shifts) {
        assert_eq!(edge, named);
        assert_eq!(placement_shift(whole, work, true), shift, "{edge}");
        assert_eq!(placement_shift(whole, work, false), (0.0, 0.0), "{edge}: a Mac counts a place against what is left of its screen, and no zero is moved");
    }
    // A monitor at the left of the main one and higher than it, with the task bar along its top: its corner is negative both ways, and the bar is all of the shift. A monitor of another scale counts in its own
    // points: the bar of 48 pixels at the left of one at 150 percent, which starts at the point 1280 of the desktop, is 32 of them.
    assert_eq!(placement_shift((-2560.0, -400.0, 2560.0, 1440.0), (-2560.0, -360.0, 2560.0, 1400.0), true), (0.0, 40.0));
    assert_eq!(placement_shift((1280.0, 0.0, 1920.0, 1080.0), (1312.0, 0.0, 1888.0, 1080.0), true), (32.0, 0.0));
}

#[test]
fn the_shift_of_a_display_and_the_screen_of_its_places_say_the_same_of_where_the_zero_is() {
    let at_the_left = ((-2560.0, -400.0, 2560.0, 1440.0), (-2560.0, -360.0, 2560.0, 1400.0));
    let mut displays = WITH_TASK_BAR.to_vec();
    displays.push(("at the left, higher", at_the_left.0, at_the_left.1));
    for (edge, whole, work) in displays {
        let (across, down) = placement_shift(whole, work, true);
        assert_eq!(placement_screens(&[(whole, work)], true), [(work.0 - across, work.1 - down, work.2, work.3)], "{edge}: the screen of the places is what is left of the display, less the shift");
    }
}

// Screens as a Mac says them. Each one is counted from its own corner, so they all start at the origin and lie over each other, and the work area of each leaves out its menu bar and its
// Dock; the place of a window is counted from the corner of the screen that it is on (`app::place_on_screens` asks for the main one and names the one it chose).
/// The small main screen of a portable Mac: 1512 by 982 points with the menu bar over the top 38 of them.
const BUILT_IN: Screen = (0.0, 38.0, 1512.0, 944.0);
/// A big monitor that is plugged in beside it: 2560 by 1440 points with a menu bar of 25.
const MONITOR: Screen = (0.0, 25.0, 2560.0, 1415.0);

#[test]
fn a_window_that_filled_the_big_monitor_of_a_mac_comes_back_to_it_and_not_to_the_small_main_screen() {
    // The window counts its place from the corner of the screen it is on, and the two screens start at the same point: what tells them apart is how much of the window each shows.
    for saved in [at(0.0, 25.0, 2560.0, 1415.0), at(300.0, 200.0, 1800.0, 1100.0)] {
        assert_eq!(saved.placed(&[BUILT_IN, MONITOR], 0, SMALLEST), Some((saved, 1)), "{saved:?} is as big as the monitor lets it be, so the small main screen cannot have been its screen");
    }
    // A window that both screens show whole is the main screen's: nothing says it was on the other.
    let small = at(100.0, 80.0, 1180.0, 760.0);
    assert_eq!(small.placed(&[BUILT_IN, MONITOR], 0, SMALLEST), Some((small, 0)));
    assert_eq!(small.placed(&[MONITOR, BUILT_IN], 1, SMALLEST), Some((small, 1)), "the order of the list says nothing");
}

#[test]
fn a_window_whose_big_monitor_was_unplugged_comes_back_whole_on_the_main_screen_as_big_as_it_leaves_room_for() {
    for saved in [at(0.0, 25.0, 2560.0, 1415.0), at(300.0, 200.0, 1800.0, 1100.0)] {
        let (back, screen) = saved.placed(&[BUILT_IN], 0, SMALLEST).expect("a place, since a screen is there");
        assert_eq!((rect(back), screen), ((0.0, 38.0, 1512.0, 944.0), 0), "{saved:?}: the work area of the main screen, under its menu bar");
        assert_whole(back, BUILT_IN);
    }
}

#[test]
fn a_window_that_hangs_off_the_left_edge_of_a_mac_screen_is_brought_in_and_keeps_its_size() {
    // On a Mac the place is counted from the corner of the screen the window is on, so a window that was dragged half out at the left has a negative left, and a screen shows it all the same.
    let (back, screen) = at(-100.0, 100.0, 1200.0, 800.0).placed(&[BUILT_IN], 0, SMALLEST).expect("a place: 1100 of its 1200 points are on the screen");
    assert_eq!((rect(back), screen), ((0.0, 100.0, 1200.0, 800.0), 0));
    assert_whole(back, BUILT_IN);
    // Dragged out so far that the strip left is less than a hand can take it by: the middle of the main screen, at its own size.
    let (back, screen) = at(-1150.0, 100.0, 1200.0, 800.0).placed(&[BUILT_IN], 0, SMALLEST).expect("a place");
    assert_eq!((rect(back), screen), ((156.0, 110.0, 1200.0, 800.0), 0));
}

#[test]
fn a_window_off_every_screen_of_a_mac_keeps_its_size_and_comes_back_in_the_middle_of_the_main_one() {
    // Where a monitor at the left of the main screen was (the places that it gave are negative) and where one above it was.
    for saved in [at(-2600.0, 100.0, 1200.0, 800.0), at(100.0, -2000.0, 1200.0, 800.0), at(9000.0, 9000.0, 1200.0, 800.0)] {
        let (back, screen) = saved.placed(&[BUILT_IN], 0, SMALLEST).expect("a place, since a screen is there");
        assert_eq!((rect(back), screen), ((156.0, 110.0, 1200.0, 800.0), 0), "{saved:?}");
        assert_whole(back, BUILT_IN);
    }
    // And where it is too big for the screen that is left it is cut to it, in the middle all the same.
    let (back, _) = at(-6000.0, 0.0, 3000.0, 2000.0).placed(&[BUILT_IN], 0, SMALLEST).expect("a place");
    assert_eq!(rect(back), (0.0, 38.0, 1512.0, 944.0));
}
