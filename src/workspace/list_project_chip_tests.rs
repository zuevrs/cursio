//! The list of the vertical tabs has the project picker that the strip has (`build_vertical_list_project_chip`, his A983a, the answer to the first question of the design pictures,
//! «в горизонтальной есть projects, а вертикальной нет»): the title row of its head holds the strip's own chip (`strip_scope.rs`, `strip-scope-chip`; it had a second row of its own until his
//! A1283i), the list shows only the tabs of the project that the chip says (`sidebar::sections_in`, the strip's rule), and the chip's menu is the strip's menu, hung under the chip that was
//! pressed. The windows are GPUI's test platform and nothing is saved anywhere; the panes are stand-ins, each in the folder of its project (`strip_scope_tests::open_knowing` makes them).

use super::popover_kit::{click, spots};
use super::sidebar_hide_tests::press_named;
use super::strip_scope::Target;
use super::strip_scope_tests::{Places, Scene, open_knowing, pick, report, scope_of, settle, with};
use super::*;
use crate::config::{TabsHide, TabsLayout, TabsSide};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};

/// Three projects that each have tabs: `alpha` has `a one` and `a two` (places 0 and 2), `beta` has `b one` and `b two` (1 and 4), `elsewhere` has `loose` (3).
fn three(cx: &mut TestAppContext, layout: TabsLayout, places: &Places) -> Scene {
    open_knowing(cx, 1000.0, layout, places, &[places.alpha.clone(), places.beta.clone(), places.elsewhere.clone()])
}

/// What a script reads of the list: the headings it draws, and the places of the tabs it lists, top to bottom.
fn headings_and_places(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (Vec<String>, Vec<usize>) {
    let text = cx.update(|cx| view.read(cx).describe_sidebar(cx));
    let lines = || text.lines().map(str::trim);
    let headings = lines().filter_map(|line| line.strip_prefix("heading ")).map(str::to_string).collect();
    let places = lines().filter_map(|line| line.strip_prefix("row ")?.split_whitespace().next()?.parse().ok()).collect();
    (headings, places)
}

/// The box of the chip, as the frame draws it: left, top, width and height.
fn chip(cx: &mut TestAppContext, handle: AnyWindowHandle) -> [f32; 4] {
    let seen = spots(cx, handle, "strip-scope-chip");
    *seen.get("strip-scope-chip").unwrap_or_else(|| panic!("the chip is not drawn; what is: {:?}", seen.keys().collect::<Vec<_>>()))
}

/// Where the open menu hangs from, as the window keeps it.
fn hangs_from(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<(f32, f32)> {
    cx.update(|cx| view.read(cx).sidebar.menu.as_ref().map(|menu| menu.at))
}

/// A column wide enough for the chip to have its words (`strip_scope::WORDS_ROOM` beside the head's other buttons and the room of the window's own).
const WORDS_COLUMN: f32 = 360.0;

/// The list with three projects, `tabs = vertical`, in a column that holds the chip's words: the title row has the chip `All projects`; choosing alpha in its menu leaves only alpha's tabs and no
/// heading; the strip's chip and the list's chip say the same.
#[gpui_kit::test]
fn the_list_has_the_strips_chip_in_its_title_row_and_its_menu_leaves_only_the_tabs_of_the_project_it_picks(cx: &mut TestAppContext) {
    let places = Places::new("list-chip");
    let row = bar_row();
    let (list_at_rest, list_with_alpha) = {
        let (_guard, handle, view) = three(cx, TabsLayout::Vertical, &places);
        with(cx, handle, &view, |ws, _, cx| {
            ws.sidebar.choose(TabsSide::Left, WORDS_COLUMN);
            cx.notify();
        });
        settle(cx);
        // Mended to the new fact (his A1283i, rule 8): the chip stood in a second row of the head, 36 points under the bar's row; it stands in the title row now and the list begins under that one
        // row, so what is read is that the chip is in the row, inside the column, and drawn over none of the rows of the list.
        let seen = spots(cx, handle, "");
        let (at_rest, list) = (chip(cx, handle), seen["side-list"]);
        assert!(at_rest[1] + at_rest[3] <= row, "the chip is in the title row: {at_rest:?} (the row is {row} points)");
        assert!(list[1] >= row && at_rest[1] + at_rest[3] <= list[1], "the list begins under the one row and the chip is drawn over none of its rows: {list:?}");
        assert!(at_rest[0] + at_rest[2] <= WORDS_COLUMN, "the chip is inside the column: {at_rest:?}");
        assert!(report(cx, &view).starts_with("strip scope: All projects (5 of 5 tabs in the list)\n"), "the chip says `All projects`: {}", report(cx, &view));
        let (headings, places_listed) = headings_and_places(cx, &view);
        assert_eq!(headings, ["alpha", "beta", "elsewhere"], "at rest the list is as it was: one heading for each project");
        assert_eq!(places_listed, [0, 2, 1, 4, 3], "and every tab");
        assert!(seen.keys().filter(|name| name.starts_with("side-heading-")).count() == 3, "{:?}", seen.keys().collect::<Vec<_>>());

        // A press on the chip opens the strip's menu, under the chip that was pressed and not under the strip's left edge. The chip is in the title row, which takes the window by a press, and the
        // test window takes a single press there for a move that it cannot make: the press is a double one, as every press on a button of the head is (`press_named`).
        press_named(cx, handle, "strip-scope-chip");
        settle(cx);
        let menu = spots(cx, handle, "strip-scope-");
        for name in ["strip-scope-filter", "strip-scope-all", "strip-scope-row-0", "strip-scope-row-1", "strip-scope-row-2", "strip-scope-open-folder", "strip-scope-add-computer"] {
            assert!(menu.contains_key(name), "{name} is a line of the menu: {:?}", menu.keys().collect::<Vec<_>>());
        }
        // MENDED to the new fact (his A1146d, rule 8): the line `Past sessions…` is gone; the list holds the past sessions as rows, and its funnel has the switch.
        assert!(!menu.contains_key("strip-scope-earlier"), "the menu has no line for the sessions: {:?}", menu.keys().collect::<Vec<_>>());
        // The menu's left edge is no longer pinned to the chip's (a pin of a place, deleted with the change that hung the menu from the rows' own left edge, so that it covers the titles under it whole).
        assert_eq!(hangs_from(cx, &view).map(|at| at.1), Some(at_rest[1] + at_rest[3] + 2.0), "the menu hangs two points under the chip");
        assert!(menu["strip-scope-filter"][1] >= at_rest[1] + at_rest[3], "its field is under the chip: {:?} {at_rest:?}", menu["strip-scope-filter"]);

        // Alpha is the first row: only its tabs are in the list, and no heading says which project they are of.
        click(cx, handle, "strip-scope-", "strip-scope-row-0");
        settle(cx);
        assert_eq!(scope_of(cx, &view), Some(places.alpha.clone()));
        assert_eq!(hangs_from(cx, &view), None, "the menu is shut");
        let (headings, places_listed) = headings_and_places(cx, &view);
        assert_eq!(places_listed, [0, 2], "only the tabs of alpha");
        assert!(headings.is_empty(), "and no heading: {headings:?}");
        let seen = spots(cx, handle, "");
        assert!(!seen.keys().any(|name| name.starts_with("side-heading-")), "none is drawn: {:?}", seen.keys().collect::<Vec<_>>());
        assert!(report(cx, &view).starts_with("strip scope: alpha (2 of 5 tabs in the list)\n"), "{}", report(cx, &view));
        assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), 5, "no tab was closed");
        let with_alpha = chip(cx, handle);
        assert_eq!((with_alpha[0], with_alpha[1], with_alpha[3]), (at_rest[0], at_rest[1], at_rest[3]), "the chip does not move");
        assert_eq!(seen["side-list"][1], list[1], "nor does the list");

        // The way out is the menu's first row, and the list is as it was.
        pick(cx, handle, &view, Target::All);
        assert_eq!(headings_and_places(cx, &view).1, [0, 2, 1, 4, 3]);
        (at_rest[2], with_alpha[2])
    };
    // The strip's chip says the same: as wide for the same words, at rest and with alpha (the words differ in width, so a width that is the same is the same words).
    let (strip_at_rest, strip_with_alpha) = {
        let (_guard, handle, view) = three(cx, TabsLayout::Horizontal, &places);
        let at_rest = chip(cx, handle)[2];
        pick(cx, handle, &view, Target::Project(places.alpha.clone()));
        (at_rest, chip(cx, handle)[2])
    };
    assert!(list_with_alpha < list_at_rest, "`alpha` is shorter than `All projects`: {list_with_alpha} {list_at_rest}");
    // MENDED to the new fact (rule 8; `pack_horizontal_bar_like_rex_1127`, his A1146c/g): the strip's chip is a capsule with its own room before the words (`controls::CAPSULE_ROOM`) and the list's chip is the
    // control's box, so the two are not as wide as each other any more (a width is a pin of look). What is the same is the words, and what they add to the width is: the same in both.
    assert!(
        ((strip_at_rest - strip_with_alpha) - (list_at_rest - list_with_alpha)).abs() < 0.5,
        "the strip's chip and the list's chip say the same words: {strip_at_rest} {strip_with_alpha} {list_at_rest} {list_with_alpha}"
    );
}

/// A chip with no room for its words does not say which project the list is narrowed to (its tip does), so the one group that is left keeps its heading, in the usual column and in the narrowest;
/// a chip that has its words, in the title row of a wide column or in the row of its own that the capsule of Back and Forward gives it, says it, and the list has no heading then (his A1283i).
#[gpui_kit::test]
fn a_list_narrowed_by_a_chip_with_no_words_names_the_project_by_a_heading_and_one_with_its_words_does_not(cx: &mut TestAppContext) {
    let places = Places::new("list-chip-heading");
    for (column, capsule, headed) in [(crate::sidebar::WIDTH, false, true), (crate::sidebar::LEAST, false, true), (WORDS_COLUMN, false, false), (crate::sidebar::WIDTH, true, false)] {
        let (_guard, handle, view) = three(cx, TabsLayout::Vertical, &places);
        with(cx, handle, &view, |ws, _, cx| {
            ws.config.nav_buttons = capsule;
            ws.sidebar.choose(TabsSide::Left, column);
            cx.notify();
        });
        settle(cx);
        pick(cx, handle, &view, Target::Project(places.alpha.clone()));
        let (headings, listed) = headings_and_places(cx, &view);
        assert_eq!(listed, [0, 2], "a column of {column}, capsule {capsule}: only the tabs of alpha");
        let names: Vec<String> = if headed { vec!["alpha".to_string()] } else { Vec::new() };
        assert_eq!(headings, names, "a column of {column}, capsule {capsule}: the heading says the project when the chip has no words, and is not drawn when it has them");
        // Taking the project away gives the list its headings back, one for each project, whatever the chip's form.
        pick(cx, handle, &view, Target::All);
        assert_eq!(headings_and_places(cx, &view).0, ["alpha", "beta", "elsewhere"], "a column of {column}, capsule {capsule}: all projects, each with its heading");
    }
}

/// The menu is taken from the chip that was pressed: a list at the right has its chip at the right edge, and the menu hangs in that column, not at the strip's left edge.
#[gpui_kit::test]
fn the_menu_hangs_in_the_column_of_the_chip_that_was_pressed_wherever_the_list_stands(cx: &mut TestAppContext) {
    let places = Places::new("list-chip-side");
    for (side, left) in [(TabsSide::Left, 0.0), (TabsSide::Right, 1000.0 - crate::sidebar::WIDTH)] {
        let (_guard, handle, view) = three(cx, TabsLayout::Vertical, &places);
        with(cx, handle, &view, |ws, _, cx| {
            ws.config.tabs_side = side;
            ws.tabs_side_changed(side, cx);
        });
        settle(cx);
        let at_rest = chip(cx, handle);
        // Mended to the new fact (his A1283i, rule 8): the chip was 12 points inside the column's edge in a row of its own; it stands in the title row beside the head's buttons now, so what is read is
        // that it is inside its own column, whichever edge that is.
        assert!(at_rest[0] >= left && at_rest[0] + at_rest[2] <= left + crate::sidebar::WIDTH, "{side:?}: the chip is inside the column: {at_rest:?}");
        press_named(cx, handle, "strip-scope-chip");
        settle(cx);
        // Mended to the new fact (rule 8): the menu hangs from the left edge of the rows of the column and not from the chip's own left, so that it is as wide as the rows and covers them whole.
        // What is read is that it begins inside the column of the chip that was pressed, whichever edge that is, and under the chip.
        let (x, y) = hangs_from(cx, &view).unwrap_or_else(|| panic!("{side:?}: the menu is open"));
        assert!(x >= left && x < left + crate::sidebar::WIDTH, "{side:?}: the menu begins inside the column of the chip that was pressed: {x} in {left}..");
        assert_eq!(y, at_rest[1] + at_rest[3] + 2.0, "{side:?}: under the chip that was pressed");
    }
}

/// One project on the computer: the chip is drawn all the same, and its menu lists that project and the doors, with no `All projects` row (it would only say the project again).
#[gpui_kit::test]
fn with_one_project_the_chip_is_drawn_and_its_menu_lists_that_project_and_the_doors(cx: &mut TestAppContext) {
    let places = Places::new("list-chip-one");
    let (_guard, handle, view) = open_knowing(cx, 1000.0, TabsLayout::Vertical, &places, std::slice::from_ref(&places.alpha));
    // Every tab is in alpha's folder.
    with(cx, handle, &view, |ws, _, cx| {
        for ix in 0..ws.tabs.len() {
            let pane = ws.tabs[ix].focused;
            ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(places.alpha.join("src")));
        }
        ws.projects.at = None;
        ws.projects.reading = None;
        ws.follow_projects(cx);
    });
    settle(cx);
    let at_rest = chip(cx, handle);
    assert!(at_rest[2] > 0.0 && at_rest[3] > 0.0, "the chip is drawn: {at_rest:?}");
    assert_eq!(headings_and_places(cx, &view), (Vec::<String>::new(), vec![0, 1, 2, 3, 4]), "one project is one group, which has no heading");
    press_named(cx, handle, "strip-scope-chip");
    settle(cx);
    let menu = spots(cx, handle, "strip-scope-");
    for name in ["strip-scope-filter", "strip-scope-row-0", "strip-scope-open-folder", "strip-scope-add-computer"] {
        assert!(menu.contains_key(name), "{name} is a line of the menu: {:?}", menu.keys().collect::<Vec<_>>());
    }
    assert!(!menu.contains_key("strip-scope-earlier"), "and none for the sessions (his A1146d): {:?}", menu.keys().collect::<Vec<_>>());
    assert!(!menu.contains_key("strip-scope-all"), "`All projects` would only say the project again: {:?}", menu.keys().collect::<Vec<_>>());
    assert!(!menu.contains_key("strip-scope-row-1"), "alpha is the one project: {:?}", menu.keys().collect::<Vec<_>>());
}

/// What is shown is what is walked: ⌘1 to ⌘9 and the steps of the arrows go over the narrowed list, and so do they for a list that hides in its drawer, which is the list's own column with
/// the chip in its head (his A1018) and shows the tabs that the chip says.
#[gpui_kit::test]
fn the_keys_walk_the_narrowed_list_and_so_does_the_drawer_of_a_hiding_list_which_has_the_chip(cx: &mut TestAppContext) {
    let places = Places::new("list-chip-keys");
    let (_guard, handle, view) = three(cx, TabsLayout::Vertical, &places);
    let order = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| view.read(cx).listed_tabs(window, cx)).expect("the window is open");
    assert_eq!(order(cx), Some(vec![0, 2, 1, 4, 3]), "at rest the keys count down the list as it is");
    pick(cx, handle, &view, Target::Project(places.beta.clone()));
    spots(cx, handle, "");
    assert_eq!(order(cx), Some(vec![1, 4]), "with beta chosen the list has two tabs and the keys count those");
    // ⌘2 is the second row of the list (`SelectTab` counts from 0), which is not the second tab of the window; the arrow after the last row goes round to the first.
    with(cx, handle, &view, |ws, window, cx| ws.on_select_tab(&crate::actions::SelectTab(1), window, cx));
    assert_eq!(cx.update(|cx| view.read(cx).active), 4, "⌘2 goes to the second tab of the narrowed list");
    with(cx, handle, &view, |ws, window, cx| ws.on_select_tab(&crate::actions::SelectTab(2), window, cx));
    assert_eq!(cx.update(|cx| view.read(cx).active), 4, "⌘3 has no row: nothing moves, and a tab that is not listed is not gone to");
    with(cx, handle, &view, |ws, window, cx| ws.step_tab(1, window, cx));
    assert_eq!(cx.update(|cx| view.read(cx).active), 1, "the next tab after the last row of the list is its first, and never a tab of another project");
    // Mended to the new fact by his A1018 (rule 8): a list that hides itself had a drawer with no chip, which showed and walked every tab whatever the scope was. The drawer is the list's own
    // column now, with the chip in its head, so it is narrowed by the scope as the list is, and the keys count the rows that it shows.
    with(cx, handle, &view, |ws, _, cx| {
        ws.config.tabs_hide = TabsHide::Auto;
        cx.notify();
    });
    spots(cx, handle, "");
    assert_eq!(scope_of(cx, &view), Some(places.beta.clone()), "the scope is as it was");
    assert_eq!(order(cx), Some(vec![1, 4]), "the drawer shows the tabs of the chosen project, and the keys count those");
    with(cx, handle, &view, |ws, _, cx| ws.bring_the_drawer(cx));
    settle(cx);
    let seen = spots(cx, handle, "");
    assert!(seen.contains_key("strip-scope-chip"), "the drawer has the chip that says why the list is short: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(seen.contains_key("side-tab-1") && seen.contains_key("side-tab-4"), "the drawer lists the two tabs of beta: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(!seen.contains_key("side-tab-0") && !seen.contains_key("side-tab-2") && !seen.contains_key("side-tab-3"), "and none of the others: {:?}", seen.keys().collect::<Vec<_>>());
}

/// A chosen project with no tab in the list keeps the list's own empty word: the eye on (only what goes on is listed) and a project chosen leaves nothing, and the block that says so is
/// the one the list always had.
#[gpui_kit::test]
fn a_chosen_project_with_no_tab_in_the_list_keeps_the_lists_own_empty_word(cx: &mut TestAppContext) {
    let places = Places::new("list-chip-empty");
    let (_guard, handle, view) = three(cx, TabsLayout::Vertical, &places);
    pick(cx, handle, &view, Target::Project(places.alpha.clone()));
    assert!(!spots(cx, handle, "side-empty").contains_key("side-empty"), "with tabs listed there is no empty word");
    with(cx, handle, &view, |ws, _, cx| ws.toggle_activity(cx));
    settle(cx);
    let seen = spots(cx, handle, "");
    assert!(seen.contains_key("side-empty"), "the list's own word: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(seen.contains_key("strip-scope-chip"), "and the chip is still there to take the project away: {:?}", seen.keys().collect::<Vec<_>>());
    assert_eq!(headings_and_places(cx, &view).1, Vec::<usize>::new());
}

/// The narrowest column, 200 points, has the chip as the folder alone (the head's buttons and the room of the window's own leave it no more), and a name that is far too long for any form is
/// no wider than the chip is: the chip stays inside the column and where it stood.
#[gpui_kit::test]
fn the_chip_fits_the_narrowest_column_whatever_the_name_of_the_project(cx: &mut TestAppContext) {
    let mut places = Places::new("list-chip-narrow");
    places.elsewhere = places.base.join("a-project-whose-name-is-far-too-long-for-the-narrowest-column");
    std::fs::create_dir_all(places.elsewhere.join("src")).expect("a folder");
    let (_guard, handle, view) = three(cx, TabsLayout::Vertical, &places);
    with(cx, handle, &view, |ws, _, cx| {
        ws.sidebar.choose(TabsSide::Left, crate::sidebar::LEAST);
        cx.notify();
    });
    settle(cx);
    let at_rest = chip(cx, handle);
    assert!(at_rest[0] + at_rest[2] <= crate::sidebar::LEAST, "the chip fits the column: {at_rest:?}");
    pick(cx, handle, &view, Target::Project(places.elsewhere.clone()));
    let long = chip(cx, handle);
    assert_eq!((long[0], long[1], long[2]), (at_rest[0], at_rest[1], at_rest[2]), "a project with a long name does not move or widen the chip: {long:?} {at_rest:?}");
}

/// A right press on the list's chip opens the project's own menu (its lock and its colour), as it does on the bar's chip: for the project of the tab in front while none is chosen, and
/// for the project that is chosen after that. The column's own row does not take the press.
#[gpui_kit::test]
fn a_right_press_on_the_lists_chip_opens_the_projects_own_menu(cx: &mut TestAppContext) {
    let places = Places::new("list-chip-right");
    let (_guard, handle, view) = three(cx, TabsLayout::Vertical, &places);
    let menu_layer = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).sidebar.menu.as_ref().map(|menu| menu.layer));
    let right_press = |cx: &mut TestAppContext| {
        let at = chip(cx, handle);
        let position = gpui_kit::point(gpui_kit::px(at[0] + at[2] / 2.0), gpui_kit::px(at[1] + at[3] / 2.0));
        cx.update_window(handle, |_, window, cx| {
            let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Right, position, modifiers: Default::default(), click_count: 1, first_mouse: false };
            let _ = window.dispatch_event(down.to_platform_input(), cx);
            let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Right, position, modifiers: Default::default(), click_count: 1 };
            let _ = window.dispatch_event(up.to_platform_input(), cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        settle(cx);
    };
    assert_eq!(menu_layer(cx), None, "no menu is open to begin with");
    right_press(cx);
    assert_eq!(menu_layer(cx), Some("project-menu"), "the project's own menu, and not the chip's list of projects");
    let drawn = spots(cx, handle, "project-menu");
    assert!(drawn.contains_key("project-menu-lock") && drawn.contains_key("project-menu-colour"), "{:?}", drawn.keys().collect::<Vec<_>>());
    with(cx, handle, &view, |ws, window, cx| ws.close_tab_menu(window, cx));
    settle(cx);
    pick(cx, handle, &view, Target::Project(places.beta.clone()));
    right_press(cx);
    assert_eq!(menu_layer(cx), Some("project-menu"), "the same with a project chosen");
    assert_eq!(scope_of(cx, &view), Some(places.beta.clone()), "and the press did not change the scope");
}
