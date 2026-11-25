//! Where the hole of a carry stands for each place of the pointer, and how it moves from one place to the next (`list_gap.rs`, `b3346`): the model alone, with no window.

use super::list_gap::*;
use super::tab_hook::{Facts, Hook, Target, Why, hook_of};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn group(pinned: bool, project: Option<&str>, rows: &[(u64, bool)]) -> Listed {
    Listed { key: (pinned, project.map(PathBuf::from)), rows: rows.to_vec() }
}

/// One group of the rows 1 to 4, each a row of its own.
fn four() -> Vec<Listed> {
    vec![group(false, None, &[(1, true), (2, true), (3, true), (4, true)])]
}

fn end_of(pinned: bool, project: Option<&str>) -> HoleAt {
    HoleAt::EndOf((pinned, project.map(PathBuf::from)))
}

#[test]
fn the_hole_of_a_row_that_is_taken_up_stands_over_the_row_that_follows_it_or_at_the_end_of_its_group() {
    let list = four();
    assert_eq!(own_slot(&list, &[2], 2), Some(HoleAt::Before(3)));
    assert_eq!(own_slot(&list, &[1], 1), Some(HoleAt::Before(2)));
    assert_eq!(own_slot(&list, &[4], 4), Some(end_of(false, None)));
    assert_eq!(own_slot(&list, &[2], 9), None, "a tab that is not in the list has no place");
}

#[test]
fn a_block_that_is_carried_leaves_one_hole_over_the_first_row_that_stays_after_the_one_that_was_taken_up() {
    let list = four();
    assert_eq!(own_slot(&list, &[2, 3], 2), Some(HoleAt::Before(4)), "the next one that is carried too is not a place");
    assert_eq!(own_slot(&list, &[2, 3, 4], 2), Some(end_of(false, None)));
    assert_eq!(own_slot(&list, &[1, 3], 3), Some(HoleAt::Before(4)));
}

#[test]
fn a_drop_above_a_row_is_the_hole_over_it_and_under_a_row_the_hole_over_the_one_after_it() {
    let list = four();
    assert_eq!(slot_for(&list, &[2], 3, false), Some(HoleAt::Before(3)));
    assert_eq!(slot_for(&list, &[2], 3, true), Some(HoleAt::Before(4)));
    assert_eq!(slot_for(&list, &[2], 4, true), Some(end_of(false, None)));
    assert_eq!(slot_for(&list, &[2], 1, false), Some(HoleAt::Before(1)));
}

#[test]
fn the_rows_that_are_carried_are_not_counted_when_a_place_is_asked_for() {
    let list = four();
    // Under row 1 with row 2 carried is the place that row 2 had: nothing moves.
    assert_eq!(slot_for(&list, &[2], 1, true), own_slot(&list, &[2], 2));
    // Over row 3 with row 2 carried is the same place.
    assert_eq!(slot_for(&list, &[2], 3, false), own_slot(&list, &[2], 2));
    // With rows 2 and 3 carried, under row 1 and over row 4 are one place.
    assert_eq!(slot_for(&list, &[2, 3], 1, true), Some(HoleAt::Before(4)));
    assert_eq!(slot_for(&list, &[2, 3], 4, false), Some(HoleAt::Before(4)));
}

#[test]
fn a_row_that_is_carried_or_unknown_or_not_a_row_of_its_own_has_no_place_beside_it() {
    let mut list = four();
    assert_eq!(slot_for(&list, &[2], 2, false), None, "the row that is carried is not there");
    assert_eq!(slot_for(&list, &[2], 9, false), None);
    list[0].rows[2].1 = false;
    assert_eq!(slot_for(&list, &[2], 3, false), None, "a Manager with helpers under it, or a helper, is the line's");
    assert!(all_plain(&list, &[1, 2]));
    assert!(!all_plain(&list, &[2, 3]));
    assert!(!all_plain(&list, &[9]), "a tab that is not listed is not plain");
}

#[test]
fn the_hole_beside_a_row_is_in_the_group_that_row_is_in() {
    let list = vec![
        group(true, None, &[(1, true), (2, true)]),
        group(false, Some("/work/a"), &[(3, true), (4, true)]),
        group(false, Some("/work/b"), &[(5, true), (6, true)]),
    ];
    // Carried from the project a to the first row of b: the hole is over that row.
    assert_eq!(slot_for(&list, &[3], 5, false), Some(HoleAt::Before(5)));
    // Under the last row of b: the end of b, not the start of anything after it.
    assert_eq!(slot_for(&list, &[3], 6, true), Some(end_of(false, Some("/work/b"))));
    // Under the last row of the pinned group is the end of that group, over the first of the next one is another place.
    assert_eq!(slot_for(&list, &[3], 2, true), Some(end_of(true, None)));
    assert_eq!(slot_for(&list, &[3], 4, false), Some(HoleAt::Before(4)));
    // The hole of a group that the carried row is alone in is at its end.
    assert_eq!(own_slot(&list, &[3, 4], 3), Some(end_of(false, Some("/work/a"))));
}

#[test]
fn in_the_middle_of_a_row_the_hole_goes_beside_it_on_the_side_it_is_on_so_that_the_row_does_not_move() {
    let list = four();
    // Row 2 is carried and its hole stands over row 3. The pointer rests in the middle of row 4, which is below the hole: the hole goes over row 4, not under it.
    assert_eq!(near_slot(&list, &[2], 4, &HoleAt::Before(3)), Some((HoleAt::Before(4), false)));
    // In the middle of row 1, which is above the hole, the hole goes under row 1.
    assert_eq!(near_slot(&list, &[2], 1, &HoleAt::Before(3)), Some((HoleAt::Before(3), true)));
    // A hole that is beside the row already stays, on whichever side it is.
    assert_eq!(near_slot(&list, &[2], 3, &HoleAt::Before(3)), Some((HoleAt::Before(3), false)));
    assert_eq!(near_slot(&list, &[2], 3, &HoleAt::Before(4)), Some((HoleAt::Before(4), true)));
    // At the end of the list the hole is under the last row.
    assert_eq!(near_slot(&list, &[2], 4, &end_of(false, None)), Some((end_of(false, None), true)));
    assert_eq!(near_slot(&list, &[2], 9, &HoleAt::Before(3)), None, "an unknown row has no place beside it");
}

#[test]
fn the_places_of_a_hole_count_down_the_whole_list_whatever_the_groups() {
    let list = vec![group(false, Some("/work/a"), &[(1, true), (2, true)]), group(false, Some("/work/b"), &[(3, true), (4, true)])];
    // The hole at the end of a is above the first row of b, and the same place counted from the other side.
    let end_a = end_of(false, Some("/work/a"));
    assert_eq!(near_slot(&list, &[], 3, &end_a), Some((HoleAt::Before(3), false)), "a hole at the end of a is over row 3 of b, which does not move");
    assert_eq!(near_slot(&list, &[], 2, &HoleAt::Before(3)), Some((end_a, true)), "and a hole over row 3 is under row 2 of a");
    assert_eq!(near_slot(&list, &[1], 2, &HoleAt::Before(4)), Some((end_of(false, Some("/work/a")), true)));
}

/// What a drop over one row can be in, from every kind of thing that the row's tab holds (a shell, an agent that is no Manager, a Manager) and every reason that could refuse the add, with the pointer
/// in the gap and in the middle of the row, before the hold is over and after it: what `hook_of` says for the carried tab at place 3 over the row at place 1.
fn what_a_drop_over_a_row_can_be_in() -> Vec<(String, Hook)> {
    let name = |text: &str| gpui_kit::SharedString::from(text.to_string());
    let targets = [("a shell", Target::Other), ("an agent", Target::Plain(8, name("opencode"))), ("a Manager", Target::Lead(7, name("lead")))];
    let blocks = [
        None,
        Some(Why::NotManager),
        Some(Why::Already { lead: name("lead"), child: name("codex") }),
        Some(Why::Circle { lead: name("lead"), child: name("codex") }),
        Some(Why::TooDeep { lead: name("lead"), levels: 2, carried_leads: false }),
        Some(Why::Full { lead: name("lead"), count: 3 }),
        Some(Why::Down),
    ];
    let mut states = Vec::new();
    for (what, target) in &targets {
        for block in &blocks {
            for rel in [0.05, 0.35, 0.5, 0.65, 0.95] {
                for armed in [false, true] {
                    let facts = Facts { from: 3, at: 1, itself: false, carried_agent: true, target: target.clone(), block: block.clone() };
                    states.push((format!("{what}, block {block:?}, {rel} down the row, hold over {armed}"), hook_of(&facts, rel, armed)));
                }
            }
        }
    }
    states
}

#[test]
fn a_hold_that_is_refused_has_no_hole_of_its_own_so_that_a_drop_on_the_row_meets_the_row_again() {
    let list = four();
    // Row 2 is carried and the hole stands where it was; the pointer is over row 4, which is what is asked of.
    let now = own_slot(&list, &[2], 2).expect("the place of the carried row");
    let (mut refused, mut shells) = (0, 0);
    for (what, hook) in what_a_drop_over_a_row_can_be_in() {
        let wanted = hole_for(&hook, 4, true, &list, &[2], &now);
        if let Hook::Refuses(why) = &hook {
            refused += 1;
            shells += usize::from(*why == Why::NotAgent);
            // The words are in the pill and a note comes when the tab is let go over the row: it is the row that the drop has to meet, so the hole is not beside it nor under the pointer.
            assert_eq!(wanted, Wanted::Own, "{what}: a drop here adds nothing and moves nothing, so the hole is where the carried rows were");
        }
    }
    assert!(refused > 0 && shells > 0, "the states have refusals, and the shell's among them: {refused} {shells}");
    // The shell, as one pointer that rests on it lives it: the hole opens beside the row while a drop would only move, and goes home once the hold is over and says `Not an agent`.
    let shell = Facts { from: 3, at: 1, itself: false, carried_agent: true, target: Target::Other, block: None };
    let passing = hole_for(&hook_of(&shell, 0.65, false), 4, true, &list, &[2], &now);
    assert_eq!(passing, Wanted::Slot(slot_for(&list, &[2], 4, true).expect("a place beside row 4"), (4, true)), "while the hold runs the tab only moves, and the hole is where it would go");
    let held = hole_for(&hook_of(&shell, 0.65, true), 4, true, &list, &[2], &now);
    assert_eq!(held, Wanted::Own, "once the hold is over, and refused, the hole goes home");
    assert_ne!(Some(now), slot_for(&list, &[2], 4, true), "and the place that it goes home to is not the one beside the row: the row is under the pointer again");
}

fn gap(at: Instant) -> ListGap {
    ListGap::new(vec![2], vec![1, 2, 3, 4], HoleAt::Before(3), at)
}

fn total(gap: &ListGap, t: f32) -> f32 {
    gap.shares_at(t).iter().map(|(_, share)| share).sum()
}

fn share(gap: &ListGap, slot: &HoleAt, t: f32) -> f32 {
    gap.shares_at(t).into_iter().find(|(known, _)| known == slot).map_or(0.0, |(_, share)| share)
}

#[test]
fn a_new_gap_is_whole_where_the_row_was() {
    let gap = gap(Instant::now());
    assert_eq!(gap.shares_at(0.0), vec![(HoleAt::Before(3), 1.0)]);
    assert_eq!(gap.shares_at(1.0), vec![(HoleAt::Before(3), 1.0)]);
    assert_eq!(gap.at, gap.own);
}

#[test]
fn a_hole_that_moves_gives_what_it_leaves_to_what_it_goes_to_and_the_list_keeps_its_length() {
    let now = Instant::now();
    let mut gap = gap(now);
    assert!(gap.aim_at(HoleAt::Before(1), Some((1, false)), now, 0.0));
    assert_eq!(share(&gap, &HoleAt::Before(3), 0.0), 1.0, "it starts where it was");
    assert_eq!(share(&gap, &HoleAt::Before(1), 0.0), 0.0);
    assert!((share(&gap, &HoleAt::Before(3), 0.5) - 0.5).abs() < 1e-6);
    assert!((share(&gap, &HoleAt::Before(1), 0.5) - 0.5).abs() < 1e-6);
    assert_eq!(share(&gap, &HoleAt::Before(1), 1.0), 1.0, "and ends where it was sent");
    assert_eq!(gap.shares_at(1.0).len(), 1, "a place that has no share is not listed");
    for step in 0..=10 {
        let t = step as f32 / 10.0;
        assert!((total(&gap, t) - 1.0).abs() < 1e-5, "the shares add up to one at {t}: {:?}", gap.shares_at(t));
    }
}

#[test]
fn a_pointer_that_turns_back_in_the_middle_of_a_move_makes_no_jump() {
    let now = Instant::now();
    let mut gap = gap(now);
    gap.aim_at(HoleAt::Before(1), Some((1, false)), now, 0.0);
    // Half way to row 1 the pointer goes on to the end: what each place has now is where the next move starts from.
    let (a, b) = (share(&gap, &HoleAt::Before(3), 0.4), share(&gap, &HoleAt::Before(1), 0.4));
    gap.aim_at(end_of(false, None), Some((4, true)), now, 0.4);
    assert!((share(&gap, &HoleAt::Before(3), 0.0) - a).abs() < 1e-6);
    assert!((share(&gap, &HoleAt::Before(1), 0.0) - b).abs() < 1e-6);
    assert_eq!(share(&gap, &end_of(false, None), 0.0), 0.0);
    for step in 0..=10 {
        let t = step as f32 / 10.0;
        assert!((total(&gap, t) - 1.0).abs() < 1e-5, "still one at {t}: {:?}", gap.shares_at(t));
    }
    assert_eq!(gap.shares_at(1.0), vec![(end_of(false, None), 1.0)]);
}

#[test]
fn a_hole_that_is_asked_to_stay_where_it_is_keeps_its_move_and_takes_the_new_drop() {
    let now = Instant::now();
    let mut gap = gap(now);
    gap.aim_at(HoleAt::Before(1), Some((1, false)), now, 0.0);
    let before = gap.shares_at(0.25);
    assert!(!gap.aim_at(HoleAt::Before(1), Some((1, false)), now + Duration::from_millis(50), 0.25), "the same place is no change");
    assert_eq!(gap.shares_at(0.25), before);
    gap.aim_at(HoleAt::Before(1), None, now, 0.25);
    assert_eq!(gap.drop, None, "what a drop does is said all the same");
}

#[test]
fn a_carry_that_ends_with_nothing_moved_sends_the_hole_back_and_is_over_once_it_is_there() {
    let now = Instant::now();
    let mut gap = gap(now);
    gap.aim_at(HoleAt::Before(1), Some((1, false)), now, 0.0);
    assert!(gap.close(now), "it has a way to go");
    assert!(gap.closing);
    assert_eq!(gap.at, HoleAt::Before(3), "back to the place the row had");
    assert_eq!(gap.drop, None, "a drop while it goes back moves nothing");
    // A hole that never left is over at once.
    let mut still = self::gap(now);
    assert!(!still.close(now + Duration::from_secs(1)));
}

#[test]
fn a_row_that_was_let_go_of_settles_for_a_short_while_and_each_let_go_is_its_own() {
    let now = Instant::now();
    let mut settled = Settled::default();
    assert_eq!(settled.serial_of(1, now), None, "nothing was let go of yet");
    settled.let_go(vec![1, 2], now);
    assert_eq!(settled.serial_of(1, now), Some(1));
    assert_eq!(settled.serial_of(2, now + Duration::from_millis(10)), Some(1), "every row of a block settles");
    assert_eq!(settled.serial_of(3, now), None, "a row that was not carried does not");
    assert_eq!(settled.serial_of(1, now + Duration::from_secs(5)), None, "a row that is scrolled back much later is drawn as any other");
    settled.let_go(vec![2], now + Duration::from_secs(6));
    assert_eq!(settled.serial_of(2, now + Duration::from_secs(6)), Some(2), "the next let-go begins the fade again");
    assert_eq!(settled.serial_of(1, now + Duration::from_secs(6)), None);
}

/// A block of two rows that were not neighbours: the hole began half over row 2 and half over row 4 (`standing_in`), as two rows of the same height stood there.
fn block_gap(at: Instant) -> (ListGap, Vec<(HoleAt, f32)>) {
    let places = vec![(HoleAt::Before(2), 0.5), (HoleAt::Before(4), 0.5)];
    (ListGap::new(vec![1, 3], vec![1, 2, 3, 4], HoleAt::Before(2), at).standing_in(places.clone()), places)
}

#[test]
fn a_carry_that_is_given_up_sends_a_hole_that_began_in_two_places_back_to_those_two_places_so_that_the_row_between_them_does_not_jump() {
    let now = Instant::now();
    let (mut gap, places) = block_gap(now);
    // The pointer took the hole to the end of the list, it is there, and the carry is given up.
    gap.aim_at(end_of(false, None), Some((4, true)), now, 0.0);
    let later = now + Duration::from_secs(1);
    assert!(gap.close(later), "it has a way to go");
    assert_eq!(gap.shares_at(0.0), vec![(end_of(false, None), 1.0)], "it goes from where the hole was");
    assert_eq!(gap.shares_at(1.0), places, "and it ends where the carried rows were taken from, in the share of each, so that the list is what it is once the gap is over");
    for step in 0..=10 {
        let t = step as f32 / 10.0;
        assert!((total(&gap, t) - 1.0).abs() < 1e-5, "the list is as long as ever at {t}: {:?}", gap.shares_at(t));
    }
}

#[test]
fn a_hole_that_is_one_at_its_own_place_when_the_carry_is_given_up_is_split_again_by_gliding_and_is_over_once_it_is() {
    let now = Instant::now();
    let (mut gap, places) = block_gap(now);
    // The glide of the pick-up is over long ago: the hole is one, over row 2, and the rows between the two places are not where the list puts them.
    let later = now + Duration::from_secs(1);
    assert_eq!(gap.shares_at(1.0), vec![(HoleAt::Before(2), 1.0)]);
    assert!(gap.close(later), "the gap stays until the rows are in their places");
    assert_eq!(gap.shares_at(1.0), places);
    assert!(!gap.close(later + Duration::from_secs(1)), "and it is over once they are");
}

#[test]
fn a_carry_taken_up_again_while_the_hole_goes_home_makes_it_one_hole_again_at_the_place_it_was_going_to() {
    let now = Instant::now();
    let (mut gap, places) = block_gap(now);
    let later = now + Duration::from_secs(1);
    gap.close(later);
    assert_eq!(gap.shares_at(1.0), places, "it goes home to the two places");
    gap.reopen(later);
    assert!(!gap.closing, "the carry is on again");
    assert_eq!(gap.shares_at(1.0), vec![(HoleAt::Before(2), 1.0)], "and the hole is one, where it stood");
    for step in 0..=10 {
        let t = step as f32 / 10.0;
        assert!((total(&gap, t) - 1.0).abs() < 1e-5, "the list is as long as ever at {t}: {:?}", gap.shares_at(t));
    }
}
