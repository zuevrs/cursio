//! What a split and a close begin, as arithmetic of rectangles and instants (`split_motion.rs`): no window, the real layout tree puts the panes.

use super::split_motion::{SPLIT_TIME, Slide, SplitMemory, asks_for_frame};
use super::zoom::{ZOOM_TIME, eased_rect};
use super::*;
use crate::layout::{Axis, Direction, Node};

const TAB: u64 = 7;

fn area() -> Rect {
    Rect::new(10.0, 40.0, 1000.0, 600.0)
}

fn drawn(root: &Node) -> Vec<(PaneId, Rect)> {
    root.layout(area(), GAP).panes
}

fn split(root: &Node, target: PaneId, new: PaneId, axis: Axis) -> Node {
    let mut next = root.clone();
    assert!(next.split(target, new, axis), "the pane {target} is in the tree");
    next
}

fn after(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
}

/// Whether two rectangles are one, to a hundredth of a point (a time divided by a time is not exact in an f32).
fn near(a: Rect, b: Rect) -> bool {
    [(a.x, b.x), (a.y, b.y), (a.w, b.w), (a.h, b.h)].iter().all(|(a, b)| (a - b).abs() < 0.01)
}

fn slide_of(memory: &SplitMemory, pane: PaneId) -> Option<Slide> {
    memory.slides().into_iter().find(|slide| slide.pane == pane)
}

/// The memory has seen `before` at `start` and `next` one frame later (16 ms): the run, if any, begins at that frame.
fn after_the_key(before: &Node, next: &Node) -> (SplitMemory, Instant) {
    let start = Instant::now();
    let mut memory = SplitMemory::default();
    memory.look(TAB, None, &drawn(before), start);
    memory.look(TAB, None, &drawn(next), after(start, 16));
    (memory, after(start, 16))
}

#[test]
fn a_pane_that_stands_still_is_not_in_a_box() {
    let start = Instant::now();
    let mut memory = SplitMemory::default();
    let both = split(&Node::Leaf(1), 1, 2, Axis::Columns);
    memory.look(TAB, None, &drawn(&both), start);
    memory.look(TAB, None, &drawn(&both), after(start, 16));
    assert!(memory.slides().is_empty());
    assert_eq!(memory.runs(), 0, "the first frame has nothing before it, and the same panes again are no run");
}

#[test]
fn a_split_grows_the_new_pane_out_of_the_old_ones_far_edge_and_shrinks_the_old_one_to_what_is_left() {
    let one = Node::Leaf(1);
    let (before, panes) = (drawn(&one), drawn(&split(&one, 1, 2, Axis::Columns)));
    let (memory, _) = after_the_key(&one, &split(&one, 1, 2, Axis::Columns));
    let (old, new) = (slide_of(&memory, 1).expect("the old pane is in a box"), slide_of(&memory, 2).expect("the new pane is in a box"));
    assert_eq!((old.at, old.to), (before[0].1, panes[0].1), "the old pane begins as large as it was and ends where the tree puts it");
    let whole = before[0].1;
    assert_eq!(new.at, Rect::new(whole.right(), whole.y, 0.0, whole.h), "the new pane begins as a strip with no width at the old pane's far edge");
    assert_eq!(new.to, panes[1].1);
}

#[test]
fn a_split_below_grows_the_new_pane_out_of_the_bottom_edge() {
    let one = Node::Leaf(1);
    let next = split(&one, 1, 2, Axis::Rows);
    let (whole, panes) = (drawn(&one)[0].1, drawn(&next));
    let (memory, _) = after_the_key(&one, &next);
    let new = slide_of(&memory, 2).expect("the new pane is in a box");
    assert_eq!(new.at, Rect::new(whole.x, whole.bottom(), whole.w, 0.0), "a strip with no height at the bottom edge");
    assert_eq!(new.to, panes[1].1);
}

#[test]
fn a_pane_put_before_the_old_one_comes_out_of_the_near_edge() {
    let one = Node::Leaf(1);
    let (left, up) = (one.clone().insert_leaf(1, 2, Direction::Left, 0.5), one.clone().insert_leaf(1, 3, Direction::Up, 0.5));
    let whole = drawn(&one)[0].1;
    let (memory, _) = after_the_key(&one, &left);
    assert_eq!(slide_of(&memory, 2).expect("in a box").at, Rect::new(whole.x, whole.y, 0.0, whole.h), "from the left edge, with no width");
    let (memory, _) = after_the_key(&one, &up);
    assert_eq!(slide_of(&memory, 3).expect("in a box").at, Rect::new(whole.x, whole.y, whole.w, 0.0), "from the top edge, with no height");
}

#[test]
fn a_split_of_one_pane_of_several_moves_that_pane_and_the_new_one_and_no_other() {
    let two = split(&Node::Leaf(1), 1, 2, Axis::Columns);
    let next = split(&two, 2, 3, Axis::Rows);
    let parent = drawn(&two)[1].1;
    let (memory, _) = after_the_key(&two, &next);
    assert!(slide_of(&memory, 1).is_none(), "the pane that is not part of the split stands where it is");
    assert_eq!(slide_of(&memory, 2).expect("the old pane is in a box").at, parent);
    assert_eq!(slide_of(&memory, 3).expect("the new pane is in a box").at, Rect::new(parent.x, parent.bottom(), parent.w, 0.0));
}

#[test]
fn a_box_goes_the_way_that_the_zoom_goes_and_is_over_after_its_time() {
    let one = Node::Leaf(1);
    let next = split(&one, 1, 2, Axis::Columns);
    let (memory, begun) = after_the_key(&one, &next);
    let mut memory = memory;
    let (from, to) = (slide_of(&memory, 2).expect("in a box"), drawn(&next)[1].1);
    memory.look(TAB, None, &drawn(&next), after(begun, 110));
    let half = slide_of(&memory, 2).expect("still on its way at half the time");
    let way = eased_rect(from.at, to, 110.0 / SPLIT_TIME.as_millis() as f32);
    assert!(near(half.at, way), "the zoom's own arithmetic, not a copy of it: {:?} for {way:?}", half.at);
    assert!(half.at.w > 0.0 && half.at.w < to.w, "between nothing and what it will be: {half:?}");
    memory.look(TAB, None, &drawn(&next), begun + SPLIT_TIME);
    assert!(memory.slides().is_empty(), "when its time is up every pane is its card");
}

#[test]
fn the_two_boxes_of_a_split_are_never_over_each_other_and_pull_apart_to_the_gap() {
    let one = Node::Leaf(1);
    let next = split(&one, 1, 2, Axis::Columns);
    let (mut memory, begun) = after_the_key(&one, &next);
    for millis in [0, 30, 60, 110, 165, 215] {
        memory.look(TAB, None, &drawn(&next), after(begun, millis));
        let (old, new) = (slide_of(&memory, 1).expect("in a box"), slide_of(&memory, 2).expect("in a box"));
        let between = new.at.x - old.at.right();
        assert!(between >= -0.01 && between <= GAP + 0.01, "after {millis} ms the boxes are {between} apart, and never over each other");
        assert!((new.at.right() - drawn(&one)[0].1.right()).abs() < 0.01, "the new box keeps the old pane's far edge for its own");
    }
}

#[test]
fn a_close_grows_the_neighbour_into_the_freed_room() {
    let two = split(&Node::Leaf(1), 1, 2, Axis::Columns);
    let one = two.clone().remove(2).expect("a pane is left");
    let (before, after_close) = (drawn(&two), drawn(&one));
    let (memory, _) = after_the_key(&two, &one);
    let neighbour = slide_of(&memory, 1).expect("the neighbour is in a box");
    assert_eq!((neighbour.at, neighbour.to), (before[0].1, after_close[0].1), "it begins as large as it was and ends with all the room");
    assert!(slide_of(&memory, 2).is_none(), "the closed pane is not drawn: its program ends at once, only the room moves");
}

#[test]
fn a_close_among_three_moves_only_the_pane_that_takes_the_room() {
    let three = split(&split(&Node::Leaf(1), 1, 2, Axis::Columns), 2, 3, Axis::Columns);
    let two = three.clone().remove(2).expect("panes are left");
    let (memory, _) = after_the_key(&three, &two);
    let third = slide_of(&memory, 3).expect("the pane beside the closed one grows into its room");
    assert_eq!((third.at, third.to), (drawn(&three)[2].1, drawn(&two)[1].1));
    assert!(slide_of(&memory, 1).is_none(), "the pane that has the same place stands still");
    assert!(slide_of(&memory, 2).is_none());
}

#[test]
fn a_pane_swapped_for_another_moves_nothing() {
    let two = split(&Node::Leaf(1), 1, 2, Axis::Columns);
    let mut swapped = two.clone();
    assert!(swapped.replace(2, 9), "a Thread for a Terminal is the same place for another pane");
    let (memory, _) = after_the_key(&two, &swapped);
    assert!(memory.slides().is_empty());
    assert_eq!(memory.runs(), 0);
}

#[test]
fn the_same_panes_in_other_places_are_no_run_a_window_made_larger_or_a_divider_dragged_move_by_themselves() {
    let two = split(&Node::Leaf(1), 1, 2, Axis::Columns);
    let start = Instant::now();
    let mut memory = SplitMemory::default();
    memory.look(TAB, None, &drawn(&two), start);
    let larger = two.layout(Rect::new(10.0, 40.0, 1400.0, 800.0), GAP).panes;
    memory.look(TAB, None, &larger, after(start, 16));
    assert!(memory.slides().is_empty());
    assert_eq!(memory.runs(), 0);
}

#[test]
fn a_zoom_that_came_or_went_is_left_to_the_zoom() {
    let two = split(&Node::Leaf(1), 1, 2, Axis::Columns);
    let (start, whole) = (Instant::now(), Rect::new(10.0, 40.0, 1000.0, 600.0));
    let mut memory = SplitMemory::default();
    memory.look(TAB, None, &drawn(&two), start);
    memory.look(TAB, Some(1), &[(1, whole)], after(start, 16));
    assert!(memory.slides().is_empty(), "the pane that was zoomed grows by the zoom: no other box takes it");
    memory.look(TAB, None, &drawn(&two), after(start, 400));
    assert!(memory.slides().is_empty(), "and the pane that was behind it is put back by the zoom, it does not bud out of the one that was zoomed");
    assert_eq!(memory.runs(), 0);
}

#[test]
fn another_tab_in_front_drops_the_run_and_a_tab_that_comes_is_not_a_split_of_the_one_that_went() {
    let one = Node::Leaf(1);
    let next = split(&one, 1, 2, Axis::Columns);
    let (mut memory, begun) = after_the_key(&one, &next);
    assert!(!memory.slides().is_empty(), "a run is on");
    let elsewhere = split(&split(&one, 1, 4, Axis::Columns), 4, 5, Axis::Rows);
    memory.look(TAB + 1, None, &drawn(&elsewhere), after(begun, 40));
    assert!(memory.slides().is_empty(), "the run belonged to the tab that went");
    memory.look(TAB, None, &drawn(&next), after(begun, 80));
    assert!(memory.slides().is_empty(), "back in the tab, nothing is on: the panes are where the tree puts them");
    assert_eq!(memory.runs(), 1);
}

#[test]
fn a_second_split_begins_from_where_the_first_has_got_to() {
    let one = Node::Leaf(1);
    let two = split(&one, 1, 2, Axis::Columns);
    let three = split(&two, 2, 3, Axis::Columns);
    let (mut memory, begun) = after_the_key(&one, &two);
    memory.look(TAB, None, &drawn(&two), after(begun, 95));
    let (old, new) = (slide_of(&memory, 1).expect("on its way"), slide_of(&memory, 2).expect("on its way"));
    assert!(old.at != old.to && new.at != new.to, "the first split is not over yet");
    // The second is drawn on the next frame: what each pane was shown at is where each pane begins, with no jump on the frame it comes.
    memory.look(TAB, None, &drawn(&three), after(begun, 111));
    let (second_old, second_new, bud) =
        (slide_of(&memory, 1).expect("still moving"), slide_of(&memory, 2).expect("in a box"), slide_of(&memory, 3).expect("the new pane is in a box"));
    assert_eq!(second_old.at, old.at, "the first pane goes on from where it was shown");
    assert_eq!(second_new.at, new.at, "the pane that is split again goes on from where it was shown");
    assert_eq!(bud.at, Rect::new(new.at.right(), new.at.y, 0.0, new.at.h), "the new pane buds out of the far edge of that box, not of the place the first split was heading for");
    assert_eq!(memory.runs(), 2);
}

#[test]
fn a_window_resized_on_the_way_ends_in_the_layout_that_it_is_drawn_in() {
    let one = Node::Leaf(1);
    let two = split(&one, 1, 2, Axis::Columns);
    let (mut memory, begun) = after_the_key(&one, &two);
    let larger = two.layout(Rect::new(10.0, 40.0, 1400.0, 800.0), GAP).panes;
    memory.look(TAB, None, &larger, after(begun, 60));
    assert_eq!(memory.runs(), 1, "a resize is no run of its own: the run that is on goes on");
    let (old, new) = (slide_of(&memory, 1).expect("on its way"), slide_of(&memory, 2).expect("on its way"));
    assert_eq!((old.to, new.to), (larger[0].1, larger[1].1), "it is going to where the layout puts the panes now");
    memory.look(TAB, None, &larger, begun + SPLIT_TIME);
    assert!(memory.slides().is_empty(), "and when it is over every pane is where the layout of that frame puts it");
}

#[test]
fn the_same_frame_asked_twice_begins_one_run() {
    let one = Node::Leaf(1);
    let two = split(&one, 1, 2, Axis::Columns);
    let (mut memory, begun) = after_the_key(&one, &two);
    memory.look(TAB, None, &drawn(&two), begun);
    memory.look(TAB, None, &drawn(&two), begun);
    assert_eq!(memory.runs(), 1);
    assert_eq!(memory.slides().len(), 2);
}

#[test]
fn a_new_pane_that_is_not_beside_the_old_one_comes_whole_and_the_old_one_still_moves() {
    let start = Instant::now();
    let mut memory = SplitMemory::default();
    memory.look(TAB, None, &[(1, Rect::new(0.0, 0.0, 100.0, 100.0))], start);
    memory.look(TAB, None, &[(1, Rect::new(0.0, 0.0, 40.0, 40.0)), (2, Rect::new(50.0, 50.0, 50.0, 50.0))], after(start, 16));
    assert!(slide_of(&memory, 2).is_none(), "a place that is neither beside nor under the old pane has no edge to come out of");
    assert!(slide_of(&memory, 1).is_some());
}

#[test]
fn the_time_is_the_zooms_and_about_a_fifth_of_a_second() {
    assert_eq!(SPLIT_TIME, ZOOM_TIME);
    assert!(SPLIT_TIME >= Duration::from_millis(150) && SPLIT_TIME <= Duration::from_millis(300), "Tern's is 0.2 s: {SPLIT_TIME:?}");
}

#[test]
fn a_frame_is_asked_for_only_while_a_box_is_on_its_way_and_never_where_the_clock_is_stepped_by_hand() {
    let one = Node::Leaf(1);
    let next = split(&one, 1, 2, Axis::Columns);
    let (mut memory, begun) = after_the_key(&one, &next);
    assert!(asks_for_frame(&memory.slides(), false), "a box is on its way");
    assert!(!asks_for_frame(&memory.slides(), true), "the stepped clock is moved by hand and draws the frames it wants");
    memory.look(TAB, None, &drawn(&next), begun + SPLIT_TIME);
    assert!(!asks_for_frame(&memory.slides(), false), "when the last box is drawn there is no more to ask for");
    assert!(!asks_for_frame(&[], false), "a tab at rest asks for none");
}
