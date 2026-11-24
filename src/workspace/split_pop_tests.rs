//! A pane that comes in and a pane that goes out, as arithmetic of rectangles and instants (`split_motion.rs`): no window, the real layout tree puts
//! the panes. What is read here is how the pieces behave, never how many points or how many milliseconds: a new pane grows about its own centre
//! and comes clear, a closed one shrinks and clears, the panes that were there ride the spring of the table and stay in the tab.

use super::split_motion::{BoxKind, Slide, SplitMemory};
use super::zoom::{quad, rect_of};
use super::*;
use crate::design::springs::{self, Glide};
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

fn place_of(root: &Node, pane: PaneId) -> Rect {
    drawn(root).into_iter().find(|(id, _)| *id == pane).unwrap_or_else(|| panic!("the pane {pane} is drawn")).1
}

/// The memory has seen `before` at `start` and `next` one frame later (16 ms): the run, if any, begins at that frame.
fn after_the_key(before: &Node, next: &Node) -> (SplitMemory, Instant) {
    run_from(Instant::now(), before, next)
}

fn run_from(start: Instant, before: &Node, next: &Node) -> (SplitMemory, Instant) {
    let mut memory = SplitMemory::default();
    memory.look(TAB, None, &drawn(before), start);
    memory.look(TAB, None, &drawn(next), after(start, 16));
    (memory, after(start, 16))
}

#[test]
fn a_new_pane_comes_in_at_its_own_place_smaller_than_it_will_be_and_about_its_own_centre() {
    let one = Node::Leaf(1);
    let cases = [
        ("beside", split(&one, 1, 2, Axis::Columns), 2),
        ("below", split(&one, 1, 2, Axis::Rows), 2),
        ("before", one.clone().insert_leaf(1, 3, Direction::Left, 0.5), 3),
        ("above", one.clone().insert_leaf(1, 4, Direction::Up, 0.5), 4),
    ];
    for (name, next, new) in cases {
        let (memory, _) = after_the_key(&one, &next);
        let place = place_of(&next, new);
        let slide = slide_of(&memory, new).unwrap_or_else(|| panic!("{name}: the new pane is in a box"));
        assert_eq!(slide.kind, BoxKind::Pop, "{name}");
        assert_eq!(slide.to, place, "{name}: it is going to its own place");
        assert!(slide.at.w < place.w && slide.at.h < place.h, "{name}: it comes in smaller than it will be: {:?} of {place:?}", slide.at);
        assert!(slide.at.w > place.w * 0.5 && slide.at.h > place.h * 0.5, "{name}: and it is a pane and not a speck: {:?} of {place:?}", slide.at);
        let (a, b) = (slide.at.center(), place.center());
        assert!((a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01, "{name}: about its own centre: {a:?} of {b:?}");
    }
}

#[test]
fn a_new_pane_is_not_seen_when_it_comes_and_is_whole_before_its_box_is_gone_and_the_panes_that_were_there_stay_whole() {
    let one = Node::Leaf(1);
    let next = split(&one, 1, 2, Axis::Columns);
    let (mut memory, begun) = after_the_key(&one, &next);
    let (old, new) = (slide_of(&memory, 1).expect("the old pane is in a box"), slide_of(&memory, 2).expect("the new pane is in a box"));
    assert_eq!((old.kind, new.kind), (BoxKind::Glide, BoxKind::Pop));
    assert_eq!(new.clear, 0.0, "a new pane is not seen on the frame that it comes in");
    assert_eq!(old.clear, 1.0, "the pane that was there is whole all the way");
    let mut last = 0.0;
    for millis in (8..=1200).step_by(8) {
        memory.look(TAB, None, &drawn(&next), after(begun, millis));
        if let Some(old) = slide_of(&memory, 1) {
            assert_eq!(old.clear, 1.0, "at {millis} ms");
        }
        let Some(new) = slide_of(&memory, 2) else { break };
        assert!(new.clear >= last, "it only comes clearer: {last} and then {} at {millis} ms", new.clear);
        last = new.clear;
    }
    assert_eq!(last, 1.0, "it is whole before its box is gone");
}

#[test]
fn the_panes_that_were_there_go_to_their_places_on_the_spring_of_the_table_and_end_exactly_there() {
    let one = Node::Leaf(1);
    let next = split(&one, 1, 2, Axis::Columns);
    let (mut memory, begun) = after_the_key(&one, &next);
    let (from, to) = (place_of(&one, 1), place_of(&next, 1));
    let table = Glide::between(springs::PANE, quad(from), quad(to), begun);
    for millis in [20, 60, 110, 160, 240, 400] {
        let now = after(begun, millis);
        memory.look(TAB, None, &drawn(&next), now);
        let old = slide_of(&memory, 1).unwrap_or_else(|| panic!("still on its way at {millis} ms"));
        assert!(near(old.at, rect_of(table.at(now))), "the table's own arithmetic, not a copy of it: {:?} for {:?} at {millis} ms", old.at, rect_of(table.at(now)));
    }
    memory.look(TAB, None, &drawn(&next), after(begun, 3000));
    assert!(memory.slides().is_empty(), "when it is over every pane is its card, where the tree puts it");
}

#[test]
fn a_closed_pane_goes_out_where_it_stood_shrinking_and_clearing_and_is_gone_before_the_neighbour_has_its_room() {
    let two = split(&Node::Leaf(1), 1, 2, Axis::Columns);
    let one = two.clone().remove(2).expect("a pane is left");
    let closed = place_of(&two, 2);
    let (mut memory, begun) = after_the_key(&two, &one);
    let out = slide_of(&memory, 2).expect("the closed pane is in a box");
    assert_eq!(out.kind, BoxKind::Out);
    assert!(near(out.at, closed) && out.clear == 1.0, "it begins as it stood, and whole: {:?} of {closed:?}", out.at);
    let (mut width, mut clear, mut gone) = (out.at.w, out.clear, None);
    for millis in (8..=1200).step_by(8) {
        memory.look(TAB, None, &drawn(&one), after(begun, millis));
        let Some(out) = slide_of(&memory, 2) else {
            gone = Some(millis);
            break;
        };
        assert!(out.at.w <= width + 0.001 && out.clear <= clear + 0.001, "it only shrinks and clears: {width} and {clear}, then {:?} at {millis} ms", out);
        let (a, b) = (out.at.center(), closed.center());
        assert!((a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01, "it shrinks about its own centre, where it stood: {a:?} of {b:?}");
        (width, clear) = (out.at.w, out.clear);
    }
    let gone = gone.expect("the box of a closed pane is gone");
    assert!(width < closed.w && clear < 1.0, "it did shrink and clear before it went: {width} of {} and {clear}", closed.w);
    assert!(slide_of(&memory, 1).is_some(), "the neighbour is still on its way when the closed pane has gone, after {gone} ms");
}

#[test]
fn a_pane_closed_while_it_comes_in_goes_out_from_the_box_and_the_clearness_it_had() {
    let one = Node::Leaf(1);
    let two = split(&one, 1, 2, Axis::Columns);
    let (mut memory, begun) = after_the_key(&one, &two);
    memory.look(TAB, None, &drawn(&two), after(begun, 60));
    let coming = slide_of(&memory, 2).expect("the new pane is coming in");
    assert!(coming.clear > 0.0 && coming.clear < 1.0, "it is half way to clear: {coming:?}");
    memory.look(TAB, None, &drawn(&one), after(begun, 60));
    let out = slide_of(&memory, 2).expect("and now it goes out");
    assert_eq!(out.kind, BoxKind::Out);
    assert!(near(out.at, coming.at), "from the box it was in: {:?} of {:?}", out.at, coming.at);
    assert!((out.clear - coming.clear).abs() < 1e-6, "and as clear as it was: {} of {}", out.clear, coming.clear);
}

#[test]
fn a_second_split_turns_what_is_on_its_way_where_it_is_and_a_pane_that_is_coming_in_goes_on_coming_in() {
    let one = Node::Leaf(1);
    let two = split(&one, 1, 2, Axis::Columns);
    let three = split(&two, 2, 3, Axis::Rows);
    let start = Instant::now();
    let (mut memory, begun) = run_from(start, &one, &two);
    let (mut alone, _) = run_from(start, &one, &two);
    // The second split is drawn on a frame 95 ms into the first: the panes that the first split moves are where they would be without the second.
    memory.look(TAB, None, &drawn(&two), after(begun, 79));
    alone.look(TAB, None, &drawn(&two), after(begun, 79));
    memory.look(TAB, None, &drawn(&three), after(begun, 95));
    alone.look(TAB, None, &drawn(&two), after(begun, 95));
    for pane in [1, 2] {
        let (turned, straight) = (slide_of(&memory, pane).expect("still on its way"), slide_of(&alone, pane).expect("on its way"));
        assert!(near(turned.at, straight.at), "pane {pane} goes on from where it is, with no jump: {:?} of {:?}", turned.at, straight.at);
        assert_eq!(turned.clear, straight.clear, "pane {pane} does not begin to come clear again");
    }
    let second = slide_of(&memory, 2).expect("the pane that is split again");
    assert_eq!((second.kind, second.to), (BoxKind::Pop, place_of(&three, 2)), "it goes on coming in, to its new place");
    let bud = slide_of(&memory, 3).expect("the new pane is in a box");
    assert_eq!((bud.kind, bud.clear), (BoxKind::Pop, 0.0), "and the new pane comes in as any: {bud:?}");
    assert_eq!(memory.runs(), 2);
    memory.look(TAB, None, &drawn(&three), after(begun, 3000));
    assert!(memory.slides().is_empty(), "and when it is over every pane is its card");
}

#[test]
fn the_boxes_are_given_in_the_order_they_are_drawn_in_a_pane_that_went_out_first_and_one_that_came_in_last() {
    let three = split(&split(&Node::Leaf(1), 1, 2, Axis::Columns), 2, 3, Axis::Columns);
    let two = three.clone().remove(2).expect("panes are left");
    let (memory, _) = after_the_key(&three, &two);
    let kinds: Vec<(PaneId, BoxKind)> = memory.slides().iter().map(|slide| (slide.pane, slide.kind)).collect();
    assert_eq!(kinds, [(2, BoxKind::Out), (3, BoxKind::Glide)], "what went out is under the pane that takes its room");
    // A pane put before the old one comes first in the tab, and is drawn over it all the same.
    let one = Node::Leaf(1);
    let before = one.clone().insert_leaf(1, 5, Direction::Left, 0.5);
    assert_eq!(drawn(&before)[0].0, 5, "the new pane is the first of the tab");
    let (memory, _) = after_the_key(&one, &before);
    let kinds: Vec<(PaneId, BoxKind)> = memory.slides().iter().map(|slide| (slide.pane, slide.kind)).collect();
    assert_eq!(kinds, [(1, BoxKind::Glide), (5, BoxKind::Pop)], "what came in is over the pane that gives way");
}

#[test]
fn no_box_goes_out_of_the_tab_on_the_way_though_the_spring_runs_a_little_past_its_end() {
    let two = split(&Node::Leaf(1), 1, 2, Axis::Columns);
    let one = two.clone().remove(2).expect("a pane is left");
    let whole = place_of(&one, 1);
    let (mut memory, begun) = after_the_key(&two, &one);
    // The table's own spring does go past the far edge: this is not a test of a spring that stays inside.
    let spring = Glide::between(springs::PANE, quad(place_of(&two, 1)), quad(whole), begun);
    let past = (0..1200).map(|millis| rect_of(spring.at(after(begun, millis))).right()).fold(f32::MIN, f32::max);
    assert!(past > whole.right() + 0.5, "the spring runs past the tab's edge: {past} of {}", whole.right());
    for millis in (0..=1200).step_by(4) {
        memory.look(TAB, None, &drawn(&one), after(begun, millis));
        for slide in memory.slides() {
            let at = slide.at;
            assert!(at.x >= whole.x - 0.01 && at.right() <= whole.right() + 0.01 && at.y >= whole.y - 0.01 && at.bottom() <= whole.bottom() + 0.01, "{slide:?} is out of the tab {whole:?} at {millis} ms");
        }
    }
}

#[test]
fn a_run_is_over_within_a_second_for_a_tab_the_size_of_a_screen_and_leaves_nothing_behind() {
    let one = Node::Leaf(1);
    let two = split(&one, 1, 2, Axis::Columns);
    let four = split(&split(&two, 1, 3, Axis::Rows), 2, 4, Axis::Rows);
    for (name, before, next) in [("a split", &one, &two), ("a close", &two, &one), ("a split of a split", &two, &four), ("a close of two", &four, &two)] {
        let (mut memory, begun) = after_the_key(before, next);
        assert!(!memory.slides().is_empty(), "{name}: a run is on");
        let over = (8..=2000u64).step_by(8).find(|millis| {
            memory.look(TAB, None, &drawn(next), after(begun, *millis));
            memory.slides().is_empty()
        });
        let over = over.unwrap_or_else(|| panic!("{name}: the run does not end"));
        assert!(over < 1000, "{name}: a run of {over} ms is longer than a pane on its way holds the eye");
    }
}
