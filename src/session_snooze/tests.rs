//! The snoozes: whose a snooze is (never a name), that a row comes back at its time and ONCE, that a clock that is set either way and a restart change
//! nothing that matters, that only a request for the person ends one early and only when it is new, that the file survives two windows and a
//! file that cannot be read, that the times of the menu are chosen on the clock of the person across a change of the clock, and that no code that talks to an
//! agent can reach any of it.

use super::when::Preset;
use super::*;
use crate::zone::{self, Zone};

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// A folder of this test alone.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-snooze-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A moment, from what the clock of UTC says, in milliseconds.
fn at(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> i64 {
    (zone::days_from_civil(year, month, day) * zone::DAY + hour * 3600 + minute * 60) * 1000
}

/// A session of this Computer, on the agent's own account, in the folder `project`.
fn here<'a>(project: &'a str, session: &'a str) -> Whose<'a> {
    Whose { computer: None, account: None, project: Path::new(project), session }
}

const T0: i64 = 1_800_000_000_000;

// ---- whose a snooze is ----------------------------------------------------------------------------------------------------

#[test]
fn a_snooze_is_of_one_computer_one_account_one_folder_and_one_session_and_never_of_a_name() {
    let mut snoozes = Snoozes::default();
    // One session id, in two folders that are called alike, on two Computers and on two accounts.
    let (api_a, api_b) = (here("/work/a/api", "claude:s1"), here("/work/b/api", "claude:s1"));
    snoozes.snooze(&api_a, Some(T0 + HOUR), T0).unwrap();
    assert_eq!(snoozes.stand(&api_a, T0), Stand::Asleep { until: Some(T0 + HOUR) });
    assert_eq!(snoozes.stand(&api_b, T0), Stand::Awake, "a folder that is called alike is not the folder");
    let studio = Whose { computer: Some("studio"), ..api_a };
    let mini = Whose { computer: Some("mini"), ..api_a };
    assert_eq!(snoozes.stand(&studio, T0), Stand::Awake, "the same id on another Computer is another session");
    snoozes.snooze(&studio, Some(T0 + 2 * HOUR), T0).unwrap();
    assert_eq!(snoozes.stand(&mini, T0), Stand::Awake);
    let work = Whose { account: Some("work"), ..api_a };
    let personal = Whose { account: Some("personal"), ..api_a };
    assert_eq!(snoozes.stand(&work, T0), Stand::Awake, "the same id on an account is not the id on the agent's own");
    snoozes.snooze(&work, None, T0).unwrap();
    assert_eq!(snoozes.stand(&personal, T0), Stand::Awake);
    assert_eq!(snoozes.stand(&api_a, T0), Stand::Asleep { until: Some(T0 + HOUR) }, "and what was set for the first is as it was");
    assert_eq!(snoozes.stand(&studio, T0), Stand::Asleep { until: Some(T0 + 2 * HOUR) });
    assert_eq!(snoozes.len(), 3, "one snooze for each of the three");
}

#[test]
fn a_slash_at_the_end_of_a_folder_is_not_another_folder_and_a_separator_inside_a_name_moves_no_line() {
    let mut snoozes = Snoozes::default();
    snoozes.snooze(&here("/work/api/", "claude:s1"), Some(T0 + HOUR), T0).unwrap();
    assert_eq!(snoozes.stand(&here("/work/api", "claude:s1"), T0), Stand::Asleep { until: Some(T0 + HOUR) });
    // An account that is said as an empty name is the agent's own, and a name that holds the character that tells the parts apart cannot make one session another's.
    let named = Whose { account: Some(""), ..here("/work/api", "claude:s1") };
    assert_eq!(snoozes.stand(&named, T0), Stand::Asleep { until: Some(T0 + HOUR) });
    let tricky = Whose { computer: Some("studio\u{1f}x"), account: Some("y"), ..here("/work/api", "claude:s1") };
    let plain = Whose { computer: Some("studio"), account: Some("x\u{1f}y"), ..here("/work/api", "claude:s1") };
    let mut other = Snoozes::default();
    other.snooze(&tricky, Some(T0 + HOUR), T0).unwrap();
    assert_eq!(other.stand(&plain, T0), Stand::Awake, "a character inside a name cannot move the line between two names");
}

// ---- when a row comes back ------------------------------------------------------------------------------------------------

#[test]
fn a_row_is_hidden_until_its_time_and_comes_back_at_it() {
    let mut snoozes = Snoozes::default();
    let session = here("/work/api", "claude:s1");
    snoozes.snooze(&session, Some(T0 + HOUR), T0).unwrap();
    assert_eq!(snoozes.stand(&session, T0 + HOUR - 1), Stand::Asleep { until: Some(T0 + HOUR) });
    assert_eq!(snoozes.stand(&session, T0 + HOUR), Stand::Woke(Woke { at: T0 + HOUR, why: Why::Time }), "at the very moment");
    assert!(!snoozes.has_due(T0 + HOUR - 1));
    assert!(snoozes.has_due(T0 + HOUR));
    assert_eq!(snoozes.next_due(T0), Some(T0 + HOUR));
}

#[test]
fn a_row_comes_back_once_and_the_second_look_finds_nothing_to_do() {
    let mut snoozes = Snoozes::default();
    let (one, two) = (here("/work/api", "claude:s1"), here("/work/api", "claude:s2"));
    snoozes.snooze(&one, Some(T0 + HOUR), T0).unwrap();
    snoozes.snooze(&two, Some(T0 + 3 * HOUR), T0).unwrap();
    let woken = snoozes.wake_due(T0 + HOUR + 5 * MINUTE);
    assert_eq!(woken.len(), 1);
    assert_eq!(woken[0].stored(), one.stored(), "it says whose it was, whole");
    assert_eq!(woken[0].woke, Woke { at: T0 + HOUR, why: Why::Time }, "it says when it was due and not when it was looked at");
    assert!(snoozes.wake_due(T0 + HOUR + 6 * MINUTE).is_empty(), "the same one is never woken twice");
    assert!(!snoozes.has_due(T0 + HOUR + 6 * MINUTE));
    assert_eq!(snoozes.stand(&one, T0 + 9 * HOUR), Stand::Woke(Woke { at: T0 + HOUR, why: Why::Time }), "and it stays back until it is looked at");
    assert_eq!(snoozes.stand(&two, T0 + HOUR + 6 * MINUTE), Stand::Asleep { until: Some(T0 + 3 * HOUR) });
    assert_eq!(snoozes.next_due(T0 + HOUR + 6 * MINUTE), Some(T0 + 3 * HOUR));
}

// Mended to the new fact: a look names a snooze by the whole of what it is kept under (`Whose::stored`: Computer, account, folder and session) and no longer by its session alone, so
// that the same id in two folders is two names (the test after this one). What each line asserts is what it asserted.
#[test]
fn a_return_that_nobody_can_name_is_left_for_a_look_that_can_and_the_row_is_back_all_the_same() {
    let mut snoozes = Snoozes::default();
    let (listed, elsewhere) = (here("/work/api", "claude:s1"), here("/work/other", "claude:s2"));
    snoozes.snooze(&listed, Some(T0 + HOUR), T0).unwrap();
    snoozes.snooze(&elsewhere, Some(T0 + HOUR), T0).unwrap();
    let late = T0 + 2 * HOUR;
    let knows = |stored: &str| stored == listed.stored();
    assert!(snoozes.has_due_named(late, knows));
    assert!(!snoozes.has_due_named(late, |_| false), "nothing is due for a look that can name nothing");
    // A look that can name no session marks nothing: the mark is made once, and a mark that nobody could say is made for good.
    assert!(snoozes.wake_due_named(late, |_| false).is_empty());
    assert!(snoozes.has_due(late), "so both are still to be marked");
    // One that names a session marks that one, once, and leaves the other as it was.
    let woken = snoozes.wake_due_named(late, knows);
    assert_eq!(woken.len(), 1);
    assert_eq!(woken[0].stored(), listed.stored());
    assert!(snoozes.wake_due_named(late + MINUTE, knows).is_empty(), "once");
    assert!(snoozes.has_due(late + MINUTE), "the other is still not marked");
    assert!(!snoozes.has_due_named(late + MINUTE, knows), "and the look that named the first has nothing left to do");
    for session in [&listed, &elsewhere] {
        assert_eq!(snoozes.stand(session, late + MINUTE), Stand::Woke(Woke { at: T0 + HOUR, why: Why::Time }), "both rows are back by the clock");
    }
    // The look that lists the other one marks it, with the time that it was due.
    let woken = snoozes.wake_due_named(late + 5 * MINUTE, |stored| stored == elsewhere.stored());
    assert_eq!(woken.len(), 1);
    assert_eq!(woken[0].woke, Woke { at: T0 + HOUR, why: Why::Time });
    assert!(!snoozes.has_due(late + 5 * MINUTE));
}

#[test]
fn the_same_id_in_two_folders_is_two_snoozes_that_a_look_wakes_one_at_a_time_whichever_comes_first() {
    let (north, south) = (here("/work/north", "claude:s1"), here("/work/south", "claude:s1"));
    let (is_north, is_south) = (|stored: &str| stored == north.stored(), |stored: &str| stored == south.stored());
    // The folder that comes to its time first is the north one, and the other still sleeps.
    let mut snoozes = Snoozes::default();
    snoozes.snooze(&north, Some(T0 + HOUR), T0).unwrap();
    snoozes.snooze(&south, Some(T0 + 3 * HOUR), T0).unwrap();
    let first = T0 + HOUR + 5 * MINUTE;
    assert!(!snoozes.has_due_named(first, is_south), "a look that lists the south folder has nothing due, though its id is the id of the one that came back");
    assert!(snoozes.wake_due_named(first, is_south).is_empty(), "and marks nothing");
    assert_eq!(snoozes.stand(&south, first), Stand::Asleep { until: Some(T0 + 3 * HOUR) });
    assert!(snoozes.has_due_named(first, is_north));
    let woken = snoozes.wake_due_named(first, is_north);
    assert_eq!(woken.iter().map(Woken::stored).collect::<Vec<_>>(), [north.stored()], "the one that came back is told whole, and it is the north one");
    assert_eq!(woken[0].woke, Woke { at: T0 + HOUR, why: Why::Time });
    assert_eq!(snoozes.stand(&south, first + MINUTE), Stand::Asleep { until: Some(T0 + 3 * HOUR) }, "the other is as it was");
    // Then the south one comes to its time: the look of the north folder has nothing left, and the look of the south folder marks that one, once.
    let second = T0 + 3 * HOUR + MINUTE;
    assert!(!snoozes.has_due_named(second, is_north));
    assert!(snoozes.wake_due_named(second, is_north).is_empty());
    let woken = snoozes.wake_due_named(second, is_south);
    assert_eq!(woken.iter().map(Woken::stored).collect::<Vec<_>>(), [south.stored()]);
    assert_eq!(woken[0].woke, Woke { at: T0 + 3 * HOUR, why: Why::Time });
    assert!(!snoozes.has_due(second + MINUTE));

    // The other way round: the south folder is the first to come to its time while the north one sleeps on, and it is the south one that is marked and told.
    let mut snoozes = Snoozes::default();
    snoozes.snooze(&north, Some(T0 + 3 * HOUR), T0).unwrap();
    snoozes.snooze(&south, Some(T0 + HOUR), T0).unwrap();
    assert!(!snoozes.has_due_named(first, is_north), "the north folder's is still asleep, whatever its id is the id of");
    let woken = snoozes.wake_due_named(first, |_| true);
    assert_eq!(woken.iter().map(Woken::stored).collect::<Vec<_>>(), [south.stored()]);
    assert_eq!(snoozes.stand(&north, first), Stand::Asleep { until: Some(T0 + 3 * HOUR) });
}

#[test]
fn a_computer_that_slept_through_the_time_and_a_window_that_was_closed_over_it_show_the_row_on_the_first_look() {
    let mut snoozes = Snoozes::default();
    let session = here("/work/api", "codex:s9");
    snoozes.snooze(&session, Some(T0 + 8 * HOUR), T0).unwrap();
    // The look comes a day late: nothing ran in between, and the row is back all the same, with the time that it was due.
    let late = T0 + DAY + 2 * HOUR;
    assert_eq!(snoozes.stand(&session, late), Stand::Woke(Woke { at: T0 + 8 * HOUR, why: Why::Time }));
    let woken = snoozes.wake_due(late);
    assert_eq!(woken.len(), 1, "and it is told once");
    assert!(snoozes.wake_due(late + HOUR).is_empty());
}

#[test]
fn a_clock_set_back_to_before_the_snooze_was_made_brings_the_row_back_and_a_small_step_does_not() {
    let mut snoozes = Snoozes::default();
    let session = here("/work/api", "claude:s1");
    snoozes.snooze(&session, Some(T0 + 4 * HOUR), T0).unwrap();
    // A clock that keeps to the network steps back by a second or two: nothing happens.
    assert_eq!(snoozes.stand(&session, T0 - 30_000), Stand::Asleep { until: Some(T0 + 4 * HOUR) });
    // A clock that was set back by a day is not one to hide a Thread for a day on.
    assert_eq!(snoozes.stand(&session, T0 - DAY), Stand::Woke(Woke { at: T0 - DAY, why: Why::Clock }));
    let woken = snoozes.wake_due(T0 - DAY);
    assert_eq!(woken.len(), 1);
    assert_eq!(woken[0].woke.why, Why::Clock);
    assert!(snoozes.wake_due(T0 - DAY + MINUTE).is_empty(), "once");
    // A clock set back that is still after the moment it was made keeps the time that was chosen.
    let mut again = Snoozes::default();
    again.snooze(&session, Some(T0 + 4 * HOUR), T0).unwrap();
    assert_eq!(again.stand(&session, T0 + HOUR), Stand::Asleep { until: Some(T0 + 4 * HOUR) });
    assert_eq!(again.stand(&session, T0 + 30 * MINUTE), Stand::Asleep { until: Some(T0 + 4 * HOUR) }, "the time is the instant that was chosen, whatever the clock did in between");
}

#[test]
fn a_time_that_is_not_ahead_or_is_more_than_a_year_away_is_not_made() {
    let mut snoozes = Snoozes::default();
    let session = here("/work/api", "claude:s1");
    assert_eq!(snoozes.snooze(&session, Some(T0), T0), Err(Refused::Past));
    assert_eq!(snoozes.snooze(&session, Some(T0 - HOUR), T0), Err(Refused::Past));
    assert_eq!(snoozes.snooze(&session, Some(T0 + FURTHEST_MS + 1), T0), Err(Refused::TooFar));
    assert_eq!(snoozes.stand(&session, T0), Stand::Awake, "a refusal leaves nothing behind");
    assert!(snoozes.snooze(&session, Some(T0 + FURTHEST_MS), T0).is_ok());
}

#[test]
fn a_snooze_with_no_time_waits_for_the_agent_and_is_over_in_a_year_at_the_latest() {
    let mut snoozes = Snoozes::default();
    let session = here("/work/api", "claude:s1");
    snoozes.snooze(&session, None, T0).unwrap();
    assert_eq!(snoozes.stand(&session, T0 + 100 * DAY), Stand::Asleep { until: None });
    assert_eq!(snoozes.next_due(T0), Some(T0 + FURTHEST_MS));
    assert_eq!(snoozes.stand(&session, T0 + FURTHEST_MS), Stand::Woke(Woke { at: T0 + FURTHEST_MS, why: Why::Time }));
}

#[test]
fn a_file_that_a_hand_wrote_with_a_time_far_beyond_a_year_is_read_as_a_year() {
    let dir = folder("far");
    let path = dir.join(FILE);
    let key = here("/work/api", "claude:s1").stored();
    let text = serde_json::json!({ "snoozes": { key: { "until": i64::MAX, "set_at": T0 } } });
    std::fs::write(&path, text.to_string()).unwrap();
    let snoozes = load(&path);
    assert_eq!(snoozes.stand(&here("/work/api", "claude:s1"), T0 + FURTHEST_MS), Stand::Woke(Woke { at: T0 + FURTHEST_MS, why: Why::Time }));
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- what ends a snooze early ---------------------------------------------------------------------------------------------

#[test]
fn a_question_a_permission_request_or_an_error_ends_a_snooze_once() {
    for why in [Why::Asked, Why::Failed] {
        let mut snoozes = Snoozes::default();
        let session = here("/work/api", "claude:s1");
        snoozes.snooze(&session, Some(T0 + 8 * HOUR), T0).unwrap();
        assert!(snoozes.wake_early(&session, why, T0 + HOUR, T0 + HOUR), "{why:?} ends it");
        assert_eq!(snoozes.stand(&session, T0 + HOUR), Stand::Woke(Woke { at: T0 + HOUR, why }));
        assert!(!snoozes.wake_early(&session, why, T0 + 2 * HOUR, T0 + 2 * HOUR), "the same news again is nothing: {why:?}");
        assert!(!snoozes.wake_early(&session, Why::Failed, T0 + 2 * HOUR, T0 + 2 * HOUR), "and another kind of news for a row that is back is nothing either");
        assert_eq!(snoozes.stand(&session, T0 + 3 * HOUR), Stand::Woke(Woke { at: T0 + HOUR, why }), "the first reason stays");
    }
}

#[test]
fn routine_work_of_the_agent_never_ends_a_snooze() {
    let mut snoozes = Snoozes::default();
    let session = here("/work/api", "claude:s1");
    snoozes.snooze(&session, Some(T0 + 8 * HOUR), T0).unwrap();
    for why in [Why::Time, Why::Clock, Why::Other] {
        assert!(!snoozes.wake_early(&session, why, T0 + HOUR, T0 + HOUR), "{why:?} is not a request for the person");
    }
    assert_eq!(snoozes.stand(&session, T0 + 2 * HOUR), Stand::Asleep { until: Some(T0 + 8 * HOUR) }, "it is still asleep");
}

#[test]
fn a_question_that_was_there_when_the_snooze_was_made_is_not_news_and_a_new_one_is() {
    let mut snoozes = Snoozes::default();
    let session = here("/work/api", "claude:s1");
    snoozes.snooze(&session, Some(T0 + 8 * HOUR), T0).unwrap();
    assert!(!snoozes.wake_early(&session, Why::Asked, T0 - HOUR, T0 + MINUTE), "asked before: the person said ask me later");
    assert!(!snoozes.wake_early(&session, Why::Asked, T0, T0 + MINUTE), "the moment of the press is before it");
    assert!(snoozes.wake_early(&session, Why::Asked, T0 + 1, T0 + MINUTE), "after it is news");
}

#[test]
fn news_of_a_session_that_is_not_asleep_or_was_taken_up_wakes_and_marks_nothing() {
    let mut snoozes = Snoozes::default();
    let (asleep, other) = (here("/work/api", "claude:s1"), here("/work/api", "claude:s2"));
    snoozes.snooze(&asleep, Some(T0 + 8 * HOUR), T0).unwrap();
    assert!(!snoozes.wake_early(&other, Why::Failed, T0 + HOUR, T0 + HOUR), "a session with no snooze");
    assert_eq!(snoozes.len(), 1, "and no mark is made for it");
    // The person opened it: the snooze is let go of, and a late word about it ends nothing and leaves nothing.
    assert!(snoozes.forget(&asleep));
    assert!(!snoozes.wake_early(&asleep, Why::Failed, T0 + 2 * HOUR, T0 + 2 * HOUR));
    assert!(snoozes.is_empty());
    // A row that came back at its time is not woken again by news.
    let mut late = Snoozes::default();
    late.snooze(&asleep, Some(T0 + HOUR), T0).unwrap();
    assert!(!late.wake_early(&asleep, Why::Asked, T0 + 2 * HOUR, T0 + 2 * HOUR), "its time is past: it is back already, by the time");
    assert_eq!(late.wake_due(T0 + 2 * HOUR).len(), 1, "and the time says so once");
}

#[test]
fn a_question_of_a_session_ends_its_snooze_in_every_folder_that_it_is_news_for_and_only_those() {
    // A pane has the session and not the folder (`wake_early_session`): what it says is said to every snooze of that session on its Computer, and each of them keeps its own rules.
    let (north, south) = (here("/work/north", "claude:s1"), here("/work/south", "claude:s1"));
    let (other_id, studio) = (here("/work/north", "claude:s2"), Whose { computer: Some("studio"), ..north });
    let mut snoozes = Snoozes::default();
    for session in [&north, &other_id, &studio] {
        snoozes.snooze(session, Some(T0 + 8 * HOUR), T0).unwrap();
    }
    // The south folder's snooze was made after the agent asked: the person said ask me later, and that question is not news for it.
    snoozes.snooze(&south, Some(T0 + 8 * HOUR), T0 + 2 * MINUTE).unwrap();
    let (asked, now) = (T0 + MINUTE, T0 + 3 * MINUTE);
    assert_eq!(snoozes.wake_early_session(None, "claude:s1", Why::Time, asked, now), 0, "a time is no news of a session");
    assert_eq!(snoozes.wake_early_session(None, "claude:s1", Why::Asked, asked, now), 1, "only the snooze that the question came after");
    assert_eq!(snoozes.stand(&north, now), Stand::Woke(Woke { at: now, why: Why::Asked }));
    assert_eq!(snoozes.stand(&south, now), Stand::Asleep { until: Some(T0 + 8 * HOUR) }, "the other folder's was made later, and sleeps on");
    for session in [&other_id, &studio] {
        assert_eq!(snoozes.stand(session, now), Stand::Asleep { until: Some(T0 + 8 * HOUR) }, "another session, and the same id on another Computer, are not asked");
    }
    // An error that comes later is news for the south folder's snooze, and the north one that is back keeps its first reason.
    let later = T0 + 4 * MINUTE;
    assert_eq!(snoozes.wake_early_session(None, "claude:s1", Why::Failed, later, later), 1);
    assert_eq!(snoozes.stand(&north, later), Stand::Woke(Woke { at: now, why: Why::Asked }));
    assert_eq!(snoozes.stand(&south, later), Stand::Woke(Woke { at: later, why: Why::Failed }));
    assert_eq!(snoozes.wake_early_session(None, "claude:s1", Why::Asked, later + MINUTE, later + MINUTE), 0, "nothing of it is left asleep");
    assert_eq!(snoozes.len(), 4);
}

// ---- the person acts ------------------------------------------------------------------------------------------------------

#[test]
fn a_second_snooze_replaces_the_first_and_a_row_that_came_back_can_be_snoozed_again() {
    let mut snoozes = Snoozes::default();
    let session = here("/work/api", "claude:s1");
    snoozes.snooze(&session, Some(T0 + HOUR), T0).unwrap();
    snoozes.snooze(&session, Some(T0 + 5 * HOUR), T0 + MINUTE).unwrap();
    assert_eq!(snoozes.len(), 1, "one snooze for a session, never two");
    assert_eq!(snoozes.stand(&session, T0 + 2 * HOUR), Stand::Asleep { until: Some(T0 + 5 * HOUR) }, "the later press is the one that stands");
    assert!(snoozes.wake_due(T0 + 2 * HOUR).is_empty(), "a time that was replaced does not come");
    // It came back, and is put to sleep again from the look at it: the mark of its return is gone.
    snoozes.wake_due(T0 + 6 * HOUR);
    assert!(matches!(snoozes.stand(&session, T0 + 6 * HOUR), Stand::Woke(_)));
    snoozes.snooze(&session, Some(T0 + 9 * HOUR), T0 + 6 * HOUR).unwrap();
    assert_eq!(snoozes.stand(&session, T0 + 7 * HOUR), Stand::Asleep { until: Some(T0 + 9 * HOUR) });
}

#[test]
fn letting_go_of_a_snooze_asleep_or_back_puts_the_session_in_its_list_and_a_second_press_does_nothing() {
    let mut snoozes = Snoozes::default();
    let session = here("/work/api", "claude:s1");
    snoozes.snooze(&session, Some(T0 + HOUR), T0).unwrap();
    assert!(snoozes.forget(&session), "an unsnooze");
    assert_eq!(snoozes.stand(&session, T0), Stand::Awake);
    assert!(!snoozes.forget(&session), "nothing to let go of");
    snoozes.snooze(&session, Some(T0 + HOUR), T0).unwrap();
    snoozes.wake_due(T0 + 2 * HOUR);
    assert!(snoozes.forget(&session), "a row that is back and was looked at");
    assert_eq!(snoozes.stand(&session, T0 + 2 * HOUR), Stand::Awake);
    assert!(snoozes.is_empty());
}

#[test]
fn an_unsnooze_lets_go_of_the_snooze_of_one_folder_and_opening_archiving_or_deleting_lets_go_of_the_session_in_every_folder() {
    let (north, south) = (here("/work/north", "claude:s1"), here("/work/south", "claude:s1"));
    let (other_id, studio, work) = (here("/work/north", "claude:s2"), Whose { computer: Some("studio"), ..north }, Whose { account: Some("work"), ..north });
    // Unsnooze is of the row that it is pressed on: the same id in the other folder keeps its snooze, asleep or back.
    let mut snoozes = Snoozes::default();
    snoozes.snooze(&north, Some(T0 + HOUR), T0).unwrap();
    snoozes.snooze(&south, Some(T0 + 4 * HOUR), T0).unwrap();
    assert!(snoozes.forget(&north));
    assert_eq!(snoozes.stand(&north, T0 + MINUTE), Stand::Awake);
    assert_eq!(snoozes.stand(&south, T0 + MINUTE), Stand::Asleep { until: Some(T0 + 4 * HOUR) }, "the other folder's snooze is not let go of");
    assert!(!snoozes.forget(&north), "and a second press on the same row has nothing to let go of");
    snoozes.snooze(&north, Some(T0 + 2 * HOUR), T0 + 2 * MINUTE).unwrap();
    assert_eq!(snoozes.wake_due(T0 + 5 * HOUR).len(), 2, "both come back at their times");
    assert!(snoozes.forget(&south));
    assert_eq!(snoozes.stand(&south, T0 + 5 * HOUR), Stand::Awake);
    assert!(matches!(snoozes.stand(&north, T0 + 5 * HOUR), Stand::Woke(_)), "the return that nobody looked at in the other folder is as it was");

    // A session that is opened, put in the fold or deleted is let go of in every folder and on every account that it sleeps in, on its own Computer: a pane and the fold have the session,
    // and not the folder. Another session, and the same id on another Computer, are left.
    let mut all = Snoozes::default();
    all.snooze(&north, Some(T0 + HOUR), T0).unwrap();
    for session in [&south, &work, &other_id, &studio] {
        all.snooze(session, Some(T0 + 4 * HOUR), T0).unwrap();
    }
    assert_eq!(all.wake_due(T0 + 2 * HOUR).len(), 1, "the north folder's is back and nobody looked at it");
    assert_eq!(all.forget_session(None, "claude:s1"), 3, "the one that is back and the two that sleep, whatever the folder and the account");
    for session in [&north, &south, &work] {
        assert_eq!(all.stand(session, T0 + 2 * HOUR), Stand::Awake);
    }
    for session in [&other_id, &studio] {
        assert_eq!(all.stand(session, T0 + 2 * HOUR), Stand::Asleep { until: Some(T0 + 4 * HOUR) });
    }
    assert_eq!(all.forget_session(None, "claude:s1"), 0, "a second look finds nothing to let go of");
    assert_eq!(all.len(), 2);
}

#[test]
fn the_undo_of_a_press_takes_back_that_press_for_that_folder_and_account_and_no_other() {
    let (api_a, api_b) = (here("/work/a/api", "claude:s1"), here("/work/b/api", "claude:s1"));
    let work = Whose { account: Some("work"), ..api_a };
    let mut snoozes = Snoozes::default();
    // The same id is asleep in a second folder and on an account when the press for the first is made and taken back.
    snoozes.snooze(&api_b, Some(T0 + 3 * HOUR), T0).unwrap();
    snoozes.snooze(&work, None, T0).unwrap();
    let pressed = snoozes.snooze_pressed(&api_a, Some(T0 + HOUR), T0 + MINUTE).unwrap();
    assert_eq!(snoozes.stand(&api_a, T0 + MINUTE), Stand::Asleep { until: Some(T0 + HOUR) });
    assert!(snoozes.undo(&pressed));
    assert_eq!(snoozes.stand(&api_a, T0 + MINUTE), Stand::Awake, "its own press is taken back");
    assert_eq!(snoozes.stand(&api_b, T0 + MINUTE), Stand::Asleep { until: Some(T0 + 3 * HOUR) }, "the same id in another folder stays asleep");
    assert_eq!(snoozes.stand(&work, T0 + MINUTE), Stand::Asleep { until: None }, "and so does the same id on an account");
    assert_eq!(snoozes.len(), 2);
    assert!(!snoozes.undo(&pressed), "the press is over: a second Undo does nothing");
}

#[test]
fn the_undo_of_a_press_puts_the_session_as_it_stood_before_it_asleep_or_back_and_not_looked_at() {
    let session = here("/work/api", "claude:s1");
    // A row that came back and was not looked at, put to sleep again and taken back, is that row again, with the mark of its return.
    let mut back = Snoozes::default();
    back.snooze(&session, Some(T0 + HOUR), T0).unwrap();
    back.wake_due(T0 + 2 * HOUR);
    let came = back.stand(&session, T0 + 2 * HOUR);
    assert!(matches!(came, Stand::Woke(_)));
    let pressed = back.snooze_pressed(&session, Some(T0 + 6 * HOUR), T0 + 2 * HOUR).unwrap();
    assert_eq!(back.stand(&session, T0 + 3 * HOUR), Stand::Asleep { until: Some(T0 + 6 * HOUR) });
    assert!(back.undo(&pressed));
    assert_eq!(back.stand(&session, T0 + 3 * HOUR), came, "it came back and was not looked at, as it was");
    // A press that replaced a snooze that was asleep puts that one back, with its own time.
    let mut asleep = Snoozes::default();
    asleep.snooze(&session, Some(T0 + 8 * HOUR), T0).unwrap();
    let pressed = asleep.snooze_pressed(&session, Some(T0 + 2 * HOUR), T0 + MINUTE).unwrap();
    assert!(asleep.undo(&pressed));
    assert_eq!(asleep.stand(&session, T0 + 2 * MINUTE), Stand::Asleep { until: Some(T0 + 8 * HOUR) });
    // A press on a session that had none leaves none.
    let mut none = Snoozes::default();
    let pressed = none.snooze_pressed(&session, None, T0).unwrap();
    assert!(none.undo(&pressed));
    assert!(none.is_empty(), "nothing is kept of a press that was taken back");
}

#[test]
fn the_undo_of_a_press_that_is_over_brings_nothing_back() {
    let session = here("/work/api", "claude:s1");
    // Its time came and the row was marked back: an Undo would put it to sleep again.
    let mut came = Snoozes::default();
    let pressed = came.snooze_pressed(&session, Some(T0 + HOUR), T0).unwrap();
    came.wake_due(T0 + HOUR);
    assert!(!came.undo(&pressed));
    assert!(matches!(came.stand(&session, T0 + HOUR), Stand::Woke(_)), "it stays back");
    // The person let it go and put it to sleep again: the line of the first press has nothing of it, and the second press is the one that stands.
    let mut again = Snoozes::default();
    let first = again.snooze_pressed(&session, Some(T0 + HOUR), T0).unwrap();
    again.forget(&session);
    let second = again.snooze_pressed(&session, Some(T0 + 4 * HOUR), T0 + MINUTE).unwrap();
    assert!(!again.undo(&first), "the first press is over");
    assert_eq!(again.stand(&session, T0 + 2 * MINUTE), Stand::Asleep { until: Some(T0 + 4 * HOUR) });
    assert!(again.undo(&second));
    assert!(again.is_empty());
}

#[test]
fn what_nobody_looked_at_for_a_month_is_let_go_of_and_the_file_never_grows_past_its_most() {
    let mut snoozes = Snoozes::default();
    let session = here("/work/api", "claude:s1");
    snoozes.snooze(&session, Some(T0 + HOUR), T0).unwrap();
    snoozes.wake_due(T0 + HOUR);
    assert!(snoozes.wake_due(T0 + HOUR + WOKE_KEPT_MS + 1).is_empty());
    assert!(snoozes.is_empty(), "the mark of a return that nobody looked at for a month is gone");
    for n in 0..(MOST + 25) {
        let id = format!("claude:s{n}");
        snoozes.snooze(&Whose { session: &id, ..session }, Some(T0 + HOUR), T0 + n as i64).unwrap();
    }
    assert_eq!(snoozes.len(), MOST);
    assert_eq!(snoozes.stand(&here("/work/api", "claude:s0"), T0), Stand::Awake, "the oldest went");
    assert_ne!(snoozes.stand(&here("/work/api", &format!("claude:s{}", MOST + 24)), T0 + MOST as i64 + 30), Stand::Awake, "the newest stayed");
}

// ---- the file -------------------------------------------------------------------------------------------------------------

#[test]
fn a_snooze_is_written_read_and_let_go_of_and_stays_after_the_window_is_gone() {
    let dir = folder("roundtrip");
    let path = dir.join(FILE);
    let session = here("/work/api", "claude:s1");
    let done = edit(&path, |snoozes| snoozes.snooze(&session, Some(T0 + HOUR), T0));
    done.saved.unwrap();
    assert_eq!(done.out, Some(Ok(())));
    // A window that opens later reads it from the file and from nowhere else.
    assert_eq!(load(&path).stand(&session, T0), Stand::Asleep { until: Some(T0 + HOUR) });
    // A restart over its time: the first look finds it back, and the one wake is written once.
    let woken = edit(&path, |snoozes| snoozes.wake_due(T0 + 2 * HOUR));
    woken.saved.unwrap();
    assert_eq!(woken.out.unwrap().len(), 1);
    let again = edit(&path, |snoozes| snoozes.wake_due(T0 + 3 * HOUR));
    assert!(again.out.unwrap().is_empty(), "a second start over the same time wakes nothing");
    assert_eq!(load(&path).stand(&session, T0 + 3 * HOUR), Stand::Woke(Woke { at: T0 + HOUR, why: Why::Time }));
    edit(&path, |snoozes| snoozes.forget(&session)).saved.unwrap();
    assert_eq!(load(&path).stand(&session, T0), Stand::Awake);
    assert!(load(&path).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_same_id_in_two_folders_is_two_snoozes_in_the_file_and_each_is_woken_at_its_own_time_after_a_restart() {
    let dir = folder("pair-restart");
    let path = dir.join(FILE);
    let (north, south) = (here("/work/north", "claude:s1"), here("/work/south", "claude:s1"));
    edit(&path, |snoozes| snoozes.snooze(&north, Some(T0 + HOUR), T0)).saved.unwrap();
    edit(&path, |snoozes| snoozes.snooze(&south, Some(T0 + 4 * HOUR), T0)).saved.unwrap();
    // The window is gone. The one that opens later reads the file alone and finds both, each with its own time.
    let restarted = load(&path);
    assert_eq!(restarted.len(), 2, "one id, two folders, two snoozes");
    assert_eq!(restarted.stand(&north, T0 + MINUTE), Stand::Asleep { until: Some(T0 + HOUR) });
    assert_eq!(restarted.stand(&south, T0 + MINUTE), Stand::Asleep { until: Some(T0 + 4 * HOUR) });
    // It opens over the north folder's time and not the south folder's: the first look marks the one and writes it, and the other sleeps on.
    let first = edit(&path, |snoozes| snoozes.wake_due(T0 + 2 * HOUR));
    first.saved.unwrap();
    let woken = first.out.unwrap();
    assert_eq!(woken.iter().map(Woken::stored).collect::<Vec<_>>(), [north.stored()], "it says whole whose it was");
    assert_eq!(load(&path).stand(&north, T0 + 2 * HOUR), Stand::Woke(Woke { at: T0 + HOUR, why: Why::Time }));
    assert_eq!(load(&path).stand(&south, T0 + 2 * HOUR), Stand::Asleep { until: Some(T0 + 4 * HOUR) });
    assert!(edit(&path, |snoozes| snoozes.wake_due(T0 + 3 * HOUR)).out.unwrap().is_empty(), "the next start has nothing to mark");
    // Another start over the south folder's time marks that one alone.
    let second = edit(&path, |snoozes| snoozes.wake_due(T0 + 5 * HOUR));
    second.saved.unwrap();
    let woken = second.out.unwrap();
    assert_eq!(woken.iter().map(Woken::stored).collect::<Vec<_>>(), [south.stored()]);
    assert_eq!(load(&path).stand(&south, T0 + 5 * HOUR), Stand::Woke(Woke { at: T0 + 4 * HOUR, why: Why::Time }));
    assert_eq!(load(&path).stand(&north, T0 + 5 * HOUR), Stand::Woke(Woke { at: T0 + HOUR, why: Why::Time }), "and the north one is as it was marked");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_change_that_changes_nothing_writes_no_file() {
    let dir = folder("nothing");
    let path = dir.join(FILE);
    let done = edit(&path, |snoozes| snoozes.wake_due(T0));
    done.saved.unwrap();
    assert!(!path.exists(), "no file was made for a look that found nothing");
    edit(&path, |snoozes| snoozes.snooze(&here("/work/api", "claude:s1"), Some(T0 + HOUR), T0)).saved.unwrap();
    let before = std::fs::read_to_string(&path).unwrap();
    edit(&path, |snoozes| snoozes.wake_due(T0 + MINUTE)).saved.unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "and a look that finds nothing leaves the file as it was");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn two_windows_that_each_make_a_snooze_keep_both_and_each_wakes_what_it_finds_once() {
    let dir = folder("windows");
    let path = dir.join(FILE);
    let (one, two) = (here("/work/api", "claude:s1"), here("/work/web", "claude:s1"));
    // Each window read the file before the other wrote: the second change is made on what the file says now.
    let first = load(&path);
    let second = load(&path);
    assert!(first.is_empty() && second.is_empty());
    edit(&path, |snoozes| snoozes.snooze(&one, Some(T0 + HOUR), T0)).saved.unwrap();
    edit(&path, |snoozes| snoozes.snooze(&two, Some(T0 + HOUR), T0)).saved.unwrap();
    let both = load(&path);
    assert_eq!(both.len(), 2);
    // Both windows look at the same due time: one of them wakes the rows and the other finds them woken.
    let a = edit(&path, |snoozes| snoozes.wake_due(T0 + 2 * HOUR)).out.unwrap();
    let b = edit(&path, |snoozes| snoozes.wake_due(T0 + 2 * HOUR)).out.unwrap();
    assert_eq!((a.len(), b.len()), (2, 0), "each row is told once, by whichever window looked first");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_cannot_be_read_is_kept_and_leaves_every_row_in_its_list() {
    let dir = folder("unread");
    let path = dir.join(FILE);
    std::fs::write(&path, "this is not json").unwrap();
    assert!(load(&path).is_empty(), "no snooze hides a row that nobody can read the snooze of");
    let done = edit(&path, |snoozes| snoozes.snooze(&here("/work/api", "claude:s1"), Some(T0 + HOUR), T0));
    done.saved.unwrap();
    let kept = std::fs::read_dir(&dir).unwrap().flatten().filter(|entry| entry.file_name().to_string_lossy() != FILE).count();
    assert!(kept >= 1, "what was in the file is copied beside it before the new file takes its place");
    assert_eq!(load(&path).len(), 1);
    // A look that adds nothing leaves a file that is not ours alone.
    let strange = folder("unread-quiet");
    let quiet = strange.join(FILE);
    std::fs::write(&quiet, "not json either").unwrap();
    edit(&quiet, |snoozes| snoozes.wake_due(T0)).saved.unwrap();
    assert_eq!(std::fs::read_to_string(&quiet).unwrap(), "not json either");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&strange);
}

#[test]
fn a_field_that_a_later_build_added_is_written_back_and_a_reason_it_does_not_know_is_other() {
    let dir = folder("later");
    let path = dir.join(FILE);
    let (kept, new) = (here("/work/api", "claude:s1"), here("/work/api", "claude:s2"));
    let text = serde_json::json!({
        "snoozes": { kept.stored(): { "until": T0 + 5 * HOUR, "set_at": T0, "colour": "blue", "woke": { "at": T0 + HOUR, "why": "voice" } } },
        "more": 1
    });
    std::fs::write(&path, text.to_string()).unwrap();
    assert_eq!(load(&path).stand(&kept, T0 + 2 * HOUR), Stand::Woke(Woke { at: T0 + HOUR, why: Why::Other }));
    edit(&path, |snoozes| snoozes.snooze(&new, Some(T0 + 3 * HOUR), T0)).saved.unwrap();
    let written: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(written["snoozes"][kept.stored()]["colour"], "blue", "what was not ours is written back as it was");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- the times of the menu ------------------------------------------------------------------------------------------------

fn untimed(presets: &[Preset]) -> Vec<(Choice, Option<i64>)> {
    presets.iter().map(|preset| (preset.choice, preset.until)).collect()
}

#[test]
fn the_menu_offers_the_times_that_are_ahead_soonest_first_on_the_clock_of_the_person() {
    // Thursday, 10:30 at UTC.
    let now = at(2027, 1, 14, 10, 30);
    assert_eq!(
        untimed(&presets(now, &Zone::utc())),
        vec![
            (Choice::Hour, Some(at(2027, 1, 14, 11, 30))),
            (Choice::ThreeHours, Some(at(2027, 1, 14, 13, 30))),
            (Choice::Evening, Some(at(2027, 1, 14, 18, 0))),
            (Choice::Tomorrow, Some(at(2027, 1, 15, 9, 0))),
            (Choice::NextWeek, Some(at(2027, 1, 18, 9, 0))),
            (Choice::Event, None),
        ]
    );
    // Three hours ahead of UTC: the same instant is 13:30 there, and the evening and the mornings are the ones of that clock.
    let moscow = Zone::fixed("test", 3 * 3600);
    let at_moscow = untimed(&presets(now, &moscow));
    assert_eq!(at_moscow[2], (Choice::Evening, Some(at(2027, 1, 14, 15, 0))), "six in the evening there");
    assert_eq!(at_moscow[3], (Choice::Tomorrow, Some(at(2027, 1, 15, 6, 0))), "nine in the morning there");
}

#[test]
fn an_evening_that_is_past_is_not_offered_and_a_monday_that_is_tomorrow_is_tomorrow() {
    // Thursday at ten past seven in the evening.
    let late = untimed(&presets(at(2027, 1, 14, 19, 10), &Zone::utc()));
    assert!(late.iter().all(|(choice, _)| *choice != Choice::Evening), "{late:?}");
    assert_eq!(late[0], (Choice::Hour, Some(at(2027, 1, 14, 20, 10))));
    // Ten minutes before six is too close to be a choice of its own: the hour is there.
    let near = untimed(&presets(at(2027, 1, 14, 17, 50), &Zone::utc()));
    assert!(near.iter().all(|(choice, _)| *choice != Choice::Evening), "{near:?}");
    // A Sunday: tomorrow is the Monday, and it is one line.
    let sunday = untimed(&presets(at(2027, 1, 17, 10, 0), &Zone::utc()));
    assert!(sunday.iter().all(|(choice, _)| *choice != Choice::NextWeek), "{sunday:?}");
    assert!(sunday.contains(&(Choice::Tomorrow, Some(at(2027, 1, 18, 9, 0)))));
    // A Monday: next week is the Monday after it.
    let monday = untimed(&presets(at(2027, 1, 18, 10, 0), &Zone::utc()));
    assert!(monday.contains(&(Choice::NextWeek, Some(at(2027, 1, 25, 9, 0)))), "{monday:?}");
    assert!(monday.contains(&(Choice::Tomorrow, Some(at(2027, 1, 19, 9, 0)))));
    // Just before midnight: the hour is after it, and the morning is the one after the midnight.
    let midnight = untimed(&presets(at(2027, 1, 14, 23, 50), &Zone::utc()));
    assert_eq!(midnight[0], (Choice::Hour, Some(at(2027, 1, 15, 0, 50))));
    assert!(midnight.contains(&(Choice::Tomorrow, Some(at(2027, 1, 15, 9, 0)))));
}

#[test]
fn an_hour_is_rounded_up_to_the_whole_minute_so_that_what_it_says_is_what_it_is() {
    let now = at(2027, 1, 14, 10, 30) + 25_000;
    let hour = presets(now, &Zone::utc())[0];
    assert_eq!(hour, Preset { choice: Choice::Hour, until: Some(at(2027, 1, 14, 11, 31)) });
    let exact = presets(at(2027, 1, 14, 10, 30), &Zone::utc())[0];
    assert_eq!(exact.until, Some(at(2027, 1, 14, 11, 30)), "a whole minute stays");
}

#[test]
fn tomorrow_morning_is_nine_o_clock_on_the_clock_after_the_night_that_the_clock_is_set_forward() {
    let new_york = Zone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
    // Saturday 13 March 2027, 20:00 in New York (01:00 UTC on the 14th): the clocks go forward at two in the night.
    let now = at(2027, 3, 14, 1, 0);
    let menu = untimed(&presets(now, &new_york));
    assert!(menu.contains(&(Choice::Tomorrow, Some(at(2027, 3, 14, 13, 0)))), "nine on the clock of summer time is 13:00 UTC, not 14:00: {menu:?}");
    assert!(menu.contains(&(Choice::NextWeek, Some(at(2027, 3, 15, 13, 0)))), "{menu:?}");
    assert_eq!(when_words(at(2027, 3, 14, 13, 0), now, &new_york), "Tomorrow 09:00");
    // And the night that the clock is set back: Saturday 6 November, 20:00 summer time (00:00 UTC on the 7th); nine on the 7th is on winter time, 14:00 UTC.
    let autumn = at(2027, 11, 7, 0, 0);
    let menu = untimed(&presets(autumn, &new_york));
    assert!(menu.contains(&(Choice::Tomorrow, Some(at(2027, 11, 7, 14, 0)))), "{menu:?}");
}

#[test]
fn a_clock_time_that_is_said_twice_or_never_in_a_night_is_one_moment_that_is_ahead() {
    let new_york = Zone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
    let secs = |ms: i64| ms / 1000;
    // 02:30 on 14 March 2027 is never said: the clocks jump from 02:00 to 03:00 (07:00 UTC).
    let day = zone::days_from_civil(2027, 3, 14);
    assert_eq!(when::moment_of(&new_york, day, 2 * 3600 + 1800, secs(at(2027, 3, 13, 12, 0))), Some(secs(at(2027, 3, 14, 7, 0))));
    // 01:30 on 7 November 2027 is said twice: at 05:30 UTC (summer time) and at 06:30 UTC (winter time).
    let day = zone::days_from_civil(2027, 11, 7);
    assert_eq!(when::moment_of(&new_york, day, 3600 + 1800, secs(at(2027, 11, 6, 12, 0))), Some(secs(at(2027, 11, 7, 5, 30))), "the first");
    assert_eq!(when::moment_of(&new_york, day, 3600 + 1800, secs(at(2027, 11, 7, 6, 0))), Some(secs(at(2027, 11, 7, 6, 30))), "the second, once the first is past");
    assert_eq!(when::moment_of(&new_york, day, 3600 + 1800, secs(at(2027, 11, 7, 7, 0))), None, "and none when both are past");
}

#[test]
fn a_moment_is_said_on_the_clock_the_person_has_now_and_a_zone_that_moved_changes_the_words_and_not_the_instant() {
    let now = at(2027, 1, 14, 10, 30);
    let moscow = Zone::fixed("test", 3 * 3600);
    // 13:30 there.
    assert_eq!(when_words(at(2027, 1, 14, 14, 5), now, &moscow), "17:05");
    assert_eq!(when_words(at(2027, 1, 15, 6, 0), now, &moscow), "Tomorrow 09:00");
    // The day is the day of THEIR clock: half past nine at night UTC is half past midnight tomorrow there.
    assert_eq!(when_words(at(2027, 1, 14, 21, 30), now, &moscow), "Tomorrow 00:30");
    assert_eq!(when_words(at(2027, 1, 14, 21, 30), now, &Zone::utc()), "21:30", "and the same instant on a clock at UTC");
    assert_eq!(when_words(at(2027, 1, 18, 6, 0), now, &moscow), "Mon 09:00", "within the week by the name of the day");
    assert_eq!(when_words(at(2027, 2, 6, 6, 0), now, &moscow), "6 Feb 09:00", "beyond it by the date");
    assert_eq!(when_words(at(2028, 1, 5, 6, 0), now, &moscow), "5 Jan 2028 09:00", "and with the year when it is not this one");
}

// ---- no agent reads it ----------------------------------------------------------------------------------------------------

/// Every `.rs` file under `dir`.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// A snooze is the person's own and is never told to an agent, and nothing here asks an agent a thing: no prompt, no tool of `mcp`, no hook, no hand-off and no
/// request to a model carries it, and a wake is a change in the lists and nothing else. The store is read by the window's own code and by nothing that speaks to an agent.
#[test]
fn no_code_that_talks_to_an_agent_reads_the_snoozes() {
    let src = crate::testkit::tree::root().join("src");
    let mut files = Vec::new();
    sources(&src, &mut files);
    let core = crate::testkit::tree::root().join("core/src");
    sources(&core, &mut files);
    let name = |path: &Path| path.strip_prefix(&src).or_else(|_| path.strip_prefix(&core)).unwrap().to_string_lossy().replace('\\', "/");
    let readers: Vec<String> = files
        .iter()
        .filter(|path| {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            text.contains("session_snooze::") || text.contains("session-snoozes.json") || text.contains("mod session_snooze")
        })
        .map(|path| name(path))
        .filter(|name| !name.starts_with("session_snooze"))
        .collect();
    let allowed = |name: &str| name == "main.rs" || name.starts_with("workspace/");
    let strangers: Vec<&String> = readers.iter().filter(|name| !allowed(name)).collect();
    assert!(strangers.is_empty(), "these files read the snoozes and are not the window's own code: {strangers:?}");
    let toward_agents = [
        "acp/",
        "acp.rs",
        "mcp/",
        "mcp.rs",
        "hooks/",
        "hooks.rs",
        "server.rs",
        "server_power.rs",
        "vendors/",
        "chat.rs",
        "chat_msgs.rs",
        "chat_tools.rs",
        "tsp.rs",
        "workspace/handoff",
        "handoff",
        "prompts",
        "agent_start",
        "worktree",
    ];
    for name in &readers {
        assert!(!toward_agents.iter().any(|prefix| name.starts_with(prefix)), "{name} talks to an agent and must not read the snoozes");
    }
    // The module itself says nothing of an agent: it takes a key and a moment, and gives a state back.
    let own = std::fs::read_to_string(src.join("session_snooze.rs")).unwrap();
    let before_tests = own.split("#[cfg(test)]").next().unwrap();
    for word in ["acp", "mcp", "hooks", "prompt"] {
        assert!(!before_tests.contains(&format!("crate::{word}")), "session_snooze.rs reaches for {word}");
    }
}
