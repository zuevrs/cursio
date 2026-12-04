//! The stack of the tab list stands at the window's top and the title row comes OVER it (his A1234c, 2026-12-03, about the chip of the projects: «когда я пытаюсь на него навести - постоянно
//! вылезает светофор и он уплывает»; his A1117 of 2026-11-26 had the stack go down with the row, and the chip ran away from the pointer that came for it), in a window of GPUI's test platform
//! with motion on and the clock stepped by hand.
//!
//! With `chrome_when_list_away = "hover"` and the list shown at the left edge (wide enough, not in full screen) the list's own first row is away at rest, and with it goes the room it kept: the
//! stack (the chip of the projects, the rows of the tabs and the foot's rows under them) begins where the window's top is, as Rex's does (his A1065a). The row of buttons is laid over it. It is
//! brought by the very top of the window alone, after the pointer has stayed there a moment, and by nothing else: a pointer that comes to the chip brings nothing, and nothing under the row moves
//! while it comes, stays or goes. It is kept by the band under the strip and held by a press, a drag and a menu, and goes a moment after the pointer has left. `always` keeps the reserved row.
//!
//! Nothing here says how tall the row is or how far the stack stands from the top: only that it is higher at rest than where `always` keeps it, that it is at that very place with the row in
//! and in every frame between, and what brings, keeps and holds the row (rule 8: no pin of a size).

use super::popover_kit::spots;
use super::sidebar_hide_tests::{draw, here, motion, open_with, pass, point_at, press_at, send, settle, Scene};
use super::*;
use crate::config::{ChromeWhenListAway, TabsHide, TabsLayout};
use gpui_kit::{AnyWindowHandle, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, TestAppContext};

/// A place in the very top strip of the window, over the corner of the list: where a pointer that stays brings the row.
const IN_THE_STRIP: (f32, f32) = (40.0, 3.0);

/// A place on the panes, well clear of the strip and the margin under it.
const ON_THE_PANES: (f32, f32) = (700.0, 400.0);

/// A place on the rows of the list, well under the strip and the margin.
const ON_A_ROW: (f32, f32) = (100.0, 300.0);

/// A frame every 16 ms.
const FRAME: u64 = 16;

/// How long the pointer stays in the strip before the row begins to come, and how long it is out of the row's reach before the row begins to go, and the glide of either (`reveal::Wait`,
/// `design::motion::CHROME_IN`): the tests pass each of them whole and a frame more.
const WAIT_IN: u64 = 200;
const WAIT_OUT: u64 = 400;
const GLIDE: u64 = 120;

/// A window `width` points wide, the tabs in the list that is shown, the buttons as `buttons` says; motion is on.
fn scene(cx: &mut TestAppContext, width: f32, buttons: ChromeWhenListAway) -> Scene {
    let scene = open_with(cx, width, 2, |config| {
        config.tabs = TabsLayout::Vertical;
        config.tabs_hide = TabsHide::Never;
        config.chrome_when_list_away = Some(buttons);
    });
    assert!(motion(cx, true), "motion is on");
    draw(cx, scene.1);
    scene
}

/// Where the stack of the list begins: the top of the scroll area of its rows, under the chip of the projects.
fn stack_top(cx: &mut TestAppContext, handle: AnyWindowHandle) -> f32 {
    spots(cx, handle, "side-");
    crate::probe::drawn_of("side-list").map(|(_, y, ..)| y).unwrap_or_else(|| panic!("the list's rows are drawn; seen:\n{}", crate::probe::all()))
}

/// Where the chip of the projects stands, as the last frame drew it: left, top, width and height.
fn chip(cx: &mut TestAppContext, handle: AnyWindowHandle) -> [f32; 4] {
    spots(cx, handle, "strip-scope");
    crate::probe::drawn_of("strip-scope-chip").map(|(x, y, w, h, ..)| [x, y, w, h]).unwrap_or_else(|| panic!("the list's head has the chip of the projects; seen:\n{}", crate::probe::all()))
}

/// How far in the list's buttons were in the last frame, 0 to 1.
fn buttons_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    cx.update(|cx| workspace.read(cx).sidebar.chrome.head_shown()).expect("the window hides the row of the list on hover")
}

/// Where the stack stands when the row is kept (`always`), in a window as wide: the place that is reserved for the row.
fn kept(cx: &mut TestAppContext, width: f32) -> f32 {
    let (_guard, handle, _workspace) = scene(cx, width, ChromeWhenListAway::Always);
    settle(cx);
    draw(cx, handle);
    stack_top(cx, handle)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.5
}

/// The pointer comes to the very top and stays: the wait is out in the first frame after the time of it, and the glide is over in the second.
fn to_the_strip(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    point_at(cx, handle, IN_THE_STRIP.0, IN_THE_STRIP.1);
    pass(cx, handle, WAIT_IN + FRAME);
    pass(cx, handle, 2 * GLIDE);
}

/// The pointer goes to the panes and stays: the same two frames, the other way.
fn to_the_panes(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    point_at(cx, handle, ON_THE_PANES.0, ON_THE_PANES.1);
    pass(cx, handle, WAIT_OUT + FRAME);
    pass(cx, handle, 2 * GLIDE);
}

#[gpui_kit::test]
fn on_hover_the_stack_stands_above_the_kept_row_at_rest_and_the_row_that_comes_over_it_moves_nothing_under_it(cx: &mut TestAppContext) {
    let reserved = kept(cx, 1000.0);
    let (_guard, handle, workspace) = scene(cx, 1000.0, ChromeWhenListAway::Hover);
    settle(cx);
    draw(cx, handle);
    let rest = stack_top(cx, handle);
    assert!(rest < reserved, "at rest the list has no empty first row: the stack begins at {rest}, where the kept row has it at {reserved}");
    assert!(rest >= 0.0, "and not above the window: {rest}");
    to_the_strip(cx, handle);
    assert_eq!(buttons_in(cx, &workspace), 1.0, "the pointer that stayed in the strip has the row all the way in");
    assert!(near(stack_top(cx, handle), rest), "and the stack is where it rested, the row lies over it: {} and {rest}", stack_top(cx, handle));
    to_the_panes(cx, handle);
    assert_eq!(buttons_in(cx, &workspace), 0.0, "the pointer is gone and the row with it");
    assert!(near(stack_top(cx, handle), rest), "and the stack is where it rested");
}

/// His A1234c, the one test of it: the chip of the projects stands at the very place where it stood at rest in every frame of the row coming, standing and going, and the row does come, in a move.
#[gpui_kit::test]
fn the_chip_of_the_projects_stays_where_it_is_in_every_frame_while_the_row_comes_stays_and_goes(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1000.0, ChromeWhenListAway::Hover);
    settle(cx);
    draw(cx, handle);
    let at_rest = chip(cx, handle);
    let (mut came, mut part_way) = (false, false);
    for (label, to) in [("comes", IN_THE_STRIP), ("goes", ON_THE_PANES)] {
        point_at(cx, handle, to.0, to.1);
        for k in 0..60 {
            let now = chip(cx, handle);
            assert!(
                near(now[0], at_rest[0]) && near(now[1], at_rest[1]),
                "the row {label}: {} ms after the pointer the chip is at {now:?}, where it stood at rest {at_rest:?}",
                k * FRAME
            );
            let share = buttons_in(cx, &workspace);
            came |= share >= 1.0;
            part_way |= share > 0.05 && share < 0.95;
            pass(cx, handle, FRAME);
        }
    }
    assert!(came && part_way, "the row came all the way and in a move, not in a jump (all in: {came}, seen part way: {part_way})");
    assert_eq!(buttons_in(cx, &workspace), 0.0, "and it went");
}

/// The pointer that comes to the chip is going for the chip: it brings nothing, however long it stays, and the press on the chip is the chip's.
#[gpui_kit::test]
fn a_pointer_that_comes_to_the_chip_brings_no_row_and_the_press_is_the_chips(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1000.0, ChromeWhenListAway::Hover);
    settle(cx);
    draw(cx, handle);
    let at_rest = chip(cx, handle);
    let (x, y) = (at_rest[0] + at_rest[2] / 2.0, at_rest[1] + at_rest[3] / 2.0);
    point_at(cx, handle, x, y);
    for _ in 0..30 {
        pass(cx, handle, 4 * FRAME);
        assert_eq!(buttons_in(cx, &workspace), 0.0, "the pointer rests on the chip at ({x}, {y}) and the row stays away");
    }
    assert!(near(chip(cx, handle)[1], at_rest[1]), "and the chip stays where it was");
    assert!(!cx.update(|cx| workspace.read(cx).sidebar.menu.is_some()), "no menu is open yet");
    press_at(cx, handle, x, y, 1);
    settle(cx);
    draw(cx, handle);
    assert!(cx.update(|cx| workspace.read(cx).sidebar.menu.is_some()), "the press went to the chip: its menu is open");
}

/// With the row over the chip the chip still takes a press where no button of the row is: the row's own place to take the window is the strip at the very top, not the whole of it.
#[gpui_kit::test]
fn the_chip_under_the_row_still_takes_its_press_where_no_button_of_the_row_stands(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1000.0, ChromeWhenListAway::Hover);
    settle(cx);
    draw(cx, handle);
    let at_rest = chip(cx, handle);
    to_the_strip(cx, handle);
    assert_eq!(buttons_in(cx, &workspace), 1.0, "the row is in");
    let seen = spots(cx, handle, "side-");
    let hide = *seen.get("side-hide").unwrap_or_else(|| panic!("the row's button that puts the list away is drawn: {:?}", seen.keys().collect::<Vec<_>>()));
    let (x, y) = (at_rest[0] + 6.0, at_rest[1] + at_rest[3] / 2.0);
    assert!(x < hide[0], "the left end of the chip, {x}, is before the row's first button, {hide:?}, so that a press there is on the chip and on no button");
    press_at(cx, handle, x, y, 1);
    settle(cx);
    draw(cx, handle);
    assert!(cx.update(|cx| workspace.read(cx).sidebar.menu.is_some()), "the press at ({x}, {y}) went to the chip under the row and opened its menu");
}

/// The wait (`reveal::Wait`): a pointer that only crosses the strip brings nothing, one that stays brings the row after a fifth of a second, one that slips out and in keeps it, and one that is gone
/// drops it after two fifths of a second.
#[gpui_kit::test]
fn the_row_waits_for_the_pointer_that_stays_and_for_the_one_that_leaves(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1000.0, ChromeWhenListAway::Hover);
    settle(cx);
    draw(cx, handle);
    // Across the strip in 100 ms: nothing comes.
    point_at(cx, handle, IN_THE_STRIP.0, IN_THE_STRIP.1);
    pass(cx, handle, 100);
    point_at(cx, handle, ON_THE_PANES.0, ON_THE_PANES.1);
    pass(cx, handle, 1000);
    assert_eq!(buttons_in(cx, &workspace), 0.0, "the pointer crossed the top in 100 ms and nothing came");
    // Staying: not before the wait is out, and then in a move.
    point_at(cx, handle, IN_THE_STRIP.0, IN_THE_STRIP.1);
    pass(cx, handle, 100);
    assert_eq!(buttons_in(cx, &workspace), 0.0, "100 ms: the wait is not out");
    pass(cx, handle, 150);
    pass(cx, handle, GLIDE / 2);
    let part = buttons_in(cx, &workspace);
    assert!(part > 0.0 && part < 1.0, "the wait is out and the row is coming in: {part}");
    pass(cx, handle, 2 * GLIDE);
    assert_eq!(buttons_in(cx, &workspace), 1.0);
    // Out of the reach and back before the wait is out: the row stayed.
    point_at(cx, handle, ON_THE_PANES.0, ON_THE_PANES.1);
    pass(cx, handle, 300);
    assert_eq!(buttons_in(cx, &workspace), 1.0, "300 ms out of reach: the row is still in");
    point_at(cx, handle, IN_THE_STRIP.0, IN_THE_STRIP.1);
    pass(cx, handle, 500);
    assert_eq!(buttons_in(cx, &workspace), 1.0, "the pointer came back in time and the row never went");
    // Out of reach for good: it goes after the wait, in a move.
    point_at(cx, handle, ON_THE_PANES.0, ON_THE_PANES.1);
    pass(cx, handle, WAIT_OUT + FRAME);
    pass(cx, handle, GLIDE / 2);
    let going = buttons_in(cx, &workspace);
    assert!(going > 0.0 && going < 1.0, "the wait is out and the row is going: {going}");
    pass(cx, handle, 2 * GLIDE);
    assert_eq!(buttons_in(cx, &workspace), 0.0);
}

/// A press that is under way keeps the row where it is: the buttons never go from a pointer that is working on a row. The press is let go and the pointer moves, and then it goes.
#[gpui_kit::test]
fn a_press_in_progress_holds_the_row_and_the_end_of_it_lets_it_go(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1000.0, ChromeWhenListAway::Hover);
    settle(cx);
    draw(cx, handle);
    to_the_strip(cx, handle);
    assert_eq!(buttons_in(cx, &workspace), 1.0, "the pointer in the strip has the row in");
    let button = |position: (f32, f32), pressed: Option<MouseButton>| {
        PlatformInput::MouseMove(MouseMoveEvent { position: here(position.0, position.1), pressed_button: pressed, modifiers: Modifiers::none() })
    };
    // The press goes down on a row, at once and far from the strip: the row stays.
    send(
        cx,
        handle,
        vec![PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position: here(ON_A_ROW.0, ON_A_ROW.1), modifiers: Modifiers::none(), click_count: 1, first_mouse: false })],
    );
    pass(cx, handle, 2 * WAIT_OUT);
    assert_eq!(buttons_in(cx, &workspace), 1.0, "a press on a row does not take the row away");
    // It is dragged a little with the button down: the row stays.
    send(cx, handle, vec![button((ON_A_ROW.0 + 30.0, ON_A_ROW.1 + 30.0), Some(MouseButton::Left))]);
    pass(cx, handle, 2 * WAIT_OUT);
    assert_eq!(buttons_in(cx, &workspace), 1.0, "a drag from a row does not take it away");
    // The button is let go and the pointer moves with no button down: now nothing holds it, and it goes.
    send(
        cx,
        handle,
        vec![PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: here(ON_A_ROW.0 + 30.0, ON_A_ROW.1 + 30.0), modifiers: Modifiers::none(), click_count: 1 })],
    );
    send(cx, handle, vec![button((ON_A_ROW.0 + 31.0, ON_A_ROW.1 + 30.0), None)]);
    pass(cx, handle, WAIT_OUT + FRAME);
    pass(cx, handle, 2 * GLIDE);
    assert_eq!(buttons_in(cx, &workspace), 0.0, "the press is over and the pointer is on the rows: the row goes");
}

/// A menu of the list holds the row where it is, as a menu holds the pill: the buttons that the pointer worked with do not go while the menu is open, and go once it is shut and the pointer is
/// far from the top.
#[gpui_kit::test]
fn a_menu_of_a_row_holds_the_row_until_it_is_shut(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1000.0, ChromeWhenListAway::Hover);
    settle(cx);
    draw(cx, handle);
    to_the_strip(cx, handle);
    assert_eq!(buttons_in(cx, &workspace), 1.0, "the pointer in the strip has the row in");
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let tab = ws.tabs[0].id;
            ws.open_tab_menu(tab, gpui_kit::point(gpui_kit::px(120.0), gpui_kit::px(120.0)), window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
    draw(cx, handle);
    assert!(cx.update(|cx| workspace.read(cx).sidebar.menu.is_some()), "the menu of the row is open");
    // The pointer goes over the panes: the menu holds the row for as long as it is open.
    to_the_panes(cx, handle);
    pass(cx, handle, 2000);
    assert_eq!(buttons_in(cx, &workspace), 1.0, "a menu of the list holds the row where it is");
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.sidebar.menu = None;
            cx.notify();
        })
    });
    // The frame in which the menu is gone is the one in which the wait begins.
    draw(cx, handle);
    pass(cx, handle, WAIT_OUT + FRAME);
    pass(cx, handle, 2 * GLIDE);
    assert_eq!(buttons_in(cx, &workspace), 0.0, "the menu is shut and the pointer is away: the row goes");
}

/// With the buttons always drawn the row is kept and nothing moves for the pointer.
#[gpui_kit::test]
fn the_kept_row_never_moves_the_stack(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = scene(cx, 1000.0, ChromeWhenListAway::Always);
    settle(cx);
    draw(cx, handle);
    let kept = stack_top(cx, handle);
    for (x, y) in [IN_THE_STRIP, ON_THE_PANES, IN_THE_STRIP, ON_A_ROW] {
        point_at(cx, handle, x, y);
        for _ in 0..8 {
            pass(cx, handle, FRAME);
            assert!(near(stack_top(cx, handle), kept), "the pointer at ({x}, {y}) moved the stack of a list that keeps its row");
        }
    }
}

/// A window under the width that hides its buttons keeps the row, on hover as it does with `always`.
#[gpui_kit::test]
fn a_narrow_window_keeps_the_row_on_hover(cx: &mut TestAppContext) {
    let reserved = kept(cx, 600.0);
    let (_guard, handle, _workspace) = scene(cx, 600.0, ChromeWhenListAway::Hover);
    settle(cx);
    draw(cx, handle);
    assert!(near(stack_top(cx, handle), reserved), "a window this narrow has its buttons drawn, and the row they stand in");
    point_at(cx, handle, IN_THE_STRIP.0, IN_THE_STRIP.1);
    pass(cx, handle, 400);
    assert!(near(stack_top(cx, handle), reserved), "and the pointer at the top moves nothing");
}
