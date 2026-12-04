//! The fold of the tab list, frame by frame (his A1118, 2026-11-26 14:52: «анимации скрытия и раскрытия сайдбара в светофоре у них не скачет как у нас»), in a window of GPUI's test platform with
//! motion on and the clock stepped by hand, a frame every 16 ms.
//!
//! What a person sees is a series of pictures, so what is read is a series: in every frame of the move, the box of the first pane (as the layout gives it), the box of each control that is drawn
//! (the list's column or its drawer, the first head's name, the list's buttons, the corner's capsules, the first lines of the list), and whether a program in the pane was told another size. The
//! move is ONE move on the list's one curve (`widgets::list_way`, 300 ms): an edge that goes from where it stood to where it ends is, in each frame, the share `list_way(t)` of the way, and an
//! edge that does not move does not move. An edge that is further from that place than a rounding is a jump, and the failure says which element, which edge, in which frame and how far. This is the
//! sequence of what is drawn (logic), never a size or a gap of the window (rule 8): nothing here says how wide, how high or how far apart anything is.
//!
//! What was found, on `main` of 2026-11-26 (the numbers are from these walks, a window of 1000 points, the list 240 wide, in the frame of the door itself, `ms` 0):
//!   - The first pane was laid out where the move ENDS from the door's frame (its box begins at 8 at once going, where the curve has 240, and at 240 coming back, where it has 8) and the whole
//!     layer was drawn shifted by the difference of the two places at which they begin. What was drawn had its left edge on the curve, so the card kept its END width in the first frame and its
//!     right edge went with the shift: the head of the first pane was drawn with its right edge at 1223 in the door's frame going (906 before) and at 442 coming back (991 before), and the
//!     controls that stand at the right end of the head and the panel at the right slid in from outside the window.
//!   - The list's own first-row button that puts it away stood 6 points higher in every frame of the going move than before it (the head of the leaving column asks `bar_over_the_heads`, which
//!     the heads have already given up), and the corner's button that brings it back is drawn 6 points lower when the move is over.
//!   - The program in the pane was told its new size once, in the door's frame, 300 ms before the pane had that width.
//!
//! The drawer that the pointer brings at the left edge was already on the list's curve and time (`sidebar_hide_tests`), and the panes do not move for it.
//! The panes follow the list's edge only where the list is the one thing that changes their room. In a frame in which the window changes size, or with the window made to follow the list
//! (`window_follows_list`), the room they would have is a width that they had neither before nor after, and they keep the route that is laid at the room where the move ends and drawn shifted
//! (`Sway::glides`): the last two tests read that.

use super::popover_kit::spots;
use super::sidebar_hide_tests::{draw, motion, open_with, pass, point_at, press_at, settle, Scene};
use super::*;
use crate::config::{ChromeWhenListAway, TabsHide, TabsLayout};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;

/// The pane of the first tab: its head is the one at the top left of the window, wherever the list is.
const FIRST: PaneId = 100;

/// A frame every 16 ms, and enough of them for `widgets::MOTION` (300 ms) and what its timer adds (40 ms).
const FRAME: u64 = 16;
const FRAMES: u64 = 24;

/// How far from the place that the curve gives an element may be in a frame, in points: the rounding of a probe and of a spring's last digit.
const OFF_CURVE: f32 = 2.0;

/// A place in the very top strip at the top left corner, where the pointer that stays brings the pill and the title row of the list. MENDED to the new fact (his A1234c, rule 8): it was a place 20
/// points down, in the whole row of the bar; the row of a shown list is brought by the top few points alone now, after a wait (`reveal::Wait`).
const IN_THE_STRIP: (f32, f32) = (40.0, 3.0);

/// The first pane as a box, as the layout gives it (it is not a control that a script can name, so it is put among the others under this name).
const PANE: &str = "pane-100";

/// The boxes that are followed, by name: the first pane, the list's drawer, the name in the first head, the list's buttons, the corner's capsules, and the column's lines.
const FOLLOWED: &[&str] = &[
    PANE,
    "tabs-drawer",
    "pane-head-name-100",
    "side-hide",
    "side-show",
    "side-search",
    "chrome-pill-lights",
    "chrome-pill-buttons",
    "side-tab-0",
    "side-list",
    "sidebar",
];

/// What one frame drew.
#[derive(Clone, Debug)]
struct Frame {
    /// Milliseconds after the frame of the door; negative before it, 9999 for the frame when all is still.
    ms: i64,
    /// `[left, top, width, height, opacity]` of each followed box that the frame drew, to the exact point.
    boxes: BTreeMap<String, [f32; 5]>,
    /// The first pane's grid, columns and rows, as its own copy of the screen has it: it follows the pane's width (`terminal.smooth_resize` is about when the PROGRAM is told it).
    grid: (u16, u16),
    /// The columns and rows that the program in the first pane was last told (`Terminal::told_size`): what it has, as against what the pane's own copy of the screen shows.
    told: Option<(u16, u16)>,
}

fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, ms: i64) -> Frame {
    // The window is drawn (twice, at the same moment) and every control that it drew is known.
    spots(cx, handle, "");
    let mut boxes: BTreeMap<String, [f32; 5]> = FOLLOWED
        .iter()
        .filter(|name| **name != PANE)
        .filter_map(|name| crate::probe::drawn_of(name).map(|(x, y, w, h, opacity, ..)| (name.to_string(), [x, y, w, h, opacity])))
        .collect();
    let (grid, told) = cx.update(|cx| {
        let workspace = workspace.read(cx);
        if let Some((_, rect)) = workspace.layout.panes.iter().find(|(id, _)| *id == FIRST) {
            boxes.insert(PANE.to_string(), [rect.x, rect.y, rect.w, rect.h, 1.0]);
        }
        let terminal = workspace.panes.get(&FIRST).map(|pane| pane.terminal.read(cx));
        (terminal.map_or((0, 0), |terminal| terminal.size()), terminal.and_then(|terminal| terminal.told_size()))
    });
    Frame { ms, boxes, grid, told }
}

/// The door is used, and the frames of the move are read: the one before the door, the door's own, a frame every `FRAME` ms after it, and the one when all is still.
fn run_after(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, before: Frame) -> Vec<Frame> {
    let mut run = vec![before, frame(cx, handle, workspace, 0)];
    for k in 1..=FRAMES {
        pass(cx, handle, FRAME);
        run.push(frame(cx, handle, workspace, (k * FRAME) as i64));
    }
    settle(cx);
    draw(cx, handle);
    run.push(frame(cx, handle, workspace, 9999));
    run
}

/// The share of its way that an element is at, `ms` after the move began: the list's one curve over its one time.
fn way(ms: i64) -> f32 {
    crate::widgets::list_way((ms as f32 / crate::widgets::MOTION.as_millis() as f32).clamp(0.0, 1.0))
}

/// The four edges of a box that a move follows, by name: left, right, top and bottom.
const EDGES: [&str; 4] = ["left edge", "right edge", "top edge", "bottom edge"];

fn edge(at: &[f32; 5], which: usize) -> f32 {
    match which {
        0 => at[0],
        1 => at[0] + at[2],
        2 => at[1],
        _ => at[1] + at[3],
    }
}

/// Where the elements of a move are not where the curve puts them. `run` is the frame before the door, the door's frame, the frames of the move and the frame when all is still. An element
/// that was not drawn before the move, or is not drawn when it is over, or is missing from a frame between, is not on a way (it comes or goes by its own fade): it is left to the
/// tests of its fade. The drawer is the exception (`drawer`): it is not drawn at one end of its way, so it is followed from the door's frame to the last frame that has it, in the frames that
/// have it. Each edge is told once, in its first frame off the curve.
fn off_the_curve(what: &str, run: &[Frame], drawer: bool) -> Vec<String> {
    let moving = &run[1..run.len() - 1];
    let mut found = Vec::new();
    for name in FOLLOWED {
        let at_both_ends = run[0].boxes.get(*name).zip(run[run.len() - 1].boxes.get(*name));
        let ends = match at_both_ends {
            Some(both) if !drawer || *name != "tabs-drawer" => Some(both),
            _ if drawer && *name == "tabs-drawer" => {
                let from = run[0].boxes.get(*name).or_else(|| run[1].boxes.get(*name));
                let to = run[run.len() - 1].boxes.get(*name).or_else(|| moving.iter().rev().find_map(|frame| frame.boxes.get(*name)));
                from.zip(to)
            }
            _ => None,
        };
        let Some((from, to)) = ends else { continue };
        if !drawer && moving.iter().any(|frame| !frame.boxes.contains_key(*name)) {
            continue;
        }
        for (which, label) in EDGES.iter().enumerate() {
            let (a, b) = (edge(from, which), edge(to, which));
            let off = moving.iter().filter(|frame| frame.boxes.contains_key(*name)).find(|frame| (edge(&frame.boxes[*name], which) - (a + (b - a) * way(frame.ms))).abs() > OFF_CURVE);
            if let Some(frame) = off {
                let series: Vec<String> = run.iter().filter_map(|frame| frame.boxes.get(*name).map(|at| format!("{:.0}", edge(at, which)))).collect();
                found.push(format!(
                    "{what}: the {} of {name} is at {:.1} at {} ms where the curve says {:.1} (it stood at {a:.1} and ends at {b:.1}): {}",
                    label,
                    edge(&frame.boxes[*name], which),
                    frame.ms,
                    a + (b - a) * way(frame.ms),
                    series.join(" ")
                ));
            }
        }
    }
    found
}

/// The buttons that put the list away (the list's own, in its first row) and bring it back (the corner's): in the frames that draw one of them it stands at one height, and the one that takes
/// the other's place stands where the other did, in the vertical: a button that is drawn a row higher while the list is on its way, and lower again when it is over, jumps twice. (The two are
/// different controls with a place that is the same across: how far apart they are along the row is the fade and the slide of the column and is not read here.)
const BUTTONS: &[&str] = &["side-hide", "side-show"];

fn steady_vertically(what: &str, run: &[Frame]) -> Vec<String> {
    let mut found = Vec::new();
    let tops: Vec<(i64, String, f32)> = run.iter().flat_map(|frame| BUTTONS.iter().filter_map(move |name| frame.boxes.get(*name).map(|at| (frame.ms, name.to_string(), at[1])))).collect();
    let Some((_, _, first)) = tops.first().cloned() else { return found };
    if let Some((ms, name, top)) = tops.iter().find(|(_, _, top)| (top - first).abs() > OFF_CURVE) {
        let series: Vec<String> = tops.iter().map(|(ms, name, top)| format!("{name}@{ms}={top:.0}")).collect();
        found.push(format!("{what}: {name} is drawn {top:.1} from the top at {ms} ms, where the list's buttons stood at {first:.1}: {}", series.join(" ")));
    }
    found
}

/// The first line of the list stands where it stood: in every frame that draws it, it has the top that it has in the first frame that draws it. A fold does not move the stack (the pointer at the
/// top does, and it does not move in a walk): a column that is going keeps the stack it had while it fades, and one that comes stands where it ends.
fn stack_stays(what: &str, run: &[Frame]) -> Vec<String> {
    let tops: Vec<(i64, f32)> = run.iter().filter_map(|frame| frame.boxes.get("side-tab-0").map(|at| (frame.ms, at[1]))).collect();
    let Some(&(_, first)) = tops.first() else { return Vec::new() };
    let Some(&(ms, top)) = tops.iter().find(|(_, top)| (top - first).abs() > OFF_CURVE) else { return Vec::new() };
    let series: Vec<String> = tops.iter().map(|(ms, top)| format!("{ms}ms={top:.0}")).collect();
    vec![format!("{what}: the first row of the list is {top:.1} from the top at {ms} ms where it stood at {first:.1}: {}", series.join(" "))]
}

/// The program in the first pane is told no size while the pane is on its way and the size it has when the move is over, once: not in the door's frame, 300 ms before the pane has that width, nor
/// in a frame of the move (the pane's own copy of the screen follows its width all the while, and the grid takes a new width a few times a second: a program that is told each of them draws
/// itself again over a copy that has moved on). What it was told before the door is what it has to the end of the move, and when all is still it has the grid that the pane has.
fn told_once_at_the_end(what: &str, run: &[Frame]) -> Vec<String> {
    let time = crate::widgets::MOTION.as_millis() as i64;
    let mut found = Vec::new();
    let had = run[0].told;
    let series = |run: &[Frame]| run.iter().map(|frame| format!("{}ms {}x{} told {:?}", frame.ms, frame.grid.0, frame.grid.1, frame.told)).collect::<Vec<_>>().join("; ");
    if let Some(frame) = run.iter().filter(|frame| frame.ms >= 0 && frame.ms <= time).find(|frame| frame.told != had) {
        found.push(format!(
            "{what}: the program in the first pane was told {:?} at {} ms (it had {had:?}), while the pane is on its way to its size (the pane's grid {}x{}); frames: {}",
            frame.told,
            frame.ms,
            frame.grid.0,
            frame.grid.1,
            series(run)
        ));
    }
    let (first, last) = (&run[0], &run[run.len() - 1]);
    if last.told != Some(last.grid) {
        found.push(format!("{what}: when all is still the program in the first pane has {:?} and the pane {}x{}: it was not told the size the move ended at", last.told, last.grid.0, last.grid.1));
    }
    if first.grid == last.grid {
        found.push(format!("{what}: the pane has the same grid before and after ({}x{}): the walk does not move it", first.grid.0, first.grid.1));
    }
    found
}

fn key(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.dispatch_action(Box::new(ToggleTabList), cx)).expect("the window is open");
    cx.run_until_parked();
    draw(cx, handle);
}

/// A press on a control that the last frame drew, as a hand makes it, and no time passes: the move is at its door's frame.
fn press_the(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    spots(cx, handle, "");
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn; seen:\n{}", crate::probe::all()));
    press_at(cx, handle, x, y, 2);
}

/// A window of 1000 points with the tabs in the list, which hides as `hide` says, and the top buttons as `way` says; motion is on.
fn scene(cx: &mut TestAppContext, hide: TabsHide, way: ChromeWhenListAway) -> Scene {
    let scene = open_with(cx, 1000.0, 2, |config| {
        config.tabs = TabsLayout::Vertical;
        config.tabs_hide = hide;
        config.chrome_when_list_away = Some(way);
    });
    assert!(motion(cx, true), "motion is on");
    draw(cx, scene.1);
    scene
}

/// The ways to a list that goes and comes back: its own button (at the list's head, then the way back that the corner has), and the key of the View menu.
#[derive(Clone, Copy, Debug)]
enum Door {
    Button,
    Key,
}

/// The list goes away and comes back, and every frame of both moves is read: what is wrong with the two moves, one line each.
fn fold(cx: &mut TestAppContext, buttons: ChromeWhenListAway, door: Door) -> Vec<String> {
    let (_guard, handle, workspace) = scene(cx, TabsHide::Never, buttons);
    let hovers = buttons == ChromeWhenListAway::Hover;
    let mut found = Vec::new();
    for (move_, button) in [("goes", "side-hide"), ("comes back", "side-show")] {
        if hovers && matches!(door, Door::Button) {
            // The buttons are under the pointer: they come with it in the strip, and are pressed when they are whole.
            point_at(cx, handle, IN_THE_STRIP.0, IN_THE_STRIP.1);
            // The wait of the title row (a fifth of a second) is out in the first frame, and the glide of its buttons (120 ms) is over in the second.
            pass(cx, handle, 250);
            pass(cx, handle, 200);
        }
        let before = frame(cx, handle, &workspace, -(FRAME as i64));
        match door {
            Door::Button => press_the(cx, handle, button),
            Door::Key => key(cx, handle),
        }
        let run = run_after(cx, handle, &workspace, before);
        let what = format!("{buttons:?}, by the {door:?}, the list {move_}");
        found.extend(off_the_curve(&what, &run, false));
        found.extend(steady_vertically(&what, &run));
        found.extend(stack_stays(&what, &run));
        found.extend(told_once_at_the_end(&what, &run));
    }
    found
}

fn walk(cx: &mut TestAppContext, buttons: ChromeWhenListAway, door: Door) {
    let found = fold(cx, buttons, door);
    assert!(found.is_empty(), "{} faults:\n{}", found.len(), found.join("\n"));
}

#[gpui_kit::test]
fn nothing_jumps_while_the_list_goes_and_comes_by_its_button_with_the_buttons_on_hover(cx: &mut TestAppContext) {
    walk(cx, ChromeWhenListAway::Hover, Door::Button);
}

#[gpui_kit::test]
fn nothing_jumps_while_the_list_goes_and_comes_by_the_key_with_the_buttons_on_hover(cx: &mut TestAppContext) {
    walk(cx, ChromeWhenListAway::Hover, Door::Key);
}

#[gpui_kit::test]
fn nothing_jumps_while_the_list_goes_and_comes_by_its_button_with_the_buttons_always_drawn(cx: &mut TestAppContext) {
    walk(cx, ChromeWhenListAway::Always, Door::Button);
}

#[gpui_kit::test]
fn nothing_jumps_while_the_list_goes_and_comes_by_the_key_with_the_buttons_always_drawn(cx: &mut TestAppContext) {
    walk(cx, ChromeWhenListAway::Always, Door::Key);
}

/// A move that does not begin in the frame of the door (a drawer waits for the pointer's intent before it goes): frames pass until `watch` has changed, drawn or not drawn or moved; the frame
/// before the first change is the door's, `ms` 0, and the run goes on from there as `run_after` does.
fn run_from_the_change(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, watch: &str) -> Vec<Frame> {
    let mut seen = vec![frame(cx, handle, workspace, 0)];
    let mut changed = false;
    for _ in 0..120 {
        pass(cx, handle, FRAME);
        let now = frame(cx, handle, workspace, 0);
        changed = now.boxes.get(watch) != seen.last().and_then(|last| last.boxes.get(watch));
        seen.push(now);
        if changed {
            break;
        }
    }
    assert!(changed, "{watch} did not change in two seconds of frames");
    let door = seen.len() - 2;
    let mut before = seen[door.saturating_sub(1)].clone();
    before.ms = -(FRAME as i64);
    let mut at_door = seen[door].clone();
    at_door.ms = 0;
    let mut next = seen[door + 1].clone();
    next.ms = FRAME as i64;
    let mut run = vec![before, at_door, next];
    for k in 2..=FRAMES {
        pass(cx, handle, FRAME);
        run.push(frame(cx, handle, workspace, (k * FRAME) as i64));
    }
    settle(cx);
    draw(cx, handle);
    run.push(frame(cx, handle, workspace, 9999));
    run
}

/// Where the panes are laid, in each frame from the door's to the one when all is still, when the move is one that they do not glide for (`Sway::glides`): the room where the move ends in every
/// one of them, with the layer drawn shifted. The left edge is read, for the right one goes with a window that changes size.
fn laid_at_the_end(what: &str, run: &[Frame]) -> Option<String> {
    let lefts: Vec<f32> = run[1..].iter().filter_map(|frame| frame.boxes.get(PANE).map(|at| at[0])).collect();
    let end = *lefts.last()?;
    lefts.iter().any(|left| (left - end).abs() > OFF_CURVE).then(|| {
        let series: Vec<String> = lefts.iter().map(|left| format!("{left:.0}")).collect();
        format!("{what}: the first pane's left edge is {} from the door's frame to the one when all is still, where the panes were to be laid at the room that the move ends at in each of them", series.join(" "))
    })
}

/// The window that is made to follow the list (`window_follows_list`) changes size a frame after the list comes or goes, so the room that the panes have goes with the window and is a width they
/// have neither before nor after: with the switch on the panes keep the route that asks nothing of their width, laid at the room where the move ends and drawn shifted.
#[gpui_kit::test]
fn where_the_window_follows_the_list_the_panes_are_laid_at_the_room_where_the_move_ends(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_with(cx, 1000.0, 2, |config| {
        config.tabs = TabsLayout::Vertical;
        config.tabs_hide = TabsHide::Never;
        config.chrome_when_list_away = Some(ChromeWhenListAway::Always);
        config.window_follows_list = true;
    });
    assert!(motion(cx, true), "motion is on");
    draw(cx, handle);
    let mut found = Vec::new();
    for (move_, button) in [("goes", "side-hide"), ("comes back", "side-show")] {
        let before = frame(cx, handle, &workspace, -(FRAME as i64));
        press_the(cx, handle, button);
        let run = run_after(cx, handle, &workspace, before);
        found.extend(laid_at_the_end(&format!("with the window following the list, the list {move_}"), &run));
    }
    assert!(found.is_empty(), "{} faults:\n{}", found.len(), found.join("\n"));
}

/// A window that is made wide in the frame in which the list comes back (a list is away under 480 points): the panes would be laid in the room the window leaves with no list, a width they had
/// neither before nor after, and a Thread read half way up loses its place in it (`narrow_window_tests`). They keep the route that asks nothing of their width.
#[gpui_kit::test]
fn a_list_that_comes_in_the_frame_the_window_is_made_wide_leaves_the_panes_laid_at_the_room_where_the_move_ends(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_with(cx, 440.0, 2, |config| {
        config.tabs = TabsLayout::Vertical;
        config.tabs_hide = TabsHide::Never;
        config.chrome_when_list_away = Some(ChromeWhenListAway::Always);
    });
    assert!(motion(cx, true), "motion is on");
    draw(cx, handle);
    let before = frame(cx, handle, &workspace, -(FRAME as i64));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    let run = run_after(cx, handle, &workspace, before);
    let faults: Vec<String> = laid_at_the_end("a window made wide with the list coming back", &run).into_iter().collect();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    assert!(run[0].boxes.get(PANE).zip(run[run.len() - 1].boxes.get(PANE)).is_some_and(|(was, is)| (was[0] - is[0]).abs() > OFF_CURVE), "the walk moves the panes' left edge: the list did come back");
}

/// With motion off (`widgets::moves()` false: reduced motion, and scripted runs) a list that goes or comes is not a move at all: in the door's frame the first pane has the room where it ends and
/// its program has been told the size it ends at, and no frame after it differs.
#[gpui_kit::test]
fn with_motion_off_the_list_goes_and_comes_in_the_door_frame_and_the_panes_do_not_glide(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_with(cx, 1000.0, 2, |config| {
        config.tabs = TabsLayout::Vertical;
        config.tabs_hide = TabsHide::Never;
        config.chrome_when_list_away = Some(ChromeWhenListAway::Always);
    });
    assert!(motion(cx, false), "motion is off");
    draw(cx, handle);
    let mut found = Vec::new();
    for (move_, button) in [("goes", "side-hide"), ("comes back", "side-show")] {
        let before = frame(cx, handle, &workspace, -(FRAME as i64));
        press_the(cx, handle, button);
        let run = run_after(cx, handle, &workspace, before);
        let what = format!("with motion off, the list {move_}");
        found.extend(laid_at_the_end(&what, &run));
        let (door, end) = (&run[1], &run[run.len() - 1]);
        if door.grid != end.grid || door.told != end.told || end.told != Some(end.grid) {
            found.push(format!("{what}: in the door's frame the pane's grid is {:?} and its program was told {:?}; when all is still they are {:?} and {:?}", door.grid, door.told, end.grid, end.told));
        }
        if run[0].grid == end.grid {
            found.push(format!("{what}: the pane has the same grid before and after ({}x{}): the walk does not move it", end.grid.0, end.grid.1));
        }
    }
    assert!(found.is_empty(), "{} faults:\n{}", found.len(), found.join("\n"));
}

/// The drawer of a list that hides itself (`tabs_hide = "auto"`) comes with the pointer at the left edge and goes when it leaves: its edge is on the list's curve and time, and the panes do not
/// move or change size for it (it lies over them), so the program in the pane is told nothing and the pane's grid stands.
#[gpui_kit::test]
fn the_edge_drawer_glides_on_the_lists_curve_and_the_panes_stay(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, TabsHide::Auto, ChromeWhenListAway::Hover);
    point_at(cx, handle, 600.0, 300.0);
    pass(cx, handle, 800);
    let mut found = Vec::new();
    for (move_, pointer) in [("comes", (2.0, 300.0)), ("goes", (600.0, 300.0))] {
        point_at(cx, handle, pointer.0, pointer.1);
        let run = run_from_the_change(cx, handle, &workspace, "tabs-drawer");
        let what = format!("the drawer {move_} with the pointer");
        found.extend(off_the_curve(&what, &run, true));
        if let Some(frame) = run.iter().find(|frame| frame.grid != run[0].grid || frame.told != run[0].told) {
            found.push(format!("{what}: the first pane has a grid of {}x{} (it had {}x{}) or the program a size told it ({:?}, it had {:?}) at {} ms, and the drawer lies over the panes", frame.grid.0, frame.grid.1, run[0].grid.0, run[0].grid.1, frame.told, run[0].told, frame.ms));
        }
    }
    assert!(found.is_empty(), "{} faults:\n{}", found.len(), found.join("\n"));
}

/// A place in the first pane's card where nothing is written and nothing but the card is drawn: well to the right of the pane's left edge (the edge that the fold moves) and part way down it.
fn card_place(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (f32, f32) {
    cx.update(|cx| {
        let (_, rect) = workspace.read(cx).layout.panes.iter().find(|(id, _)| *id == FIRST).expect("the first pane is laid out");
        (rect.x + rect.w - 120.0, rect.y + rect.h * 0.6)
    })
}

/// What a person's screen shows at `place` in the frame that was last drawn: the test platform draws no picture, so it is read from the solid quads that the window painted there, laid one over
/// another in the order they were painted, as `caption::ground_tests` reads the corner of a window. Red, green and blue each times the alpha, and the alpha; a place that nothing was painted on is clear.
fn fill_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) -> [f32; 4] {
    cx.update_window(handle, |_, window, _| {
        let scale = window.scale_factor();
        let mut quads = window.painted_quads();
        quads.sort_by_key(|quad| quad.order);
        let holds = |bounds: gpui_kit::Bounds<gpui_kit::ScaledPixels>| {
            let points = |pixels: gpui_kit::ScaledPixels| f64::from(pixels) as f32 / scale;
            let (left, top) = (points(bounds.origin.x), points(bounds.origin.y));
            x >= left && x < left + points(bounds.size.width) && y >= top && y < top + points(bounds.size.height)
        };
        let mut under = [0.0f32; 4];
        for quad in quads.iter().filter(|quad| holds(quad.content_mask.bounds) && holds(quad.bounds)) {
            if let Some(fill) = quad.background.as_solid() {
                let gpui_kit::Rgba { r, g, b, a } = fill.to_rgb();
                for (below, now) in under.iter_mut().zip([r * a, g * a, b * a, a]) {
                    *below = now + *below * (1.0 - a);
                }
            }
        }
        under
    })
    .expect("the window is open")
}

/// What one frame of a move drew of the first pane's card at a place, and whether the old lines were being laid over the new in it (how much of them was left, 1 at the start of the dissolve).
struct Card {
    ms: i64,
    fill: [f32; 4],
    old_lines_left: Option<f32>,
}

fn card(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, place: (f32, f32), ms: i64) -> Card {
    spots(cx, handle, "");
    let fill = fill_at(cx, handle, place);
    let old_lines_left = cx.update(|cx| {
        let view = workspace.read(cx).panes.get(&FIRST).expect("the first pane").view.clone();
        view.update(cx, |view, _| view.glide.dissolving(crate::widgets::now()).map(|(_, left)| left))
    });
    Card { ms, fill, old_lines_left }
}

/// While the list goes and comes back the pane's copy of the screen takes a new width a few times (`resize_glide`) and each time the old lines are laid over the new ones and fade (`dissolve`).
/// The old lines are glyphs and cell fills and no ground of their own: a pane's card is the card's translucent fill, and a solid ground laid over it in the pane's own colour (a dark look's is
/// three steps lighter than the card) made the pane flash for as long as each dissolve lasted, a few times in the 300 ms of the move and once more after it. In every frame of both moves the
/// card at a place with no text is what it is at rest.
#[gpui_kit::test]
fn the_pane_card_is_what_it_is_at_rest_in_every_frame_while_the_old_lines_dissolve_in_a_fold(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, TabsHide::Never, ChromeWhenListAway::Always);
    let place = card_place(cx, &workspace);
    // The same quads lie in the same order when nothing more is painted at the place, so the numbers come out the very same; the margin forgives rounding and nothing a person could see.
    let same = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.0005);
    let mut found = Vec::new();
    for move_ in ["goes", "comes back"] {
        spots(cx, handle, "");
        let rest = fill_at(cx, handle, place);
        key(cx, handle);
        let mut run = vec![card(cx, handle, &workspace, place, 0)];
        for k in 1..=FRAMES {
            pass(cx, handle, FRAME);
            run.push(card(cx, handle, &workspace, place, (k * FRAME) as i64));
        }
        settle(cx);
        draw(cx, handle);
        run.push(card(cx, handle, &workspace, place, 9999));
        let off: Vec<&Card> = run.iter().filter(|frame| !same(frame.fill, rest)).collect();
        if let Some(first) = off.first() {
            let series: Vec<String> = off.iter().map(|frame| format!("{} ms red {:.4} left {:.2?}", frame.ms, frame.fill[0], frame.old_lines_left)).collect();
            found.push(format!(
                "the list {move_}: the pane's card is not what it is at rest in {} of {} frames, first at {} ms where it reads {:.4?} and rests at {rest:.4?} (the old lines have {:?} of them left there): {}",
                off.len(),
                run.len(),
                first.ms,
                first.fill,
                first.old_lines_left,
                series.join("; ")
            ));
        }
        let dissolving = run.iter().filter(|frame| frame.old_lines_left.is_some()).count();
        if dissolving < 3 {
            found.push(format!("the list {move_}: the old lines are laid over the new in {dissolving} frames only, so the walk reads nothing of a dissolve: {:?}", run.iter().map(|frame| frame.old_lines_left).collect::<Vec<_>>()));
        }
    }
    assert!(found.is_empty(), "{} faults:\n{}", found.len(), found.join("\n"));
}
