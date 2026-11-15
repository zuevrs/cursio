//! The list of tabs is ONE column (his A858, the study `research95_chrome_one_place`, end state A: Rex's): while the list stands in the layout its head holds the search
//! (right of the button that puts the list away) and its foot the one `...` menu (between the funnel and the plus), and the bar has neither; a window with no column in the
//! layout (the tabs along the top, a list that is put away or hides itself, a window under 480 points) keeps both at the right end of the bar, where they were. The windows are
//! GPUI's test platform with stand-in panes. What is drawn is compared with `chrome_buttons::plan`, the one place that says where a door stands, so no door is drawn twice or in
//! neither.

use super::bar::{bar_draws, bar_draws_with, keeps_room};
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::spots;
use super::*;
use crate::chrome_buttons::{self, Facts, Home};
use crate::config::{TabsLayout, TabsSide};
use crate::controls;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9971;
const SECOND: PaneId = 9972;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window `width` points wide and 700 high with the tabs in the list (unless `tweak` says otherwise before the first frame).
fn open(cx: &mut TestAppContext, width: f32, tweak: impl FnOnce(&mut Workspace) + 'static) -> Scene {
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = TabsLayout::Vertical;
                for (id, name) in [(FIRST, "first"), (SECOND, "second")] {
                    tab_of(&mut ws, &[id], name, window, cx);
                }
                ws.active = 0;
                tweak(&mut ws);
                ws
            })
        })
        .expect("a window")
    });
    settle(cx);
    (guard, handle, view)
}

/// Time passes for what eases in, and what was asked away from the window comes back.
fn settle(cx: &mut TestAppContext) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// Every control that the last frame drew, by name: its left and top edge, its width and its height.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    spots(cx, handle, "")
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

/// A press on the control of this name, as the mouse makes it: a double press, for the reason that `tab_list_hide_tests` gives (a plain press in the first row of the list is
/// also a press on the place that drags the window, which GPUI's test window cannot do); every button here takes either as a click.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    spots(cx, handle, "");
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 2, first_mouse: false }
                .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 2 }.to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
}

/// Where the plan says the doors stand in this window now, read from the window's own column and hidden set.
fn plan_now(cx: &mut TestAppContext, workspace: &Entity<Workspace>, width: f32) -> chrome_buttons::Plan {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        chrome_buttons::plan(Facts { column: ws.door_column(width), hidden: &ws.config.bar_buttons() })
    })
}

/// What is drawn is what the plan says: the names of the doors that stand at each home are all drawn, and the doors that stand at another home are not drawn at this one.
fn assert_the_doors_stand_where_the_plan_says(seen: &BTreeMap<String, [f32; 4]>, plan: chrome_buttons::Plan, what: &str) {
    for home in [Home::Head, Home::Foot, Home::Bar] {
        for name in plan.at(home) {
            assert!(seen.contains_key(name), "{what}: {name} stands at {home:?} and is drawn: {:?}", seen.keys().collect::<Vec<_>>());
        }
    }
    for (bar, column, home) in [("palette", "side-search", plan.search), ("bar-more", "side-more", plan.more)] {
        assert_eq!(seen.contains_key(bar), home == Home::Bar, "{what}: {bar} is in the bar exactly where the plan puts it there ({home:?})");
        assert_eq!(seen.contains_key(column), home == Home::Head || home == Home::Foot, "{what}: {column} is in the column exactly where the plan puts it there ({home:?})");
    }
}

/// While the list stands in the layout, at the left or at the right edge: the search is the last button of the head (right of the button that puts the list away at the left, and
/// mirrored at the right), the one menu is the middle of the foot's right group (between the funnel and the plus, `BETWEEN_BUTTONS` from the plus), and the bar has neither.
#[gpui_kit::test]
fn the_head_holds_the_search_and_the_foot_the_one_menu_while_the_list_is_shown(cx: &mut TestAppContext) {
    for side in [TabsSide::Left, TabsSide::Right] {
        let (_guard, handle, workspace) = open(cx, 1000.0, move |ws| ws.config.tabs_side = side);
        let seen = boxes(cx, handle);
        let plan = plan_now(cx, &workspace, 1000.0);
        assert_eq!((plan.search, plan.more), (Home::Head, Home::Foot), "{side:?}");
        assert_the_doors_stand_where_the_plan_says(&seen, plan, &format!("{side:?}"));
        let (list, hide, search) = (seen["sidebar"], seen["side-hide"], seen["side-search"]);
        assert!(near(search[2], controls::CONTROL) && near(search[3], controls::CONTROL), "the bar's one size: {search:?}");
        assert!(near(search[1] + search[3] / 2.0, hide[1] + hide[3] / 2.0), "the search is in the head's row, on the middle of the button that puts the list away: {search:?} {hide:?}");
        if side == TabsSide::Left {
            // 12 points of the head's own margin at the right (`HEAD_RIGHT`), and the hide button before it.
            assert!(near(search[0] + search[2], list[0] + list[2] - 12.0), "at the right end of the head: {search:?} in {list:?}");
            assert!(hide[0] + hide[2] <= search[0], "after the button that puts the list away: {hide:?} {search:?}");
        } else {
            assert!(near(search[0], list[0] + 12.0), "mirrored at a list at the right: at the left end of the head: {search:?} in {list:?}");
            assert!(search[0] + search[2] <= hide[0], "before the button that puts the list away, which is at the window's edge: {hide:?} {search:?}");
        }
        let (funnel, more, plus) = (seen["side-eye"], seen["side-more"], seen["new-tab"]);
        assert!(near(more[2], controls::CONTROL) && near(more[3], controls::CONTROL), "the same size in the foot: {more:?}");
        assert!(near(more[1] + more[3] / 2.0, plus[1] + plus[3] / 2.0), "on the middle of the foot, as the plus: {more:?} {plus:?}");
        assert!(near(more[0] + more[2] + crate::design::rhythm::BETWEEN_BUTTONS, plus[0]), "the plus follows it at the usual gap of two buttons: {more:?} {plus:?}");
        assert!(funnel[0] + funnel[2] < more[0], "the funnel is at the other end of the foot: {funnel:?} {more:?}");
    }
}

/// Where the list is not in the layout, the bar holds both, as it did: the tabs along the top (the setting), a list that is put away, and a window under 480 points, whose list
/// has no room whatever the setting says.
#[gpui_kit::test]
fn the_bar_keeps_the_search_and_the_menu_where_the_list_is_not_in_the_layout(cx: &mut TestAppContext) {
    // The tabs along the top.
    {
        let (_guard, handle, workspace) = open(cx, 1000.0, |ws| ws.config.tabs = TabsLayout::Horizontal);
        let seen = boxes(cx, handle);
        let plan = plan_now(cx, &workspace, 1000.0);
        assert_eq!((plan.search, plan.more), (Home::Bar, Home::Bar));
        assert_the_doors_stand_where_the_plan_says(&seen, plan, "horizontal");
        assert!(!seen.contains_key("side-search") && !seen.contains_key("side-more"));
    }
    // A list that was put away: the tabs are in it still, and the plan puts the doors in the bar. (A window of a Mac with the list away is in ONE row, which draws no bar, and the
    // first head's `...` has the lines: `one_row.rs`. So only what the column does not draw is read here.)
    {
        let (_guard, handle, workspace) = open(cx, 1000.0, |_| {});
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.put_the_list_away(cx)));
        let seen = boxes(cx, handle);
        let plan = plan_now(cx, &workspace, 1000.0);
        assert_eq!((plan.search, plan.more), (Home::Bar, Home::Bar));
        assert!(!seen.contains_key("side-search") && !seen.contains_key("side-more"), "no column, no doors in it: {:?}", seen.keys().collect::<Vec<_>>());
    }
    // A window of 440 points: the setting says vertical and there is no room for the list, so the tabs are along the top.
    {
        let (_guard, handle, workspace) = open(cx, 440.0, |_| {});
        let seen = boxes(cx, handle);
        let plan = plan_now(cx, &workspace, 440.0);
        assert_eq!((plan.search, plan.more), (Home::Bar, Home::Bar));
        assert_the_doors_stand_where_the_plan_says(&seen, plan, "narrow");
    }
}

/// The list at its least (200 points) still has its head's row whole: the button that puts the list away and the search, both inside the column; and the foot's three buttons.
#[gpui_kit::test]
fn the_least_column_holds_the_search_in_its_head_and_the_menu_in_its_foot(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, |_| {});
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.sidebar.width = Some(crate::sidebar::LEAST);
            cx.notify();
        })
    });
    let seen = boxes(cx, handle);
    let list = seen["sidebar"];
    assert!(near(list[2], crate::sidebar::LEAST), "the column is its least: {list:?}");
    for name in ["side-hide", "side-search", "side-eye", "side-more", "new-tab"] {
        let one = seen[name];
        assert!(one[0] >= list[0] && one[0] + one[2] <= list[0] + list[2], "{name} is inside the column: {one:?} in {list:?}");
    }
    let (funnel, more) = (seen["side-eye"], seen["side-more"]);
    assert!(funnel[0] + funnel[2] + controls::SM <= more[0], "the funnel and the menu keep a gap at the least column: {funnel:?} {more:?}");
}

/// A press on the search in the head opens the palette, as the bar's did.
#[gpui_kit::test]
fn the_search_in_the_head_opens_the_palette(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, |_| {});
    assert!(cx.update(|cx| workspace.read(cx).palette.is_none()));
    press(cx, handle, "side-search");
    assert!(cx.update(|cx| workspace.read(cx).palette.is_some()), "the search opened the palette");
}

/// The menu of the foot stands ON its button and rises from it (the foot is the last row of the window: nothing is under it), whole inside the window, at the left and at the
/// right edge, and its lines are the bar's (`more_lines`: the browser, the automations, the usage and limits and the settings).
#[gpui_kit::test]
fn the_menu_of_the_foot_rises_from_its_button_and_stays_in_the_window(cx: &mut TestAppContext) {
    for side in [TabsSide::Left, TabsSide::Right] {
        let (_guard, handle, _workspace) = open(cx, 1000.0, move |ws| ws.config.tabs_side = side);
        press(cx, handle, "side-more");
        let seen = boxes(cx, handle);
        let (button, menu) = (seen["side-more"], seen["bar-menu"]);
        assert!(menu[1] + menu[3] <= button[1] + 0.5, "{side:?}: the menu ends over its button, not on it or under it: {menu:?} over {button:?}");
        assert!(menu[1] >= 0.0 && menu[0] >= 0.0 && menu[0] + menu[2] <= 1000.0 + 0.5, "{side:?}: it is whole inside the window: {menu:?}");
        assert!(menu[1] + menu[3] >= button[1] - 8.0, "{side:?}: and it stands close to the button, not at the top of the window: {menu:?} over {button:?}");
        for line in ["bar-browser", "bar-schedules", "bar-subscriptions", "settings"] {
            assert!(seen.contains_key(line), "{side:?}: the menu has the line {line}");
        }
    }
}

/// The menu from the bar's button (the tabs along the top) opens under the bar as it did, and not above it.
#[gpui_kit::test]
fn the_menu_of_the_bar_still_opens_under_its_button(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, 1000.0, |ws| ws.config.tabs = TabsLayout::Horizontal);
    press(cx, handle, "bar-more");
    let seen = boxes(cx, handle);
    let (button, menu) = (seen["bar-more"], seen["bar-menu"]);
    assert!(menu[1] >= button[1] + button[3] / 2.0, "the menu begins under the button, not over it: {menu:?} under {button:?}");
}

/// A search that the person hid stands nowhere in the column and nowhere in the bar, and the one menu has its line (a button that is hidden is a line of it, in every window).
#[gpui_kit::test]
fn a_search_that_was_hidden_is_a_line_of_the_menu_and_stands_nowhere(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, |ws| ws.config.bar_buttons_hidden = Some(vec!["palette".to_string()]));
    let seen = boxes(cx, handle);
    assert_eq!(plan_now(cx, &workspace, 1000.0).search, Home::Menu);
    assert!(!seen.contains_key("side-search") && !seen.contains_key("palette"), "it is drawn nowhere: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(cx.update(|cx| workspace.read(cx).bar_away.borrow().contains(&"palette")), "the menu has its line");
    assert!(seen.contains_key("side-more"), "and the menu itself is where it is");
}

// ---- the bar's room (data) ----

/// The bar that has handed the search and the menu to the column keeps less at its right end, 56 points less, and draws what it draws in the same order: a room that held a
/// button before holds it still, and it holds more.
#[test]
fn a_bar_that_holds_neither_keeps_less_room_and_draws_no_search() {
    let nothing = chrome_buttons::Hidden::default();
    for room in (0..900).map(|room| room as f32) {
        let (old, carried) = (bar_draws(room, &nothing, false, true), bar_draws_with(true, room, &nothing, false, true));
        assert!(!carried.palette && carried.carried && !old.carried, "{room}: the column has the search");
        assert!(carried.files >= old.files && carried.board >= old.board && carried.project >= old.project, "{room}: a bar with fewer buttons loses none of the rest: {old:?} {carried:?}");
        assert!(!carried.away.contains(&"palette"), "{room}: the search is in the column and has no line in the menu: {:?}", carried.away);
    }
    for (files, board, project) in [(false, false, false), (true, false, false), (true, true, false), (true, true, true)] {
        let (old, carried) = (keeps_room(false, files, board, project), keeps_room(true, files, board, project));
        assert!(near(old - carried, 56.0), "the search and the one menu (28 each) are the room that the bar no longer keeps: {old} {carried}");
    }
}

/// What the person hid stays theirs where the bar has handed the search to the column: a hidden search is a line of the menu.
#[test]
fn a_bar_that_holds_neither_still_says_a_hidden_search_in_the_menu() {
    let hidden = chrome_buttons::Hidden::saved(&["palette".to_string()]);
    let carried = bar_draws_with(true, 700.0, &hidden, false, true);
    assert!(!carried.palette && carried.away.contains(&"palette"), "{carried:?}");
}
