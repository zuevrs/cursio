//! What the rows of a Thread do when the width of the pane changes (a split, a dock that opens, the drag of an edge; `scroller/reflow.rs`): the row at the
//! top of the list keeps its place (a reader at the end of the Thread goes on following the end), the rows after a paragraph that wraps again come to theirs over a
//! tenth of a second and a little more and do not jump, and a window that wants no motion, one that is not in front and a change of more than 160 points in one row
//! move them at once, as they were moved before. The numbers are read the way the scan reads them (`scroll_scan`): from where the rows were drawn in each frame, with the
//! clock moved by hand.
//!
//! The row that changes most is found first in a window that wants no motion, where every row is at its new height in the frame that follows the change
//! (`plan`); the same Thread is then opened again and the same change is drawn frame by frame, and the distance between that row and the one after it,
//! which is the height of its box, is what is read.

use super::scroll_scan::*;
use super::*;
use crate::chat_ui::scroller::reflow::MOST;
use crate::chat_ui::scroller::rows_asked;

/// How far above the end of the Thread the reader is. Far enough that the rows under the one at the top fill the pane at either width: a Thread that has less than a pane under
/// the row at its top draws that row lower when the rows get shorter, at once in a window that wants no motion, and by the move in one that does.
const ABOVE: f32 = 1_000.0;

/// The Thread of the tests: turns that are over, far more than the pane shows. An answer is two lines at `BIG` and four at `SMALL`.
fn thread(turns: usize) -> Scene {
    Scene { name: "reflow", history: finished(turns), later: Vec::new(), front: true, find: false }
}

/// Turns whose answers are `words` words long, so that one answer changes by many lines when the pane does.
fn long_turns(count: usize, words: usize) -> Scene {
    let mut history = Vec::new();
    for n in 0..count {
        history.push(user(&format!("Question {n}")));
        history.push(Event::Started);
        history.push(said(format!("Answer {n}: {}", "word ".repeat(words)), true));
        history.push(done());
    }
    Scene { name: "reflow_long", history, later: Vec::new(), front: true, find: false }
}

/// The pane gets `(width, height)`, and nothing is drawn. A split, a dock and the drag of an edge change the width: the tests that follow a change of width keep the height.
fn resize(opened: &Opened, cx: &mut TestAppContext, (width, height): (f32, f32)) {
    cx.update_window(opened.handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
}

/// A row of the list that is one row, with the row that is drawn after it: its item, the item that follows and the distance to its top.
#[derive(Clone, Copy, Debug)]
struct Row {
    item: usize,
    next: usize,
    height: f32,
}

/// The rows that are one row of the list, in the order that they were drawn, each with how far it is from the row after it (which is what its box is).
fn rows_of(snap: &Snap) -> Vec<Row> {
    let mut drawn: Vec<(usize, f32)> = snap.rows.iter().map(|(item, top, _)| (*item, *top)).collect();
    drawn.sort_by(|a, b| a.1.total_cmp(&b.1));
    drawn
        .windows(2)
        .filter(|pair| snap.single.contains(&pair[0].0))
        .map(|pair| Row { item: pair[0].0, next: pair[1].0, height: pair[1].1 - pair[0].1 })
        .collect()
}

/// What a change of the pane's width does to the rows that the reader sees, as a window that wants no motion draws it.
#[derive(Clone, Copy, Debug)]
struct Plan {
    /// The item at the top of the list, and where its top is.
    top: (usize, f32),
    /// Where that top is in the layout at the new width, as a window that wants no motion draws it.
    top_after: f32,
    /// The row that changes most: its item, the item after it, how tall it was and how tall it is.
    row: usize,
    next: usize,
    old: f32,
    new: f32,
}

/// Whether the row at the top of the list stood, in every frame, between where it stood before the change and where the layout at the new width has it: where the rows under it
/// fill the pane at both widths those are one place, and the row stands where it stood.
fn top_held(plan: &Plan, tops: &[f32]) -> bool {
    let (low, high) = (plan.top.1.min(plan.top_after) - 0.5, plan.top.1.max(plan.top_after) + 0.5);
    tops.iter().all(|top| *top >= low && *top <= high)
}

/// Reads the plan of a change of the pane from `from` to `to` for a Thread that the reader has scrolled up in: where the rows are in the frame that follows the change in a
/// window that wants no motion (it is the layout at the new width, which every row has at once), against where they were.
fn plan(cx: &mut TestAppContext, scene: &Scene, from: (f32, f32), to: (f32, f32)) -> Plan {
    plan_at(cx, scene, from, to, Start::Above(ABOVE))
}

/// The same for a reader who is where `start` says.
fn plan_at(cx: &mut TestAppContext, scene: &Scene, from: (f32, f32), to: (f32, f32), start: Start) -> Plan {
    let opened = scene.open(cx, from);
    opened.put(cx, start);
    let before = opened.draw(cx);
    let calm = Calm::on(cx);
    resize(&opened, cx, (to.0, from.1));
    let after = opened.draw(cx);
    calm.off(cx);
    let (was, is) = (rows_of(&before), rows_of(&after));
    let top = before.seen().min_by(|a, b| a.1.total_cmp(&b.1)).map(|(item, top, _)| (*item, *top)).expect("a row is in sight");
    let (row, old, new) = was
        .iter()
        .filter(|row| before.seen().any(|(item, ..)| *item == row.item))
        .filter_map(|row| is.iter().find(|at| at.item == row.item && at.next == row.next).map(|now| (*row, row.height, now.height)))
        .max_by(|a, b| (a.2 - a.1).abs().total_cmp(&(b.2 - b.1).abs()))
        .expect("a row that is in sight before and after");
    let top_after = after.top_of(top.0).unwrap_or(top.1);
    Plan { top, top_after, row: row.item, next: row.next, old, new }
}

/// What the window is told before its pane changes. It is always told whether it is in front: a window of a test is in front of nothing until it is told.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Told {
    /// That it is in front, as the window that a person works in is, and wants motion.
    Front,
    /// That it is in front, and to ask for less motion.
    Calm,
    /// That it is not in front.
    Away,
}

/// What a window that is told `told` is held to until it is let go of: the guards give back what they turned, and are let go of before the window is (the lock of a window
/// looks at the flags of the process when it goes).
struct Holds(Option<Calm>, Front);

impl Holds {
    fn new(told: Told, cx: &mut TestAppContext) -> Holds {
        let front = Front::told(told != Told::Away);
        Holds((told == Told::Calm).then(|| Calm::on(cx)), front)
    }

    fn let_go(self, cx: &mut TestAppContext) {
        if let Some(calm) = self.0 {
            calm.off(cx);
        }
        drop(self.1);
    }
}

/// A window of the Thread that has been drawn at `from` and is put where `plan` read it, with the pane then taken to `to`: the frames that follow, the first at once and the others
/// `FRAME` after one another, `frames` of them. What each of them drew: the distance of the plan's row from the one after it, and the top of the row at the top of the list.
fn track(cx: &mut TestAppContext, scene: &Scene, plan: &Plan, from: (f32, f32), to: (f32, f32), frames: usize, told: Told) -> (Vec<f32>, Vec<f32>) {
    let (heights, tops, _) = track_at(cx, scene, plan, (from, to), frames, told, Start::Above(ABOVE));
    (heights, tops)
}

/// The same for a reader who is where `start` says; and in each frame, whether the list follows the end.
fn track_at(cx: &mut TestAppContext, scene: &Scene, plan: &Plan, (from, to): ((f32, f32), (f32, f32)), frames: usize, told: Told, start: Start) -> (Vec<f32>, Vec<f32>, Vec<bool>) {
    let opened = scene.open(cx, from);
    opened.put(cx, start);
    let before = opened.draw(cx);
    let same = rows_of(&before).into_iter().find(|row| row.item == plan.row).expect("the row of the plan is in sight again");
    assert!((same.height - plan.old).abs() < 0.5, "the Thread is drawn as it was when it was planned: {} against {}", same.height, plan.old);
    let holds = Holds::new(told, cx);
    resize(&opened, cx, (to.0, from.1));
    let mut seen = vec![opened.draw(cx)];
    for _ in 1..frames {
        seen.push(opened.frame(cx));
    }
    holds.let_go(cx);
    let distance = |snap: &Snap| match (snap.top_of(plan.row), snap.top_of(plan.next)) {
        (Some(row), Some(next)) => next - row,
        _ => f32::NAN,
    };
    (
        seen.iter().map(distance).collect(),
        seen.iter().map(|snap| snap.top_of(plan.top.0).unwrap_or(f32::NAN)).collect(),
        seen.iter().map(|snap| snap.follows).collect(),
    )
}

/// Reduce motion asked for, and given back when the test ends, well or not (`widgets::ASKED_FOR_LESS` is the process's). A test that goes on to open another window after it
/// gives it back with `off`, which gives it back to the app of the test too.
struct Calm;

impl Calm {
    fn on(cx: &mut TestAppContext) -> Calm {
        cx.update(|cx| {
            cx.set_reduce_motion(true);
            crate::widgets::follow_the_system(cx);
        });
        assert!(!crate::widgets::moves(), "the window asks for less motion");
        Calm
    }

    fn off(self, cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.set_reduce_motion(false);
            crate::widgets::follow_the_system(cx);
        });
        assert!(crate::widgets::moves(), "the window wants motion again");
    }
}

impl Drop for Calm {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

/// The window told that it is in front or not (a script's `active yes` and `active no`), and told nothing again when the test ends, well or not.
struct Front;

impl Front {
    fn told(front: bool) -> Front {
        crate::notify::pretend_active(Some(front));
        Front
    }
}

impl Drop for Front {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

/// A pane that gets narrower wraps its answers into more lines. The row at the top of the list stands where it stood in every frame, and the box of the row that grew the most is as
/// tall as it was in the frame that changes the pane, goes to its new height without going back on its way and is there 150 ms after, where it jumped to its new height in the one frame before.
#[gpui_kit::test]
fn a_narrower_pane_eases_the_rows_that_wrap_again_to_their_new_heights_and_the_row_at_the_top_stays(cx: &mut TestAppContext) {
    let scene = thread(30);
    let plan = plan(cx, &scene, BIG, SMALL);
    eprintln!("narrower: the row {} was {:.1} tall and is {:.1}; the top row {} is at {:.1}, and at {:.1} at the new width", plan.row, plan.old, plan.new, plan.top.0, plan.top.1, plan.top_after);
    assert!(plan.new > plan.old + 20.0, "the answers wrap into more lines in the narrow pane: {} to {}", plan.old, plan.new);
    let (heights, tops) = track(cx, &scene, &plan, BIG, SMALL, 10, Told::Front);
    eprintln!("narrower: the box of the row, at 0, 17, 33, 50, 67, 83, 100, 117, 133 and 150 ms: {heights:.1?}");
    assert!((heights[0] - plan.old).abs() < 1.0, "in the frame that changes the pane the row is as tall as it was: {} against {}", heights[0], plan.old);
    assert!(heights[1] > plan.old + 3.0 && heights[1] < plan.new - 3.0, "17 ms after, it is on its way: {} between {} and {}", heights[1], plan.old, plan.new);
    assert!(heights.windows(2).all(|pair| pair[1] >= pair[0] - 0.01), "and it never goes back on the way: {heights:?}");
    assert!((heights[9] - plan.new).abs() < 0.5, "150 ms after it is as tall as it is: {} against {}", heights[9], plan.new);
    assert!(top_held(&plan, &tops), "the row at the top of the list stands where it stood in every frame: {tops:.1?} against {} before and {} at the new width", plan.top.1, plan.top_after);
}

/// A pane that gets wider takes lines away: the box of the row that shrank the most is as tall as it was in the frame that changes the pane and comes down to its new height,
/// and the row at the top stands where it stood.
#[gpui_kit::test]
fn a_wider_pane_eases_the_rows_that_wrap_again_the_other_way_and_the_row_at_the_top_stays(cx: &mut TestAppContext) {
    let scene = thread(30);
    let plan = plan(cx, &scene, SMALL, BIG);
    eprintln!("wider: the row {} was {:.1} tall and is {:.1}; the top row {} is at {:.1}, and at {:.1} at the new width", plan.row, plan.old, plan.new, plan.top.0, plan.top.1, plan.top_after);
    assert!(plan.new < plan.old - 20.0, "the answers wrap into fewer lines in the wide pane: {} to {}", plan.old, plan.new);
    let (heights, tops) = track(cx, &scene, &plan, SMALL, BIG, 10, Told::Front);
    eprintln!("wider: the box of the row, at 0, 17, 33, 50, 67, 83, 100, 117, 133 and 150 ms: {heights:.1?}");
    assert!((heights[0] - plan.old).abs() < 1.0, "in the frame that changes the pane the row is as tall as it was: {} against {}", heights[0], plan.old);
    assert!(heights[1] < plan.old - 3.0 && heights[1] > plan.new + 3.0, "17 ms after, it is on its way down: {} between {} and {}", heights[1], plan.new, plan.old);
    assert!(heights.windows(2).all(|pair| pair[1] <= pair[0] + 0.01), "and it never goes back up: {heights:?}");
    assert!((heights[9] - plan.new).abs() < 0.5, "150 ms after it is as tall as it is: {} against {}", heights[9], plan.new);
    assert!(top_held(&plan, &tops), "the row at the top of the list stands where it stood in every frame: {tops:.1?} against {} before and {} at the new width", plan.top.1, plan.top_after);
}

/// A reader at the end of the Thread is who a split or a dock meets most: the list follows the end, and the rows that were in sight settle to their new heights in the same way,
/// the list going on following the end in every frame.
#[gpui_kit::test]
fn a_reader_at_the_end_of_the_thread_sees_the_rows_ease_and_the_list_goes_on_following_the_end(cx: &mut TestAppContext) {
    let scene = thread(30);
    let plan = plan_at(cx, &scene, BIG, SMALL, Start::End);
    eprintln!("at the end: the row {} was {:.1} tall and is {:.1}", plan.row, plan.old, plan.new);
    assert!(plan.new > plan.old + 20.0, "the answers wrap into more lines in the narrow pane: {} to {}", plan.old, plan.new);
    let (heights, _, follows) = track_at(cx, &scene, &plan, (BIG, SMALL), 10, Told::Front, Start::End);
    eprintln!("at the end: the box of the row, at 0, 17, 33, 50, 67, 83, 100, 117, 133 and 150 ms: {heights:.1?}");
    assert!(follows.iter().all(|follows| *follows), "the list goes on following the end in every frame: {follows:?}");
    assert!((heights[0] - plan.old).abs() < 1.0, "in the frame that changes the pane the row is as tall as it was: {} against {}", heights[0], plan.old);
    assert!(heights[1] > plan.old + 3.0 && heights[1] < plan.new - 3.0, "17 ms after, it is on its way: {} between {} and {}", heights[1], plan.old, plan.new);
    assert!(heights.windows(2).all(|pair| pair[1] >= pair[0] - 0.01), "and it never goes back on the way: {heights:?}");
    assert!((heights[9] - plan.new).abs() < 0.5, "150 ms after it is as tall as it is: {} against {}", heights[9], plan.new);
}

/// A change of more than 160 points in one row is not eased: the pane's change is a jump of the page, and the row is as tall as it is one frame after (the frame that changes
/// the pane has the height that the row was, the list having measured the new one in it for the first time). Answers that change by less settle in the same kind of Thread, which
/// is what tells a rule that holds a row back from a list in which no row settles.
#[gpui_kit::test]
fn a_row_that_changes_by_more_than_160_points_is_as_tall_as_it_is_one_frame_after_the_change(cx: &mut TestAppContext) {
    // A tall pane, so that an answer and the row after it are both drawn at either width (at the narrow one the answer is taller than a pane of `SMALL`'s height).
    let (wide, narrow) = ((BIG.0, 1_600.0), (SMALL.0, 1_600.0));
    // Answers of fifty words change by about a hundred points: they settle.
    let near = long_turns(8, 50);
    let near_plan = plan(cx, &near, wide, narrow);
    eprintln!("near: the row {} was {:.1} tall and is {:.1}", near_plan.row, near_plan.old, near_plan.new);
    assert!(near_plan.new - near_plan.old > 40.0 && near_plan.new - near_plan.old < MOST, "a short answer wraps into more lines, but not by a page: {} to {}", near_plan.old, near_plan.new);
    let (settling, _) = track(cx, &near, &near_plan, wide, narrow, 4, Told::Front);
    eprintln!("near: the box of the row, at 0, 17, 33 and 50 ms: {settling:.1?}");
    assert!((settling[0] - near_plan.old).abs() < 1.0, "in the frame that changes the pane the row is as tall as it was: {} against {}", settling[0], near_plan.old);
    assert!(settling[1] > near_plan.old + 3.0 && settling[1] < near_plan.new - 3.0, "17 ms after, it is on its way: {} between {} and {}", settling[1], near_plan.old, near_plan.new);
    // Answers of a hundred and sixty words change by a page: they do not.
    let scene = long_turns(8, 160);
    let plan = plan(cx, &scene, wide, narrow);
    eprintln!("long: the row {} was {:.1} tall and is {:.1}", plan.row, plan.old, plan.new);
    assert!(plan.new > plan.old + 200.0, "a long answer wraps into many more lines in the narrow pane: {} to {}", plan.old, plan.new);
    let (heights, tops) = track(cx, &scene, &plan, wide, narrow, 4, Told::Front);
    eprintln!("long: the box of the row, at 0, 17, 33 and 50 ms: {heights:.1?}");
    assert!((heights[1] - plan.new).abs() < 0.5, "17 ms after the change the row is as tall as it is, with no move on the way: {} against {}", heights[1], plan.new);
    assert!((heights[3] - plan.new).abs() < 0.5, "and it stays: {heights:?}");
    assert!(top_held(&plan, &tops), "the row at the top of the list stands where it stood: {tops:.1?} against {} before and {} at the new width", plan.top.1, plan.top_after);
}

/// A window that is not in front changes the heights at once: nobody is looking at it.
#[gpui_kit::test]
fn a_window_that_is_not_in_front_changes_the_heights_at_once(cx: &mut TestAppContext) {
    let scene = thread(30);
    let plan = plan(cx, &scene, BIG, SMALL);
    let (heights, tops) = track(cx, &scene, &plan, BIG, SMALL, 3, Told::Away);
    eprintln!("not in front: the box of the row, at 0, 17 and 33 ms: {heights:.1?}");
    assert!((heights[0] - plan.new).abs() < 0.5, "the row is as tall as it is in the frame that changes the pane: {} against {}", heights[0], plan.new);
    assert!(heights.iter().all(|height| (height - plan.new).abs() < 0.5), "and in every frame after: {heights:?}");
    assert!(top_held(&plan, &tops), "the row at the top of the list stands where it stood: {tops:.1?} against {} before and {} at the new width", plan.top.1, plan.top_after);
}

/// A window that wants no motion (Reduce motion) changes the heights at once, as it did.
#[gpui_kit::test]
fn where_motion_is_not_wanted_the_heights_change_at_once(cx: &mut TestAppContext) {
    let scene = thread(30);
    let plan = plan(cx, &scene, BIG, SMALL);
    let (heights, _) = track(cx, &scene, &plan, BIG, SMALL, 3, Told::Calm);
    eprintln!("no motion: the box of the row, at 0, 17 and 33 ms: {heights:.1?}");
    assert!(heights.iter().all(|height| (height - plan.new).abs() < 0.5), "the row is as tall as it is in every frame, from the one that changes the pane: {heights:?}");
}

/// The box of the row of the plan in each frame of a drag of the pane's edge from `BIG` to `SMALL` over `STEPS` frames, with how tall it is a moment after the last width, and
/// where the row at the top of the list was in each frame.
fn drag(cx: &mut TestAppContext, scene: &Scene, plan: &Plan, told: Told) -> (Vec<f32>, f32, Vec<f32>) {
    const STEPS: usize = 8;
    let opened = scene.open(cx, BIG);
    opened.put(cx, Start::Above(ABOVE));
    opened.draw(cx);
    let holds = Holds::new(told, cx);
    let (mut heights, mut tops) = (Vec::new(), Vec::new());
    for step in 1..=STEPS {
        let width = BIG.0 + (SMALL.0 - BIG.0) * step as f32 / STEPS as f32;
        resize(&opened, cx, (width, BIG.1));
        // The first width is drawn at once, as the first frame of a change is in `track`; the others a frame after the one before.
        let snap = if step == 1 { opened.draw(cx) } else { opened.frame(cx) };
        tops.push(snap.top_of(plan.top.0).unwrap_or(f32::NAN));
        heights.push(rows_of(&snap).iter().find(|row| row.item == plan.row).map_or(f32::NAN, |row| row.height));
    }
    let settled = rows_of(&opened.settle(cx, 400)).iter().find(|row| row.item == plan.row).map_or(f32::NAN, |row| row.height);
    holds.let_go(cx);
    (heights, settled, tops)
}

/// A pane that is dragged changes its width in every frame: the rows follow the width a little behind it (where a window that wants no motion has each row as tall as the width
/// makes it in the frame, here the box has not got there yet), they never go past the heights at the two ends, the row at the top never moves, and a moment after the last width the
/// row is where a layout at that width puts it.
#[gpui_kit::test]
fn a_drag_of_an_edge_is_followed_by_the_rows_a_little_behind_it_and_ends_on_the_layout_at_the_last_width(cx: &mut TestAppContext) {
    let scene = thread(30);
    let plan = plan(cx, &scene, BIG, SMALL);
    let (plain, plain_settled, _) = drag(cx, &scene, &plan, Told::Calm);
    let (eased, settled, tops) = drag(cx, &scene, &plan, Told::Front);
    eprintln!("a drag from {} to {}: the box of the row in each frame {eased:.1?}, as a window with no motion has it {plain:.1?}", BIG.0, SMALL.0);
    assert!((plain_settled - plan.new).abs() < 0.5 && (settled - plan.new).abs() < 0.5, "a moment after the last width the row is as tall as it is at that width: {settled} and {plain_settled} against {}", plan.new);
    assert!(eased.iter().all(|height| height.is_finite() && *height >= plan.old - 0.5 && *height <= plan.new + 0.5), "the box stays between the heights at the two ends: {eased:?}");
    assert!((eased[0] - plan.old).abs() < 1.0, "in the first frame of the drag it is as tall as it was: {} against {}", eased[0], plan.old);
    assert!(eased.iter().zip(&plain).any(|(box_height, layout)| (box_height - layout).abs() > 3.0), "the box is behind the layout at some width of the drag: {eased:?} against {plain:?}");
    assert!(top_held(&plan, &tops), "the row at the top stands where it stood while the pane is dragged: {tops:.1?} against {} before and {} at the last width", plan.top.1, plan.top_after);
}

/// What a change of the pane's width costs the list in the frames that follow it: how many rows it was asked for in each of the eight, and how many items the Thread has. The sum is what is
/// pinned; the rows of each frame are said when a pin fails, because the same Thread asked for a different number in different runs (124 and 124, 155 and 135, 135 and 205 rows over the eight frames
/// for the short Thread and the long one), and which frame asks for more than the rest is what tells a cost that grows with the Thread from a frame that lays out again.
fn change_cost(cx: &mut TestAppContext, turns: usize, calm: bool) -> (Vec<usize>, usize) {
    let opened = thread(turns).open(cx, BIG);
    opened.put(cx, Start::Above(400.0));
    opened.settle(cx, 300);
    let items = cx.update(|cx| opened.view.read(cx).terminal.read(cx).chat().expect("a conversation").items.len());
    let holds = Holds::new(if calm { Told::Calm } else { Told::Front }, cx);
    opened.draw(cx);
    rows_asked::take();
    resize(&opened, cx, (SMALL.0, BIG.1));
    let mut each = Vec::new();
    for _ in 0..8 {
        opened.frame(cx);
        each.push(rows_asked::take());
    }
    holds.let_go(cx);
    (each, items)
}

/// A change of the pane in a Thread of twenty thousand items costs the frames no more rows than in a short one, and the easing asks for no more than the layout
/// that has none: the list lays out the rows it shows at the new width once in each frame, as it did, and the move is made of the heights that it measures there.
#[gpui_kit::test]
fn a_change_of_the_pane_in_a_thread_of_twenty_thousand_items_costs_a_frame_no_more_than_in_a_short_one(cx: &mut TestAppContext) {
    let (plain_frames, items) = change_cost(cx, 30, true);
    let (eased_frames, _) = change_cost(cx, 30, false);
    let turns = (20_000 * 30usize).div_ceil(items) + 1;
    let (long_frames, long_items) = change_cost(cx, turns, false);
    let (plain, eased, long) = (plain_frames.iter().sum::<usize>(), eased_frames.iter().sum::<usize>(), long_frames.iter().sum::<usize>());
    eprintln!(
        "a change of the pane over 8 frames: {items} items: {plain} rows asked with no motion {plain_frames:?}, {eased} eased {eased_frames:?}; {long_items} items: {long} eased {long_frames:?}"
    );
    assert!(long_items >= 20_000, "the Thread is long: {long_items} items");
    assert!(eased <= plain + plain / 4 + 8, "the easing asked for {eased} rows against {plain} of the change that is not eased: {eased_frames:?} against {plain_frames:?}");
    assert!(
        long <= eased + eased / 4 + 8,
        "the long Thread asked for {long} rows against {eased} of the short one: the cost grows with the Thread (a row count for each frame: {long_frames:?} against {eased_frames:?})"
    );
    assert!(long < 800, "and {long} rows are far from the {long_items} that a frame that builds them all would ask for");
}
