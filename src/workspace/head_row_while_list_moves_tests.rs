//! The name of the first head while the tab list goes away and comes back (`fix461`, his A979h: «когда раскрываешь или скрываешь левый сайдбар - постоянно название открытого окна
//! скачет по дурацки и попадает под иконки светофора и сайдбара»), in a window of GPUI's test platform with motion on and the clock stepped by 20 ms.
//!
//! Three things move when the list goes or comes: the panes slide into the room the list leaves (or out of the room it takes) for `widgets::MOTION` (`sidebar::sway_offset`), the window's own
//! buttons and the pill have their own clocks (`chrome_pill.rs`), and the head of the first card keeps the room of those buttons (`one_row::corner_pad`, `chrome_pill::head_padding`). Every frame of
//! both moves is read, for both values of `chrome_when_list_away`, in a window of 1000 and of 700 points, through each door a person has (the list's button and the palette's line), and the
//! name of the first head, `pane-head-name-N`, must hold two facts in each of them:
//!   - it begins clear of what stands at its left: the window's own buttons, the pill's capsules and the way back for the list (`chrome-pill-lights`, `chrome-pill-buttons`, `side-show`);
//!   - it does not jump: no frame moves it more than the greater of 24 points and 30% of its whole way (`bound`).
//!
//! Why the second is not a flat 24: the list's own curve (`widgets::settle_in_out`) covers 24.4% of its way in its steepest frame of 20 ms, so a name that goes the 100 points that it has
//! to go, as smoothly as a name can, moves 25 points in that frame. The jump that was measured on `main` (+139 points in the first frame, -139 in the way back, the room of the buttons being
//! the end's from the first frame while the card was still drawn where it had been) is more than a whole way in one frame, and the name stood under the window's buttons for four frames.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::spots;
use super::*;
use crate::config::{ChromeWhenListAway, TabsLayout};
use crate::palette::Choice;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

/// The pane of the first tab: its head is the one at the top left of the window, wherever the list is.
const FIRST: PaneId = 100;

/// How far apart two frames are, in milliseconds, and how many of them are read after a door: `widgets::MOTION` is 200 ms, and the timer that lets the list go ends 40 ms after it.
const FRAME: u64 = 20;
const FRAMES: u64 = 14;

/// A place in the strip at the top left corner, where the pointer brings the pill.
const IN_THE_STRIP: (f32, f32) = (40.0, 20.0);

/// How many presses a press is on a place that drags the window (a bar's button is one): a plain one asks GPUI's test window to move, which it cannot do.
const ON_A_DRAG_PLACE: usize = 2;

/// How far the name may move between two frames and still not be a jump, in points, for a way that is short; and, for a long one, the share of the way that one frame may cover.
const JUMP: f32 = 24.0;
const SHARE: f32 = 0.30;

/// The window lock of a test of this file, and the pin of the motion clock (as `chrome_pill_tests::Held`): the process's flag for motion is put back when the test ends, well or not, and the
/// clock of the widgets moves only by `pass` and `settle`, so how fast the machine is changes nothing.
struct Held {
    _lock: crate::probe::WindowGuard,
    _clock: crate::widgets::TestStepClockGuard,
}

impl Drop for Held {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

type Scene = (Held, AnyWindowHandle, Entity<Workspace>);

/// A window `width` points wide with the tabs in a list that is shown, the key as `way` says, and two tabs.
fn open(cx: &mut TestAppContext, width: f32, way: ChromeWhenListAway) -> Scene {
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
                ws.config.tabs = TabsLayout::Vertical;
                ws.config.chrome_when_list_away = Some(way);
                tab_of(&mut ws, &[FIRST], "tab 0", window, cx);
                tab_of(&mut ws, &[300], "tab 1", window, cx);
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    // The window is in front and the front pane has the keyboard, as in a real window.
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
    })
    .expect("the window is open");
    motion(cx, false);
    settle(cx);
    draw(cx, handle);
    (guard, handle, view)
}

/// Time passes for what eases in, and what was asked away from the window comes back.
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

/// `ms` pass (of the executor's clock and of the widgets', so that what was set to wake up wakes) and the window is drawn once, as a person's screen is while they wait.
fn pass(cx: &mut TestAppContext, handle: AnyWindowHandle, ms: u64) {
    let time = Duration::from_millis(ms);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    draw(cx, handle);
}

/// What the system says about motion, as the window is told it (the flag is the process's: a test that turns it holds the window lock).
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

/// Events through the window's real input path, and a frame after them.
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
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    send(cx, handle, vec![PlatformInput::MouseMove(MouseMoveEvent { position: here(x, y), pressed_button: None, modifiers: Modifiers::none() })]);
}

/// A press and a lift of the left button at (`x`, `y`), `clicks` of them in a row.
fn press_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32), clicks: usize) {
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

/// Every control that a frame drew, with where it is (left, top, width, height), to whole points.
fn names(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    spots(cx, handle, "")
}

/// A press on the control that a frame drew under this name.
fn press_named(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let seen = names(cx, handle);
    let at = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn; seen: {:?}", seen.keys().collect::<Vec<_>>()));
    press_at(cx, handle, at, ON_A_DRAG_PLACE);
}

fn read<R>(cx: &mut TestAppContext, workspace: &Entity<Workspace>, f: impl FnOnce(&Workspace) -> R) -> R {
    cx.update(|cx| f(workspace.read(cx)))
}

/// A door a person has to the list: its own button, or the palette's line. The same door takes it away and brings it back.
#[derive(Clone, Copy, Debug)]
enum Door {
    Button,
    Palette,
}

/// The palette's line is run as the palette runs it, after the palette has said it offers it, and the frame it asks for is drawn: no time passes (the move is at its first frame).
fn run_line(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) {
    let offered = cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(command)));
    assert!(offered, "the palette offers {command:?} in this state");
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.run_command(command, window, cx));
    })
    .expect("the window is open");
    cx.run_until_parked();
    draw(cx, handle);
}

/// What a frame read of the name: where it begins, and how far to the right the things at its left reach.
#[derive(Clone, Debug)]
struct Look {
    /// Milliseconds after the frame of the door; negative before it.
    ms: i64,
    /// Where the name begins, in points from the window's left edge.
    name: f32,
    /// Where the last of the things at its left ends (0 when none is drawn), and which it is.
    clear: f32,
    by: &'static str,
}

/// The name's box and the boxes of what stands at its left, read from the frame that was just drawn. A probe is read to the exact point here (`drawn_of`), not to the whole one that
/// `names` says. The window's own buttons are the system's views, which the test platform has none of: their capsule is where `chrome_shape` says, and it is there while they are asked
/// to be clear (`lights` above nothing).
fn look(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, ms: i64) -> Look {
    let seen = names(cx, handle);
    let exact = |name: &str| crate::probe::drawn_of(name).map(|(x, _, w, ..)| (x, x + w));
    let probe = format!("pane-head-name-{FIRST}");
    let (name, _) = exact(&probe).unwrap_or_else(|| panic!("{probe} is not drawn at {ms} ms; seen: {:?}", seen.keys().collect::<Vec<_>>()));
    let (mut clear, mut by) = (0.0f32, "nothing");
    let mut reach = |edge: f32, what: &'static str| {
        if edge > clear {
            (clear, by) = (edge, what);
        }
    };
    for what in ["chrome-pill-lights", "chrome-pill-buttons", "side-show"] {
        if let Some((_, right)) = exact(what) {
            reach(right, what);
        }
    }
    if read(cx, workspace, |ws| ws.sidebar.chrome.lights()) > 0.0
        && let Some((left, width)) = read(cx, workspace, |ws| ws.chrome_shape().lights)
    {
        reach(left + width, "the window's own buttons");
    }
    Look { ms, name, clear, by }
}

/// The frame of the door and the `FRAMES` after it, a frame every `FRAME` ms.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> Vec<Look> {
    let mut looks = vec![look(cx, handle, workspace, 0)];
    for k in 1..=FRAMES {
        pass(cx, handle, FRAME);
        looks.push(look(cx, handle, workspace, (k * FRAME) as i64));
    }
    looks
}

/// The most that one frame may move the name in this move: the greater of `JUMP` points and `SHARE` of the way between the place it rests at before the door and the place it rests at after.
fn bound(run: &[Look]) -> f32 {
    let way = (run[run.len() - 1].name - run[0].name).abs();
    JUMP.max(SHARE * way)
}

/// What is wrong with a move: `run` is the frame before the door, the frames after it and the frame when all is still. Each line says where.
fn broken(what: &str, run: &[Look]) -> Vec<String> {
    let mut found = Vec::new();
    for look in run {
        if look.name + 1.0 < look.clear {
            found.push(format!("{what}, {} ms: the name begins at {:.1}, under {} (which reach {:.1})", look.ms, look.name, look.by, look.clear));
        }
    }
    let most = bound(run);
    for pair in run.windows(2) {
        let step = pair[1].name - pair[0].name;
        if step.abs() > most {
            found.push(format!("{what}, {} ms to {} ms: the name jumps {step:+.1} points (more than {most:.1}), from {:.1} to {:.1}", pair[0].ms, pair[1].ms, pair[0].name, pair[1].name));
        }
    }
    found
}

/// The numbers of a move: its largest step, what one step may be, and the least room between the name and what stands at its left (infinite where nothing does).
struct Numbers {
    step: f32,
    bound: f32,
    gap: f32,
}

fn numbers(run: &[Look]) -> Numbers {
    let step = run.windows(2).map(|pair| (pair[1].name - pair[0].name).abs()).fold(0.0, f32::max);
    let gap = run.iter().filter(|look| look.clear > 0.0).map(|look| look.name - look.clear).fold(f32::INFINITY, f32::min);
    Numbers { step, bound: bound(run), gap }
}

/// One move, read: the list is taken (or brought back) through `door` and every frame of it is looked at.
fn moved(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, what: &str, door: impl FnOnce(&mut TestAppContext)) -> (Vec<String>, String, Numbers) {
    let before = look(cx, handle, workspace, -(FRAME as i64));
    door(cx);
    let mut run = vec![before];
    run.extend(frames(cx, handle, workspace));
    settle(cx);
    run.push(look(cx, handle, workspace, 600 + (FRAMES * FRAME) as i64));
    let series: Vec<String> = run.iter().map(|look| format!("{:.0}", look.name)).collect();
    (broken(what, &run), format!("{what}: the name at {}", series.join(" ")), numbers(&run))
}

/// The list goes away and comes back in a window of each width, by each door, and every frame of both moves is read.
fn walk(cx: &mut TestAppContext, way: ChromeWhenListAway) {
    let (label, hovers) = match way {
        ChromeWhenListAway::Hover => ("hover", true),
        _ => ("always", false),
    };
    let mut found = Vec::new();
    let mut traces = Vec::new();
    let (mut step, mut allowed, mut gap) = (0.0f32, 0.0f32, f32::INFINITY);
    for width in [1000.0f32, 700.0] {
        for door in [Door::Button, Door::Palette] {
            let (_guard, handle, workspace) = open(cx, width, way);
            assert!(motion(cx, true), "motion is on");
            let at = |move_: &str| format!("{label}, {width} points, by the {door:?}, the list {move_}");
            let (away, trace, numbers) = moved(cx, handle, &workspace, &at("goes"), |cx| match door {
                Door::Button => press_named(cx, handle, "side-hide"),
                Door::Palette => run_line(cx, handle, &workspace, Command::HideTabList),
            });
            found.extend(away);
            traces.push(trace);
            let mut all = vec![numbers];
            let (back, trace, numbers) = moved(cx, handle, &workspace, &at("comes back"), |cx| match door {
                Door::Palette => run_line(cx, handle, &workspace, Command::ShowTabList),
                Door::Button => {
                    if hovers {
                        // The way back is the pill's: it comes with the pointer in the strip, and is pressed when it is whole.
                        point_at(cx, handle, IN_THE_STRIP);
                        pass(cx, handle, 400);
                    }
                    press_named(cx, handle, "side-show");
                }
            });
            found.extend(back);
            traces.push(trace);
            all.push(numbers);
            for numbers in all {
                if numbers.step > step {
                    (step, allowed) = (numbers.step, numbers.bound);
                }
                gap = gap.min(numbers.gap);
            }
        }
    }
    eprintln!("{label}: the largest step is {step:.1} points where {allowed:.1} are allowed, and the least gap to the buttons is {gap:.1} points");
    assert!(found.is_empty(), "{} faults:\n{}\n\n{}", found.len(), found.join("\n"), traces.join("\n"));
}

#[gpui_kit::test]
fn the_name_of_the_first_head_never_stands_under_the_buttons_or_jumps_while_the_list_moves_with_the_buttons_on_hover(cx: &mut TestAppContext) {
    walk(cx, ChromeWhenListAway::Hover);
}

#[gpui_kit::test]
fn the_name_of_the_first_head_never_stands_under_the_buttons_or_jumps_while_the_list_moves_with_the_buttons_always_drawn(cx: &mut TestAppContext) {
    walk(cx, ChromeWhenListAway::Always);
}
