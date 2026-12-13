//! A list that hides itself at the edge (`tabs_hide` `auto` or `hidden`) leaves the window in ONE ROW, as a list that a hand put away does (his A1156a, «переключился из горизонталки в
//! вертикальные табы - а все равно все в шапке остается»; the same wish as his A570): no bar over the cards, the first head is the row, and nothing in it counts the tabs or names a tab that is
//! not the pane's own. One answer says it (`list_put_away`), and these tests read the window, not the pictures: that the three ways the list can be out of the layout (a hand, `auto`, `hidden`)
//! give ONE top at either edge of the window, that the door of a list that hides brings the drawer and leaves the list out, that a window under 480 points and a window of Windows keep their bar,
//! and that the update mark, which the bar held, has a place in the one row. No size, colour or word of the window is pinned here: the windows are compared with one another.
//!
//! A child of the file of the one row's tests: its window, its helpers and its words.

use super::*;
use crate::config::{TabsHide, TabsSide};

/// How the list is out of the layout, or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Out {
    /// A hand put it away (`side-hide`, the palette, a swipe).
    Hand,
    /// `tabs_hide = auto`: it hides and comes with the pointer at the edge.
    Auto,
    /// `tabs_hide = hidden`: it hides and comes only with a door, a key or a swipe.
    Hidden,
}

/// A window of a Mac `width` points wide with one pane in front and the list out of the layout as `how` says.
fn out(cx: &mut TestAppContext, width: f32, how: Out, tweak: impl FnOnce(&mut Workspace) + 'static) -> Scene {
    open(cx, width, TabsLayout::Vertical, None, &[100], move |ws| {
        match how {
            Out::Hand => ws.sidebar.away = true,
            Out::Auto => ws.config.tabs_hide = TabsHide::Auto,
            Out::Hidden => ws.config.tabs_hide = TabsHide::Hidden,
        }
        tweak(ws);
    })
}

/// What the bar of a hiding list held that counts the tabs or names one: the chip of the tab in front and the button that lists all the tabs. None of it may be drawn in one row.
fn names_a_tab(seen: &BTreeMap<String, [f32; 4]>) -> Vec<&str> {
    seen.keys().map(String::as_str).filter(|name| name.starts_with("side-front") || *name == "tabs-all").collect()
}

/// `count` newer things, as the notice tells them.
pub(super) fn newer(count: usize) -> Vec<update_notice::Newer> {
    let one = update_notice::Newer {
        name: "Cursio".to_string(),
        installed: "0.1.0-alpha.1".to_string(),
        newest: "0.1.0-alpha.2".to_string(),
        action: update_notice::Action::OpenPage("https://example.invalid/releases/latest".to_string()),
    };
    vec![one; count]
}

#[gpui_kit::test]
fn the_three_ways_a_list_can_be_out_of_the_layout_give_one_top_at_either_edge(cx: &mut TestAppContext) {
    // Mended to the new fact (his A1163a, rule 8): this test read the list at the LEFT edge only, because a list that hid at the right edge kept its bar; that list is one row too now, so each edge is read.
    let mut by_side = Vec::new();
    for side in [TabsSide::Left, TabsSide::Right] {
        let mut tops = Vec::new();
        for how in [Out::Hand, Out::Auto, Out::Hidden] {
            three_ways_one_top(cx, side, how, &mut tops);
        }
        assert!(tops.windows(2).all(|pair| pair[0] == pair[1]), "{side:?}: a hand, `auto` and `hidden` draw the same top, to the point (cards, head, door): {tops:?}");
        by_side.push((side, tops[0].0, tops[0].1, tops[0].2));
    }
    // b4973: a list at the right that was put away kept the old bar of 44 points over its cards (the panes began at 43 and not at 8, and every picture of it was the one of before). The two edges are
    // ONE window in one row, so what stands at the top is the same at either: the cards, the first pane and its head, compared with one another and not with a number.
    let (left, right) = (by_side[0], by_side[1]);
    assert_eq!((right.1, right.2, right.3), (left.1, left.2, left.3), "a list put away at the right leaves the same top as one at the left (cards, first pane, its head): {by_side:?}");
}

/// One of the three ways at one edge: the window is one row, and what stands at its top is put in `tops`.
fn three_ways_one_top(cx: &mut TestAppContext, side: TabsSide, how: Out, tops: &mut Vec<(f32, f32, f32, [f32; 4])>) {
    {
        let (guard, handle, workspace) = out(cx, 1000.0, how, move |ws| ws.config.tabs_side = side);
        let seen = boxes(cx, handle);
        let (one_row, put_away, bar_over_heads, top) = cx.update(|cx| {
            let ws = workspace.read(cx);
            (ws.one_row(1000.0), ws.list_put_away(1000.0), ws.heads_are_in_the_bar(), ws.cards_top(1000.0))
        });
        assert!(one_row && put_away, "{how:?}: the list is not in the layout, so the window is one row");
        assert!(!bar_over_heads, "{how:?}: no bar stands over the heads");
        assert!(names_a_tab(&seen).is_empty(), "{how:?}: nothing in the row counts the tabs or names one: {:?}", names(&seen));
        for bar_only in ["palette", "tab-strip", "strip-free", "tabs-layout", "side-list", "sidebar"] {
            assert!(!seen.contains_key(bar_only), "{how:?}: {bar_only} is not drawn: {:?}", names(&seen));
        }
        // The door is the same place with the same job of bringing the list: a hand's brings it into the layout, a hiding list's brings its drawer.
        assert_eq!(seen.contains_key("side-show"), how == Out::Hand, "{how:?}: the way back of a list put away by a hand: {:?}", names(&seen));
        assert_eq!(seen.contains_key("tabs-list"), how != Out::Hand, "{how:?}: the door of a list that hides: {:?}", names(&seen));
        assert!(seen.contains_key("new-tab"), "{how:?}: the corner has the plus beside the door");
        tops.push((top, laid(cx, &workspace)[0].1.y, seen["pane-head-100"][1], seen[if how == Out::Hand { "side-show" } else { "tabs-list" }]));
        drop(guard);
    }
}

#[gpui_kit::test]
fn a_window_that_shows_its_list_has_no_bar_row_and_begins_its_cards_where_a_window_with_none_does(cx: &mut TestAppContext) {
    // The reference of the zone: with the list beside the panes the heads are the row, and the one row of a list that is out of the layout begins its cards at the same place.
    let (guard, handle, workspace) = out(cx, 1000.0, Out::Hand, |_| {});
    let hand = (cx.update(|cx| workspace.read(cx).cards_top(1000.0)), boxes(cx, handle)["pane-head-100"][1]);
    drop(guard);
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, None, &[100], |_| {});
    let seen = boxes(cx, handle);
    let (put_away, top) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.list_put_away(1000.0), ws.cards_top(1000.0))
    });
    assert!(!put_away, "the list is in the layout");
    // The bar's buttons stand over the end of the first head (`bar_goes_over_the_heads`), so nothing here is a row of its own.
    assert!(!seen.contains_key("tab-strip") && names_a_tab(&seen).is_empty(), "no strip of tabs and no chip of a tab: {:?}", names(&seen));
    assert_eq!((top, seen["pane-head-100"][1]), hand, "no row is over the cards: they and the first head are where a window in one row has them");
}

#[gpui_kit::test]
fn the_door_of_a_list_that_hides_brings_the_drawer_and_the_list_stays_out_of_the_layout(cx: &mut TestAppContext) {
    for how in [Out::Auto, Out::Hidden] {
        let (_guard, handle, workspace) = out(cx, 1000.0, how, |_| {});
        let before = laid(cx, &workspace)[0].1;
        boxes(cx, handle);
        press(cx, handle, "tabs-list");
        let seen = boxes(cx, handle);
        let (said, away, put_away, one_row) = cx.update(|cx| {
            let ws = workspace.read(cx);
            (ws.describe_hiding(), ws.sidebar.away, ws.list_put_away(1000.0), ws.one_row(1000.0))
        });
        assert!(said.contains("drawer up (hand)"), "{how:?}: the door brought the drawer, by a hand: {said}");
        assert!(!away && put_away && one_row, "{how:?}: the list is still out of the layout and the window is still one row");
        assert!(seen.contains_key("tabs-drawer"), "{how:?}: the drawer is drawn: {:?}", names(&seen));
        assert_eq!(laid(cx, &workspace)[0].1, before, "{how:?}: the panes did not move for the drawer");
    }
}

#[gpui_kit::test]
fn the_door_of_a_list_put_away_by_a_hand_still_brings_it_back_into_the_layout(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = out(cx, 1000.0, Out::Hand, |_| {});
    boxes(cx, handle);
    press(cx, handle, "side-show");
    let seen = boxes(cx, handle);
    assert!(!cx.update(|cx| workspace.read(cx).sidebar.away), "the door brought the list back");
    assert!(seen.contains_key("side-hide") && !seen.contains_key("tabs-list"), "the list is in the layout, and a list that does not hide has no door of a drawer: {:?}", names(&seen));
}

#[gpui_kit::test]
fn a_list_at_the_right_edge_is_one_row_too_and_a_narrow_window_and_a_window_of_windows_keep_the_bar_they_had(cx: &mut TestAppContext) {
    // Mended to the new fact (his A1163a, rule 8: the third time he saw a bar row over a list that is put away): this test said that a list that hides at the RIGHT edge keeps the bar, because the panel
    // of Files stands at the left of the panes only while a bar is drawn (`files_edge`). A window whose list is put away has no row that looks like the horizontal layout at either edge, and the drawer
    // comes over it. What a hand put away before the list began to hide changes nothing. MENDED again (his A1181a, rule 8): the panel of Files is at the LEFT of the panes in that window too, as it is
    // with the list shown, and its head wears the window's buttons (`one_row::corner_of_files`).
    for left_by_a_hand in [false, true] {
        let (guard, handle, workspace) = out(cx, 1000.0, Out::Auto, move |ws| {
            ws.config.tabs_side = TabsSide::Right;
            ws.sidebar.away = left_by_a_hand;
        });
        let seen = boxes(cx, handle);
        let (one_row, put_away, top, files_at_the_left) = cx.update(|cx| {
            let ws = workspace.read(cx);
            (ws.one_row(1000.0), ws.list_put_away(1000.0), ws.cards_top(1000.0), ws.files_edge(1000.0).left())
        });
        assert!(one_row && put_away, "a hiding list at the right edge is the one answer too (put away before: {left_by_a_hand})");
        assert!(seen.contains_key("tabs-list") && !seen.contains_key("palette") && names_a_tab(&seen).is_empty(), "the door of the drawer is in the head and no bar is over it: {:?}", names(&seen));
        assert!((top - crate::design::GLASS_GUTTER).abs() < 0.5, "the cards begin the gutter under the window's top, as they do with the list at the left");
        assert!(files_at_the_left, "the panel of Files stands at the left of the panes, the other edge than the list, as it does while the list is shown");
        drop(guard);
    }
    // A list that a hand put away at the right edge is one row as it was.
    let (guard, handle, workspace) = out(cx, 1000.0, Out::Hand, |ws| ws.config.tabs_side = TabsSide::Right);
    let seen = boxes(cx, handle);
    assert!(cx.update(|cx| workspace.read(cx).one_row(1000.0)) && !seen.contains_key("palette"), "put away by a hand at the right edge it is one row: {:?}", names(&seen));
    drop(guard);
    // Under 480 points there is no list to hide: the strip is the way, `auto` or not.
    let (guard, handle, workspace) = out(cx, 479.0, Out::Auto, |_| {});
    let seen = boxes(cx, handle);
    assert!(!cx.update(|cx| workspace.read(cx).one_row(479.0)), "a window under 480 points has the strip and the bar");
    assert!(seen.contains_key("tab-strip") && !seen.contains_key("tabs-list"), "{:?}", names(&seen));
    drop(guard);
    // A window of Windows keeps its bar, which is its caption, and the door of the hiding list stands in it as it did.
    let _windows = crate::caption::pretend_windows();
    let (guard, handle, workspace) = out(cx, 1000.0, Out::Auto, |_| {});
    let seen = boxes(cx, handle);
    let (one_row, put_away) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.one_row(1000.0), ws.list_put_away(1000.0))
    });
    assert!(put_away && !one_row, "the list is out of the layout and the window of Windows is not one row (`one_row_allowed`)");
    assert!(seen.contains_key("tabs-list") && !seen.contains_key("side-show"), "the bar has the door of the drawer and not a way back: {:?}", names(&seen));
    drop(guard);
}

#[gpui_kit::test]
fn the_update_mark_has_a_place_in_the_one_row_the_dot_on_the_first_heads_door_and_the_first_line_of_its_menu(cx: &mut TestAppContext) {
    for how in [Out::Hand, Out::Auto] {
        let (_guard, handle, workspace) = out(cx, 1000.0, how, |ws| ws.update.rows = newer(2));
        let seen = boxes(cx, handle);
        assert!(seen.contains_key("update-mark-dot"), "{how:?}: the first head's door wears a dot while something is newer: {:?}", names(&seen));
        assert!(!seen.contains_key("update-mark"), "{how:?}: the chip of the bar is not drawn, there is no bar: {:?}", names(&seen));
        let door = seen["bar-more"];
        let dot = seen["update-mark-dot"];
        assert!(dot[0] >= door[0] && dot[0] + dot[2] <= door[0] + door[2] + 1.0 && dot[1] >= door[1] && dot[1] + dot[3] <= door[1] + door[3], "{how:?}: the dot is on the door: {dot:?} {door:?}");
        let groups = cx.update(|cx| workspace.read(cx).window_groups_of(100, cx));
        assert_eq!(groups[0].iter().map(|line| line.key.as_str()).collect::<Vec<_>>(), ["update-mark"], "{how:?}: the first line of the menu is the update list, in a group of its own");
        // The line opens the list that the mark opens, and shuts the menu.
        cx.update_window(handle, |_, window, cx| {
            workspace.update(cx, |ws, cx| ws.line_do(LineDo::Bar(MoreDo::Updates), 100, gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(30.0)), window, cx));
        })
        .expect("the window is open");
        settle(cx);
        assert!(cx.update(|cx| workspace.read(cx).update.list), "{how:?}: the line opened the list of what is newer");
    }
    // Nothing newer: no dot and no line.
    let (_guard, handle, workspace) = out(cx, 1000.0, Out::Auto, |_| {});
    let seen = boxes(cx, handle);
    assert!(!seen.contains_key("update-mark-dot"), "no dot while nothing is newer");
    let groups = cx.update(|cx| workspace.read(cx).window_groups_of(100, cx));
    assert!(groups.iter().flatten().all(|line| line.key != "update-mark"), "and no line");
}

#[gpui_kit::test]
fn no_door_is_drawn_at_two_places_while_the_drawer_lies_over_the_one_row(cx: &mut TestAppContext) {
    // A door is never drawn twice (his A1018): the drawer has the search and the list's menu in its own column, and the first head has the window's menu, so each name is one place. The
    // corner's plus is the one name that is drawn twice, under the drawer and in the drawer's foot, as it is for a list put away by a hand: the drawer covers the corner, and a script that
    // presses `new-tab` with the drawer up names a thing that is not there to be pressed, so it is not in this list.
    const DOORS: [&str; 6] = ["bar-more", "tabs-list", "side-show", "side-more", "side-search", "palette"];
    for how in [Out::Hand, Out::Auto, Out::Hidden] {
        let (_guard, handle, workspace) = out(cx, 1000.0, how, |_| {});
        boxes(cx, handle);
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.bring_the_drawer(cx)));
        settle(cx);
        crate::probe::start_counting_places();
        let seen = boxes(cx, handle);
        let twice: Vec<String> = crate::probe::names_at_two_places().into_iter().filter(|line| DOORS.iter().any(|door| line.starts_with(&format!("{door} ")))).collect();
        assert!(seen.contains_key("tabs-drawer"), "{how:?}: the drawer is drawn: {:?}", names(&seen));
        assert!(twice.is_empty(), "{how:?}: a door is drawn at two places: {twice:?}");
    }
}
