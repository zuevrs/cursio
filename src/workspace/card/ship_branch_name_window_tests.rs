//! The menu of the branch chip (b3370): a press with the right button offers `Copy name`, as the menu of a tag does, and the choice puts the name of the branch on the clipboard and says so
//! in a line of the pane.

use super::ship_depth_window_tests::with_stashes;
use super::*;
use crate::workspace::popover_kit::{arrived, click, spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext};

/// A press with the right button where the control of this name stands, and the frame after it.
fn right_press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    spots(cx, handle, "ship-");
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Right, position, modifiers: Modifiers::default(), click_count: 1, first_mouse: false }),
            cx,
        );
        let _ = window.dispatch_event(gpui_kit::PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Right, position, modifiers: Modifiers::default(), click_count: 1 }), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_right_press_on_the_branch_chip_offers_copy_name_and_the_choice_copies_the_branch_and_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, with_stashes(Ok(Vec::new())));
    arrived(cx, handle, "ship-");
    assert!(spots(cx, handle, "ship-branch-copy").is_empty(), "nothing is offered before the press");
    right_press(cx, handle, "ship-branch");
    arrived(cx, handle, "ship-branch-copy");
    let names = spots(cx, handle, "ship-branch");
    assert!(names.contains_key("ship-branch-copy"), "the menu of the chip has the line: {names:?}");
    assert!(view.read_with(cx, |ws, _| ws.files.card.ship.branch_menu.is_none()), "the right button does not open the picker of the other branches");
    click(cx, handle, "ship-branch-copy", "ship-branch-copy");
    assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("main"), "the name of the branch is on the clipboard");
    let note = view.read_with(cx, |ws, _| ws.panes.get(&1).and_then(|pane| pane.note.as_ref().map(|note| (note.text.clone(), note.bad))));
    assert!(note.is_some_and(|(words, trouble)| !words.is_empty() && !trouble), "the pane says that the name was copied, and not as a trouble");
    assert!(spots(cx, handle, "ship-branch-copy").is_empty(), "the menu is put away by the choice");
}

#[gpui_kit::test]
fn a_folder_on_no_branch_has_no_name_to_copy_and_the_right_press_opens_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, with_stashes(Ok(Vec::new())));
    arrived(cx, handle, "ship-");
    view.update(cx, |ws, _| {
        let read = ws.files.card.ship.read.as_mut().expect("the folder was read");
        read.status.branch.name = None;
    });
    right_press(cx, handle, "ship-branch");
    arrived(cx, handle, "ship-branch-copy");
    assert!(spots(cx, handle, "ship-branch-copy").is_empty(), "a detached HEAD is not a name");
}
