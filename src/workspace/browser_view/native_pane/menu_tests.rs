//! The first row of the `...` menu of the person's pages says how far the page in front is zoomed, as a heading for the lines that follow it, in a window of the test platform with a
//! stand-in for the system's web view.
use super::scene_tests::with_pages_seen;
use crate::workspace::popover_kit as kit;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_first_row_of_the_menu_says_the_zoom_the_page_has(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _) = with_pages_seen(cx, &[]);
    assert_eq!(cx.update(|cx| ws.read(cx).native_zoom_head()), "Zoom 100%");
    handle.update(cx, |_, _, cx| ws.update(cx, |ws, cx| ws.native_zoom(1, cx))).expect("the window is open");
    assert_eq!(cx.update(|cx| ws.read(cx).native_zoom_head()), "Zoom 110%", "the page's real zoom, not a fixed word");
    kit::click(cx, handle, "browser-", "browser-menu");
    // NEW FACT (his A1039a, one `...` in a Browser head): the page's menu is the pane's own menu, with the page's lines first, so its lines are `pane-menu-page-*` and not `native-menu-*`.
    kit::arrived(cx, handle, "pane-menu-");
    let spots = kit::spots(cx, handle, "pane-menu-");
    let (head, bigger, smaller) = (spots["pane-menu-page-zoom-head"], spots["pane-menu-page-zoom-in"], spots["pane-menu-page-zoom-out"]);
    assert!(head[1] < bigger[1] && bigger[1] < smaller[1], "the zoom stands first and the lines follow it: {spots:?}");
}
