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

/// The one gutter of a Mac's window (`design::GLASS_GUTTER`): since design34 the window's margins are the window's own and not the style's, so the panes of these windows (every
/// window of a test is a Mac's) begin the gutter of 8 from the window's edge in the Classic as they did in the Glass, where they used to begin the rim of 12.
const GUTTER: f32 = crate::design::GLASS_GUTTER;

/// The window lock of a test of this file. `open` turns the process's flag for motion to "asked for less" (nothing glides unless a test asks for it),
/// and the flag outlives the test's app: the next window test in the same process that does not ask, the hop of a tab or the glide of a split,
/// would find motion gone. So the lock puts the flag back when the test ends, well or not, before it lets the window go.
///
/// It also pins the motion clock (b943): the drawer's glide and its 400 ms are counted on `widgets::now()`, which without the pin is the wall clock plus
/// what the test moves, so a first frame that took seconds at the gate's load finished a glide that the test meant to look at half way. With the pin the
/// clock moves only by `pass` and `settle`, and how fast the machine is changes nothing. The window lock goes before the pin does, as in the tests of
/// `split_motion_window_tests`: the fields drop in the order they are written, and both are only held for their `Drop`, so their names start with `_`.
struct Held {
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

type Scene = (Held, AnyWindowHandle, Entity<Workspace>);

/// A window `width` points wide with two tabs, the tabs in the strip or in the list as `layout` says and the hiding as `hide` says.
fn open(cx: &mut TestAppContext, width: f32, layout: TabsLayout, hide: TabsHide) -> Scene {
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
                ws.config.tabs = layout;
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

/// Time passes for what eases in (the column that comes or goes), and what was asked away from the window comes back.
fn settle(cx: &mut TestAppContext) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// What the window asks of its shell from now on: the settings that came out of it.
fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Rc<RefCell<Vec<Pick>>> {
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
fn offered(cx: &mut TestAppContext, workspace: &Entity<Workspace>, command: Command) -> bool {
    cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(command)))
}

/// The config is told a layout, or a hiding, as `apply_config` is when the shell has saved the pick.
fn set_config(cx: &mut TestAppContext, workspace: &Entity<Workspace>, layout: TabsLayout, hide: TabsHide) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let config = Config { tabs: layout, tabs_hide: hide, ..ws.config.clone() };
            ws.apply_config(&config, cx);
        });
    });
    settle(cx);
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) {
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
    // With the tabs along the top there is no list: hiding it is not offered, and turning the hiding off (a key the file still has) is.
    set_config(cx, &workspace, TabsLayout::Horizontal, TabsHide::Never);
    assert!(!offered(cx, &workspace, hide), "there is no list to hide along the top");
    assert!(!offered(cx, &workspace, always), "and nothing that is hidden to show");
    set_config(cx, &workspace, TabsLayout::Horizontal, TabsHide::Auto);
    assert!(offered(cx, &workspace, always), "a file that says auto can be put back from the palette, whichever way the tabs are");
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
const AT_THE_EDGE: f32 = 2.0;
const IN_THE_DRAWER: f32 = 100.0;
const OVER_THE_PANES: f32 = 600.0;
const MIDDLE: f32 = 300.0;
/// Where a hand of the swipe begins to bring the list from the left edge (the band of `sidebar::swipe`).
const SWIPE_FROM_THE_EDGE: f32 = 6.0;

/// The window drawn once.
fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Time passes (`ms` of the executor's clock and of the widgets', so that what was set to wake up wakes) and the window is drawn once, as a
/// person's screen is while they wait.
fn pass(cx: &mut TestAppContext, handle: AnyWindowHandle, ms: u64) {
    let time = Duration::from_millis(ms);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    draw(cx, handle);
}

/// What the system says about motion, as the window is told it, and what the widgets then say (`widgets::moves()`). The flag is the process's:
/// a test that turns it holds the window lock (the `Scene`'s guard), and asks again for as long as another window's test turns it back.
fn motion(cx: &mut TestAppContext, wanted: bool) -> bool {
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(1));
    loop {
        cx.update(|cx| {
            cx.set_reduce_motion(!wanted);
            crate::widgets::follow_the_system(cx);
        });
        if crate::widgets::moves() == wanted {
            return true;
        }
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// One event through the window's real input path, and a frame after it.
fn send(cx: &mut TestAppContext, handle: AnyWindowHandle, events: Vec<PlatformInput>) {
    cx.update_window(handle, |_, window, cx| {
        for event in events {
            window.dispatch_event(event, cx);
        }
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn here(x: f32, y: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y))
}

/// The pointer is at (`x`, `y`) of the window with no button down.
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    send(cx, handle, vec![PlatformInput::MouseMove(MouseMoveEvent { position: here(x, y), pressed_button: None, modifiers: Modifiers::none() })]);
}

/// The pointer left the window through (`x`, `y`).
fn leave(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    send(cx, handle, vec![PlatformInput::MouseExited(MouseExitEvent { position: here(x, y), pressed_button: None, modifiers: Modifiers::none() })]);
}

/// A press and a lift of the left button at (`x`, `y`), `clicks` of them in a row (a press on a button of the bar is a double one, as the
/// swipe's tests make it: the test window takes a single one for a place that drags the window).
fn press_at(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32, clicks: usize) {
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
fn press_named(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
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
fn type_key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    cx.run_until_parked();
    draw(cx, handle);
}

/// The window's own reading of itself, for a test: a closure over the workspace, and one that may change it.
fn read<R>(cx: &mut TestAppContext, workspace: &Entity<Workspace>, f: impl FnOnce(&Workspace) -> R) -> R {
    cx.update(|cx| f(workspace.read(cx)))
}

fn edit<R>(cx: &mut TestAppContext, workspace: &Entity<Workspace>, f: impl FnOnce(&mut Workspace, &mut Context<Workspace>) -> R) -> R {
    cx.update(|cx| workspace.update(cx, f))
}

/// Whether the drawer is up, as the window's one rule says.
fn up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.sidebar.hiding.drawer.is_up())
}

/// What brought the drawer, while it is up.
fn cause(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<Cause> {
    read(cx, workspace, |ws| ws.sidebar.hiding.drawer.cause())
}

/// Where the first pane begins across the window, as the last frame laid it out.
fn panes_begin(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    read(cx, workspace, |ws| ws.layout.panes.first().map(|(_, rect)| rect.x)).expect("a pane is laid out")
}

/// The window is made `width` points wide, and drawn again.
fn resize_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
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
fn names(seen: &std::collections::BTreeMap<String, [f32; 4]>) -> Vec<&str> {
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
    assert!(seen.contains_key("tabs-list") && !seen.contains_key("tabs-layout"), "its first row has the button that puts it away, and no layout button (fix417)");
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
fn the_list_button_of_the_bar_brings_the_drawer_and_the_same_place_puts_it_away_and_a_hand_drawer_stays(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Auto);
    press_named(cx, handle, "tabs-list");
    assert!(up(cx, &workspace), "the button brings the drawer");
    assert_eq!(cause(cx, &workspace), Some(Cause::Hand));
    let seen = spots(cx, handle, "");
    assert!(seen.contains_key("tabs-list") && !seen.contains_key("tabs-layout"), "the drawer's first row has the same button, and no layout button (fix417)");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 2000);
    assert!(up(cx, &workspace), "a drawer that a hand asked for does not go with the pointer");
    let told = spots(cx, handle, "");
    press_named(cx, handle, "tabs-list");
    assert!(
        !up(cx, &workspace),
        "the same button, now the drawer's own, puts it away: {:?}, list {:?}, drawer {:?}",
        cause(cx, &workspace),
        told.get("tabs-list"),
        told.get("tabs-drawer")
    );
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
    assert!(seen.contains_key("tab-strip") && !seen.contains_key("tabs-list") && !seen.contains_key("tabs-drawer"), "{:?}", names(&seen));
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
fn the_drawer_is_as_wide_as_the_list_was_dragged_and_lies_over_the_sessions_panel(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, TabsHide::Auto);
    edit(cx, &workspace, |ws, cx| {
        ws.sidebar.width = Some(310.0);
        ws.files.sessions.open = true;
        cx.notify();
    });
    settle(cx);
    draw(cx, handle);
    let (sessions_width, _) = read(cx, &workspace, |ws| ws.files.drawn.get());
    assert!(sessions_width > 0.0, "the Sessions panel is open at the left of the panes, and stays a panel: the list is hidden");
    let begin = panes_begin(cx, &workspace);
    // Mended to the new fact by design34 (rule 8): the gutter of 8 at the window's edge, not the rim of 12.
    assert_eq!(begin, GUTTER + sessions_width + GAP);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    let seen = spots(cx, handle, "");
    assert_eq!(seen["tabs-drawer"][2], 310.0, "as wide as the person dragged the list");
    const { assert!(GUTTER >= EDGE, "the hot edge is the window's margin: the panel at its right begins after it") };
    assert_eq!(panes_begin(cx, &workspace), begin, "the panes and the panel did not move for the drawer");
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

#[gpui_kit::test]
fn the_drawer_glides_in_over_200_ms_and_out_again_and_the_panes_do_not_move(cx: &mut TestAppContext) {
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
    assert!(x < 0.0 && x > -model::WIDTH, "half way in: {x}");
    pass(cx, handle, 150);
    assert_eq!(spots(cx, handle, "")["tabs-drawer"][0], 0.0, "all the way in");
    assert_eq!(panes_begin(cx, &workspace), begin, "the panes did not move for it");
    type_key(cx, handle, "escape");
    pass(cx, handle, 100);
    let x = spots(cx, handle, "")["tabs-drawer"][0];
    assert!(x < 0.0 && x > -model::WIDTH, "half way out: {x}");
    pass(cx, handle, 150);
    assert!(!spots(cx, handle, "").contains_key("tabs-drawer"), "gone");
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
    assert!(x < 0.0 && x > -model::WIDTH, "half way in after 100 ms of the test's clock, whatever the wall's: {x}");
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
fn in_full_screen_the_drawers_buttons_stand_where_the_bars_buttons_stand(cx: &mut TestAppContext) {
    // Full screen has no traffic lights, so the first button of the bar is near the edge, and the drawer's first row (which covers the bar there)
    // keeps the same places: the two sets of buttons are one for the eye and for the hand.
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
    assert!(!seen.contains_key("sessions"), "and the drawer has none: {:?}", names(&seen));
    assert_eq!(seen["tabs-list"], list, "the button that puts the drawer away stands where the bar's button stood");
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
