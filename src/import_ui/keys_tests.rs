//! Tab in the dialog that brings in the settings of another terminal: it walks the stops of the dialog and goes round, and never goes on
//! to the window that the dialog covers (a tab and a pane under the scrim, where nothing shows the keyboard and Return would press them).

use super::*;
use crate::import::{Found, Source};
use crate::probe::lock_window;
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, WindowOptions};
use std::path::PathBuf;

/// One press of `keys` as a person's is dispatched, and whether the keyboard is then inside the place that `held` holds Tab in.
fn pressed(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str, held: &FocusHandle) -> bool {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(crate::testkit::keys::parse(keys).expect("a keystroke"), cx);
        window.render_frame(cx);
        window.render_frame(cx);
        gpui_kit::base::active_focus_trap(window, cx).as_ref() == Some(held)
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn tab_in_the_import_dialog_keeps_the_keyboard_in_the_dialog(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let theme = Theme::new(Appearance::Dark);
    // A terminal that left a file, so that the dialog has a button of its own to stop at; the file is not there and is never read.
    let found = vec![Found { source: Source::Ghostty, path: PathBuf::from("/nonexistent/cursio-import-keys/config") }];
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| cx.new(|cx| ImportView::new(found, theme, window, cx))).expect("a window")
    });
    let held = cx.update(|cx| view.read(cx).focus.clone());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    for press in 1..=8 {
        assert!(pressed(cx, handle, "tab", &held), "after {press} presses of Tab the keyboard is not held in the dialog");
    }
    for press in 1..=8 {
        assert!(pressed(cx, handle, "shift-tab", &held), "after {press} presses of Shift-Tab the keyboard is not held in the dialog");
    }
}
