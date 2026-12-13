//! What the tests of where the keyboard goes share, beside the window of `scene_tests`: a second tab behind the first, the handle that has the keyboard, and the places that a person puts it in
//! that are no pane (the field of the palette, the filter of the Sessions). A test reads where the keyboard is before an event and after it, and says what must be the same.

use super::scene_tests::{scene, settle, Scene};
use super::*;
use crate::workspace::door_tests::tab_of;
use gpui_kit::{AnyWindowHandle, FocusHandle, TestAppContext};

/// The window of `scene` (one tab, the pane 1, the Sessions panel at the left) with a second tab behind it: the pane 2 is alone in it.
pub(super) fn two_tabs(cx: &mut TestAppContext) -> Scene {
    let scene = scene(cx);
    let (_, handle, workspace, _) = &scene;
    cx.update_window(*handle, |_, window, cx| workspace.update(cx, |ws, cx| tab_of(ws, &[2], "other", window, cx))).expect("the window is open");
    settle(cx, *handle);
    scene
}

/// The handle that has the keyboard, if one does.
pub(super) fn held(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<FocusHandle> {
    cx.update_window(handle, |_, window, cx| window.focused(cx)).expect("the window is open")
}

/// Whether the palette is open and has the keyboard in its field.
pub(super) fn palette_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> bool {
    let Some(palette) = cx.update(|cx| workspace.read(cx).palette.clone()) else {
        return false;
    };
    cx.update_window(handle, |_, window, cx| palette.read(cx).focus_handle(cx).is_focused(window)).expect("the window is open")
}

/// Whether the keyboard is in the field of the filter of the Sessions.
pub(super) fn in_the_filter(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> bool {
    let field = cx.update(|cx| workspace.read(cx).files.card.filter_field().cloned());
    field.is_some_and(|field| cx.update_window(handle, |_, window, cx| field.read(cx).focus.is_focused(window)).unwrap_or(false))
}
