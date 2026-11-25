//! The globe at the left of a Browser head is the pane's tab icon: it is drawn at rest where something else does not already say which tab this is (the pane's own strip of tabs, or the window's
//! list or strip), and where all of them are hidden it waits for the pointer on the head and is still what the pane is picked up by (his A1085b, «иконку таба не надо показывать когда
//! скрыто все»). The relation is `tile::tile_at_rest`; the window says it with the strip shown, the list shown, the list put away, and the pane's strip drawn.
use super::head_like_thread_tests::{chips_of, drawn_part, frames, head_of, native_browser, on_and_away, point_at, pointer_on};
use super::*;
use crate::workspace::popover_kit as kit;
use gpui_kit::TestAppContext;

#[test]
fn the_tile_is_drawn_at_rest_where_the_pane_or_the_window_names_the_tab_and_nowhere_else() {
    assert!(!tile::tile_at_rest(false, false), "no strip in the pane and no tabs in the window: nothing else says the tab");
    assert!(tile::tile_at_rest(true, false), "the pane's strip is drawn: the tab keeps its icon");
    assert!(tile::tile_at_rest(false, true), "the window shows its tabs: the tab keeps its icon");
    assert!(tile::tile_at_rest(true, true));
}

#[gpui_kit::test]
fn a_window_with_its_strip_along_the_top_draws_the_tile_at_rest(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), pane) = native_browser(cx);
    let (_, away) = on_and_away(head_of(cx, handle, pane));
    point_at(cx, handle, away);
    assert!(drawn_part(cx, handle, ("pane-drag", pane)), "the strip names the tabs and the pane has one: the tile is drawn with the pointer elsewhere");
}

#[gpui_kit::test]
fn a_window_that_shows_its_list_draws_the_tile_at_rest(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), pane) = native_browser(cx);
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.tabs = crate::config::TabsLayout::Vertical));
    frames(cx, handle);
    let (_, away) = on_and_away(head_of(cx, handle, pane));
    point_at(cx, handle, away);
    assert!(drawn_part(cx, handle, ("pane-drag", pane)), "the list names the tabs and the pane has one: the tile is drawn with the pointer elsewhere");
}

#[gpui_kit::test]
fn with_the_list_put_away_and_one_tab_the_tile_waits_for_the_pointer_on_the_head_and_is_still_there_to_pick_the_pane_up_by(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), pane) = native_browser(cx);
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.config.tabs = crate::config::TabsLayout::Vertical;
            ws.put_the_list_away(cx);
        })
    });
    frames(cx, handle);
    let (on, away) = on_and_away(head_of(cx, handle, pane));
    point_at(cx, handle, away);
    // `drawn_part` finds the part by its id and panics where there is none: the tile is clear and not gone, so the place that the pane is picked up by is still there for a hand or a script.
    assert!(!drawn_part(cx, handle, ("pane-drag", pane)), "nothing names the tab (no list, one tab in the pane): the tile is not drawn at rest");
    let at_rest = kit::spots(cx, handle, "browser-")["browser-url"];
    pointer_on(cx, handle, on);
    assert!(drawn_part(cx, handle, ("pane-drag", pane)), "the pointer on the head brings it, as the parts of a Thread's head come");
    assert_eq!(kit::spots(cx, handle, "browser-")["browser-url"], at_rest, "and the address does not move for it");
}

#[gpui_kit::test]
fn with_the_list_put_away_a_pane_that_has_its_strip_keeps_the_tile_at_rest(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), pane) = native_browser(cx);
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.config.tabs = crate::config::TabsLayout::Vertical;
            ws.put_the_list_away(cx);
        })
    });
    frames(cx, handle);
    let (on, away) = on_and_away(head_of(cx, handle, pane));
    pointer_on(cx, handle, on);
    kit::click(cx, handle, "native-", "native-newtab");
    frames(cx, handle);
    assert_eq!(chips_of(&kit::spots(cx, handle, "native-"), "native-tab-").len(), 2, "a second tab: the pane's strip is drawn");
    point_at(cx, handle, away);
    assert!(drawn_part(cx, handle, ("pane-drag", pane)), "the pane has its strip, which names the tabs: the tile keeps its icon at rest, as the tab chips wear one");
}
