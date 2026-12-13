//! The `...` menu of the person's pages has a `Hard reload` line, which asks the page of the tab in front again with nothing taken from the cache, and is off for a tab that has no address.
use super::scene_tests::with_pages_seen;
use super::*;
use crate::browser::native::Go;
use crate::browser::native::model::Change;
use crate::workspace::float_window_tests::settle;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_menu_has_a_hard_reload_line_for_a_tab_that_has_an_address(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = with_pages_seen(cx, &[]);
    let line = |cx: &mut TestAppContext| {
        cx.update(|cx| ws.read(cx).page_menu_groups().into_iter().flatten().find(|line| line.key == "page-hard-reload")).expect("the menu has a line for it")
    };
    let tab = cx.update(|cx| ws.read(cx).native_tab().expect("a tab is in front").id);
    // The scene's tab is on a page; a tab that is sent back to the blank page has nothing to ask for again.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, Change::Url("about:blank".to_string()), cx)));
    settle(cx, handle);
    assert!(!line(cx).enabled, "a tab that has no address has nothing to ask for again");
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, Change::Url("https://a.example/".to_string()), cx)));
    settle(cx, handle);
    let ready = line(cx);
    assert!(ready.enabled, "a tab that has an address can ask for it again");
    assert!(!ready.shortcut.is_empty(), "and the line says the key that does the same");
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.page_menu_do(PageDo::HardReload, window, cx))).expect("the window is open");
    assert!(went.moves.borrow().iter().any(|go| *go == Go::HardReload), "the page was asked for again with no cache: {:?}", went.moves.borrow());
}
