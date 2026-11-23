//! The line along the foot of the address while a page loads: it is there for as long as the web view says the page is loading, it lies inside the address and at its foot, and it is gone
//! once the load has ended. The motion of the lit part is the module's own unit tests; these say when the line is drawn and where.
use super::head_like_thread_tests::{frames, native_browser};
use super::*;
use crate::browser::native::model::Change;
use crate::workspace::popover_kit as kit;
use gpui_kit::TestAppContext;

fn say(cx: &mut TestAppContext, ws: &Entity<Workspace>, change: Change) {
    let tab = cx.update(|cx| ws.read(cx).native_tab().expect("a tab").id);
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, change, cx)));
}

#[gpui_kit::test]
fn a_page_that_loads_has_a_line_at_the_foot_of_the_address_and_one_at_rest_has_none(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser(cx);
    frames(cx, handle);
    assert!(kit::spots(cx, handle, "browser-loading").is_empty(), "a page at rest has no line");

    say(cx, &ws, Change::Loading(true));
    frames(cx, handle);
    let spots = kit::spots(cx, handle, "browser-");
    let [bar_x, bar_y, bar_w, bar_h] = *spots.get("browser-loading-bar").unwrap_or_else(|| panic!("a page that loads has the line; what is drawn: {:?}", spots.keys().collect::<Vec<_>>()));
    let [url_x, url_y, url_w, url_h] = spots["browser-url"];
    assert!(bar_w > 0.0 && bar_h > 0.0, "the line is drawn with a box: {bar_w} x {bar_h}");
    assert!(bar_x >= url_x - 0.5 && bar_x + bar_w <= url_x + url_w + 0.5, "the line lies along the address, not beyond it: {bar_x}+{bar_w} in {url_x}+{url_w}");
    assert!(bar_y >= url_y + url_h / 2.0 && bar_y + bar_h <= url_y + url_h + 0.5, "the line is at the foot of the address: {bar_y}+{bar_h} in {url_y}+{url_h}");

    say(cx, &ws, Change::Loading(false));
    frames(cx, handle);
    assert!(kit::spots(cx, handle, "browser-loading").is_empty(), "the line is gone when the load has ended");
}

#[gpui_kit::test]
fn a_load_that_fails_takes_the_line_away_with_it(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser(cx);
    say(cx, &ws, Change::Loading(true));
    frames(cx, handle);
    assert!(kit::spots(cx, handle, "browser-loading").contains_key("browser-loading-bar"));
    say(cx, &ws, Change::Failed("the connection was refused".to_string()));
    say(cx, &ws, Change::Loading(false));
    frames(cx, handle);
    assert!(kit::spots(cx, handle, "browser-loading").is_empty(), "a page that failed to load is not loading");
}
