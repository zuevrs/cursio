//! A pane that floats is drawn once, whatever the width (`float::frame::layout_holds_the_floats`).
//!
//! A tab too narrow for floats has them docked in its layout (`Floats::docked_tree`), and the layout goes by the room the panes END with. The float layer goes by the room of THIS
//! frame, which is wider while a list that came is still on its slide, so for that while a floating pane was a tile and a float at once: one Thread in two places in one frame. The
//! strip of its messages (`history_rail`) found one room and then the other, told itself each time, and every frame asked for the next. On a clock that does not move (the model
//! walk's, seed 5, step 57) the window drew for ever; on a person's clock the slide ends within `widgets::MOTION` and what they saw was a few frames with a card under a card.
//!
//! The window here is 700 points wide with the tab list shown, so the panes keep 452 points, under the 520 that a float needs. The list is taken away and, its slide over, brought back
//! with no time passing after (the new slide is on, and holds the panes at the wide room), and the Thread pops out. What is read: the frames that the pop out costs are few (they are counted, and
//! the root of the window draws nothing once they pass a bound, so a loop is a red test and not a standing one), no frame of a float is drawn over the tiles that hold it, no pane is
//! drawn at two places in one frame, and a window that has drawn what it was told draws no more. The other way is read too: with the list away and the room wide, the pane is a float
//! again and no tile holds it.

use super::door_tests::{quiet_workspace, tab_of};
use super::float::model::NARROW;
use super::popover_kit::spots;
use super::*;
use crate::chat::Event;
use crate::config::TabsLayout;
use crate::testkit::steps::{motion, settle};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::Cell;
use std::rc::Rc;

/// A folder that need not exist: nothing here goes back to a session.
const ROOT: &str = "/tmp/float-docked-once-window-tests";

/// The pane that is a Thread and floats, and the one that stays in the split under it.
const THREAD: PaneId = 7;
const OTHER: PaneId = 8;

/// What the pop out may cost in frames: the command's own, and the few that what it set going asks for. A window that asks for a frame at each frame draws this many in a blink.
const FRAMES_AT_MOST: u32 = 12;

/// Where the root of the window stops drawing the workspace while a command is watched: far over what a command costs, so that a loop is counted and then let go of.
const STOPPED_AT: u32 = 200;

/// The window lock of a test of this file, and the pin of the motion clock, which moves only by `settle` and `advance_clock`: how fast the machine is changes nothing. The process's flag
/// for motion is put back when the test ends, well or not.
struct Held {
    _lock: crate::probe::WindowGuard,
    _clock: crate::widgets::TestStepClockGuard,
}

impl Drop for Held {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

/// How many frames the window was drawn in since the count was last set to nought, and where the root stops drawing the workspace.
struct Frames {
    drawn: Cell<u32>,
    stop_at: Cell<u32>,
}

impl Frames {
    /// The count begins again, and a window that is drawn more than `stop_at` times from now draws nothing: a window that asks for a frame at each frame comes back from the command
    /// that began it, and the test can say how many frames that was.
    fn watch(&self, stop_at: u32) {
        self.drawn.set(0);
        self.stop_at.set(stop_at);
    }

    /// The frames since `watch`, and the window is let to draw as it likes again.
    fn end(&self) -> u32 {
        self.stop_at.set(u32::MAX);
        self.drawn.get()
    }
}

/// The root of the window: it draws the workspace and counts the frames that it was asked for.
struct Counted {
    workspace: Entity<Workspace>,
    frames: Rc<Frames>,
}

impl Render for Counted {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.frames.drawn.set(self.frames.drawn.get() + 1);
        if self.frames.drawn.get() > self.frames.stop_at.get() {
            return div().size_full().into_any_element();
        }
        div().size_full().child(self.workspace.clone()).into_any_element()
    }
}

type Scene = (Held, AnyWindowHandle, Entity<Workspace>, Rc<Frames>);

/// A window 700 points wide, the tab list shown at its left, one tab of two panes: a Thread with nothing said in it, and a shell. Drawn, with the time that the panels need to come in.
fn open(cx: &mut TestAppContext) -> Scene {
    let held = Held { _clock: crate::widgets::step_clock_in_test(), _lock: crate::probe::lock_window() };
    let frames = Rc::new(Frames { drawn: Cell::new(0), stop_at: Cell::new(u32::MAX) });
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(700.0), gpui_kit::px(520.0)),
        ))),
        ..Default::default()
    };
    let counted = frames.clone();
    let (handle, root) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, move |window, cx| {
            let workspace = cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = TabsLayout::Vertical;
                tab_of(&mut ws, &[THREAD, OTHER], "tab", window, cx);
                ws.active = 0;
                ws
            });
            cx.new(|_| Counted { workspace, frames: counted })
        })
        .expect("a window")
    });
    let workspace = cx.update(|cx| root.read(cx).workspace.clone());
    // The pane becomes a Thread as the window learns it: the terminal says who it is, and the window makes the view of it.
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: ROOT.into(), ready: true, session: Some("sess".into()) }], cx);
        });
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    assert!(motion(cx, true), "motion is on");
    settle(cx, handle);
    (held, handle, workspace, frames)
}

fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A line of the palette is run, and the frame that it asks for is drawn: no time passes.
fn command(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
    cx.run_until_parked();
    draw(cx, handle);
}

/// The Thread pops out of the split with the keyboard in it, and the window draws what that asks for.
fn pop_out(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            ws.tabs[0].focused = THREAD;
            assert!(ws.pop_out(THREAD, window, cx), "the Thread pops out");
        });
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// Whether the layout of the frame that was drawn last has the pane as a tile, and the room that the float layer was given in it.
fn tiled_and_room(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (bool, f32) {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.layout.rect_of(THREAD).is_some(), ws.pane_room.get().w)
    })
}

#[gpui_kit::test]
fn a_thread_that_floats_while_the_list_slides_in_is_drawn_once_and_the_window_comes_to_rest(cx: &mut TestAppContext) {
    let (_held, handle, workspace, frames) = open(cx);
    // The list is taken away and, its slide over, brought back with no time passing: it is on its slide, and the room of the frame is the wide one while the panes END at 452 points.
    command(cx, handle, &workspace, Command::HideTabList);
    settle(cx, handle);
    command(cx, handle, &workspace, Command::ShowTabList);
    assert!(cx.update(|cx| workspace.read(cx).panes_are_sliding()), "the list is on its slide");

    frames.watch(STOPPED_AT);
    pop_out(cx, handle, &workspace);
    draw(cx, handle);
    let drawn = frames.end();
    eprintln!("float_docked_once: the pop out cost {drawn} frames");
    assert!(
        drawn <= FRAMES_AT_MOST,
        "the pop out drew {drawn} frames and the root stopped drawing: a pane that was a tile and a float in one frame had its strip measure two rooms in turn, and every frame asked for the next"
    );

    // The window is in the state of the fault: the layout docked the floating pane, and the room that the float layer goes by is wide.
    let (tiled, room) = tiled_and_room(cx, &workspace);
    assert!(tiled, "the layout docks the floating pane, as the panes end narrower than a float needs");
    assert!(room >= NARROW, "and the room of the frame, which the float layer goes by, is the wide one of the slide: {room} points");

    // Nothing more is asked for: what was told is drawn.
    let before = frames.drawn.get();
    cx.run_until_parked();
    assert_eq!(frames.drawn.get(), before, "a window that has drawn what it was told draws no more");

    // The pane is a tile and not a float over its own tile.
    let floats = spots(cx, handle, "float-");
    assert!(floats.is_empty(), "no frame of a float is drawn over the tiles that hold the pane: {:?}", floats.keys().collect::<Vec<_>>());
    crate::probe::start_counting_places();
    draw(cx, handle);
    let twice: Vec<String> =
        crate::probe::names_at_two_places().into_iter().filter(|line| line.starts_with("pane-body-") || line.starts_with("chat-field")).collect();
    assert!(twice.is_empty(), "no pane is drawn at two places in one frame: {twice:?}");
}

#[gpui_kit::test]
fn a_float_is_a_float_again_when_the_room_is_wide_and_a_tile_when_it_is_not(cx: &mut TestAppContext) {
    let (_held, handle, workspace, _frames) = open(cx);
    // Mended to the new fact: a tab that is too narrow takes no new float (`float::narrow_refusal`), so the Thread pops out while the list is away and the room is wide, and the list is brought
    // back after it. What the test is about, the float that a narrow room docks and a wide room gives back, is as it was.
    command(cx, handle, &workspace, Command::HideTabList);
    settle(cx, handle);
    pop_out(cx, handle, &workspace);
    settle(cx, handle);
    // The list shown again, the panes narrow: the float is docked, and nothing is drawn as a float.
    command(cx, handle, &workspace, Command::ShowTabList);
    settle(cx, handle);
    let (tiled, _) = tiled_and_room(cx, &workspace);
    assert!(tiled, "with the list shown the layout docks the floating pane");
    let floats = spots(cx, handle, "float-");
    assert!(floats.is_empty(), "and no frame of a float is drawn: {:?}", floats.keys().collect::<Vec<_>>());

    // The list away and the slide over: the room is wide, no tile holds the pane, and its frame is drawn.
    command(cx, handle, &workspace, Command::HideTabList);
    settle(cx, handle);
    let (tiled, room) = tiled_and_room(cx, &workspace);
    assert!(room >= NARROW, "the room is wide with the list away: {room} points");
    assert!(!tiled, "no tile holds the pane when the room is wide");
    let floats = spots(cx, handle, "float-");
    assert!(floats.keys().any(|name| name == &format!("float-{THREAD}")), "the pane's frame is drawn as a float: {:?}", floats.keys().collect::<Vec<_>>());
}
