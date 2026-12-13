//! The window's top buttons that show only under the pointer while the tab list is away (`chrome_when_list_away = "hover"`, design40), in a window of GPUI's test platform:
//! what is drawn at rest and what a press on the place of the buttons does then, what the band along the top brings and what keeps it, what holds it and what puts it away at
//! once, that nothing is laid out again when it comes, what a window that keeps its buttons (narrow, full screen, the list shown, the key at `always`) does, how the window's own
//! buttons are asked to be as clear as the pill, motion off and on, and the palette's command. The rule alone is `sidebar::reveal_tests`; Rex's numbers are in `rex_numbers`.
//!
//! Mended to the new fact by `build311_horizontal_project_chip` (his A914c, rule 8): the second button of the pill's capsule is the plus (`new-tab`), no longer the Sessions
//! button (the clock is drawn nowhere), and a press on its hidden place opens no tab as it opened no panel.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::spots;
use super::*;
use crate::config::{ChromeShows, ChromeWhenListAway, TabsLayout};
use crate::palette::Choice;
use crate::sidebar::reveal;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Modifiers, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, TestAppContext};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

/// The one gutter of a Mac's window (`design::GLASS_GUTTER`): the panes begin this far from the window's edge, with the pill there or not.
const GUTTER: f32 = crate::design::GLASS_GUTTER;

/// A place in the strip, one over the panes, and one beyond the strip's right edge in the strip's own height.
const IN_THE_STRIP: (f32, f32) = (40.0, 20.0);
const OVER_THE_PANES: (f32, f32) = (600.0, 400.0);

/// How many presses a press is on a place that drags the window (the head of the first pane, the room of the window's own buttons): a double one, since a plain one asks GPUI's test
/// window to move (`workspace::drag_window`: `start_window_move`), which it cannot do, and a double one asks for the title bar's double click, which it takes as nothing. Both go
/// through the same layers of the window first.
const ON_A_DRAG_PLACE: usize = 2;

/// The window lock of a test of this file, and the pin of the motion clock (as `sidebar_hide_tests::Held`): the process's flag for motion is put back when the test ends, well or not,
/// and the clock of the widgets moves only by `pass` and `settle`, so how fast the machine is changes nothing.
struct Held {
    _lock: crate::probe::WindowGuard,
    _clock: crate::widgets::TestStepClockGuard,
}

impl Drop for Held {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

type Scene = (Held, AnyWindowHandle, Entity<Workspace>);

/// A window `width` points wide with the tabs in a list, the list put away or not as `away` says, the key as `way` says, and a first tab of the panes `panes` (a second tab beside it).
fn open(cx: &mut TestAppContext, width: f32, way: ChromeWhenListAway, away: bool, panes: &[u32]) -> Scene {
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
                ws.config.tabs = TabsLayout::Vertical;
                ws.config.chrome_when_list_away = Some(way);
                ws.sidebar.away = away;
                tab_of(&mut ws, &first, "tab 0", window, cx);
                tab_of(&mut ws, &[300], "tab 1", window, cx);
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    // The window is in front and the front pane has the keyboard, as in a real window. Nothing glides unless a test asks for it.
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

/// Time passes for what eases in, and what was asked away from the window comes back.
fn settle(cx: &mut TestAppContext) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// The window drawn once.
fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// `ms` pass (of the executor's clock and of the widgets', so that what was set to wake up wakes) and the window is drawn once, as a person's screen is while they wait.
fn pass(cx: &mut TestAppContext, handle: AnyWindowHandle, ms: u64) {
    let time = Duration::from_millis(ms);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    draw(cx, handle);
}

/// What the system says about motion, as the window is told it (the flag is the process's: a test that turns it holds the window lock).
fn motion(cx: &mut TestAppContext, wanted: bool) -> bool {
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(1));
    loop {
        cx.update(|cx| {
            cx.set_reduce_motion(!wanted);
            crate::widgets::follow_the_system(cx);
        });
        if crate::widgets::moves() == wanted {
            return true;
        }
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Events through the window's real input path, and a frame after them.
fn send(cx: &mut TestAppContext, handle: AnyWindowHandle, events: Vec<PlatformInput>) {
    cx.update_window(handle, |_, window, cx| {
        for event in events {
            window.dispatch_event(event, cx);
        }
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn here(x: f32, y: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y))
}

/// The pointer is at (`x`, `y`) of the window with no button down.
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    send(cx, handle, vec![PlatformInput::MouseMove(MouseMoveEvent { position: here(x, y), pressed_button: None, modifiers: Modifiers::none() })]);
}

/// The pointer is at (`x`, `y`) with the left button down (something is being dragged or selected).
fn drag_to(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    send(cx, handle, vec![PlatformInput::MouseMove(MouseMoveEvent { position: here(x, y), pressed_button: Some(MouseButton::Left), modifiers: Modifiers::none() })]);
}

/// The pointer left the window through (`x`, `y`).
fn leave(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    send(cx, handle, vec![PlatformInput::MouseExited(MouseExitEvent { position: here(x, y), pressed_button: None, modifiers: Modifiers::none() })]);
}

/// A press and a lift of `button` at (`x`, `y`), `clicks` of them in a row.
fn press_at(cx: &mut TestAppContext, handle: AnyWindowHandle, button: MouseButton, (x, y): (f32, f32), clicks: usize) {
    let position = here(x, y);
    send(
        cx,
        handle,
        vec![
            PlatformInput::MouseDown(MouseDownEvent { button, position, modifiers: Modifiers::none(), click_count: clicks, first_mouse: false }),
            PlatformInput::MouseUp(MouseUpEvent { button, position, modifiers: Modifiers::none(), click_count: clicks }),
        ],
    );
}

/// Every control that a frame drew, with where it is (left, top, width, height).
fn names(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    spots(cx, handle, "")
}

fn middle_of(at: [f32; 4]) -> (f32, f32) {
    (at[0] + at[2] / 2.0, at[1] + at[3] / 2.0)
}

fn read<R>(cx: &mut TestAppContext, workspace: &Entity<Workspace>, f: impl FnOnce(&Workspace) -> R) -> R {
    cx.update(|cx| f(workspace.read(cx)))
}

fn edit<R>(cx: &mut TestAppContext, workspace: &Entity<Workspace>, f: impl FnOnce(&mut Workspace, &mut Context<Workspace>) -> R) -> R {
    cx.update(|cx| workspace.update(cx, f))
}

/// Whether the rule has the pill up.
fn up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.sidebar.chrome.is_up())
}

/// How far in the last frame had the pill (1 where the buttons are not hidden).
fn shown(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    read(cx, workspace, |ws| ws.sidebar.chrome.shown())
}

/// How clear the window's own buttons were last asked to be.
fn lights(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    read(cx, workspace, |ws| ws.sidebar.chrome.lights())
}

/// Where each pane is, as the last frame laid it out.
fn panes(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<(PaneId, crate::layout::Rect)> {
    read(cx, workspace, |ws| ws.layout.panes.clone())
}

/// The pill is up in the strip, in the frame that brought it, and the places of its buttons are read. (Motion is off.)
fn bring(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    point_at(cx, handle, IN_THE_STRIP);
    names(cx, handle)
}

/// The config is told a way, as `apply_config` is when the shell has saved the pick.
fn set_way(cx: &mut TestAppContext, workspace: &Entity<Workspace>, way: ChromeWhenListAway) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let config = Config { chrome_when_list_away: Some(way), ..ws.config.clone() };
            ws.apply_config(&config, cx);
        });
    });
    settle(cx);
}

// ---- at rest ------------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn at_rest_none_of_the_buttons_is_drawn_and_the_head_of_the_first_pane_keeps_the_room_of_the_pill(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    let seen = names(cx, handle);
    for name in ["side-show", "new-tab", "chrome-pill", "chrome-pill-lights", "chrome-pill-buttons", "one-row-drag"] {
        assert!(!seen.contains_key(name), "{name} is not drawn at rest: {seen:?}");
    }
    let first = panes(cx, &workspace).first().map(|(id, _)| *id).expect("a pane is laid out");
    assert!(read(cx, &workspace, |ws| ws.sidebar.chrome.applies()), "the window hides its buttons at rest");
    assert_eq!(read(cx, &workspace, |ws| ws.corner_button_count()), 0, "no button is the corner's: they are the pill's");
    // Mended to the new fact (fix390, A786): the head of the first pane used to wear no corner and keep its own padding, so the pill, when it came, lay over its mark and its name.
    // It now keeps the room that the pill will lie over (`chrome_pill::head_padding`) and still draws no button and no place that takes the window by.
    let corner = read(cx, &workspace, |ws| ws.corner_of_pane(first)).expect("the head of the first pane keeps the room of the pill");
    assert!(!corner.lights, "the window's own buttons are not drawn in the head, so no place of it takes the window by: the pill's own capsule does");
    assert_eq!(lights(cx, &workspace), 0.0, "the window's own buttons are asked to be away too");
    let said = read(cx, &workspace, |ws| ws.describe_chrome()).expect("the key says hover");
    assert!(said.contains("pill down") && said.contains("lights 0.00"), "{said}");
    assert_eq!(panes(cx, &workspace).first().map(|(_, rect)| rect.x), Some(GUTTER), "the first pane begins at the gutter, as every pane of a Mac's window does");
}

/// fix390, A786: how far from its edge the head of the first card keeps its mark while the pill can come.
#[test]
fn the_head_clears_the_pill_by_the_clearance_at_every_scale_and_never_stands_nearer_its_edge_than_its_own_padding() {
    // Scale 1: the pill ends at 148, the card is 8 in and its border is one point: the mark begins 148 + 8 from the window's edge, which is 147 inside the head.
    assert_eq!(chrome_pill::head_padding(148.0, 1.0, 14.0, 8.0, 1.0), 147.0);
    assert_eq!(8.0 + 1.0 + chrome_pill::head_padding(148.0, 1.0, 14.0, 8.0, 1.0), 148.0 + chrome_pill::HEAD_CLEARANCE);
    // At 80 percent the border of one real point is 1.25 design points, and the mark stands as far clear.
    let pad = chrome_pill::head_padding(180.0, 0.8, 14.0, 8.0, 1.0);
    assert!((8.0 + 1.0 / 0.8 + pad - (180.0 + chrome_pill::HEAD_CLEARANCE)).abs() < 1e-4, "{pad}");
}

/// Whether two boxes (left, top, width, height) share some area, by more than the rounding of a point that a box is read to.
fn cross(a: [f32; 4], b: [f32; 4]) -> bool {
    const ROUND: f32 = 1.0;
    a[0] + ROUND < b[0] + b[2] && b[0] + ROUND < a[0] + a[2] && a[1] + ROUND < b[1] + b[3] && b[1] + ROUND < a[1] + a[3]
}

/// fix390, A786: «New tab» stood under the pill (the mark and the name of the first head were covered by its capsules). While the pill CAN come, the mark and the name of the head
/// of the first card begin clear of its right edge by `HEAD_CLEARANCE`, at rest as well as with the pill up, so that nothing is covered when it comes and nothing moves.
#[gpui_kit::test]
fn the_mark_and_the_name_of_the_first_head_stand_clear_of_the_pill_at_rest_and_with_it_up(cx: &mut TestAppContext) {
    for width in [700.0, 1000.0] {
        let (_guard, handle, workspace) = open(cx, width, ChromeWhenListAway::Hover, true, &[100]);
        let shape = read(cx, &workspace, |ws| ws.chrome_shape());
        let rest = names(cx, handle);
        let raised = bring(cx, handle);
        assert!(up(cx, &workspace), "{width} points: the pointer in the strip brings the pill");
        let mut places = Vec::new();
        for (state, seen) in [("at rest", &rest), ("with the pill up", &raised)] {
            let (tile, name) = (seen["pane-head-tile-100"], seen["pane-head-name-100"]);
            let clear = shape.right + chrome_pill::HEAD_CLEARANCE;
            assert!(tile[0] >= clear - 1.0, "{width} points, {state}: the mark begins at {} and the pill ends at {} (clear of it from {clear})", tile[0], shape.right);
            assert!(name[0] >= clear - 1.0, "{width} points, {state}: the name begins at {} and the pill ends at {} (clear of it from {clear})", name[0], shape.right);
            for capsule in ["chrome-pill-lights", "chrome-pill-buttons"] {
                if let Some(capsule_at) = seen.get(capsule) {
                    assert!(!cross(*capsule_at, tile) && !cross(*capsule_at, name), "{width} points, {state}: {capsule} {capsule_at:?} lies over the mark {tile:?} or the name {name:?}");
                }
            }
            places.push((tile, name));
        }
        assert_eq!(places[0], places[1], "{width} points: nothing in the head moves when the pill comes");
    }
}

#[gpui_kit::test]
fn a_press_on_the_place_of_a_hidden_button_falls_on_the_pane_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100, 101]);
    // Where the two buttons stand when the pill is up is read once. Then the pill goes, and the second pane has the keyboard.
    let seen = bring(cx, handle);
    let (show, plus) = (middle_of(seen["side-show"]), middle_of(seen["new-tab"]));
    leave(cx, handle, (0.0, 20.0));
    pass(cx, handle, 1300);
    assert!(!up(cx, &workspace), "the pill is away");
    edit(cx, &workspace, |ws, _| ws.tabs[0].focused = 101);
    // Mended again to the new fact (build311_horizontal_project_chip, rule 8): the window has two tabs here (`tab 1` stands beside the first), so a press that opens no tab leaves the count
    // it had, not 1.
    let tabs_before = read(cx, &workspace, |ws| ws.tabs.len());
    // A press with no move before it (a touch, a script) comes while the pill is not there: the pane has it, and nothing came of a button.
    for (name, place) in [("side-show", show), ("new-tab", plus)] {
        edit(cx, &workspace, |ws, _| ws.tabs[0].focused = 101);
        leave(cx, handle, (0.0, 20.0));
        pass(cx, handle, 1300);
        press_at(cx, handle, MouseButton::Left, place, ON_A_DRAG_PLACE);
        assert!(read(cx, &workspace, |ws| ws.sidebar.away), "a press on the place of {name} did not bring the list back");
        assert_eq!(read(cx, &workspace, |ws| ws.tabs.len()), tabs_before, "nor did it open a new tab");
        assert_eq!(read(cx, &workspace, |ws| ws.tabs[0].focused), 100, "the head of the first pane under the place of {name} had the press");
    }
}

#[gpui_kit::test]
fn the_cards_do_not_move_when_the_pill_comes_or_goes(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100, 101]);
    names(cx, handle);
    let at_rest = panes(cx, &workspace);
    bring(cx, handle);
    assert!(up(cx, &workspace));
    assert_eq!(panes(cx, &workspace), at_rest, "a pill that comes lays nothing out again");
    leave(cx, handle, OVER_THE_PANES);
    pass(cx, handle, 1300);
    assert!(!up(cx, &workspace));
    assert_eq!(panes(cx, &workspace), at_rest, "nor does one that goes");
}

// ---- the strip and the pill ---------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_pointer_in_the_strip_brings_the_pill_with_its_buttons_over_the_head(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    names(cx, handle);
    let seen = bring(cx, handle);
    assert!(up(cx, &workspace) && shown(cx, &workspace) == 1.0, "motion is off: it is there in the frame of the pointer");
    for name in ["chrome-pill", "chrome-pill-buttons", "side-show", "new-tab"] {
        assert!(seen.contains_key(name), "{name} is drawn with the pill: {seen:?}");
    }
    assert_eq!(seen.contains_key("chrome-pill-lights"), cfg!(target_os = "macos"), "the room of the window's own buttons is drawn where there are such buttons");
    // The two buttons stand inside the second capsule, whose middle is the middle of the head of the first card.
    let [left, top, width, height] = seen["chrome-pill-buttons"];
    for name in ["side-show", "new-tab"] {
        let [x, y, w, h] = seen[name];
        assert!(x >= left && x + w <= left + width && y >= top && y + h <= top + height, "{name} {:?} is inside its capsule {:?}", seen[name], seen["chrome-pill-buttons"]);
    }
    let head = crate::design::pane_head().height;
    // (A probe's box is read to whole points.)
    assert!((top + height / 2.0 - (GUTTER + head / 2.0)).abs() < 1.5, "the capsule is as high as the middle of the head: {top} {height}");
    assert!(seen["side-show"][0] < seen["new-tab"][0], "the way back for the list stands first, as it did in the corner");
    assert_eq!(lights(cx, &workspace), 1.0, "the window's own buttons are as clear as the pill");
    let said = read(cx, &workspace, |ws| ws.describe_chrome()).expect("the key says hover");
    assert!(said.contains("pill up (1.00)") && said.contains("lights 1.00"), "{said}");
}

// Mended to the new fact (his A1044a-b, rule 8): the strip was 160 points wide at the top left, and the top right and the middle of the top row brought nothing; Rex's band is as wide as
// the window, so they bring it now, and what is under the band (the margin that only keeps a pill) still brings nothing.
#[gpui_kit::test]
fn only_the_band_along_the_top_brings_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    names(cx, handle);
    let zone = read(cx, &workspace, |ws| ws.chrome_zone());
    for (what, at) in [
        ("over the panes", OVER_THE_PANES),
        ("under the band, in the head's lower edge or below it", (40.0, zone.height + 2.0)),
        ("in the margin under the band, which only keeps a pill", (40.0, zone.height + reveal::ZONE_MARGIN - 1.0)),
        ("in the margin at the right end", (880.0, zone.height + 2.0)),
        ("at the top, beyond the window's right edge", (zone.width + 2.0, 5.0)),
    ] {
        point_at(cx, handle, at);
        assert!(!up(cx, &workspace), "{what} brings nothing");
    }
    // Its last point at each side brings it, and the one beyond does not.
    for (what, at) in [
        ("the corner of the window", (0.0, 0.0)),
        ("the right edge", (zone.width - 1.0, 20.0)),
        ("the foot", (40.0, zone.height - 1.0)),
        ("the top right", (880.0, 10.0)),
        ("the middle of the top row", (450.0, 20.0)),
    ] {
        leave(cx, handle, OVER_THE_PANES);
        assert!(!up(cx, &workspace), "the pointer left the window: nothing is up");
        point_at(cx, handle, at);
        assert!(up(cx, &workspace), "{what} is in the band");
    }
}

#[gpui_kit::test]
fn the_strip_reaches_the_foot_of_the_capsules_so_that_a_pointer_on_them_keeps_them(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    let seen = bring(cx, handle);
    let [_, top, _, height] = seen["chrome-pill-buttons"];
    let zone = read(cx, &workspace, |ws| ws.chrome_zone());
    assert!(zone.height + 1.0 >= top + height, "the strip ({}) reaches the foot of the capsule ({})", zone.height, top + height);
    // MENDED to the new fact: the strip is the title row, 42 points in both looks (it was the bar's 44 in the comfortable look before the places of the bar had a height each); REFERENCE.md says 42 now, and the
    // changelog's line of 0.1.0-alpha.4 is the version that had the 44.
    assert_eq!(zone.height, 42.0, "the strip is 42 points high, the title row");
    assert_eq!(zone.width, 900.0, "and as wide as the window (it was 160 points at the top left until his A1044a-b)");
    // A pointer on the capsule's last row is as much in the strip as one on its middle: the pill stays as long as it is there.
    point_at(cx, handle, (seen["new-tab"][0] + 4.0, top + height - 1.0));
    pass(cx, handle, 5000);
    assert!(up(cx, &workspace), "a pointer on the lowest edge of a capsule keeps it");
}

// Mended to the new fact (his A1044a-b, rule 8): it went 1.2 seconds after the pointer left, with a timer set for the end; Rex's top buttons wait for nothing, so it goes in the frame of
// the pointer that is past the margin, and no timer is set.
#[gpui_kit::test]
fn it_goes_the_moment_the_pointer_has_left_the_band_and_its_margin(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    names(cx, handle);
    bring(cx, handle);
    point_at(cx, handle, OVER_THE_PANES);
    assert!(!up(cx, &workspace), "a pointer that has left is enough: there is no wait");
    assert_eq!(shown(cx, &workspace), 0.0, "with motion off at once and whole");
    let seen = names(cx, handle);
    for name in ["chrome-pill", "side-show", "new-tab"] {
        assert!(!seen.contains_key(name), "{name} is not drawn once it is gone");
    }
    assert_eq!(lights(cx, &workspace), 0.0, "and the window's own buttons are away with it");
}

// Mended to the new fact (his A1044a-b, rule 8): a pointer that came back within the wait found the pill still up; with no wait it comes back through the band, and the margin under it,
// which only keeps a pill, does not bring it.
#[gpui_kit::test]
fn a_pointer_that_comes_back_brings_the_pill_again_through_the_band_and_not_through_the_margin(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    names(cx, handle);
    bring(cx, handle);
    point_at(cx, handle, OVER_THE_PANES);
    assert!(!up(cx, &workspace), "it went with the pointer");
    let height = read(cx, &workspace, |ws| ws.chrome_zone().height);
    point_at(cx, handle, (40.0, height + 6.0));
    assert!(!up(cx, &workspace), "the pointer back in the margin under the band does not bring it");
    point_at(cx, handle, IN_THE_STRIP);
    assert!(up(cx, &workspace), "the band does");
    pass(cx, handle, 1000);
    assert!(up(cx, &workspace), "and it is there for as long as the pointer is");
}

// Mended to the new fact (his A1044a-b, rule 8): the pointer that left through the top edge began the wait as one that left the strip; there is no wait, so it is gone with the pointer.
#[gpui_kit::test]
fn the_pointer_leaving_the_window_puts_it_away_too(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    names(cx, handle);
    bring(cx, handle);
    leave(cx, handle, (30.0, 0.0));
    assert!(!up(cx, &workspace), "the pointer that left through the top edge is as one that left the band: it is gone");
}

#[gpui_kit::test]
fn a_press_anywhere_but_the_strip_puts_it_away_at_once(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    names(cx, handle);
    bring(cx, handle);
    // In the strip a press stays (it is a press on a button, or on the head).
    press_at(cx, handle, MouseButton::Left, (150.0, 20.0), ON_A_DRAG_PLACE);
    assert!(up(cx, &workspace), "a press in the strip leaves it");
    // Over the panes it goes, with no wait: the person went to the work.
    press_at(cx, handle, MouseButton::Left, OVER_THE_PANES, 1);
    assert!(!up(cx, &workspace), "a press over the panes puts it away");
    assert_eq!(shown(cx, &workspace), 0.0);
}

#[gpui_kit::test]
fn nothing_brings_it_while_a_button_is_down(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    names(cx, handle);
    // A drag that ends in the strip (a selection, a divider, the window being taken) is not a pointer that came to look at the buttons.
    drag_to(cx, handle, IN_THE_STRIP);
    assert!(!up(cx, &workspace), "a button down in the strip brings nothing");
    point_at(cx, handle, IN_THE_STRIP);
    assert!(up(cx, &workspace), "and the same pointer with no button down does");
}

// Mended to the new fact (his A1044a-b, rule 8): the wait began when the menu closed; it goes when the menu closes now, if the pointer is not in the band or its margin.
#[gpui_kit::test]
fn a_menu_of_one_of_its_buttons_holds_it_and_it_goes_when_the_menu_closes(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    names(cx, handle);
    let seen = bring(cx, handle);
    // A right press on a button of the pill opens the one line `Hide this button`.
    press_at(cx, handle, MouseButton::Right, middle_of(seen["new-tab"]), 1);
    cx.run_until_parked();
    draw(cx, handle);
    assert!(read(cx, &workspace, |ws| ws.sidebar.menu.is_some()), "a right press on a button of the pill opens its menu");
    // The pointer goes to the menu, and then over the panes: the menu holds the pill for as long as it is open.
    point_at(cx, handle, OVER_THE_PANES);
    pass(cx, handle, 6000);
    assert!(up(cx, &workspace), "the menu holds the pill");
    // It closes: the pointer is far from the band, so the pill goes in the frame that sees the menu gone.
    edit(cx, &workspace, |ws, cx| {
        ws.sidebar.menu = None;
        cx.notify();
    });
    draw(cx, handle);
    assert!(!up(cx, &workspace), "the menu is shut and the pointer is away: it goes, with no wait");
}

// ---- motion -------------------------------------------------------------------------------------------------------------------------------

// Mended to the new fact (his A1044a-b, rule 8): 150 ms in, 300 ms out and a wait of 1.2 s between the pointer's going and the pill's; it is 120 ms each way now, and the way out begins in
// the frame of the pointer that left (the slide of eight points and the window's own buttons are read in `rex_numbers`).
#[gpui_kit::test]
fn with_motion_it_comes_in_a_hundred_and_twenty_milliseconds_and_goes_in_a_hundred_and_twenty(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    assert!(motion(cx, true), "motion is on");
    names(cx, handle);
    assert_eq!(shown(cx, &workspace), 0.0);
    point_at(cx, handle, IN_THE_STRIP);
    assert!(up(cx, &workspace), "the rule has it up at once");
    assert_eq!(shown(cx, &workspace), 0.0, "and the pill has not begun to come in the frame that started it");
    pass(cx, handle, 60);
    let half = shown(cx, &workspace);
    assert!(half > 0.0 && half < 1.0, "half way in 60 ms: {half}");
    assert_eq!(lights(cx, &workspace), half, "the window's own buttons are as clear as the pill, at every frame");
    pass(cx, handle, 60);
    assert_eq!(shown(cx, &workspace), 1.0, "all the way in by 120 ms, exactly");
    point_at(cx, handle, OVER_THE_PANES);
    assert!(!up(cx, &workspace), "the rule puts it away in the frame of the pointer: nothing waits");
    assert_eq!(shown(cx, &workspace), 1.0, "and it has not begun to go in that frame");
    pass(cx, handle, 60);
    let going = shown(cx, &workspace);
    assert!(going > 0.0 && going < 1.0, "on its way out 60 ms after: {going}");
    assert!(read(cx, &workspace, |ws| ws.describe_chrome()).is_some_and(|said| said.contains("pill down")));
    pass(cx, handle, 60);
    assert_eq!(shown(cx, &workspace), 0.0, "all the way out by 120 ms, exactly");
    assert_eq!(lights(cx, &workspace), 0.0);
    assert!(!names(cx, handle).contains_key("chrome-pill"), "nothing is drawn of it");
}

// Mended to the new fact (his A1044a-b, rule 8): it still waited its time with motion off, because the wait was the rule's and not the glide's; there is no wait, so it hides at once.
#[gpui_kit::test]
fn with_motion_off_it_shows_and_hides_at_once(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    assert!(motion(cx, false), "motion is off");
    names(cx, handle);
    point_at(cx, handle, IN_THE_STRIP);
    assert_eq!(shown(cx, &workspace), 1.0, "it is whole in the first frame: nothing glides");
    assert_eq!(lights(cx, &workspace), 1.0);
    point_at(cx, handle, OVER_THE_PANES);
    assert_eq!(shown(cx, &workspace), 0.0, "and it is gone in the frame of the pointer, with nothing in between");
    assert_eq!(lights(cx, &workspace), 0.0);
}

#[gpui_kit::test]
fn a_list_put_away_under_the_pointer_in_the_strip_leaves_the_buttons_where_they_were(cx: &mut TestAppContext) {
    // The list is shown: the corner has no pill, and the list's own title row is the row that `hover` conceals at rest (MENDED to the new fact, `chrome`: it was never hidden since his A1283i).
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, false, &[100]);
    assert!(motion(cx, true), "motion is on");
    names(cx, handle);
    assert!(read(cx, &workspace, |ws| ws.list_head_concealed(900.0)), "the list is shown: the corner has no pill to hide, and the list's own row is what hover conceals");
    assert!(!names(cx, handle).contains_key("chrome-pill"), "and no pill is drawn for it");
    // The row is brought as a person brings it before pressing the list's button: from the gutter along the window's edge, and it comes in whole while the pointer goes down to the button. Below
    // the gutter the pointer is over the list's rows, and the row that is away at rest does not come for it.
    point_at(cx, handle, (40.0, GUTTER / 2.0));
    pass(cx, handle, 130);
    point_at(cx, handle, IN_THE_STRIP);
    assert!(up(cx, &workspace) && shown(cx, &workspace) == 1.0, "the row is up and whole under the pointer while the list is shown");
    // The list is put away: the pill is up in the first frame, with nothing that glides, because the buttons were under the pointer.
    edit(cx, &workspace, |ws, cx| {
        ws.sidebar.away = true;
        cx.notify();
    });
    draw(cx, handle);
    let (is_up, whole) = (up(cx, &workspace), shown(cx, &workspace));
    assert!(is_up && whole == 1.0, "up and whole in the first frame: up {is_up}, shown {whole}");
    // The pointer then goes: the pill goes as it should, with a glide.
    point_at(cx, handle, OVER_THE_PANES);
    pass(cx, handle, 130);
    assert!(!up(cx, &workspace));
    assert_eq!(shown(cx, &workspace), 0.0, "and the glide is over in 120 ms");
}

// ---- the places where it does not hide ---------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_buttons_stay_drawn_in_a_window_that_is_narrow_or_in_full_screen(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 690.0, ChromeWhenListAway::Hover, true, &[100]);
    let seen = names(cx, handle);
    assert!(seen.contains_key("side-show") && seen.contains_key("new-tab"), "under {} points the corner is drawn as it always was: {seen:?}", reveal::NARROW);
    assert!(!read(cx, &workspace, |ws| ws.sidebar.chrome.applies()));
    assert_eq!(lights(cx, &workspace), 1.0, "and the window's own buttons are as they were");
    assert!(read(cx, &workspace, |ws| ws.describe_chrome()).is_some_and(|said| said.contains("the buttons are shown")));
    // The window is made wide enough: they go.
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(900.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
    let seen = names(cx, handle);
    assert!(!seen.contains_key("side-show") && !seen.contains_key("new-tab"), "at 900 points they are away");
    // Full screen has no window buttons to hide, and the corner it never had room for: the buttons are drawn.
    cx.update_window(handle, |_, window, _| window.toggle_fullscreen()).expect("the window is open");
    settle(cx);
    let seen = names(cx, handle);
    assert!(seen.contains_key("side-show") && seen.contains_key("new-tab"), "in full screen they are drawn: {seen:?}");
    assert!(!read(cx, &workspace, |ws| ws.sidebar.chrome.applies()));
    cx.update_window(handle, |_, window, _| window.toggle_fullscreen()).expect("the window is open");
    settle(cx);
    assert!(!names(cx, handle).contains_key("side-show"), "and away again when the window is out of full screen");
}

// A window with the list shown hides nothing, and since his A1283i neither does the list's own title row (it was hidden at rest by his A1065a): no pill comes, whatever the pointer does, and the
// corner's rule is not asked.
#[gpui_kit::test]
fn with_the_list_shown_the_strip_brings_no_pill_because_the_buttons_come_where_they_stand(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, false, &[100]);
    let seen = names(cx, handle);
    assert!(!seen.contains_key("chrome-pill") && !seen.contains_key("chrome-pill-buttons"), "no pill with the list shown");
    point_at(cx, handle, IN_THE_STRIP);
    assert!(!up(cx, &workspace) && !names(cx, handle).contains_key("chrome-pill"), "the strip brings no pill: the list's own row has its buttons");
}

#[gpui_kit::test]
fn with_the_key_at_always_the_corner_is_as_it_was_and_no_pill_comes(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Always, true, &[100]);
    let seen = names(cx, handle);
    assert!(seen.contains_key("side-show") && seen.contains_key("new-tab"), "the corner is as it was: {seen:?}");
    point_at(cx, handle, IN_THE_STRIP);
    assert!(!names(cx, handle).contains_key("chrome-pill"), "and no pill comes");
    assert!(read(cx, &workspace, |ws| ws.describe_chrome()).is_none(), "nothing is said of a way that is not on");
    assert_eq!(lights(cx, &workspace), 1.0);
}

#[gpui_kit::test]
fn the_list_comes_back_from_the_pill_and_the_buttons_are_the_corner_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    names(cx, handle);
    let seen = bring(cx, handle);
    press_at(cx, handle, MouseButton::Left, middle_of(seen["side-show"]), ON_A_DRAG_PLACE);
    settle(cx);
    draw(cx, handle);
    assert!(!read(cx, &workspace, |ws| ws.sidebar.away), "the way back for the list brought it back");
    assert!(read(cx, &workspace, |ws| ws.list_head_concealed(900.0)), "a window with its list shown has no pill: its title row is the row that hover conceals (MENDED to the new fact, `chrome`)");
    // The pointer is still in the strip where the pill's button was pressed, and the list's row is whole in the first frame: the buttons do not blink (b3172).
    assert_eq!(lights(cx, &workspace), 1.0, "and its own buttons are clear");
    assert!(!names(cx, handle).contains_key("chrome-pill"));
}

#[gpui_kit::test]
fn the_key_changed_to_always_gives_the_corner_back_with_the_pill_up(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    names(cx, handle);
    bring(cx, handle);
    assert!(up(cx, &workspace));
    set_way(cx, &workspace, ChromeWhenListAway::Always);
    let seen = names(cx, handle);
    assert!(!seen.contains_key("chrome-pill") && !seen.contains_key("chrome-pill-buttons"), "no pill: {seen:?}");
    assert!(seen.contains_key("side-show") && seen.contains_key("new-tab"), "the buttons are the corner of the head again: {seen:?}");
    assert!(!up(cx, &workspace) && !read(cx, &workspace, |ws| ws.sidebar.chrome.applies()), "what the pill had is let go");
    assert_eq!(lights(cx, &workspace), 1.0);
    // And to hover again: they go to the pill, away at rest.
    set_way(cx, &workspace, ChromeWhenListAway::Hover);
    leave(cx, handle, OVER_THE_PANES);
    let seen = names(cx, handle);
    assert!(!seen.contains_key("side-show") && !seen.contains_key("new-tab"), "away again: {seen:?}");
}

// ---- the palette --------------------------------------------------------------------------------------------------------------------------

/// What the palette of the window lists for the command now: its title, where it is offered.
fn offered(cx: &mut TestAppContext, workspace: &Entity<Workspace>, command: Command) -> Option<String> {
    cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().find(|entry| entry.choice == Choice::Command(command)).map(|entry| entry.title.clone()))
}

/// What the window asks of its shell from now on: the settings that came out of it.
fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Rc<RefCell<Vec<Pick>>> {
    let picks: Rc<RefCell<Vec<Pick>>> = Rc::default();
    let log = picks.clone();
    cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) | WorkspaceEvent::RailPick(pick) = event {
                log.borrow_mut().push(pick.clone());
            }
        })
        .detach();
    });
    picks
}

/// The window's top row says `way` from now on, in the new key's words.
fn set_toolbar(cx: &mut TestAppContext, workspace: &Entity<Workspace>, way: ChromeShows) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let config = Config { chrome: Some(way), ..ws.config.clone() };
            ws.apply_config(&config, cx);
        });
    });
    settle(cx);
}

#[gpui_kit::test]
fn the_other_two_ways_are_offered_with_their_own_titles_and_each_writes_the_one_key(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Always, true, &[100]);
    assert_eq!(offered(cx, &workspace, Command::ToolbarOnHover).as_deref(), Some("Show the toolbar on hover"), "with the row at always the first way to go is hover");
    assert_eq!(offered(cx, &workspace, Command::ToolbarHidden).as_deref(), Some("Hide the toolbar"), "and the other is hidden");
    assert_eq!(offered(cx, &workspace, Command::ToolbarAlways), None, "the way the row has is not offered");
    assert_eq!(offered(cx, &workspace, Command::RevealToolbar), None, "nothing is away, so there is nothing to reveal");
    let picks = listen(cx, &workspace);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::ToolbarOnHover, window, cx))).expect("the window is open");
    assert_eq!(*picks.borrow(), [Pick::Chrome(ChromeShows::Hover)], "one word for the file, and the layout of the tabs is not touched");
    set_toolbar(cx, &workspace, ChromeShows::Hover);
    assert_eq!(offered(cx, &workspace, Command::ToolbarOnHover), None);
    assert_eq!(offered(cx, &workspace, Command::ToolbarAlways).as_deref(), Some("Always show the toolbar"), "with hover on, the way back is always");
    picks.borrow_mut().clear();
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::ToolbarHidden, window, cx))).expect("the window is open");
    assert_eq!(*picks.borrow(), [Pick::Chrome(ChromeShows::Hidden)]);
    picks.borrow_mut().clear();
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::ToolbarAlways, window, cx))).expect("the window is open");
    assert_eq!(*picks.borrow(), [Pick::Chrome(ChromeShows::Always)]);
    // The toolbar has one word in every layout: with the tabs along the top the ways are offered all the same.
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let config = Config { tabs: TabsLayout::Horizontal, ..ws.config.clone() };
            ws.apply_config(&config, cx);
        });
    });
    settle(cx);
    assert!(offered(cx, &workspace, Command::ToolbarOnHover).is_some() || offered(cx, &workspace, Command::ToolbarAlways).is_some(), "the commands are offered with the tabs along the top too");
}

#[gpui_kit::test]
fn with_the_row_hidden_the_pointer_brings_nothing_and_reveal_toolbar_brings_it_for_a_moment(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    set_toolbar(cx, &workspace, ChromeShows::Hidden);
    names(cx, handle);
    point_at(cx, handle, IN_THE_STRIP);
    assert!(!up(cx, &workspace), "a row that is hidden is not brought by the pointer at the top");
    assert_eq!(offered(cx, &workspace, Command::RevealToolbar).as_deref(), Some("Reveal toolbar"), "and the palette offers to bring it while it is away");
    leave(cx, handle, OVER_THE_PANES);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::RevealToolbar, window, cx))).expect("the window is open");
    draw(cx, handle);
    assert!(up(cx, &workspace), "the command brings the row");
    assert!(read(cx, &workspace, |ws| ws.bar_glance_holds()), "and holds it for a moment, as the glance at the bar does");
}

/// The system lays its buttons out afresh when they are shown again and puts them at its own place, high in the pill's capsule (A862): the place the window last gave them must be
/// unknown then, so that the same frame's `put_the_lights` tells the platform once more. No window: the state alone.
#[test]
fn the_buttons_shown_again_are_put_where_they_belong_once_more() {
    let mut state = super::sidebar::SidebarState::new(None, false);
    let middle = 22.0;
    let thick = state.one_row.lights_thick.get();
    assert!(!state.one_row.lights_need_placing(state.one_row.lights.get(), thick), "at rest the place is known and nothing is asked");
    assert!(state.note_lights(0.0), "away");
    state.one_row.lights.set(middle);
    assert!(!state.one_row.lights_need_placing(middle, thick), "hidden buttons are not asked for their place");
    assert!(state.note_lights(0.5), "part way in");
    assert!(state.one_row.lights_need_placing(middle, thick), "shown again: the place is asked for once more, though the middle has not moved");
    state.one_row.lights.set(middle);
    assert!(!state.note_lights(0.5), "the same clearness changes nothing");
    assert!(!state.one_row.lights_need_placing(middle, thick));
    assert!(state.note_lights(1.0), "all the way in");
    assert!(state.one_row.lights_need_placing(middle, thick), "and on the last frame of the glide too");
    state.one_row.lights.set(middle);
    assert!(state.one_row.lights_need_placing(middle, thick + 8.0), "the capsule behind them is part of the place: a thicker one puts the first button further in");
}

/// fix422, A865 (his picture of the window with the pill up, at 2x): the system draws its three buttons 14 points across on a pitch of 23, and the numbers took 12 and 20, so the circles stood
/// a point below the middle of their capsule, 7 points from its left edge and 1 from its right (the green one touched it). The place and the capsule are made for the size the system says, and
/// the buttons are centred in the capsule both ways at any size. No window: the function that both the first placing and every later one take. Red while the top was the middle less
/// six and the capsule a constant 70 wide.
#[test]
fn lights_are_centred_in_their_capsule_both_ways_by_the_size_the_system_draws_them() {
    use crate::sidebar::reveal::LightsSize;
    // The usual size (12 on 20: the top is the middle less six, as it always was) and the one of this Mac (14 on 23: less seven). Mended to the new fact (the capsule-size pack, rule 8): the
    // capsule's width (68 and 76, a number of the look) is not pinned any more but made from the rule that it is two pitches and its thickness, and the room before the first button is `pad`.
    for (diameter, pitch, above) in [(12.0, 20.0, 6.0), (14.0, 23.0, 7.0)] {
        for middle in [22.0, 27.0, 33.5] {
            let size = LightsSize::square(diameter, pitch);
            let (first, top, capsule) = lights_fit(middle, size);
            let what = format!("buttons of {diameter} on {pitch} in a row whose middle is {middle}");
            // Down the capsule: the system puts a button's centre half its height below the top it is told.
            assert!((top + diameter / 2.0 - middle).abs() < 0.01, "{what}: their centre is {} down and the capsule's middle {middle}", top + diameter / 2.0);
            assert_eq!((top, capsule), (middle - above, 2.0 * pitch + reveal::CAPSULE), "{what}");
            // Along it: from the first one's left edge, two pitches and a diameter reach the last one's right edge, and the room before the first is the room after the last.
            let (before, after) = (first - reveal::EDGE, reveal::EDGE + capsule - (first + 2.0 * pitch + diameter));
            assert!((before - after).abs() < 0.01, "{what}: {before} points of room before the first button and {after} after the last");
            assert_eq!((first, before), (reveal::EDGE + size.pad(), size.pad()), "{what}");
        }
    }
}

/// A1142 (his picture of the pill at 2x, beside Rex's): the circles stood a point BELOW the middle of their capsule, 11 points of room above them and 9 below. The classic buttons have a frame 14
/// across and 16 high (the circle in it is 12), and GPUI puts a button's centre half its frame's HEIGHT below the top it is told, so a top made from half the width, the middle less seven, put the
/// centre at the middle plus one. Down the capsule the place is made from the height and along it the room from the width. No window: the function that both the first placing and every later one
/// take. Red while `lights_fit` halved the width.
#[test]
fn lights_whose_frame_is_higher_than_it_is_wide_are_centred_down_their_capsule_by_the_height() {
    use crate::sidebar::reveal::LightsSize;
    let size = LightsSize { diameter: 14.0, height: 16.0, pitch: 20.0 };
    for middle in [22.0, 27.0, 33.5] {
        let (first, top, capsule) = lights_fit(middle, size);
        let centre = top + size.height / 2.0;
        assert!((centre - middle).abs() < 0.01, "a row whose middle is {middle}: the buttons' centre is {centre} down");
        // Along the capsule nothing changes: the width and the pitch say where the last button ends, and the room before the first is the room after the last.
        let (before, after) = (first - reveal::EDGE, reveal::EDGE + capsule - (first + 2.0 * size.pitch + size.diameter));
        assert!((before - after).abs() < 0.01, "{before} points of room before the first button and {after} after the last");
    }
}

/// fix422: the room of the window's own buttons is as wide as the buttons need, whatever size the window has read the system's to be (the test platform has none to ask, so it keeps the usual one),
/// and the corner's buttons stand where they stand at rest (the band that brings the pill is the window's whole width, and so reaches past both). On a window of another system there is no room
/// of the window's own buttons at all.
#[gpui_kit::test]
fn the_pill_is_made_for_the_size_the_system_draws_the_windows_buttons(cx: &mut TestAppContext) {
    use crate::sidebar::reveal::LightsSize;
    let (_guard, _handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    let usual = read(cx, &workspace, |ws| ws.chrome_shape());
    edit(cx, &workspace, |ws, _| ws.sidebar.one_row.lights_size.set(Some(LightsSize::square(14.0, 23.0))));
    let drawn = read(cx, &workspace, |ws| ws.chrome_shape());
    if cfg!(target_os = "macos") {
        let scale = crate::scale::factor();
        let (usual_lights, drawn_lights) = (usual.lights.expect("a Mac's window has its own buttons"), drawn.lights.expect("a Mac's window has its own buttons"));
        // Mended to the new fact (the capsule-size pack, rule 8): the widths were pinned as 68 and 76; the capsule is two pitches and its thickness now (66 and 72), so it grows by two pitches' difference.
        let (usual_width, drawn_width) = (2.0 * 20.0 + reveal::CAPSULE, 2.0 * 23.0 + reveal::CAPSULE);
        assert!((usual_lights.1 * scale - usual_width).abs() < 0.01 && (drawn_lights.1 * scale - drawn_width).abs() < 0.01, "two pitches and the thickness for the usual size and for 14 on 23: {usual_lights:?} {drawn_lights:?}");
        assert_eq!(usual_lights.0, drawn_lights.0, "the capsule begins where it did");
        // Mended to the new fact (b4484, rule 8): the pill has no capsules, and its buttons stand where the corner puts them at rest, after the room of the window's buttons whatever the system draws those at, so the
        // size of the system's buttons moves nothing of them.
        assert_eq!(usual.buttons, drawn.buttons, "the corner's buttons stand where they did");
        assert_eq!(usual.right, drawn.right, "and the pill ends where it did: the head keeps the same room clear");
        // Mended to the new fact (his A1044a-b, rule 8): the strip was as wide as the pill and a margin; the band is the window's width now, which reaches the pill and a margin and more.
        let band = read(cx, &workspace, |ws| ws.chrome_zone()).width;
        assert_eq!(band, 900.0, "the band is as wide as the window");
        assert!(band >= drawn.right + reveal::ZONE_MARGIN, "and so reaches what the pill reaches and a margin");
    } else {
        assert!(usual.lights.is_none() && drawn.lights.is_none(), "a window that is not a Mac's has no buttons of its own to make a capsule for");
    }
}

// The same pill in a window of Windows, at the top RIGHT corner, for the three buttons of its caption (`caption/pill.rs`): read in its own file.
mod right_pill;

// Rex's numbers for the pill (his A1044a-b, rule 18): it goes the moment the pointer is past the margin, the band is the window's width, 120 ms and eight points: read in its own file.
mod rex_numbers;

// The scrim under the pill that comes over the panes (b3303): read in its own file.
mod scrim;

// The room that the top row gives back while it is concealed, and the pointer that brings it: read in its own file.
mod top_room;
