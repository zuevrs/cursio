//! Where a window is opened again (`saved_place`, which `run` asks for the place that goes in the options of the window): the place that the layout file kept, inside the screen
//! it was on, and a place that no screen shows (a monitor that was unplugged, a window pulled out of sight) put whole in the middle of the main screen, so that it is never where it
//! cannot be seen (`WindowState::placed`). The screens are what the test platform has (`Platform::displays`, the work area of each); the file is the layout file of the test's own
//! data folder, written the way the close button writes it (`State::save_for`) and read the way the start reads it (`State::load`).

use super::*;
use crate::config::WindowState;
use crate::testkit::scratch::Made;
use gpui_kit::TestAppContext;

/// A place: where it starts across and down, and how wide and high it is.
type Rect = (f32, f32, f32, f32);

/// The work area of the main screen: where it starts and how big it is.
fn main_screen(cx: &mut TestAppContext) -> Rect {
    cx.update(|cx| {
        let area = cx.primary_display().expect("the test platform has a main screen").visible_bounds();
        (f32::from(area.origin.x), f32::from(area.origin.y), f32::from(area.size.width), f32::from(area.size.height))
    })
}

/// The window as the close button leaves it in the layout file of the data folder, and as the next start reads it. The data folder must be the test's own before anything is written.
fn kept(window: WindowState) -> State {
    let data = config::data_dir();
    assert!(data.starts_with(std::env::temp_dir()), "the data folder is the test's own, under the temporary folder: {data:?}");
    State { window: Some(window), ..State::default() }.save_for(None).expect("the layout is written into the data folder");
    State::load()
}

/// Where the window opens for what the file kept: its place as `(x, y, width, height)`, whether it opens maximized, and whether the screen it is put on is the main one.
fn opened_at(cx: &mut TestAppContext, state: &State) -> Option<(Rect, bool, bool)> {
    cx.update(|cx| {
        let place = saved_place(state, true, cx)?;
        let (origin, extent) = (place.bounds.origin, place.bounds.size);
        let main = cx.primary_display().map(|display| display.id());
        Some((
            (f32::from(origin.x), f32::from(origin.y), f32::from(extent.width), f32::from(extent.height)),
            place.maximized,
            place.display.is_some() && place.display == main,
        ))
    })
}

fn near(one: Rect, other: Rect) -> bool {
    [(one.0, other.0), (one.1, other.1), (one.2, other.2), (one.3, other.3)].iter().all(|(a, b)| (a - b).abs() < 0.01)
}

/// A size of the window and a place on the main screen that are neither the default size nor the middle: three fifths of the width, seven tenths of the height, a fifth in and a tenth down.
fn own_place(screen: Rect) -> Rect {
    let (sx, sy, sw, sh) = screen;
    assert!(sw >= 1200.0 && sh >= 800.0, "the main screen of the test platform is big enough for a window of its own: {screen:?}");
    ((sx + sw * 0.2).round(), (sy + sh * 0.1).round(), (sw * 0.6).round(), (sh * 0.7).round())
}

#[gpui_kit::test]
fn a_window_that_was_closed_at_a_place_of_its_own_is_opened_again_at_that_place_on_the_main_screen(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let mut made = Made::default();
    made.add(config::state_path());
    let screen = main_screen(cx);
    let own = own_place(screen);

    let state = kept(WindowState { x: own.0, y: own.1, width: own.2, height: own.3, maximized: false });
    let (place, maximized, on_main) = opened_at(cx, &state).expect("a place that a screen shows is a place");
    assert!(near(place, own), "the window opens where it was, at the size it had: {place:?} against {own:?}");
    assert!(!maximized, "and it is not maximized, because it was not");
    assert!(on_main, "the screen that the place is on is told to the system, and it is the main one here");

    // Maximized when it was, on a system whose windows are kept so (only Windows says it, `Shell::note_window`): the place under it is the one it goes back to when it is made normal, and it is kept.
    let state = kept(WindowState { x: own.0, y: own.1, width: own.2, height: own.3, maximized: true });
    let (place, maximized, _) = opened_at(cx, &state).expect("a place");
    assert_eq!(maximized, cfg!(windows), "a window that was maximized opens maximized where a window is kept so");
    assert!(near(place, own), "over the place it returns to: {place:?}");
    State::wait_for_saves();
}

#[gpui_kit::test]
fn a_window_that_was_closed_off_every_screen_is_opened_again_whole_in_the_middle_of_the_main_screen(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let mut made = Made::default();
    made.add(config::state_path());
    let (sx, sy, sw, sh) = main_screen(cx);
    let own = own_place((sx, sy, sw, sh));
    let (width, height) = (own.2, own.3);
    // The middle of the main screen, for a window of this size.
    let middle = (sx + (sw - width) / 2.0, sy + (sh - height) / 2.0, width, height);

    // The places no screen shows: to the right of it, below it, to the left of it (a monitor that was at the left and is gone), above it, far away, and the two that show less
    // than a person can take the window by (a strip of 60 points wide, a strip of 30 points high).
    let places = [
        ("to the right of the screen", (sx + sw + 400.0, sy + 50.0)),
        ("below the screen", (sx + 50.0, sy + sh + 400.0)),
        ("to the left of the screen, where a monitor was", (sx - 3000.0, sy + 10.0)),
        ("above the screen", (sx + 50.0, sy - 3000.0)),
        ("far away", (30_000.0, 20_000.0)),
        ("where Windows keeps a window that is minimized", (-32_000.0, -32_000.0)),
        ("a strip of 60 points at the right edge", (sx + sw - 60.0, sy + 100.0)),
        ("a strip of 30 points at the bottom edge", (sx + 50.0, sy + sh - 30.0)),
    ];
    for (what, (x, y)) in places {
        let state = kept(WindowState { x, y, width, height, maximized: false });
        assert_eq!(state.window.map(|window| (window.x, window.y)), Some((x, y)), "{what}: the file keeps what the window said");
        let (place, maximized, on_main) = opened_at(cx, &state).unwrap_or_else(|| panic!("{what}: the window is given a place all the same"));
        assert!(near(place, middle), "{what}: whole in the middle of the main screen, {place:?} against {middle:?}");
        assert!(place.0 >= sx && place.1 >= sy && place.0 + place.2 <= sx + sw && place.1 + place.3 <= sy + sh, "{what}: whole inside the screen: {place:?}");
        assert!(!maximized && on_main, "{what}: not maximized, and on the main screen");
    }

    // The same size at a place that a screen does show is not moved: it is the place that decides, and not the size.
    let state = kept(WindowState { x: own.0, y: own.1, width, height, maximized: false });
    let (place, _, _) = opened_at(cx, &state).expect("a place");
    assert!(near(place, own) && !near(place, middle), "a place on the screen stays: {place:?}");
    State::wait_for_saves();
}

/// The monitor that a window was on is unplugged and another is plugged in before the next start: the place is put on the screen that there is now and that screen is named to the system,
/// which opens a window on the main screen where none is named and counts its place from the corner of the screen it is told (a Mac), never named for the screen that is gone.
#[gpui_kit::test]
fn a_window_whose_screen_was_unplugged_is_opened_again_on_the_screen_that_is_left_and_the_system_is_told_that_one(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let mut made = Made::default();
    made.add(config::state_path());
    let own = own_place(main_screen(cx));
    let state = kept(WindowState { x: own.0, y: own.1, width: own.2, height: own.3, maximized: false });
    let gone = cx.update(|cx| cx.primary_display().map(|display| display.id())).expect("the test platform has a main screen");
    cx.simulate_display_added(gpui_kit::DisplayId::new(2), None);
    cx.simulate_display_removed(gone);
    let (place, _, on_main) = opened_at(cx, &state).expect("a place, since a screen is left");
    assert!(on_main, "the screen that the system is told is the main one that there is now, and not the one that went");
    assert!(near(place, own), "at the place it had, as the screen that is left is as big as the one that went: {place:?} against {own:?}");
    State::wait_for_saves();
}

#[gpui_kit::test]
fn a_layout_with_no_place_or_a_window_that_keeps_no_layout_leaves_the_place_to_the_system(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    // A first start has no place, and a window over a server that does not outlive it keeps none, whatever the file says.
    assert!(cx.update(|cx| saved_place(&State::default(), true, cx)).is_none(), "no place was kept");
    let screen = main_screen(cx);
    let own = own_place(screen);
    let state = State { window: Some(WindowState { x: own.0, y: own.1, width: own.2, height: own.3, maximized: false }), ..State::default() };
    assert!(cx.update(|cx| saved_place(&state, false, cx)).is_none(), "a window that keeps no layout is not put where an earlier one was");
    // What is not a number is no place.
    let broken = State { window: Some(WindowState { x: f32::NAN, y: 0.0, width: own.2, height: own.3, maximized: false }), ..State::default() };
    assert!(cx.update(|cx| saved_place(&broken, true, cx)).is_none(), "a place that is not a number is not a place");
}
