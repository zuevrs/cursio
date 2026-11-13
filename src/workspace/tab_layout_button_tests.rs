//! The layout button (`tab_layout_button`, the owner's lift of 2026-10-24 for exactly this button): one icon button that takes the tabs from
//! the strip to the list at the left and from the list back to the strip. It stands right after the Sessions button, in the strip and in
//! the first row of the list; it is drawn only in a window that the list could be drawn in (`sidebar::WINDOW_LEAST`, 480 points); a press
//! asks for the flip by the very handler that the View menu's item has (`on_toggle_tab_layout`), so there is one rule for it; it is not a
//! Tab stop and it has no key (the menu item has none). The windows are GPUI's test platform. The shell that saves the `tabs` key to the
//! config file is not in them (`tab_layout_button_gui.sh` runs that half in a throwaway home, on the Mac mini), so no test here reads or
//! writes a config file: a window that is told the flip (`flip`) takes it up as `apply_config` does when the shell has saved it.

use super::bar::{layout_button_drawn, layout_button_face};
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::config::TabsLayout;
use crate::controls;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What a window asked of its shell: the picks that came out of it.
type Picks = Rc<RefCell<Vec<Pick>>>;

/// A window `width` points wide with `tabs` tabs, the tabs in the strip or in the list as `layout` says. Nothing of it is saved anywhere.
fn open(cx: &mut TestAppContext, width: f32, layout: TabsLayout, tabs: u32) -> Scene {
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
                ws.config.tabs = layout;
                for n in 0..tabs {
                    tab_of(&mut ws, &[100 + n], &format!("tab {n}"), window, cx);
                }
                ws.active = 0;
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

/// The window made `width` points wide, and drawn again.
fn resize_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
}

/// Every control that the last frame drew, by name: its left and top edge, its width and its height.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    spots(cx, handle, "")
}

/// What the window asks of its shell from now on (`RailPick`: the `tabs` key is the shell's to save).
fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Picks {
    let picks: Picks = Rc::default();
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

/// What the shell does when it has saved a pick of the tabs: the window is told the config that is in the file now.
fn flip(cx: &mut TestAppContext, workspace: &Entity<Workspace>, layout: TabsLayout) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let config = Config { tabs: layout, ..ws.config.clone() };
            ws.apply_config(&config, cx);
        });
    });
    settle(cx);
}

/// A press on the layout button, as the mouse makes it, through the window's real input path. It is a double press (`click_count` 2),
/// for a plain press in the first row of the list is also a press on the place that drags the window (`drag_window`: `start_window_move`),
/// which GPUI's test window cannot do and stops the test for; a double press asks that place for the title bar's double click instead,
/// which the test window takes as nothing. The button takes either as a click.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    spots(cx, handle, "");
    let (x, y) = crate::probe::centre("tabs-layout").expect("the layout button is drawn");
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

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

#[test]
fn the_button_is_drawn_in_the_strip_only_where_the_list_could_be_and_says_where_it_goes() {
    // The strip has it from the least window that has a column (480), and not under: the width is the one rule, and the column's own is
    // the same number.
    assert!(!layout_button_drawn(479.0) && layout_button_drawn(480.0) && layout_button_drawn(481.0));
    for width in (0..2000).map(|w| w as f32) {
        assert_eq!(layout_button_drawn(width), crate::sidebar::width(width, true, None) > 0.0, "{width}");
    }
    // In the strip it says Vertical tabs and shows a list; in the list it says Horizontal tabs and shows the window with its band across
    // the top; two pictures that are not the Sessions sign beside them.
    assert_eq!(layout_button_face(false), (assets::LIST, "Vertical tabs"));
    assert_eq!(layout_button_face(true), (assets::PANEL_TOP, "Horizontal tabs"));
    // The panel at the left is the button that puts the list away (`build130_tab_list_one_list`) and the clock is Sessions' own.
    for icon in [assets::LIST, assets::PANEL_TOP] {
        assert_ne!(icon, assets::PANEL_LEFT);
        assert_ne!(icon, assets::PANEL_RIGHT);
        assert_ne!(icon, assets::HISTORY);
    }
    // Its words are the palette's, without the verb: what the command of the same flip says it does.
    for (vertical, command) in [(false, Command::VerticalTabs), (true, Command::HorizontalTabs)] {
        let words = layout_button_face(vertical).1.to_lowercase();
        let title = command.title().to_lowercase();
        assert!(title.starts_with("switch to ") && title.ends_with(&words), "{title:?} and {words:?}");
    }
}

#[test]
fn the_two_pictures_of_the_button_are_drawn_here_on_the_grid_of_the_panel_signs() {
    use gpui_kit::AssetSource as _;
    let panel = assets::Assets.load(assets::PANEL_LEFT).unwrap().expect("the panel sign, the hide button's");
    let clock = assets::Assets.load(assets::HISTORY).unwrap().expect("the Sessions sign");
    for path in [assets::LIST, assets::PANEL_TOP] {
        assert!(path.starts_with("cursio/"), "{path} is drawn here: the kit's default set does not carry it");
        let svg = assets::Assets.load(path).unwrap().unwrap_or_else(|| panic!("{path} is not drawn"));
        let text = std::str::from_utf8(&svg).unwrap();
        assert!(text.contains("stroke=\"currentColor\"") && text.contains("viewBox=\"0 0 24 24\""), "{text}");
        assert_ne!(svg, panel, "{path} must not be the panel sign");
        assert_ne!(svg, clock, "{path} must not be the Sessions sign");
    }
    // The panel's band is a line across the frame near its top (build136: the set's panel-top, y 9 of 24; it was a rect and `M3 9.5h18` in the Lucide
    // drawing), as the panel signs have their bar, so the two signs are of one family.
    let top = String::from_utf8(assets::Assets.load(assets::PANEL_TOP).unwrap().unwrap().into_owned()).unwrap();
    assert!(top.contains(r#"d="M2.99219 9H20.9922""#), "{top}");
}

#[gpui_kit::test]
fn the_strip_has_the_button_right_after_the_sessions_toggle_and_before_the_tabs(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, 1000.0, TabsLayout::Horizontal, 3);
    let all = boxes(cx, handle);
    let (sessions, layout, first) = (all["sessions"], all["tabs-layout"], all["tab-0"]);
    // The same box as its neighbour (28 by 28, the bar's one height: `design::rhythm::CONTROL`, it was 24 by 24 until `build133` t3), on the same
    // line, one gap from it, and the tabs begin after it.
    assert!(near(layout[2], controls::CONTROL) && near(layout[3], controls::CONTROL), "{layout:?}");
    assert!(near(layout[1], sessions[1]), "one line: {layout:?} {sessions:?}");
    assert!(near(layout[0], sessions[0] + sessions[2] + controls::SM), "one gap after the Sessions button: {layout:?} {sessions:?}");
    assert!(first[0] >= layout[0] + layout[2], "the first tab is after the button: {first:?} {layout:?}");
    // The column is not drawn: the tabs are along the top.
    assert!(!all.contains_key("side-eye") && !all.keys().any(|name| name.starts_with("side-tab-")), "{:?}", all.keys().collect::<Vec<_>>());
}

// Mended to the new fact by design36 (his A762, rule 8): the eye stood at the far end of the first row; the funnel of the filter is the foot's now (at the left of the foot row,
// under the rows of the tabs), so the first row is the Sessions button and the layout button after it.
#[gpui_kit::test]
fn the_list_has_the_button_in_its_first_row_after_the_sessions_toggle_and_the_funnel_is_in_the_foot(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, 1000.0, TabsLayout::Vertical, 3);
    let all = boxes(cx, handle);
    let (sessions, layout, eye) = (all["sessions"], all["tabs-layout"], all["side-eye"]);
    let column = crate::sidebar::width(1000.0, true, None);
    // The first row: the Sessions button, then the layout button one gap after it, on one line.
    assert!(near(layout[1], sessions[1]), "one row: {sessions:?} {layout:?}");
    assert!(layout[1] + layout[3] <= BAR_HEIGHT, "the first row is the height of the bar: {layout:?}");
    assert!(near(layout[0], sessions[0] + sessions[2] + controls::SM), "one gap after the Sessions button: {layout:?} {sessions:?}");
    assert!(layout[0] + layout[2] <= column, "both are in the column ({column}): {layout:?}");
    // The funnel is not in that row: it is the foot's, under the rows of the tabs, inside the column.
    let last = all["side-tab-2"];
    assert!(eye[1] > BAR_HEIGHT && eye[1] >= last[1] + last[3] && eye[0] + eye[2] <= column, "the funnel is in the foot: {eye:?} under {last:?}, in {column}");
    // The strip is not drawn, and the first tab of the list is under the row.
    assert!(!all.contains_key("tab-strip") && !all.contains_key("tab-0"), "{:?}", all.keys().collect::<Vec<_>>());
    assert!(all["side-tab-0"][1] > layout[1] + layout[3], "{:?} {layout:?}", all["side-tab-0"]);
}

#[gpui_kit::test]
fn no_window_under_the_least_that_has_a_column_draws_the_button_and_one_that_is_wide_enough_does(cx: &mut TestAppContext) {
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        let (_guard, handle, _workspace) = open(cx, 479.0, layout, 3);
        // 479: no column whatever the setting says, so the strip is along the top, and the button would only do nothing.
        let all = boxes(cx, handle);
        assert!(all.contains_key("tab-strip") && all.contains_key("sessions"), "{layout:?} at 479: {:?}", all.keys().collect::<Vec<_>>());
        assert!(!all.contains_key("tabs-layout"), "{layout:?} at 479: the button is not drawn");
        resize_to(cx, handle, 480.0);
        let all = boxes(cx, handle);
        assert!(all.contains_key("tabs-layout"), "{layout:?} at 480: the least window of the column has the button: {:?}", all.keys().collect::<Vec<_>>());
        resize_to(cx, handle, 481.0);
        let all = boxes(cx, handle);
        assert!(all.contains_key("tabs-layout"), "{layout:?} at 481");
        // And it is where the tabs are: in the strip's bar, or in the column's first row.
        assert_eq!(all.contains_key("side-eye"), layout == TabsLayout::Vertical, "{layout:?} at 481");
        resize_to(cx, handle, 479.0);
        let all = boxes(cx, handle);
        assert!(!all.contains_key("tabs-layout"), "{layout:?} back at 479");
    }
}

#[gpui_kit::test]
fn a_window_that_is_made_too_narrow_does_not_leave_the_button_in_the_scripts_list_of_controls(cx: &mut TestAppContext) {
    // `boxes` clears the registry before it reads a frame, which a scripted run never does: a name stays where it was drawn until the code that
    // does not draw it says so. The window says so for every name that begins `tabs-` at each frame (`Workspace::render`), which is why the
    // button's probe name begins so; this reads what the window itself left after the resize, with nothing cleared, and fails for a name
    // that falls outside that rule.
    // One window for both layouts (the registry is the process's, and a window that stays open from an earlier loop would keep its names in it).
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, 3);
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        flip(cx, &workspace, layout);
        resize_to(cx, handle, 1000.0);
        let all = boxes(cx, handle);
        assert!(all.contains_key("tabs-layout"), "{layout:?}: drawn at 1000");
        assert_eq!(all.contains_key("side-eye"), layout == TabsLayout::Vertical, "{layout:?}: the list is drawn only when the setting says so");
        resize_to(cx, handle, 479.0);
        // The column that is let go eases out on the clock, which `resize_to` has just run on: one more frame is the one where it is gone.
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        let left = crate::probe::all();
        assert!(!left.lines().any(|line| line.starts_with("tabs-layout:")), "{layout:?}: it is not drawn at 479, so a script must not find it:\n{left}");
    }
}

#[gpui_kit::test]
fn the_bar_keeps_the_project_from_548_points_with_the_strip_and_not_under(cx: &mut TestAppContext) {
    // The strip has 36 points less for the button, so the right side keeps the project's chip from 548 (it kept it from 512 without the
    // button): `bar_narrow_tests` writes the arithmetic out and this is the bar that lays it. The two buttons to split that stood before the
    // search from `t1` (it was 578 then) are out of the bar (`fix99_bar_split_buttons_out`), and the 56 points are the strip's again.
    // Mended to the new fact by `build133` t3 (rule 8): the buttons of the bar are 28 points, so it was 522 (and 490) before.
    let (_guard, handle, workspace) = open(cx, 700.0, TabsLayout::Horizontal, 3);
    for (width, project) in [(700.0, true), (560.0, true), (549.0, true), (548.0, true), (547.0, false), (520.0, false), (490.0, false), (480.0, false), (479.0, false)] {
        resize_to(cx, handle, width);
        // The one list (build130_tab_list_one_list): the bar draws the chip only for a pane that is in a project (the room it keeps is this test's
        // subject). The window puts a stand-in pane back out of its project whenever the executor runs, so the project is given AFTER `settle`
        // and the frames are drawn with nothing run between.
        settle(cx);
        cx.update(|cx| {
            workspace.update(cx, |ws, cx| {
                let front = ws.tabs[ws.active].focused;
                ws.panes.get_mut(&front).expect("the pane in front").project = Some(projects::Found::new(PathBuf::from("/work/alpha"), Some("main".to_string())));
                cx.notify();
            })
        });
        let all = spots(cx, handle, "");
        assert_eq!(all.contains_key("projects-chip"), project, "{width}: {:?}", all.keys().collect::<Vec<_>>());
        // The rest of the right side is there at every one of these widths (a new task, the files' button).
        assert!(all.contains_key("bar-new-task") && all.contains_key("files"), "{width}");
        // The right side ends 12 points from the edge, and the strip's tabs do not run into it.
        let (more, strip) = (all["bar-more"], all["tab-strip"]);
        assert!(more[0] + more[2] <= width - 12.0 + 0.5, "{width}: {more:?}");
        assert!(strip[0] + strip[2] <= all.get("projects-chip").map_or(all["palette"][0], |chip| chip[0]) + 0.5, "{width}: the strip stops where the right side begins");
    }
}

#[gpui_kit::test]
fn a_press_asks_for_the_other_layout_by_the_way_of_the_menus_item_and_a_second_press_comes_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, 3);
    let picks = listen(cx, &workspace);
    let start = boxes(cx, handle)["tabs-layout"];
    // Along the top: the button asks for the list, and the window takes it up as it does when the shell has saved the pick.
    press(cx, handle);
    assert_eq!(*picks.borrow(), [Pick::Tabs(TabsLayout::Vertical)], "one press asks for one thing");
    flip(cx, &workspace, TabsLayout::Vertical);
    let list = boxes(cx, handle);
    assert!(list.contains_key("side-eye") && !list.contains_key("tab-strip"), "the list is drawn now: {:?}", list.keys().collect::<Vec<_>>());
    assert!(near(list["tabs-layout"][0], list["sessions"][0] + list["sessions"][2] + controls::SM), "and the button is in its first row");
    // In the list: the same button asks for the strip, and a window that takes it up is as it began.
    press(cx, handle);
    assert_eq!(*picks.borrow(), [Pick::Tabs(TabsLayout::Vertical), Pick::Tabs(TabsLayout::Horizontal)]);
    flip(cx, &workspace, TabsLayout::Horizontal);
    let strip = boxes(cx, handle);
    assert!(strip.contains_key("tab-strip") && !strip.contains_key("side-eye"), "the strip is back: {:?}", strip.keys().collect::<Vec<_>>());
    let end = strip["tabs-layout"];
    assert!((0..4).all(|ix| near(start[ix], end[ix])), "two presses are back where they began: {start:?} {end:?}");
}

#[gpui_kit::test]
fn the_button_and_the_menus_item_ask_for_the_same_thing_from_each_layout(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, 2);
    let picks = listen(cx, &workspace);
    for (layout, other) in [(TabsLayout::Horizontal, TabsLayout::Vertical), (TabsLayout::Vertical, TabsLayout::Horizontal)] {
        flip(cx, &workspace, layout);
        picks.borrow_mut().clear();
        // The button.
        boxes(cx, handle);
        press(cx, handle);
        let by_button = picks.borrow().clone();
        picks.borrow_mut().clear();
        // The item of the View menu: the action that it dispatches, in a window where the keyboard is in a pane, as it is in use.
        cx.update_window(handle, |_, window, cx| {
            let focus = workspace.read(cx).panes[&100].view.read(cx).focus.clone();
            window.focus(&focus, cx);
            window.dispatch_action(Box::new(ToggleTabLayout), cx);
        })
        .expect("the window is open");
        settle(cx);
        let by_item = picks.borrow().clone();
        assert_eq!(by_button, [Pick::Tabs(other)], "{layout:?}: the button asks for the other layout");
        assert_eq!(by_button, by_item, "{layout:?}: the item of the menu asks for what the button asks for");
    }
}

#[gpui_kit::test]
fn the_button_does_not_move_when_the_strip_is_crowded_and_says_vertical_tabs_when_it_is_rested_on_with_no_key(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 700.0, TabsLayout::Horizontal, 1);
    let alone = boxes(cx, handle)["tabs-layout"];
    // Twelve tabs in 700 points run the strip out of room; the button is before the strip and stays where it was.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            for n in 1..12 {
                tab_of(ws, &[100 + n], &format!("tab {n}"), window, cx);
            }
            cx.notify();
        });
    })
    .expect("the window is open");
    let crowded = boxes(cx, handle);
    assert!(crowded.contains_key("tab-1"), "the tabs are in the strip: {:?}", crowded.keys().collect::<Vec<_>>());
    assert!((0..4).all(|ix| near(alone[ix], crowded["tabs-layout"][ix])), "{alone:?} {:?}", crowded["tabs-layout"]);
    // Rested on, it has a card with words and no key cap (the menu's item has no key to show).
    let control = crowded["tabs-layout"];
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(control[0] + control[2] / 2.0), gpui_kit::px(control[1] + control[3] / 2.0));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
    let time = Duration::from_millis(1500);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    let card = spots(cx, handle, "tooltip");
    assert!(card.contains_key("tooltip"), "a tooltip comes up on the button: {card:?}");
    assert!(card.contains_key("tooltip-row-0"), "with one row of words: {card:?}");
    assert!(!card.contains_key("tooltip-keys-0"), "and no key cap, for the item of the menu has none: {card:?}");
}

/// The body of the first function in `source` that starts with `head`: up to the first line that is a lone closing brace at its indent.
fn body_of<'a>(source: &'a str, head: &str) -> &'a str {
    let start = source.find(head).unwrap_or_else(|| panic!("{head} is not in the file"));
    let rest = &source[start..];
    let end = rest.find("\n    }\n").expect("the function ends");
    &rest[..end]
}

#[test]
fn the_button_has_no_rule_of_its_own_and_is_no_tab_stop() {
    let body = body_of(include_str!("bar.rs"), "pub(super) fn layout_toggle");
    // One code path: the press is the handler that the action of the menu's item runs, and nothing here picks a layout.
    assert!(body.contains("on_toggle_tab_layout(&ToggleTabLayout"), "{body}");
    for own in ["RailPick", "Command::", "Pick::", "config", "TabsLayout"] {
        assert!(!body.contains(own), "the button has a rule of its own ({own}): {body}");
    }
    // Not a Tab stop (Tab belongs to the terminal): no focus is tracked for it and no place in the order of Tab is asked for.
    for stop in ["track_focus", "tab_stop", "tab_index", "tab_group", "focusable", "key_stop"] {
        assert!(!body.contains(stop), "the button is a Tab stop ({stop}): {body}");
    }
    // The colours are the theme's, as every control's: the button names none of its own.
    for colour in ["rgb", "hsla", "Hsla", "gpui_kit::red", ".bg(", "text_color"] {
        assert!(!body.contains(colour), "{colour}: {body}");
    }
    // It does not animate by itself.
    assert!(!body.contains("eased") && !body.contains("Animation"), "{body}");
}

/// The places the Tab key stops at in one round of the window: from where the keyboard is, until it comes to a place it has been at.
fn tab_round(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<gpui_kit::FocusHandle> {
    settle(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let mut seen: Vec<gpui_kit::FocusHandle> = Vec::new();
        for _ in 0..80 {
            window.focus_next(cx);
            match window.focused(cx) {
                Some(now) if !seen.contains(&now) => seen.push(now),
                _ => break,
            }
        }
        seen
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_window_has_as_many_stops_of_the_tab_key_with_the_button_as_without_it(cx: &mut TestAppContext) {
    // 479 points has no layout button and 481 has it; what else the bar has is the same (the tab in front is the strip's one stop).
    let (_guard, handle, _workspace) = open(cx, 479.0, TabsLayout::Horizontal, 3);
    assert!(!boxes(cx, handle).contains_key("tabs-layout"));
    let without = tab_round(cx, handle).len();
    resize_to(cx, handle, 481.0);
    assert!(boxes(cx, handle).contains_key("tabs-layout"));
    let with = tab_round(cx, handle).len();
    assert!(without >= 1, "the tab in front is a stop, so this counts something: {without}");
    assert_eq!(with, without, "the layout button is no stop of the Tab key");
}

#[gpui_kit::test]
fn a_plain_icon_button_is_not_a_stop_of_the_tab_key_and_a_control_that_asks_to_be_one_is(cx: &mut TestAppContext) {
    // The layout button is `controls::icon_button` and nothing that makes a stop (`the_button_has_no_rule_of_its_own_and_is_no_tab_stop`
    // reads that), so what is shown here is what the Tab key does round a button of that make: it goes by it.
    struct Stops {
        known: gpui_kit::FocusHandle,
    }
    impl Render for Stops {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let theme = super::popover_kit::theme();
            div()
                .flex()
                .child(controls::icon_button("a-plain-button", assets::LIST, theme))
                .child(div().id("a-known-stop").size(gpui_kit::px(20.0)).track_focus(&self.known).tab_stop(true))
                .child(controls::icon_button("another-plain-button", assets::PANEL_TOP, theme))
        }
    }
    let (_guard, handle, view) = window(cx, |_, cx| Stops { known: cx.focus_handle().tab_stop(true) });
    let known = view.read_with(cx, |stops, _| stops.known.clone());
    let walked = tab_round(cx, handle);
    assert_eq!(walked, vec![known], "Tab stops at the one place that asked, and goes by the buttons");
}
