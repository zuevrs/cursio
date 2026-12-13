//! The bar's buttons over the head of a card, in a window of a Mac in EITHER style (`design33_glass_like_rex` for the Glass, as Rex Beta lays its window out, and
//! `design34_classic_the_same_rounds` for Classic; `head_row.rs`, `HeadRow::over`): there is no row of the bar over the cards, every head stays in its card, and what stood at the right
//! end of that row stands at the right end of the head of the card that is at the window's right edge, on the head's own middle line, as far from the card's edge as the last button of
//! a head is. The head gives up exactly the room they lie over, and nothing of its own is under them. Each test reads both looks (`LOOKS`), where it read the Glass only.
//!
//! The test platform draws no picture, so what is read here is the layout the window decided and the boxes its frame names.

use super::glass_edges_window_tests::{open_scene, resize, Scene, LOOKS, SCENES};
use super::popover_kit::spots;
use super::*;
use crate::config::InterfaceStyle;
use crate::design;
use gpui_kit::TestAppContext;
use std::collections::BTreeMap;

/// How close two edges are to be called one: half a point.
const SAME: f32 = 0.5;

/// The buttons of the bar's right end, as a window of some width may draw them (the narrower it is, the fewer).
const GROUP: [&str; 4] = ["palette", "bar-board", "files", "bar-more"];

/// The buttons of a pane's own head, which stand at its right end.
const OWN: [&str; 4] = ["pane-split-right-1", "pane-split-down-1", "pane-move-1", "pane-close-1"];

fn scene_named(name: &str) -> Scene {
    *SCENES.iter().find(|scene| scene.name == name).expect("the scene is in the table")
}

/// The boxes of the bar's buttons that the frame drew: the name and the box, from the left.
fn group_of(seen: &BTreeMap<String, [f32; 4]>) -> Vec<(&'static str, [f32; 4])> {
    let mut group: Vec<_> = GROUP.iter().filter_map(|name| seen.get(*name).map(|spot| (*name, *spot))).collect();
    group.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    group
}

/// Where the first of the buttons begins and where the last ends.
fn span(group: &[(&'static str, [f32; 4])]) -> (f32, f32) {
    (group.iter().map(|(_, spot)| spot[0]).fold(f32::MAX, f32::min), group.iter().map(|(_, spot)| spot[0] + spot[2]).fold(f32::MIN, f32::max))
}

/// One pane, the list at the left, 1180 by 760: the buttons stand in the head of the card, on its middle line, the last of them as far from the card's right edge as the last button of a
/// head is; the head is narrower by what they lie over, and none of its own buttons is under them; the card has the line round it in Dark and, in the Glass, none in Light (Classic keeps
/// its own in both).
#[gpui_kit::test]
fn the_bars_buttons_stand_in_the_head_of_the_card_at_the_windows_right_edge(cx: &mut TestAppContext) {
    let size = (1180.0, 760.0);
    for (name, style) in LOOKS {
        if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
            continue;
        }
        for light in [false, true] {
            let look = format!("{name} {}", if light { "Light" } else { "Dark" });
            let (_guard, handle, view) = open_scene(cx, scene_named("one pane, list at left"), style, light, size);
            let seen = spots(cx, handle, "");
            let (card, over, outline, top, under, menu_top) = cx.update(|cx| {
                let ws = view.read(cx);
                let card = ws.layout.panes[0].1;
                (card, ws.bar_over_the_heads(), ws.card_has_outline(), ws.cards_top(size.0), ws.head_under_the_group(1, card), ws.bar_menu_top())
            });
            assert!(over, "{look}: the buttons of the bar stand over the head of the card");
            assert_eq!(outline, style == InterfaceStyle::Classic || !light, "{look}: a card has its line in Dark and, in the Glass, none in Light");
            assert_eq!(top, design::GLASS_GUTTER, "{look}: no row of the bar is over the card, it begins the gutter under the window's top");

            // The head is inside the card, under the card's line, and as tall as every head.
            let head = seen["pane-head-1"];
            assert!((head[1] - (card.y + one_row::PANE_EDGE)).abs() <= SAME, "{look}: the head stands inside its card: {head:?} in {card:?}");
            assert!((head[3] - design::pane_head().height).abs() <= SAME, "{look}: the head is as tall as a head: {head:?}");

            // The bar's buttons are on the head's middle line, the last as far from the card's edge as the last button of a head.
            // Mended to the new fact (his A858, `research95`, rule 8): with the list at the left in the layout the search is the list's head's and the one menu its foot's, so what stands
            // over the head of the card is the Board's button and Files' (a test window hides nothing, and this scene has no project).
            let group = group_of(&seen);
            assert_eq!(group.iter().map(|(name, _)| *name).collect::<Vec<_>>(), ["bar-board", "files"], "{look}: the bar's buttons are drawn: {group:?}");
            let middle = one_surface::head_middle();
            for (name, spot) in &group {
                assert!((spot[1] + spot[3] / 2.0 - middle).abs() <= SAME, "{look}: {name} stands on the head's middle line {middle}: {spot:?}");
            }
            let (first, last) = span(&group);
            let want = card.right() - design::pane_head().right - one_row::PANE_EDGE;
            assert!((last - want).abs() <= SAME, "{look}: the last button ends at {last}; the last button of a head ends at {want}");
            // A menu that hangs from them begins two points under them, as it did under the bar's row (the buttons that the bar hangs menus from are `files` here: the one menu's button
            // is in the foot of the list, and its menu rises from there).
            let files = seen["files"];
            assert!((menu_top - (files[1] + files[3]) - 2.0).abs() <= SAME, "{look}: a menu that hangs from the bar's buttons begins at {menu_top}, the button ends at {}", files[1] + files[3]);
            assert!(!seen.contains_key("bar-more") && !seen.contains_key("palette"), "{look}: the bar has handed the one menu and the search to the list's column");
            assert!(seen.contains_key("side-more") && seen.contains_key("side-search"), "{look}: and the column has them");

            // The head gives up what they lie over and keeps its own buttons clear of them.
            assert!(under > 0.0, "{look}: the buttons lie over the head and it is narrower by that: {under}");
            assert!((head[0] + head[2] + under + one_row::PANE_EDGE - card.right()).abs() <= SAME, "{look}: the head {head:?} is the card {card:?} less its lines and the {under} that the buttons lie over");
            assert!(head[0] + head[2] <= first + SAME, "{look}: the head ends at {} and the buttons begin at {first}", head[0] + head[2]);
            for name in OWN {
                if let Some(spot) = seen.get(name) {
                    assert!(spot[0] + spot[2] <= first + SAME, "{look}: {name} ends at {} and the bar's buttons begin at {first}", spot[0] + spot[2]);
                }
            }
            cx.update_window(handle, |_, window, _| window.remove_window()).ok();
        }
    }
}

/// Two panes side by side: the buttons are over the head of the one at the right and the head of the one at the left keeps all its width.
#[gpui_kit::test]
fn with_two_panes_the_buttons_are_over_the_head_of_the_one_at_the_right_only(cx: &mut TestAppContext) {
    let size = (1180.0, 760.0);
    for (look, style) in LOOKS {
        if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
            continue;
        }
        let (_guard, handle, view) = open_scene(cx, scene_named("two panes side by side, list at left"), style, true, size);
        let seen = spots(cx, handle, "");
        let (panes, over, unders) = cx.update(|cx| {
            let ws = view.read(cx);
            let panes = ws.layout.panes.clone();
            let unders: Vec<f32> = panes.iter().map(|(id, rect)| ws.head_under_the_group(*id, *rect)).collect();
            (panes, ws.bar_over_the_heads(), unders)
        });
        assert!(over, "{look}: the buttons of the bar stand over the heads");
        let (left, right) = (panes[0].1, panes[1].1);
        assert_eq!(unders[0], 0.0, "{look}: the pane at the left stops short of the buttons and keeps its whole head");
        assert!(unders[1] > 0.0, "{look}: the pane at the right gives up what the buttons lie over: {unders:?}");
        let head = seen["pane-head-1"];
        assert!((head[0] + head[2] + one_row::PANE_EDGE - left.right()).abs() <= SAME, "{look}: the head at the left runs to its card's line: {head:?} in {left:?}");
        let (first, last) = span(&group_of(&seen));
        assert!(first >= right.x, "{look}: the buttons begin inside the card at the right ({first}, the card begins at {})", right.x);
        let want = right.right() - design::pane_head().right - one_row::PANE_EDGE;
        assert!((last - want).abs() <= SAME, "{look}: the last button ends at {last}; the last button of a head ends at {want}");
        cx.update_window(handle, |_, window, _| window.remove_window()).ok();
    }
}

/// Files open: the card of Files is the one at the window's right edge, the buttons stand over ITS head, and the pane keeps the whole of its own. The head of Files keeps what
/// `DOCK_HEAD_LEAST` says at every width the card has (its least, `PANEL_LEAST`, and wider): nothing of it (the switch, the way to put it away) is under the buttons, and
/// where the card is too narrow to spare their room they go to the one menu (which stands in the foot of the list, not over a head).
#[gpui_kit::test]
fn with_files_open_the_buttons_are_over_the_head_of_the_files_card_and_the_pane_keeps_its_head(cx: &mut TestAppContext) {
    for (name, style) in LOOKS {
        if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
            continue;
        }
        let size = (1180.0, 760.0);
        for light in [false, true] {
            for width in [PANEL_LEAST, 420.0, 520.0] {
                let look = format!("{name} {} with the card {width} wide", if light { "Light" } else { "Dark" });
                let (_guard, handle, view) = open_scene(cx, scene_named("one pane, Files dock at right"), style, light, size);
                cx.update_window(handle, |_, _, cx| view.update(cx, |ws, _| ws.files.width = Some(files_panel::Made::Points(width)))).unwrap();
                resize(cx, handle, size);
                let seen = spots(cx, handle, "");
                let (pane, dock, over, under_pane, under_dock, left, away) = cx.update(|cx| {
                    let ws = view.read(cx);
                    let pane = ws.layout.panes[0].1;
                    let dock = ws.card_room(size).files.expect("the card of Files is drawn");
                    let (under_pane, under_dock) = (ws.head_under_the_group(1, pane), ws.dock_under_the_group(dock));
                    (pane, dock, ws.bar_over_the_heads(), under_pane, under_dock, ws.sidebar.one_row.group_left.get(), ws.bar_away.borrow().clone())
                });
                assert!((dock.w - width).abs() <= SAME, "{look}: the card is {} wide", dock.w);
                assert!(over, "{look}: the buttons of the bar stand over the heads");
                assert_eq!(under_pane, 0.0, "{look}: the pane is not at the window's right edge, the card of Files is, and the pane keeps its whole head");
                assert!(under_dock > 0.0, "{look}: the head of the card of Files gives up what the buttons lie over: {under_dock}");
                let head = seen["pane-head-1"];
                assert!((head[0] + head[2] + one_row::PANE_EDGE - pane.right()).abs() <= SAME, "{look}: the pane's head runs to its card's line: {head:?} in {pane:?}");

                // The head keeps what it cannot do without, and the buttons stand where a head's last button stands.
                assert!(left - dock.x >= head_row::DOCK_HEAD_LEAST - SAME, "{look}: the head of Files keeps {} of its card: the buttons are taken to begin at {left}, the card at {}", head_row::DOCK_HEAD_LEAST, dock.x);
                // Mended to the new fact (his A858, rule 8): the one menu's button and the search are in the list's column, so what stands over this head is the Board's button, Files' and
                // the project's, and a card too narrow for any of them folds them all into the one menu (before, it folded the search alone and kept the menu's own button over it).
                let group = group_of(&seen);
                let want = dock.right() - design::pane_head().right - one_row::PANE_EDGE;
                // Mended to the new fact (the capsule-size pack, rule 8): over the head of the card of Files the groups stand in capsules, and a capsule takes the width of its discs and its hairline in the
                // row (it stood out round its buttons by a negative margin before), so it is the capsule that is drawn to where a head's last button ends, and its last button stands inside it by the room
                // that its plate keeps at its end. The mark of a capsule (`probe::mark`) is an absolute child of the plate and fills what lies inside its hairline, so the capsule is drawn one hairline
                // past the box that the mark reports, and it is as thick as that box and the hairline on each side.
                let last_capsule = ["bar-capsule-actions", "bar-capsule-window"].iter().filter_map(|name| seen.get(*name)).max_by(|a, b| (a[0] + a[2]).total_cmp(&(b[0] + b[2])));
                match (group.last(), last_capsule) {
                    (Some((name, last)), Some(capsule)) => {
                        let (inside, thick) = (capsule[0] + capsule[2], capsule[3] + 2.0 * design::rhythm::RIM);
                        assert!((inside + design::rhythm::RIM - want).abs() <= SAME, "{look}: the last capsule is drawn to {}; the last button of a head ends at {want}", inside + design::rhythm::RIM);
                        let room = design::rhythm::room_in(thick, design::rhythm::PLATE_DISC);
                        assert!((inside - (last[0] + last[2]) - room).abs() <= SAME, "{look}: the last button {name} ends at {}, {room} from the inside of the capsule that ends at {inside}", last[0] + last[2]);
                    }
                    (Some((name, last)), None) => assert!((last[0] + last[2] - want).abs() <= SAME, "{look}: the last button {name} ends at {}; the last button of a head ends at {want}", last[0] + last[2]),
                    (None, _) => assert!(away.contains(&"files"), "{look}: no button of the bar is over the head, and Files has its line in the one menu: {away:?}"),
                }
                let (first, _) = span(&group);
                for name in ["card-files", "card-changes", "files-search", "files-fill", "files-more", "files-close"] {
                    if let Some(spot) = seen.get(name) {
                        assert!(spot[0] + spot[2] <= first + SAME, "{look}: {name} of the card of Files {spot:?} ends at {} and the bar's buttons begin at {first}", spot[0] + spot[2]);
                    }
                }
                // The search no longer lies over the head of a card: it is the list's head's (before, a card too narrow for its room had it in the one menu), at every width of the card.
                assert!(!seen.contains_key("palette") && !away.contains(&"palette"), "{look}: the bar draws no search and the menu has no line for it: {away:?}");
                assert!(seen.contains_key("side-search"), "{look}: the search is in the head of the list");
                cx.update_window(handle, |_, window, _| window.remove_window()).ok();
            }
        }
    }
}

/// His A899e (shot05): the head of the card of Files and Changes had a cross, and the bar's own Files button lay over the right end of the same head and puts the card away too: two ways to do one
/// thing, side by side. Where the bar's buttons are over the head it draws no cross of its own, and the card is put away by the bar's Files button, which is drawn right there. (Where no button of
/// the bar is over the head, a window with the list put away, the cross is the one way and stays: `one_row_tests`.)
#[gpui_kit::test]
fn the_head_of_files_has_no_cross_where_the_bars_files_button_is_over_it(cx: &mut TestAppContext) {
    for (name, style) in LOOKS {
        if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
            continue;
        }
        let size = (1180.0, 760.0);
        let (_guard, handle, view) = open_scene(cx, scene_named("one pane, Files dock at right"), style, false, size);
        resize(cx, handle, size);
        let seen = spots(cx, handle, "");
        let (dock, over, under, away) = cx.update(|cx| {
            let ws = view.read(cx);
            let dock = ws.card_room(size).files.expect("the card of Files is drawn");
            (dock, ws.bar_over_the_heads(), ws.dock_under_the_group(dock), ws.bar_away.borrow().clone())
        });
        assert!(over && under > 0.0, "{name}: the bar's buttons are over the head of the card of Files: {under}");
        let files = seen.get("files").unwrap_or_else(|| panic!("{name}: the bar's Files button is drawn: {away:?}"));
        assert!(files[0] >= dock.x - SAME && files[0] + files[2] <= dock.right() + SAME, "{name}: and it is over the head of the card: {files:?} in {dock:?}");
        assert!(!seen.contains_key("files-close"), "{name}: so the head has no cross of its own: {:?}", seen.get("files-close"));
        assert!(seen.contains_key("card-files") && seen.contains_key("card-changes"), "{name}: the switch is the head's left end");
        cx.update_window(handle, |_, window, _| window.remove_window()).ok();
    }
}

/// A person who has the list at the left in a narrow window still reaches the two doors that the others fold into: the one menu's button and the search are always drawn. Mended to the
/// new fact (his A858, rule 8): from 480 points the list is drawn and holds the search in its head and the one menu in its foot, so no card's head has to give up the search's room any
/// more (it was a line of the menu at 480 and drawn from 560); under 480 the list is not drawn, the tabs go along the top and the bar's own row keeps both, as they always did.
#[gpui_kit::test]
fn in_a_narrow_window_the_menu_is_in_reach_and_the_search_is_drawn_or_in_it(cx: &mut TestAppContext) {
    for (look, style) in LOOKS {
        if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
            continue;
        }
        for width in [410.0, 480.0, 560.0] {
            let size = (width, 700.0);
            let (_guard, handle, view) = open_scene(cx, scene_named("one pane, list at left"), style, false, size);
            resize(cx, handle, size);
            let seen = spots(cx, handle, "");
            let (card, over, away) = cx.update(|cx| {
                let ws = view.read(cx);
                (ws.layout.panes[0].1, ws.bar_over_the_heads(), ws.bar_away.borrow().clone())
            });
            let in_the_list = width >= crate::sidebar::WINDOW_LEAST;
            let (menu, search) = if in_the_list { ("side-more", "side-search") } else { ("bar-more", "palette") };
            assert!(seen.contains_key(menu), "{look}, {width} points: the one menu's button is drawn");
            assert!(seen.contains_key(search), "{look}, {width} points: the search is drawn");
            assert!(!away.contains(&"palette"), "{look}, {width} points: and it is no line of the one menu: {away:?}");
            for name in [search, menu] {
                let Some(spot) = seen.get(name) else {
                    continue;
                };
                assert!(spot[0] >= 0.0 && spot[0] + spot[2] <= width + SAME, "{look}, {width} points: {name} is inside the window: {spot:?}");
                if name == "side-more" {
                    // The foot of the list is the window's last row.
                    assert!(spot[1] >= 0.0 && spot[1] + spot[3] <= size.1 + SAME, "{look}, {width} points: {name} is in the window: {spot:?}");
                } else {
                    assert!(spot[1] >= 0.0 && spot[1] + spot[3] <= card.y + design::pane_head().height + bar_row() + SAME, "{look}, {width} points: {name} is in the top of the window: {spot:?}");
                }
                for own in OWN {
                    if let Some(under) = seen.get(own) {
                        let apart_across = spot[0] >= under[0] + under[2] - SAME || spot[0] + spot[2] <= under[0] + SAME;
                        let apart_down = spot[1] >= under[1] + under[3] - SAME || spot[1] + spot[3] <= under[1] + SAME;
                        assert!(apart_across || apart_down, "{look}, {width} points: {name} {spot:?} lies over {own} {under:?}");
                    }
                }
            }
            if over {
                let head = seen["pane-head-1"];
                assert!(head[2] >= head_row::HEAD_LEAST - 1.0 - SAME, "{look}, {width} points: the head keeps its least of {}: {head:?}", head_row::HEAD_LEAST);
                assert!(!seen.contains_key("palette"), "{look}, {width} points: no search lies over the head of the card, at 480 as at 560");
            } else {
                assert!(width < crate::sidebar::WINDOW_LEAST, "{look}, {width} points: only a window under {} has the bar in a row of its own", crate::sidebar::WINDOW_LEAST);
                assert!(seen.contains_key("palette"), "{look}, {width} points: the bar's own row keeps the search");
            }
            cx.update_window(handle, |_, window, _| window.remove_window()).ok();
        }
    }
}

/// Whether two boxes (left, top, width, height) share some area, by more than the rounding of a point that a box is read to.
fn cross(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] + SAME < b[0] + b[2] && b[0] + SAME < a[0] + a[2] && a[1] + SAME < b[1] + b[3] && b[1] + SAME < a[1] + a[3]
}

/// A newer Cursio, as a check that found one tells the window: the mark in the bar says `Update` for one thing and `4 updates` for four.
fn newer() -> update_notice::Newer {
    update_notice::Newer {
        name: "Cursio".to_string(),
        installed: "0.1.0-alpha.1".to_string(),
        newest: "0.1.0-alpha.2".to_string(),
        action: update_notice::Action::OpenPage("https://example.invalid/releases/latest".to_string()),
    }
}

/// fix390, A791: with the card of Files and Changes open and `4 updates` known, the way to put the card away (`x`) lay over the dot of the mark: the mark stands in the bar's
/// buttons over the right end of that head, and it was not counted in what the head keeps. Where the card is the one at the window's right edge, no two controls of its head (the
/// switch, the way to put it away, the mark, the bar's buttons) share any area at any width of the window, and the way to put the card away is drawn only where nothing is over it.
#[gpui_kit::test]
fn with_updates_known_nothing_over_the_head_of_the_files_card_lies_over_another_control(cx: &mut TestAppContext) {
    const HEAD: [&str; 11] = ["card-files", "card-changes", "files-search", "files-fill", "files-more", "files-close", "update-mark", "palette", "bar-board", "files", "bar-more"];
    let mut checked = 0;
    for (name, style) in LOOKS {
        if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
            continue;
        }
        for width in [700.0, 900.0, 1100.0, 1400.0] {
            for count in [1, 4] {
                let size = (width, 760.0);
                let look = format!("{name}, {width} points wide, {count} newer");
                let (_guard, handle, view) = open_scene(cx, scene_named("one pane, Files dock at right"), style, false, size);
                cx.update_window(handle, |_, _, cx| view.update(cx, |ws, _| ws.update.rows = vec![newer(); count])).unwrap();
                resize(cx, handle, size);
                let seen = spots(cx, handle, "");
                let dock = cx.update(|cx| view.read(cx).card_room(size).files);
                if let Some(dock) = dock {
                    assert!(seen.contains_key("update-mark"), "{look}: the mark is drawn: {:?}", seen.keys().collect::<Vec<_>>());
                    let drawn: Vec<(&str, [f32; 4])> = HEAD.iter().filter_map(|name| seen.get(*name).map(|spot| (*name, *spot))).collect();
                    for (ix, (a_name, a)) in drawn.iter().enumerate() {
                        for (b_name, b) in &drawn[ix + 1..] {
                            assert!(!cross(*a, *b), "{look}: {a_name} {a:?} lies over {b_name} {b:?} (the card is {dock:?})");
                        }
                    }
                    if let Some(close) = seen.get("files-close") {
                        assert!(close[0] >= dock.x - SAME && close[0] + close[2] <= dock.right() + SAME, "{look}: the way to put the card away is inside the card: {close:?} in {dock:?}");
                    }
                    checked += 1;
                }
                cx.update_window(handle, |_, window, _| window.remove_window()).ok();
            }
        }
    }
    assert!(checked >= 4, "the card of Files was drawn in too few of the windows to say anything: {checked}");
}
