//! The note of a pane that another window holds at another size (`size_note`, `cede`; build108, t4) as a window draws it and a hand presses it:
//! the other window's size reaches the pane as the server's pictures of it (put in by hand), the frames are the window's own, and the press is a
//! mouse down and up through GPUI's input at the middle of the note's last drawn box.
use super::ground_window_tests::Pane;
use super::*;
use crate::size_note::NAME;
use gpui_kit::{InputEvent as _, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext, point, px};

impl Pane {
    /// The pane is shown another window's size: the picture that is the ask's answer comes after the first one, so there are two, each in its frame.
    fn shown_another_size(&self, cx: &mut TestAppContext, cols: u16, rows: u16) {
        for _ in 0..2 {
            cx.update(|cx| self.terminal.read(cx).picture_for_test(cols, rows, "the other window's text\r\n"));
            self.draw(cx);
        }
    }

    /// The size another window holds this pane at, as the pane knows it.
    fn ceded(&self, cx: &mut TestAppContext) -> Option<(u16, u16)> {
        cx.update(|cx| self.terminal.read(cx).ceded())
    }

    /// A press and a release at the middle of a control that the last frame drew.
    fn press(&self, cx: &mut TestAppContext, name: &str) {
        let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
        let at = point(px(x), px(y));
        cx.update_window(self.handle, |_, window, cx| {
            window.dispatch_event(
                MouseDownEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::none(), click_count: 1, first_mouse: false }.to_platform_input(),
                cx,
            );
            window.dispatch_event(MouseUpEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::none(), click_count: 1 }.to_platform_input(), cx);
        })
        .expect("the window is open");
        self.draw(cx);
    }

    fn selection_is_none(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.terminal.read(cx).term.lock().selection.is_none())
    }
}

/// The least a test window can be shown another size by: well under its own, so that the two differ in both numbers.
fn other_than(own: (usize, usize)) -> (u16, u16) {
    (own.0.saturating_sub(30).max(20) as u16, own.1.saturating_sub(8).max(6) as u16)
}

#[gpui_kit::test]
fn a_pane_that_has_the_size_of_its_window_has_no_note(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 81, false);
    crate::probe::forget_exact(NAME);
    pane.draw(cx);
    assert_eq!(pane.ceded(cx), None);
    assert!(crate::probe::centre(NAME).is_none(), "nothing is held, so nothing is said");
}

#[gpui_kit::test]
fn a_pane_that_another_window_holds_at_another_size_has_the_note_and_the_grid_does_not_flicker(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 82, false);
    let own = pane.size(cx);
    let other = other_than(own);
    crate::probe::forget_exact(NAME);

    // The first picture is asked about: the grid is the pane's, not put back, and there is no note yet.
    cx.update(|cx| pane.terminal.read(cx).picture_for_test(other.0, other.1, "text\r\n"));
    for _ in 0..3 {
        pane.draw(cx);
        assert_eq!(pane.size(cx), (other.0 as usize, other.1 as usize), "the widths of the program do not change under the window");
    }
    assert!(crate::probe::centre(NAME).is_none());

    // The answer is of the same size: the pane is held, and the note stands over the foot of the text.
    cx.update(|cx| pane.terminal.read(cx).picture_for_test(other.0, other.1, "text\r\n"));
    pane.draw(cx);
    assert_eq!(pane.ceded(cx), Some(other));
    assert_eq!(pane.size(cx), (other.0 as usize, other.1 as usize));
    let (x, y) = crate::probe::centre(NAME).expect("the note is drawn");
    let geometry = cx.update(|cx| pane.view.read(cx).geometry);
    let (left, top) = (f32::from(geometry.bounds.origin.x), f32::from(geometry.bounds.origin.y));
    let (width, height) = (f32::from(geometry.bounds.size.width), f32::from(geometry.bounds.size.height));
    assert!(x > left && x < left + width, "the note is inside the pane: {x} in {left}..{}", left + width);
    assert!(y > top + height / 2.0 && y < top + height, "the note is over the foot of the text: {y} in the lower half of {top}..{}", top + height);
}

#[gpui_kit::test]
fn a_press_on_the_note_takes_the_pane_for_this_window_and_begins_no_selection(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 83, false);
    let own = pane.size(cx);
    let other = other_than(own);
    pane.shown_another_size(cx, other.0, other.1);
    assert_eq!(pane.ceded(cx), Some(other));

    pane.press(cx, NAME);
    assert_eq!(pane.ceded(cx), None, "the note is gone in the press's own turn");
    assert!(crate::probe::centre(NAME).is_none(), "and so is its box");
    assert_eq!(pane.size(cx), own, "the grid is the size of this window's space again");
    assert!(pane.selection_is_none(cx), "the pane under the note began no selection");
}

#[gpui_kit::test]
fn a_pane_that_is_given_back_its_size_by_the_window_that_held_it_loses_the_note(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 84, false);
    let own = pane.size(cx);
    let other = other_than(own);
    pane.shown_another_size(cx, other.0, other.1);
    assert!(crate::probe::centre(NAME).is_some());

    // The other window leaves: the pane goes back to the size this window asked for, as a picture of it.
    cx.update(|cx| pane.terminal.read(cx).picture_for_test(own.0 as u16, own.1 as u16, "back\r\n"));
    pane.draw(cx);
    assert_eq!(pane.ceded(cx), None);
    assert!(crate::probe::centre(NAME).is_none());
}
