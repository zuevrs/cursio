//! The pill of the three buttons of the caption, at the top right corner of a window of Windows that hides them at rest (`caption/pill.rs`, `chrome_pill.rs`; his A979b of 2026-11-17: «светофор с
//! другой стороны и его бы тоже как-то прятать»; the one rule of when it is up is the Mac's, `sidebar::reveal`). Read in each place that has a top row: the strip of the tabs along the top, the list
//! at the left with the bar's buttons over the heads, the list at the right, and the list put away. What is drawn at rest and with the pill up; that the free band that brings the pill holds no control;
//! what holds the pill and what puts it away; what keeps the buttons drawn; and the window of the shell, where the buttons are drawn or are not. What the row keeps clear for the buttons and the
//! pill, and what stands at its edges, is read in `head`.
//!
//! A test window is a Mac's on every system (`caption::windows_window`), so each of these asks `caption::pretend_windows` for the window as Windows draws it. The windows are GPUI's test platform:
//! what the system does for a press on a button of the caption (it moves, minimizes, maximizes, closes) is the platform's and is not read here; what each button says it stands for is `caption::rules`.

use super::*;
use crate::caption::pill;
use crate::config::{State, TabsSide};
use crate::design;
use crate::session::Session;
use crate::theme::Appearance;

const WIDTH: f32 = 1000.0;

/// How close two edges are to be called one: half a point.
const SAME: f32 = 0.5;

/// The pointer in the free band along the top edge at the right: 30 points from the corner and 2 below the top edge.
const IN_THE_BAND: (f32, f32) = (WIDTH - 30.0, 2.0);

/// How low the top row goes, for the controls that are read in it: the bar and the heads that stand in it are under 50 points.
const ROW_LIMIT: f32 = 56.0;

/// What is drawn only while the pill is up.
const WITH_THE_PILL: [&str; 5] = ["chrome-pill", "chrome-pill-caption", "caption-minimize", "caption-maximize", "caption-close"];

/// The controls that stand in the top row, by the start of their probe names (the head's parts, the bar's buttons, the clock that opens the Sessions panel, the list's head, the scope chip and the first
/// tab of the strip). Boxes that hold others (a card, a head, the strip) are not here. The clock is the first control at the left of the strip since the strip got it back (his A983b, A983c): a row
/// that leaves it out reads the scope chip, which stands after it, as the first.
const LEAVES: [&str; 17] = [
    "sessions",
    "strip-scope-chip",
    "tab-0",
    "pane-head-tile-",
    "pane-head-name-",
    "pane-move-",
    "pane-close-",
    "pane-split-",
    "bar-more",
    "bar-board",
    "files",
    "palette",
    "projects-chip",
    "side-search",
    "side-hide",
    "side-show",
    "new-tab",
];

/// The places that have a top row in a window of Windows.
#[derive(Clone, Copy, Debug)]
enum Place {
    /// The tabs along the top: the bar is a row of its own over the cards.
    Strip,
    /// The tabs in a list at the left, the bar's buttons over the heads of the cards.
    ListLeft,
    /// The list at the right edge, with its own top row.
    ListRight,
    /// The list put away: the bar keeps its row.
    ListAway,
}

const PLACES: [Place; 4] = [Place::Strip, Place::ListLeft, Place::ListRight, Place::ListAway];

/// A window `width` points wide with the key as `way` says and the tabs in `place`, and a first tab of the panes `panes` (a second tab beside it); in front, with nothing gliding.
fn open_in(cx: &mut TestAppContext, width: f32, way: ChromeWhenListAway, place: Place, panes: &[u32]) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let guard = Held { _lock: crate::probe::lock_window(), _clock: clock };
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let first = panes.to_vec();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = if matches!(place, Place::Strip) { TabsLayout::Horizontal } else { TabsLayout::Vertical };
                ws.config.tabs_side = if matches!(place, Place::ListRight) { TabsSide::Right } else { TabsSide::Left };
                ws.config.chrome_when_list_away = Some(way);
                ws.sidebar.away = matches!(place, Place::ListAway);
                tab_of(&mut ws, &first, "tab 0", window, cx);
                tab_of(&mut ws, &[300], "tab 1", window, cx);
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
    })
    .expect("the window is open");
    let scene = (guard, handle, view);
    motion(cx, false);
    settle(cx);
    scene
}

/// What stands in the top row, as a control of it: the controls of `LEAVES` that are in the first 56 points and are no taller than a control with room round it.
fn leaves(seen: &BTreeMap<String, [f32; 4]>) -> Vec<(String, [f32; 4])> {
    seen.iter()
        .filter(|(name, at)| LEAVES.iter().any(|start| name.starts_with(start)) && at[1] + at[3] <= ROW_LIMIT && at[3] <= 40.0)
        .map(|(name, at)| (name.clone(), *at))
        .collect()
}

/// The control of the top row whose right edge is farthest to the right.
fn rightmost(seen: &BTreeMap<String, [f32; 4]>) -> Option<(String, [f32; 4])> {
    leaves(seen).into_iter().max_by(|a, b| (a.1[0] + a.1[2]).total_cmp(&(b.1[0] + b.1[2])))
}

/// What a frame drew, twice: the bar's buttons are measured by the first and the heads are laid against what it found by the second.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    names(cx, handle);
    names(cx, handle)
}

fn keys(seen: &BTreeMap<String, [f32; 4]>) -> Vec<&String> {
    seen.keys().collect()
}
// ---- at rest and with the pill up ------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn on_windows_at_rest_none_of_the_three_buttons_is_drawn_in_any_place(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    for place in PLACES {
        let (_guard, handle, workspace) = open_in(cx, WIDTH, ChromeWhenListAway::Hover, place, &[100]);
        let seen = drawn(cx, handle);
        for name in WITH_THE_PILL {
            assert!(!seen.contains_key(name), "{place:?}: {name} is not drawn at rest: {:?}", keys(&seen));
        }
        assert!(read(cx, &workspace, |ws| ws.sidebar.chrome.applies()), "{place:?}: the window hides its buttons at rest");
        let said = read(cx, &workspace, |ws| ws.describe_chrome()).expect("the key says hover");
        assert!(said.contains("caption buttons") && said.contains("pill down") && said.contains("room 0"), "{place:?}: {said}");
    }
}

#[gpui_kit::test]
fn on_windows_the_pointer_in_the_band_at_the_top_right_brings_one_pill_with_minimize_maximize_and_close_in_the_order_of_windows(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    for place in PLACES {
        let (_guard, handle, workspace) = open_in(cx, WIDTH, ChromeWhenListAway::Hover, place, &[100]);
        point_at(cx, handle, IN_THE_BAND);
        assert!(up(cx, &workspace), "{place:?}: the pointer in the band at the top right brings the pill");
        let seen = drawn(cx, handle);
        let capsule = *seen.get("chrome-pill-caption").unwrap_or_else(|| panic!("{place:?}: the pill is drawn: {:?}", keys(&seen)));
        let buttons = ["caption-minimize", "caption-maximize", "caption-close"]
            .map(|name| *seen.get(name).unwrap_or_else(|| panic!("{place:?}: {name} is in the pill: {:?}", keys(&seen))));
        // Windows' order, left to right, side by side, the same height, each of the system's own width and as tall as a control.
        for pair in buttons.windows(2) {
            assert!((pair[0][0] + pair[0][2] - pair[1][0]).abs() <= SAME, "{place:?}: the buttons stand side by side: {buttons:?}");
        }
        for button in buttons {
            assert!((button[2] - 46.0).abs() <= SAME && (button[3] - design::rhythm::CONTROL).abs() <= SAME, "{place:?}: a button is 46 wide and a control high: {button:?}");
            assert!((button[1] - buttons[0][1]).abs() <= SAME, "{place:?}: the buttons stand on one line: {buttons:?}");
            assert!(
                button[0] >= capsule[0] - SAME && button[0] + button[2] <= capsule[0] + capsule[2] + SAME && button[1] >= capsule[1] - SAME && button[1] + button[3] <= capsule[1] + capsule[3] + SAME,
                "{place:?}: the button {button:?} is in the capsule {capsule:?}"
            );
        }
        // The capsule is the edge from the corner, as wide as the pill, as tall as a plate, on the middle of the row of the head's buttons (its name stands inside its rim, as the Mac's do).
        let rim = design::EDGE_WIDTH;
        assert!((capsule[0] + capsule[2] - (WIDTH - pill::EDGE - rim)).abs() <= SAME, "{place:?}: the pill stands {} from the right edge: {capsule:?}", pill::EDGE);
        assert!(
            (capsule[2] - (pill::WIDTH - 2.0 * rim)).abs() <= SAME && (capsule[3] - (design::rhythm::PLATE - 2.0 * rim)).abs() <= SAME,
            "{place:?}: the pill is {} wide and a plate high: {capsule:?}",
            pill::WIDTH
        );
        let middle = read(cx, &workspace, |ws| ws.chrome_middle());
        assert!((capsule[1] + capsule[3] / 2.0 - middle).abs() <= SAME, "{place:?}: the pill stands on the middle {middle} of the row: {capsule:?}");
        // ONE pill: nothing of the Mac's two capsules is drawn.
        for name in ["chrome-pill-lights", "chrome-pill-buttons"] {
            assert!(!seen.contains_key(name), "{place:?}: {name} is the Mac's: {:?}", keys(&seen));
        }
        let said = read(cx, &workspace, |ws| ws.describe_chrome()).expect("the key says hover");
        assert!(said.contains("pill up") && said.contains("room 154"), "{place:?}: {said}");
    }
}

#[gpui_kit::test]
fn on_windows_no_control_of_the_row_stands_in_the_band_that_brings_the_pill_and_the_pointer_on_the_last_one_does_not_bring_it(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    for place in PLACES {
        let (_guard, handle, workspace) = open_in(cx, WIDTH, ChromeWhenListAway::Hover, place, &[100]);
        let seen = drawn(cx, handle);
        let band = read(cx, &workspace, |ws| ws.caption_zone(false));
        assert!(band.height > 4.0, "{place:?}: the band that brings the pill is not a hair: {band:?}");
        for (name, at) in leaves(&seen) {
            if at[0] + at[2] > WIDTH - band.width {
                assert!(at[1] >= band.height - SAME, "{place:?}: {name} {at:?} stands in the band (it is {} high, from the top edge, at the right)", band.height);
            }
        }
        // The pointer comes to the last control from below, over it, and along its upper edge: none of it is the band.
        let (name, at) = rightmost(&seen).unwrap_or_else(|| panic!("{place:?}: the top row has controls: {:?}", keys(&seen)));
        for place_of_pointer in [middle_of(at), (middle_of(at).0, at[1] + 1.0)] {
            point_at(cx, handle, place_of_pointer);
            assert!(!up(cx, &workspace), "{place:?}: the pointer on {name} {at:?} at {place_of_pointer:?} does not bring the pill");
        }
        assert_eq!(drawn(cx, handle).get(&name), Some(&at), "{place:?}: and {name} has not moved");
    }
}

// ---- what holds the pill and what puts it away -------------------------------------------------------------------------------------------------

// Mended to the new fact (his A1044a-b, rule 8): it went the wait after the pointer left (1.0 s and 0.4 s later); Rex's top buttons wait for nothing, so it goes in the frame of the pointer that left.
#[gpui_kit::test]
fn on_windows_the_pill_stays_while_the_pointer_is_on_it_goes_when_it_left_and_a_press_elsewhere_puts_it_away_at_once(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let (_guard, handle, workspace) = open_in(cx, WIDTH, ChromeWhenListAway::Hover, Place::ListLeft, &[100]);
    point_at(cx, handle, IN_THE_BAND);
    assert!(up(cx, &workspace), "the pointer in the band brings the pill");
    let seen = drawn(cx, handle);
    // On the pill, the pointer is on what it brought: it stays however long the pointer is there.
    point_at(cx, handle, middle_of(seen["chrome-pill-caption"]));
    pass(cx, handle, 5000);
    assert!(up(cx, &workspace), "the pointer is on the pill: it stays");
    // A press on a button is on the pill: it stays (what the system does for the button is the platform's).
    press_at(cx, handle, MouseButton::Left, middle_of(seen["caption-close"]), 1);
    assert!(up(cx, &workspace), "a press on a button of the pill does not put it away");
    // It goes when the pointer left: there is no wait.
    leave(cx, handle, (WIDTH, 2.0));
    assert!(!up(cx, &workspace), "the pointer left the window: the pill is gone");
    assert!(!drawn(cx, handle).contains_key("caption-close"), "and the buttons go with it");
    // A press anywhere else puts it away at once.
    point_at(cx, handle, IN_THE_BAND);
    assert!(up(cx, &workspace), "the pointer in the band brings the pill again");
    press_at(cx, handle, MouseButton::Left, OVER_THE_PANES, 1);
    assert!(!up(cx, &workspace), "a press elsewhere puts the pill away at once");
}

#[gpui_kit::test]
fn on_windows_a_pointer_that_drags_brings_no_pill_and_the_same_pointer_with_nothing_down_does(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let (_guard, handle, workspace) = open_in(cx, WIDTH, ChromeWhenListAway::Hover, Place::ListLeft, &[100]);
    drag_to(cx, handle, IN_THE_BAND);
    assert!(!up(cx, &workspace), "a button is down: a text is being selected or the window is being moved, and nothing is brought by a pointer that drags");
    leave(cx, handle, (WIDTH, 2.0));
    point_at(cx, handle, IN_THE_BAND);
    assert!(up(cx, &workspace), "the pointer in the band brings the pill when nothing is down");
}

// ---- what keeps the buttons drawn --------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn on_windows_a_window_under_700_points_and_one_that_asks_for_always_keep_the_buttons_drawn(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    for (width, way) in [(690.0, ChromeWhenListAway::Hover), (WIDTH, ChromeWhenListAway::Always)] {
        for place in PLACES {
            let (_guard, handle, workspace) = open_in(cx, width, way, place, &[100]);
            point_at(cx, handle, (width - 30.0, 2.0));
            let seen = drawn(cx, handle);
            assert!(!up(cx, &workspace), "{place:?} at {width}, {way:?}: no pill: the buttons are not hidden");
            assert!(!read(cx, &workspace, |ws| ws.sidebar.chrome.applies()), "{place:?} at {width}, {way:?}: the window does not hide them");
            assert!(!seen.contains_key("chrome-pill-caption"), "{place:?} at {width}, {way:?}: {:?}", keys(&seen));
            let said = read(cx, &workspace, |ws| ws.describe_chrome());
            match way {
                ChromeWhenListAway::Always => assert_eq!(said, None, "{place:?}: the key says always: nothing to tell"),
                ChromeWhenListAway::Hover => {
                    let said = said.expect("the key says hover");
                    assert!(said.contains("caption buttons are shown"), "{place:?} at {width}: {said}");
                }
            }
        }
    }
}

#[gpui_kit::test]
fn on_windows_the_key_that_is_changed_puts_the_pill_away_at_once_and_back_to_hover_hides_the_buttons_again(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let (_guard, handle, workspace) = open_in(cx, WIDTH, ChromeWhenListAway::Hover, Place::ListLeft, &[100]);
    point_at(cx, handle, IN_THE_BAND);
    assert!(up(cx, &workspace), "the pill is up");
    set_way(cx, &workspace, ChromeWhenListAway::Always);
    let seen = drawn(cx, handle);
    assert!(!up(cx, &workspace), "the key says always: the pill is let go");
    assert!(!seen.contains_key("chrome-pill-caption"), "and it is not drawn: {:?}", keys(&seen));
    assert!(!read(cx, &workspace, |ws| ws.sidebar.chrome.applies()), "the window hides nothing now");
    set_way(cx, &workspace, ChromeWhenListAway::Hover);
    draw(cx, handle);
    assert!(read(cx, &workspace, |ws| ws.sidebar.chrome.applies()), "the key says hover again: the window hides its buttons at rest");
    assert!(!up(cx, &workspace), "the place of the pointer was forgotten while the key said always: no pill comes of it");
}

// ---- in every state of the window ---------------------------------------------------------------------------------------------------------------

/// The window goes to full screen by the platform's own call. (GPUI's test platform has no maximized window, so what the rule says of one is read in `hides_at_rest` alone; the corner of a maximized
/// window is the window's corner, since the pointer is measured from the right corner whatever the window is doing: `chrome_pill::chrome_place`.)
fn go_full_screen(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, _| window.toggle_fullscreen()).expect("the window is open");
    settle(cx);
}

/// How much of the right end of the top row the buttons, or their pill while it is shown, take now (`caption::room`): what the bar, the heads and the sheets keep clear of.
fn room_now(cx: &mut TestAppContext, handle: AnyWindowHandle) -> f32 {
    cx.update_window(handle, |_, window, _| crate::caption::room(window)).expect("the window is open")
}

/// The places of the pointer that are the corner: the corner itself, and the last pixel of the top edge of a window drawn at twice the size.
const THE_CORNER: [(f32, f32); 2] = [(WIDTH, 0.0), (WIDTH - 0.25, 0.0)];

/// A window in full screen has no pill: the bar draws none of the three buttons there (`caption::rules::room`), the platform has no caption to answer their presses, and they are all that the
/// pill of a Windows window holds. So at rest and with the pointer on the corner nothing of the caption is drawn and the row keeps no room, as it was, and back in a window the pill comes again.
#[gpui_kit::test]
fn on_windows_in_full_screen_no_pill_comes_for_the_corner_and_the_row_keeps_no_room_and_back_in_a_window_it_comes_again(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    for place in PLACES {
        let (_guard, handle, workspace) = open_in(cx, WIDTH, ChromeWhenListAway::Hover, place, &[100]);
        go_full_screen(cx, handle);
        for (what, at) in [("at rest", None), ("with the pointer in the band", Some(IN_THE_BAND)), ("with the pointer on the corner", Some(THE_CORNER[0]))] {
            leave(cx, handle, (WIDTH, 300.0));
            if let Some(at) = at {
                point_at(cx, handle, at);
            }
            let seen = drawn(cx, handle);
            for name in WITH_THE_PILL {
                assert!(!seen.contains_key(name), "{place:?}: {name} is not drawn in full screen {what}: {:?}", keys(&seen));
            }
            assert!(!up(cx, &workspace), "{place:?}: no pill is up in full screen {what}");
            assert_eq!(room_now(cx, handle), 0.0, "{place:?}: the row keeps no room for buttons that are not there {what}");
        }
        // The window comes back from full screen: the pill is the window's again.
        go_full_screen(cx, handle);
        leave(cx, handle, (WIDTH, 300.0));
        point_at(cx, handle, IN_THE_BAND);
        assert!(up(cx, &workspace), "{place:?}: back in a window the pointer in the band brings the pill");
        let seen = drawn(cx, handle);
        assert!(seen.contains_key("chrome-pill-caption"), "{place:?}: and it is drawn: {:?}", keys(&seen));
        assert!(room_now(cx, handle) > 0.0, "{place:?}: and the row keeps room for it");
    }
}

/// The pointer on the very edge of the window brings the pill: the band is measured from the right corner and holds the corner pixel (the window of a Windows machine that is maximized has the
/// same corner, the screen's, and the same band, since the width it measures from is the window's own).
#[gpui_kit::test]
fn on_windows_the_pointer_on_the_corner_of_the_window_brings_the_pill(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    for place in PLACES {
        let (_guard, handle, workspace) = open_in(cx, WIDTH, ChromeWhenListAway::Hover, place, &[100]);
        for corner in THE_CORNER {
            leave(cx, handle, (WIDTH, 300.0));
            assert!(!up(cx, &workspace), "{place:?}: the pointer is out of the window, the pill is away");
            point_at(cx, handle, corner);
            assert!(up(cx, &workspace), "{place:?}: the pointer on the corner {corner:?} brings the pill (the band reaches the window's edge)");
        }
    }
}

/// Whether a window hides its top buttons at rest is one rule (`chrome_pill::hides_at_rest`), read over every case it has. A maximized window is not a case of its own: the rule no longer
/// reads it (the test platform has no maximized window either, so what the window does about it is the pill's restore picture, in `caption::pill`).
// Mended to the new fact over the line (his A1159e, rule 8: a pin of logic). It was `a_window_hides_its_buttons_at_rest_where_the_key_says_hover_it_is_wide_and_not_in_full_screen_and_on_windows_not_maximized_whatever_the_tabs_are`
// and said `want = wide && !fullscreen && if windows { !maximized } else { one_row }`: a Windows window in full screen and a maximized one kept their buttons drawn with the key at `hover`, which he
// saw and did not want. A Windows window now hides them whatever it is doing, so its `want` is the width alone; the Mac's two rules (one row, not in full screen) are as they were.
#[test]
fn a_window_hides_its_buttons_at_rest_where_the_key_says_hover_it_is_wide_and_on_windows_in_every_state_of_the_window_and_on_a_mac_in_one_row_and_not_in_full_screen() {
    for windows in [false, true] {
        for width in [699.0, 700.0, 1400.0] {
            for fullscreen in [false, true] {
                for one_row in [false, true] {
                    let hides = chrome_pill::hides_at_rest(ChromeWhenListAway::Hover, windows, width, fullscreen, one_row);
                    let wide = width >= reveal::NARROW;
                    // A Mac's is the window in one row and not in full screen (its menu bar hosts the lights); a Windows window hides its three buttons whatever the tabs are and whatever it is doing.
                    let want = wide && if windows { true } else { !fullscreen && one_row };
                    let what = format!("windows {windows}, {width} wide, full screen {fullscreen}, one row {one_row}");
                    assert_eq!(hides, want, "{what}");
                    assert!(!chrome_pill::hides_at_rest(ChromeWhenListAway::Always, windows, width, fullscreen, one_row), "the key says always: {what}");
                }
            }
        }
    }
    assert_eq!(reveal::NARROW, 700.0, "the narrowest window that hides its buttons, as the Mac's");
}

// ---- the window of the shell ---------------------------------------------------------------------------------------------------------------------

/// A window of the shell (`caption::wrap` draws what the caption has over the content) over a workspace of one stand-in pane, 91, with the key as `way` says.
fn a_shell(cx: &mut TestAppContext, way: ChromeWhenListAway) -> (Held, AnyWindowHandle, Entity<crate::shell::Shell>) {
    let clock = crate::widgets::step_clock_in_test();
    let guard = Held { _lock: crate::probe::lock_window(), _clock: clock };
    crate::welcome_ui::stand_in_agents(Vec::new());
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(WIDTH), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            let config = Config { chrome_when_list_away: Some(way), tabs: TabsLayout::Vertical, ..Config::default() };
            let shell = cx.new(|cx| crate::shell::Shell::new(scheme, config, session, State::default(), true, window, cx));
            let local = shell.read(cx).local();
            local.update(cx, |ws, cx| {
                ws.tabs.clear();
                ws.panes.clear();
                tab_of(ws, &[91], "main", window, cx);
            });
            shell
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, _| window.activate_window()).expect("the window is open");
    motion(cx, false);
    settle(cx);
    (guard, handle, shell)
}

/// How tall the three buttons are where they stand: as tall as the bar where the window draws them in its bar, a control where they stand in the pill.
fn button_height(seen: &BTreeMap<String, [f32; 4]>) -> Option<f32> {
    let heights: Vec<f32> = ["caption-minimize", "caption-maximize", "caption-close"].iter().filter_map(|name| seen.get(*name)).map(|at| at[3]).collect();
    let first = *heights.first()?;
    (heights.len() == 3 && heights.iter().all(|height| (height - first).abs() <= SAME)).then_some(first)
}

#[gpui_kit::test]
fn in_the_window_of_the_shell_the_bar_draws_the_buttons_unless_the_window_hides_them_and_then_the_pill_has_them_and_never_both(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let (_guard, handle, shell) = a_shell(cx, ChromeWhenListAway::Hover);
    let local = shell.read_with(cx, |shell, _| shell.local());
    // The caption's buttons are as tall as the title row (42 now, 44 before the places of the bar had a height each).
    let bar = design::top_row().title;
    // At rest the shell draws none of the three and the pill is not up.
    let seen = drawn(cx, handle);
    assert_eq!(button_height(&seen), None, "no button of the caption is drawn at rest: {:?}", keys(&seen));
    assert!(read(cx, &local, |ws| ws.sidebar.chrome.applies()), "the window hides its buttons at rest");
    // The pointer in the band brings the pill, and the buttons that are drawn are the pill's: a control high, not a bar high, in the capsule.
    point_at(cx, handle, IN_THE_BAND);
    let seen = drawn(cx, handle);
    assert!(up(cx, &local), "the pointer in the band brings the pill");
    let height = button_height(&seen).unwrap_or_else(|| panic!("the pill has the three buttons: {:?}", keys(&seen)));
    assert!((height - design::rhythm::CONTROL).abs() <= SAME && height < bar, "the buttons in the pill are a control high ({height}), not a bar ({bar}): the bar draws none of its own");
    // Away again: none at all.
    leave(cx, handle, (WIDTH, 2.0));
    pass(cx, handle, 1300);
    assert_eq!(button_height(&drawn(cx, handle)), None, "the pill is away and the bar draws none");
    // The key changed to always: the very next frame has the bar's buttons, a bar high (the shell draws them after the workspace has said it hides none, in the same frame).
    edit(cx, &local, |ws, cx| ws.apply_config(&Config { chrome_when_list_away: Some(ChromeWhenListAway::Always), ..ws.config.clone() }, cx));
    let seen = names(cx, handle);
    let height = button_height(&seen).unwrap_or_else(|| panic!("the bar draws the three buttons in the first frame after the key says always: {:?}", keys(&seen)));
    assert!((height - bar).abs() <= SAME, "the buttons of the bar are as tall as the bar: {height} against {bar}");
    // And back: the next frame has none.
    edit(cx, &local, |ws, cx| ws.apply_config(&Config { chrome_when_list_away: Some(ChromeWhenListAway::Hover), ..ws.config.clone() }, cx));
    let seen = names(cx, handle);
    assert_eq!(button_height(&seen), None, "the key says hover: the first frame after it has none: {:?}", keys(&seen));
}

#[gpui_kit::test]
fn in_the_window_of_the_shell_a_sheet_over_the_window_has_the_three_buttons_drawn_in_the_bar_though_the_window_hides_them(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let (_guard, handle, shell) = a_shell(cx, ChromeWhenListAway::Hover);
    assert_eq!(button_height(&drawn(cx, handle)), None, "no button at rest");
    handle.update(cx, |_, window, cx| shell.update(cx, |shell, cx| shell.open_welcome(window, cx))).expect("the window is open");
    let seen = names(cx, handle);
    let height = button_height(&seen).unwrap_or_else(|| panic!("the first screen is a sheet: the buttons are over it: {:?}", keys(&seen)));
    assert!((height - design::top_row().title).abs() <= SAME, "the buttons are the bar's, as tall as the title row: {height}");
}

// What the row at the top keeps clear for the buttons and the pill, what stands at its edges, and no room for the lights of a Mac, in each place: read in its own file.
mod head;

// The window with no tab, which has the same rule: read in its own file.
mod no_tab;
