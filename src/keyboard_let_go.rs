//! What a view does with the keyboard when it is let go while one of its text fields has it.
//!
//! The component library keeps, for each window, the field that last had the keyboard (`WindowExt::focused_input`). It keeps it until another field takes the keyboard, or until it
//! is asked who has it and finds that the one it kept has not. A field that goes while it has the keyboard is never drawn again to hand it back, and the window still counts the
//! keyboard as being in it, so the field stays in the window with its words, its history and whatever it holds, until some other field is written in (`closed_pane_lets_go_tests`).
//! A view that owns a field and can go while the field has the keyboard takes the keyboard off it and asks the window the question once it is let go (`forget_when_let_go`); a
//! `Field` does it for itself, so each of the lines of text of the window is covered where it is made.

use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Context, Window};

/// Whether the window can be asked who has the keyboard. The library asks its own window state, which the window's `Root` holds as a plugin that `gpui_kit::init` registers, and it
/// panics where that is not there: in a window with no `Root`, and in one whose `Root` was made where `init` had not run. The plugin's type is the library's own and cannot be named
/// here, so the question is asked of what puts it there: the window has its `Root`, and `init` has run (it is what sets the component theme).
pub(crate) fn can_be_asked(window: &Window, cx: &App) -> bool {
    window.root::<gpui_kit::base::Root>().flatten().is_some() && cx.has_global::<gpui_kit::component::Theme>()
}

/// A view is let go: the keyboard is taken off its field when `has_it`, so that the window no longer counts it as being there, and the window is asked who has it, so that it drops
/// the field it kept. Nothing is done in a window that cannot be asked.
pub(crate) fn let_go(has_it: bool, window: &mut Window, cx: &mut App) {
    if !can_be_asked(window, cx) {
        return;
    }
    if has_it {
        window.blur(cx);
    }
    window.focused_input(cx);
}

/// Has the window forget the fields of `T` once it is let go. `has_it` says whether the keyboard is in one of them at that moment.
pub(crate) fn forget_when_let_go<T: 'static>(window: &Window, cx: &mut Context<T>, has_it: impl Fn(&T, &Window, &App) -> bool + 'static) {
    cx.on_release_in(window, move |this, window, cx| {
        let held = has_it(this, window, cx);
        let_go(held, window, cx);
    })
    .detach();
}

#[cfg(all(test, feature = "offscreen"))]
mod tests;
