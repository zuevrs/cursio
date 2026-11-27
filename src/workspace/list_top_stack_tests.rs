//! The stack of the tab list stands at the window's top and moves with the row (his A1117, 2026-11-26 14:48: «в Rex при курсоре вверху список уезжает вниз вместе с кнопками, а в покое стоит
//! у самого верха; у нас там пустая строка»), in a window of GPUI's test platform with motion on and the clock stepped by hand.
//!
//! With `chrome_when_list_away = "hover"` and the list shown at the left edge (wide enough, not in full screen) the list's own first row is away at rest, and with it goes the room it kept: the
//! stack (the chip of the projects, the rows of the tabs and the foot's rows under them) begins where the window's top is, as Rex's does. The pointer at the top (the same band and margin as before)
//! brings the buttons in AND the stack down by the row's height, on the same clock as the buttons' fade (`sidebar::reveal::Glide`, nothing waits), and past the margin it goes back the same way.
//! `always` keeps the reserved row, and a stack never moves under a pointer that is working on a row: a press in progress, a drag and a menu hold it where it is.
//!
//! Nothing here says how tall the row is or how far the stack stands from the top: only that it is higher at rest than where `always` keeps it, that the pointer at the top brings it to that very place,
//! that the way there is one move with the buttons (the same share of each in every frame) and what holds it (rule 8: no pin of a size).

use super::popover_kit::spots;
use super::sidebar_hide_tests::{draw, here, motion, open_with, pass, point_at, send, settle, Scene};
use super::*;
use crate::config::{ChromeWhenListAway, TabsHide, TabsLayout};
use gpui_kit::{AnyWindowHandle, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, TestAppContext};

/// A place in the strip at the top left corner, where the pointer brings the buttons and the stack goes down for them.
const IN_THE_STRIP: (f32, f32) = (40.0, 20.0);

/// A place on the panes, well clear of the strip and the margin under it.
const ON_THE_PANES: (f32, f32) = (700.0, 400.0);

/// A place on the rows of the list, well under the strip and the margin.
const ON_A_ROW: (f32, f32) = (100.0, 300.0);

/// A frame every 16 ms.
const FRAME: u64 = 16;

/// How far apart the share of the stack's way and the share of the buttons' way may be in one frame: one curve on one clock, to a rounding of the probe.
const ONE_MOVE: f32 = 0.03;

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

/// How far in the list's buttons were in the last frame, 0 to 1.
fn buttons_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    cx.update(|cx| workspace.read(cx).sidebar.chrome.head_shown()).expect("the window hides the row of the list on hover")
}

/// Where the stack stands when the row is kept (`always`), in a window as wide: the place that the pointer at the top brings it to.
fn kept(cx: &mut TestAppContext, width: f32) -> f32 {
    let (_guard, handle, _workspace) = scene(cx, width, ChromeWhenListAway::Always);
    settle(cx);
    draw(cx, handle);
    stack_top(cx, handle)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.5
}

/// The pointer comes to the strip and the time of the glide passes (and then some).
fn to_the_strip(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    point_at(cx, handle, IN_THE_STRIP.0, IN_THE_STRIP.1);
    pass(cx, handle, 400);
}

fn to_the_panes(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    point_at(cx, handle, ON_THE_PANES.0, ON_THE_PANES.1);
    pass(cx, handle, 400);
}

#[gpui_kit::test]
fn on_hover_the_stack_stands_above_the_kept_row_at_rest_and_comes_to_its_place_with_the_pointer_at_the_top(cx: &mut TestAppContext) {
    let reserved = kept(cx, 1000.0);
    let (_guard, handle, _workspace) = scene(cx, 1000.0, ChromeWhenListAway::Hover);
    settle(cx);
    draw(cx, handle);
    let rest = stack_top(cx, handle);
    assert!(rest < reserved, "at rest the list has no empty first row: the stack begins at {rest}, where the kept row has it at {reserved}");
    assert!(rest >= 0.0, "and not above the window: {rest}");
    to_the_strip(cx, handle);
    let up = stack_top(cx, handle);
    assert!(near(up, reserved), "with the pointer in the strip the stack is where the kept row has it: {up} and {reserved}");
    to_the_panes(cx, handle);
    let back = stack_top(cx, handle);
    assert!(near(back, rest), "and when the pointer goes the stack goes back to where it rested: {back} and {rest}");
}

/// One move on one clock: in every frame of the way in and the way out, the stack is the same share of its way as the buttons are of theirs, and some frame is part way (it is a move, not a jump).
#[gpui_kit::test]
fn the_stack_goes_down_and_up_in_one_move_with_the_buttons_on_hover(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1000.0, ChromeWhenListAway::Hover);
    settle(cx);
    draw(cx, handle);
    let rest = stack_top(cx, handle);
    to_the_strip(cx, handle);
    let up = stack_top(cx, handle);
    assert!(up - rest > 1.0, "the stack has some way to go: from {rest} to {up}");
    to_the_panes(cx, handle);
    for (label, going_in) in [("comes down", true), ("goes back", false)] {
        let door = if going_in { IN_THE_STRIP } else { ON_THE_PANES };
        point_at(cx, handle, door.0, door.1);
        let mut part_way = 0;
        let mut last_share = if going_in { 0.0 } else { 1.0 };
        for k in 0..12 {
            let (share_of_stack, share_of_buttons) = ((stack_top(cx, handle) - rest) / (up - rest), buttons_in(cx, &workspace));
            assert!(
                (share_of_stack - share_of_buttons).abs() <= ONE_MOVE,
                "the stack {label}: {} ms after the pointer, it is {share_of_stack:.2} of its way and the buttons are {share_of_buttons:.2} of theirs",
                k as u64 * FRAME
            );
            let step = if going_in { share_of_stack - last_share } else { last_share - share_of_stack };
            assert!(step >= -ONE_MOVE, "the stack {label}: it went back a step at {} ms ({last_share:.2} to {share_of_stack:.2})", k as u64 * FRAME);
            part_way += usize::from(share_of_stack > 0.05 && share_of_stack < 0.95);
            last_share = share_of_stack;
            pass(cx, handle, FRAME);
        }
        assert!(part_way > 0, "the stack {label} in a move: no frame has it part way");
        settle(cx);
    }
}

/// A press that is under way keeps the stack where it is: the stack never moves under a pointer that is on a row. The press is let go and the pointer moves, and then it goes.
#[gpui_kit::test]
fn a_press_in_progress_holds_the_stack_and_the_end_of_it_lets_it_go(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = scene(cx, 1000.0, ChromeWhenListAway::Hover);
    settle(cx);
    draw(cx, handle);
    let rest = stack_top(cx, handle);
    to_the_strip(cx, handle);
    let up = stack_top(cx, handle);
    assert!(up > rest, "the pointer in the strip has the stack down: {rest} and {up}");
    let button = |position: (f32, f32), pressed: Option<MouseButton>| {
        PlatformInput::MouseMove(MouseMoveEvent { position: here(position.0, position.1), pressed_button: pressed, modifiers: Modifiers::none() })
    };
    // The press goes down on a row, at once and far from the strip: the stack stays.
    send(
        cx,
        handle,
        vec![PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position: here(ON_A_ROW.0, ON_A_ROW.1), modifiers: Modifiers::none(), click_count: 1, first_mouse: false })],
    );
    pass(cx, handle, 400);
    assert!(near(stack_top(cx, handle), up), "a press on a row does not move the stack under it");
    // It is dragged a little with the button down: the stack stays.
    send(cx, handle, vec![button((ON_A_ROW.0 + 30.0, ON_A_ROW.1 + 30.0), Some(MouseButton::Left))]);
    pass(cx, handle, 400);
    assert!(near(stack_top(cx, handle), up), "a drag from a row does not move the stack under it");
    // The button is let go and the pointer moves with no button down: now nothing holds it, and it goes.
    send(
        cx,
        handle,
        vec![PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: here(ON_A_ROW.0 + 30.0, ON_A_ROW.1 + 30.0), modifiers: Modifiers::none(), click_count: 1 })],
    );
    send(cx, handle, vec![button((ON_A_ROW.0 + 31.0, ON_A_ROW.1 + 30.0), None)]);
    pass(cx, handle, 400);
    assert!(near(stack_top(cx, handle), rest), "the press is over and the pointer is on the rows: the stack goes back to where it rested");
}

/// A menu of the list holds the stack where it is, as a menu holds the pill: the list that the pointer worked on does not move away from it while the menu is open, and goes back once it is shut and
/// the pointer is far from the top.
#[gpui_kit::test]
fn a_menu_of_a_row_holds_the_stack_until_it_is_shut(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1000.0, ChromeWhenListAway::Hover);
    settle(cx);
    draw(cx, handle);
    let rest = stack_top(cx, handle);
    to_the_strip(cx, handle);
    let up = stack_top(cx, handle);
    assert!(up > rest, "the pointer in the strip has the stack down: {rest} and {up}");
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
    // The pointer goes over the panes: the menu holds the stack for as long as it is open.
    to_the_panes(cx, handle);
    pass(cx, handle, 2000);
    assert!(near(stack_top(cx, handle), up), "a menu of the list holds the stack where it is");
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.sidebar.menu = None;
            cx.notify();
        })
    });
    pass(cx, handle, 400);
    assert!(near(stack_top(cx, handle), rest), "the menu is shut and the pointer is away: the stack goes back to where it rested");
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
