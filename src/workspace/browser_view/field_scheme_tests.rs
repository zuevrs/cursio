//! The address field of the browser is made the first time it is wanted and kept for the life of the window, so it is told when the scheme changes
//! (b304, fix95 p6). It was told of nothing: a window that went from light to dark after the address bar had been used kept the ink of the light.

use super::*;
use crate::workspace::door_tests::quiet_workspace;
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_address_field_of_the_browser_is_told_when_the_scheme_changes(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = window(cx, quiet_workspace);
    let field = cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.browser_field(window, cx))).expect("the window is open");
    let before = cx.update(|cx| field.read(cx).theme());
    let told = cx
        .update_window(handle, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                let other = if ws.theme.appearance == crate::theme::Appearance::Dark { crate::theme::Appearance::Light } else { crate::theme::Appearance::Dark };
                ws.set_scheme(crate::theme::schemes::default_for(other), window, cx);
                ws.theme
            })
        })
        .expect("the window is open");
    assert_ne!(told, before, "the scheme changed");
    assert_eq!(cx.update(|cx| field.read(cx).theme()), told, "the address field is in the scheme that the window changed to");
}
