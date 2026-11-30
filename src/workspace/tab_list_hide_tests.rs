//! The whole list of tabs goes away from a button and comes back from one (`build130_tab_list_one_list`, group 6, his A555 «формат скрытий и отображения
//! не как рекс»: Rex hides its list as one piece and says where it went). The first button of the list's head, the panel at the left edge (`side-hide`),
//! puts the list away; the bar then names the tab in front and has the same button in the same place (`side-show`) to bring it back, with Sessions after
//! it where Sessions was. The palette's two commands (`Hide the tab list`, `Show the tab list`) and the View menu's one line do what the buttons do.
//! What is put away is the window's own memory (`SidebarState::away`, the swipe's): the `tabs` key is not touched, the width that was dragged is kept, and
//! a restart has the list again. The windows are GPUI's test platform and nothing is saved anywhere.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::spots;
use super::sidebar_hide_tests as hiding;
use super::*;
use crate::config::{TabsHide, TabsLayout};
use crate::controls;
use crate::sidebar::hide::Cause;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use crate::testkit::steps::{settle_clock as settle};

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
    // The head: the hide button first. Mended to the new fact by design36 (his A762, rule 8): the eye stood at the far end of the head;
    // the funnel of the filter is in the foot of the list now (at the left of the plus). Mended again by fix417 (his A852, rule 8): the layout button is gone; and by
    // `build297_sessions_in_the_list` (his A857, rule 8): Sessions open inside the list, so the head has no Sessions button after the hide button.
    let (hide, eye) = (listed["side-hide"], listed["side-eye"]);
    assert!(!listed.contains_key("sessions"), "no Sessions button in the head: {:?}", names(&listed));
    assert!(!listed.contains_key("tabs-layout"), "and no layout button: {:?}", names(&listed));
    assert!(hide[0] + hide[2] <= wide, "the hide button is inside the column: {hide:?}");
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
    // first head of the panes, at the same distance from the window's left edge as the head's was and a row of the head's height down (the bar's was 44), the new tab's plus
    // is after it (mended again by `build311_horizontal_project_chip`, his A914c: the Sessions button that stood there left the capsule, the older sessions are ⇧⌘S, the
    // palette, a line of the `...` menu and the list's group `Earlier`), and the bar's
    // `side-front-name-0` (the tab in front named) and `tabs-all` (the door to the other tabs) are gone with the bar: the head names
    // the pane, and the other tabs are the list that this button brings back, the search and the overview.
    let (show, kept) = (gone["side-show"], gone["new-tab"]);
    assert!(near(show[0], hide[0]), "the way back is where the way away was, across: {show:?} {hide:?}");
    let head = gone["pane-head-100"];
    assert!(near(show[1] + show[3] / 2.0, head[1] + head[3] / 2.0), "and in the middle of the first head, which is the row now: {show:?} {head:?}");
    assert!(near(kept[0], show[0] + show[2] + controls::SM), "and the new tab's plus is one gap after it: {kept:?} {show:?}");
    assert!(!gone.contains_key("sessions"), "the clock is drawn nowhere: {:?}", names(&gone));
    assert!(!gone.contains_key("side-front-name-0") && !gone.contains_key("tabs-all"), "the bar is not drawn, so neither is what it had: {:?}", names(&gone));

    press(cx, handle, "side-show");
    let back = boxes(cx, handle);
    assert!(!away(cx, &workspace) && column(cx, &workspace, 1000.0) == wide, "the list is back as wide as it was");
    assert!(back.contains_key("side-list") && back.contains_key("side-hide") && !back.contains_key("side-show"), "{:?}", names(&back));
    assert!(near(back["side-hide"][0], hide[0]) && !back.contains_key("sessions"), "the hide button is where it was, and the list has no Sessions button to bring back");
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

// Mended to the new fact by design36 (his A762, rule 8): the head counted four buttons (the eye was the fourth, at the far end) and had three, the funnel of the filter being the
// foot's. Mended again by `build297_sessions_in_the_list` (his A857, rule 8): Sessions open inside the list, so the head has no Sessions button at any column, and the hide
// button and the funnel in the foot stay inside the least one.
#[gpui_kit::test]
fn the_head_has_no_sessions_button_at_any_width_of_the_column(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, |_| {});
    let rest = boxes(cx, handle);
    assert!(["side-hide", "side-eye"].iter().all(|name| rest.contains_key(*name)) && !rest.contains_key("sessions"), "{:?}", names(&rest));
    assert!(near(rest["side-eye"][0], 14.0) && rest["side-eye"][1] >= rest["side-hide"][1] + rest["side-hide"][3], "the funnel stands in the foot, 14 in from the column's edge at 240: {:?}", rest["side-eye"]);
    // The least column (200): the hide button and the funnel in the foot are inside it, and there is still no Sessions button.
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.sidebar.width = Some(crate::sidebar::LEAST);
        cx.notify();
    }));
    let narrow = boxes(cx, handle);
    assert!(!narrow.contains_key("sessions"), "no Sessions button at {}: {:?}", crate::sidebar::LEAST, names(&narrow));
    assert!(["side-hide", "side-eye"].iter().all(|name| narrow.contains_key(*name)), "the hide button stays, and the funnel in the foot: {:?}", names(&narrow));
    let (hide, eye) = (narrow["side-hide"], narrow["side-eye"]);
    assert!(hide[0] + hide[2] <= crate::sidebar::LEAST - 12.0 + 0.5, "the head's last button is inside the column: {hide:?}");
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
    // The Sessions button was gone from the bar, the corner and the drawer (`build311_horizontal_project_chip`, his A912a and A914c): the clock was the sign of a line of the menu only.
    // MENDED to the new fact (`build_horizontal_sessions_door`, his A983c, rule 8): the strip's bar has the button again, and it wears the clock; the corner and the drawer still have none.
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

// ---- his A1179a: the pin in the drawer of a list that hides itself -----------------------------------------------------------------------------
// A list that hides itself comes over the panes by its corner button and goes again, and the person had no way to make it stay. The head of that drawer, and of no list in the layout and of no drawer of a
// list that a hand put away, has a pin (`side-keep`) at the place of the list's own hide button; a press on it asks the shell for the one word that the row `Tab list` of Settings and the palette's
// `Always show the tab list` write. These are the facts of that logic: what the pin looks like and where exactly it stands are the window's look and are pinned by nothing here.

/// A window 860 points wide with the tabs in the list at the left and the hiding as `hide` says: `sidebar_hide_tests`' own (its lock and its pinned clock), with the helpers its drawer tests use.
fn hiding_window(cx: &mut TestAppContext, hide: TabsHide) -> hiding::Scene {
    hiding::open(cx, 860.0, TabsLayout::Vertical, hide)
}

/// Whether a box that a frame drew is inside the column's own width, which is the drawer's at rest: a press at its middle is a press in the drawer.
fn in_the_column(at: [f32; 4]) -> bool {
    at[0] >= 0.0 && at[1] >= 0.0 && at[0] + at[2] <= crate::sidebar::WIDTH
}

/// What the shell does with the pick that the window said: the file is edited and read back, and the window is handed the config that it makes, as `apply_config` is when the shell has saved the pick.
fn the_shell_writes(cx: &mut TestAppContext, workspace: &Entity<Workspace>, before: &str, pick: &Pick) -> Config {
    let written = crate::config_edit::apply(before, &pick.changes()).expect("the pick is written");
    let config = Config::parse(&written).expect("and the file reads");
    hiding::set_config(cx, workspace, config.tabs, config.tabs_hide);
    config
}

#[gpui_kit::test]
fn a_press_on_the_pin_of_the_drawer_asks_for_always_and_when_the_file_says_it_the_list_is_in_the_layout_and_the_drawer_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = hiding_window(cx, TabsHide::Auto);
    let picks = hiding::listen(cx, &workspace);
    assert!(!boxes(cx, handle).contains_key("side-keep"), "a list that is away has no drawer and no pin");
    hiding::press_named(cx, handle, "tabs-list");
    assert!(hiding::up(cx, &workspace), "the corner button brings the drawer");
    let seen = boxes(cx, handle);
    let pin = *seen.get("side-keep").unwrap_or_else(|| panic!("the drawer of a list that hides has the pin: {:?}", names(&seen)));
    assert!(in_the_column(pin), "a press at the pin's middle is a press in the drawer: {pin:?}");
    for gone in ["side-hide", "side-show", "tabs-layout"] {
        assert!(!seen.contains_key(gone), "the pin is not the list's hide button and brings no layout back: {gone} in {:?}", names(&seen));
    }

    picks.borrow_mut().clear();
    hiding::press_named(cx, handle, "side-keep");
    assert_eq!(*picks.borrow(), [Pick::TabsHide(TabsHide::Never)], "one word, the one that the row and the palette's command write, and no key of its own");
    assert_eq!(hiding::read(cx, &workspace, |ws| ws.config.tabs_hide), TabsHide::Auto, "the window asks and does not decide: the file is the shell's to write");

    let config = the_shell_writes(cx, &workspace, "tabs = \"vertical\"\ntabs_hide = \"auto\"\n", &picks.borrow()[0]);
    assert_eq!(config.tabs_hide, TabsHide::Never, "the file says it");
    hiding::draw(cx, handle);
    let after = boxes(cx, handle);
    assert_eq!(hiding::read(cx, &workspace, |ws| ws.config.tabs_hide), TabsHide::Never, "the window has what the file says");
    assert!(!hiding::up(cx, &workspace), "the drawer is let go");
    assert!(after.contains_key("side-list") && after.contains_key("side-hide"), "the list is in the layout, with its own hide button: {:?}", names(&after));
    for gone in ["side-keep", "tabs-drawer", "tabs-list"] {
        assert!(!after.contains_key(gone), "{gone} is not drawn once the list stays: {:?}", names(&after));
    }
    assert!(column(cx, &workspace, 860.0) > 0.0, "and the panes make room for the list");
}

#[gpui_kit::test]
fn the_pin_is_in_a_drawer_that_the_pointer_brought_and_in_one_of_a_list_that_is_hidden_for_good_and_asks_the_same_word(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = hiding_window(cx, TabsHide::Auto);
    let picks = hiding::listen(cx, &workspace);
    hiding::point_at(cx, handle, hiding::AT_THE_EDGE, hiding::MIDDLE);
    assert_eq!(hiding::cause(cx, &workspace), Some(Cause::Pointer), "the edge brought the drawer");
    assert!(boxes(cx, handle).contains_key("side-keep"), "a drawer that the pointer brought has the pin as one that a hand brought has");
    picks.borrow_mut().clear();
    hiding::press_named(cx, handle, "side-keep");
    assert_eq!(*picks.borrow(), [Pick::TabsHide(TabsHide::Never)], "the same word from a drawer that the pointer brought");

    // `Hidden`: the pointer brings nothing, so the drawer comes by hand, and it is a list that hides too: `never` is the way out of that as well.
    hiding::set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Hidden);
    hiding::edit(cx, &workspace, |ws, cx| ws.bring_the_drawer(cx));
    hiding::draw(cx, handle);
    assert!(hiding::up(cx, &workspace), "a hand brought the drawer of a list that is hidden for good");
    assert!(boxes(cx, handle).contains_key("side-keep"), "and it has the pin");
    picks.borrow_mut().clear();
    hiding::press_named(cx, handle, "side-keep");
    assert_eq!(*picks.borrow(), [Pick::TabsHide(TabsHide::Never)], "the same word from there too");
}

#[gpui_kit::test]
fn a_list_in_the_layout_has_no_pin_and_neither_has_the_drawer_of_a_list_that_a_hand_put_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = hiding_window(cx, TabsHide::Never);
    let seen = boxes(cx, handle);
    assert!(seen.contains_key("side-hide") && !seen.contains_key("side-keep"), "a list that stays has nothing to keep: {:?}", names(&seen));
    // Put away by its own button, the list has its drawer at the left edge, and its setting is `never` already: there is nothing for a pin to ask there.
    hiding::press_named(cx, handle, "side-hide");
    assert!(away(cx, &workspace), "the button put the list away");
    hiding::point_at(cx, handle, hiding::OVER_THE_PANES, hiding::MIDDLE);
    hiding::pass(cx, handle, 1500);
    hiding::point_at(cx, handle, hiding::AT_THE_EDGE, hiding::MIDDLE);
    assert!(hiding::up(cx, &workspace), "the edge brought the drawer of the list that a hand put away");
    let seen = boxes(cx, handle);
    assert!(seen.contains_key("tabs-drawer") && seen.contains_key("side-search"), "it is the drawer, the list's own column: {:?}", names(&seen));
    assert!(!seen.contains_key("side-keep"), "but its head has no pin: {:?}", names(&seen));
}

#[gpui_kit::test]
fn the_drawer_has_its_other_buttons_and_its_sessions_as_it_had_and_the_pin_is_one_more(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = hiding_window(cx, TabsHide::Auto);
    assert!(hiding::read(cx, &workspace, |ws| ws.sessions_door(860.0) == super::sessions_door::Door::Drawer), "the Sessions are the last group of the drawer while the list hides");
    hiding::point_at(cx, handle, hiding::AT_THE_EDGE, hiding::MIDDLE);
    let seen = boxes(cx, handle);
    // The search in the head, the chip of the projects under it, the funnel, the one menu and the plus in the foot (`sidebar_hide_tests` reads where they stand), and the pin.
    for door in ["side-search", "strip-scope-chip", "side-eye", "side-more", "new-tab", "side-keep"] {
        let at = *seen.get(door).unwrap_or_else(|| panic!("{door} is not in the drawer: {:?}", names(&seen)));
        assert!(in_the_column(at), "{door} is in the drawer's own column: {at:?}");
    }
    for gone in ["tabs-layout", "side-show", "side-hide"] {
        assert!(!seen.contains_key(gone), "{gone}: the drawer has no layout button and no hide button of the list's: {:?}", names(&seen));
    }
    assert!(hiding::read(cx, &workspace, |ws| ws.sessions_door(860.0) == super::sessions_door::Door::Drawer), "and the pin changes nothing of where the Sessions are");
}
