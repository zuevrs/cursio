//! An Automation that repeats (`daily 09:00`, `every 1h`) across a clock that is put back while its run goes on, a history line that waits for the disk, and a start of the server after it. A moment (`at ...`) has its
//! own key and its own tests (`once_tests`, `thread_tests`); the engine's side of a clock that is put back and of a sleep is in `put_back_tests` and `slept_run_tests`. What is pinned here is the history alone: for a
//! time of a calendar it is the only word that the time was used, so that the line of the run that the correction took back (`put_back`) must still say whose run it is, or a start of the server makes the time up again
//! (`last_began`). No real agent, no socket, no server: a thread on files of its own, a clock that the test tells and a host that is a stand-in.

use super::thread_tests::{Files, Quiet, entry, old_run, utc};
use super::*;
use crate::zone::DAY;

const DAILY: &str = "daily 09:00";

/// Nine o'clock on the morning of 2026-11-06, UTC: the time that `DAILY` says.
fn nine() -> Unix {
    utc(2026, 11, 6, 9, 0)
}

/// An Automation of that name, as it ran yesterday at nine. Each test has a name of its own: what the scheduler arms is kept by name for the whole run of the tests (`note_armed`).
fn files_for(name: &str, when: &str, more: &str) -> Files {
    let files = Files::new(name, &entry(name, when, &format!("max_minutes = 600\n{more}")));
    runs::record(&files.history(), &old_run(1, name, nine() - DAY)).unwrap();
    files
}

/// The runs of the Automation in the history: the number and the start that the line of each gives.
fn lines(files: &Files, name: &str) -> Vec<(u64, Unix)> {
    files.runs().iter().filter(|run| run.schedule == name).map(|run| (run.id, run.started)).collect()
}

/// A thread whose run of nine o'clock goes on, and whose clock is then put back by five minutes at ten minutes past: the clock is still after nine, the run's start (`put_back`) is not.
fn corrected(files: &Files, host: &mut Quiet) -> Thread {
    let mut thread = files.begin(nine() - 3600);
    thread.turn(nine() + 1, host);
    thread.turn(nine() + 600, host);
    thread.turn(nine() + 300, host);
    thread
}

#[test]
fn a_time_of_a_calendar_that_a_run_went_on_through_is_not_made_up_by_a_start_after_the_clock_was_put_back() {
    let name = "repeat-effect";
    let files = files_for(name, DAILY, "");
    let mut host = Quiet::default();
    let thread = corrected(&files, &mut host);
    assert_eq!((host.started.len(), thread.engine.slots[0].due), (1, Some(nine() + DAY)), "the thread itself has no nine o'clock left to come");
    // A start of the server finds the history as the only word of what ran, and nine o'clock, which came and was run, is not made up.
    let mut later = Quiet::default();
    let mut restarted = files.begin(nine() + 700);
    assert_eq!(restarted.engine.slots[0].due, Some(nine() + DAY), "{:?}", lines(&files, name));
    restarted.turn(nine() + 701, &mut later);
    assert!(later.started.is_empty(), "nine o'clock was made up again");
    // What reads the history to say when it is next due (`cursio schedule list`, the window) says tomorrow too, and not that it is due now.
    assert_eq!(crate::schedule_cmd::next_due(&files.entry(), &files.runs(), nine() + 700), Some(nine() + DAY));
}

#[test]
fn the_line_of_a_calendar_run_that_the_correction_took_back_says_that_it_began_at_its_time_and_for_how_long() {
    let name = "repeat-line";
    let files = files_for(name, DAILY, "");
    let mut host = Quiet::default();
    let mut thread = corrected(&files, &mut host);
    // The engine holds the start that the corrected clock gives the run, before nine, so that its age does not go negative (`put_back`). The history says the time that it is the run of.
    assert_eq!(thread.engine.runs()[1].started, nine() + 1 - 300);
    assert_eq!(lines(&files, name), [(1, nine() - DAY), (2, nine())]);
    // It ends five seconds on: it took what the engine measured, ten minutes and four seconds, and its line says that from its time.
    host.look = Some(Look::Done);
    thread.turn(nine() + 305, &mut host);
    let run = files.runs().pop().unwrap();
    assert_eq!((run.status, run.started, run.finished), (Status::Done, nine(), Some(nine() + 604)));
}

#[test]
fn a_calendar_run_whose_line_waited_for_the_disk_through_a_sleep_and_a_clock_put_back_is_written_as_begun_at_its_time() {
    let name = "repeat-sleep";
    let files = files_for(name, DAILY, "");
    let mut host = Quiet::default();
    let mut thread = files.begin(nine() - 3600);
    files.take_history_away();
    thread.turn(nine() + 1, &mut host);
    assert_eq!((host.started.len(), thread.unsaved.runs.len()), (1, 1), "the run is made and its line waits");
    // The computer sleeps for six hours and wakes with a clock that is three hours ahead, which is put right at once: nine o'clock is behind it still.
    thread.engine.slept(6 * 3600);
    thread.turn(nine() + 6 * 3600 + 1, &mut host);
    thread.turn(nine() + 3 * 3600, &mut host);
    assert_eq!((thread.engine.runs()[1].status, thread.engine.slots[0].due), (Status::Running, Some(nine() + DAY)));
    // The disk is back, and the line is written at the next try as what it is, the run of nine o'clock, and not as what the correction made of it.
    files.give_history_back();
    thread.turn(nine() + 3 * 3600 + RETRY_EVERY, &mut host);
    assert!(thread.unsaved.runs.is_empty());
    assert_eq!(lines(&files, name), [(1, nine() - DAY), (2, nine())]);
    // The server is started again in its place: the run that went on is told failed, and nothing is made up.
    let mut later = Quiet::default();
    let mut restarted = files.begin(nine() + 4 * 3600);
    restarted.turn(nine() + 4 * 3600 + 1, &mut later);
    assert!(later.started.is_empty(), "nine o'clock was made up again");
    assert_eq!(files.runs().iter().map(|run| (run.id, run.status)).collect::<Vec<_>>(), [(1, Status::Done), (2, Status::Failed)]);
}

#[test]
fn a_line_that_the_correction_changed_and_the_disk_did_not_take_leaves_the_line_before_it_which_is_right_too() {
    let name = "repeat-old-line";
    let files = files_for(name, DAILY, "");
    let mut host = Quiet::default();
    let mut thread = files.begin(nine() - 3600);
    thread.turn(nine() + 1, &mut host);
    thread.turn(nine() + 600, &mut host);
    assert_eq!(lines(&files, name), [(1, nine() - DAY), (2, nine() + 1)]);
    // The disk goes before the clock is put back: the history keeps the line that says when the run began.
    files.take_history_away();
    thread.turn(nine() + 300, &mut host);
    assert_eq!(thread.unsaved.runs.len(), 1);
    files.give_history_back();
    assert_eq!(lines(&files, name), [(1, nine() - DAY), (2, nine() + 1)]);
    let mut later = Quiet::default();
    files.begin(nine() + 700).turn(nine() + 701, &mut later);
    assert!(later.started.is_empty(), "nine o'clock was made up again");
}

#[test]
fn a_start_that_finds_no_line_of_a_calendar_run_makes_its_time_up_once_and_no_start_after_that_does() {
    // The limit of what can be kept, as for a moment (`thread_tests`) but with no key to fall back on: a line that was never written cannot be found again, and a time of a calendar has
    // no word but its line. If a way is ever chosen to refuse a run that cannot be recorded, this is the test that it changes.
    let name = "repeat-nothing";
    let files = files_for(name, DAILY, "");
    let mut host = Quiet::default();
    let mut thread = files.begin(nine() - 3600);
    files.take_history_away();
    thread.turn(nine() + 1, &mut host);
    assert_eq!((host.started.len(), thread.unsaved.runs.len()), (1, 1));
    drop(thread);
    files.give_history_back();
    let (mut again, mut third) = (Quiet::default(), Quiet::default());
    let mut restarted = files.begin(nine() + 700);
    restarted.turn(nine() + 701, &mut again);
    assert_eq!(again.started.len(), 1, "what was not written is made up, once");
    assert_eq!(restarted.engine.runs().last().map(|run| run.why.as_str()), Some("catch-up"));
    files.begin(nine() + 900).turn(nine() + 901, &mut third);
    assert!(third.started.is_empty(), "the line of the one that was made up is the word now");
}

#[test]
fn a_run_that_waits_for_the_disk_is_written_as_it_is_when_its_automation_is_taken_out_and_another_goes_on_by_its_own_time() {
    let (name, other) = ("repeat-gone", "repeat-other");
    let both = format!("{}{}", entry(name, DAILY, "max_minutes = 600"), entry(other, "daily 12:00", "max_minutes = 600"));
    let files = Files::new(name, &both);
    runs::record(&files.history(), &old_run(1, name, nine() - DAY)).unwrap();
    runs::record(&files.history(), &old_run(2, other, nine() + 3 * 3600 - DAY)).unwrap();
    let mut host = Quiet::default();
    let mut thread = files.begin(nine() - 3600);
    files.take_history_away();
    thread.turn(nine() + 1, &mut host);
    // The person takes the Automation out of the file while its run goes on and its line waits; the clock is put back by the five minutes.
    files.put(&entry(other, "daily 12:00", "max_minutes = 600"));
    thread.turn(nine() + 600, &mut host);
    thread.turn(nine() + 300, &mut host);
    assert_eq!(thread.engine.slots.len(), 1);
    // The other Automation comes on its own time, whatever waits behind it.
    thread.turn(nine() + 3 * 3600 + 1, &mut host);
    assert_eq!(host.started.len(), 2);
    files.give_history_back();
    thread.turn(nine() + 3 * 3600 + 1 + RETRY_EVERY, &mut host);
    assert!(thread.unsaved.runs.is_empty());
    assert_eq!(lines(&files, name), [(1, nine() - DAY), (3, nine())], "the run of the Automation that is gone is written as begun at its time");
    assert_eq!(lines(&files, other), [(2, nine() + 3 * 3600 - DAY), (4, nine() + 3 * 3600 + 1)]);
    // A start of the server has the one Automation that the file has, whose noon is not made up.
    let mut later = Quiet::default();
    let mut restarted = files.begin(nine() + 4 * 3600);
    restarted.turn(nine() + 4 * 3600 + 1, &mut later);
    assert_eq!((later.started.len(), restarted.engine.slots.len()), (0, 1));
}

#[test]
fn a_calendar_run_that_waited_for_the_one_before_it_is_the_run_of_the_time_that_it_waited_from() {
    let name = "repeat-queue";
    let files = files_for(name, "daily 09:00,10:00", "on_overlap = \"queue\"");
    let mut host = Quiet::default();
    let mut thread = files.begin(nine() - 3600);
    thread.turn(nine() + 1, &mut host);
    // Ten o'clock comes while the first goes on, and waits. Half past, the first is done and the one that waited begins.
    thread.turn(nine() + 3600 + 1, &mut host);
    assert_eq!(host.started.len(), 1);
    host.look = Some(Look::Done);
    thread.turn(nine() + 5400, &mut host);
    host.look = None;
    assert_eq!((host.started.len(), thread.engine.runs()[2].why.as_str()), (2, "schedule"));
    // It goes on to eleven, and the clock is put back forty minutes: still after ten, but the start of the run, which was at half past, is not.
    thread.turn(nine() + 2 * 3600, &mut host);
    thread.turn(nine() + 2 * 3600 - 2400, &mut host);
    assert_eq!(thread.engine.runs()[2].started, nine() + 5400 - 2400);
    assert_eq!(lines(&files, name), [(1, nine() - DAY), (2, nine() + 1), (3, nine() + 3600)]);
    let mut later = Quiet::default();
    let mut restarted = files.begin(nine() + 5400);
    restarted.turn(nine() + 5401, &mut later);
    assert!(later.started.is_empty(), "ten o'clock was made up again");
}

#[test]
fn an_interval_run_keeps_the_start_that_the_corrected_clock_gave_it_and_a_start_after_it_makes_nothing_up() {
    let name = "repeat-interval";
    let files = Files::new(name, &entry(name, "every 1h", "max_minutes = 600"));
    runs::record(&files.history(), &old_run(1, name, nine() - 600)).unwrap();
    let mut host = Quiet::default();
    let mut thread = files.begin(nine());
    thread.turn(nine() + 3001, &mut host);
    thread.turn(nine() + 3600, &mut host);
    thread.turn(nine() + 3300, &mut host);
    assert_eq!(host.started.len(), 1);
    // An interval has no time of its own to be the run of: its line says what the engine holds.
    assert_eq!(thread.engine.runs()[1].started, nine() + 3001 - 300);
    assert_eq!(lines(&files, name), [(1, nine() - 600), (2, nine() + 3001 - 300)]);
    let mut later = Quiet::default();
    let mut restarted = files.begin(nine() + 3700);
    restarted.turn(nine() + 3701, &mut later);
    assert!(later.started.is_empty());
}

#[test]
fn a_calendar_run_that_was_over_before_the_correction_keeps_its_line_as_it_was() {
    let name = "repeat-over";
    let files = files_for(name, DAILY, "");
    let mut host = Quiet::default();
    let mut thread = files.begin(nine() - 3600);
    thread.turn(nine() + 1, &mut host);
    host.look = Some(Look::Done);
    thread.turn(nine() + 5, &mut host);
    thread.turn(nine() + 600, &mut host);
    thread.turn(nine() + 300, &mut host);
    let run = files.runs().pop().unwrap();
    assert_eq!((run.status, run.started, run.finished), (Status::Done, nine() + 1, Some(nine() + 5)));
    let mut later = Quiet::default();
    files.begin(nine() + 700).turn(nine() + 701, &mut later);
    assert!(later.started.is_empty());
}

#[test]
fn a_clock_put_back_across_the_time_arms_it_again_for_the_thread_and_for_a_start_and_runs_it_once_more() {
    // The policy that stays: a clock that is put back arms every schedule again from where it is, so nine o'clock that is behind the clock again is run again, by the thread and by a start of the server that finds it so.
    let name = "repeat-across";
    let files = files_for(name, DAILY, "");
    let mut host = Quiet::default();
    let mut thread = files.begin(nine() - 3600);
    thread.turn(nine() + 1, &mut host);
    thread.turn(nine() + 600, &mut host);
    thread.turn(nine() - 7200, &mut host);
    assert_eq!(thread.engine.slots[0].due, Some(nine()));
    host.look = Some(Look::Done);
    thread.turn(nine() - 7195, &mut host);
    host.look = None;
    assert_eq!(files.begin(nine() - 7000).engine.slots[0].due, Some(nine()), "a start between the two says the same");
    thread.turn(nine() + 1, &mut host);
    assert_eq!(host.started.len(), 2, "nine o'clock is run once more, and no more");
    let mut later = Quiet::default();
    files.begin(nine() + 700).turn(nine() + 701, &mut later);
    assert!(later.started.is_empty());
}

#[test]
fn a_run_by_hand_is_no_run_of_a_time_of_the_calendar_and_its_line_is_what_the_engine_holds() {
    let name = "repeat-hand";
    let files = files_for(name, DAILY, "");
    let mut host = Quiet::default();
    let mut thread = files.begin(nine() - 3600);
    thread.turn(nine() + 1, &mut host);
    host.look = Some(Look::Done);
    thread.turn(nine() + 5, &mut host);
    host.look = None;
    thread.run_now(name, nine() + 1000, &mut host).unwrap();
    thread.turn(nine() + 2100, &mut host);
    thread.turn(nine() + 1000, &mut host);
    assert_eq!(thread.engine.runs()[2].started, nine() - 100);
    assert_eq!(lines(&files, name), [(1, nine() - DAY), (2, nine() + 1), (3, nine() - 100)]);
    let mut later = Quiet::default();
    files.begin(nine() + 1500).turn(nine() + 1501, &mut later);
    assert!(later.started.is_empty(), "a run by hand takes no time of the calendar, and gives none back");
}
