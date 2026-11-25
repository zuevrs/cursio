//! What the random walk over the window's model (`model_walk_tests`) found, each fault cut down by hand to the steps that make it. A test
//! here is red on the code that had the fault and green on the code that mends it, and it names the seed and the step where the walk first
//! met the fault. The window is a stand-in (`quiet_workspace`, `tab_of`): nothing is spawned, and the checks are the walk's own (`sound`).

use super::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use super::model_walk_tests::{replay, replay_and_close};
use super::model_walk_tests::{FOREIGN_SERVER, restored_workspace, saved_float, saved_tab, sound};
#[cfg(unix)]
use super::model_walk_tests::Step;
use super::popover_kit::window;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The faults of the walk's checks, said as one text, for an `assert!` that shows them.
fn said(faults: &[String]) -> String {
    faults.join("\n")
}

/// A window with one tab of the stand-in panes `ids` in a row, the keyboard in the first, drawn once.
fn a_tab_of(cx: &mut TestAppContext, ids: &'static [PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let opened = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, ids, "walk", window, cx);
        ws.active = 0;
        ws
    });
    cx.update_window(opened.1, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    opened
}

/// Runs `f` on the window, then draws a frame (a carried pane is dropped on what the last frame drew).
fn does(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, f: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| f(ws, window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_walk_that_is_given_runs_and_finds_a_sound_window_sound(cx: &mut TestAppContext) {
    use crate::palette::Command;
    let faults = replay(cx, 9000, &[Step::Command(Command::NewTab), Step::Command(Command::SplitRight), Step::Command(Command::ClosePane)]);
    assert!(faults.is_empty(), "{}", said(&faults));
}

/// A tab [1, 2, 3] in which pane 3 floats, a tile that the float does NOT float over is zoomed, and the float has the keyboard (the zoomed tab
/// draws that tile and the floats, and a person gets to the float with the key that steps through the panes). Returns the tab after that, sound.
fn a_zoomed_tab_with_a_float_that_has_the_keyboard(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    use crate::palette::Command;
    let (guard, handle, view) = a_tab_of(cx, &[1, 2, 3]);
    does(cx, handle, &view, |ws, window, cx| {
        ws.tabs[0].focused = 3;
        ws.run_command(Command::PopOutPane, window, cx);
    });
    does(cx, handle, &view, |ws, window, cx| {
        let tab = &ws.tabs[0];
        let float = *ws.float.get(tab.id, 3).expect("pane 3 pops out");
        let owner = ws.float.owner(tab, &float);
        let other = tab.root.leaves().into_iter().find(|pane| *pane != owner).expect("two tiles are left");
        ws.toggle_zoom(other, window, cx);
        ws.focus_pane(3, window, cx);
    });
    let before = view.read_with(cx, |ws, _| sound(ws));
    assert!(before.is_empty(), "the tab was sound before the step that is looked at: {}", said(&before));
    (guard, handle, view)
}

/// Seed 4, step 1419, and seed 6, step 1420: a zoomed tab with a float over another pane than the zoomed one, the float has the keyboard,
/// and it is closed. The keyboard went back to the pane that the float floated over, which the zoom does not draw: what was typed went to a
/// pane nobody could see. It goes to the zoomed pane now.
#[gpui_kit::test]
fn closing_the_float_that_has_the_keyboard_in_a_zoomed_tab_puts_the_keyboard_in_the_zoomed_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = a_zoomed_tab_with_a_float_that_has_the_keyboard(cx);
    does(cx, handle, &view, |ws, window, cx| ws.close_pane_by_id(3, window, cx));
    let faults = view.read_with(cx, |ws, _| sound(ws));
    assert!(faults.is_empty(), "{}", said(&faults));
}

/// The same for the float that is sent to the pile (`float_left` is the one place that both ways out of the float use).
#[gpui_kit::test]
fn parking_the_float_that_has_the_keyboard_in_a_zoomed_tab_puts_the_keyboard_in_the_zoomed_pane(cx: &mut TestAppContext) {
    use crate::palette::Command;
    let (_guard, handle, view) = a_zoomed_tab_with_a_float_that_has_the_keyboard(cx);
    does(cx, handle, &view, |ws, window, cx| ws.run_command(Command::ParkPane, window, cx));
    let faults = view.read_with(cx, |ws, _| sound(ws));
    assert!(faults.is_empty(), "{}", said(&faults));
}

/// Seed 2 from its step 33, and seeds 3, 11 and 17 at their ends: the Files panel drew its tree and the window was closed, and the window
/// (with every pane in it) stayed alive for good. The tree keeps the closure that draws its rows, and the closure of a click and the one of
/// the menu held the window itself, so the window, the tree and the closures were a ring that nothing broke. They hold it weakly now.
#[cfg(unix)]
#[gpui_kit::test]
fn a_window_whose_files_were_drawn_is_let_go_of_when_it_closes(cx: &mut TestAppContext) {
    use crate::palette::Command;
    let steps = [Step::Command(Command::SplitRight), Step::Cd { pane: 0, folder: 0 }, Step::Command(Command::Files), Step::Wait(1_000)];
    let left = replay_and_close(cx, 9100, &steps);
    assert!(left.is_empty(), "{left}");
}

/// The hostile layouts of the walk (`a_layout_that_a_hand_or_a_bug_wrote_restores_into_a_sound_window`): a saved tab that names six floats, as a
/// file written by hand does, or by a version that let a tab keep more, came back with six floats over the tab, and a tab keeps three
/// (`MAX_FLOATS`: the pop-out refuses the fourth). The first three stay over the tab now and the panes of the others are put in the pile.
#[gpui_kit::test]
fn a_saved_tab_that_names_more_floats_than_a_tab_keeps_gets_the_most_it_keeps_and_the_rest_go_to_the_pile(cx: &mut TestAppContext) {
    use crate::config::{AxisState, NodeState, TabState};
    let leaf = |pane: u32| NodeState::Leaf { pane, cwd: None };
    let root = NodeState::Split { axis: AxisState::Columns, ratio: 0.5, first: Box::new(leaf(1)), second: Box::new(leaf(2)) };
    let floats = (10..16).map(|pane| saved_float(pane, "top-left")).collect();
    let state = crate::config::State { server_id: FOREIGN_SERVER, tabs: vec![TabState { floats, ..saved_tab(root, 1) }], ..Default::default() };
    let (_guard, handle, _view) = window(cx, quiet_workspace);
    let (floating, parked, faults) = cx
        .update_window(handle, |_, window, cx| {
            let restored = cx.new(|cx| restored_workspace(&state, window, cx));
            let ws = restored.read(cx);
            (ws.float.of(ws.tabs[0].id).len(), ws.parked_panes.len(), sound(ws))
        })
        .expect("the window is open");
    assert_eq!((floating, parked), (float::MAX_FLOATS, 3), "the floats over the tab and the panes in the pile");
    assert!(faults.is_empty(), "{}", said(&faults));
}

/// Seed 4, step 3058 of the walk of 5,000 steps: a panel just made as narrow as the room needed was read as still short by the last digit of a sum of fractions, and went away
/// (`ROOM_SLACK`). The widths are not whole points, as a window at a scale of 110% and a panel that was dragged have them. MENDED to the new fact (his A1089a, rule 8): the same
/// fault, with the one panel there is: the panel at the left, which was at its least beside it, is gone with the Sessions' panel.
#[test]
fn a_panel_made_as_narrow_as_the_room_needs_stays_over_a_rounding() {
    let avail = 816.2902_f32;
    // What the window has, less the margins at its two sides, the least of the panes and the gap before the panel.
    let exact = avail - 2.0 * INSET - PANES_LEAST - GAP;
    let files = files_panel::fit_docks(avail, Some(exact));
    assert_eq!(files, exact, "the panel went, and it was as wide as the room allowed");
}

/// The same for any window: whatever fractions the widths have, the panel is drawn between its least and what was wanted, or not at all, and the panes keep their least beside it.
/// MENDED to the new fact (his A1089a, rule 8): it said that the panel at the left was away only when the one at the right was.
#[test]
fn the_panel_is_drawn_between_its_least_and_its_wish_or_not_at_all_at_any_width() {
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 40) as f32 / (1_u64 << 24) as f32
    };
    for _ in 0..200_000 {
        let avail = 560.0 + next() * 2_440.0;
        let wanted = files_panel::CHANGES_LEAST + next() * 600.0;
        let drawn = files_panel::fit_docks(avail, Some(wanted));
        assert!(
            drawn == 0.0 || (drawn >= files_panel::CHANGES_LEAST - 0.001 && drawn <= wanted + 0.001),
            "at {avail} wide, with {wanted} wanted, the panel is drawn {drawn} wide, which is neither gone nor between its least and its wish"
        );
        if drawn > 0.0 {
            let panes = avail - 2.0 * INSET - (drawn + GAP);
            assert!(panes >= PANES_LEAST - 0.01, "at {avail} wide, with {wanted} wanted, the panel is drawn {drawn} wide and the panes keep {panes}");
        }
    }
}

/// A window of `count` tabs, the first `pinned` of them pinned (the others are the strip's own), at an interface scale of `percent`, drawn once.
/// The names are long, as a person's are: a tab is as wide as its name (up to 200 points), and a name of two letters would make a tab narrower
/// than the 120 points that the strip gives a tab at least, which hides the very fault these windows are for (the tabs have to be wider than
/// the room before the strip runs over, and a strip that does not run over has no list of all tabs to come and go).
pub(super) fn a_window_of_tabs(cx: &mut TestAppContext, count: usize, pinned: usize, percent: u32) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    crate::scale::set(crate::config::UiScale(percent), crate::config::Density::Comfortable);
    let opened = window(cx, move |window, cx| workspace_of_tabs(count, pinned, window, cx));
    cx.update_window(opened.1, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    opened
}

/// The workspace of `a_window_of_tabs`: `count` tabs of one stand-in pane each, the first `pinned` pinned, the last in front.
fn workspace_of_tabs(count: usize, pinned: usize, window: &mut Window, cx: &mut Context<Workspace>) -> Workspace {
    let mut ws = quiet_workspace(window, cx);
    for ix in 0..count {
        tab_of(&mut ws, &[1 + ix as PaneId], &format!("A tab with a long name, number {ix}"), window, cx);
        ws.tabs[ix].pinned = ix < pinned;
    }
    ws.active = count - 1;
    ws
}

/// `a_window_of_tabs` for a test that has taken the window lock itself and keeps it: the walk holds the lock ONCE, from its first window to its last, so that the
/// time it is held for is the time the test takes (fix161 t4). A lock taken and given back for each window (as `window` does) lets the test that waits for it run in
/// between, and the gate, which times a window test by how long it holds the lock before its result line, took a quarter of the walk (13 s) for 0.8 s and the 10 s that
/// it held the lock for in the middle for the cost of the quick test that had been waiting behind it.
fn a_window_of_tabs_in_the_lock_that_is_held(cx: &mut TestAppContext, count: usize, pinned: usize, percent: u32) -> (AnyWindowHandle, Entity<Workspace>) {
    crate::scale::set(crate::config::UiScale(percent), crate::config::Density::Comfortable);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| workspace_of_tabs(count, pinned, window, cx))).expect("a window")
    });
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    (handle, view)
}

/// What the strip reported in each of `frames` frames drawn at `width` points: its room, how many items it has, whether it scrolls and whether
/// it is folded (what `Workspace::render` asks for another frame by). A window at rest reports the same in every frame.
pub(super) fn strip_reports(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, width: f32, frames: usize) -> Vec<(f32, usize, bool, bool)> {
    // The window is told that it was resized (as the walk does): a `resize` alone leaves the layout at the old width.
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    (0..frames)
        .map(|_| {
            cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
            view.read_with(cx, |ws, _| (ws.strip_room(), ws.strip_items().len(), ws.tab_scroll.max_offset().x > px(2.0), ws.strip_folded.get()))
        })
        .collect()
}

/// What the bar keeps for the rest of itself, in real points (the window's width less the strip's room when the tabs fit), and what the list of
/// all tabs takes of the strip when it stands (read once it has stood), for a window of `a_window_of_tabs` at the scale `factor`.
pub(super) fn bar_around_the_strip(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, factor: f32) -> (f32, f32) {
    let wide = 2400.0;
    let rest = wide - strip_reports(cx, handle, view, wide, 4)[3].0 * factor;
    strip_reports(cx, handle, view, rest + 100.0 * factor, 6);
    (rest, view.read_with(cx, |ws, _| ws.chip_room_real()))
}

/// The widths from `from` to `to`, `step` apart, in the order they are walked: the sum is made by `+=` and stops past `to`, as the walk always made it, so
/// that the list is the very one that the one test walked (fix161 t4).
fn widths_between(from: f32, to: f32, step: f32) -> Vec<f32> {
    let mut widths = Vec::new();
    let mut width = from;
    while width <= to {
        widths.push(width);
        width += step;
    }
    widths
}

/// The widths among `widths` at which the strip went on changing from one frame to the next, each with what it reported. Each width is reached from
/// every one of `from_widths` by a jump (the window was that wide for four frames and is now this wide), as it is when a panel opens or closes, a
/// window is zoomed or a display is changed: the strip that comes there from a width next to it has only the one state it was in, which is the state
/// that the loop is not in (b382: a window that is dragged wider never showed it). A width is walked from the same few states whatever was walked
/// before it, so the widths can be shared by several tests and walked in any order.
fn widths_that_do_not_rest(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, widths: &[f32], from_widths: &[f32]) -> Vec<String> {
    let mut moving = Vec::new();
    for width in widths {
        for before in from_widths {
            strip_reports(cx, handle, view, *before, 4);
            let reports = strip_reports(cx, handle, view, *width, 10);
            if reports[5..].iter().any(|report| *report != reports[9]) {
                moving.push(format!("{width} points wide after {before}: {:?}", &reports[6..]));
            }
        }
    }
    moving
}

/// The three windows of the walk, of the seeds 28, 4 and 1 below: how many tabs, how many of them pinned, the interface scale in per cent.
const WALKED_WINDOWS: [(usize, usize, u32); 3] = [(7, 5, 125), (10, 8, 100), (10, 6, 140)];

/// How many tests the walk is shared by (fix161 t4, b573). It was ONE window test: 57 seconds on a quiet Mac and 352 at a load of ten, where its four quarters took
/// 73, 92, 111 and 91. A window test takes the process's window lock, so the shard of the gate that was dealt the one test had nothing behind it but window tests while
/// the other shards had long ended; four tests of about a quarter each are dealt to four shards.
const WALK_PARTS: usize = 4;

/// One window of the walk and what it is walked at: the widths in the order they were walked (the two ranges one after the other), and the two
/// widths that each of them is reached from.
struct Walk {
    window: usize,
    widths: Vec<f32>,
    before: [f32; 2],
}

/// The widths of window `window` of `WALKED_WINDOWS`, measured in a window of its own that is closed again: the strip's room, with and without the
/// list, is on either side of what the tabs need at the widths of the first range, and the second range is the 120 points at which a strip folds
/// (12 points on either side: the list's room and the gap are there to be told apart). Each is reached from a window as wide as 2,400 points (no list,
/// no cells) and from one in which the strip is folded (the list stands). The caller holds the window lock.
fn walk_of(cx: &mut TestAppContext, window: usize) -> Walk {
    let (count, pinned, percent) = WALKED_WINDOWS[window];
    let (handle, view) = a_window_of_tabs_in_the_lock_that_is_held(cx, count, pinned, percent);
    let factor = percent as f32 / 100.0;
    let strip = count - pinned;
    let needed = strip as f32 * tabs::CROWDED_WIDTH + (strip - 1) as f32 * tabs::GAP;
    let (rest, chip) = bar_around_the_strip(cx, handle, &view, factor);
    let mut widths = widths_between(rest + (needed - 6.0) * factor, rest + needed * factor + chip + 6.0 * factor, 3.0);
    widths.extend(widths_between(rest + chip + 120.0 * factor - 12.0, rest + chip + 120.0 * factor + 12.0, 1.0));
    Walk { window, widths, before: [2400.0, rest + 100.0 * factor] }
}

/// The three walks, in the order that the one test made them. The caller holds the window lock.
fn walks(cx: &mut TestAppContext) -> Vec<Walk> {
    let walks = (0..WALKED_WINDOWS.len()).map(|window| walk_of(cx, window)).collect();
    crate::scale::set(crate::config::UiScale(crate::config::UiScale::WHOLE), crate::config::Density::Comfortable);
    walks
}

/// Every width of the walk with the window it is walked in, in the order that the one test walked them.
fn every_step(walks: &[Walk]) -> Vec<(usize, f32)> {
    walks.iter().flat_map(|walk| walk.widths.iter().map(move |width| (walk.window, *width))).collect()
}

/// The widths of part `part` (from 0) of the walk: the list of every step cut into `WALK_PARTS` runs one after the other, of one size or one more.
fn steps_of_part(steps: &[(usize, f32)], part: usize) -> &[(usize, f32)] {
    let (length, parts) = (steps.len(), WALK_PARTS);
    &steps[part * length / parts..(part + 1) * length / parts]
}

/// Walks part `part` of the widths, each in the window it belongs to, and fails with the widths at which the strip went on changing. The window lock is taken
/// once, here, and kept to the end (see `a_window_of_tabs_in_the_lock_that_is_held`).
fn walk_part(cx: &mut TestAppContext, part: usize) {
    let _lock = crate::probe::lock_window();
    let walks = walks(cx);
    let steps = every_step(&walks);
    let mine = steps_of_part(&steps, part);
    let mut moving = Vec::new();
    for walk in &walks {
        let widths: Vec<f32> = mine.iter().filter(|(window, _)| *window == walk.window).map(|(_, width)| *width).collect();
        if widths.is_empty() {
            continue;
        }
        let (count, pinned, percent) = WALKED_WINDOWS[walk.window];
        let (handle, view) = a_window_of_tabs_in_the_lock_that_is_held(cx, count, pinned, percent);
        let here = widths_that_do_not_rest(cx, handle, &view, &widths, &walk.before);
        if !here.is_empty() {
            let first: Vec<_> = here.iter().take(3).cloned().collect();
            moving.push(format!("{count} tabs of which {pinned} pinned at {percent}%: the strip went on changing in {} widths, the first of them:\n{}", here.len(), first.join("\n")));
        }
    }
    crate::scale::set(crate::config::UiScale(crate::config::UiScale::WHOLE), crate::config::Density::Comfortable);
    assert!(moving.is_empty(), "{}", moving.join("\n"));
}

/// Seeds 28 (step 1248), 4 (step 3485) and 1 (step 2773, with sessions of the person's own on disk) of the walk: the window never came to
/// rest, in three windows that have two places where the strip changes its mind about what it is given.
///
/// The tabs in cells. The strip's two tabs need 244 points (`CROWDED_WIDTH` each); in a window whose bar leaves them between that and the
/// list of all tabs more they fit while the list is not there and do not when it is, and the list stands exactly when they do not fit: the
/// strip took the room that the last frame found, laid its tabs out in cells of it, which ran over, and the list came, which took room from
/// the strip, which made the tabs fit, and the list went, in every frame for ever. Seed 28 had five of seven tabs pinned at 125 per cent in
/// a window 1,100 wide, seed 4 eight of ten at 100 per cent and 1,007 wide (with ten tabs the list's words are a digit wider).
///
/// The strip that has no room for a tab (under 120 points) folds, and unfolds when it would have the room again once the gap that it
/// took back is given up. That gap was taken to be 8 points at every scale; at 140 per cent it is 11, and in the 3 points between a strip
/// that stood at 119.6 points folded, and a folded one thought it had 121.8 and stood, on every frame (seed 1: ten tabs, six pinned).
///
/// The walk is four tests (fix161 t4, b573), each the same check over a quarter of the widths of the three windows in the order they were walked: see `walk_part`,
/// and the last test of the file for what says that the four are the one walk.
#[gpui_kit::test]
fn the_strip_and_the_list_of_all_tabs_come_to_rest_in_the_first_quarter_of_the_widths_of_the_window(cx: &mut TestAppContext) {
    walk_part(cx, 0);
}

#[gpui_kit::test]
fn the_strip_and_the_list_of_all_tabs_come_to_rest_in_the_second_quarter_of_the_widths_of_the_window(cx: &mut TestAppContext) {
    walk_part(cx, 1);
}

#[gpui_kit::test]
fn the_strip_and_the_list_of_all_tabs_come_to_rest_in_the_third_quarter_of_the_widths_of_the_window(cx: &mut TestAppContext) {
    walk_part(cx, 2);
}

#[gpui_kit::test]
fn the_strip_and_the_list_of_all_tabs_come_to_rest_in_the_fourth_quarter_of_the_widths_of_the_window(cx: &mut TestAppContext) {
    walk_part(cx, 3);
}

/// The four tests above walk, together, exactly the widths that the one test walked: the widths of the three windows, each window's two ranges, in the
/// order they were walked, cut into four runs that follow each other and leave nothing out and nothing twice (fix161 t4, b573). The list is made by the
/// code that the one test had (`widths_between` is its loop), so what is pinned here is the cutting: the runs, one after the other, are the list; the
/// count of what they hold is the count of the list; and they are of one size or one more, so that no test of the four has the walk to itself.
#[gpui_kit::test]
fn the_four_quarters_of_the_widths_of_the_window_are_the_widths_of_the_one_walk_and_each_width_is_in_one_of_them(cx: &mut TestAppContext) {
    let _lock = crate::probe::lock_window();
    let walks = walks(cx);
    let steps = every_step(&walks);
    let counted: usize = walks.iter().map(|walk| walk.widths.len()).sum();
    assert_eq!(walks.len(), WALKED_WINDOWS.len(), "one walk for each window");
    assert!(walks.iter().all(|walk| !walk.widths.is_empty()), "every window has widths to walk");
    assert_eq!(steps.len(), counted, "every width of every window is in the list of the walk");
    let parts: Vec<&[(usize, f32)]> = (0..WALK_PARTS).map(|part| steps_of_part(&steps, part)).collect();
    let together: Vec<(usize, f32)> = parts.iter().flat_map(|part| part.iter().copied()).collect();
    assert_eq!(together, steps, "the quarters, one after the other, are the walk's widths in the walk's order");
    assert_eq!(parts.iter().map(|part| part.len()).sum::<usize>(), counted, "counted: no width is left out and none is walked twice");
    let sizes: Vec<usize> = parts.iter().map(|part| part.len()).collect();
    let (least, most) = (sizes.iter().min().copied().unwrap_or(0), sizes.iter().max().copied().unwrap_or(0));
    assert!(least > 0 && most - least <= 1, "the quarters are of one size or one more: {sizes:?}");
    eprintln!("the walk: {counted} widths in {} windows ({:?}), in quarters of {sizes:?}", walks.len(), walks.iter().map(|walk| walk.widths.len()).collect::<Vec<_>>());
}
