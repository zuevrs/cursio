//! The head of a Browser pane has ONE `...` and its address does not move (his A1039a and A1039b, 2026-11-21: «в хедере браузера два `...`», «адрес не должен прыгать»).
//! The page's lines (zoom, find, copy the link, Select an element, Inspect, the way out to the person's own browser) and the pane's lines (split, move, close) are one menu behind
//! one button, the page's first; the address is fixed in the middle of the head at a place that the head's width decides, so it stands at one x at rest, under the pointer and after it,
//! at the widths of a window that matter (1180, 900, 600, 400), and the three arrows fade in beside it instead of pushing it. Where the head is narrow its tools are lines of the `...`,
//! and then the arrows lie over the left end of the address, which does not move. The windows are GPUI's test platform with a stand-in pane and a stand-in host
//! (`head_like_thread_tests`): nothing is spawned.
use super::head_like_thread_tests::{
    ARROWS, SHELL, frames, head_of, idle_browser, live_browser, native_browser, near, on_and_away, picture, point_at, pointer_on, same, tile_of, with_a_shell,
};
use super::*;
use crate::design::{self, rhythm::BETWEEN_BUTTONS};
use crate::workspace::popover_kit as kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// What the three arrows take, with the gap between the last of them and the address (the room that the address used to give up to them).
fn arrows_room() -> f32 {
    3.0 * controls::ICON_BUTTON + 3.0 * BETWEEN_BUTTONS
}

/// The window is `width` points wide, and its frames are drawn. `bounds_changed` is what makes the window's own size the new one: a resize alone leaves the viewport (and the head) as it was.
fn widen(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    frames(cx, handle);
    // What eases in with a size settles before a box is read.
    crate::widgets::advance_clock(std::time::Duration::from_millis(300));
    frames(cx, handle);
}

/// Whether the arrows have room beside the address in a head whose address stands at `url` (from the tile's right edge and one gap of the head's grid, the room is kept free).
fn room_beside(tile: [f32; 4], url: [f32; 4]) -> bool {
    url[0] - (tile[0] + tile[2] + design::pane_head().gap) >= arrows_room() - 0.5
}

/// The address at rest, under the pointer and after it, in a window of this width: one box, in the middle of the head where the head is wide enough for the middle (the head is the window less
/// its margins: 1180, 900 and 600 are, 400 is a head that leaves the middle less than the address's least width, so there the plan puts it where the tile ends and the claim is only that it
/// does not move), and the arrows beside it where there is room and over its left end where there is none.
fn the_address_does_not_move_at(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId, width: f32) {
    widen(cx, handle, width);
    let head = head_of(cx, handle, pane);
    let (on, away) = on_and_away(head);
    point_at(cx, handle, away);
    let rest = kit::spots(cx, handle, "browser-");
    let url = rest["browser-url"];
    for name in ARROWS {
        assert!(!rest.contains_key(name), "{name} is not drawn at rest at {width}: {:?}", rest.keys().collect::<Vec<_>>());
    }
    let tile = tile_of(cx, handle, pane);
    let (middle_of_head, middle_of_address) = (head[0] + head[2] / 2.0, url[0] + url[2] / 2.0);
    if width >= 600.0 {
        assert!(near(middle_of_head, middle_of_address), "at {width} the address is in the middle of the head: head {head:?}, address {url:?}");
    }
    assert!(head[2] <= width, "the window really is {width} wide (a resize that is not told to the window leaves the head as it was): head {head:?}");
    assert!(url[0] >= tile[0] + tile[2] - 0.5, "and it never stands over the tile: tile {tile:?}, address {url:?}");
    assert!(url[0] + url[2] <= head[0] + head[2] + 0.5, "nor out of the head: head {head:?}, address {url:?}");

    pointer_on(cx, handle, on);
    let pointed = kit::spots(cx, handle, "browser-");
    assert!(same(pointed["browser-url"], url), "at {width} the address is where it stood at rest when the pointer is on the head: {url:?} then {:?}", pointed["browser-url"]);
    let [back, forward, reload] = ARROWS.map(|name| *pointed.get(name).unwrap_or_else(|| panic!("{name} is drawn with the pointer on the head at {width}: {:?}", pointed.keys().collect::<Vec<_>>())));
    assert!(near(forward[0] - (back[0] + back[2]), BETWEEN_BUTTONS) && near(reload[0] - (forward[0] + forward[2]), BETWEEN_BUTTONS), "the three stand in a row: {back:?} {forward:?} {reload:?}");
    if room_beside(tile, url) {
        assert!(near(url[0] - (reload[0] + reload[2]), BETWEEN_BUTTONS), "at {width} they stand beside the address, a small gap before it: {reload:?} {url:?}");
        assert!(back[0] >= tile[0] + tile[2] - 0.5, "and not over the tile: {tile:?} {back:?}");
    } else {
        assert!(near(back[0], url[0]), "at {width} the head has no room for them beside the address, so they lie over its left end: {back:?} {url:?}");
        assert!(reload[0] + reload[2] <= url[0] + url[2] + 0.5, "and not over its right end: {reload:?} {url:?}");
    }

    point_at(cx, handle, away);
    // MENDED to the new fact (the arrows fade out over 120 ms, `head_fade_tests`): in the frames right after the pointer left they are still on their way out, and the address does not move
    // while they go; they are read gone once the clock has run past the fade.
    let going = kit::spots(cx, handle, "browser-");
    assert!(same(going["browser-url"], url), "at {width} the address is where it stood while the arrows go out: {url:?} then {:?}", going["browser-url"]);
    crate::widgets::advance_clock(std::time::Duration::from_millis(300));
    frames(cx, handle);
    let after = kit::spots(cx, handle, "browser-");
    assert!(same(after["browser-url"], url), "at {width} the address is where it stood when the pointer has gone: {url:?} then {:?}", after["browser-url"]);
    for name in ARROWS {
        assert!(!after.contains_key(name), "{name} goes with the pointer at {width}");
    }
}

#[gpui_kit::test]
fn the_address_of_the_agents_browser_stands_at_one_place_at_rest_under_the_pointer_and_after_it_at_four_widths(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), pane) = idle_browser(cx);
    for width in [1180.0, 900.0, 600.0, 400.0] {
        the_address_does_not_move_at(cx, handle, pane, width);
    }
}

#[gpui_kit::test]
fn the_address_of_the_persons_own_pages_stands_at_one_place_at_rest_under_the_pointer_and_after_it_at_four_widths(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), pane) = native_browser(cx);
    for width in [1180.0, 900.0, 600.0, 400.0] {
        the_address_does_not_move_at(cx, handle, pane, width);
    }
}

/// The head holds the room of the plus and of the four tools whether a page has them or not, so a second tab (the plus goes to the strip under the head) does not move the address.
#[gpui_kit::test]
fn a_second_tab_does_not_move_the_address(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), pane) = native_browser(cx);
    let (on, _) = on_and_away(head_of(cx, handle, pane));
    pointer_on(cx, handle, on);
    let one = kit::spots(cx, handle, "browser-url")["browser-url"];
    kit::click(cx, handle, "native-", "native-newtab");
    frames(cx, handle);
    pointer_on(cx, handle, on);
    let two = kit::spots(cx, handle, "browser-url")["browser-url"];
    assert!(same(one, two), "the address stands where it stood with one tab: {one:?} then {two:?}");
}

/// While the address is typed in the arrows stay and the field is the address's own box: it does not move either.
#[gpui_kit::test]
fn the_field_that_is_typed_in_is_where_the_address_stood(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), pane) = idle_browser(cx);
    let (on, away) = on_and_away(head_of(cx, handle, pane));
    point_at(cx, handle, away);
    let rest = kit::spots(cx, handle, "browser-url")["browser-url"];
    pointer_on(cx, handle, on);
    kit::click(cx, handle, "browser-", "browser-url");
    frames(cx, handle);
    point_at(cx, handle, away);
    let typed = kit::spots(cx, handle, "browser-url")["browser-url"];
    assert!(same(rest, typed), "the field is where the address stood at rest: {rest:?} then {typed:?}");
}

/// The Terminal's head (and a Thread's) keeps its own `...`: only the Browser's is the page's menu with the pane's lines after it.
#[gpui_kit::test]
fn a_terminal_head_keeps_its_own_dots_button_and_has_no_pages_menu(cx: &mut TestAppContext) {
    let (_guard, handle, _ws) = with_a_shell(cx);
    let (on, _) = on_and_away(head_of(cx, handle, SHELL));
    pointer_on(cx, handle, on);
    let shell = kit::spots(cx, handle, "pane-move-");
    assert!(shell.contains_key(&format!("pane-move-{SHELL}")), "a Terminal's head keeps its `...`: {:?}", shell.keys().collect::<Vec<_>>());
    assert!(kit::spots(cx, handle, "browser-menu").is_empty(), "and has no page's menu");
}

/// The Browser's head has ONE `...`: the page's lines and the pane's lines are one menu behind `browser-menu`, and the pane's own `pane-move-N` is not drawn as a second.
#[gpui_kit::test]
fn a_browser_head_has_exactly_one_dots_button(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), pane) = idle_browser(cx);
    let (on, _) = on_and_away(head_of(cx, handle, pane));
    pointer_on(cx, handle, on);
    let menus: Vec<String> = kit::spots(cx, handle, "browser-menu").into_keys().collect();
    assert_eq!(menus, ["browser-menu"], "one button of the page's menu in the head");
    assert!(kit::spots(cx, handle, "pane-move-").is_empty(), "and no second `...` of the pane: {:?}", kit::spots(cx, handle, "pane-move-").keys().collect::<Vec<_>>());
    assert_eq!(picture(cx, handle, "pane-close", pane), Some(true), "the head still has the pane's Close, drawn with the pointer on it");
}

/// The one menu: the page's lines first, the pane's lines after them, and a pane's line runs its command (Split right makes a pane, Close closes this one).
#[gpui_kit::test]
fn the_menu_of_a_browser_head_holds_the_pages_lines_and_then_the_panes_and_they_run(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), pane) = native_browser(cx);
    let (on, _) = on_and_away(head_of(cx, handle, pane));
    pointer_on(cx, handle, on);
    kit::click(cx, handle, "browser-", "browser-menu");
    frames(cx, handle);
    let lines = kit::spots(cx, handle, "pane-menu-");
    let at = |key: &str| lines.get(&format!("pane-menu-{key}")).copied().unwrap_or_else(|| panic!("the menu has the line {key}: {:?}", lines.keys().collect::<Vec<_>>()));
    // The page's lines.
    let (zoom_in, select, find, copy, outside, history) = (at("page-zoom-in"), at("page-select"), at("page-find"), at("page-copy-link"), at("page-open-outside"), at("page-history"));
    // The pane's lines, the same words and keys as the `...` of a Browser pane had.
    let (split, close) = (at("split-right"), at("close"));
    for page in [zoom_in, select, find, copy, outside, history] {
        assert!(page[1] < split[1], "a line of the page is above the pane's own: {page:?} above {split:?}");
    }
    assert!(split[1] < close[1], "and Close is the last: {split:?} {close:?}");
    let leaves_before = cx.update(|cx| ws.read(cx).tabs.get(ws.read(cx).active).map(|tab| ws.read(cx).float.panes(tab).len()).unwrap_or(0));
    kit::click(cx, handle, "pane-menu-", "pane-menu-split-right");
    frames(cx, handle);
    let leaves_after = cx.update(|cx| ws.read(cx).tabs.get(ws.read(cx).active).map(|tab| ws.read(cx).float.panes(tab).len()).unwrap_or(0));
    assert_eq!(leaves_after, leaves_before + 1, "Split right of the menu splits the pane");
    // The menu is closed by the line that ran.
    assert!(kit::spots(cx, handle, "pane-menu-").is_empty(), "the menu is closed once a line has run");
}

/// Whether the head of `pane` draws the part with this probe name (`pane-split-right`, `browser-annotate`) with the pointer on it.
fn head_draws(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str, pane: PaneId) -> bool {
    let spots = kit::spots(cx, handle, name);
    spots.contains_key(name) || spots.contains_key(&format!("{name}-{pane}"))
}

/// Where the head is wide enough for the tools and the two splits (1180 and 900) they are buttons of the head and lines of the menu both.
#[gpui_kit::test]
fn a_wide_head_keeps_the_tools_and_the_splits_in_the_head_and_in_the_menu(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), pane) = idle_browser(cx);
    for width in [1180.0, 900.0] {
        widen(cx, handle, width);
        let (on, _) = on_and_away(head_of(cx, handle, pane));
        pointer_on(cx, handle, on);
        assert!(head_draws(cx, handle, "browser-annotate", pane), "a head of a {width} window has the tool Select an element in it");
        assert!(head_draws(cx, handle, "pane-split-right", pane), "and the split buttons of the pane");
    }
    kit::click(cx, handle, "browser-", "browser-menu");
    frames(cx, handle);
    let lines = kit::spots(cx, handle, "pane-menu-");
    assert!(lines.contains_key("pane-menu-page-select") && lines.contains_key("pane-menu-split-right"), "and the same are lines of the menu: {:?}", lines.keys().collect::<Vec<_>>());
}

/// A head that narrows gives up its tools first (they are lines of the `...`, with the state of each; 600 is a head of about 580) and then the two splits (400 is about 380, and the pane's lines
/// are in the `...` anyway); the address keeps the room and its place at every step.
#[gpui_kit::test]
fn a_narrow_head_puts_the_tools_and_then_the_splits_into_the_menu(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), pane) = idle_browser(cx);
    for (width, splits) in [(600.0, true), (400.0, false)] {
        widen(cx, handle, width);
        let (on, _) = on_and_away(head_of(cx, handle, pane));
        pointer_on(cx, handle, on);
        assert!(!head_draws(cx, handle, "browser-annotate", pane), "a head of a {width} window does not draw the tools");
        assert_eq!(head_draws(cx, handle, "pane-split-right", pane), splits, "and draws the split buttons of the pane at {width} only where the plan keeps them");
    }
    kit::click(cx, handle, "browser-", "browser-menu");
    frames(cx, handle);
    let lines = kit::spots(cx, handle, "pane-menu-");
    for key in ["page-select", "page-inspect-agent", "page-area", "page-open-outside", "split-right", "close"] {
        assert!(lines.contains_key(&format!("pane-menu-{key}")), "the narrow head's menu has {key}: {:?}", lines.keys().collect::<Vec<_>>());
    }
}

/// The agent's browser too (a live page), at the widths where the tools are in the head: the plus and the tools stand to the right of the address and never over it.
#[gpui_kit::test]
fn the_right_group_never_stands_over_the_address(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), pane, _peer) = live_browser(cx, &[("Example Domain", "https://example.com/")]);
    for width in [1180.0, 900.0] {
        widen(cx, handle, width);
        let (on, _) = on_and_away(head_of(cx, handle, pane));
        pointer_on(cx, handle, on);
        let spots = kit::spots(cx, handle, "browser-");
        let (url, plus) = (spots["browser-url"], spots["browser-newtab"]);
        assert!(plus[0] >= url[0] + url[2] - 0.5, "at {width} the plus stands at the right of the address: {url:?} {plus:?}");
        if let Some(tool) = spots.get("browser-annotate") {
            assert!(tool[0] >= url[0] + url[2] - 0.5, "and so do the tools: {url:?} {tool:?}");
        }
    }
}