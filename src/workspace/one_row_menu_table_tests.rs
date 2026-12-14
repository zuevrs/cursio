//! The window's one menu, state by state (the table that its rules are read from): which of the list's own lines it has (the one for the Sessions and the one for the filter of the
//! list), and which of its buttons are drawn (the bar's or the first head's `bar-more`, the foot's `side-more`). Every state is a real window, read after its frame, and the three
//! settings of the top row (`chrome`) are asked in each: they change what the corner draws, never what this menu is. The lines that every state has (the automations, the usage, the
//! settings) are pinned once, in `menu` below, which every state goes through.
//!
//! The rules (his A1405): a list that is out of the layout and has its edge (a hand put it away, or it hides) is brought by the pointer, by the corner's door, by its key and by the
//! palette, and the foot of its drawer holds this same menu, so the menu has no line for the Sessions and none for the filter, and the first head draws no button of it while nothing in it is
//! live. A newer version, or a problem that nobody has looked at, brings the button back with a dot for as long as it is live.
//!
//! A child of the file of the one row's tests: its window, its helpers and its words.

use super::super::bar_menu::more_lines;
use super::super::one_row::window_door_is_drawn;
use super::*;
use crate::config::{ChromeShows, TabsHide, TabsSide};

const TOP_ROW: [ChromeShows; 3] = [ChromeShows::Always, ChromeShows::Hover, ChromeShows::Hidden];

/// How the list of the tabs stands in a window whose tabs are in a list.
#[derive(Clone, Copy, Debug)]
enum List {
    /// In the layout, beside the panes.
    Shown,
    /// Put away by a hand: its edge brings it.
    Hand,
    /// `tabs_hide = auto`: it hides and comes with the pointer at the edge.
    Hides,
    /// `tabs_hide = hidden`: it hides and comes only with a door, a key or a swipe.
    Hidden,
}

/// What the one menu is in a window's last frame: whether it has a line for the Sessions and one for the filter of the list, and which of the buttons that open it are drawn.
#[derive(Debug, PartialEq, Eq)]
struct Menu {
    sessions: bool,
    filter: bool,
    buttons: Vec<&'static str>,
}

/// The menu that a window has, from the lines it would show and the names its last frame drew.
fn menu(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> Menu {
    let seen = boxes(cx, handle);
    let keys: Vec<&'static str> = cx.update(|cx| more_lines(&workspace.read(cx).more_facts(cx)).into_iter().map(|line| line.key).collect());
    for door in ["bar-schedules", "bar-subscriptions", "settings"] {
        assert!(keys.contains(&door), "{door} is a line of the menu in every state: {keys:?}");
    }
    Menu {
        sessions: keys.contains(&"sessions"),
        filter: keys.contains(&"side-eye"),
        buttons: ["bar-more", "side-more"].into_iter().filter(|name| seen.contains_key(*name)).collect(),
    }
}

fn is(sessions: bool, filter: bool, buttons: &[&'static str]) -> Menu {
    Menu { sessions, filter, buttons: buttons.to_vec() }
}

/// A window `width` points wide with the tabs as `layout` says, the list as `list` says at the edge `side`, and the top row as `chrome` says.
fn scene_of(cx: &mut TestAppContext, width: f32, layout: TabsLayout, list: List, side: TabsSide, chrome: ChromeShows) -> Scene {
    open(cx, width, layout, None, &[100], move |ws| {
        ws.config.tabs_side = side;
        ws.config.chrome = Some(chrome);
        match list {
            List::Shown => {}
            List::Hand => ws.sidebar.away = true,
            List::Hides => ws.config.tabs_hide = TabsHide::Auto,
            List::Hidden => ws.config.tabs_hide = TabsHide::Hidden,
        }
    })
}

/// The menu of one such window, which is closed again before the next is opened.
fn state(cx: &mut TestAppContext, width: f32, layout: TabsLayout, list: List, side: TabsSide, chrome: ChromeShows) -> Menu {
    let (_guard, handle, workspace) = scene_of(cx, width, layout, list, side, chrome);
    menu(cx, handle, &workspace)
}

// Mended to the right fact (his A1405, rule 8): the table said that the bar's button is drawn in every setting of the top row, but `hover` and `hidden` take the whole row away at rest
// (`ChromeShows::conceals`), so a frame at rest has no `bar-more` in them while the menu is the same; the button is read where the row is drawn, and every state that differs is told at the end.
#[gpui_kit::test]
fn tabs_along_the_top_and_a_list_in_the_layout_have_no_line_for_the_list_and_one_button_of_the_menu(cx: &mut TestAppContext) {
    let mut differs = Vec::new();
    for chrome in TOP_ROW {
        let in_the_row: &[&'static str] = if chrome.conceals() { &[] } else { &["bar-more"] };
        let top = state(cx, 1000.0, TabsLayout::Horizontal, List::Shown, TabsSide::Left, chrome);
        if top != is(false, false, in_the_row) {
            differs.push(format!("tabs along the top, toolbar {chrome:?}: the bar has the button where the row is drawn and the menu has no line for a list: {top:?}"));
        }
        for side in [TabsSide::Left, TabsSide::Right] {
            let beside = state(cx, 1000.0, TabsLayout::Vertical, List::Shown, side, chrome);
            if beside != is(false, false, &["side-more"]) {
                differs.push(format!("a list in the layout: its foot has the button and the bar none, at {side:?}, toolbar {chrome:?}: {beside:?}"));
            }
        }
    }
    assert!(differs.is_empty(), "{differs:#?}");
}

// Mended to the new fact (his A1405, rule 8): the first head had the menu's button with a line for the Sessions and one for the filter; the list is brought by its edge, so the menu has
// neither line, and the first head has no button of it while nothing in it is live.
#[gpui_kit::test]
fn a_list_that_is_out_of_the_layout_has_no_line_for_the_sessions_or_the_filter_and_no_button_of_the_menu_while_nothing_is_live(cx: &mut TestAppContext) {
    for list in [List::Hand, List::Hides, List::Hidden] {
        for side in [TabsSide::Left, TabsSide::Right] {
            for chrome in TOP_ROW {
                let out = state(cx, 1000.0, TabsLayout::Vertical, list, side, chrome);
                assert_eq!(out, is(false, false, &[]), "the list is {list:?} at {side:?}, toolbar {chrome:?}");
            }
        }
    }
}

#[gpui_kit::test]
fn a_window_under_480_points_keeps_the_bar_and_its_menu_whatever_the_list_is_said_to_do(cx: &mut TestAppContext) {
    for list in [List::Shown, List::Hand, List::Hides] {
        let narrow = state(cx, 479.0, TabsLayout::Vertical, list, TabsSide::Left, ChromeShows::Always);
        assert_eq!(narrow, is(false, false, &["bar-more"]), "479 points, the list is {list:?}: there is no list to bring, so the strip has the bar");
    }
}

// Mended to the new fact (his A1405, rule 8): the first head kept its button beside the drawer's foot; it has none while nothing is live, and the foot's menu holds the doors that are left.
#[gpui_kit::test]
fn the_drawer_of_a_list_that_is_put_away_has_the_menu_in_its_foot_with_the_doors_that_nothing_else_has(cx: &mut TestAppContext) {
    for list in [List::Hand, List::Hides] {
        let (_guard, handle, workspace) = scene_of(cx, 1000.0, TabsLayout::Vertical, list, TabsSide::Left, ChromeShows::Always);
        boxes(cx, handle);
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.bring_the_drawer(cx)));
        let drawn = menu(cx, handle, &workspace);
        assert!(cx.update(|cx| workspace.read(cx).drawer_is_drawn()), "{list:?}: the drawer is drawn for this look");
        assert_eq!(drawn, is(false, false, &["side-more"]), "{list:?}: the drawer's foot has the funnel and the menu, and the first head has no button of it");
        press(cx, handle, "side-more");
        let opened = boxes(cx, handle);
        for door in ["bar-schedules", "bar-subscriptions", "settings"] {
            assert!(opened.contains_key(door), "{list:?}: the foot's menu has {door}, a door that the list's edge does not bring: {:?}", names(&opened));
        }
    }
}

// Mended to the new fact (his A1405, rule 8): Zen had both lines, one for the filter of a list that is not there; the filter has no line in any window, and the Sessions keep theirs where no
// edge brings a list, so the first head keeps its button.
#[gpui_kit::test]
fn zen_has_no_list_to_bring_so_its_menu_keeps_the_line_for_the_sessions_in_the_first_head(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene_of(cx, 1000.0, TabsLayout::Vertical, List::Shown, TabsSide::Left, ChromeShows::Always);
    boxes(cx, handle);
    run(cx, handle, &workspace, Command::ZenMode);
    assert!(cx.update(|cx| workspace.read(cx).zen_on()), "the window is in Zen");
    assert_eq!(menu(cx, handle, &workspace), is(true, false, &["bar-more"]), "Zen: one row with no list and no edge");
}

// Mended to the new fact (his A1405, rule 8): a window of Windows has its bar, which is its caption, with the button in it; the lines for the Sessions and the filter are none there either,
// for the edge of its list brings the list.
#[gpui_kit::test]
fn a_window_of_windows_keeps_its_bar_and_the_button_in_it_with_a_list_that_is_put_away(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    for list in [List::Hand, List::Hides] {
        let caption = state(cx, 1000.0, TabsLayout::Vertical, list, TabsSide::Left, ChromeShows::Always);
        assert_eq!(caption, is(false, false, &["bar-more"]), "Windows, the list is {list:?}: the bar is the caption and has the button");
    }
}

/// What a window of a list that is out of the layout draws of the button of the first head and of its dots, by name.
fn live_marks(seen: &std::collections::BTreeMap<String, [f32; 4]>) -> Vec<&'static str> {
    ["bar-more", "update-mark-dot", "bar-more-notices-dot"].into_iter().filter(|name| seen.contains_key(*name)).collect()
}

/// A problem that nobody has looked at: the line of the foot said that something went wrong.
fn a_problem(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.notice_of_the_foot("The config was not saved", true, cx)));
}

#[gpui_kit::test]
fn what_is_live_brings_the_button_of_the_first_head_back_with_a_dot_for_as_long_as_it_is_live(cx: &mut TestAppContext) {
    for list in [List::Hand, List::Hides, List::Hidden] {
        for side in [TabsSide::Left, TabsSide::Right] {
            let what = format!("the list is {list:?} at {side:?}");
            let (_guard, handle, workspace) = scene_of(cx, 1000.0, TabsLayout::Vertical, list, side, ChromeShows::Always);
            assert_eq!(live_marks(&boxes(cx, handle)), Vec::<&str>::new(), "{what}: nothing is live, so no button and no dot");
            // A newer version: the button and the quiet green dot of good news.
            cx.update(|cx| workspace.update(cx, |ws, cx| {
                ws.update.rows = super::hidden::newer(1);
                cx.notify();
            }));
            assert_eq!(live_marks(&boxes(cx, handle)), ["bar-more", "update-mark-dot"], "{what}: a newer version brings the button back with its dot");
            cx.update(|cx| workspace.update(cx, |ws, cx| {
                ws.update.rows = Vec::new();
                cx.notify();
            }));
            assert_eq!(live_marks(&boxes(cx, handle)), Vec::<&str>::new(), "{what}: and it goes when nothing is newer");
            // A problem that nobody has looked at: the button with the dot that says so.
            a_problem(cx, &workspace);
            assert_eq!(live_marks(&boxes(cx, handle)), ["bar-more", "bar-more-notices-dot"], "{what}: a problem nobody has looked at brings the button back with its dot");
            // Both: the one dot is the newer version's, and the menu has both lines.
            cx.update(|cx| workspace.update(cx, |ws, cx| {
                ws.update.rows = super::hidden::newer(2);
                cx.notify();
            }));
            assert_eq!(live_marks(&boxes(cx, handle)), ["bar-more", "update-mark-dot"], "{what}: with both the dot is the newer version's");
            cx.update(|cx| workspace.update(cx, |ws, cx| {
                ws.update.rows = Vec::new();
                ws.notices_list.list.see_all();
                cx.notify();
            }));
            assert_eq!(live_marks(&boxes(cx, handle)), Vec::<&str>::new(), "{what}: once the problem has been looked at the button is gone again");
        }
    }
}

#[test]
fn the_button_of_the_first_head_is_drawn_where_no_edge_brings_the_list_or_something_is_live() {
    for (edge, live, drawn) in [(false, false, true), (false, true, true), (true, false, false), (true, true, true)] {
        assert_eq!(window_door_is_drawn(edge, live), drawn, "the list has an edge: {edge}, something is live: {live}");
    }
}
