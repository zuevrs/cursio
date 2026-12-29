//! Whatever opens from the bar or from a head's tools stands `OPENS_CLEAR` clear of the control that opened it, on the side of the panes (`opens_from.rs`, `pack_head_and_bar_leftovers_1130`, row 3:
//! b4486, b4489, b4483, and the foot pack's criticism): a menu, a card, a tip and a card that arrives by itself, along the top (under) and at the foot (over). A window of GPUI's test platform is asked where
//! each stands. A probe writes where a box stands in whole points, so a place is read to within a point and a half; the rule is what the boxes say, and how thick a hairline is is not.

use super::door_tests::{quiet_workspace, tab_of};
use super::one_row::PANE_EDGE;
use super::opens_from::OPENS_CLEAR;
use super::pane_card_tests::{pass, point_to, two_panes};
use super::popover_kit::{spots, window};
use super::tab_menu_card_tests::render_frame;
use super::*;
use crate::config::{StripAt, TabsLayout};
use crate::design::rhythm::RIM;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// How far a place that a probe read may be from the one worked out, in points.
const WITHIN: f32 = 1.5;

/// Numbers that no other test gives a pane.
pub(super) const FIRST: PaneId = 9800;

/// A window with five tabs and the bar along the top or at the foot.
fn bar(cx: &mut TestAppContext, at: StripAt) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Horizontal;
        ws.config.strip_at = at;
        for n in 0..5 {
            tab_of(&mut ws, &[FIRST + n], &format!("tab {n}"), window, cx);
        }
        ws.active = 1;
        ws
    });
    render_frame(handle, cx);
    (guard, handle, workspace)
}

/// The box of the control or the layer with this name in the last frame: left, top, width, height.
pub(super) fn box_of(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> [f32; 4] {
    let seen = spots(cx, handle, "");
    seen.get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn; seen: {:?}", seen.keys().collect::<Vec<_>>()))
}

/// How far a thing that stands clear of a holder is from it, along the side of the panes: its top edge under the holder's foot, or its foot over the holder's head. The holder is the capsule (a
/// box that a probe wrote is the capsule's inside, and its line, `RIM`, is outside it).
fn clear(thing: [f32; 4], holder: [f32; 4], under: bool) -> f32 {
    if under { thing[1] - (holder[1] + holder[3] + RIM) } else { (holder[1] - RIM) - (thing[1] + thing[3]) }
}

fn pointer_rests_on(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let control = box_of(cx, handle, name);
    point_to(cx, handle, (control[0] + control[2] / 2.0, control[1] + control[3] / 2.0));
    pass(cx, Duration::from_millis(1500));
}

#[gpui_kit::test]
fn the_menu_of_the_bar_stands_clear_under_its_capsule_along_the_top_and_over_it_at_the_foot(cx: &mut TestAppContext) {
    for (at, under) in [(StripAt::Top, true), (StripAt::Bottom, false)] {
        let (_guard, handle, workspace) = bar(cx, at);
        let capsule = box_of(cx, handle, "bar-capsule-window");
        let door = box_of(cx, handle, "bar-more");
        let pointer = gpui_kit::point(gpui_kit::px(door[0] + door[2] / 2.0), gpui_kit::px(door[1] + door[3] / 2.0));
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_more_menu(pointer, window, cx))).expect("the window is open");
        // MENDED to the way a menu mounts (`MENU_IN`: 100 ms and 2 points of slide): a frame drawn at once reads it 2 under its place, so one frame is drawn, the clock goes on, and the place is read in the next.
        render_frame(handle, cx);
        pass(cx, Duration::from_millis(500));
        let menu = box_of(cx, handle, "bar-menu");
        let gap = clear(menu, capsule, under);
        assert!((gap - OPENS_CLEAR).abs() <= WITHIN, "{at:?}: the menu stands {gap} clear of the capsule, and {OPENS_CLEAR} is where everything that opens from the bar stands: {menu:?} {capsule:?}");
    }
}

#[gpui_kit::test]
fn a_list_that_a_button_of_the_bar_opens_stands_where_its_menu_does(cx: &mut TestAppContext) {
    for (at, under) in [(StripAt::Top, true), (StripAt::Bottom, false)] {
        let (_guard, handle, workspace) = bar(cx, at);
        let capsule = box_of(cx, handle, "bar-capsule-window");
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_notices(window, cx))).expect("the window is open");
        // MENDED to the way a list mounts (`MENU_IN`): drawn once, the clock goes on, and the place is read in the next frame.
        render_frame(handle, cx);
        pass(cx, Duration::from_millis(500));
        let list = box_of(cx, handle, "notices-list");
        let gap = clear(list, capsule, under);
        assert!((gap - OPENS_CLEAR).abs() <= WITHIN, "{at:?}: the list stands {gap} clear of the capsule, and {OPENS_CLEAR} is where a menu of the bar stands: {list:?} {capsule:?}");
    }
}

#[gpui_kit::test]
fn the_tip_of_a_button_of_the_bar_stands_on_the_side_of_the_panes_and_clear_of_the_capsule(cx: &mut TestAppContext) {
    for (at, under) in [(StripAt::Top, true), (StripAt::Bottom, false)] {
        let (_guard, handle, _workspace) = bar(cx, at);
        let capsule = box_of(cx, handle, "bar-capsule-window");
        pointer_rests_on(cx, handle, "files");
        let tip = box_of(cx, handle, "tooltip");
        // A top tooltip clears the whole header. The foot still opens above its capsule.
        if under {
            let bottom = cx.update_window(handle, |_, window, _| crate::widgets::header_bottom(window)).expect("the window is open");
            assert!(bottom > 0.0 && (tip[1] - bottom - crate::scale::lens(6.0)).abs() <= WITHIN, "header ends at {bottom}, tip at {tip:?}");
        } else {
            let gap = clear(tip, capsule, false);
            assert!((gap - OPENS_CLEAR).abs() <= WITHIN, "tip {tip:?} should clear the foot capsule {capsule:?} by {OPENS_CLEAR}");
        }
    }
}

#[gpui_kit::test]
fn a_card_that_arrives_by_itself_hangs_from_the_bar_where_the_bar_is_and_not_from_the_top_of_the_window(cx: &mut TestAppContext) {
    // The card of a newer Cursio comes with no press, so it has no control to open from: it hangs from the bar's row, which is at the foot for a bar at the foot (it hung from the window's top right
    // there, 700 points from the mark that it speaks of).
    for (at, under) in [(StripAt::Top, true), (StripAt::Bottom, false)] {
        let dir = crate::testkit::scratch::fresh(&format!("opens-from-{at:?}"));
        let (_guard, handle, _workspace) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            ws.config.tabs = TabsLayout::Horizontal;
            ws.config.strip_at = at;
            tab_of(&mut ws, &[FIRST], "agent", window, cx);
            ws.update.installed = "0.1.0-alpha.1".to_string();
            ws.update.repo = Some("cursio-dev/cursio".to_string());
            ws.update.path = dir.join("update.json");
            let record = crate::update_check::Record { answered: crate::update_check::now(), newest: "0.1.0-alpha.2".to_string(), ..Default::default() };
            ws.update.learn(record);
            ws
        });
        render_frame(handle, cx);
        let capsule = box_of(cx, handle, "bar-capsule-window");
        let card = box_of(cx, handle, "update-card");
        let gap = clear(card, capsule, under);
        assert!((gap - OPENS_CLEAR).abs() <= WITHIN, "{at:?}: the card that comes by itself stands {gap} clear of the capsule, as everything that opens from the bar does: {card:?} {capsule:?}");
    }
}

/// A window in one row: the list of the tabs is put away, two panes side by side, and the heads are the row. It is as tall as the longest menu needs under the row, for a menu that is taller than the
/// room below its button is slid up by the library, as it always was, and is not the thing that is read.
pub(super) fn one_row(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Vertical;
        tab_of(&mut ws, &[FIRST, FIRST + 1], "front", window, cx);
        tab_of(&mut ws, &[FIRST + 2], "other", window, cx);
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(1500.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        workspace.update(cx, |ws, cx| ws.run_command(Command::HideTabList, window, cx));
    })
    .expect("the window is open");
    render_frame(handle, cx);
    (guard, handle, workspace)
}

#[gpui_kit::test]
fn the_menu_that_a_heads_button_opens_stands_clear_under_the_tools_and_not_at_the_pointer(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = one_row(cx);
    // Mended to the new fact (his A1405, rule 8): the first head draws the button of the window's menu only while a line of that menu is live, so a newer version waits in this window.
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.update.rows = vec![update_notice::Newer {
                name: "Cursio".to_string(),
                installed: "0.1.0-alpha.1".to_string(),
                newest: "0.1.0-alpha.2".to_string(),
                action: update_notice::Action::OpenPage("https://example.invalid/releases/latest".to_string()),
            }];
            cx.notify();
        })
    });
    render_frame(handle, cx);
    // The window's door of the first head, and the dots of each head: (the button, the pane whose head it is in, whether it is the window's door).
    let buttons = [(format!("pane-move-{FIRST}"), FIRST, false), ("bar-more".to_string(), FIRST, true), (format!("pane-move-{}", FIRST + 1), FIRST + 1, false)];
    for (name, pane, door) in buttons {
        let tool = box_of(cx, handle, &name);
        // The button is pressed on its middle, which is where the menu used to begin, over the button's lower half.
        let pointer = gpui_kit::point(gpui_kit::px(tool[0] + tool[2] / 2.0), gpui_kit::px(tool[1] + tool[3] / 2.0));
        cx.update_window(handle, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let at = ws.head_menu_at(pane, pointer);
                if door {
                    ws.open_window_menu(pane, at, window, cx);
                } else {
                    ws.open_head_menu(pane, at, window, cx);
                }
            })
        })
        .expect("the window is open");
        let menu = box_of(cx, handle, "pane-menu");
        let gap = menu[1] - (tool[1] + tool[3]);
        assert!((gap - OPENS_CLEAR).abs() <= WITHIN, "{name}: the menu begins {gap} under the button, and {OPENS_CLEAR} is where a menu of the bar begins: {menu:?} {tool:?}");
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_pane_menu(window, cx))).expect("the window is open");
    }
}

#[gpui_kit::test]
fn the_card_of_a_pane_stands_clear_under_the_tools_of_its_head_and_not_over_the_first_of_them(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = two_panes(cx);
    // The second pane of `two_panes` (its number is 62): the head that its own test rests on, at a point right of the middle where nothing of the head has a tip of its own.
    let heads = spots(cx, handle, "pane-");
    let head = heads.get("pane-head-62").copied().expect("the head of the second pane is drawn");
    let tools = heads.get("pane-move-62").copied().expect("its dots are drawn");
    let at = (head[0] + head[2] * 0.55, head[1] + head[3] / 2.0);
    point_to(cx, handle, at);
    pass(cx, Duration::from_millis(1550));
    let card = box_of(cx, handle, "tab-card");
    let gap = card[1] - (tools[1] + tools[3]);
    assert!((gap - OPENS_CLEAR).abs() <= WITHIN, "the card begins {gap} under the head's tools and {OPENS_CLEAR} is where everything that opens from a head begins: {card:?} {tools:?}");
    assert!(card[1] >= head[1] + PANE_EDGE + 24.0, "and it does not lie over the tools: {card:?} {head:?}");
}
