//! The swipe that puts the list of the vertical tabs away and brings it back (`sidebar_swipe`, build118 t4), in a window of GPUI's test
//! platform. A gesture here is a run of scroll events of a trackpad through the window's real input path (`Window::dispatch_event`), a frame
//! drawn after each, as a screen does it; what the reader makes of the numbers is pinned in `sidebar::swipe::tests`, and this pins what the
//! window does with its answer and the places where it must not listen: the setting that is off, the tabs along the top, a window under
//! 480 points, a program that has the mouse, a sheet over the window, the key that is let go half way.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::spots;
use super::*;
use crate::config::{SidebarSwipe, TabsLayout};
use crate::palette::Choice;
use crate::sidebar as model;
use crate::sidebar::swipe::EDGE;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, Modifiers, PlatformInput, ScrollDelta, ScrollEvent, ScrollSource, TestAppContext, TouchPhase};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window `width` points wide with two tabs, the tabs in the strip or in the list as `layout` says and the gesture as `swipe` says.
fn open(cx: &mut TestAppContext, width: f32, layout: TabsLayout, swipe: SidebarSwipe) -> Scene {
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
                ws.config.sidebar_swipe = swipe;
                for n in 0..2u32 {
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

/// Time passes for what eases in (the column that comes or goes), and what was asked away from the window comes back.
fn settle(cx: &mut TestAppContext) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// The window drawn once.
fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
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

/// What the system says about motion, as the window is told it, and what the widgets then say (`widgets::moves()`). The flag is the
/// process's: a test that turns it holds the window lock (the `Scene`'s guard), and asks again for as long as another window's test turns it back.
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

/// One event of a hand on the trackpad (points across and up or down) at `at`, with ⌥ held or not.
fn event(cx: &mut TestAppContext, handle: AnyWindowHandle, phase: TouchPhase, by: (f32, f32), at: f32, alt: bool, precise: bool) {
    cx.update_window(handle, |_, window, cx| {
        let delta = if precise {
            ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(by.0), gpui_kit::px(by.1)))
        } else {
            ScrollDelta::Lines(gpui_kit::point(by.0, by.1))
        };
        window.dispatch_event(
            PlatformInput::Scroll(ScrollEvent {
                position: gpui_kit::point(gpui_kit::px(at), gpui_kit::px(300.0)),
                delta,
                modifiers: Modifiers { alt, ..Modifiers::none() },
                touch_phase: phase,
                source: ScrollSource::Pointer,
            }),
            cx,
        );
    })
    .expect("the window is open");
}

/// A swipe of `total` points across (and `up` points up or down) in six steps from `at`: the fingers come down, move, and lift, with the
/// window drawn before it and after each event. The window is not given time to ease afterwards (`swipe` does that).
fn gesture(cx: &mut TestAppContext, handle: AnyWindowHandle, at: f32, total: f32, up: f32, alt: bool) {
    draw(cx, handle);
    event(cx, handle, TouchPhase::Started, (0.0, 0.0), at, alt, true);
    draw(cx, handle);
    for _ in 0..6 {
        event(cx, handle, TouchPhase::Moved, (total / 6.0, up / 6.0), at, alt, true);
        draw(cx, handle);
    }
    event(cx, handle, TouchPhase::Ended, (0.0, 0.0), at, alt, true);
    draw(cx, handle);
}

/// A swipe, and time for the window to ease and be drawn again.
fn swipe(cx: &mut TestAppContext, handle: AnyWindowHandle, at: f32, total: f32, alt: bool) {
    gesture(cx, handle, at, total, 0.0, alt);
    settle(cx);
    draw(cx, handle);
}

/// A point over the list (it is 240 points wide at rest) and a point inside the band at the window's left edge.
const OVER_THE_LIST: f32 = 120.0;
const AT_THE_EDGE: f32 = 6.0;

fn away(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).sidebar.away)
}

/// How wide the column is in a window `window` points wide, as the window computes it.
fn column(cx: &mut TestAppContext, workspace: &Entity<Workspace>, window: f32) -> f32 {
    cx.update(|cx| workspace.read(cx).side_width(window))
}

/// The config is told a gesture setting, as `apply_config` is when the shell has saved the pick.
fn set_swipe(cx: &mut TestAppContext, workspace: &Entity<Workspace>, mode: SidebarSwipe) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let config = Config { sidebar_swipe: mode, ..ws.config.clone() };
            ws.apply_config(&config, cx);
        });
    });
    settle(cx);
}

/// The config is told the layout of the tabs.
fn set_layout(cx: &mut TestAppContext, workspace: &Entity<Workspace>, layout: TabsLayout) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let config = Config { tabs: layout, ..ws.config.clone() };
            ws.apply_config(&config, cx);
        });
    });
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

/// A press on the control of this name, as the mouse makes it (a double press, which the test window takes for a click on a place that drags the window).
fn press_named(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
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

/// What the programs in the panes are told, as the screen takes it.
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
fn with_the_gesture_off_a_swipe_is_a_scroll_and_nothing_else(cx: &mut TestAppContext) {
    // Off is what it has always been, and what the file says when it says nothing.
    assert_eq!(Config::default().sidebar_swipe, SidebarSwipe::Off);
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, SidebarSwipe::Off);
    assert_eq!(column(cx, &workspace, 860.0), model::WIDTH);
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert!(!away(cx, &workspace), "the list stays");
    assert_eq!(column(cx, &workspace, 860.0), model::WIDTH);
    // No listener is put up at all while it is off, so the setting costs a window nothing.
    assert!(cx.update(|cx| workspace.update(cx, |ws, cx| ws.swipe_ears(cx).is_none())));
}

#[gpui_kit::test]
fn always_puts_the_list_away_with_a_swipe_left_over_it_and_brings_it_back_from_the_edge(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, SidebarSwipe::Always);
    assert!(cx.update(|cx| workspace.update(cx, |ws, cx| ws.swipe_ears(cx).is_some())), "a listener is put up where there is a list to swipe");
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert!(away(cx, &workspace), "the fingers going left over the list put it away");
    assert_eq!(column(cx, &workspace, 860.0), 0.0, "and the panes have its room");
    // `build130_tab_list_one_list`: a list that is away is not the strip's tabs any more: the bar names the tab in front and its first button, where the
    // head's hide button was, brings the list back (the layout button is the list's own and is not drawn while the list is away).
    assert!(crate::probe::centre("side-show").is_some(), "the bar has the button that brings the list back");
    swipe(cx, handle, AT_THE_EDGE, 150.0, false);
    assert!(!away(cx, &workspace), "the fingers going right from the edge bring it back");
    assert_eq!(column(cx, &workspace, 860.0), model::WIDTH);
    // The file's word for the layout was never touched: nothing went to the shell.
    let picks = listen(cx, &workspace);
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert!(picks.borrow().is_empty(), "{:?}", picks.borrow());
}

#[gpui_kit::test]
fn a_swipe_that_does_not_go_far_enough_or_the_wrong_way_or_not_across_changes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, SidebarSwipe::Always);
    swipe(cx, handle, OVER_THE_LIST, -40.0, false);
    assert!(!away(cx, &workspace), "40 points is a touch, not a swipe");
    swipe(cx, handle, OVER_THE_LIST, 150.0, false);
    assert!(!away(cx, &workspace), "going right over a list that is shown puts nothing away");
    gesture(cx, handle, OVER_THE_LIST, -90.0, 150.0, false);
    settle(cx);
    assert!(!away(cx, &workspace), "going mostly up or down is a scroll of the list of tabs");
    // A wheel with notches is no trackpad: it never swipes, however far it goes.
    event(cx, handle, TouchPhase::Started, (0.0, 0.0), OVER_THE_LIST, false, false);
    for _ in 0..6 {
        event(cx, handle, TouchPhase::Moved, (-40.0, 0.0), OVER_THE_LIST, false, false);
    }
    event(cx, handle, TouchPhase::Ended, (0.0, 0.0), OVER_THE_LIST, false, false);
    draw(cx, handle);
    assert!(!away(cx, &workspace));
    // And the list can still be put away by a swipe after all that.
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert!(away(cx, &workspace));
}

#[gpui_kit::test]
fn a_swipe_that_brings_the_list_back_must_begin_at_the_edge(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, SidebarSwipe::Always);
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert!(away(cx, &workspace));
    swipe(cx, handle, 400.0, 150.0, false);
    assert!(away(cx, &workspace), "in the middle of a pane a swipe is the pane's");
    swipe(cx, handle, EDGE + 1.0, 150.0, false);
    assert!(away(cx, &workspace), "the edge is {EDGE} points of the window");
    swipe(cx, handle, EDGE - 1.0, 150.0, false);
    assert!(!away(cx, &workspace));
}

#[gpui_kit::test]
fn with_option_the_key_must_be_down_from_the_first_touch_to_the_lift(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, SidebarSwipe::WithOption);
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert!(!away(cx, &workspace), "without the key it is not a swipe");
    swipe(cx, handle, OVER_THE_LIST, -150.0, true);
    assert!(away(cx, &workspace), "with it, it is");
    // Let go half way: the gesture is void and nothing comes of what is left of it.
    draw(cx, handle);
    event(cx, handle, TouchPhase::Started, (0.0, 0.0), AT_THE_EDGE, true, true);
    for _ in 0..3 {
        event(cx, handle, TouchPhase::Moved, (30.0, 0.0), AT_THE_EDGE, true, true);
    }
    for _ in 0..3 {
        event(cx, handle, TouchPhase::Moved, (30.0, 0.0), AT_THE_EDGE, false, true);
    }
    event(cx, handle, TouchPhase::Ended, (0.0, 0.0), AT_THE_EDGE, false, true);
    settle(cx);
    draw(cx, handle);
    assert!(away(cx, &workspace), "the key was let go before the lift");
    // Pressed half way: it was not down at the start, so the gesture was never followed.
    draw(cx, handle);
    event(cx, handle, TouchPhase::Started, (0.0, 0.0), AT_THE_EDGE, false, true);
    for _ in 0..6 {
        event(cx, handle, TouchPhase::Moved, (30.0, 0.0), AT_THE_EDGE, true, true);
    }
    event(cx, handle, TouchPhase::Ended, (0.0, 0.0), AT_THE_EDGE, true, true);
    settle(cx);
    draw(cx, handle);
    assert!(away(cx, &workspace), "the key was not down at the first touch");
    swipe(cx, handle, AT_THE_EDGE, 150.0, true);
    assert!(!away(cx, &workspace), "with the key all the way the list is back");
}

#[gpui_kit::test]
fn with_the_tabs_along_the_top_there_is_no_list_to_swipe(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Horizontal, SidebarSwipe::Always);
    assert!(cx.update(|cx| workspace.update(cx, |ws, cx| ws.swipe_ears(cx).is_none())), "no listener where there is no list");
    swipe(cx, handle, AT_THE_EDGE, 150.0, false);
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert!(!away(cx, &workspace));
    assert_eq!(column(cx, &workspace, 860.0), 0.0);
}

#[gpui_kit::test]
fn a_window_under_the_least_that_has_a_column_ignores_the_swipe_and_keeps_its_strip(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 400.0, TabsLayout::Vertical, SidebarSwipe::Always);
    assert_eq!(column(cx, &workspace, 400.0), 0.0, "400 points have no column");
    swipe(cx, handle, AT_THE_EDGE, 150.0, false);
    swipe(cx, handle, 100.0, -150.0, false);
    assert!(!away(cx, &workspace), "nothing is put away that was never there, nothing is remembered");
    // The window is made wide: the list is there, as the setting says, and not hidden by what happened while it was narrow.
    resize_to(cx, handle, 860.0);
    assert_eq!(column(cx, &workspace, 860.0), model::WIDTH);
}

#[gpui_kit::test]
fn a_program_that_has_the_mouse_keeps_the_edge_of_its_pane(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, SidebarSwipe::Always);
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert!(away(cx, &workspace));
    // The pointer is inside the pane at the edge (the pane has a little room round it), where the band is.
    let inside = cx.update(|cx| workspace.read(cx).layout.panes.first().map(|(_, rect)| rect.x + 1.0)).expect("a pane is laid out");
    assert!(inside < EDGE, "the pane begins inside the band: {inside}");
    feed(cx, &workspace, "\x1b[?1000h");
    swipe(cx, handle, inside, 150.0, false);
    assert!(away(cx, &workspace), "vim or tmux with the mouse on asked for the wheel: the pane's");
    feed(cx, &workspace, "\x1b[?1000l");
    swipe(cx, handle, inside, 150.0, false);
    assert!(!away(cx, &workspace), "the program let the mouse go: the edge is the window's again");
}

#[gpui_kit::test]
fn a_program_that_has_the_mouse_does_not_hold_the_list_back_from_going(cx: &mut TestAppContext) {
    // Over the list there is no pane: the mouse of a program in the pane beside it is not the list's business.
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, SidebarSwipe::Always);
    feed(cx, &workspace, "\x1b[?1000h");
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert!(away(cx, &workspace));
}

#[gpui_kit::test]
fn nothing_is_swiped_under_a_sheet_and_it_is_again_when_the_sheet_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, SidebarSwipe::Always);
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.set_update_covered(true, cx)));
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert!(!away(cx, &workspace), "a sheet of the shell is over the window");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.set_update_covered(false, cx)));
    cx.update(|cx| workspace.update(cx, |ws, _| ws.gallery = true));
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert!(!away(cx, &workspace), "the gallery is over the window");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.gallery = false));
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert!(away(cx, &workspace), "the sheet is gone");
}

#[gpui_kit::test]
fn a_sheet_that_comes_between_the_touch_and_the_lift_does_not_cut_the_gesture_in_two(cx: &mut TestAppContext) {
    // The reader judges a gesture by how it began; a sheet that opens while the fingers are down stops the NEXT one from beginning.
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, SidebarSwipe::Always);
    draw(cx, handle);
    event(cx, handle, TouchPhase::Started, (0.0, 0.0), OVER_THE_LIST, false, true);
    event(cx, handle, TouchPhase::Moved, (-90.0, 0.0), OVER_THE_LIST, false, true);
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.set_update_covered(true, cx)));
    event(cx, handle, TouchPhase::Ended, (0.0, 0.0), OVER_THE_LIST, false, true);
    assert!(away(cx, &workspace), "it began over the list with nothing over the window");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.set_update_covered(false, cx)));
}

#[gpui_kit::test]
fn the_width_the_list_was_dragged_to_is_kept_through_a_swipe_and_a_resize(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, SidebarSwipe::Always);
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.sidebar.width = Some(310.0);
        cx.notify();
    }));
    settle(cx);
    assert_eq!(column(cx, &workspace, 1000.0), 310.0);
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert_eq!(column(cx, &workspace, 1000.0), 0.0);
    swipe(cx, handle, AT_THE_EDGE, 150.0, false);
    assert_eq!(column(cx, &workspace, 1000.0), 310.0, "it comes back as wide as it was");
    // A window made narrower takes what the list may have (never more than half) and the chosen width stays in the window's memory, so a
    // window made wide again has the list as wide as it was dragged.
    for (window, drawn) in [(1000.0, 310.0), (560.0, 280.0), (480.0, 240.0), (479.0, 0.0), (700.0, 310.0), (1000.0, 310.0)] {
        resize_to(cx, handle, window);
        assert_eq!(column(cx, &workspace, window), drawn, "{window}");
        assert_eq!(cx.update(|cx| workspace.read(cx).sidebar.width), Some(310.0), "the chosen width is not written by a window made smaller ({window})");
    }
    // The same through a swipe in a window that was made narrow in between.
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    resize_to(cx, handle, 560.0);
    resize_to(cx, handle, 1000.0);
    swipe(cx, handle, AT_THE_EDGE, 150.0, false);
    assert_eq!(column(cx, &workspace, 1000.0), 310.0);
}

#[gpui_kit::test]
fn the_button_brings_a_list_that_a_swipe_put_away_back_before_it_flips_anything(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, SidebarSwipe::Always);
    let picks = listen(cx, &workspace);
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert!(away(cx, &workspace));
    // The way back is the bar's first button while the list is away (`build130_tab_list_one_list`; the layout button was the way back when the
    // strip had the tabs, and the list's head has it again once the list is back).
    press_named(cx, handle, "side-show");
    assert!(!away(cx, &workspace), "the list is back");
    assert_eq!(column(cx, &workspace, 860.0), model::WIDTH);
    assert!(picks.borrow().is_empty(), "the file's word was not changed to bring it back: {:?}", picks.borrow());
    // Mended to the new fact (fix417, his A852, rule 8): the layout button is gone, so the next flip is the palette's (and the View menu's) command, the same handler.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.run_command(Command::HorizontalTabs, window, cx));
    })
    .expect("the window is open");
    assert_eq!(picks.borrow().len(), 1, "the next command is the flip");
    assert!(matches!(picks.borrow()[0], Pick::Tabs(TabsLayout::Horizontal)), "{:?}", picks.borrow());
}

#[gpui_kit::test]
fn the_palette_offers_the_way_back_while_the_list_is_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, SidebarSwipe::Always);
    let (vertical, horizontal) = (Command::VerticalTabs, Command::HorizontalTabs);
    let offered = |cx: &mut TestAppContext, command: Command| {
        cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(command)))
    };
    assert!(!offered(cx, vertical) && offered(cx, horizontal), "the list is shown: the one thing to say is horizontal");
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert!(offered(cx, vertical) && !offered(cx, horizontal), "the list is away: the one thing to say is that it comes back");
    let picks = listen(cx, &workspace);
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.run_command(vertical, window, cx));
    })
    .expect("the window is open");
    settle(cx);
    assert!(!away(cx, &workspace) && picks.borrow().is_empty(), "it came back and nothing was written");
}

#[gpui_kit::test]
fn a_change_of_the_layout_or_the_gesture_lets_go_of_what_was_put_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, SidebarSwipe::Always);
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert!(away(cx, &workspace));
    // The gesture turned off: with it off the only way back would be the button, so the list is back.
    set_swipe(cx, &workspace, SidebarSwipe::Off);
    assert!(!away(cx, &workspace));
    assert_eq!(column(cx, &workspace, 860.0), model::WIDTH);
    set_swipe(cx, &workspace, SidebarSwipe::Always);
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert!(away(cx, &workspace));
    // A new layout starts with the tabs where it puts them.
    set_layout(cx, &workspace, TabsLayout::Horizontal);
    assert!(!away(cx, &workspace));
    set_layout(cx, &workspace, TabsLayout::Vertical);
    assert_eq!(column(cx, &workspace, 860.0), model::WIDTH, "the list is there when the file says vertical");
    // From option to always, an away list stays away: the gesture is still on.
    set_swipe(cx, &workspace, SidebarSwipe::WithOption);
    swipe(cx, handle, OVER_THE_LIST, -150.0, true);
    assert!(away(cx, &workspace));
    set_swipe(cx, &workspace, SidebarSwipe::Always);
    assert!(away(cx, &workspace));
}

#[gpui_kit::test]
fn the_panes_glide_for_a_swipe_as_for_the_button_and_at_once_when_the_system_asks_for_less(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, SidebarSwipe::Always);
    // The motion clock goes on only by what the test says, so that a slow frame is not part of the glide.
    let _clock = crate::widgets::step_clock_in_test();
    let leaving = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).sidebar_leaving());
    if motion(cx, true) {
        gesture(cx, handle, OVER_THE_LIST, -150.0, 0.0, false);
        assert!(away(cx, &workspace));
        assert_eq!(leaving(cx), Some(model::WIDTH), "the column that goes is drawn for its moment, over where it was");
        settle(cx);
        draw(cx, handle);
        assert_eq!(leaving(cx), None, "and it is gone when the moment is over");
        swipe(cx, handle, AT_THE_EDGE, 150.0, false);
    }
    if motion(cx, false) {
        gesture(cx, handle, OVER_THE_LIST, -150.0, 0.0, false);
        assert!(away(cx, &workspace));
        assert_eq!(leaving(cx), None, "for someone who asked for less motion the column is gone in the frame");
    }
    motion(cx, true);
}

#[gpui_kit::test]
fn a_menu_of_a_tab_goes_with_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, SidebarSwipe::Always);
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.sidebar.menu = None;
        cx.notify();
    }));
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    assert!(away(cx, &workspace));
    assert!(cx.update(|cx| workspace.read(cx).sidebar.menu.is_none()), "no menu is left open for a list that is not there");
}

#[gpui_kit::test]
fn the_gesture_is_never_written_to_the_file_by_the_window(cx: &mut TestAppContext) {
    // The window never asks the shell to save anything for a swipe (`WorkspaceEvent::Setting` or `RailPick`): the list that is put away is
    // the window's own memory.
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, SidebarSwipe::Always);
    let all: Rc<RefCell<usize>> = Rc::default();
    let count = all.clone();
    cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if matches!(event, WorkspaceEvent::RailPick(_) | WorkspaceEvent::Setting(_)) {
                *count.borrow_mut() += 1;
            }
        })
        .detach();
    });
    swipe(cx, handle, OVER_THE_LIST, -150.0, false);
    swipe(cx, handle, AT_THE_EDGE, 150.0, false);
    assert_eq!(*all.borrow(), 0);
}
