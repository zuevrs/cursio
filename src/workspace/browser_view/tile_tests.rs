//! The globe at the left of a Browser head is the pane's tab icon, and at rest it is not drawn in ANY window: the head of a Browser says at rest what the heads of a Thread and of a terminal say, and
//! its resting head is its address, a field (the head at rest, row 7 of `pack_heads_cards_and_overlays_1201`). The tile waits for the pointer on the head, clear and not gone, so it is still what the
//! pane is picked up by, with one tab in the pane or with two, in a window that shows its strip along the top, one that shows its list and one whose list is put away (his A1085b, «иконку таба не
//! надо показывать когда скрыто все»; A1092a, said again with a picture of a pane with two tabs and the list put away: «при скрытом сайдбаре не показывало иконку таба браузера»). It used to be drawn at rest
//! wherever the window named its tabs, in the list or in the strip; the first two tests are MENDED to the new fact (rule 8), the other two said it of the list put away and stand as they were.
use super::head_like_thread_tests::{chips_of, drawn_part, frames, head_of, native_browser, on_and_away, point_at, pointer_on};
use crate::workspace::popover_kit as kit;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_window_with_its_strip_along_the_top_draws_no_tile_at_rest_and_the_pointer_brings_it(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), pane) = native_browser(cx);
    let (on, away) = on_and_away(head_of(cx, handle, pane));
    point_at(cx, handle, away);
    assert!(!drawn_part(cx, handle, ("pane-drag", pane)), "the strip names the tabs and the pane has one, and the tile still waits: the head at rest is the address");
    pointer_on(cx, handle, on);
    assert!(drawn_part(cx, handle, ("pane-drag", pane)), "the pointer on the head brings it");
}

#[gpui_kit::test]
fn a_window_that_shows_its_list_draws_no_tile_at_rest_and_the_pointer_brings_it(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), pane) = native_browser(cx);
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.tabs = crate::config::TabsLayout::Vertical));
    frames(cx, handle);
    let (on, away) = on_and_away(head_of(cx, handle, pane));
    point_at(cx, handle, away);
    assert!(!drawn_part(cx, handle, ("pane-drag", pane)), "the list names the tabs and the pane has one, and the tile still waits: the head at rest is the address");
    pointer_on(cx, handle, on);
    assert!(drawn_part(cx, handle, ("pane-drag", pane)), "the pointer on the head brings it");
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
fn with_the_list_put_away_a_pane_that_has_its_strip_draws_no_tile_at_rest_either(cx: &mut TestAppContext) {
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
    let chips = chips_of(&kit::spots(cx, handle, "native-"), "native-tab-");
    assert_eq!(chips.len(), 2, "a second tab: the pane's strip is drawn");
    // A blank tab takes the keyboard for its address, and a head whose address is typed in is drawn whole (`editing`): the first tab, which has its page, is put in front, as it stands in his picture.
    kit::click(cx, handle, "native-", &chips[0]);
    frames(cx, handle);
    point_at(cx, handle, away);
    // His picture of A1092a: two tabs in the pane, the list put away, and the globe still stood at the head's left.
    assert!(!drawn_part(cx, handle, ("pane-drag", pane)), "the list is put away: the tile is not drawn at rest, though the pane has its strip");
    pointer_on(cx, handle, on);
    assert!(drawn_part(cx, handle, ("pane-drag", pane)), "the pointer on the head brings it, as it does with one tab");
}
