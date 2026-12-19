//! The list of tabs is ONE column (his A858, the study `research95_chrome_one_place`, end state A: Rex's): while the list stands in the layout its head holds the search
//! (right of the button that puts the list away) and its foot the one `...` menu (between the funnel and the plus), and the bar has neither; a window with no column in the
//! layout (the tabs along the top, a list that is put away or hides itself, a window under 480 points) keeps both at the right end of the bar, where they were. The windows are
//! GPUI's test platform with stand-in panes. What is drawn is compared with `chrome_buttons::plan`, the one place that says where a door stands, so no door is drawn twice or in
//! neither.

use super::bar::{bar_draws, bar_draws_with, keeps_room};
use super::door_tests::{quiet_workspace, tab_of};
use super::plus_door_tests::right_press;
use super::popover_kit::{click, drawn, spots};
use super::*;
use crate::chrome_buttons::{self, Facts, Home};
use crate::config::{TabsLayout, TabsSide};
use crate::controls;
use crate::wire::{AgentState, PaneStatus};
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

/// `near` for what the chip of the mark is made of: a probe writes a box in whole points, and the chip of two things is 69.5 across (read as 70), so its width, and the edge that
/// follows from it, are read to within a point.
fn near_a_point(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.0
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
        let waits = ws.board_alerts(&ws.agents(cx), cx).total() > 0;
        chrome_buttons::plan(Facts { column: ws.door_column(width), hidden: &ws.config.bar_buttons(), update: ws.update_mark_count() > 0, waits })
    })
}

/// What the server says of the agent in the pane `pane` when it asks the person something: the tab of that pane then waits for the person, and the Board counts it.
fn asks(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| {
            terminal.status = Some(PaneStatus {
                state: AgentState::Waiting,
                message: None,
                serial: 1,
                task: None,
                activity: None,
                agent: Some("claude".to_string()),
                subagents: Vec::new(),
                session: None,
                doing: None,
            });
        });
        workspace.update(cx, |_, cx| cx.notify());
    });
    settle(cx);
}

/// What the person's file says when the Board's button is hidden, as the calm set does for a person who never chose (a window of a test hides nothing unless it is told to).
fn the_calm_bar(ws: &mut Workspace) {
    ws.config.bar_buttons_hidden = Some(vec!["bar-board".to_string()]);
}

/// `count` newer things, as the notice tells them: the same row `count` times, so that the marks are the app's.
fn newer(count: usize) -> Vec<update_notice::Newer> {
    let one = update_notice::Newer {
        name: "Cursio".to_string(),
        installed: "0.1.0-alpha.1".to_string(),
        newest: "0.1.0-alpha.2".to_string(),
        action: update_notice::Action::OpenPage("https://example.invalid/releases/latest".to_string()),
    };
    vec![one; count]
}

/// Whether two boxes (left, top, width, height) share some area, by more than the rounding of a point that a box is read to.
fn cross(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] + 0.5 < b[0] + b[2] && b[0] + 0.5 < a[0] + a[2] && a[1] + 0.5 < b[1] + b[3] && b[1] + 0.5 < a[1] + a[3]
}

/// Whether the box `inner` (left, top, width, height) stands inside `outer`, to within the rounding of a point that a box is read to.
fn inside(inner: [f32; 4], outer: [f32; 4]) -> bool {
    inner[0] + 0.5 >= outer[0] && inner[1] + 0.5 >= outer[1] && inner[0] + inner[2] <= outer[0] + outer[2] + 0.5 && inner[1] + inner[3] <= outer[1] + outer[3] + 0.5
}

/// What is drawn is what the plan says: the names of the doors that stand at each home are all drawn, and the doors that stand at another home are not drawn at this one.
fn assert_the_doors_stand_where_the_plan_says(seen: &BTreeMap<String, [f32; 4]>, plan: chrome_buttons::Plan, what: &str) {
    for home in [Home::Head, Home::Foot, Home::Bar, Home::Funnel] {
        // The bar's Board button is also a matter of the room it has: where it stands in the bar is the plan's, whether it is drawn is `bar_draws_with`'s (read below).
        for name in plan.at(home).into_iter().filter(|name| *name != "bar-board") {
            assert!(seen.contains_key(name), "{what}: {name} stands at {home:?} and is drawn: {:?}", seen.keys().collect::<Vec<_>>());
        }
    }
    // The Board's count: by the funnel exactly where the plan puts it, and never in the bar then; where the plan puts it in the bar nothing stands by the funnel.
    assert_eq!(seen.contains_key("side-eye-badge"), plan.board == Some(Home::Funnel), "{what}: the count by the funnel is drawn exactly where the plan puts it ({:?})", plan.board);
    if plan.board == Some(Home::Funnel) {
        assert!(!seen.contains_key("bar-board") && !seen.contains_key("bar-board-badge"), "{what}: the bar does not bring its Board button back for a count that stands by the funnel");
    }
    for (bar, column, home) in [("palette", "side-search", plan.search), ("bar-more", "side-more", plan.more)] {
        assert_eq!(seen.contains_key(bar), home == Home::Bar, "{what}: {bar} is in the bar exactly where the plan puts it there ({home:?})");
        assert_eq!(seen.contains_key(column), home == Home::Head || home == Home::Foot, "{what}: {column} is in the column exactly where the plan puts it there ({home:?})");
    }
    // The mark of an update keeps its name in the bar and in the foot: it is drawn exactly while something is newer.
    assert_eq!(seen.contains_key("update-mark"), plan.update.is_some(), "{what}: the mark of an update is drawn exactly while something is newer");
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
/// right edge, and its lines are the bar's (`more_lines`: the automations, the usage and limits and the settings; the browser is no line of it since `build294`, it is a tab).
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
        for line in ["bar-schedules", "bar-subscriptions", "settings"] {
            assert!(seen.contains_key(line), "{side:?}: the menu has the line {line}");
        }
        assert!(!seen.contains_key("bar-browser"), "{side:?}: the Browser is a kind of tab (build294), not a line of the menu");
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

/// A new tab that the person hid has no plus in the foot of the list, as it has none in the strip and none in the capsule of a window in one row (b1711): Customize View lists it for the list
/// too (`chrome_buttons::offered`), and the plus was drawn whatever the file said. Its key and the palette's line stay the way to a new tab.
#[gpui_kit::test]
fn a_new_tab_that_was_hidden_has_no_plus_in_the_foot_of_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, 1000.0, |ws| ws.config.bar_buttons_hidden = Some(vec!["new-tab".to_string()]));
    let seen = boxes(cx, handle);
    assert!(!seen.contains_key("new-tab"), "the plus is drawn nowhere: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(seen.contains_key("side-eye") && seen.contains_key("side-more"), "the rest of the foot stands where it did: {:?}", seen.keys().collect::<Vec<_>>());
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

// ---- the mark of an update (R2) ----

/// While the list stands in the layout the mark of a newer Cursio stands in its foot, between the funnel and the one menu (the chip: `chip_width` of its marks and their count),
/// on the middle of the foot, inside the column, and the bar has none; at the left edge and at the right.
#[gpui_kit::test]
fn the_mark_of_an_update_stands_in_the_foot_between_the_funnel_and_the_menu(cx: &mut TestAppContext) {
    for side in [TabsSide::Left, TabsSide::Right] {
        let (_guard, handle, workspace) = open(cx, 1000.0, move |ws| {
            ws.config.tabs_side = side;
            ws.update.rows = newer(2);
        });
        let seen = boxes(cx, handle);
        let plan = plan_now(cx, &workspace, 1000.0);
        assert_eq!(plan.update, Some(Home::Foot), "{side:?}");
        assert_the_doors_stand_where_the_plan_says(&seen, plan, &format!("{side:?} with an update"));
        let (list, funnel, mark, more, plus) = (seen["sidebar"], seen["side-eye"], seen["update-mark"], seen["side-more"], seen["new-tab"]);
        assert!(near_a_point(mark[2], crate::workspace::update_notice::chip_width(2, crate::workspace::update_notice::Shown::Count)) && near(mark[3], controls::CONTROL), "{side:?}: the chip of two things, the bar's height: {mark:?}");
        assert!(seen.contains_key("update-mark-word") && !seen.contains_key("update-mark-more") && !seen.contains_key("update-mark-arrow"), "{side:?}: two things are a mark, the sign of an update and their count, no `+N` and no arrow after the marks");
        assert!(near_a_point(mark[0] + mark[2] + crate::design::rhythm::BETWEEN_BUTTONS, more[0]), "{side:?}: the chip stands right before the menu's button: {mark:?} {more:?}");
        assert!(funnel[0] + funnel[2] < mark[0], "{side:?}: and after the funnel: {funnel:?} {mark:?}");
        assert!(near(mark[1] + mark[3] / 2.0, plus[1] + plus[3] / 2.0), "{side:?}: on the middle of the foot: {mark:?} {plus:?}");
        assert!(mark[0] >= list[0] && mark[0] + mark[2] <= list[0] + list[2], "{side:?}: inside the column: {mark:?} in {list:?}");
        assert!(mark[1] > 700.0 - crate::workspace::sidebar::FOOT, "{side:?}: in the foot, the last row of the window, and not in the bar: {mark:?}");
    }
}

/// The foot keeps the chip of marks for four things and more too (two marks, the sign of an update and the count, which is as wide as the chip gets: his A960, with five agents behind the foot drew
/// a green dot and he asked where the marks had gone); the first mark alone stands only where the column has no room for the chip, and the list at its least (200 points) has it for two marks
/// and not for three. MENDED to the new fact (his A1650, the icons of the agents' updates were gone): that narrowest form is the first thing's own mark inside the button and no bare dot, so the
/// mark is drawn there, with no word beside it. In each case nothing in the foot lies over another control and everything is inside the column.
#[gpui_kit::test]
fn the_mark_in_the_foot_keeps_its_chip_for_four_things_and_more_and_is_the_first_mark_alone_in_the_least_column(cx: &mut TestAppContext) {
    for (count, column, dot) in [(1, 240.0, false), (3, 240.0, false), (4, 240.0, false), (5, 240.0, false), (9, 380.0, false), (2, crate::sidebar::LEAST, false), (3, crate::sidebar::LEAST, true), (5, crate::sidebar::LEAST, true)] {
        let (_guard, handle, _workspace) = open(cx, 1000.0, move |ws| {
            ws.sidebar.width = Some(column);
            ws.update.rows = newer(count);
        });
        let seen = boxes(cx, handle);
        let what = format!("{count} newer in a column of {column}");
        let (list, mark) = (seen["sidebar"], seen["update-mark"]);
        assert!(near(list[2], column), "{what}: the column is {column} wide: {list:?}");
        assert_eq!(!seen.contains_key("update-mark-word"), dot, "{what}: the first mark alone is {dot}");
        if dot {
            assert!(near(mark[2], controls::CONTROL), "{what}: the one mark is in a button of the bar's size: {mark:?}");
            let icon = *seen.get("update-mark-app").unwrap_or_else(|| panic!("{what}: the first thing's mark is drawn: {:?}", seen.keys().collect::<Vec<_>>()));
            assert!(inside(icon, mark), "{what}: and it stands inside the button: {icon:?} in {mark:?}");
        } else {
            // The chip is the form that the column's room gives it (`foot_shown`: the word where the field of the filter still has the room for its own, the count where not): a column of 380 has the word.
            let shown = crate::workspace::update_notice::foot_shown(count, column, false);
            assert!(near_a_point(mark[2], crate::workspace::update_notice::chip_width(count, shown)), "{what}: the chip in the form {shown:?}: {mark:?}");
        }
        let foot: Vec<(&str, [f32; 4])> = ["side-eye", "update-mark", "side-more", "new-tab"].into_iter().map(|name| (name, seen[name])).collect();
        for (at, (name, one)) in foot.iter().enumerate() {
            assert!(one[0] >= list[0] && one[0] + one[2] <= list[0] + list[2], "{what}: {name} is inside the column: {one:?} in {list:?}");
            for (other_name, other) in &foot[at + 1..] {
                assert!(!cross(*one, *other), "{what}: {name} {one:?} lies over {other_name} {other:?}");
            }
        }
        let funnel = seen["side-eye"];
        assert!(funnel[0] + funnel[2] + controls::SM <= mark[0] + 0.5, "{what}: the chip keeps its room from the funnel: {funnel:?} {mark:?}");
    }
}

/// Where the list is not in the layout the bar keeps the mark, before its buttons, as it did: the tabs along the top, and a window under 480 points (the list has no room, whatever
/// the setting says, and the mark is its first mark alone there). The foot has none, for it is not drawn.
#[gpui_kit::test]
fn the_bar_keeps_the_mark_where_the_list_is_not_in_the_layout(cx: &mut TestAppContext) {
    for (width, tweak_layout) in [(1000.0, TabsLayout::Horizontal), (440.0, TabsLayout::Vertical)] {
        let (_guard, handle, workspace) = open(cx, width, move |ws| {
            ws.config.tabs = tweak_layout;
            ws.update.rows = newer(2);
        });
        let seen = boxes(cx, handle);
        let plan = plan_now(cx, &workspace, width);
        assert_eq!(plan.update, Some(Home::Bar), "{width}");
        assert_the_doors_stand_where_the_plan_says(&seen, plan, &format!("{width} with an update"));
        let (mark, search) = (seen["update-mark"], seen["palette"]);
        assert!(mark[1] + mark[3] <= 60.0, "{width}: the mark is in the bar's row, not in a foot: {mark:?}");
        assert!(mark[0] + mark[2] <= search[0], "{width}: and before the buttons: {mark:?} {search:?}");
        assert_eq!(!seen.contains_key("update-mark-word"), width < crate::sidebar::WINDOW_LEAST, "{width}: the chip, or its first mark alone in a window under 480 points");
    }
}

/// A press on the mark in the foot opens its list, as the bar's did, and the list stays under the top row at the right: it is not drawn over the foot.
#[gpui_kit::test]
fn the_mark_in_the_foot_opens_the_list_that_stays_under_the_top_row(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, |ws| ws.update.rows = newer(2));
    assert!(!cx.update(|cx| workspace.read(cx).update.list));
    press(cx, handle, "update-mark");
    assert!(cx.update(|cx| workspace.read(cx).update.list), "the list is open");
    let seen = boxes(cx, handle);
    let list = seen["update-list"];
    assert!(list[1] < 80.0 && list[0] + list[2] <= 1000.0 + 0.5, "the list stands under the top row at the right, as it did: {list:?}");
}

/// What the foot draws for the mark (`update_notice::foot_dot`): the chip of the marks wherever the column has the room, for any number of newer things (two marks, the sign of an update and the
/// count is the widest it gets), and the first thing's mark alone wherever the chip would take what the funnel, the menu and the plus keep. MENDED to the new fact (his A1650, the icons of the agents'
/// updates were gone): where the foot has no room for the chip it draws that one mark, no bare dot that says nothing, so the cases that were a dot (three things in the least column, one beside the
/// Board's count) are read as a mark that is drawn (`marks_drawn`); where the form begins is as it was.
#[test]
fn the_foot_draws_the_chip_where_it_has_the_room_and_the_first_mark_alone_where_it_has_not() {
    use crate::workspace::update_notice::{Shown, chip_width, foot_dot, foot_shown, marks_drawn};
    assert!(!foot_dot(1, 200.0, false) && !foot_dot(2, 200.0, false), "the least column has the room for one and for two marks");
    assert!(foot_dot(3, 200.0, false), "and not for three");
    assert!(!foot_dot(3, 240.0, false) && !foot_dot(3, 380.0, false), "the usual column has it for three");
    assert!(!foot_dot(4, 240.0, false) && !foot_dot(5, 240.0, false) && !foot_dot(4, 380.0, false) && !foot_dot(10, 1000.0, false), "four or more are two marks, the sign and the count, and the usual column has the room for that too");
    assert!(foot_dot(4, 200.0, false) && foot_dot(10, 200.0, false), "the least column has not: the first mark alone");
    assert_eq!(chip_width(4, Shown::Count), chip_width(9, Shown::Count), "past three the chip is as wide as it was: only a count of two digits makes it wider");
    // The Board's count by the funnel takes its room (R6): the least column has it for none, a wide one has it for the full chip, and the usual one for a count of one digit and not of two. MENDED
    // to the new fact: the chip of the count alone is a mark narrower (the sign of an update stands in its room), so the usual column that had the dot from the third thing has it from the tenth.
    assert!(!foot_dot(2, 240.0, true) && foot_dot(10, 240.0, true), "the usual column with the count: the chip for a count of one digit, the first mark alone for two");
    assert!(foot_dot(1, crate::sidebar::LEAST, true), "the least column with the count has the first mark alone");
    assert!(!foot_dot(3, 380.0, true) && !foot_dot(4, 380.0, true), "a wide column with the count has the chip for four things too");
    // The cases that drew a bare dot: three things in the least column, and one beside the Board's count there, and ten in the usual column with the count. Each draws the first thing's mark, and one.
    for (count, column, board_count) in [(3, crate::sidebar::LEAST, false), (10, crate::sidebar::LEAST, false), (1, crate::sidebar::LEAST, true), (3, crate::sidebar::LEAST, true), (10, 240.0, true)] {
        let shown = foot_shown(count, column, board_count);
        assert_eq!(shown, Shown::Dot, "{count} in a column of {column} (the count by the funnel: {board_count}): the narrowest form");
        assert_eq!(marks_drawn(count, shown), 1, "{count} in a column of {column} (the count by the funnel: {board_count}): the foot draws the first thing's mark and not a dot that says nothing");
    }
    for board_count in [false, true] {
        let count_room = if board_count { crate::workspace::sidebar::FUNNEL_COUNT_ROOM } else { 0.0 };
        for count in 1..=10 {
            for column in (200..=380).step_by(10).map(|column| column as f32) {
                if !foot_dot(count, column, board_count) {
                    // Whatever it draws, the foot's other controls keep their room: the margins, the funnel and its count, the menu and the plus, and a gap of `SM` after the funnel.
                    let rest = 2.0 * crate::workspace::sidebar::FOOT_SIDE + 3.0 * controls::CONTROL + 2.0 * crate::design::rhythm::BETWEEN_BUTTONS + controls::SM + count_room;
                    assert!(chip_width(count, Shown::Count) + rest <= column + 0.01, "{count} marks do not fit a column of {column} (the count by the funnel: {board_count})");
                }
                if foot_dot(count, column + 10.0, board_count) {
                    assert!(foot_dot(count, column, board_count), "{count} marks: a narrower column ({column}) never has the chip where a wider one has the first mark alone");
                }
                assert!(!foot_dot(count, column, false) || foot_dot(count, column, true), "{count} marks in {column}: the count by the funnel never gives the chip more room");
            }
        }
    }
}

/// What a Mac can be behind with, in the order of the Agents page: the key of the card, the name, the version that runs and the newest. The versions are the test's own (the ones that the chip's tests use
/// where an agent has them); nothing here is read from a program or from a network.
const BEHIND: [(&str, &str, &str, &str); 10] = [
    ("claude", "Claude Code", "2.1.2", "2.1.9"),
    ("codex", "Codex", "0.162.0", "0.164.0"),
    ("gemini", "Gemini CLI", "0.63.1", "0.65.0"),
    ("cursor", "Cursor Agent", "2026.11.05-86047df", "2026.11.13-eacade1"),
    ("pi", "Pi", "1.0.0", "1.1.0"),
    ("opencode", "OpenCode", "1.0.0", "1.1.0"),
    ("omp", "Oh My Pi", "1.0.0", "1.1.0"),
    ("hermes", "Hermes", "1.0.0", "1.1.0"),
    ("grok", "Grok", "1.0.0", "1.1.0"),
    ("droid", "Droid", "1.0.0", "1.1.0"),
];

/// The first `count` of `BEHIND` as the notice tells them, each agent by its own card's key, so that the marks of the chip are the agents' own and the first is Claude Code's.
fn agents_behind(count: usize) -> Vec<update_notice::Newer> {
    BEHIND[..count]
        .iter()
        .map(|&(key, name, installed, newest)| update_notice::Newer { name: name.to_string(), installed: installed.to_string(), newest: newest.to_string(), action: update_notice::Action::Told { key } })
        .collect()
}

/// The window is given these rows to tell, as a look that found them would give them, and a frame is drawn.
fn tell(cx: &mut TestAppContext, workspace: &Entity<Workspace>, rows: Vec<update_notice::Newer>) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.update.rows = rows;
            cx.notify();
        })
    });
    settle(cx);
}

/// The list of updates is shut, as its close sign or Escape shuts it.
fn close_the_list(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_update_list(window, cx))).expect("the window is open");
    settle(cx);
}

/// The way in to the updates through the narrow foot (his A1650: the icons of the agents' updates were gone, and the foot drew a bare dot for three things in the least column and for one beside the
/// Board's count): in the least column and in the usual one, with the Board's count by the funnel and without it, for one, three and ten things newer, the foot draws the marks of the first things in
/// the form that `foot_shown` gives (at the least the first thing's own, inside the button), nothing in it lies over another control or leaves the column, the funnel, the menu and the plus stand where
/// they stood with nothing newer, and a press on the mark opens the list of updates. With the list of tabs put away the way in stands elsewhere (the bar, or the first head's door where the window is
/// one row), and brought back the mark stands in the foot where it stood. The rows are made by hand: no program is run, no agent or account is touched and nothing is asked of a network.
#[gpui_kit::test]
fn the_foot_keeps_an_icon_of_what_is_newer_that_opens_the_list_in_every_narrow_column_and_for_every_count(cx: &mut TestAppContext) {
    use crate::workspace::update_notice::{Shown, chip_width, foot_shown, marks_drawn};
    for column in [crate::sidebar::LEAST, crate::sidebar::WIDTH] {
        for board_count in [false, true] {
            let (_guard, handle, workspace) = open(cx, 1000.0, move |ws| {
                ws.sidebar.width = Some(column);
                the_calm_bar(ws);
            });
            if board_count {
                asks(cx, &workspace, FIRST);
            }
            let bare = boxes(cx, handle);
            assert_eq!(bare.contains_key("side-eye-badge"), board_count, "a column of {column}: the Board's count stands by the funnel exactly while a tab asks");
            assert!(!bare.contains_key("update-mark"), "a column of {column}: nothing is newer, and there is no mark");
            let (funnel, more, plus) = (bare["side-eye"], bare["side-more"], bare["new-tab"]);
            for count in [1, 3, 10] {
                let what = format!("{count} newer in a column of {column}, the count by the funnel: {board_count}");
                tell(cx, &workspace, agents_behind(count));
                let seen = boxes(cx, handle);
                let shown = foot_shown(count, column, board_count);
                let (list, mark) = (seen["sidebar"], *seen.get("update-mark").unwrap_or_else(|| panic!("{what}: the mark is in the foot: {:?}", seen.keys().collect::<Vec<_>>())));
                assert!(near_a_point(mark[2], chip_width(count, shown)), "{what}: the mark is in the form {shown:?}: {mark:?}");
                assert_eq!(!seen.contains_key("update-mark-word"), shown == Shown::Dot, "{what}: a word stands by the marks exactly where the form has one ({shown:?})");
                // The icons: the marks of the first things, as many as the form draws, which are never none, and each one stands inside the button.
                let icons: Vec<&str> = BEHIND.iter().map(|one| one.0).filter(|key| seen.contains_key(format!("update-mark-{key}").as_str())).collect();
                let expected: Vec<&str> = BEHIND[..marks_drawn(count, shown)].iter().map(|one| one.0).collect();
                assert!(!icons.is_empty() && icons[0] == "claude", "{what}: the first thing's own mark is drawn: {icons:?}");
                assert_eq!(icons, expected, "{what}: the marks of the first things that the form {shown:?} draws");
                for key in &icons {
                    let icon = seen[format!("update-mark-{key}").as_str()];
                    assert!(inside(icon, mark), "{what}: the mark of {key} stands inside the button: {icon:?} in {mark:?}");
                }
                // Nothing in the foot lies over another control or leaves the column.
                let mut foot: Vec<(&str, [f32; 4])> = vec![("side-eye", seen["side-eye"])];
                if board_count {
                    foot.push(("side-eye-badge", seen["side-eye-badge"]));
                }
                foot.extend(["update-mark", "side-more", "new-tab"].into_iter().map(|name| (name, seen[name])));
                for (at, (name, one)) in foot.iter().enumerate() {
                    assert!(one[0] >= list[0] && one[0] + one[2] <= list[0] + list[2], "{what}: {name} is inside the column: {one:?} in {list:?}");
                    for (other_name, other) in &foot[at + 1..] {
                        assert!(!cross(*one, *other), "{what}: {name} {one:?} lies over {other_name} {other:?}");
                    }
                }
                // The plus, the menu and the funnel stand where they stood with nothing newer: the mark takes room from none of them.
                for (name, was) in [("side-eye", funnel), ("side-more", more), ("new-tab", plus)] {
                    let now = seen[name];
                    assert!((0..4).all(|at| near(now[at], was[at])), "{what}: {name} stands where it stood with nothing newer: {now:?} against {was:?}");
                }
                // A press on the mark opens the list of updates, which has its row for each thing, and the list is shut again.
                press(cx, handle, "update-mark");
                assert!(cx.update(|cx| workspace.read(cx).update.list), "{what}: a press on the mark opens the list of updates");
                let listed = boxes(cx, handle);
                assert!(listed.contains_key("update-list") && listed.contains_key("update-list-row-claude"), "{what}: the list is drawn with the first thing's row: {:?}", listed.keys().collect::<Vec<_>>());
                close_the_list(cx, handle, &workspace);
                assert!(!cx.update(|cx| workspace.read(cx).update.list), "{what}: the list is shut");
                // The list of tabs put away: the plan puts the way in in the bar, and it is drawn there, or at the first head's door in a window of one row, with the same count.
                cx.update(|cx| workspace.update(cx, |ws, cx| ws.put_the_list_away(cx)));
                let away = boxes(cx, handle);
                assert_eq!(plan_now(cx, &workspace, 1000.0).update, Some(Home::Bar), "{what}: with the list put away the way in is the bar's");
                assert!(away.contains_key("update-mark") || away.contains_key("update-mark-dot"), "{what}: and it is drawn: {:?}", away.keys().collect::<Vec<_>>());
                assert!(!away.contains_key("update-mark") || icons.iter().any(|key| away.contains_key(format!("update-mark-{key}").as_str())), "{what}: the bar's mark has the icon of a thing that is newer");
                assert_eq!(cx.update(|cx| workspace.read(cx).update_mark_count()), count, "{what}: the count that the mark stands for is the same");
                // Brought back: the foot has the mark again, where it stood, and the plus has not moved.
                assert!(cx.update(|cx| workspace.update(cx, |ws, cx| ws.bring_back_the_list(cx))), "{what}: the list was put away");
                let back = boxes(cx, handle);
                assert_eq!(plan_now(cx, &workspace, 1000.0).update, Some(Home::Foot), "{what}: with the list back the way in is the foot's");
                for name in ["update-mark", "side-eye", "side-more", "new-tab"] {
                    assert!((0..4).all(|at| near(back[name][at], seen[name][at])), "{what}: {name} stands where it stood before the list was put away: {:?} against {:?}", back[name], seen[name]);
                }
                let icons_back: Vec<&str> = BEHIND.iter().map(|one| one.0).filter(|key| back.contains_key(format!("update-mark-{key}").as_str())).collect();
                assert_eq!(icons_back, icons, "{what}: the same icons are drawn");
            }
        }
    }
}

// ---- the Board's count (R6) ----

/// While something waits for the person and the Board's button is hidden (the calm set, what a person has who never chose), the foot carries the Board's count by the funnel
/// (`side-eye-badge`: at the funnel's right, on the middle of the foot, inside the column) and the bar does not bring its Board button back, so the door is in one place; before
/// anything waits there is neither, and the one menu has the Board's line either way.
#[gpui_kit::test]
fn the_foot_carries_the_boards_count_by_the_funnel_while_something_waits(cx: &mut TestAppContext) {
    for side in [TabsSide::Left, TabsSide::Right] {
        let (_guard, handle, workspace) = open(cx, 1000.0, move |ws| {
            ws.config.tabs_side = side;
            the_calm_bar(ws);
        });
        // Nothing waits: no count and no button.
        let seen = boxes(cx, handle);
        let plan = plan_now(cx, &workspace, 1000.0);
        assert_eq!(plan.board, None, "{side:?}");
        assert_the_doors_stand_where_the_plan_says(&seen, plan, &format!("{side:?}, nothing waits"));
        assert!(!seen.contains_key("side-eye-badge") && !seen.contains_key("bar-board"), "{side:?}: no count and no button while nothing waits");
        assert!(cx.update(|cx| workspace.read(cx).bar_away.borrow().contains(&"bar-board")), "{side:?}: the Board is a line of the one menu");
        // A tab asks.
        asks(cx, &workspace, FIRST);
        let seen = boxes(cx, handle);
        let plan = plan_now(cx, &workspace, 1000.0);
        assert_eq!(plan.board, Some(Home::Funnel), "{side:?}");
        assert_the_doors_stand_where_the_plan_says(&seen, plan, &format!("{side:?}, a tab asks"));
        assert!(!seen.contains_key("bar-board"), "{side:?}: the bar has no Board button for it");
        assert!(cx.update(|cx| workspace.read(cx).bar_away.borrow().contains(&"bar-board")), "{side:?}: and the Board is still a line of the one menu");
        let (list, funnel, count, plus) = (seen["sidebar"], seen["side-eye"], seen["side-eye-badge"], seen["new-tab"]);
        assert!(near(count[3], controls::CONTROL) && count[2] >= crate::workspace::sidebar::FUNNEL_COUNT_LEAST - 0.5, "{side:?}: a button of the bar's height: {count:?}");
        assert!(near(count[1] + count[3] / 2.0, plus[1] + plus[3] / 2.0), "{side:?}: on the middle of the foot: {count:?} {plus:?}");
        assert!(near(funnel[0] + funnel[2] + crate::workspace::sidebar::FUNNEL_COUNT_GAP, count[0]), "{side:?}: right after the funnel: {funnel:?} {count:?}");
        assert!(count[0] >= list[0] && count[0] + count[2] <= list[0] + list[2], "{side:?}: inside the column: {count:?} in {list:?}");
        assert!(count[1] > 700.0 - crate::workspace::sidebar::FOOT, "{side:?}: in the foot, the last row of the window: {count:?}");
        // Nothing in the foot lies over another control.
        let foot: Vec<(&str, [f32; 4])> = ["side-eye", "side-eye-badge", "side-more", "new-tab"].into_iter().map(|name| (name, seen[name])).collect();
        for (at, (name, one)) in foot.iter().enumerate() {
            for (other_name, other) in &foot[at + 1..] {
                assert!(!cross(*one, *other), "{side:?}: {name} {one:?} lies over {other_name} {other:?}");
            }
        }
        // The tab is seen to and nothing asks: the count goes, with its place.
        cx.update(|cx| {
            let terminal = workspace.read(cx).panes[&FIRST].terminal.clone();
            terminal.update(cx, |terminal, _| terminal.status = None);
            workspace.update(cx, |ws, cx| {
                if let Some(pane) = ws.panes.get_mut(&FIRST) {
                    pane.attention = false;
                }
                cx.notify();
            });
        });
        let seen = boxes(cx, handle);
        assert!(!seen.contains_key("side-eye-badge") && !seen.contains_key("bar-board"), "{side:?}: nothing waits any more, and the count is gone");
    }
}

/// A press on the count opens the Board, as the bar's button did, and leaves the filter as it is.
#[gpui_kit::test]
fn a_press_on_the_count_opens_the_board_and_does_not_turn_the_filter(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, the_calm_bar);
    asks(cx, &workspace, FIRST);
    boxes(cx, handle);
    let activity = cx.update(|cx| workspace.read(cx).sidebar.activity);
    assert!(cx.update(|cx| workspace.read(cx).overview.is_none()), "the Board is closed to begin with");
    press(cx, handle, "side-eye-badge");
    assert!(cx.update(|cx| workspace.read(cx).overview.is_some()), "the count opened the Board");
    assert_eq!(cx.update(|cx| workspace.read(cx).sidebar.activity), activity, "and the press did not reach the filter's funnel");
}

/// Where the list is not in the layout (the tabs along the top, a window under 480 points) the Board's button comes back in the bar while something waits, with its number, as it
/// always did; the foot is not drawn and nothing stands by a funnel.
#[gpui_kit::test]
fn the_boards_button_comes_back_in_the_bar_where_the_list_is_not_in_the_layout(cx: &mut TestAppContext) {
    for (width, layout) in [(1000.0, TabsLayout::Horizontal), (440.0, TabsLayout::Vertical)] {
        let (_guard, handle, workspace) = open(cx, width, move |ws| {
            ws.config.tabs = layout;
            the_calm_bar(ws);
        });
        assert!(!boxes(cx, handle).contains_key("bar-board"), "{width}: hidden while nothing waits");
        asks(cx, &workspace, FIRST);
        let seen = boxes(cx, handle);
        let plan = plan_now(cx, &workspace, width);
        assert_eq!(plan.board, Some(Home::Bar), "{width}");
        assert!(seen.contains_key("bar-board") && seen.contains_key("bar-board-badge"), "{width}: it comes back with its number: {:?}", seen.keys().collect::<Vec<_>>());
        assert!(!seen.contains_key("side-eye-badge"), "{width}: there is no funnel for a count to stand by");
    }
}

/// A person who kept the Board's button has it in the bar all the time, with its number while something waits, and nothing stands by the funnel: the door is in one place.
#[gpui_kit::test]
fn a_person_who_kept_the_boards_button_has_its_count_there_and_not_by_the_funnel(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, |_| {});
    assert!(boxes(cx, handle).contains_key("bar-board"), "the button is kept: it is there with nothing waiting");
    asks(cx, &workspace, FIRST);
    let seen = boxes(cx, handle);
    let plan = plan_now(cx, &workspace, 1000.0);
    assert_eq!(plan.board, Some(Home::Bar));
    assert!(seen.contains_key("bar-board") && seen.contains_key("bar-board-badge"), "the number is on the button: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(!seen.contains_key("side-eye-badge"), "and not by the funnel");
}

/// The funnel's menu opens with the Board's line, whether anything waits or not, and a press on it opens the Board and closes the menu without turning the filter.
#[gpui_kit::test]
fn the_funnels_menu_has_the_board_first_and_a_press_on_it_opens_the_board(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, the_calm_bar);
    let activity = cx.update(|cx| workspace.read(cx).sidebar.activity);
    right_press(cx, handle, "side-eye");
    assert!(drawn(cx, handle, "eye-menu").contains(&"eye-menu-board".to_string()), "the Board has its line in the funnel's menu with nothing waiting");
    assert!(crate::probe::drawn_of("eye-menu-board").unwrap().1 < crate::probe::drawn_of("eye-menu-keep-heading").unwrap().1, "and it is the first line");
    click(cx, handle, "eye-menu", "eye-menu-board");
    cx.run_until_parked();
    assert!(cx.update(|cx| workspace.read(cx).overview.is_some()), "the line opened the Board");
    assert!(cx.update(|cx| workspace.read(cx).sidebar.menu.is_none()), "and the menu is gone");
    assert_eq!(cx.update(|cx| workspace.read(cx).sidebar.activity), activity, "the filter was not turned");
}

/// The mark of an update and the Board's count share the foot: wherever the foot draws both, nothing lies over another control and everything is inside the column, and the mark is
/// its first mark alone exactly where `foot_dot` says (the count takes its room from the chip).
#[gpui_kit::test]
fn the_mark_of_an_update_and_the_boards_count_share_the_foot_without_lying_over_one_another(cx: &mut TestAppContext) {
    for (count, column) in [(1, 240.0), (2, 240.0), (3, 240.0), (1, crate::sidebar::LEAST), (3, 380.0)] {
        let (_guard, handle, workspace) = open(cx, 1000.0, move |ws| {
            ws.sidebar.width = Some(column);
            ws.update.rows = newer(count);
            the_calm_bar(ws);
        });
        asks(cx, &workspace, FIRST);
        let seen = boxes(cx, handle);
        let what = format!("{count} newer in a column of {column}, and a tab asks");
        assert_the_doors_stand_where_the_plan_says(&seen, plan_now(cx, &workspace, 1000.0), &what);
        let dot = crate::workspace::update_notice::foot_dot(count, column, true);
        assert_eq!(!seen.contains_key("update-mark-word"), dot, "{what}: the first mark alone is {dot}");
        let list = seen["sidebar"];
        let foot: Vec<(&str, [f32; 4])> = ["side-eye", "side-eye-badge", "update-mark", "side-more", "new-tab"].into_iter().map(|name| (name, seen[name])).collect();
        for (at, (name, one)) in foot.iter().enumerate() {
            assert!(one[0] >= list[0] && one[0] + one[2] <= list[0] + list[2], "{what}: {name} is inside the column: {one:?} in {list:?}");
            for (other_name, other) in &foot[at + 1..] {
                assert!(!cross(*one, *other), "{what}: {name} {one:?} lies over {other_name} {other:?}");
            }
        }
    }
}
