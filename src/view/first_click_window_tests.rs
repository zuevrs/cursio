//! The click that only brings the window to the front (b1850, B7) in a pane of a terminal: the system says it is such a click (`MouseDownEvent::first_mouse`), and the pane takes the keyboard from it and
//! does nothing else. What is selected stays selected, no selection begins where the pointer came down, and a program that asked for the mouse is not told of the press (nor of the let-go).
use super::ground_window_tests::Pane;
use super::*;
use gpui_kit::{InputEvent as _, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, TestAppContext, point, px};

/// Where the pointer is for the middle of a cell, in the window's points.
fn middle(pane: &Pane, cx: &mut TestAppContext, (col, row): (usize, usize)) -> gpui_kit::Point<gpui_kit::Pixels> {
    cx.update(|cx| {
        let geometry = pane.view.read(cx).geometry;
        let (cell_w, cell_h) = (f32::from(geometry.cell.width), f32::from(geometry.cell.height));
        point(geometry.bounds.origin.x + px((col as f32 + 0.5) * cell_w), geometry.bounds.origin.y + px((row as f32 + 0.5) * cell_h))
    })
}

/// The left button goes down and comes up at `at`; `first` says that the press is the one that brought the window to the front.
fn click(pane: &Pane, cx: &mut TestAppContext, at: gpui_kit::Point<gpui_kit::Pixels>, first: bool) {
    cx.update_window(pane.handle, |_, window, cx| {
        window.dispatch_event(MouseDownEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::none(), click_count: 1, first_mouse: first }.to_platform_input(), cx);
        window.dispatch_event(MouseUpEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::none(), click_count: 1 }.to_platform_input(), cx);
    })
    .expect("the window is open");
    pane.draw(cx);
}

/// A drag of the mouse from one cell to another, as a hand makes it: a press, the pointer moving with the button down, and a release.
fn drag(pane: &Pane, cx: &mut TestAppContext, from: (usize, usize), to: (usize, usize)) {
    let (start, end) = (middle(pane, cx, from), middle(pane, cx, to));
    cx.update_window(pane.handle, |_, window, cx| {
        window.dispatch_event(MouseDownEvent { button: MouseButton::Left, position: start, modifiers: Modifiers::none(), click_count: 1, first_mouse: false }.to_platform_input(), cx);
        window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position: end, pressed_button: Some(MouseButton::Left), modifiers: Modifiers::none() }), cx);
        window.dispatch_event(MouseUpEvent { button: MouseButton::Left, position: end, modifiers: Modifiers::none(), click_count: 1 }.to_platform_input(), cx);
    })
    .expect("the window is open");
    pane.draw(cx);
}

/// The words that are selected in the pane now.
fn selected(pane: &Pane, cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| pane.terminal.read(cx).selection_text())
}

#[gpui_kit::test]
fn the_click_that_wakes_the_window_keeps_the_selection_and_the_same_click_of_a_window_that_was_awake_lets_go_of_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 301, false);
    pane.print(cx, "alpha beta gamma\r\nbravo delta\r\n");
    pane.draw(cx);
    // The pointer ends on the middle of the cell after the word: a selection stops short of the cell that the pointer is in the left half of.
    drag(&pane, cx, (0, 0), (5, 0));
    let words = selected(&pane, cx).expect("the drag selected the first word");
    assert!(words.starts_with("alpha"), "the drag selected the word: {words:?}");
    let elsewhere = middle(&pane, cx, (8, 1));

    click(&pane, cx, elsewhere, true);
    assert_eq!(selected(&pane, cx).as_deref(), Some(words.as_str()), "the click that only woke the window left the selection where it was");

    click(&pane, cx, elsewhere, false);
    assert_eq!(selected(&pane, cx), None, "the same click of a window that was awake lets go of it, as it always did: the test can tell the two apart");
}

#[gpui_kit::test]
fn the_click_that_wakes_the_window_begins_no_selection_where_the_pointer_came_down(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 302, false);
    pane.print(cx, "alpha beta gamma\r\nbravo delta\r\n");
    pane.draw(cx);
    assert_eq!(selected(&pane, cx), None, "nothing is selected");
    let at = middle(&pane, cx, (8, 1));
    // A press that begins a selection and is let go where it began selects one cell: the click that wakes the window must not even begin one.
    cx.update_window(pane.handle, |_, window, cx| {
        window.dispatch_event(MouseDownEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::none(), click_count: 1, first_mouse: true }.to_platform_input(), cx);
    })
    .expect("the window is open");
    assert!(!cx.update(|cx| pane.view.read(cx).selecting), "no selection is being made after the press that woke the window");
    cx.update_window(pane.handle, |_, window, cx| {
        window.dispatch_event(MouseUpEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::none(), click_count: 1 }.to_platform_input(), cx);
    })
    .expect("the window is open");
}
