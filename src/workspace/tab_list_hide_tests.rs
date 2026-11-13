//! The whole list of tabs goes away from a button and comes back from one (`build130_tab_list_one_list`, group 6, his A555 «формат скрытий и отображения
//! не как рекс»: Rex hides its list as one piece and says where it went). The first button of the list's head, the panel at the left edge (`side-hide`),
//! puts the list away; the bar then names the tab in front and has the same button in the same place (`side-show`) to bring it back, with Sessions after
//! it where Sessions was. The palette's two commands (`Hide the tab list`, `Show the tab list`) and the View menu's one line do what the buttons do.
//! What is put away is the window's own memory (`SidebarState::away`, the swipe's): the `tabs` key is not touched, the width that was dragged is kept, and
//! a restart has the list again. The windows are GPUI's test platform and nothing is saved anywhere.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::spots;
use super::sidebar::head_has_sessions;
use super::*;
use crate::config::{TabsHide, TabsLayout};
use crate::controls;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window `width` points wide with three tabs, the tabs in the list, and `tweak` for whatever else a test wants said before the first frame.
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
                for n in 0..3 {
                    tab_of(&mut ws, &[100 + n], &format!("tab {n}"), window, cx);
                }
                ws.active = 0;
                tweak(&mut ws);
                ws
            })
        })
        .expect("a window")
    });
    let scene = (guard, handle, view);
    settle(cx);
    scene
}

/// Time passes for what eases in (the column that comes or goes, a tooltip), and what was asked away from the window comes back.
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

fn names(seen: &BTreeMap<String, [f32; 4]>) -> Vec<&str> {
    seen.keys().map(String::as_str).collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

/// How wide the column is in a window `window` points wide, as the window computes it.
fn column(cx: &mut TestAppContext, workspace: &Entity<Workspace>, window: f32) -> f32 {
    cx.update(|cx| workspace.read(cx).side_width(window))
}

fn away(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).sidebar.away)
}

/// A press on the control of this name, as the mouse makes it. It is a double press (`click_count` 2): a plain press in the first row of the list is also a
/// press on the place that drags the window (`drag_window`: `start_window_move`), which GPUI's test window cannot do and stops the test for; a double
/// press asks that place for the title bar's double click instead, which the test window takes as nothing. The button takes either as a click.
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

/// What the window asks of its shell from now on: the picks that came out of it for the layout of the tabs.
fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Rc<RefCell<Vec<Pick>>> {
    let picks: Rc<RefCell<Vec<Pick>>> = Rc::default();
    let log = picks.clone();
    cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::RailPick(pick) = event {
                log.borrow_mut().push(pick.clone());
            }
        })
        .detach();
    });
    picks
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.run_command(command, window, cx));
    })
    .expect("the window is open");
    settle(cx);
}

/// Whether the palette offers a command of this title.
fn offered(cx: &mut TestAppContext, workspace: &Entity<Workspace>, title: &str) -> bool {
    cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.title.eq_ignore_ascii_case(title)))
}

#[gpui_kit::test]
fn the_first_button_of_the_head_puts_the_whole_list_away_and_the_bar_has_the_same_button_where_it_was_to_bring_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, |_| {});
    let listed = boxes(cx, handle);
    let wide = column(cx, &workspace, 1000.0);
    assert!(wide > 0.0 && listed.contains_key("side-list") && !listed.contains_key("side-show"), "{:?}", names(&listed));
    // The head: the three buttons on one line a gap apart, the hide button first. Mended to the new fact by design36 (his A762, rule 8): the eye stood at the far end of the head;
    // the funnel of the filter is in the foot of the list now (at the left of the plus), so the head ends with the layout button, inside the column.
    let (hide, sessions, layout, eye) = (listed["side-hide"], listed["sessions"], listed["tabs-layout"], listed["side-eye"]);
    assert!(near(hide[1], sessions[1]) && near(hide[1], layout[1]), "one row: {hide:?} {sessions:?} {layout:?}");
    assert!(near(sessions[0], hide[0] + hide[2] + controls::SM), "the Sessions button is one gap after the hide button: {hide:?} {sessions:?}");
    assert!(near(layout[0], sessions[0] + sessions[2] + controls::SM), "and the layout button one gap after that: {sessions:?} {layout:?}");
    assert!(layout[0] + layout[2] <= wide, "the last button of the head is inside the column: {layout:?}");
    assert!(eye[1] >= hide[1] + hide[3], "and the funnel is not in the head's row: it is the foot's, under the tabs: {hide:?} {eye:?}");

    press(cx, handle, "side-hide");
    let gone = boxes(cx, handle);
    assert!(away(cx, &workspace), "the press put the list away");
    assert_eq!(column(cx, &workspace, 1000.0), 0.0, "and the panes have its room");
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_eq!(ws.config.tabs, TabsLayout::Vertical, "the file's word for the layout is not changed: it is the window's own memory");
        assert_eq!(ws.sidebar.width, None, "the width that was dragged is kept");
    });
    for name in ["side-list", "side-hide", "side-eye", "sidebar", "tab-strip", "tabs-layout"] {
        assert!(!gone.contains_key(name), "{name} is not drawn while the list is away: {:?}", names(&gone));
    }
    // Mended to the new fact by `build149` t2 (rule 8): a list that is put away leaves ONE row and no bar (his A570, `one_row.rs`), so the same button is in the
    // first head of the panes, at the same distance from the window's left edge as the head's was and a row of the head's height down (the bar's was 44), Sessions
    // is after it, and the bar's `side-front-name-0` (the tab in front named) and `tabs-all` (the door to the other tabs) are gone with the bar: the head names
    // the pane, and the other tabs are the list that this button brings back, the search and the overview.
    let (show, kept) = (gone["side-show"], gone["sessions"]);
    assert!(near(show[0], hide[0]), "the way back is where the way away was, across: {show:?} {hide:?}");
    let head = gone["pane-head-100"];
    assert!(near(show[1] + show[3] / 2.0, head[1] + head[3] / 2.0), "and in the middle of the first head, which is the row now: {show:?} {head:?}");
    assert!(near(kept[0], sessions[0]), "and Sessions did not move across: {kept:?} {sessions:?}");
    assert!(!gone.contains_key("side-front-name-0") && !gone.contains_key("tabs-all"), "the bar is not drawn, so neither is what it had: {:?}", names(&gone));

    press(cx, handle, "side-show");
    let back = boxes(cx, handle);
    assert!(!away(cx, &workspace) && column(cx, &workspace, 1000.0) == wide, "the list is back as wide as it was");
    assert!(back.contains_key("side-list") && back.contains_key("side-hide") && !back.contains_key("side-show"), "{:?}", names(&back));
    assert!(near(back["side-hide"][0], hide[0]) && near(back["sessions"][0], sessions[0]), "the buttons are where they were");
}

#[gpui_kit::test]
fn a_list_that_was_dragged_wider_comes_back_as_wide_and_a_restart_has_it_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, |ws| ws.sidebar.width = Some(310.0));
    assert_eq!(column(cx, &workspace, 1000.0), 310.0);
    boxes(cx, handle);
    press(cx, handle, "side-hide");
    assert_eq!(column(cx, &workspace, 1000.0), 0.0);
    // Nothing of the window's memory goes to the layout file: the state a restart reads has no word about it.
    let state = cx.update(|cx| serde_json::to_string(&workspace.read(cx).state(cx)).expect("the state is written"));
    assert!(!state.contains("away") && !state.contains("hidden_list"), "{state}");
    boxes(cx, handle);
    press(cx, handle, "side-show");
    assert_eq!(column(cx, &workspace, 1000.0), 310.0, "the width that was dragged is the width it comes back to");
}

#[gpui_kit::test]
fn the_two_commands_of_the_palette_are_offered_by_what_the_list_does_and_do_what_the_buttons_do(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, |_| {});
    let (hide, show) = ("Hide the tab list", "Show the tab list");
    assert!(offered(cx, &workspace, hide) && !offered(cx, &workspace, show), "the list stands: the one thing to say is hide");
    run(cx, handle, &workspace, Command::HideTabList);
    assert!(away(cx, &workspace) && column(cx, &workspace, 1000.0) == 0.0, "the command puts it away");
    assert!(!offered(cx, &workspace, hide) && offered(cx, &workspace, show), "it is away: the one thing to say is show");
    let picks = listen(cx, &workspace);
    run(cx, handle, &workspace, Command::ShowTabList);
    assert!(!away(cx, &workspace) && column(cx, &workspace, 1000.0) > 0.0, "the other brings it back");
    assert!(picks.borrow().is_empty(), "and nothing was written for either: {:?}", picks.borrow());
    // A command that has nothing to put away does nothing: the tabs along the top have no list, and a window that hides its list has the drawer.
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.config.tabs = TabsLayout::Horizontal;
        cx.notify();
    }));
    assert!(!offered(cx, &workspace, hide) && !offered(cx, &workspace, show), "tabs along the top: neither is offered");
    run(cx, handle, &workspace, Command::HideTabList);
    assert!(!away(cx, &workspace), "and the command, said anyway, puts nothing away");
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.config.tabs = TabsLayout::Vertical;
        ws.config.tabs_hide = TabsHide::Auto;
        cx.notify();
    }));
    assert!(!offered(cx, &workspace, hide), "a list that hides itself has its drawer: the one that puts the whole list away is not offered");
    run(cx, handle, &workspace, Command::HideTabList);
    assert!(!away(cx, &workspace), "and said anyway it does nothing");
}

#[gpui_kit::test]
fn the_view_menus_line_does_what_the_buttons_do_and_asks_for_the_list_where_the_tabs_are_along_the_top(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, |_| {});
    let picks = listen(cx, &workspace);
    let item = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            let focus = workspace.read(cx).panes[&100].view.read(cx).focus.clone();
            window.focus(&focus, cx);
            window.dispatch_action(Box::new(ToggleTabList), cx);
        })
        .expect("the window is open");
        settle(cx);
    };
    item(cx);
    assert!(away(cx, &workspace), "the line puts a list that stands away");
    item(cx);
    assert!(!away(cx, &workspace), "and brings back a list that is away");
    assert!(picks.borrow().is_empty(), "{:?}", picks.borrow());
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.config.tabs = TabsLayout::Horizontal;
        cx.notify();
    }));
    item(cx);
    assert_eq!(*picks.borrow(), [Pick::Tabs(TabsLayout::Vertical)], "with the tabs along the top there is no list to show: the line asks for the vertical tabs");
}

// Mended to the new fact by design36 (his A762, rule 8): the head counted four buttons (the eye was the fourth, at the far end) and now has three, the funnel of the filter being the
// foot's; the room that it counts is kept as it was, so the Sessions button still gives way at the least column, and the funnel, in the foot, never does.
#[gpui_kit::test]
fn a_column_too_narrow_for_the_head_drops_the_sessions_button_first(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, |_| {});
    let rest = boxes(cx, handle);
    assert!(["side-hide", "sessions", "tabs-layout", "side-eye"].iter().all(|name| rest.contains_key(*name)), "{:?}", names(&rest));
    assert!(near(rest["side-eye"][0], 14.0) && rest["side-eye"][1] >= rest["tabs-layout"][1] + rest["tabs-layout"][3], "the funnel stands in the foot, 14 in from the column's edge at 240: {:?}", rest["side-eye"]);
    // The least column (200): the traffic lights' room and the head's four places are more than it has, and Sessions is the one that gives way.
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.sidebar.width = Some(crate::sidebar::LEAST);
        cx.notify();
    }));
    let narrow = boxes(cx, handle);
    assert!(!narrow.contains_key("sessions"), "the Sessions button gives way at {}: {:?}", crate::sidebar::LEAST, names(&narrow));
    assert!(["side-hide", "tabs-layout", "side-eye"].iter().all(|name| narrow.contains_key(*name)), "the other two stay, and the funnel in the foot: {:?}", names(&narrow));
    let (hide, layout, eye) = (narrow["side-hide"], narrow["tabs-layout"], narrow["side-eye"]);
    assert!(near(layout[0], hide[0] + hide[2] + controls::SM), "the layout button is one gap after the hide button: {hide:?} {layout:?}");
    assert!(layout[0] + layout[2] <= crate::sidebar::LEAST - 12.0 + 0.5, "the head's last button is inside the column: {layout:?}");
    assert!(near(eye[0], 14.0) && eye[0] + eye[2] <= crate::sidebar::LEAST - 12.0 + 0.5, "and the funnel is inside it: {eye:?}");
}

#[gpui_kit::test]
fn a_window_under_the_least_for_a_column_keeps_its_strip_and_has_no_way_back_to_draw(cx: &mut TestAppContext) {
    // The list was put away, and the window was made narrower than any column: the tabs are in the strip, as they are in such a window with the
    // list in the layout, and the button that brings the list back would bring nothing.
    let (_guard, handle, _workspace) = open(cx, 479.0, |ws| ws.sidebar.away = true);
    let seen = boxes(cx, handle);
    assert!(seen.contains_key("tab-strip") && !seen.contains_key("side-show") && !seen.contains_key("side-hide"), "{:?}", names(&seen));
}

#[test]
fn the_head_has_room_for_the_sessions_button_from_236_points_beside_the_traffic_lights_and_from_164_in_full_screen() {
    // A Mac's window (a Windows window keeps no room for traffic lights: `left_room_for`).
    let (windowed, full) = (left_room_for(false, false, 1.0), left_room_for(false, true, 1.0));
    assert_eq!((windowed, full), (88.0, controls::LG));
    // Four 28-point buttons (the bar's one height, `design::rhythm::CONTROL`), three gaps of 8 and the 12 points kept clear at the right: 148 from the
    // edge of the traffic lights. Mended to the new fact by `build133` t3 (rule 8): the buttons were 24 points, and it was 220 and 148 in all.
    assert!(!head_has_sessions(235.9, windowed) && head_has_sessions(236.0, windowed));
    assert!(!head_has_sessions(163.9, full) && head_has_sessions(164.0, full));
    // The column at rest has it, the least column has not, and in full screen the least column has.
    assert!(head_has_sessions(crate::sidebar::WIDTH, windowed) && !head_has_sessions(crate::sidebar::LEAST, windowed));
    assert!(head_has_sessions(crate::sidebar::LEAST, full));
}

// Mended to the new fact by design36 (his A762, rule 8): the eye gave way in the head of a list at the right edge where a Windows window's three buttons (138 points over the right end
// of the top row, `caption.rs`) left it no room (`head_has_eye`: 262 points, so never in the column at rest). The funnel is the foot's now, the foot is the bottom row, and those buttons
// never stand over it: a drawn list has the funnel at every width and at either edge, and the one menu's line is for a list that is put away and for the drawer only.
#[test]
fn the_funnel_of_a_list_at_the_right_edge_is_never_left_to_the_menu_for_want_of_room() {
    use super::sidebar::funnel_has_a_line;
    assert!(!funnel_has_a_line(false, false), "a list that is drawn has its funnel, beside a Windows window's buttons as beside none");
    assert!(funnel_has_a_line(false, true) && funnel_has_a_line(true, false), "the line is for the list that is put away and the drawer of a list that hides itself");
}

/// The body of the first function in `source` that starts with `head`: up to the first line that is a lone closing brace at its indent.
fn body_of<'a>(source: &'a str, head: &str) -> &'a str {
    let start = source.find(head).unwrap_or_else(|| panic!("{head} is not in the file"));
    let rest = &source[start..];
    let end = rest.find("\n    }\n").expect("the function ends");
    &rest[..end]
}

#[test]
fn the_panel_sign_is_the_hide_button_and_the_sessions_button_wears_the_clock() {
    let sessions = body_of(include_str!("bar.rs"), "pub(super) fn sessions_toggle");
    assert!(sessions.contains("assets::HISTORY") && !sessions.contains("assets::PANEL_LEFT"), "{sessions}");
    // A list at the right (`tabs_side`, build187) wears the panel at ITS edge: the two buttons ask `panel_sign`, which holds both signs, the left edge's panel for a list at the
    // left (the one a window draws for its sidebar, as it always was) and the right edge's for a list at the right.
    let sign = body_of(include_str!("sidebar_hide.rs"), "pub(super) fn panel_sign");
    assert!(sign.contains("assets::PANEL_LEFT") && sign.contains("assets::PANEL_RIGHT"), "{sign}");
    for head in ["pub(super) fn hide_toggle", "pub(super) fn show_toggle"] {
        let body = body_of(include_str!("sidebar_hide.rs"), head);
        assert!(body.contains("self.panel_sign()"), "{head}: {body}");
        // One rule for the putting away and the bringing back (`sidebar_swipe.rs`): the buttons only ask it.
        for own in ["Command::", "Pick::", "config", "TabsLayout"] {
            assert!(!body.contains(own), "{head} has a rule of its own ({own}): {body}");
        }
    }
    // The menu line of the same button in the bar's menu wears the same sign.
    assert!(include_str!("bar_menu.rs").contains("\"sessions\" => assets::HISTORY"));
}
