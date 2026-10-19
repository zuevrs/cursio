//! The feed under a manager's row in Sessions: how its lines stand (the list's own pitch, buttons that never touch), how tall the block of
//! a manager with five panes is, and what gives way when a line has too little room (its age, never what happened).

use super::*;

/// A line of the feed as a picture of the Sessions panel at 1320 points shows it: 188 points of room (`room_of_a_line` of a panel of 232),
/// the name `reviewer`, what happened, how long ago.
fn line(words: f32, age: f32) -> Widths {
    Widths { name: 44.0, words, times: 0.0, age }
}

#[test]
fn the_lines_of_the_feed_stand_on_the_pitch_of_the_list_and_no_two_buttons_touch() {
    assert_eq!(LINE, crate::controls::ROW, "a line of the feed is one row of the list");
    assert_eq!(LINE, 32.0);
    // The box of the open button of each of the shown lines: 24 points, centred in its line, the lines one under the other.
    let boxes: Vec<(f32, f32)> =
        (0..SHOWN).map(|at| (at as f32 * LINE + (LINE - crate::controls::HIT) / 2.0, crate::controls::HIT)).collect();
    for (at, (top, height)) in boxes.iter().enumerate() {
        assert!(*top >= at as f32 * LINE && top + height <= (at + 1) as f32 * LINE, "the button of line {at} is inside its line");
    }
    for (a, one) in boxes.iter().enumerate() {
        for (b, other) in boxes.iter().enumerate().skip(a + 1) {
            let apart = other.0 - (one.0 + one.1);
            assert!(apart >= 0.0, "the buttons of lines {a} and {b} are {apart} points apart: they must not overlap");
        }
    }
}

#[test]
fn the_block_of_a_manager_with_five_panes_is_its_fold_line_five_lines_and_the_count_of_the_rest() {
    // The head (the fold line, 24), the five lines the feed shows, the line that says how many more there are, and a hair at the foot.
    let block = crate::controls::HIT + (SHOWN as f32 + 1.0) * LINE + design::XS;
    assert_eq!(SHOWN, 5);
    assert!(block <= 220.0, "the block under the row is {block} points: five lines of the list's pitch, no more");
    // And the row of the manager has nothing under its name, so the row is the 32 points of every row of the list: the count of its
    // panes is said once, in the head of the feed, which is also what folds them.
    assert_eq!(crate::controls::HIT - 13.0, 11.0);
}

#[test]
fn what_happened_is_never_cut_and_the_age_goes_whole_or_not_at_all() {
    let room = room_of_a_line(232.0);
    assert_eq!(room, 232.0 - 12.0 - (design::SM + calm::TILE + design::SM) - design::SM);
    // `waiting for you` with `just now` after it does not fit in that room beside the open button: the age is the one that goes.
    let waiting = line(76.0, 38.0);
    assert!(line_needs(waiting, true) > room, "{} points needed for all of it in {room}", line_needs(waiting, true));
    assert!(line_needs(waiting, false) <= room, "{} points needed without the age in {room}", line_needs(waiting, false));
    assert!(!age_has_room(room, waiting));
    // A short thing that happened keeps its age.
    assert!(age_has_room(room, line(36.0, 38.0)));
    // A wide panel keeps every age, and a run that was folded makes the line a little longer.
    assert!(age_has_room(room_of_a_line(320.0), waiting));
    let folded = Widths { times: 22.0, ..line(36.0, 38.0) };
    assert!(line_needs(folded, true) > line_needs(line(36.0, 38.0), true));
    // A name that is longer than the most it takes costs no more than that.
    let long = Widths { name: 400.0, ..line(36.0, 38.0) };
    assert_eq!(line_needs(long, true) - line_needs(line(36.0, 38.0), true), NAME_MOST - 44.0);
}

#[test]
fn feed_lines_already_said_by_an_unfolded_live_child_row_are_left_out_while_ended_folded_and_repeated_runs_stay() {
    use crate::wire::FeedKind;
    let feed_line = |kind: FeedKind, times: usize, there: bool| crate::manager::Line {
        n: 1,
        pane: 2,
        name: "reviewer".into(),
        kind,
        words: "waiting for you".into(),
        ago: "just now".into(),
        times,
        said: None,
        there,
    };

    // Unfolded live child row below with the same state or `Started`: omitted (`said_by_live_row == true`).
    assert!(said_by_live_row(&feed_line(FeedKind::Waiting, 1, true), Some(rail::Look::Waiting)));
    assert!(said_by_live_row(&feed_line(FeedKind::Failed, 1, true), Some(rail::Look::Error)));
    assert!(said_by_live_row(&feed_line(FeedKind::Finished, 1, true), Some(rail::Look::Done)));
    assert!(said_by_live_row(&feed_line(FeedKind::Started, 1, true), Some(rail::Look::Working)));
    assert!(said_by_live_row(&feed_line(FeedKind::Started, 1, true), Some(rail::Look::Waiting)));

    // Folded family (`live_look == None`): kept (`said_by_live_row == false`).
    assert!(!said_by_live_row(&feed_line(FeedKind::Finished, 1, true), None));
    assert!(!said_by_live_row(&feed_line(FeedKind::Started, 1, true), None));

    // Gone child (`!there`): kept even if a look were passed.
    assert!(!said_by_live_row(&feed_line(FeedKind::Ended, 1, false), None));
    assert!(!said_by_live_row(&feed_line(FeedKind::Waiting, 1, false), None));

    // Folded run (`times > 1`, e.g. `×30`): kept because the live row does not say the run count.
    assert!(!said_by_live_row(&feed_line(FeedKind::Waiting, 30, true), Some(rail::Look::Waiting)));
    assert!(!said_by_live_row(&feed_line(FeedKind::Finished, 30, true), Some(rail::Look::Waiting)));

    // Earlier event whose look differs from the child's current live row look (e.g. `Finished` while child is now `Working`): kept.
    assert!(!said_by_live_row(&feed_line(FeedKind::Finished, 1, true), Some(rail::Look::Working)));
}

