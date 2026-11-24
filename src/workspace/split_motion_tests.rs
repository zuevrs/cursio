//! What a split and a close begin, as arithmetic of rectangles and instants (`split_motion.rs`): no window, the real layout tree puts the panes.

use super::split_motion::{BoxKind, Slide, SplitMemory, asks_for_frame};
use super::*;
use crate::layout::{Axis, Node};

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

fn slide_of(memory: &SplitMemory, pane: PaneId) -> Option<Slide> {
    memory.slides().into_iter().find(|slide| slide.pane == pane)
}

/// Whether two rectangles are one, to a hundredth of a point (a spring at its first moment is its start, give or take the last bit of an f32).
fn near(a: Rect, b: Rect) -> bool {
    [(a.x, b.x), (a.y, b.y), (a.w, b.w), (a.h, b.h)].iter().all(|(a, b)| (a - b).abs() < 0.01)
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
fn a_split_moves_the_old_pane_from_where_it_was_to_what_is_left_and_the_new_pane_comes_in_at_its_own_place() {
    let one = Node::Leaf(1);
    let next = split(&one, 1, 2, Axis::Columns);
    let (before, panes) = (drawn(&one), drawn(&next));
    let (memory, _) = after_the_key(&one, &next);
    let (old, new) = (slide_of(&memory, 1).expect("the old pane is in a box"), slide_of(&memory, 2).expect("the new pane is in a box"));
    assert!(near(old.at, before[0].1), "the old pane begins as large as it was: {:?} of {:?}", old.at, before[0].1);
    assert_eq!((old.to, old.kind), (panes[0].1, BoxKind::Glide), "and ends where the tree puts it");
    assert_eq!((new.to, new.kind), (panes[1].1, BoxKind::Pop), "the new pane is going to its place, and comes in there");
}

#[test]
fn a_split_of_one_pane_of_several_moves_that_pane_and_the_new_one_and_no_other() {
    let two = split(&Node::Leaf(1), 1, 2, Axis::Columns);
    let next = split(&two, 2, 3, Axis::Rows);
    let parent = drawn(&two)[1].1;
    let (memory, _) = after_the_key(&two, &next);
    assert!(slide_of(&memory, 1).is_none(), "the pane that is not part of the split stands where it is");
    let old = slide_of(&memory, 2).expect("the old pane is in a box");
    assert!(near(old.at, parent), "it begins as large as it was: {:?} of {parent:?}", old.at);
    assert_eq!(slide_of(&memory, 3).expect("the new pane is in a box").kind, BoxKind::Pop);
}

#[test]
fn a_close_grows_the_neighbour_into_the_freed_room_and_the_closed_pane_goes_out_in_its_place() {
    let two = split(&Node::Leaf(1), 1, 2, Axis::Columns);
    let one = two.clone().remove(2).expect("a pane is left");
    let (before, after_close) = (drawn(&two), drawn(&one));
    let (memory, _) = after_the_key(&two, &one);
    let neighbour = slide_of(&memory, 1).expect("the neighbour is in a box");
    assert!(near(neighbour.at, before[0].1), "it begins as large as it was: {:?} of {:?}", neighbour.at, before[0].1);
    assert_eq!(neighbour.to, after_close[0].1, "and ends with all the room");
    let closed = slide_of(&memory, 2).expect("the closed pane is a box that goes out");
    assert_eq!((closed.kind, closed.to), (BoxKind::Out, before[1].1), "only its place is left of it: its program ends at once");
}

#[test]
fn a_close_among_three_moves_only_the_pane_that_takes_the_room() {
    let three = split(&split(&Node::Leaf(1), 1, 2, Axis::Columns), 2, 3, Axis::Columns);
    let two = three.clone().remove(2).expect("panes are left");
    let (memory, _) = after_the_key(&three, &two);
    let third = slide_of(&memory, 3).expect("the pane beside the closed one grows into its room");
    assert!(near(third.at, drawn(&three)[2].1), "it begins as large as it was: {:?}", third.at);
    assert_eq!(third.to, drawn(&two)[1].1);
    assert!(slide_of(&memory, 1).is_none(), "the pane that has the same place stands still");
    assert_eq!(slide_of(&memory, 2).expect("the closed pane goes out").kind, BoxKind::Out);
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
    assert!(memory.slides().is_empty(), "and the pane that was behind it is put back by the zoom, it does not come in beside the one that was zoomed");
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
fn a_window_resized_on_the_way_ends_in_the_layout_that_it_is_drawn_in() {
    let one = Node::Leaf(1);
    let two = split(&one, 1, 2, Axis::Columns);
    let (mut memory, begun) = after_the_key(&one, &two);
    let larger = two.layout(Rect::new(10.0, 40.0, 1400.0, 800.0), GAP).panes;
    memory.look(TAB, None, &larger, after(begun, 60));
    assert_eq!(memory.runs(), 1, "a resize is no run of its own: the run that is on goes on");
    let (old, new) = (slide_of(&memory, 1).expect("on its way"), slide_of(&memory, 2).expect("on its way"));
    assert_eq!((old.to, new.to), (larger[0].1, larger[1].1), "it is going to where the layout puts the panes now");
    memory.look(TAB, None, &larger, after(begun, 3000));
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
fn a_new_pane_comes_in_wherever_it_stands_beside_the_old_one_or_not_and_the_old_one_still_moves() {
    let start = Instant::now();
    let mut memory = SplitMemory::default();
    memory.look(TAB, None, &[(1, Rect::new(0.0, 0.0, 100.0, 100.0))], start);
    memory.look(TAB, None, &[(1, Rect::new(0.0, 0.0, 40.0, 40.0)), (2, Rect::new(50.0, 50.0, 50.0, 50.0))], after(start, 16));
    assert_eq!(slide_of(&memory, 2).expect("the new pane comes in in its place").kind, BoxKind::Pop);
    assert!(slide_of(&memory, 1).is_some());
}

#[test]
fn a_frame_is_asked_for_only_while_a_box_is_on_its_way_and_never_where_the_clock_is_stepped_by_hand() {
    let one = Node::Leaf(1);
    let next = split(&one, 1, 2, Axis::Columns);
    let (mut memory, begun) = after_the_key(&one, &next);
    assert!(asks_for_frame(&memory.slides(), false), "a box is on its way");
    assert!(!asks_for_frame(&memory.slides(), true), "the stepped clock is moved by hand and draws the frames it wants");
    memory.look(TAB, None, &drawn(&next), after(begun, 3000));
    assert!(!asks_for_frame(&memory.slides(), false), "when the last box is drawn there is no more to ask for");
    assert!(!asks_for_frame(&[], false), "a tab at rest asks for none");
}
