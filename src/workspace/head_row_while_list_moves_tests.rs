//! The name of the first head while the tab list goes away and comes back (`fix461`, his A979h: «когда раскрываешь или скрываешь левый сайдбар - постоянно название открытого окна
//! скачет по дурацки и попадает под иконки светофора и сайдбара»), in a window of GPUI's test platform with motion on and the clock stepped by 20 ms.
//!
//! Three things move when the list goes or comes: the panes slide into the room the list leaves (or out of the room it takes) for `widgets::MOTION` (`sidebar::sway_offset`), the window's own
//! buttons and the pill have their own clocks (`chrome_pill.rs`), and the head of the first card keeps the room of those buttons (`one_row::corner_pad`, `chrome_pill::head_padding`). Every frame of
//! both moves is read, for both values of `chrome_when_list_away`, in a window of 1000 and of 700 points, through each door a person has (the list's button and the palette's line), and the
//! name of the first head, `pane-head-name-N`, must hold four facts in each of them (the last two are b2367 and b2366, and the walks are made again with the panel of the Sessions open):
//!   - it begins clear of what stands at its left: the window's own buttons, the pill's capsules and the way back for the list (`chrome-pill-lights`, `chrome-pill-buttons`, `side-show`) and,
//!     while the list is drawn, its own button that puts it away (`side-hide`, at the left of its head);
//!   - it does not jump: no frame moves it more than the greater of 24 points and 30% of its whole way (`bound`);
//!   - the frame of the door itself leaves it, and its card, where the frame before drew them (`door_step`: the card is laid where the move ends and drawn where it was, by the difference of
//!     the two places at which the panes begin, which is not the list's width: the panes begin the gutter of 8 from the window's edge where no list is, and after the panel of the Sessions);
//!   - the card slides and the room of the corner that its head keeps eases on ONE curve: the same share of each is done in every frame (`curve_gap`).
//!
//! Why the second is not a flat 24: the list's own curve (`widgets::list_way`, 300 ms) covers 28.2% of its way in its steepest frame of 20 ms (it was 24.4% on the 200 ms curve that goes slowly
//! at both ends, before his A1044a-b), so a name that goes the 100 points that it has to go, as smoothly as a name can, moves 28 points in that frame. The jump that was measured on `main` (+139 points in the first frame, -139 in the way back, the room of the buttons being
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

/// How far apart two frames are, in milliseconds, and how many of them are read after a door: `widgets::MOTION` is 300 ms (it was 200 before his A1044a-b, and 14 frames were read), and the
/// timer that lets the list go ends 40 ms after it.
const FRAME: u64 = 20;
const FRAMES: u64 = 17;

/// A place in the strip at the top left corner, where the pointer brings the pill.
const IN_THE_STRIP: (f32, f32) = (40.0, 20.0);

/// How many presses a press is on a place that drags the window (a bar's button is one): a plain one asks GPUI's test window to move, which it cannot do.
const ON_A_DRAG_PLACE: usize = 2;

/// How far the name may move between two frames and still not be a jump, in points, for a way that is short; and, for a long one, the share of the way that one frame may cover.
const JUMP: f32 = 24.0;
const SHARE: f32 = 0.30;

/// How far the card and the name may be from where the frame before drew them, in the frame of the door itself, in points: a point is the rounding of a probe.
const DOOR_STEP: f32 = 1.0;

/// How far apart, in shares of their ways, the slide of the card and the ease of the room that its head keeps for the corner may be in one frame: one curve on one clock.
const ONE_CURVE: f32 = 0.03;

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

/// A window `width` points wide with the tabs in a list that is shown, the key as `way` says, and two tabs; with `panel` the panel of the Sessions is open as well (it is drawn at the left of
/// the panes while the list is away and not while the list is shown, its sessions being the list's own group: `Workspace::sessions_in_list`).
fn open(cx: &mut TestAppContext, width: f32, way: ChromeWhenListAway, panel: bool) -> Scene {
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
                ws.files.sessions.open = panel;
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

/// What a frame read of the first head: where its name and its card begin, and how far to the right the things at the name's left reach.
#[derive(Clone, Debug)]
struct Look {
    /// Milliseconds after the frame of the door; negative before it.
    ms: i64,
    /// Where the name begins, in points from the window's left edge.
    name: f32,
    /// Where the head of the card begins (`pane-head-N`, one point in from the card's border). The panes slide as one body, so this is the slide.
    card: f32,
    /// Where the last of the things at its left ends (0 when none is drawn), and which it is.
    clear: f32,
    by: &'static str,
    /// The list's own buttons while the list is drawn: where the one that puts it away ends (0 when it is not drawn, it stands at the left of the head where the window's buttons are)
    /// and where the search begins and ends (at the far end of the head).
    hide_right: f32,
    search: Option<(f32, f32)>,
}

/// The name's box and the boxes of what stands at its left, read from the frame that was just drawn. A probe is read to the exact point here (`drawn_of`), not to the whole one that
/// `names` says. The window's own buttons are the system's views, which the test platform has none of: their capsule is where `chrome_shape` says, and it is there while they are asked
/// to be clear (`lights` above nothing).
fn look(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, ms: i64) -> Look {
    let seen = names(cx, handle);
    let exact = |name: &str| crate::probe::drawn_of(name).map(|(x, _, w, ..)| (x, x + w));
    let probe = format!("pane-head-name-{FIRST}");
    let (name, _) = exact(&probe).unwrap_or_else(|| panic!("{probe} is not drawn at {ms} ms; seen: {:?}", seen.keys().collect::<Vec<_>>()));
    let card = exact(&format!("pane-head-{FIRST}")).map_or(name, |(left, _)| left);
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
    let hide_right = if keeps_clear_of_the_lists_button(cx, workspace) { exact("side-hide").map_or(0.0, |(_, right)| right) } else { 0.0 };
    Look { ms, name, card, clear, by, hide_right, search: exact("side-search") }
}

/// Whether the name of the first head is held clear of the list's own button (`side-hide`, which stands in the list's head where the window's lights are: `left_room_for`). It is where the
/// buttons are always drawn (the corner's room is the list's) and where the pill has a capsule for the lights, which only a Mac's window draws (`chrome_shape().lights`). Where the pill has
/// none (Windows, Linux) its room ends before the list's button does, and the name rests at the pill's right edge and its clearance (`chrome_pill::head_padding`): a place that the button,
/// which is still going out in the last frames of the glide, reaches. It is the host's fact and not a jump (the step is within `bound`, and the pill's own capsules are still kept clear of: `clear`).
fn keeps_clear_of_the_lists_button(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.config.chrome_when_list_away != Some(ChromeWhenListAway::Hover) || ws.chrome_shape().lights.is_some())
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

/// How far the door's own frame (the second of `run`, the first is the one before it) is from the frame before it, for the card and for the name: nothing stands in front of the
/// person but what they had seen a moment ago, so both are where they were drawn. The panes are laid where the move ends from that frame and drawn where they were, the slide
/// being the difference between the two edges at which the panes begin (`Sway`), and the room of the corner is carried from what the head drew (`RoomEase`).
fn door_step(run: &[Look]) -> f32 {
    match run {
        [before, first, ..] => (first.card - before.card).abs().max((first.name - before.name).abs()),
        _ => 0.0,
    }
}

/// How far, in shares of its whole way, the room that the head keeps for the corner is from the card in each frame: the card slides and the room eases on ONE curve
/// (`widgets::list_way`, one clock), so at any frame the same part of each is done. The largest difference, and the frame it is in; none for a move in which the card or the
/// room goes less than `JUMP` points (a share of a short way is a share of the rounding of a probe).
fn curve_gap(run: &[Look]) -> Option<(f32, i64)> {
    let [_, start, middle @ .., end] = run else { return None };
    let (card_way, room_way) = (end.card - start.card, (end.name - end.card) - (start.name - start.card));
    if card_way.abs() <= JUMP || room_way.abs() <= JUMP {
        return None;
    }
    middle
        .iter()
        .map(|look| {
            let (by_card, by_room) = ((look.card - start.card) / card_way, ((look.name - look.card) - (start.name - start.card)) / room_way);
            ((by_card - by_room).abs(), look.ms)
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
}

/// What is wrong with a move: `run` is the frame before the door, the frames after it and the frame when all is still. Each line says where.
fn broken(what: &str, run: &[Look]) -> Vec<String> {
    let mut found = Vec::new();
    for look in run {
        if look.name + 1.0 < look.clear {
            found.push(format!("{what}, {} ms: the name begins at {:.1}, under {} (which reach {:.1})", look.ms, look.name, look.by, look.clear));
        }
        // The list's button that puts it away stands at the left of its head, where the window's buttons are: a name that begins before its right edge is under it.
        if look.name + 1.0 < look.hide_right {
            found.push(format!("{what}, {} ms: the name begins at {:.1}, under the list's own button (which reaches {:.1})", look.ms, look.name, look.hide_right));
        }
    }
    let most = bound(run);
    for pair in run.windows(2) {
        let step = pair[1].name - pair[0].name;
        if step.abs() > most {
            found.push(format!("{what}, {} ms to {} ms: the name jumps {step:+.1} points (more than {most:.1}), from {:.1} to {:.1}", pair[0].ms, pair[1].ms, pair[0].name, pair[1].name));
        }
    }
    if door_step(run) > DOOR_STEP {
        let (before, first) = (&run[0], &run[1]);
        found.push(format!(
            "{what}, the door's frame: the card is drawn at {:.1} where it was at {:.1}, the name at {:.1} where it was at {:.1} (a step of {:+.1} and {:+.1}, more than {DOOR_STEP})",
            first.card,
            before.card,
            first.name,
            before.name,
            first.card - before.card,
            first.name - before.name
        ));
    }
    if let Some((gap, at)) = curve_gap(run)
        && gap > ONE_CURVE
    {
        found.push(format!("{what}, {at} ms: the card and the room of the corner are not at the same share of their way: they are {:.0} per cent of it apart (more than {:.0})", gap * 100.0, ONE_CURVE * 100.0));
    }
    found
}

/// The numbers of a move: its largest step, what one step may be, the least room between the name and what stands at its left (infinite where nothing does), the door's own step, the
/// largest gap between the card's share of its way and the room's, and in how many frames the name begins under the search at the end of the list's head.
struct Numbers {
    step: f32,
    bound: f32,
    gap: f32,
    door: f32,
    curve: f32,
    under_search: usize,
}

fn numbers(run: &[Look]) -> Numbers {
    let step = run.windows(2).map(|pair| (pair[1].name - pair[0].name).abs()).fold(0.0, f32::max);
    let gap = run.iter().filter(|look| look.clear > 0.0).map(|look| look.name - look.clear).fold(f32::INFINITY, f32::min);
    let under_search = run.iter().filter(|look| look.search.is_some_and(|(left, right)| look.name > left && look.name < right)).count();
    Numbers { step, bound: bound(run), gap, door: door_step(run), curve: curve_gap(run).map_or(0.0, |(gap, _)| gap), under_search }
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
    let cards: Vec<String> = run.iter().map(|look| format!("{:.0}", look.card)).collect();
    (broken(what, &run), format!("{what}: the name at {}, the card at {}", series.join(" "), cards.join(" ")), numbers(&run))
}

/// The list goes away and comes back in a window of each width, by each door, and every frame of both moves is read. With `panel` the panel of the Sessions is open: it stands at the
/// left of the panes while the list is away and is not drawn while the list is, its sessions being the list's own group (`Workspace::sessions_in_list`), so the first card begins
/// somewhere else in each of the two states, and the slide is between those places.
fn walk(cx: &mut TestAppContext, way: ChromeWhenListAway, panel: bool) {
    let (label, hovers) = match way {
        ChromeWhenListAway::Hover => ("hover", true),
        _ => ("always", false),
    };
    let label = if panel { format!("{label}, the Sessions open") } else { label.to_string() };
    let mut found = Vec::new();
    let mut traces = Vec::new();
    let (mut step, mut allowed, mut gap) = (0.0f32, 0.0f32, f32::INFINITY);
    let (mut door, mut curve, mut under_search) = (0.0f32, 0.0f32, 0usize);
    for width in [1000.0f32, 700.0] {
        for door_by in [Door::Button, Door::Palette] {
            let (_guard, handle, workspace) = open(cx, width, way, panel);
            assert!(motion(cx, true), "motion is on");
            let at = |move_: &str| format!("{label}, {width} points, by the {door_by:?}, the list {move_}");
            let (away, trace, numbers) = moved(cx, handle, &workspace, &at("goes"), |cx| match door_by {
                Door::Button => {
                    if hovers {
                        // MENDED to the new fact (b3172, his A1065a, rule 8): the title row of a shown list is hidden at rest on hover too; it comes with the pointer in the strip, and its button
                        // is pressed when the row is whole.
                        point_at(cx, handle, IN_THE_STRIP);
                        pass(cx, handle, 400);
                    }
                    press_named(cx, handle, "side-hide");
                }
                Door::Palette => run_line(cx, handle, &workspace, Command::HideTabList),
            });
            found.extend(away);
            traces.push(trace);
            let mut all = vec![numbers];
            let (back, trace, numbers) = moved(cx, handle, &workspace, &at("comes back"), |cx| match door_by {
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
                door = door.max(numbers.door);
                curve = curve.max(numbers.curve);
                under_search = under_search.max(numbers.under_search);
            }
        }
    }
    eprintln!(
        "{label}: the largest step is {step:.1} points where {allowed:.1} are allowed, the least gap to the buttons is {gap:.1} points, the door's frame steps {door:.1}, the card and the room are {:.1} per cent of their way apart at most, and the name begins under the search in {under_search} frames at most",
        curve * 100.0
    );
    assert!(found.is_empty(), "{} faults:\n{}\n\n{}", found.len(), found.join("\n"), traces.join("\n"));
}

#[gpui_kit::test]
fn the_name_of_the_first_head_never_stands_under_the_buttons_or_jumps_while_the_list_moves_with_the_buttons_on_hover(cx: &mut TestAppContext) {
    walk(cx, ChromeWhenListAway::Hover, false);
}

#[gpui_kit::test]
fn the_name_of_the_first_head_never_stands_under_the_buttons_or_jumps_while_the_list_moves_with_the_buttons_always_drawn(cx: &mut TestAppContext) {
    walk(cx, ChromeWhenListAway::Always, false);
}

/// The Sessions open (b2366, the test that `fix461` left out: its first try stood the panel beside the list, which is not drawn there): the first card begins at the list's edge while the
/// list stands and after the panel when it is away, and it was drawn from the other state's place by the width of the list, `from the gutter` too much or too little.
#[gpui_kit::test]
fn the_first_head_keeps_its_place_in_the_frame_of_the_door_and_slides_on_the_one_curve_with_the_sessions_open_on_hover(cx: &mut TestAppContext) {
    walk(cx, ChromeWhenListAway::Hover, true);
}

#[gpui_kit::test]
fn the_first_head_keeps_its_place_in_the_frame_of_the_door_and_slides_on_the_one_curve_with_the_sessions_open_and_the_buttons_always_drawn(cx: &mut TestAppContext) {
    walk(cx, ChromeWhenListAway::Always, true);
}

/// A door pressed while the list is still on its way (the second of two quick presses of the button) begins its slide from where the first one had brought the card: the card and the name
/// are where they were drawn in the frame before it.
#[gpui_kit::test]
fn a_door_pressed_while_the_list_is_on_its_way_leaves_the_card_and_the_name_where_they_are_drawn(cx: &mut TestAppContext) {
    for panel in [false, true] {
        let (_guard, handle, workspace) = open(cx, 1000.0, ChromeWhenListAway::Always, panel);
        assert!(motion(cx, true), "motion is on");
        run_line(cx, handle, &workspace, Command::HideTabList);
        for _ in 0..5 {
            pass(cx, handle, FRAME);
        }
        let before = look(cx, handle, &workspace, 100);
        run_line(cx, handle, &workspace, Command::ShowTabList);
        let first = look(cx, handle, &workspace, 100);
        assert!(
            (first.card - before.card).abs() <= DOOR_STEP && (first.name - before.name).abs() <= DOOR_STEP,
            "the Sessions open: {panel}: the second door's frame draws the card at {:.1} and the name at {:.1}, where the frame before drew them at {:.1} and {:.1}",
            first.card,
            first.name,
            before.card,
            before.name
        );
    }
}
