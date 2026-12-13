//! The list of the vertical tabs that hides until it is needed (`tabs_hide`, build124), in a window of GPUI's test platform. This file starts with what
//! the setting is to the window and the palette (t2): the two commands that say it, when each is offered, and that each writes the one key and nothing
//! else. What the window does with the list while it is hidden (t3, t4) follows.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::spots;
use super::*;
use crate::config::{SidebarSwipe, TabsHide, TabsLayout};
use crate::palette::Choice;
use crate::sidebar as model;
use crate::sidebar::hide::{Cause, EDGE, LEAVE};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, Modifiers, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, ScrollDelta, ScrollEvent, ScrollSource, TestAppContext,
    TouchPhase,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;
pub(super) use crate::testkit::steps::{motion, send, settle_clock as settle};

/// The one gutter of a Mac's window (`design::GLASS_GUTTER`): since design34 the window's margins are the window's own and not the style's, so the panes of these windows (every
/// window of a test is a Mac's) begin the gutter of 8 from the window's edge in the Classic as they did in the Glass, where they used to begin the rim of 12.
pub(super) const GUTTER: f32 = crate::design::GLASS_GUTTER;

/// The window lock of a test of this file. `open` turns the process's flag for motion to "asked for less" (nothing glides unless a test asks for it),
/// and the flag outlives the test's app: the next window test in the same process that does not ask, the hop of a tab or the glide of a split,
/// would find motion gone. So the lock puts the flag back when the test ends, well or not, before it lets the window go.
///
/// It also pins the motion clock (b943): the drawer's glide and its 400 ms are counted on `widgets::now()`, which without the pin is the wall clock plus
/// what the test moves, so a first frame that took seconds at the gate's load finished a glide that the test meant to look at half way. With the pin the
/// clock moves only by `pass` and `settle`, and how fast the machine is changes nothing. The window lock goes before the pin does, as in the tests of
/// `split_motion_window_tests`: the fields drop in the order they are written, and both are only held for their `Drop`, so their names start with `_`.
pub(super) struct Held {
    _lock: crate::probe::WindowGuard,
    _clock: crate::widgets::TestStepClockGuard,
}

impl Held {
    fn put_motion_back(&self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.put_motion_back();
    }
}

pub(super) type Scene = (Held, AnyWindowHandle, Entity<Workspace>);

/// A window `width` points wide with two tabs, the tabs in the strip or in the list as `layout` says and the hiding as `hide` says.
pub(super) fn open(cx: &mut TestAppContext, width: f32, layout: TabsLayout, hide: TabsHide) -> Scene {
    open_with(cx, width, 2, |config| {
        config.tabs = layout;
        config.tabs_hide = hide;
    })
}

/// `open` with `count` tabs and the config as `set` leaves it (the tests of the strip say `strip_at` here, with the same lock, the same pinned clock and no motion).
pub(super) fn open_with(cx: &mut TestAppContext, width: f32, count: u32, set: impl FnOnce(&mut crate::config::Config)) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let guard = Held { _lock: crate::probe::lock_window(), _clock: clock };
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
                set(&mut ws.config);
                for n in 0..count {
                    tab_of(&mut ws, &[100 + n], &format!("tab {n}"), window, cx);
                }
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    // The window is in front, as the edge wants it, and the front pane has the keyboard, as it has in a real window (the keys that the root hears
    // in the capture phase are on the path of a focused pane only). Nothing glides unless a test asks for it (the flag is the process's: this
    // test holds the window lock).
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
    })
    .expect("the window is open");
    let scene = (guard, handle, view);
    motion(cx, false);
    settle(cx);
    scene
}

/// A window the way the app opens it, in the Glass (`theme::open_window`: the library's root over it is clear, so a place that nothing was painted on is where the system's glass shows through), 860 points wide with two
/// tabs, the list at `side` and the hiding as `hide` says. The window is in front and its front pane has the keyboard, as in `open`, and nothing glides unless a test asks for it. Where a build cannot wear the Glass
/// (`theme::glass_supported`) the window keeps the look it has, and a test that reads the Glass goes back before it reads.
pub(super) fn open_glass(cx: &mut TestAppContext, side: crate::config::TabsSide, hide: TabsHide) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let guard = Held { _lock: crate::probe::lock_window(), _clock: clock };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = TabsLayout::Vertical;
                ws.config.tabs_side = side;
                ws.config.tabs_hide = hide;
                for n in 0..2u32 {
                    tab_of(&mut ws, &[100 + n], &format!("tab {n}"), window, cx);
                }
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        view.update(cx, |ws, cx| {
            ws.focus_current(window, cx);
            ws.set_interface_style(crate::config::InterfaceStyle::Glass, window, cx);
        });
    })
    .expect("the window is open");
    motion(cx, false);
    resize_to(cx, handle, 860.0);
    (guard, handle, view)
}

/// What the window asks of its shell from now on: the settings that came out of it.
pub(super) fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Rc<RefCell<Vec<Pick>>> {
    let picks: Rc<RefCell<Vec<Pick>>> = Rc::default();
    let log = picks.clone();
    cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) | WorkspaceEvent::RailPick(pick) = event {
                log.borrow_mut().push(pick.clone());
            }
        })
        .detach();
    });
    picks
}

/// Whether the palette of the window lists the command now.
pub(super) fn offered(cx: &mut TestAppContext, workspace: &Entity<Workspace>, command: Command) -> bool {
    cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(command)))
}

/// The config is told a layout, or a hiding, as `apply_config` is when the shell has saved the pick.
pub(super) fn set_config(cx: &mut TestAppContext, workspace: &Entity<Workspace>, layout: TabsLayout, hide: TabsHide) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let config = Config { tabs: layout, tabs_hide: hide, ..ws.config.clone() };
            ws.apply_config(&config, cx);
        });
    });
    settle(cx);
}

pub(super) fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.run_command(command, window, cx));
    })
    .expect("the window is open");
    settle(cx);
}

#[gpui_kit::test]
fn each_command_is_offered_where_it_has_something_to_do(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never);
    let (hide, always) = (Command::HideTabListUntilNeeded, Command::AlwaysShowTabList);
    assert!(offered(cx, &workspace, hide) && !offered(cx, &workspace, always), "the list is always shown: the one thing to say is that it hides");
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Auto);
    assert!(!offered(cx, &workspace, hide) && offered(cx, &workspace, always), "the list hides: the one thing to say is that it stays");
    // MENDED to the new fact (his A1039f, rule 8): the tabs along the top are a strip, and the strip hides by the same key as the list does, so hiding is offered there too, and letting it stay once
    // the file says it hides. (It said: with the tabs along the top there is no list, so hiding it is not offered.)
    set_config(cx, &workspace, TabsLayout::Horizontal, TabsHide::Never);
    assert!(offered(cx, &workspace, hide), "the strip along the top can hide until the pointer is at its edge");
    assert!(!offered(cx, &workspace, always), "and nothing that is hidden to show");
    set_config(cx, &workspace, TabsLayout::Horizontal, TabsHide::Auto);
    assert!(offered(cx, &workspace, always) && !offered(cx, &workspace, hide), "a strip that hides is let to stay from the palette, as a list is");
}

#[gpui_kit::test]
fn each_command_writes_the_one_key_and_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never);
    let picks = listen(cx, &workspace);
    run(cx, handle, &workspace, Command::HideTabListUntilNeeded);
    assert_eq!(*picks.borrow(), [Pick::TabsHide(TabsHide::Auto)], "one word for the file, and the layout of the tabs is not touched");
    picks.borrow_mut().clear();
    run(cx, handle, &workspace, Command::AlwaysShowTabList);
    assert_eq!(*picks.borrow(), [Pick::TabsHide(TabsHide::Never)]);
}

#[gpui_kit::test]
fn the_setting_does_nothing_to_a_window_that_has_its_tabs_along_the_top(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open(cx, 860.0, TabsLayout::Horizontal, TabsHide::Auto);
    assert_eq!(cx.update(|cx| workspace.read(cx).side_width(860.0)), 0.0, "there was no column");
}

// ---- t3: the edge, the drawer and what holds it ----------------------------------------------------------------------------------------------

/// Where the pointer rests to bring the drawer (inside the edge of six points), and the places that the tests move it to: a place in the drawer
/// (it is `model::WIDTH` wide at rest), a place over the panes, and the middle of the window's height.
pub(super) const AT_THE_EDGE: f32 = 2.0;
pub(super) const IN_THE_DRAWER: f32 = 100.0;
pub(super) const OVER_THE_PANES: f32 = 600.0;
pub(super) const MIDDLE: f32 = 300.0;
/// Where a hand of the swipe begins to bring the list from the left edge (the band of `sidebar::swipe`).
const SWIPE_FROM_THE_EDGE: f32 = 6.0;

/// The window drawn once.
pub(super) fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Time passes (`ms` of the executor's clock and of the widgets', so that what was set to wake up wakes) and the window is drawn once, as a
/// person's screen is while they wait.
pub(super) fn pass(cx: &mut TestAppContext, handle: AnyWindowHandle, ms: u64) {
    let time = Duration::from_millis(ms);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    draw(cx, handle);
}

pub(super) fn here(x: f32, y: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y))
}

/// The pointer is at (`x`, `y`) of the window with no button down.
pub(super) fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    send(cx, handle, vec![PlatformInput::MouseMove(MouseMoveEvent { position: here(x, y), pressed_button: None, modifiers: Modifiers::none() })]);
}

/// The pointer left the window through (`x`, `y`).
pub(super) fn leave(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    send(cx, handle, vec![PlatformInput::MouseExited(MouseExitEvent { position: here(x, y), pressed_button: None, modifiers: Modifiers::none() })]);
}

/// A press and a lift of the left button at (`x`, `y`), `clicks` of them in a row (a press on a button of the bar is a double one, as the
/// swipe's tests make it: the test window takes a single one for a place that drags the window).
pub(super) fn press_at(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32, clicks: usize) {
    let position = here(x, y);
    send(
        cx,
        handle,
        vec![
            PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position, modifiers: Modifiers::none(), click_count: clicks, first_mouse: false }),
            PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers: Modifiers::none(), click_count: clicks }),
        ],
    );
}

/// A press on the control that a frame drew under this name.
pub(super) fn press_named(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    spots(cx, handle, "");
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn; seen:\n{}", crate::probe::all()));
    press_at(cx, handle, x, y, 2);
    settle(cx);
    draw(cx, handle);
}

/// A swipe of two fingers across the trackpad, `total` points in six steps from `at`, and time for the window to be drawn again.
fn swipe(cx: &mut TestAppContext, handle: AnyWindowHandle, at: f32, total: f32) {
    let event = |phase: TouchPhase, across: f32| {
        PlatformInput::Scroll(ScrollEvent {
            position: here(at, MIDDLE),
            delta: ScrollDelta::Pixels(here(across, 0.0)),
            modifiers: Modifiers::none(),
            touch_phase: phase,
            source: ScrollSource::Pointer,
        })
    };
    draw(cx, handle);
    send(cx, handle, vec![event(TouchPhase::Started, 0.0)]);
    for _ in 0..6 {
        send(cx, handle, vec![event(TouchPhase::Moved, total / 6.0)]);
    }
    send(cx, handle, vec![event(TouchPhase::Ended, 0.0)]);
    settle(cx);
    draw(cx, handle);
}

/// The key, as a person types it, through the window's real input path.
pub(super) fn type_key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    cx.run_until_parked();
    draw(cx, handle);
}

/// The window's own reading of itself, for a test: a closure over the workspace, and one that may change it.
pub(super) fn read<R>(cx: &mut TestAppContext, workspace: &Entity<Workspace>, f: impl FnOnce(&Workspace) -> R) -> R {
    cx.update(|cx| f(workspace.read(cx)))
}

pub(super) fn edit<R>(cx: &mut TestAppContext, workspace: &Entity<Workspace>, f: impl FnOnce(&mut Workspace, &mut Context<Workspace>) -> R) -> R {
    cx.update(|cx| workspace.update(cx, f))
}

/// Whether the drawer is up, as the window's one rule says.
pub(super) fn up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.sidebar.hiding.drawer.is_up())
}

/// What brought the drawer, while it is up.
pub(super) fn cause(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<Cause> {
    read(cx, workspace, |ws| ws.sidebar.hiding.drawer.cause())
}

/// Where the first pane begins across the window, as the last frame laid it out.
fn panes_begin(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    read(cx, workspace, |ws| ws.layout.panes.first().map(|(_, rect)| rect.x)).expect("a pane is laid out")
}

/// The window is made `width` points wide, and drawn again.
pub(super) fn resize_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
    draw(cx, handle);
}

/// A pane's agent asks for the person, or does not, as the queue of asks tells the window (`queue_view`: what a tab's dot and the Dock icon's
/// number follow).
fn asks(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, asking: bool) {
    edit(cx, workspace, |ws, cx| {
        if asking {
            ws.queue_view.insert(pane, crate::waiting::Standing::Asks("May I run the tests?".to_string()));
        } else {
            ws.queue_view.remove(&pane);
        }
        cx.notify();
    });
}

/// The names that a frame drew, for a message that says what was there.
pub(super) fn names(seen: &std::collections::BTreeMap<String, [f32; 4]>) -> Vec<&str> {
    seen.keys().map(String::as_str).collect()
}

/// What the programs in the panes are told, as the screen takes it (`\x1b[?1000h` is a program asking for the mouse).
fn feed(cx: &mut TestAppContext, workspace: &Entity<Workspace>, text: &str) {
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
    cx.update(|cx| {
        let terminals: Vec<_> = workspace.read(cx).panes.values().map(|pane| pane.terminal.clone()).collect();
        for terminal in terminals {
            terminal.update(cx, |terminal, _| {
                let mut parser = Processor::<StdSyncHandler>::new();
                parser.advance(&mut *terminal.term.lock(), text.as_bytes());
            });
        }
    });
}

#[gpui_kit::test]
fn the_setting_takes_the_list_out_of_the_layout_and_the_bar_gives_a_button_for_the_drawer(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(860.0)), 0.0, "the layout has no column");
    draw(cx, handle);
    // Mended to the new fact by design34 (rule 8): the panes begin the gutter of 8 from the window's edge, where they began the rim of 12 (and the card touches the list below).
    assert_eq!(panes_begin(cx, &workspace), GUTTER, "the panes have the room that the list had");
    let seen = spots(cx, handle, "");
    for gone in ["sidebar", "side-list", "tab-strip", "tabs-layout", "tabs-drawer", "tabs-hide-mark"] {
        assert!(!seen.contains_key(gone), "{gone} is not drawn while the list is hidden and nothing waits: {:?}", names(&seen));
    }
    assert!(seen.contains_key("tabs-list"), "the button for the drawer is in the bar: {:?}", names(&seen));
    let order = cx.update_window(handle, |_, window, cx| workspace.read(cx).listed_tabs(window, cx)).expect("the window is open");
    assert_eq!(order, Some(vec![0, 1]), "the list that is not drawn still orders the tabs for the keys");
    // With the setting off the layout is what it was: the list is in it, and the panes are pushed over by its width.
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Never);
    let seen = spots(cx, handle, "");
    assert!(seen.contains_key("side-list") && !seen.contains_key("tabs-layout") && !seen.contains_key("tabs-list"), "{:?}", names(&seen));
    assert_eq!(panes_begin(cx, &workspace), model::WIDTH, "the card touches the list's edge: the column is the ground");
}

#[gpui_kit::test]
fn the_pointer_at_the_left_edge_brings_the_drawer_over_panes_that_do_not_move(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    draw(cx, handle);
    let begin = panes_begin(cx, &workspace);
    assert!(!up(cx, &workspace), "the list is not on show until it is needed");
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace));
    assert_eq!(cause(cx, &workspace), Some(Cause::Pointer), "the pointer brought it, so the pointer going away takes it");
    let seen = spots(cx, handle, "");
    assert_eq!(seen["tabs-drawer"], [0.0, 0.0, model::WIDTH, 700.0], "the drawer is as high as the window and as wide as the list is");
    for here in ["sidebar", "side-list", "new-tab", "side-tab-0", "side-tab-1"] {
        assert!(seen.contains_key(here), "the column of the list is in it: {here} in {:?}", names(&seen));
    }
    // Mended to the new fact by his A1018 (rule 8): the drawer is the list's own column, so its first row has the list's doors (the search, and below it the chip of the projects) and no
    // button of the bar's list (`tabs-list` is the bar's, for a drawer that is down, and the bar keeps it under the drawer); a list that hides itself has no layout to come back to, so
    // there is no panel sign either. The layout button is still gone (fix417).
    assert!(!seen.contains_key("tabs-layout") && !seen.contains_key("side-show") && !seen.contains_key("side-hide"), "no layout button (fix417) and no panel sign: {:?}", names(&seen));
    assert!(seen.contains_key("side-search") && seen.contains_key("strip-scope-chip"), "its head has the search and the chip of the projects, as the list's does: {:?}", names(&seen));
    assert_eq!(panes_begin(cx, &workspace), begin, "the panes did not move for it");
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(860.0)), 0.0, "and the layout still has no column");
}

#[gpui_kit::test]
fn the_edge_is_six_points_wide_and_begins_under_the_top_row(cx: &mut TestAppContext) {
    assert_eq!(EDGE, 6.0);
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    for (x, y, comes) in [
        (5.9, MIDDLE, true),
        (EDGE, MIDDLE, false),
        (0.0, MIDDLE, true),
        (3.0, BAR_HEIGHT - 1.0, false),
        (3.0, BAR_HEIGHT, true),
        (3.0, 690.0, true),
        (30.0, MIDDLE, false),
    ] {
        point_at(cx, handle, OVER_THE_PANES, MIDDLE);
        pass(cx, handle, 500);
        assert!(!up(cx, &workspace), "the drawer is down before ({x}, {y})");
        point_at(cx, handle, x, y);
        assert_eq!(up(cx, &workspace), comes, "the pointer at ({x}, {y})");
    }
}

#[gpui_kit::test]
fn the_drawer_goes_400_ms_after_the_pointer_has_left_it_and_a_pointer_that_comes_back_keeps_it(cx: &mut TestAppContext) {
    assert_eq!(LEAVE, Duration::from_millis(400));
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace));
    point_at(cx, handle, IN_THE_DRAWER, MIDDLE);
    pass(cx, handle, 1000);
    assert!(up(cx, &workspace), "the pointer is in it: it stays for as long as that is");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 300);
    assert!(up(cx, &workspace), "300 ms after the pointer left: not yet");
    pass(cx, handle, 150);
    assert!(!up(cx, &workspace), "450 ms after: gone");
    // A pointer that grazes the drawer on its way to a pane and comes back in time keeps it.
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace));
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 300);
    assert!(up(cx, &workspace));
    point_at(cx, handle, IN_THE_DRAWER, MIDDLE);
    pass(cx, handle, 1000);
    assert!(up(cx, &workspace), "the count began again when it left again");
    // The pointer going out of the window is leaving as well.
    leave(cx, handle, 0.0, MIDDLE + 40.0);
    pass(cx, handle, 450);
    assert!(!up(cx, &workspace), "out of the window for 400 ms");
}

#[gpui_kit::test]
fn escape_and_a_press_in_a_pane_put_the_drawer_away_at_once_and_a_press_in_the_drawer_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    point_at(cx, handle, IN_THE_DRAWER, MIDDLE);
    assert!(up(cx, &workspace));
    press_at(cx, handle, IN_THE_DRAWER, MIDDLE + 200.0, 1);
    assert!(up(cx, &workspace), "a press in the drawer is the drawer's own");
    type_key(cx, handle, "escape");
    assert!(!up(cx, &workspace), "Escape puts it away at once, with no time passed");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace));
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    assert!(up(cx, &workspace), "400 ms have not passed");
    press_at(cx, handle, OVER_THE_PANES, MIDDLE, 1);
    assert!(!up(cx, &workspace), "a press in a pane puts it away at once");
}

#[gpui_kit::test]
fn a_drawer_put_away_under_the_pointer_does_not_spring_back_until_the_pointer_has_left_the_edge(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace));
    type_key(cx, handle, "escape");
    assert!(!up(cx, &workspace));
    point_at(cx, handle, 3.0, MIDDLE + 40.0);
    pass(cx, handle, 500);
    assert!(!up(cx, &workspace), "the pointer is still at the edge it was sent away from");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace), "it has left the edge once: the drawer comes again");
}

#[gpui_kit::test]
fn a_menu_of_a_tab_holds_the_drawer_and_escape_closes_the_menu_before_the_drawer(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    let tab = read(cx, &workspace, |ws| ws.tabs[1].id);
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.open_tab_menu(tab, here(120.0, 150.0), window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert!(read(cx, &workspace, |ws| ws.sidebar.menu.is_some()), "the menu of the tab is open");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 1500);
    assert!(up(cx, &workspace), "the menu belongs to the drawer: it holds it, the pointer being away");
    type_key(cx, handle, "escape");
    assert!(read(cx, &workspace, |ws| ws.sidebar.menu.is_none()), "Escape closed the menu");
    assert!(up(cx, &workspace), "and it was the menu's: the drawer is still up");
    pass(cx, handle, 100);
    assert!(up(cx, &workspace), "the 400 ms begin when the menu is gone");
    pass(cx, handle, 450);
    assert!(!up(cx, &workspace));
}

#[gpui_kit::test]
fn the_card_of_a_tab_holds_the_drawer_for_as_long_as_it_is_open(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    // A tab that knows something of itself has a card for it when it is rested on (`facts_card`).
    for id in [100, 101] {
        edit(cx, &workspace, |ws, cx| {
            ws.panes[&id].terminal.update(cx, |terminal, _| {
                terminal.process = Some("claude".to_string());
                terminal.ports = vec![3000];
            });
        });
    }
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    spots(cx, handle, "");
    let (x, y) = crate::probe::centre("side-tab-0").expect("the row of the tab is in the drawer");
    point_at(cx, handle, x, y);
    pass(cx, handle, 600);
    assert!(crate::probe::drawn_of("tab-card-0").is_some(), "resting on the row shows its card");
    assert!(read(cx, &workspace, |ws| ws.sidebar.hiding.cards.get()) >= 1, "an open card is counted");
    // The pointer goes onto the card, over the panes: it is the drawer's still.
    let (card_x, card_y) = crate::probe::centre("tab-card-0").expect("the card is drawn");
    assert!(card_x > model::WIDTH, "the card is beside the drawer, over the panes: {card_x}");
    point_at(cx, handle, card_x, card_y);
    pass(cx, handle, 1500);
    assert!(up(cx, &workspace), "the card holds the drawer while the pointer is on it");
    // And it goes when the card has gone and the pointer is away.
    point_at(cx, handle, OVER_THE_PANES + 200.0, MIDDLE + 200.0);
    pass(cx, handle, 800);
    pass(cx, handle, 800);
    assert!(!up(cx, &workspace), "no card, no pointer: 400 ms later it is down");
    assert_eq!(read(cx, &workspace, |ws| ws.sidebar.hiding.cards.get()), 0, "the count of open cards is back to none");
}

#[gpui_kit::test]
fn a_tab_that_needs_the_person_puts_a_mark_at_the_left_edge_until_the_drawer_shows_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    assert!(!spots(cx, handle, "").contains_key("tabs-hide-mark"), "nothing waits: no mark");
    asks(cx, &workspace, 101, true);
    let seen = spots(cx, handle, "");
    assert_eq!(seen["tabs-hide-mark"], [2.0, BAR_HEIGHT + 12.0, 4.0, 28.0], "a thin mark in the window's margin, under the top row");
    // The tab in front that asks is no news to the person who looks at it.
    asks(cx, &workspace, 101, false);
    asks(cx, &workspace, 100, true);
    assert!(!spots(cx, handle, "").contains_key("tabs-hide-mark"));
    // The drawer is up: the list says it with the dots of its own rows, and the mark is not drawn over it.
    asks(cx, &workspace, 100, false);
    asks(cx, &workspace, 101, true);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(!spots(cx, handle, "").contains_key("tabs-hide-mark"), "the drawer is up");
    type_key(cx, handle, "escape");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    assert!(spots(cx, handle, "").contains_key("tabs-hide-mark"), "down again, and the tab still asks");
    // The mark is for a list that is hidden: with the list in the layout the rows say it.
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Never);
    assert!(!spots(cx, handle, "").contains_key("tabs-hide-mark"));
}

#[gpui_kit::test]
fn the_dock_badge_setting_decides_whether_a_finished_agent_makes_the_mark(cx: &mut TestAppContext) {
    use crate::config::DockCounts;
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    // A tab in the background whose agent finished while nobody looked: what the Dock's number counts when the person chose `waiting_and_done`.
    edit(cx, &workspace, |ws, cx| {
        ws.in_front = true;
        let finished = ws.panes[&101].terminal.clone();
        finished.update(cx, |terminal, _| {
            terminal.status = Some(crate::wire::PaneStatus {
                state: crate::wire::AgentState::Done,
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
        ws.panes.get_mut(&101).expect("the pane is there").attention = true;
        cx.notify();
    });
    assert!(!spots(cx, handle, "").contains_key("tabs-hide-mark"), "the Dock's number counts the asks only unless the person chose more; so does the mark");
    let counting = Config { dock_badge_counts: Some(DockCounts::WaitingAndDone), ..read(cx, &workspace, |ws| ws.config.clone()) };
    edit(cx, &workspace, |ws, cx| ws.apply_config(&counting, cx));
    assert!(spots(cx, handle, "").contains_key("tabs-hide-mark"), "with waiting_and_done a tab whose agent finished unseen counts, and so it does for the mark");
}

#[gpui_kit::test]
fn the_list_button_of_the_bar_brings_the_drawer_and_a_hand_drawer_stays_until_escape_puts_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    let first = spots(cx, handle, "")["tabs-list"];
    press_named(cx, handle, "tabs-list");
    assert!(up(cx, &workspace), "the button brings the drawer");
    assert_eq!(cause(cx, &workspace), Some(Cause::Hand));
    let seen = spots(cx, handle, "");
    // Mended to the new fact by his A1018 (rule 8): the drawer used to have the same button in the same place, and a second press there put it away. Now the drawer is the list's own
    // column and has no such button, so the bar's lies under it, where it was, and what puts away a drawer that a hand asked for is Escape. What the head of that column has in its first
    // place is the pin (`side-keep`, his A1179a): it is no second press of the bar's button. MENDED to the new fact (his A1212c, rule 8): a press on it asked the shell for `tabs_hide = never`;
    // it HOLDS the drawer now and Escape is not its to put away, so the test lets go of the pin before it sends Escape.
    assert!(!seen.contains_key("tabs-layout"), "no layout button (fix417): {:?}", names(&seen));
    assert_eq!(seen["tabs-list"], first, "the bar's button did not move, and the drawer has no button of its own there");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 2000);
    assert!(up(cx, &workspace), "a drawer that a hand asked for does not go with the pointer");
    press_at(cx, handle, first[0] + first[2] / 2.0, first[1] + first[3] / 2.0, 2);
    settle(cx);
    draw(cx, handle);
    assert!(up(cx, &workspace), "the press fell on the first row of the drawer, whose first place is the pin and no second press of the bar's button: {:?}", cause(cx, &workspace));
    assert_eq!(cause(cx, &workspace), Some(Cause::Pin), "and the pin holds the drawer");
    type_key(cx, handle, "escape");
    assert!(up(cx, &workspace), "Escape does not put away a drawer that the pin holds");
    press_at(cx, handle, first[0] + first[2] / 2.0, first[1] + first[3] / 2.0, 2);
    settle(cx);
    draw(cx, handle);
    assert_ne!(cause(cx, &workspace), Some(Cause::Pin), "a second press on the pin lets go");
    type_key(cx, handle, "escape");
    assert!(!up(cx, &workspace), "Escape puts away a drawer that a hand asked for");
}

// ---- his A1018: the drawer is the same column as the list ------------------------------------------------------------------------------------

/// What the column of the list holds in its head and its foot (`side_column`), and so what its drawer holds in the same places: the search, the chip of the projects, the funnel, the one
/// menu and the plus.
const OF_THE_COLUMN: [&str; 5] = ["side-search", "strip-scope-chip", "side-eye", "side-more", "new-tab"];

/// Whether a box that a frame drew is wholly inside the drawer at rest: the column is `model::WIDTH` wide and the window is 700 points high.
fn in_the_drawer(at: [f32; 4]) -> bool {
    at[0] >= 0.0 && at[1] >= 0.0 && at[0] + at[2] <= model::WIDTH && at[1] + at[3] <= 700.0
}

/// The drawer of a list that hides itself is the list's own column floated over the panes (his A1018, «она же должна быть в футтере. т.е. при наведении открывается совсем другой сайдбар»):
/// its head has the search and, under it, the chip of the projects, and its foot the funnel, the one menu and the plus, in the places the list has them. Its first place is where the list has
/// its hide button, and what stands there is the pin (`side-keep`, his A1179a, «Keep the tab list open»: since his A1212c a press holds the drawer out and writes nothing), not a
/// button that puts the drawer away or brings a layout back, which a list that hides itself has none to come back to: the three-line sign `tabs-list` is the bar's, for a drawer that is
/// down, and the bar keeps it, under the drawer.
#[gpui_kit::test]
fn the_drawer_of_a_list_that_hides_is_the_lists_own_column_and_has_no_first_button(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    let rest = spots(cx, handle, "");
    let first = *rest.get("tabs-list").unwrap_or_else(|| panic!("the bar has the button for the drawer: {:?}", names(&rest)));
    for door in ["side-search", "side-more", "side-eye"] {
        assert!(!rest.contains_key(door), "{door} is the column's: nothing draws it while the drawer is down: {:?}", names(&rest));
    }
    assert!(read(cx, &workspace, |ws| ws.sessions_door(860.0) == super::sessions_door::Door::Drawer), "the Sessions are the last group of the drawer while the list hides");

    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace));
    let seen = spots(cx, handle, "");
    for door in OF_THE_COLUMN {
        let at = *seen.get(door).unwrap_or_else(|| panic!("{door} is not in the drawer: {:?}", names(&seen)));
        assert!(in_the_drawer(at), "{door} is in the drawer's own column: {at:?}");
    }
    // Mended to the new fact (his A1283i, rule 8): the chip of the projects stood in a row of its own under the search; it stands in the first row beside it now (a column with no room for it
    // there gives it that row again), and what stays true is that no button of the head is drawn over another.
    let row = bar_row();
    let (search, chip) = (seen["side-search"], seen["strip-scope-chip"]);
    assert!(search[1] < row && (chip[0] + chip[2] <= search[0] || chip[1] >= row), "the search is in the first row and the chip is drawn over it in none: {search:?} {chip:?}");
    assert!(seen["side-eye"][0] < seen["side-more"][0] && seen["side-more"][0] < seen["new-tab"][0], "the foot is the list's: the funnel at its left, then the menu, then the plus");
    assert!(seen["side-eye"][1] > 600.0 && seen["side-more"][1] > 600.0 && seen["new-tab"][1] > 600.0, "and it is the last row of the column");
    for gone in ["tabs-layout", "side-show", "side-hide"] {
        assert!(!seen.contains_key(gone), "{gone}: a list that hides has no layout to come back to, and the first place of the drawer is the pin: {:?}", names(&seen));
    }
    assert_eq!(seen["tabs-list"], first, "the bar's button is where it was, under the drawer: nothing at the bar's left end moved");
    // MENDED to the new fact (his A1089a, rule 8): this line said that the drawer leaves the Sessions in their panel. There is no panel: the first assertion above says that the Sessions are
    // the last group of the drawer, which is the list's own column, and the drawer moves nothing of them.

    // What lies at the place of the bar's button is the drawer's own first row, and what that row has in its first place is the pin: a press there holds the drawer (the pin's own test is in
    // `tab_list_hide_tests`; it asked the shell for `tabs_hide = never` until his A1212c) and is no second press of the bar's button, which leaves the drawer as it is.
    edit(cx, &workspace, |ws, cx| ws.bring_the_drawer(cx));
    press_at(cx, handle, first[0] + first[2] / 2.0, first[1] + first[3] / 2.0, 2);
    settle(cx);
    draw(cx, handle);
    assert!(up(cx, &workspace), "a press at the place of the bar's button does not put the drawer away by itself: what the first row has there is the pin, which holds the drawer");
}

/// The list in the layout is what it was: the drawer changed and nothing else. Its head has the hide button and the search, the chip row under it, its foot the funnel, the one menu and the
/// plus, and the bar has none of those doors (they are the list's), no panel sign and no three-line button.
#[gpui_kit::test]
fn the_list_in_the_layout_keeps_its_own_head_and_foot_and_the_bar_has_none_of_their_doors(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never);
    let seen = spots(cx, handle, "");
    for door in OF_THE_COLUMN.into_iter().chain(["side-hide", "side-list"]) {
        assert!(seen.contains_key(door), "the list has {door}: {:?}", names(&seen));
    }
    for gone in ["side-show", "tabs-list", "tabs-layout", "tabs-drawer", "palette", "bar-more"] {
        assert!(!seen.contains_key(gone), "{gone} is drawn nowhere while the list is in the layout: {:?}", names(&seen));
    }
    assert!(seen["side-hide"][0] < seen["side-search"][0], "the hide button is the first of the head and the search the last");
    assert_eq!(read(cx, &workspace, |ws| ws.door_column(860.0)), crate::chrome_buttons::Column::Shown, "the doors read the list as shown");
    assert!(read(cx, &workspace, |ws| ws.sessions_in_list(860.0)), "and the Sessions are the list's group");
}

/// A door is never drawn twice (his A1018): while the drawer is drawn, up or on its way in or out, the bar reads the column as shown and draws none of the doors that the drawer has
/// (the search and the one menu at its right end, the chip of the projects, the line of the funnel in its menu), and has them again in the frame after the drawer is gone. Read frame by
/// frame over a glide in and out, with the motion clock stepped by hand; the bar's left end, where the drawer lies over the bar's own button, never moves.
#[gpui_kit::test]
fn the_bar_draws_none_of_the_doors_that_the_drawer_has_while_it_is_drawn_and_has_them_again_when_it_is_gone(cx: &mut TestAppContext) {
    /// What the bar of a hiding list holds at its right end, and what the drawer holds in the same two places of its column (`chrome_buttons::plan`).
    const OF_THE_BAR: [&str; 2] = ["palette", "bar-more"];
    const OF_THE_DRAWER: [&str; 2] = ["side-search", "side-more"];
    // Mended to the new fact (his A1156a and A1163a, rule 8): a list that hides is one row now at BOTH edges of a Mac's window (the left since A1156a, the right since A1163a), with no bar to hold the search
    // and the window's menu, so this walk (a bar that draws them at rest and gives them up to the drawer) is read in the one window that keeps its bar over a hiding list: a window of Windows, whose bar
    // is its caption. Nothing else of the walk changes; `one_row_tests::hidden` reads that no door is drawn twice while the drawer lies over the one row.
    let _windows = crate::caption::pretend_windows();
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    settle(cx);
    assert!(motion(cx, true), "motion is wanted in this test");
    draw(cx, handle);
    let rest = spots(cx, handle, "");
    for door in OF_THE_BAR {
        assert!(rest.contains_key(door), "the bar has {door} at rest: {:?}", names(&rest));
    }
    let first = rest["tabs-list"];
    let (mut with_drawer, mut without) = (0, 0);
    let mut look = |cx: &mut TestAppContext, when: &str| {
        crate::probe::start_counting_places();
        let seen = spots(cx, handle, "");
        let twice: Vec<String> = crate::probe::names_at_two_places()
            .into_iter()
            .filter(|line| OF_THE_BAR.iter().chain(&OF_THE_DRAWER).chain(&OF_THE_COLUMN).any(|door| line.starts_with(&format!("{door} "))))
            .collect();
        assert!(twice.is_empty(), "{when}: a door is drawn at two places: {twice:?}");
        assert_eq!(seen["tabs-list"], first, "{when}: the bar's left end does not move");
        let lines = read(cx, &workspace, |ws| ws.bar_away.borrow().clone());
        if seen.contains_key("tabs-drawer") {
            with_drawer += 1;
            for door in OF_THE_BAR {
                assert!(!seen.contains_key(door), "{when}: the bar still draws {door} while the drawer has the same door: {:?}", names(&seen));
            }
            for door in OF_THE_DRAWER {
                assert!(seen.contains_key(door), "{when}: the drawer has {door}: {:?}", names(&seen));
            }
            // Mended to the new fact (his A1263a, rule 8): the line for the Sessions was here because the drawer had no group for them, but the drawer is the list over the panes with the past rows in it
            // (the switch `Past sessions` is on in this window), so the one menu has no line for them while it is drawn, as it has none for the funnel, which is in the drawer's foot.
            assert!(
                !lines.contains(&"sessions") && !lines.contains(&"side-eye"),
                "{when}: the one menu has no line for the Sessions, whose rows the drawer has, and none for the funnel, which is in the drawer's foot: {lines:?}"
            );
        } else {
            without += 1;
            for door in OF_THE_BAR {
                assert!(seen.contains_key(door), "{when}: the bar has {door} where the drawer is not drawn: {:?}", names(&seen));
            }
            for door in OF_THE_DRAWER {
                assert!(!seen.contains_key(door), "{when}: {door} is the drawer's, and no drawer is drawn: {:?}", names(&seen));
            }
            // Mended to the new fact (his A1405, rule 8): the funnel was a line of the one menu with the drawer down; the edge brings the drawer with the funnel in its foot, so there is no line, and none for the Sessions.
            assert!(!lines.contains(&"side-eye") && !lines.contains(&"sessions"), "{when}: with the drawer down the one menu has no line for the funnel and none for the Sessions: {lines:?}");
        }
    };
    look(cx, "at rest");
    edit(cx, &workspace, |ws, cx| ws.bring_the_drawer(cx));
    // Mended to the new fact (his A1044a-b, rule 8): the glide takes 300 ms, not 200, so a walk of 256 ms no longer outlasts it and read no frame without the drawer on the way out. It
    // goes on to 352 ms, which is past the end of the glide as the old walk was past 200 ms.
    for step in 1..=22u64 {
        pass(cx, handle, 16);
        look(cx, &format!("{} ms into the glide in", step * 16));
    }
    pass(cx, handle, 400);
    look(cx, "up");
    type_key(cx, handle, "escape");
    for step in 1..=22u64 {
        pass(cx, handle, 16);
        look(cx, &format!("{} ms into the glide out", step * 16));
    }
    pass(cx, handle, 400);
    look(cx, "down again");
    assert!(with_drawer >= 6 && without >= 3, "the test saw frames with the drawer and without it: {with_drawer} and {without}");
    // With the switch `Past sessions` off the drawer has no rows of them: the line that turned them on was back in the one menu while the drawer was drawn (his A1263a). Mended to the new fact (his A1405,
    // rule 8): the one menu has no line for the Sessions whatever the switch says, and the doors for them are the edge, the drawer's door, the key and the palette.
    edit(cx, &workspace, |ws, cx| {
        ws.sidebar.past = false;
        ws.bring_the_drawer(cx);
    });
    pass(cx, handle, 400);
    draw(cx, handle);
    assert!(read(cx, &workspace, |ws| ws.drawer_is_drawn()), "the drawer is up for this look");
    let lines = read(cx, &workspace, |ws| ws.bar_away.borrow().clone());
    assert!(!lines.contains(&"sessions") && !lines.contains(&"side-eye"), "with the switch off the one menu has no line for the Sessions and none for the funnel while the drawer is drawn: {lines:?}");
    assert!(motion(cx, false));
}

/// A menu that hangs from the drawer's foot (the one menu) or from its chip (the strip's menu) holds the drawer as the menu of a tab does: they are the drawer's own, the pointer goes
/// over the panes to read them, and a drawer that went then would take the menu's place with it.
#[gpui_kit::test]
fn a_menu_hanging_from_the_drawers_foot_or_chip_holds_the_drawer_as_the_menu_of_a_tab_does(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    for door in ["side-more", "strip-scope-chip"] {
        point_at(cx, handle, OVER_THE_PANES, MIDDLE);
        pass(cx, handle, 600);
        assert!(!up(cx, &workspace), "{door}: the drawer is down before the edge brings it");
        point_at(cx, handle, AT_THE_EDGE, MIDDLE);
        assert!(up(cx, &workspace), "{door}: the edge brings the drawer");
        press_named(cx, handle, door);
        assert!(read(cx, &workspace, |ws| ws.sidebar.menu.is_some()), "{door}: its menu is open");
        point_at(cx, handle, OVER_THE_PANES, MIDDLE);
        pass(cx, handle, 1500);
        assert!(up(cx, &workspace), "{door}: the menu belongs to the drawer: it holds it, the pointer being away");
        // Closed as its own press of the door does (`close_tab_menu`): the chip's menu has a field, so where Escape goes first is not what this test is about.
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_tab_menu(window, cx))).expect("the window is open");
        draw(cx, handle);
        assert!(read(cx, &workspace, |ws| ws.sidebar.menu.is_none()), "{door}: the menu is closed");
        assert!(up(cx, &workspace), "{door}: and it was the menu's: the drawer is still up");
        pass(cx, handle, 450);
        assert!(!up(cx, &workspace), "{door}: the 400 ms begin when the menu is gone");
    }
}

/// The drawer lists what its chip says, as the list does (his A1018: it is the same column, with the chip in its head), so the list that hides has the chip and is narrowed by it while the
/// drawer is drawn and not otherwise; `list_project_chip_tests` reads what a chosen project does to the rows and the keys.
#[gpui_kit::test]
fn the_list_that_hides_has_its_chip_in_the_drawer_and_is_narrowed_only_while_the_drawer_is_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    let order = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| workspace.read(cx).listed_tabs(window, cx)).expect("the window is open");
    assert_eq!(order(cx), Some(vec![0, 1]), "the drawer's list has both tabs and the keys count them");
    assert!(read(cx, &workspace, |ws| ws.list_has_chip(860.0)), "the list that hides has the chip in its drawer");
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace));
    assert!(read(cx, &workspace, |ws| ws.list_narrowed_now()), "a drawer that is drawn is narrowed by its chip, as the list is");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 600);
    assert!(!up(cx, &workspace));
    assert!(!read(cx, &workspace, |ws| ws.list_narrowed_now()), "and nothing is narrowed where nothing is drawn");
}

/// The drawer is the colour that the list shows, in Classic and in the Glass (his A1018, and his A1037c: the third time he named it). The drawer was filled with the window's `Ground` at alpha 1, which reads far
/// darker than the list on the Glass, where the list is the sidebar's fill laid over the system's glass; then with that fill laid over a grey desktop of the platform's numbers, SOLID, which is the list's
/// colour over that grey and over no other desktop. Classic is solid, so the drawer is the list's own colour exactly, solid. MENDED to the new fact (rule 8): in the Glass the drawer lays no fill and the panes are
/// cut away under its strip, so it is NOT solid: the glass shows through it as it does through the list, and it reads what the list reads at the place, all four channels, over whatever desktop there is (it read
/// the list's fill over a middle grey, with an alpha of 1). Read from what the window painted at a place of the column that holds no row, with the list in the layout and then as the drawer.
#[gpui_kit::test]
fn the_drawer_is_the_colour_that_the_list_shows_in_the_glass_and_in_classic(cx: &mut TestAppContext) {
    use super::glass_ground_window_tests::{picture, within_a_level};
    use crate::config::InterfaceStyle;
    let clock = crate::widgets::step_clock_in_test();
    let _guard = Held { _lock: crate::probe::lock_window(), _clock: clock };
    let (handle, workspace) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = TabsLayout::Vertical;
                ws.config.tabs_hide = TabsHide::Never;
                for n in 0..2u32 {
                    tab_of(&mut ws, &[100 + n], &format!("tab {n}"), window, cx);
                }
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    // The window is in front and its front pane has the keyboard, as in `open`; nothing glides.
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        workspace.update(cx, |ws, cx| ws.focus_current(window, cx));
    })
    .expect("the window is open");
    motion(cx, false);
    resize_to(cx, handle, 860.0);
    for (name, style) in [("Glass", InterfaceStyle::Glass), ("Classic", InterfaceStyle::Classic)] {
        // Only where a build can wear the Glass (`theme::glass_supported`); Classic is read on every system.
        if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
            continue;
        }
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_interface_style(style, window, cx))).expect("the window is open");
        cx.run_until_parked();
        let theme = read(cx, &workspace, |ws| ws.theme);
        assert_eq!(theme.glass, style == InterfaceStyle::Glass, "the window is in {name}");
        // The list in the layout: it paints nothing of its own, and its place is the window's ground.
        edit(cx, &workspace, |ws, cx| {
            ws.config.tabs_hide = TabsHide::Never;
            cx.notify();
        });
        settle(cx);
        let list = picture(cx, handle).colour_at(100.0, 400.0);
        // The same place in the drawer of a list that hides.
        edit(cx, &workspace, |ws, cx| {
            ws.config.tabs_hide = TabsHide::Auto;
            ws.bring_the_drawer(cx);
        });
        settle(cx);
        let drawer = picture(cx, handle).colour_at(100.0, 400.0);
        assert!(up(cx, &workspace), "{name}: the drawer is up");
        if theme.glass {
            // Mended to the new fact (rule 8): the glass shows through the drawer, as through the list, and nothing of a pane does.
            assert!(drawer[3] < 1.0 - 1.0 / 255.0, "{name}: the drawer lays no fill, the glass shows through it as through the list: {drawer:?}");
            assert!(within_a_level(drawer, list), "{name}: the drawer is what the list is, {list:?}, over any desktop, and it is {drawer:?}");
        } else {
            assert!((drawer[3] - 1.0).abs() <= 1.0 / 255.0, "{name}: the drawer is solid, the panes do not show through it: {drawer:?}");
            assert!(within_a_level(drawer, list), "{name}: the drawer is the colour of the list {list:?}, and it is {drawer:?}");
        }
        // Back to the list in the layout for the other style.
        edit(cx, &workspace, |ws, cx| {
            ws.put_the_drawer_away(cx);
            ws.config.tabs_hide = TabsHide::Never;
            cx.notify();
        });
        settle(cx);
    }
}

/// His window is the dark look on the glass of macOS 26: in his picture of 2026-11-19 the list's tone, the Thread's pane and the gaps between the panes read 40 of 255 and the drawer read 57; in his two pictures of
/// 2026-11-20 the list read 22 and the drawer 40 (his words, «у нее цвет другой при наведении. не такой как при ручном раскрытии»). The drawer was a flat colour worked out over an assumed grey desktop (57 over a
/// middle grey, then 39.7 over the grey that the day's list came from), so it matched the one desktop that it was worked out for and no other: the list shows the REAL glass under the window's ground. MENDED to the new
/// fact (rule 8): there is no number for the drawer to match. On the Glass it lays NO FILL, whatever the look, the platform and the tint, and the glass shows through it as it does through the list (the window tests
/// of `sidebar_hide_glass_tests` read that at four places, with a bright pane under the strip); a solid ground (Classic) is laid as it is, exactly the list's own colour; and a window with a native page of the
/// Browser keeps the flat fill that it had, solid, since a system view is not cut by the window's own clip. Pure arithmetic over the look as each platform makes it (the offscreen build never wears the glass
/// of macOS 26, so the platform is named).
#[test]
fn the_glass_lays_no_fill_on_the_drawer_whatever_its_tint_and_a_solid_ground_or_a_native_page_keeps_one() {
    use crate::glass_style::{Platform, Strength};
    use crate::theme::{Appearance, Theme};
    for look in [Appearance::Dark, Appearance::Light] {
        let scheme = crate::theme::schemes::default_for(look);
        for platform in [Platform::Mac, Platform::MacTinted, Platform::Windows] {
            for strength in [Strength::Calm, Strength::Clear] {
                let glass = Theme::from_scheme(scheme).glassy_on(platform, strength);
                let what = format!("{look:?} on {platform:?} at {strength:?}");
                assert!(glass.glass && glass.window_ground().a < 1.0, "{what}: the ground of the Glass lets the glass through: {:?}", glass.window_ground());
                assert_eq!(super::sidebar_hide::drawer_fill_of(&glass, false), None, "{what}: the drawer paints nothing, the glass shows through it as through the list");
                let flat = super::sidebar_hide::drawer_fill_of(&glass, true).expect("a window with a native page keeps the flat fill");
                assert!((flat.a - 1.0).abs() < f32::EPSILON, "{what}: and it is solid, the page under it is not cut by the window's clip: {flat:?}");
            }
        }
        // Classic is solid already: the drawer is laid as the list's own colour, with a native page or without.
        let classic = Theme::from_scheme(scheme);
        assert!(!classic.glass, "{look:?}: the look as it comes is Classic");
        for native in [false, true] {
            assert_eq!(super::sidebar_hide::drawer_fill_of(&classic, native), Some(classic.window_ground()), "{look:?}, native page {native}: the drawer is the list's colour, solid");
        }
    }
}

#[gpui_kit::test]
fn with_the_setting_off_nothing_is_heard_and_no_button_or_mark_is_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never);
    assert!(edit(cx, &workspace, |ws, cx| ws.hide_ears(cx).is_none()), "no listener is put up at all while the list is shown");
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(!up(cx, &workspace));
    asks(cx, &workspace, 101, true);
    let seen = spots(cx, handle, "");
    assert!(!seen.contains_key("tabs-list") && !seen.contains_key("tabs-hide-mark") && !seen.contains_key("tabs-drawer"), "{:?}", names(&seen));
    assert!(seen.contains_key("side-list"), "the list is where it always was: {:?}", names(&seen));
}

#[gpui_kit::test]
fn tabs_along_the_top_have_no_drawer_and_hear_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Horizontal, TabsHide::Auto);
    assert!(edit(cx, &workspace, |ws, cx| ws.hide_ears(cx).is_none()));
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(!up(cx, &workspace));
    let seen = spots(cx, handle, "");
    // MENDED to the new fact (his A1039f, rule 8): this said `tab-strip` is drawn. The strip hides by the same setting now (`strip_hide_tests.rs`), so with `auto` it is not drawn at rest, and the pointer at
    // the LEFT edge brings nothing: the strip's own edge is the top one (or the bottom one with `strip_at = "bottom"`), so there is still no drawer, no list button and no column.
    assert!(!seen.contains_key("tab-strip") && !seen.contains_key("tabs-list") && !seen.contains_key("tabs-drawer"), "{:?}", names(&seen));
    assert!(!read(cx, &workspace, |ws| ws.strip_is_up()), "the left edge is nobody's edge for the strip");
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(860.0)), 0.0);
}

#[gpui_kit::test]
fn a_window_under_480_points_has_the_strip_and_no_drawer_and_a_wider_one_has_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 400.0, TabsLayout::Vertical, TabsHide::Auto);
    assert!(!read(cx, &workspace, |ws| ws.list_hides(400.0)), "there is no list to hide where there is no room for one");
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(!up(cx, &workspace));
    let seen = spots(cx, handle, "");
    assert!(seen.contains_key("tab-strip") && !seen.contains_key("tabs-list"), "{:?}", names(&seen));
    resize_to(cx, handle, 860.0);
    assert!(read(cx, &workspace, |ws| ws.list_hides(860.0)));
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace), "wide enough: the edge brings it");
    resize_to(cx, handle, 400.0);
    assert!(!up(cx, &workspace), "a window made narrow lets the drawer go, and has the strip");
    assert!(spots(cx, handle, "").contains_key("tab-strip"));
}

#[gpui_kit::test]
fn a_swipe_from_the_edge_brings_the_drawer_and_a_swipe_over_it_puts_it_away_and_none_touches_the_away_flag(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    let config = Config { sidebar_swipe: SidebarSwipe::Always, ..read(cx, &workspace, |ws| ws.config.clone()) };
    edit(cx, &workspace, |ws, cx| ws.apply_config(&config, cx));
    settle(cx);
    swipe(cx, handle, SWIPE_FROM_THE_EDGE, 150.0);
    assert!(up(cx, &workspace), "the fingers going right from the edge bring the drawer");
    assert_eq!(cause(cx, &workspace), Some(Cause::Hand));
    swipe(cx, handle, IN_THE_DRAWER, -150.0);
    assert!(!up(cx, &workspace), "the fingers going left over it put it away");
    swipe(cx, handle, IN_THE_DRAWER, -150.0);
    assert!(!up(cx, &workspace), "there is nothing there to put away");
    assert!(!read(cx, &workspace, |ws| ws.sidebar.away), "the flag of a list that a swipe put away is for a list that is in the layout");
}

#[gpui_kit::test]
fn f6_brings_the_drawer_and_the_next_stop_or_escape_gives_the_keyboard_back_to_the_pane(cx: &mut TestAppContext) {
    use super::focus_areas::Area;
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    draw(cx, handle);
    let rail_has_keys = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| workspace.read(cx).rail_has_keys(window, cx)).expect("the window is open")
    };
    let next = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.on_focus_next_area(&FocusNextArea, window, cx))).expect("the window is open");
        draw(cx, handle);
        draw(cx, handle);
    };
    assert!(!rail_has_keys(cx));
    next(cx);
    assert!(up(cx, &workspace), "F6 comes to the list, which is the drawer");
    assert_eq!(cause(cx, &workspace), Some(Cause::Hand));
    assert!(rail_has_keys(cx), "and the keyboard is on its stop");
    next(cx);
    assert!(!up(cx, &workspace), "the next F6 goes on to the panes and the drawer has done its work");
    assert!(!rail_has_keys(cx));
    next(cx);
    assert!(up(cx, &workspace) && rail_has_keys(cx));
    type_key(cx, handle, "escape");
    assert!(!up(cx, &workspace), "Escape puts it away");
    assert!(!rail_has_keys(cx), "and the keyboard is back in the pane: a stop that is not drawn hears nothing");
    let area = cx.update_window(handle, |_, window, cx| workspace.read(cx).area_with_keyboard(window, cx)).expect("the window is open");
    assert_eq!(area, Area::Panes);
}

#[gpui_kit::test]
fn the_drawer_is_as_wide_as_the_list_was_dragged_and_lies_over_the_panes(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, TabsHide::Auto);
    edit(cx, &workspace, |ws, cx| {
        ws.sidebar.width = Some(310.0);
        cx.notify();
    });
    settle(cx);
    draw(cx, handle);
    // MENDED to the new fact (his A1089a, rule 8): the drawer used to lie over the Sessions panel that stood beside the panes; that panel is gone, so the panes begin at the window's
    // gutter (8, by design34) and the drawer lies over them.
    let begin = panes_begin(cx, &workspace);
    assert_eq!(begin, GUTTER);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    let seen = spots(cx, handle, "");
    assert_eq!(seen["tabs-drawer"][2], 310.0, "as wide as the person dragged the list");
    const { assert!(GUTTER >= EDGE, "the hot edge is the window's margin: the panes begin after it") };
    assert_eq!(panes_begin(cx, &workspace), begin, "the panes did not move for the drawer");
}

#[gpui_kit::test]
fn the_setting_changed_while_the_drawer_is_up_lets_it_go_and_the_list_comes_back_into_the_layout(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace));
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Never);
    assert!(!up(cx, &workspace), "the drawer belongs to the way that is gone");
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(860.0)), model::WIDTH, "the list is in the layout");
    // A list that a swipe put away is let go too: the new way starts with the list where it puts it.
    edit(cx, &workspace, |ws, cx| {
        ws.sidebar.away = true;
        cx.notify();
    });
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Auto);
    assert!(!read(cx, &workspace, |ws| ws.sidebar.away));
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(860.0)), 0.0);
}

#[gpui_kit::test]
fn a_scene_of_this_file_puts_motion_back_before_it_lets_the_window_lock_go(cx: &mut TestAppContext) {
    let (held, _handle, _workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    assert!(!crate::widgets::moves(), "open turned motion off for the test");
    assert!(motion(cx, true) && crate::widgets::moves(), "a test may turn it on");
    held.put_motion_back();
    assert!(crate::widgets::moves(), "what the end of the test does: a window test that never asks finds motion where a process starts it");
}

// Mended to the new fact (his A1044a-b, rule 8): the drawer glided in over 200 ms, slow at both ends; it takes the list's own move now, 300 ms (`design::motion::SIDEBAR`), so it is
// most of the way in at 100 ms, all the way in at 300 and gone at 300 on the way out.
#[gpui_kit::test]
fn the_drawer_glides_in_over_300_ms_and_out_again_and_the_panes_do_not_move(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    assert!(motion(cx, true), "motion is wanted in this test");
    draw(cx, handle);
    let begin = panes_begin(cx, &workspace);
    edit(cx, &workspace, |ws, cx| ws.bring_the_drawer(cx));
    // The first frames after the ask show next to nothing of it (the window may draw one by itself, but the clock is the test's: it adds no time).
    draw(cx, handle);
    let first = spots(cx, handle, "").get("tabs-drawer").map(|drawer| drawer[0]);
    assert!(first.is_none_or(|x| x <= -model::WIDTH * 0.9), "the glide has hardly begun to show anything: {first:?}");
    pass(cx, handle, 100);
    let x = spots(cx, handle, "")["tabs-drawer"][0];
    assert!(x < 0.0 && x > -model::WIDTH, "on its way in: {x}");
    pass(cx, handle, 200);
    assert_eq!(spots(cx, handle, "")["tabs-drawer"][0], 0.0, "all the way in");
    assert_eq!(panes_begin(cx, &workspace), begin, "the panes did not move for it");
    type_key(cx, handle, "escape");
    pass(cx, handle, 100);
    let x = spots(cx, handle, "")["tabs-drawer"][0];
    assert!(x < 0.0 && x > -model::WIDTH, "on its way out: {x}");
    pass(cx, handle, 200);
    assert!(!spots(cx, handle, "").contains_key("tabs-drawer"), "gone");
    assert!(motion(cx, false));
}

/// The drawer and the list in the layout are ONE move (his A1044a-b of 2026-11-21, from Rex's one spring for the list): at every step the drawer stands where the list's curve has it for
/// the list's time, which is where the panes of a window stand a moment after a list of the drawer's width came (`sidebar::sway_offset`, the share of their way that is done), and the
/// move is still on its way at 200 ms, where the drawer's own glide used to end, and over at 300. Red while the drawer glided on a curve of its own for 200 ms.
#[gpui_kit::test]
fn the_drawer_is_where_the_lists_own_curve_has_it_at_every_step_and_is_over_at_300_ms(cx: &mut TestAppContext) {
    use super::sidebar::sway_offset;
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    assert!(motion(cx, true), "motion is wanted in this test");
    draw(cx, handle);
    edit(cx, &workspace, |ws, cx| ws.bring_the_drawer(cx));
    draw(cx, handle);
    let time = crate::widgets::MOTION.as_millis() as u64;
    assert_eq!(time, 300, "the list's time is the table's 300 ms");
    let mut now = 0;
    for step in [50, 50, 50, 50] {
        pass(cx, handle, step);
        now += step;
        let [x, _, width, _] = spots(cx, handle, "")["tabs-drawer"];
        let drawer = 1.0 + x / width;
        // The panes of a window stand at `sway_offset` from where they are laid out while a list of this width has come: the share of the way that is done is what is left of the offset.
        let list = 1.0 + sway_offset(0.0, width, now as f32 / time as f32) / width;
        assert!((drawer - list).abs() < 0.01, "{now} ms: the drawer is {drawer:.3} of the way in and the list in the layout {list:.3}");
    }
    let x = spots(cx, handle, "")["tabs-drawer"][0];
    assert!(x < 0.0, "at 200 ms the drawer is still on its way (it is not all the way in before 300): {x}");
    pass(cx, handle, 100);
    assert_eq!(spots(cx, handle, "")["tabs-drawer"][0], 0.0, "all the way in at 300 ms");
    assert!(motion(cx, false));
}

#[gpui_kit::test]
fn a_slow_machine_changes_nothing_for_the_glide_or_the_400_ms_because_the_clock_is_the_one_the_test_steps(cx: &mut TestAppContext) {
    // b943: at the gate's load the first frame took seconds, and a drawer that counted the wall clock as well as the test's had glided all the way in
    // (and a pointer had been away from it for over 400 ms) before the test looked half way. Here the wall clock goes on for longer than each of
    // them lasts while the test's clock stands still, which is what a slow frame is: where they are must not depend on it.
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    assert!(motion(cx, true), "motion is wanted in this test");
    draw(cx, handle);
    edit(cx, &workspace, |ws, cx| ws.bring_the_drawer(cx));
    draw(cx, handle);
    std::thread::sleep(crate::widgets::MOTION + Duration::from_millis(50));
    pass(cx, handle, 100);
    let x = spots(cx, handle, "")["tabs-drawer"][0];
    assert!(x < 0.0 && x > -model::WIDTH, "on its way in after 100 ms of the test's clock, whatever the wall's: {x}");
    type_key(cx, handle, "escape");
    pass(cx, handle, 300);
    assert!(!up(cx, &workspace), "put away");
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace));
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    std::thread::sleep(LEAVE + Duration::from_millis(50));
    pass(cx, handle, 100);
    assert!(up(cx, &workspace), "100 ms of the test's clock after the pointer left: the 400 ms are not over, whatever the wall's");
    pass(cx, handle, 350);
    assert!(!up(cx, &workspace), "450 ms after: gone");
}

#[gpui_kit::test]
fn the_overview_covers_the_window_and_the_drawer_gives_way_to_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_overview(window, cx))).expect("the window is open");
    settle(cx);
    draw(cx, handle);
    assert!(read(cx, &workspace, |ws| ws.overview.is_some()), "the Board is open");
    assert!(!up(cx, &workspace), "the overview has all the room: the drawer goes at once");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(!up(cx, &workspace), "and the edge brings nothing while it is open");
    type_key(cx, handle, "escape");
    settle(cx);
    draw(cx, handle);
    assert!(read(cx, &workspace, |ws| ws.overview.is_none()));
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace), "closed: the edge works again");
}

#[gpui_kit::test]
fn the_palette_covers_the_window_and_the_drawer_gives_way_to_it(cx: &mut TestAppContext) {
    // The palette is the quick switch between tabs (and the one search): it has the keyboard and the window, so the drawer neither stays nor comes.
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_palette(window, cx))).expect("the window is open");
    settle(cx);
    draw(cx, handle);
    assert!(read(cx, &workspace, |ws| ws.palette.is_some()), "the palette is open");
    assert!(!up(cx, &workspace), "the drawer goes at once");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(!up(cx, &workspace), "and the edge brings nothing while the palette is open");
    type_key(cx, handle, "escape");
    settle(cx);
    draw(cx, handle);
    assert!(read(cx, &workspace, |ws| ws.palette.is_none()));
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace), "closed: the edge works again");
}

#[gpui_kit::test]
fn a_program_that_has_the_mouse_does_not_take_the_edge_from_the_window(cx: &mut TestAppContext) {
    // The six points are the window's own margin and no pane reaches them, so vim or tmux with `mouse on` is not asked and the edge works.
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    let begins = panes_begin(cx, &workspace);
    assert!(begins > EDGE, "the first pane begins after the edge, at {begins}");
    feed(cx, &workspace, "\x1b[?1000h");
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace), "the margin is the window's, whatever the program in the pane asked for");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 600);
    assert!(!up(cx, &workspace), "and the drawer goes as it does for any pane");
    assert_eq!(panes_begin(cx, &workspace), begins, "the panes did not move for it");
}

#[gpui_kit::test]
fn in_full_screen_the_drawers_first_row_covers_the_bars_buttons_and_leaves_them_where_they_stand(cx: &mut TestAppContext) {
    // Full screen has no traffic lights, so the first button of the bar is near the edge, and the drawer's first row (which covers the bar there) is the head of the list's own column.
    let (_guard, handle, workspace) = open(cx, 900.0, TabsLayout::Vertical, TabsHide::Auto);
    cx.update_window(handle, |_, window, _| window.toggle_fullscreen()).expect("the window is open");
    draw(cx, handle);
    let bar = spots(cx, handle, "");
    // Mended to the new fact by `build311_horizontal_project_chip` (his A912a, rule 8): the Sessions button that stood before it is drawn nowhere, in the bar or in the drawer, so the
    // list's own button is the first of both.
    let list = bar["tabs-list"];
    assert!(list[0] < 40.0, "no traffic lights to leave room for: the first button begins at {}", list[0]);
    assert!(!bar.contains_key("sessions"), "the bar has no Sessions button: {:?}", names(&bar));
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    pass(cx, handle, 300);
    assert!(up(cx, &workspace), "the edge brings the drawer in full screen as it does in a window");
    let seen = spots(cx, handle, "");
    // MENDED to the new fact (his A1234d, rule 8): the clock of the Sessions is out of the vertical list and of its drawer, so the drawer's head has none either, and neither has the bar under it (the check above).
    assert!(!seen.contains_key("sessions"), "and the drawer has no clock in its head: {:?}", names(&seen));
    // Mended to the new fact by his A1018 (rule 8): the drawer's first row used to carry the same button, and `seen["tabs-list"]` was the drawer's own, put where the bar's stood. The drawer is
    // the list's own column now and has no such button, so the one that is read is still the bar's, under the drawer, and it stands where it stood; what the first row holds is the head's
    // search, the same box that the list in the layout has there.
    assert_eq!(seen["tabs-list"], list, "the bar's button stands where it stood, under the drawer's first row");
    let search = seen.get("side-search").unwrap_or_else(|| panic!("the drawer's first row has the search: {:?}", names(&seen)));
    assert!(search[0] > list[0] && search[1] < bar_row(), "at the right end of the first row, over the bar: {search:?}");
}

#[gpui_kit::test]
fn describe_says_whether_the_drawer_is_up_and_what_brought_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    let hiding = |cx: &mut TestAppContext| read(cx, &workspace, |ws| ws.describe_hiding());
    assert_eq!(hiding(cx), "hides: drawer down");
    let sidebar = cx.update(|cx| workspace.read(cx).describe_sidebar(cx));
    assert!(sidebar.contains("  hides: drawer down\n"), "the list of the tabs says it in its own lines: {sidebar}");
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert_eq!(hiding(cx), "hides: drawer up (pointer)");
    edit(cx, &workspace, |ws, cx| ws.bring_the_drawer(cx));
    assert_eq!(hiding(cx), "hides: drawer up (hand)", "a hand that asks takes the drawer over from the pointer");
    resize_to(cx, handle, 420.0);
    assert_eq!(hiding(cx), "hides: no room for a list", "under 480 points the strip is there and no drawer is");
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Never);
    let sidebar = cx.update(|cx| workspace.read(cx).describe_sidebar(cx));
    assert!(!sidebar.contains("hides:"), "a list that does not hide says nothing of a drawer: {sidebar}");
}
