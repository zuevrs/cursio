use super::*;

fn leaf(id: u32) -> Node {
    Node::Leaf(id)
}

fn cols(first: Node, second: Node, ratio: f32) -> Node {
    Node::Split { axis: Axis::Columns, ratio, placed: false, first: Box::new(first), second: Box::new(second) }
}

fn rows_split(first: Node, second: Node, ratio: f32) -> Node {
    Node::Split { axis: Axis::Rows, ratio, placed: false, first: Box::new(first), second: Box::new(second) }
}

fn row(id: u64, root: Node) -> Row {
    Row { id, focused: root.leaves()[0], root, name: None, kept_with: None, pinned: false, zoomed: None }
}

fn ids(rows: &[Row]) -> Vec<u64> {
    rows.iter().map(|row| row.id).collect()
}

fn panes(row: &Row) -> Vec<u32> {
    let mut panes = row.root.leaves();
    panes.sort_unstable();
    panes
}

fn all_panes(rows: &[Row]) -> Vec<u32> {
    let mut all: Vec<u32> = rows.iter().flat_map(|row| row.root.leaves()).collect();
    all.sort_unstable();
    all
}

/// Three tabs: 1 | 2 in the first, 3 alone in the second, 4 alone in the third.
fn three() -> (Vec<Row>, usize, u64) {
    (vec![row(10, cols(leaf(1), leaf(2), 0.3)), row(11, leaf(3)), row(12, leaf(4))], 0, 100)
}

#[test]
fn two_panes_of_different_tabs_stand_side_by_side_in_a_tab_that_follows_the_first() {
    let (mut rows, mut active, mut next) = three();
    let compare = begin(&mut rows, &mut active, &mut next, 1, 3).expect("two tabs");
    assert_eq!(ids(&rows), vec![10, 100, 12], "the tab of pane 3 was all it had and left the row; the comparison stands after the first tab");
    assert_eq!(active, 1);
    assert_eq!(next, 101);
    assert_eq!(compare.tab, 100);
    assert_eq!(compare.front, 10);
    let here = &rows[1];
    assert_eq!(here.root.leaves(), vec![1, 3], "pane 1 first, and the two are in one row");
    assert_eq!(here.focused, 1, "the keyboard is in the first");
    assert_eq!(panes(&rows[0]), vec![2], "the tab that had company keeps it and closes ranks");
    assert_eq!(rows[0].focused, 2, "the keyboard of that tab went to the pane that stayed");
}

#[test]
fn panes_of_one_tab_and_panes_that_are_not_in_any_tab_are_refused() {
    let (mut rows, mut active, mut next) = three();
    assert_eq!(begin(&mut rows, &mut active, &mut next, 1, 2).unwrap_err(), Refused::SameTab);
    assert_eq!(begin(&mut rows, &mut active, &mut next, 1, 1).unwrap_err(), Refused::NoPane);
    assert_eq!(begin(&mut rows, &mut active, &mut next, 1, 99).unwrap_err(), Refused::NoPane);
    assert_eq!(ids(&rows), vec![10, 11, 12], "nothing moved");
    assert_eq!(next, 100);
}

#[test]
fn the_end_puts_everything_back_as_it_was() {
    let (mut rows, mut active, mut next) = three();
    rows[0].zoomed = Some(1);
    rows[0].focused = 2;
    rows[1].name = Some("logs".to_string());
    rows[1].kept_with = Some(PathBuf::from("/p"));
    let before = rows.clone();
    let compare = begin(&mut rows, &mut active, &mut next, 1, 3).unwrap();
    let left = end(&mut rows, &mut active, &mut next, &compare);
    assert_eq!(left, Left { back: vec![1], remade: vec![3], left_alone: vec![], stays: false });
    assert_eq!(ids(&rows), ids(&before), "the same tabs in the same order, with their own numbers");
    assert!(crate::named_layouts::same_shape(&rows[0].root, &before[0].root), "the shape and the shares of the first tab");
    assert_eq!(rows[0].focused, 2);
    assert_eq!(rows[0].zoomed, Some(1));
    assert_eq!(rows[1].name.as_deref(), Some("logs"));
    assert_eq!(rows[1].kept_with, before[1].kept_with);
    assert_eq!(rows[1].focused, 3);
    assert_eq!(active, 0, "the tab that was in front is in front");
}

fn frame(pane: u32, corner: &str) -> FloatState {
    FloatState { pane, cwd: None, corner: corner.to_string(), size: Some((0.3, 0.4)), owner: Some(2), home: None, minimized: false }
}

#[test]
fn the_panes_that_floated_over_the_tabs_float_again_when_the_panes_are_home_and_nothing_is_lost() {
    // The window docked pane 5 (floating over the first tab) and pane 6 (over the last) before the comparison began, and the first tab had pane 2 zoomed.
    let (mut rows, mut active, mut next) = (vec![row(10, cols(leaf(1), cols(leaf(2), leaf(5), 0.5), 0.5)), row(11, leaf(3)), row(12, cols(leaf(4), leaf(6), 0.5))], 0, 100);
    let mut compare = begin(&mut rows, &mut active, &mut next, 1, 3).unwrap();
    compare.floated = vec![Floated { tab: 10, frames: vec![frame(5, "top-left")], zoomed: Some(2) }, Floated { tab: 12, frames: vec![frame(6, "bottom-left")], zoomed: None }];
    end(&mut rows, &mut active, &mut next, &compare);
    let floating = float_again(&mut rows, &compare);
    assert_eq!(floating.iter().map(|(tab, float)| (*tab, float.pane, float.frame.corner.as_str())).collect::<Vec<_>>(), vec![(10, 5, "top-left"), (12, 6, "bottom-left")]);
    assert_eq!(floating[0].1.frame.owner, Some(2), "a float names the pane it floated over where that pane is in its tab");
    assert_eq!(panes(&rows[0]), vec![1, 2], "a float is in no arrangement");
    assert_eq!(panes(&rows[2]), vec![4]);
    assert_eq!(rows[0].zoomed, Some(2), "the zoom that docking let go is back");
    assert_eq!(all_panes(&rows).into_iter().chain(floating.iter().map(|(_, float)| float.pane)).count(), 6, "every pane is in a tab or floats over one");
}

#[test]
fn only_a_pane_that_is_in_the_tab_floats_again_and_the_keyboard_is_never_in_a_pane_that_is_put_away() {
    let (mut rows, mut active, mut next) = (vec![row(10, cols(leaf(1), cols(leaf(2), leaf(5), 0.5), 0.5)), row(11, leaf(3)), row(12, leaf(4))], 0, 100);
    // The keyboard of the first tab was in pane 5 before the comparison began, and the tab had pane 1 zoomed.
    rows[0].focused = 5;
    rows[0].zoomed = Some(1);
    let mut compare = begin(&mut rows, &mut active, &mut next, 1, 3).unwrap();
    // Pane 5 floated, put away (a pane that has the keyboard never is, which the window sees to); pane 7 is a pane that the tab does not have; the tab had pane 2 zoomed before it was docked.
    let away = FloatState { minimized: true, ..frame(5, "top-left") };
    compare.floated = vec![Floated { tab: 10, frames: vec![away, frame(7, "top-right")], zoomed: Some(2) }];
    end(&mut rows, &mut active, &mut next, &compare);
    let floating = float_again(&mut rows, &compare);
    assert_eq!(floating.len(), 1, "only a pane that is in the tab floats");
    assert!(!floating[0].1.frame.minimized, "the pane that has the keyboard is drawn");
    assert_eq!(rows[0].focused, 5, "the keyboard is in the float that had it");
    assert_eq!(rows[0].zoomed, Some(1), "a tab that has a pane zoomed keeps that one");
    // A tab that is not there any more has nothing to float over.
    let mut gone = compare.clone();
    gone.floated = vec![Floated { tab: 99, frames: vec![frame(5, "top-left")], zoomed: None }];
    assert!(float_again(&mut rows, &gone).is_empty());
}

#[test]
fn what_was_changed_in_a_tab_while_a_pane_was_away_is_kept_when_the_pane_comes_back() {
    let (mut rows, mut active, mut next) = three();
    let compare = begin(&mut rows, &mut active, &mut next, 1, 3).unwrap();
    // Meanwhile a pane 5 was opened beside pane 2 in the first tab.
    rows[0].root = rows[0].root.clone().insert_leaf(2, 5, Direction::Down, 0.5);
    let left = end(&mut rows, &mut active, &mut next, &compare);
    assert_eq!(left.back, vec![1]);
    assert_eq!(panes(&rows[0]), vec![1, 2, 5], "the pane is back, and the pane that was opened stays");
    // Pane 1 stood to the left of pane 2: it is against the left of it again.
    let layout = rows[0].root.layout(crate::layout::Rect::new(0.0, 0.0, 1000.0, 600.0), 0.0);
    let (one, two) = (layout.rect_of(1).unwrap(), layout.rect_of(2).unwrap());
    assert!(one.x < two.x && (one.y - two.y).abs() < 600.0, "pane 1 is left of pane 2");
}

#[test]
fn closing_the_neighbour_of_an_absent_pane_keeps_the_surviving_split() {
    let home = rows_split(leaf(1), cols(leaf(2), leaf(3), 0.6), 0.4);
    let mut rows = vec![row(10, home), row(11, leaf(4))];
    let (mut active, mut next) = (0, 100);
    let compare = begin(&mut rows, &mut active, &mut next, 1, 4).unwrap();
    rows[0].root = rows[0].root.clone().remove(2).unwrap();
    rows[0].focused = 3;
    end(&mut rows, &mut active, &mut next, &compare);
    assert!(same_shape(&rows[0].root, &rows_split(leaf(1), leaf(3), 0.4)));
    assert_eq!(rows[0].focused, 1);
    assert_eq!(ids(&rows), [10, 11]);
    assert_eq!(all_panes(&rows), [1, 3, 4]);
}

#[test]
fn a_pane_that_was_closed_while_comparing_is_not_brought_back_and_the_other_goes_home() {
    let (mut rows, mut active, mut next) = three();
    let compare = begin(&mut rows, &mut active, &mut next, 1, 3).unwrap();
    // Pane 3 was closed in the comparison's tab.
    rows[1].root = rows[1].root.clone().remove(3).unwrap();
    let left = end(&mut rows, &mut active, &mut next, &compare);
    assert_eq!(left.left_alone, vec![3]);
    assert_eq!(left.back, vec![1]);
    assert!(left.remade.is_empty());
    assert_eq!(ids(&rows), vec![10, 12], "no tab is made for a pane that is gone, and the comparison's tab went");
    assert_eq!(panes(&rows[0]), vec![1, 2]);
}

#[test]
fn a_pane_that_was_moved_by_hand_to_another_tab_stays_where_it_was_put() {
    let (mut rows, mut active, mut next) = three();
    let compare = begin(&mut rows, &mut active, &mut next, 1, 3).unwrap();
    // Pane 3 was moved beside pane 4 in the last tab.
    let moved = rows[1].root.clone().remove(3).unwrap();
    rows[1].root = moved;
    rows[2].root = rows[2].root.clone().insert_leaf(4, 3, Direction::Right, 0.5);
    let left = end(&mut rows, &mut active, &mut next, &compare);
    assert_eq!(left.left_alone, vec![3]);
    assert_eq!(panes(rows.iter().find(|row| row.id == 12).unwrap()), vec![3, 4], "pane 3 is where the hand put it");
    assert_eq!(all_panes(&rows), vec![1, 2, 3, 4], "no pane is lost");
}

#[test]
fn a_tab_that_was_closed_while_comparing_is_made_again_for_the_pane_that_came_from_it() {
    let (mut rows, mut active, mut next) = three();
    rows[2].name = Some("docs".to_string());
    let compare = begin(&mut rows, &mut active, &mut next, 3, 4).unwrap();
    // Both tabs the panes came from were all they had: the row has the first tab and the comparison. A new tab was opened and the first one was closed.
    rows.remove(0);
    rows.push(row(30, leaf(9)));
    let left = end(&mut rows, &mut active, &mut next, &compare);
    assert_eq!(left.remade, vec![3, 4]);
    let names: Vec<Option<&str>> = rows.iter().map(|row| row.name.as_deref()).collect();
    assert!(names.contains(&Some("docs")), "the tab of pane 4 has its name again: {names:?}");
    assert_eq!(all_panes(&rows), vec![3, 4, 9]);
}

#[test]
fn a_tab_that_was_moved_in_the_row_while_comparing_stays_where_it_was_put() {
    let mut rows = vec![row(10, leaf(1)), row(11, leaf(3)), row(12, leaf(4)), row(13, leaf(6))];
    let mut active = 0;
    let mut next = 100;
    let compare = begin(&mut rows, &mut active, &mut next, 3, 4).unwrap();
    assert_eq!(ids(&rows), vec![10, 100, 13]);
    // Tab 13 was moved to the front of the row.
    let last = rows.remove(2);
    rows.insert(0, last);
    let left = end(&mut rows, &mut active, &mut next, &compare);
    assert_eq!(left.remade, vec![3, 4]);
    assert_eq!(ids(&rows), vec![13, 10, 11, 12], "the tab that was moved stays first, and the two tabs that are made again follow the tab that stood before them");
}

#[test]
fn a_tab_that_holds_something_else_when_the_comparison_ends_stays_with_what_it_holds() {
    let (mut rows, mut active, mut next) = three();
    let mut compare = begin(&mut rows, &mut active, &mut next, 1, 3).unwrap();
    rows[1].name = Some("Compare".to_string());
    compare.named = Some("Compare".to_string());
    // A pane 7 was moved into the comparison's tab by hand.
    rows[1].root = rows[1].root.clone().insert_leaf(3, 7, Direction::Down, 0.5);
    let left = end(&mut rows, &mut active, &mut next, &compare);
    assert!(left.stays);
    let kept = rows.iter().find(|row| row.id == 100).expect("the tab stays");
    assert_eq!(panes(kept), vec![7]);
    assert_eq!(kept.name, None, "it is not a comparison any more, and a name that was the comparison's goes");
    // A name that the person typed over it is theirs.
    let (mut rows, mut active, mut next) = three();
    let mut compare = begin(&mut rows, &mut active, &mut next, 1, 3).unwrap();
    compare.named = Some("Compare".to_string());
    rows[1].name = Some("my own".to_string());
    rows[1].root = rows[1].root.clone().insert_leaf(3, 7, Direction::Down, 0.5);
    end(&mut rows, &mut active, &mut next, &compare);
    assert_eq!(rows.iter().find(|row| row.id == 100).unwrap().name.as_deref(), Some("my own"));
}

#[test]
fn a_pinned_tab_that_is_made_again_stands_among_the_pinned_and_a_comparison_never_does() {
    let mut rows = vec![row(9, leaf(8)), row(10, cols(leaf(1), leaf(2), 0.5)), row(11, leaf(3))];
    rows[0].pinned = true;
    rows[2].pinned = false;
    let mut active = 1;
    let mut next = 100;
    let compare = begin(&mut rows, &mut active, &mut next, 1, 8).unwrap();
    assert_eq!(ids(&rows), vec![10, 100, 11], "the pinned tab was all pane 8 had, and left");
    assert!(!rows[1].pinned);
    // The comparison stands after the pinned tabs even when the tab it follows is before them (none here), so make the case: the first tab is pinned and leaves.
    let left = end(&mut rows, &mut active, &mut next, &compare);
    assert_eq!(left.remade, vec![8]);
    assert!(rows[0].pinned && rows[0].id == 9, "the pinned tab is first again: {:?}", ids(&rows));
    assert_eq!(ids(&rows), vec![9, 10, 11]);
}

#[test]
fn the_tab_that_was_in_front_is_in_front_again_whatever_tab_the_person_was_in() {
    let (mut rows, mut active, mut next) = three();
    let compare = begin(&mut rows, &mut active, &mut next, 1, 3).unwrap();
    active = 2;
    end(&mut rows, &mut active, &mut next, &compare);
    assert_eq!(rows[active].id, 10);
}

#[test]
fn when_both_panes_were_closed_the_comparison_leaves_nothing_behind() {
    let (mut rows, mut active, mut next) = three();
    let compare = begin(&mut rows, &mut active, &mut next, 1, 3).unwrap();
    rows.remove(1);
    let left = end(&mut rows, &mut active, &mut next, &compare);
    assert_eq!(left.left_alone, vec![1, 3]);
    assert_eq!(ids(&rows), vec![10, 12]);
    assert!(active < rows.len());
}

#[test]
fn the_shares_of_the_tab_that_a_pane_left_are_the_ones_it_has_again() {
    let mut rows = vec![row(10, rows_split(cols(leaf(1), leaf(2), 0.3), leaf(5), 0.8)), row(11, leaf(3))];
    let mut active = 0;
    let mut next = 50;
    let before = rows[0].root.clone();
    let compare = begin(&mut rows, &mut active, &mut next, 2, 3).unwrap();
    end(&mut rows, &mut active, &mut next, &compare);
    assert!(crate::named_layouts::same_shape(&rows[0].root, &before));
}

#[test]
fn the_comparison_stands_where_the_first_panes_tab_stood_when_the_other_tab_was_before_it() {
    let mut rows = vec![row(9, leaf(8)), row(10, leaf(1)), row(11, leaf(3)), row(12, leaf(4))];
    let (mut active, mut next) = (0, 100);
    // The first pane is the one of the later tab, and both tabs leave the row with their panes.
    let compare = begin(&mut rows, &mut active, &mut next, 3, 1).unwrap();
    assert_eq!(ids(&rows), vec![9, 100, 12], "the tab that is first stood after the tab that was before the two, and before the tab that was after them");
    assert_eq!(active, 1);
    // The other way round it stands in the same place, and when only one of the two leaves the row it stands after the tab that stays.
    let left = end(&mut rows, &mut active, &mut next, &compare);
    assert_eq!(left.remade, vec![1, 3], "the tabs are made again in the order they stood in");
    assert_eq!(ids(&rows), vec![9, 10, 11, 12]);
    let compare = begin(&mut rows, &mut active, &mut next, 1, 3).unwrap();
    assert_eq!(ids(&rows), vec![9, 101, 12], "the same place the other way round");
    end(&mut rows, &mut active, &mut next, &compare);
    let mut rows = vec![row(9, leaf(8)), row(10, cols(leaf(1), leaf(2), 0.5)), row(11, leaf(3)), row(12, leaf(4))];
    let compare = begin(&mut rows, &mut active, &mut next, 3, 1).unwrap();
    assert_eq!(ids(&rows), vec![9, 10, 102, 12], "the tab of the pane that has company stays, and the comparison stands after it where the first pane's tab was");
    end(&mut rows, &mut active, &mut next, &compare);
    assert_eq!(ids(&rows), vec![9, 10, 11, 12]);
}

#[test]
fn the_same_panes_compared_and_put_back_again_and_again_leave_the_row_as_it_was() {
    let (mut rows, mut active, mut next) = three();
    rows[0].focused = 2;
    let before = rows.clone();
    for (a, b) in [(1, 3), (3, 1), (2, 4), (4, 1), (1, 3), (2, 3)] {
        let compare = begin(&mut rows, &mut active, &mut next, a, b).unwrap();
        let left = end(&mut rows, &mut active, &mut next, &compare);
        assert!(left.left_alone.is_empty() && !left.stays, "{a} and {b}: nothing was left behind");
        assert_eq!(ids(&rows), ids(&before), "{a} and {b}: the same tabs in the same order");
        for (now, was) in rows.iter().zip(&before) {
            assert!(crate::named_layouts::same_shape(&now.root, &was.root), "{a} and {b}: the shape and the shares of tab {}", was.id);
            assert_eq!(now.focused, was.focused, "{a} and {b}: the keyboard of tab {}", was.id);
        }
        assert_eq!(active, 0, "{a} and {b}: the tab that was in front is in front");
        assert_eq!(all_panes(&rows), vec![1, 2, 3, 4], "{a} and {b}: no pane is lost or doubled");
    }
}

/// A small deterministic stream of numbers.
struct Dice(u64);

impl Dice {
    fn next(&mut self, below: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % below.max(1)
    }
}

#[test]
fn whatever_happens_in_between_no_pane_that_is_still_there_is_lost_or_doubled() {
    let mut dice = Dice(11);
    for round in 0..800 {
        // Three to five tabs of one to three panes.
        let mut next_pane = 1u32;
        let mut rows: Vec<Row> = Vec::new();
        for id in 0..3 + dice.next(3) {
            let count = 1 + dice.next(3) as u32;
            let mut root = leaf(next_pane);
            for extra in 1..count {
                let axis_cols = dice.next(2) == 0;
                let pane = next_pane + extra;
                root = if axis_cols { cols(root, leaf(pane), 0.3 + dice.next(40) as f32 / 100.0) } else { rows_split(root, leaf(pane), 0.5) };
            }
            next_pane += count;
            let mut made = row(10 + id, root);
            made.pinned = id == 0 && dice.next(3) == 0;
            rows.push(made);
        }
        let mut active = dice.next(rows.len() as u64) as usize;
        let mut next = 1000;
        let (a, b) = (1 + dice.next(next_pane as u64 - 1) as u32, 1 + dice.next(next_pane as u64 - 1) as u32);
        let Ok(compare) = begin(&mut rows, &mut active, &mut next, a, b) else { continue };
        // Things a person does in between: close a pane, move a pane to another tab, move a tab, close a tab.
        let mut dropped: Vec<u32> = Vec::new();
        for _ in 0..dice.next(4) {
            match dice.next(4) {
                0 => {
                    let ix = dice.next(rows.len() as u64) as usize;
                    let pane = rows[ix].root.leaves()[dice.next(rows[ix].root.leaves().len() as u64) as usize];
                    match rows[ix].root.clone().remove(pane) {
                        Some(rest) => rows[ix].root = rest,
                        None => {
                            rows.remove(ix);
                        }
                    }
                    dropped.push(pane);
                }
                1 if rows.len() > 1 => {
                    let (from, to) = (dice.next(rows.len() as u64) as usize, dice.next(rows.len() as u64) as usize);
                    if from != to {
                        let pane = rows[from].root.leaves()[0];
                        let target = rows[to].root.leaves()[0];
                        let rest = rows[from].root.clone().remove(pane);
                        rows[to].root = rows[to].root.clone().insert_leaf(target, pane, Direction::Right, 0.5);
                        match rest {
                            Some(rest) => rows[from].root = rest,
                            None => {
                                rows.remove(from);
                            }
                        }
                    }
                }
                2 if rows.len() > 1 => {
                    let tab = rows.remove(dice.next(rows.len() as u64) as usize);
                    rows.insert(dice.next(rows.len() as u64 + 1) as usize, tab);
                }
                _ => {
                    let ix = dice.next(rows.len() as u64) as usize;
                    dropped.extend(rows[ix].root.leaves());
                    rows.remove(ix);
                }
            }
            if rows.is_empty() {
                break;
            }
        }
        if rows.is_empty() {
            continue;
        }
        // The row keeps its pinned tabs first, as the window does whatever is done.
        rows.sort_by_key(|row| !row.pinned);
        let mut before_end: Vec<u32> = all_panes(&rows);
        active = active.min(rows.len() - 1);
        end(&mut rows, &mut active, &mut next, &compare);
        let mut after = all_panes(&rows);
        before_end.sort_unstable();
        after.sort_unstable();
        assert_eq!(after, before_end, "round {round}: the end loses no pane and makes none");
        let mut unique = after.clone();
        unique.dedup();
        assert_eq!(unique, after, "round {round}: no pane is in two places");
        let mut tab_ids = ids(&rows);
        let count = tab_ids.len();
        tab_ids.sort_unstable();
        tab_ids.dedup();
        assert_eq!(tab_ids.len(), count, "round {round}: no tab number twice");
        assert!(active < rows.len(), "round {round}: a tab is in front");
        let pinned = rows.iter().take_while(|row| row.pinned).count();
        assert!(rows.iter().skip(pinned).all(|row| !row.pinned), "round {round}: the pinned tabs are first");
        let _ = dropped;
    }
}
