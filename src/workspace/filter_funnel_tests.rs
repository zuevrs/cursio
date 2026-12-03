//! The filter of the list is a funnel in the FOOT of the list (`design36_filter_button_in_the_sidebar`, his A735 «кнопку фильтра - только что агенты делают - я бы перенес
//! куда нибудь в сайдбар вверх или вниз как у рекса», and his picture of A762, «фильтр кстати у рекса тоже внизу»: Rex's Activity filter stands at the left of the foot of its
//! list, its two new-tab buttons at the right of the same row). The button `side-eye` is drawn whenever the list is, at the left of the foot row with the plus at the right of it,
//! inside the column at every width the column has; a press on it does what it always did (the list is only what the agents do, and back); and the bar's one menu has a
//! line for it only where the foot is not on the screen: a list that is put away, and the drawer of a list that hides itself. The windows are GPUI's test platform with
//! stand-in panes.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::spots;
use super::sidebar::{FOOT, funnel_has_a_line};
use super::tab_list_rows_tests::{agent, set};
use super::*;
use crate::chrome_buttons::{self, Place};
use crate::config::{TabsHide, TabsLayout, TabsSide};
use crate::controls;
use crate::wire::AgentState;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};
use std::collections::BTreeMap;
use crate::testkit::steps::{settle_clock as settle};

// Numbers that no other test gives a pane.
const SHELL: PaneId = 9944;
const WORKS: PaneId = 9945;
const DONE: PaneId = 9946;

/// What the foot keeps clear at each side of its row (`FOOT`'s row in `side_column`: 14 points of padding).
const FOOT_SIDE: f32 = 14.0;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window 1000 points wide with the tabs in the list: a plain Terminal, an agent at work and an agent that is done. `tweak` says whatever else a test wants before the first frame.
fn open(cx: &mut TestAppContext, tweak: impl FnOnce(&mut Workspace) + 'static) -> Scene {
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = TabsLayout::Vertical;
                for (id, name) in [(SHELL, "a shell"), (WORKS, "works"), (DONE, "done")] {
                    tab_of(&mut ws, &[id], name, window, cx);
                }
                ws.active = 0;
                tweak(&mut ws);
                ws
            })
        })
        .expect("a window")
    });
    set(cx, &view, WORKS, agent(AgentState::Working, Some("Reading src/lib.rs")));
    set(cx, &view, DONE, agent(AgentState::Done, None));
    settle(cx);
    (guard, handle, view)
}

/// Every control that the last frame drew, by name: its left and top edge, its width and its height.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    spots(cx, handle, "")
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

/// The tabs that the list draws a row for, as the places of the tabs.
fn rows(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    spots(cx, handle, "side-tab-").into_keys().filter(|name| name["side-tab-".len()..].chars().all(|letter| letter.is_ascii_digit())).collect()
}

fn activity(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).sidebar.activity)
}

/// The buttons that the bar's one menu has a line for, as the last frame left them.
fn away(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<&'static str> {
    cx.update(|cx| workspace.read(cx).bar_away.borrow().clone())
}

/// A press on the control of this name, as the mouse makes it. It is a double press (`click_count` 2) for the reason that `tab_list_hide_tests` gives (a plain press in the first row
/// of the list is also a press on the place that drags the window, which GPUI's test window cannot do); at the foot it makes no difference, and the button takes either as a click.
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

/// What the foot shows of a list at the left or the right edge: the funnel at the left of the row, the plus at the right of it, both on the middle of the foot, in the one size of the
/// bar's buttons, the funnel's left edge `FOOT_SIDE` from the column's and the plus's right edge `FOOT_SIDE` from the column's other side, a gap between the two that is never closed.
fn assert_the_foot(seen: &BTreeMap<String, [f32; 4]>, asked: f32, column: f32) {
    let list = seen["sidebar"];
    assert!(near(list[2], column), "{asked} asked: the column is {column} wide: {list:?}");
    let (funnel, plus) = (seen["side-eye"], seen["new-tab"]);
    assert!(near(funnel[2], controls::CONTROL) && near(funnel[3], controls::CONTROL), "the bar's one size, 28 by 28: {funnel:?}");
    assert!(near(plus[2], controls::CONTROL) && near(plus[3], controls::CONTROL), "and the plus is the same: {plus:?}");
    assert!(near(funnel[0], list[0] + FOOT_SIDE), "at {column} the funnel is at the left of the foot, {FOOT_SIDE} from the column's edge: {funnel:?} in {list:?}");
    assert!(near(plus[0] + plus[2], list[0] + list[2] - FOOT_SIDE), "and the plus is at the right of it, {FOOT_SIDE} from the other edge: {plus:?} in {list:?}");
    assert!(funnel[0] + funnel[2] + controls::SM <= plus[0], "with a gap between them at the least column too: {funnel:?} {plus:?}");
    let middle = list[1] + list[3] - FOOT / 2.0;
    assert!(near(funnel[1] + funnel[3] / 2.0, middle) && near(plus[1] + plus[3] / 2.0, middle), "both on the middle of the foot, the last {FOOT} of the column: {funnel:?} {plus:?} {list:?}");
}

/// The widths of the foot: a list is never narrower than its least or wider than its most, whatever was dragged, so 160 and 420 are asked and the column that comes is the bound.
/// At each of the four the funnel stands at the left of the foot row and the plus at the right, inside the column, under the last row of the tabs and far from the head, which has the
/// button that puts the list away and, where the column has the room, the Sessions clock after it (`build297_sessions_in_the_list` took it out, his A1212a put it back), no layout button and no funnel.
#[gpui_kit::test]
fn the_funnel_stands_at_the_left_of_the_foot_and_the_plus_at_the_right_at_every_width_of_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, |_| {});
    for (asked, column) in [(160.0, crate::sidebar::LEAST), (220.0, 220.0), (300.0, 300.0), (420.0, crate::sidebar::MOST)] {
        cx.update(|cx| {
            workspace.update(cx, |ws, cx| {
                ws.sidebar.width = Some(asked);
                cx.notify();
            })
        });
        let seen = boxes(cx, handle);
        assert_the_foot(&seen, asked, column);
        let funnel = seen["side-eye"];
        let last_row = seen["side-tab-2"];
        assert!(funnel[1] >= last_row[1] + last_row[3], "the foot is under the last row of the tabs: {funnel:?} {last_row:?}");
        let head = ["side-hide"].iter().filter_map(|name| seen.get(*name).copied()).collect::<Vec<[f32; 4]>>();
        assert!(!head.is_empty(), "the head keeps the hide button at every width: {:?}", seen.keys().collect::<Vec<_>>());
        assert!(!seen.contains_key("tabs-layout"), "the layout button is no button (fix417)");
        assert!(head.iter().all(|at| at[1] + at[3] <= funnel[1]), "the head is over the funnel and has no funnel of its own: {head:?} {funnel:?}");
        // Mended to the new fact by `build297_sessions_in_the_list` (his A857, rule 8): Sessions open inside the list, as its group `Earlier`, so the head had no Sessions button
        // at any width; the funnel never gives way either. MENDED again (`pack_tab_list_one_rule_1202`, his A1212a, rule 8): the head has the clock the bar has, after the hide button, where the column has the room
        // for it (`tab_list_hide_tests` pins where), over the funnel, and the funnel never gives way for it.
        if let Some(clock) = seen.get("sessions") {
            assert!(clock[1] + clock[3] <= funnel[1], "the clock is in the head, over the funnel, at {column}: {clock:?} {funnel:?}");
        }
    }
}

/// The foot of a list at the RIGHT edge is the foot of a list at the left, not its mirror: the funnel stays at the left of the row and the plus at the right (the head is the one that
/// is mirrored, with the button that puts the list away at the window's edge).
#[gpui_kit::test]
fn the_foot_of_a_list_at_the_right_edge_is_not_mirrored(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, |ws| {
        ws.config.tabs_side = TabsSide::Right;
        ws.sidebar.choose(TabsSide::Right, 300.0);
    });
    let seen = boxes(cx, handle);
    assert!(seen["sidebar"][0] > 500.0, "the list is at the right edge: {:?}", seen["sidebar"]);
    assert_the_foot(&seen, 300.0, 300.0);
}

/// The calm set does not hide the funnel (it is no choice), and the layout button is no button (fix417): the head is the hide button alone (Sessions open inside the list since
/// `build297_sessions_in_the_list`), and the foot has the funnel and the plus.
#[gpui_kit::test]
fn the_calm_list_has_the_funnel_in_the_foot_and_one_button_in_the_head(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, |ws| {
        ws.config.bar_buttons_hidden = Some(chrome_buttons::calm_ids(Place::Bar));
        ws.sidebar.width = Some(crate::sidebar::LEAST);
    });
    let seen = boxes(cx, handle);
    let drawn: Vec<&str> = ["side-hide", "sessions", "tabs-layout", "side-eye", "new-tab"].into_iter().filter(|name| seen.contains_key(*name)).collect();
    assert_eq!(drawn, ["side-hide", "side-eye", "new-tab"], "no Sessions button and no layout button in the head: {:?}", seen.keys().collect::<Vec<_>>());
    assert_the_foot(&seen, crate::sidebar::LEAST, crate::sidebar::LEAST);
}

/// A press does what the button did: it turns the list to only what the agents do, and a second press back to every tab. The Terminal with no agent has a row only in the second. The
/// funnel does not move while the list changes under it.
#[gpui_kit::test]
fn a_press_on_the_funnel_turns_the_list_to_only_what_the_agents_do_and_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, |_| {});
    let before = boxes(cx, handle)["side-eye"];
    assert!(!activity(cx, &workspace), "every tab is how the list begins");
    assert_eq!(rows(cx, handle), ["side-tab-0", "side-tab-1", "side-tab-2"], "every tab has its row");
    press(cx, handle, "side-eye");
    assert!(activity(cx, &workspace), "the press turns the filter on");
    assert_eq!(rows(cx, handle), ["side-tab-1", "side-tab-2"], "only what the agents do: the Terminal with no agent has no row");
    let on = boxes(cx, handle)["side-eye"];
    assert!(near(on[0], before[0]) && near(on[1], before[1]), "and the funnel is where it was: {before:?} {on:?}");
    press(cx, handle, "side-eye");
    assert!(!activity(cx, &workspace), "the second press turns it off");
    assert_eq!(rows(cx, handle), ["side-tab-0", "side-tab-1", "side-tab-2"], "and every tab has its row again");
}

/// The funnel is drawn, so the bar's one menu has no line for it; a list that is put away and the drawer of a list that hides itself have no foot on the screen, so there the line
/// stands in for it. A window in one row is the list that is put away: its first head's `...` has the line (`one_row_away`).
#[gpui_kit::test]
fn the_bar_menu_has_a_line_for_the_funnel_only_where_the_foot_is_not_on_the_screen(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, |_| {});
    let seen = boxes(cx, handle);
    assert!(seen.contains_key("side-eye"), "the list stands: its foot has the funnel");
    assert!(!away(cx, &workspace).contains(&"side-eye"), "so the menu has no line for it: {:?}", away(cx, &workspace));
    // The calm set: the funnel has no line, and the layout is no button, so it has none either (fix417).
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.bar_buttons_hidden = Some(chrome_buttons::calm_ids(Place::Bar));
            cx.notify();
        })
    });
    let seen = boxes(cx, handle);
    assert!(seen.contains_key("side-eye") && !away(cx, &workspace).contains(&"tabs-layout") && !away(cx, &workspace).contains(&"side-eye"), "{:?}", away(cx, &workspace));
    // A list that is put away: no foot on the screen, and the line stands in for the funnel.
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.bar_buttons_hidden = None;
            ws.sidebar.away = true;
            cx.notify();
        })
    });
    let seen = boxes(cx, handle);
    assert!(!seen.contains_key("side-eye"), "the list is away: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(away(cx, &workspace).contains(&"side-eye"), "the line stands in for the funnel: {:?}", away(cx, &workspace));
    // The list comes back with its foot, and the line goes.
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.sidebar.away = false;
            cx.notify();
        })
    });
    let seen = boxes(cx, handle);
    assert!(seen.contains_key("side-eye") && !away(cx, &workspace).contains(&"side-eye"), "{:?} {:?}", seen.keys().collect::<Vec<_>>(), away(cx, &workspace));
    // A list that hides itself: nothing of it is on the screen until the drawer is up, and the menu has the line.
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.tabs_hide = TabsHide::Auto;
            cx.notify();
        })
    });
    let seen = boxes(cx, handle);
    assert!(!seen.contains_key("side-eye"), "the drawer is shut: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(away(cx, &workspace).contains(&"side-eye"), "the line stands in for the funnel: {:?}", away(cx, &workspace));
    // The tabs along the top have no list and no foot: no funnel and no line.
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.tabs = TabsLayout::Horizontal;
            ws.config.tabs_hide = TabsHide::Never;
            cx.notify();
        })
    });
    let seen = boxes(cx, handle);
    assert!(!seen.contains_key("side-eye") && !away(cx, &workspace).contains(&"side-eye"), "{:?} {:?}", seen.keys().collect::<Vec<_>>(), away(cx, &workspace));
}

#[test]
fn the_line_of_the_one_menu_is_for_a_list_that_is_put_away_and_for_the_drawer_and_nothing_else() {
    // (the list hides itself, the list is put away) -> the line.
    assert!(funnel_has_a_line(true, false), "the drawer of a list that hides itself: its foot is not on the screen");
    assert!(funnel_has_a_line(false, true), "a list that is put away has no foot to hold the funnel");
    assert!(!funnel_has_a_line(false, false), "a list that is drawn has the funnel in its foot, and tabs along the top have nothing to filter: no line");
    assert!(funnel_has_a_line(true, true), "and the two together are still one line");
}

#[test]
fn the_widths_that_a_list_cannot_have_are_the_bounds_and_the_foot_fits_the_least() {
    // 160 and 420 are asked of a window and come out as the least and the most column (`sidebar::width`), so the foot is only ever laid out in 200 to 380.
    assert_eq!(crate::sidebar::width(1000.0, true, Some(160.0)), crate::sidebar::LEAST);
    assert_eq!(crate::sidebar::width(1000.0, true, Some(420.0)), crate::sidebar::MOST);
    // The least column (200) has room for the funnel and the plus with a gap between them and the foot's padding at each side: 14 + 28 + 8 + 28 + 14 = 92.
    let (button, gap) = (controls::CONTROL, controls::SM);
    assert!(2.0 * FOOT_SIDE + 2.0 * button + gap <= crate::sidebar::LEAST);
    // And the buttons stand in a row that is tall enough for them: the foot is 46, the buttons 28.
    assert!(button <= FOOT);
}

/// The funnel wears the filter's sign and no longer the eye's: the foot's button is built with `assets::FILTER`, the sign of the `...` menu's line and of the Sessions panel's filter.
#[test]
fn the_funnel_wears_the_filter_sign() {
    let foot = include_str!("sidebar.rs");
    assert!(foot.contains(r#"controls::bar_button("side-eye", assets::FILTER, theme)"#), "the foot's button wears the funnel");
    assert!(!foot.contains(r#"controls::bar_button("side-eye", assets::EYE, theme)"#), "and not the eye");
}
