//! `Focus filter` (his b4163; b4261 asked for a command that is only the filter, and the palette has had one since b4163 with no key of its own): the keyboard goes to the filter at the foot of the tab
//! list. At rest the filter is the funnel alone, and the command opens it as a press on the foot opens it; where it is open already the words in it are not taken back. A window of GPUI's test
//! platform with stand-in panes, the clock of its motion stepped by hand.

use super::foot_filter::EXPAND;
use super::foot_filter_window_tests::{later, six, type_in_the_pill, type_more, typed};
use super::popover_kit::spots;
use super::*;
use crate::palette::Command;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The command, run as a pick of the palette runs it, and the time that the capsule takes to open.
fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(Command::FocusFilter, window, cx))).expect("the window is open");
    later(cx, handle, EXPAND * 2);
}

fn has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).foot_has_keys(window, cx)).expect("the window is open")
}

#[gpui_kit::test]
fn the_command_opens_a_filter_that_is_shut_and_puts_the_keyboard_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    later(cx, handle, EXPAND * 2);
    assert!(spots(cx, handle, "side-filter-field").is_empty(), "shut, the funnel is alone: no field is drawn");
    assert!(!has_the_keyboard(cx, handle, &view));
    run(cx, handle, &view);
    assert!(has_the_keyboard(cx, handle, &view), "the keyboard is in the filter");
    assert_eq!(spots(cx, handle, "side-filter-field").len(), 1, "and the capsule has opened for it, as a press on the foot opens it");
    type_more(cx, handle, "beta");
    assert_eq!(typed(cx, &view), "beta", "what is typed goes into the filter");
}

#[gpui_kit::test]
fn the_command_keeps_the_words_of_a_filter_that_is_open_and_takes_the_keyboard_back_into_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    type_in_the_pill(cx, handle, "beta");
    assert_eq!(typed(cx, &view), "beta");
    // The keyboard goes back to the pane, as Return does: the words stay and the capsule stays open for them.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    later(cx, handle, EXPAND * 2);
    assert!(!has_the_keyboard(cx, handle, &view), "the keyboard is the pane's");
    assert_eq!(spots(cx, handle, "side-filter-field").len(), 1, "the capsule stays open while it has words");
    run(cx, handle, &view);
    assert!(has_the_keyboard(cx, handle, &view), "the command puts the keyboard back in the filter");
    assert_eq!(typed(cx, &view), "beta", "and does not take the words back");
    assert_eq!(spots(cx, handle, "side-filter-clear").len(), 1, "the cross that takes them back is still there for the person to press");
}
