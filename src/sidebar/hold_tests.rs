//! The list of what goes on, held under the pointer (`b2855`, his A1011b): `by_need_ranked` puts the rows in the order of the ranks it is GIVEN, so that a list that holds still
//! while the pointer is on it (`workspace::hold_still`) keeps the order it had when the pointer came, and `by_need` is the same with what the rows say now.

use super::idle_tests::row as shell;
use super::*;

/// A tab with an agent in it that looks `look`.
fn agent(tab: u64, look: Look) -> Row {
    Row { look, agents: 1, ..shell(tab, None, Idle::Nothing) }
}

/// The places of the rows in the order the list draws them, the rows ranked by `rank`.
fn drawn_by(rows: &[Row], rank: impl Fn(&Row) -> u8) -> Vec<usize> {
    top_to_bottom(rows, &by_need_ranked(rows, sections(rows, true, &[]), rank))
}

#[test]
fn rows_given_the_ranks_they_had_keep_their_places_while_what_they_say_now_would_move_them() {
    let before = [agent(0, Look::Working), agent(1, Look::Done), agent(2, Look::Working), agent(3, Look::Working)];
    assert_eq!(drawn_by(&before, urgency), [1, 0, 2, 3], "the order when the pointer came: what finished unseen, then what works in the order of the tabs");
    let held: Vec<u8> = before.iter().map(urgency).collect();
    // The last tab asks and the first finishes: live, they go first. Held, nothing moves.
    let now = [agent(0, Look::Done), agent(1, Look::Done), agent(2, Look::Working), agent(3, Look::Waiting)];
    assert_eq!(drawn_by(&now, urgency), [3, 0, 1, 2], "live, what asks comes first");
    assert_eq!(drawn_by(&now, |row| held[row.place]), [1, 0, 2, 3], "held, the rows keep the places they had");
    assert_eq!(top_to_bottom(&now, &by_need(&now, sections(&now, true, &[]))), drawn_by(&now, urgency), "`by_need` is the live ranks");
}

#[test]
fn a_row_that_was_not_there_when_the_pointer_came_takes_its_place_by_what_it_says() {
    use crate::workspace::hold_still::Hold;
    let before = [agent(0, Look::Working), agent(1, Look::Working)];
    // The list as the window holds it: the real `Hold`, keyed as the sidebar keys it (the computer in front and the tab), given the ranks that the rows had when the pointer came.
    let hold = Hold::<(usize, u64)>::default();
    assert!(hold.pointer(true));
    hold.follow(|| before.iter().map(|row| ((0, row.tab), urgency(row))).collect());
    let rank = |row: &Row| hold.rank(&(0, row.tab), urgency(row));
    let now = [agent(0, Look::Working), agent(1, Look::Working), agent(2, Look::Waiting)];
    assert_eq!(drawn_by(&now, rank), [2, 0, 1], "a new tab that asks is not held back by a list it was not in");
    // The tabs that were there stand as they stood while the new one is put by what it says: tab 1 finished unseen, which read now would put it before tab 0.
    let now = [agent(0, Look::Working), agent(1, Look::Done), agent(2, Look::Waiting)];
    assert_eq!(drawn_by(&now, urgency), [2, 1, 0], "read now, what asks is first and what finished comes before what works");
    assert_eq!(drawn_by(&now, rank), [2, 0, 1], "the tabs that were there keep the places they had, the new one takes its own");
}

#[test]
fn a_row_that_was_not_there_is_ranked_by_what_it_says_and_not_by_the_first_place_or_the_last_for_being_new() {
    use crate::workspace::hold_still::Hold;
    // Tab 1 asks and tab 2 works when the pointer comes, and tab 0 is new, and has finished: what finished comes between what asks and what works.
    let before = [agent(1, Look::Waiting), agent(2, Look::Working)];
    let hold = Hold::<(usize, u64)>::default();
    assert!(hold.pointer(true));
    hold.follow(|| before.iter().map(|row| ((0, row.tab), urgency(row))).collect());
    let rank = |row: &Row| hold.rank(&(0, row.tab), urgency(row));
    let now = [agent(0, Look::Done), agent(1, Look::Waiting), agent(2, Look::Working)];
    assert_eq!(drawn_by(&now, rank), [1, 0, 2], "the new tab that finished is not put first (with what asks, and before it by its place) nor last");
    assert_eq!(rank(&now[0]), urgency(&now[0]), "the rank of a row that was not held is the one that it has now");
}
