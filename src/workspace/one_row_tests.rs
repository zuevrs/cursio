//! A list that is put away leaves one row (`build149_one_row_chrome`, t2, his A570 «в рексе если табы вертикальные - есть кнопка скрыть и тогда шапки вообще нет»): the
//! bar is not drawn, the heads of the panes are the one row at the top, the cards begin the gutter below the window's top edge (`fix211b`, design34), and the head of the pane at the top left wears the room of the
//! window's buttons, the way back for the list and Sessions. The lines of the bar's one menu are lines of the menu of that head's `bar-more` (his A949k; its `...` is the pane's menu, as every head's is). Tabs along the top and a window under 480 points
//! keep the bar's row over the cards; a list that is shown has no row of the bar over them on a Mac, in either style (design34: its buttons stand over the heads), so
//! the cards' top is the same with the list shown and away. The windows are GPUI's test platform, a Mac's.
//!
//! The gutter is `design::GLASS_GUTTER` (8): since design34 the Classic lays its cards as the Glass does, and the tests that said "the rim `INSET`" (12, the Classic's own) say the gutter.

use super::bar_menu::MoreDo;
use super::door_tests::{quiet_workspace, tab_of};
use super::menus::{LineDo, PaneMenuKind, pane_menu_lines};
use super::one_row::PANE_EDGE;
use super::popover_kit::spots;
use super::*;
use crate::config::TabsLayout;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

/// The one gutter of a Mac's window, which is also the first card's distance from the window's top edge in one row (`design::GLASS_GUTTER`).
const GUTTER: f32 = crate::design::GLASS_GUTTER;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window `width` points wide whose front tab holds the panes `panes` side by side, and another tab, the tabs laid out as `layout` says, `hidden` as the saved
/// list of the bar's hidden buttons, and `tweak` for whatever else a test wants said before the first frame.
fn open(cx: &mut TestAppContext, width: f32, layout: TabsLayout, hidden: Option<Vec<String>>, panes: &[PaneId], tweak: impl FnOnce(&mut Workspace) + 'static) -> Scene {
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let panes = panes.to_vec();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = layout;
                ws.config.bar_buttons_hidden = hidden;
                tab_of(&mut ws, &panes, "front", window, cx);
                tab_of(&mut ws, &[500], "other", window, cx);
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

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.run_command(command, window, cx));
    })
    .expect("the window is open");
    settle(cx);
}

/// A press on the control of this name, as the mouse makes it: a double press, since a plain one on a place that drags the window is a press that the test window cannot
/// take (`drag_window`: `start_window_move`), and the button takes either as a click.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    spots(cx, handle, "");
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 2, first_mouse: false }.to_platform_input(),
            cx,
        );
        window.dispatch_event(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 2 }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
}

/// Where the panes of the front tab were laid out in the last frame.
fn laid(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<(PaneId, Rect)> {
    cx.update(|cx| workspace.read(cx).layout.panes.clone())
}

fn names(seen: &BTreeMap<String, [f32; 4]>) -> Vec<&str> {
    seen.keys().map(String::as_str).collect()
}

/// The controls that only the bar has. The new tab's plus is not one of them any more (`build311_horizontal_project_chip`, his A914c, rule 8): the corner of a window in one row
/// has its own, where the Sessions button stood, and the bar is not drawn there.
const THE_BAR: [&str; 5] = ["palette", "files", "bar-more", "tab-strip", "strip-free"];

/// The head of the first card keeps its own buttons inside it (the layout hunt's R04).
#[path = "one_row_least_tests.rs"]
mod least;

/// The `bar-more` of the first head is the window's menu, and the `...` and the right button on any head are the pane's (design59, his A949k).
#[path = "one_row_menu_tests.rs"]
mod menu;

#[gpui_kit::test]
fn a_list_that_is_put_away_leaves_one_row_and_the_card_stays_the_gutter_below_the_top_as_it_was_with_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, None, &[100], |_| {});
    let listed = boxes(cx, handle);
    let before = laid(cx, &workspace)[0].1;
    // Mended to the new fact by design34 (rule 8; his A731, the Classic lays its cards as the Glass does): on a Mac a list that stands has no row of the bar over the cards, its buttons stand over the
    // head, so the card is the gutter of 8 below the window's top edge with the list shown as with the list away (the Classic had it under the bar's row of 44, and the panes rose by the bar's height
    // less the rim when the list went: they rose by 32 points, they now stay).
    assert_eq!(before.y, GUTTER, "the list stands: the card is the gutter below the window's top edge, no bar's row is over it");
    assert!(THE_BAR.iter().any(|name| listed.contains_key(*name)), "and the bar is drawn: {:?}", names(&listed));
    run(cx, handle, &workspace, Command::HideTabList);
    let gone = boxes(cx, handle);
    let after = laid(cx, &workspace)[0].1;
    assert_eq!(after.y, GUTTER, "the first card is the gutter below the window's top edge");
    assert_eq!(after.h, before.h, "the card is as tall as it was: only the list's width went, and the card took it as room: {before:?} {after:?}");
    assert_eq!(gone["pane-head-100"][1], GUTTER + PANE_EDGE, "the head is the row, inside the pane's border of one point: {:?}", gone["pane-head-100"]);
    // Mended to the new fact (his A949k, rule 8): `bar-more` is a name of the first head now. It has a button of its own for the window's menu, in its right group, and the bar's own
    // button of that name is not drawn, as the rest of the bar is not.
    // Mended to the new fact again (his A1027i, rule 8): `files` is a name of the first head too, its door to Files and Changes, which has no bar to stand in (`one_row::files_door`); the bar's own
    // button of that name is not drawn either.
    for name in THE_BAR.iter().filter(|name| !["bar-more", "files"].contains(name)) {
        assert!(!gone.contains_key(*name), "{name} is the bar's and the bar is not drawn: {:?}", names(&gone));
    }
    let (head, door) = (gone["pane-head-100"], *gone.get("bar-more").unwrap_or_else(|| panic!("the first head has the door to the window's menu: {:?}", names(&gone))));
    assert!(door[0] >= head[0] && door[0] + door[2] <= head[0] + head[2] && door[1] >= head[1] && door[1] + door[3] <= head[1] + head[3], "and it is inside the head: {door:?} {head:?}");
    let files = *gone.get("files").unwrap_or_else(|| panic!("the first head has the door to Files and Changes: {:?}", names(&gone)));
    assert!(files[0] >= head[0] && files[0] + files[2] <= door[0] && files[1] >= head[1] && files[1] + files[3] <= head[1] + head[3], "inside the head and before the window's door: {files:?} {door:?} {head:?}");
    // What the bar named is the head's: the tab in front is the pane's name, and the list that brings the other tabs is a button away.
    assert!(gone.contains_key("side-show") && gone.contains_key("new-tab") && !gone.contains_key("sessions"), "{:?}", names(&gone));
    // The Files panel at the right is a card of the row too, so its head is in the row (the gutter and the head's height down) and not 44 points down.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.files.open = true));
    let with_files = boxes(cx, handle);
    // His A899e: the bar is not drawn here, so no button of it lies over this head and the cross is the one way to put the panel away (where the bar is over the head, its Files button is, and the head has none).
    let close = with_files.get("files-close").unwrap_or_else(|| panic!("the Files panel is drawn: {:?}", names(&with_files)));
    assert!(close[1] + close[3] <= GUTTER + crate::design::pane_head().height + 1.0, "its head is in the one row: {close:?}");
}

/// His A592 (picture 20, «криво окно лежит внутри приложения»): in one row the cards touched the window's top edge and kept the rim at the left, the right and
/// the bottom, so the window lay crooked inside the app. Now the first card is the window less the same gutter on all four sides, what a tab asks the room of its panes of
/// begins at the same top, and the window's buttons stand as much lower, in the middle of the first head's row; with the list back they stand on the middle of the heads, where the bar's
/// buttons are over them (design34: the Classic's bar row of 44, whose middle was theirs, is gone on a Mac, as the Glass's was).
#[gpui_kit::test]
fn in_one_row_the_first_card_is_the_window_less_the_same_gutter_on_all_four_sides_and_the_windows_buttons_stand_that_much_lower(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, None, &[100], |_| {});
    let lights = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).sidebar.one_row.lights.get());
    boxes(cx, handle);
    assert_eq!(lights(cx), super::one_surface::head_middle(), "the list stands: the window's buttons are on the middle of the heads, where the bar's buttons are over them");
    run(cx, handle, &workspace, Command::HideTabList);
    boxes(cx, handle);
    assert_eq!(laid(cx, &workspace)[0].1, Rect::new(GUTTER, GUTTER, 1000.0 - 2.0 * GUTTER, 700.0 - 2.0 * GUTTER), "one row: the same gutter on all four sides");
    let area = cx.update_window(handle, |_, window, cx| workspace.read(cx).panes_area(window)).expect("the window is open");
    assert_eq!(area.y, GUTTER, "the room that a tab is asked for (`panes_area`) begins at the same top");
    assert_eq!(lights(cx), GUTTER + crate::design::pane_head().height / 2.0, "the window's buttons stand the gutter lower: in the middle of the first head's row");
    press(cx, handle, "side-show");
    boxes(cx, handle);
    assert_eq!(lights(cx), super::one_surface::head_middle(), "the list is back, and so is the middle of the heads");
}

/// b1010 (fix226's report: «read in code, not seen»): the system does not scale the window's buttons and the bar does, so where they go is told in REAL points, and a change of
/// the interface scale, which moves the bar's middle with the same design points, moves them. It cannot be SEEN in a window of the test platform (its `set_traffic_light_position`
/// does nothing), so the test reads what the window keeps of where it last told the platform (`one_row.lights`, the middle in real points) at two scales, and the first placing
/// (`app.rs`) asks `lens_for` for the scale that is not set yet. Was red: `lights` stayed at 22 at 125 per cent, where the bar's middle is 27.5 points down, because
/// `put_the_lights` compared the design middle, which is the same at every scale.
#[gpui_kit::test]
fn the_windows_buttons_follow_the_middle_of_the_bar_when_the_interface_scale_changes(cx: &mut TestAppContext) {
    use crate::config::{Density, UiScale};
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, None, &[100], |_| {});
    let told = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).sidebar.one_row.lights.get());
    boxes(cx, handle);
    // Mended to the new fact by design34 (rule 8): on a Mac the list at the left has no bar's row, so the row they follow is the heads' (`head_middle`: 27 points down, the gutter, the
    // card's line and half a head), where it was the bar's (22); the scale moves it all the same, and that is what this pins.
    let row = super::one_surface::head_middle();
    assert_eq!(told(cx), row, "at 100 per cent the middle of the heads is where the window's buttons stand");
    crate::scale::set(UiScale(125), Density::Comfortable);
    cx.update(|cx| workspace.update(cx, |_, cx| cx.notify()));
    boxes(cx, handle);
    let middle = crate::scale::lens(row);
    assert_eq!(middle, 34.0, "the middle of the heads is 27 design points, so 33.75 real points down at 125 per cent, which the scale takes to the half point: 34");
    assert_eq!(told(cx), middle, "the window's buttons were told to follow the middle of the heads when the scale changed");
    assert_eq!(crate::scale::lens_for(row, UiScale(125)), middle, "and the first placing of a window, before the scale is set, asks for the same middle");
    crate::scale::set(UiScale(100), Density::Comfortable);
    cx.update(|cx| workspace.update(cx, |_, cx| cx.notify()));
    boxes(cx, handle);
    assert_eq!(told(cx), row, "and back to the middle of the heads at 100 per cent");
}

#[gpui_kit::test]
fn the_first_head_wears_the_room_of_the_windows_buttons_and_the_two_buttons_before_its_own_mark_and_no_other_head_does(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, None, &[100, 101], |_| {});
    run(cx, handle, &workspace, Command::HideTabList);
    let seen = boxes(cx, handle);
    let (first, second) = (seen["pane-head-100"], seen["pane-head-101"]);
    // Mended to the new fact by `fix211b` and design34 (rule 8): the row begins at the gutter, 8 below the window's top edge, and not at the edge.
    assert_eq!((first[1], second[1]), (GUTTER + PANE_EDGE, GUTTER + PANE_EDGE), "both heads are in the one row, the gutter below the window's top edge inside the panes' borders");
    // Mended to the new fact by `build311_horizontal_project_chip` (his A914c, rule 8): the second button of the capsule is the new tab's plus, and the Sessions button is gone.
    let (show, plus, tile, other_tile) = (seen["side-show"], seen["new-tab"], seen["pane-head-tile-100"], seen["pane-head-tile-101"]);
    assert_eq!(show[0], BAR_LEFT, "the first control stands clear of the window's buttons where the bar's first stood: {show:?}");
    assert!(show[0] + show[2] <= plus[0] && plus[0] + plus[2] <= tile[0], "the way back, then the new tab's plus, then the pane's own mark: {show:?} {plus:?} {tile:?}");
    assert!(plus[0] + plus[2] <= first[0] + first[2], "both are inside the first head: {plus:?} {first:?}");
    assert!(!seen.contains_key("sessions"), "the clock is drawn nowhere: {:?}", names(&seen));
    for button in [show, plus] {
        assert!((button[1] + button[3] / 2.0 - (first[1] + first[3] / 2.0)).abs() < 1.0, "the buttons are centred in the row: {button:?} {first:?}");
    }
    assert_eq!(other_tile[0] - second[0], crate::design::pane_head().left, "the other head is as it was: its mark stands at its own padding");
    assert!(seen.contains_key("one-row-drag") && seen["one-row-drag"][0] == first[0] && seen["one-row-drag"][2] < show[0] - first[0], "the room of the window's buttons takes the window by");
}

#[gpui_kit::test]
fn the_way_back_brings_the_list_and_the_bar_over_the_heads_and_the_card_stays_the_gutter_below_the_top(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, None, &[100], |_| {});
    let before = laid(cx, &workspace)[0].1;
    run(cx, handle, &workspace, Command::HideTabList);
    boxes(cx, handle);
    // Mended to the new fact by design34 (rule 8): with the list back the bar's buttons are over the heads and no row of the bar is over the cards, so the card's top is the gutter,
    // as it is in one row (the panes were under the bar's row of 44 with the list shown, and went down 32 points when it came back).
    assert_eq!(laid(cx, &workspace)[0].1.y, GUTTER, "one row: the gutter below the window's top edge (`fix211b`; it was the edge)");
    press(cx, handle, "side-show");
    let back = boxes(cx, handle);
    assert!(!cx.update(|cx| workspace.read(cx).sidebar.away), "the button brings the list back");
    assert_eq!(laid(cx, &workspace)[0].1.y, GUTTER, "and the bar with it, over the heads: the card has not moved");
    assert!(THE_BAR.iter().any(|name| back.contains_key(*name)) && back.contains_key("side-hide") && !back.contains_key("side-show") && !back.contains_key("one-row-drag"), "{:?}", names(&back));
    assert_eq!(laid(cx, &workspace)[0].1.h, before.h, "the panes are as tall as they were");
    // The palette's command and a swipe bring it back as well: the one thing they do is `bring_back_the_list`.
    run(cx, handle, &workspace, Command::HideTabList);
    run(cx, handle, &workspace, Command::ShowTabList);
    assert_eq!(laid(cx, &workspace)[0].1.y, GUTTER);
    run(cx, handle, &workspace, Command::HideTabList);
    boxes(cx, handle);
    cx.update(|cx| workspace.update(cx, |ws, cx| assert!(ws.bring_back_the_list(cx))));
    boxes(cx, handle);
    assert_eq!(laid(cx, &workspace)[0].1.y, GUTTER, "what a swipe does brings the bar back too");
}

#[gpui_kit::test]
fn the_bar_stays_over_the_heads_of_a_shown_list_and_keeps_its_row_for_tabs_along_the_top_a_narrow_window_and_a_shown_browser_does_not_bring_it_back(cx: &mut TestAppContext) {
    // A list that is shown: the bar, its buttons over the heads (design34, rule 8: on a Mac it has no row of its own over the cards, in either style, so the card is the gutter below the top).
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, None, &[100], |_| {});
    boxes(cx, handle);
    assert_eq!(laid(cx, &workspace)[0].1.y, GUTTER);
    drop(_guard);
    // Tabs along the top have no list to put away, whatever the window's memory says.
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, None, &[100], |ws| ws.sidebar.away = true);
    let seen = boxes(cx, handle);
    // MENDED to the new fact: the bar that holds the strip is the strip's row (`strip_row()`, 46 in the comfortable look), not the 44 of every place.
    assert_eq!(laid(cx, &workspace)[0].1.y, strip_row(), "{:?}", names(&seen));
    assert!(seen.contains_key("tab-strip") && !seen.contains_key("one-row-drag"));
    drop(_guard);
    // A window under 480 points has the strip and the bar, put away or not.
    let (_guard, handle, workspace) = open(cx, 479.0, TabsLayout::Vertical, None, &[100], |ws| ws.sidebar.away = true);
    let seen = boxes(cx, handle);
    assert_eq!(laid(cx, &workspace)[0].1.y, BAR_HEIGHT, "{:?}", names(&seen));
    assert!(seen.contains_key("tab-strip") && !seen.contains_key("side-show"));
    drop(_guard);
    // Mended to the new fact by `build294_browser_is_a_tab`: the browser has no window over the panes now (it is a tab, or a pane of a tab, with the address in its head), so showing
    // it brings no bar back: a pane of the Browser is a pane like any, and with the list away its head wears the corner and the row stays one.
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, None, &[100], |ws| ws.sidebar.away = true);
    boxes(cx, handle);
    assert_eq!(laid(cx, &workspace)[0].1.y, GUTTER, "the list is away: one row, the gutter below the window's top edge (`fix211b`; it was the edge)");
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            ws.browser_being_reached();
            ws.make_browser(100, window, cx);
        })
    })
    .expect("the window is open");
    let seen = boxes(cx, handle);
    assert_eq!(laid(cx, &workspace)[0].1.y, GUTTER, "the Browser is shown: the pane is where it was and the row is still one, {:?}", names(&seen));
}

#[gpui_kit::test]
fn the_bars_lines_are_lines_of_the_first_heads_menu_and_of_no_other(cx: &mut TestAppContext) {
    let hidden = Some(vec!["bar-board".to_string()]);
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, hidden, &[100, 101], |_| {});
    let keys_of = |cx: &mut TestAppContext, id: PaneId| -> Vec<Vec<String>> {
        cx.update(|cx| workspace.read(cx).window_groups_of(id, cx).into_iter().map(|group| group.into_iter().map(|line| line.key).collect()).collect())
    };
    // Mended to the new fact by design36 (his A762, rule 8): the filter's funnel is in the foot of the list, so a list that is put away has no foot on the screen and its first head's
    // `...` has the funnel's line (`side-eye`), first among the bar's lines (the table's order), and none while the list stands.
    // Mended again to the new fact by `build280_subscriptions_place`: the Subscriptions line stands after Automations (the Usage foot of the Sessions panel is gone).
    // Mended again to the new fact by fix417 (his A852, rule 8): a new task and Customize view have no line of the bar's menu any more.
    // Mended again to the new fact by `build294_browser_is_a_tab`: `Browser` is no line of the bar's menu any more (the browser is a tab, and no card over the panes is left to open).
    // Mended again to the new fact by `build311_horizontal_project_chip` (his A912a, rule 8): the clock is drawn nowhere, so its line (`sessions`) is always one of the bar's lines and
    // stands first in the table's order, before the funnel's.
    // Mended again to the new fact by design59 (his A886, rule 8): the bar's lines are no longer lines of the pane's menu (the right button's, with Close pane last) but the menu of the first
    // head's `...` and of nothing else, so this reads that menu (`window_groups_of`): its groups are the bar's, the list of notices ends the one before the settings, and the settings are last.
    let ours = ["sessions", "side-eye", "bar-board", "bar-schedules", "bar-subscriptions", "settings"];
    // The list stands, and the bar has its own menu: no head carries its lines.
    boxes(cx, handle);
    for id in [100, 101] {
        let all: Vec<String> = keys_of(cx, id).into_iter().flatten().collect();
        assert!(all.is_empty(), "{id}: {all:?}");
    }
    run(cx, handle, &workspace, Command::HideTabList);
    boxes(cx, handle);
    let first = keys_of(cx, 100);
    let all: Vec<String> = first.iter().flatten().cloned().collect();
    for key in ours {
        assert!(all.iter().any(|line| line == key), "the first head's `...` has {key}: {first:?}");
    }
    assert_eq!(first.last().unwrap(), &["settings".to_string()], "the settings stand last, alone, as they do in the bar's own menu");
    assert_eq!(first[0].iter().map(String::as_str).collect::<Vec<_>>()[..3], ["sessions", "side-eye", "bar-board"], "the bar's lines are a group of their own, Sessions and the funnel's first and then the hidden buttons: {first:?}");
    assert!(!all.iter().any(|line| line == "close"), "no line of the pane's menu is in the window's: {all:?}");
    let second: Vec<String> = keys_of(cx, 101).into_iter().flatten().collect();
    assert!(second.is_empty(), "no other head has them: its `...` opens the pane's menu, {second:?}");
    // A line does what the bar's line did: the settings are asked for, and the menu is closed.
    let asked: Rc<RefCell<u32>> = Rc::default();
    let log = asked.clone();
    cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if matches!(event, WorkspaceEvent::Settings) {
                *log.borrow_mut() += 1;
            }
        })
        .detach();
    });
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.line_do(LineDo::Bar(MoreDo::Settings), 100, gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(30.0)), window, cx));
    })
    .expect("the window is open");
    settle(cx);
    assert_eq!(*asked.borrow(), 1, "the settings line asked for the settings");
    assert!(cx.update(|cx| workspace.read(cx).pane_menu.is_none()), "and the menu is closed");
}

#[gpui_kit::test]
fn the_sessions_panel_wears_the_corner_when_it_is_open_at_the_left_and_the_first_head_gives_it_up(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, None, &[100], |ws| ws.files.sessions.open = true);
    run(cx, handle, &workspace, Command::HideTabList);
    let seen = boxes(cx, handle);
    let (show, plus, project, head, tile) = (seen["side-show"], seen["new-tab"], seen["sessions-project"], seen["pane-head-100"], seen["pane-head-tile-100"]);
    assert_eq!(show[0], BAR_LEFT, "the corner is the panel's head: {show:?}");
    // Mended to the new fact by `fix211b` and design34 (rule 8): the one row is the gutter and the head's height down from the window's top edge, not the head's height.
    assert!(show[1] >= GUTTER && show[1] + show[3] <= GUTTER + crate::design::pane_head().height + 1.0, "in the one row: {show:?}");
    // Mended again by `build311_horizontal_project_chip` (his A914c, rule 8): the new tab's plus stands where the Sessions button did.
    assert!(show[0] + show[2] <= plus[0] && plus[0] + plus[2] <= project[0], "the way back, the new tab's plus, then the project of the panel: {show:?} {plus:?} {project:?}");
    assert!(head[0] > show[0] + show[2] && tile[0] - head[0] == crate::design::pane_head().left, "the pane's head is beside the panel and has only its own padding: {head:?} {tile:?}");
    assert_eq!(laid(cx, &workspace)[0].1.y, GUTTER);
}

/// His A1028: in a window in one row the bar is not drawn and the bar's Sessions button is not on the screen, so the head of the panel at the left is where the panel can be asked to go. It ends
/// in the cross (`sessions-close`, level with the project, no plus beside it) as it does in any window, and a press on it puts the panel away.
#[gpui_kit::test]
fn in_one_row_the_head_of_the_sessions_panel_has_the_cross_and_a_press_on_it_puts_the_panel_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, None, &[100], |ws| ws.files.sessions.open = true);
    run(cx, handle, &workspace, Command::HideTabList);
    let seen = boxes(cx, handle);
    assert!(!seen.contains_key("sessions"), "the bar is not drawn, and the bar's button for the Sessions is not on the screen: {:?}", names(&seen));
    assert!(!seen.contains_key("session-new"), "the head has no plus that opens a new Thread: {:?}", names(&seen));
    let close = *seen.get("sessions-close").unwrap_or_else(|| panic!("the head of the panel draws the cross: {:?}", names(&seen)));
    let project = seen["sessions-project"];
    let middle = |one: [f32; 4]| one[1] + one[3] / 2.0;
    assert!((middle(project) - middle(close)).abs() < 0.5, "the cross is level with the project: {project:?} {close:?}");
    assert!(close[0] >= project[0] + project[2], "and at the end of the row, to the right of the project: {project:?} {close:?}");
    assert!(close[1] >= GUTTER && close[1] + close[3] <= GUTTER + crate::design::pane_head().height + 1.0, "in the one row: {close:?}");
    assert!(cx.update(|cx| workspace.read(cx).files.sessions.open), "the panel is open");
    press(cx, handle, "sessions-close");
    assert!(!cx.update(|cx| workspace.read(cx).files.sessions.open), "a press on the cross puts the panel away");
    let gone = boxes(cx, handle);
    assert!(!gone.contains_key("sessions-close") && !gone.contains_key("sessions-project"), "and its head is not drawn: {:?}", names(&gone));
}

#[gpui_kit::test]
fn a_window_with_no_tab_has_no_row_and_the_windows_buttons_are_the_bars_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, None, &[100], |ws| ws.sidebar.away = true);
    boxes(cx, handle);
    assert!(cx.update(|cx| workspace.read(cx).sidebar.one_row.frame.borrow().is_some()), "the list is away: the last frame was a row");
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            ws.close_tab_at(0, window, cx);
            ws.close_tab_at(0, window, cx);
            ws.rest_empty(window, cx);
        })
    })
    .expect("the window is open");
    let seen = boxes(cx, handle);
    assert!(cx.update(|cx| workspace.read(cx).is_empty_window()), "no tab is left");
    assert!(cx.update(|cx| workspace.read(cx).sidebar.one_row.frame.borrow().is_none()), "the empty window is not a row, it draws its own bar: {:?}", names(&seen));
}
