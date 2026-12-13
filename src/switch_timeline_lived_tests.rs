//! A start that did not finish says how long it went on (`Record::lived_ms`), and what a start waits for is read from the last stage that its pane noted (`Stage::awaiting`, `awaiting_in`).
//! The last mark of an unfinished start says how far it got and nothing of how long it was waited for: a start that ended at `field_ready` after 54 ms read the same whether its pane was
//! closed at once or stood for a minute and a half, and nothing in the file said which it was. Why it ended is `Stopped` (`switch_timeline_stopped_tests.rs`).

use super::*;
use crate::testkit::scratch::Scratch;

fn unfinished(lived: Option<u64>, stopped: Option<Stopped>) -> Record {
    let mut clock = Clock::press(Way::NewThread, "claude", 1_000_000);
    clock.mark(Stage::FieldReady, 54);
    if let Some(lived) = lived {
        clock.lived(lived);
    }
    if let Some(stopped) = stopped {
        clock.stopped_by(stopped);
    }
    clock.finish()
}

#[test]
fn an_unfinished_start_keeps_how_long_it_went_on_and_why_it_ended_and_its_last_mark_stays_what_it_was() {
    let record = unfinished(Some(90_000), Some(Stopped::GaveUp));
    assert!(!record.done);
    assert_eq!((record.lived_ms, record.stopped), (Some(90_000), Some(Stopped::GaveUp)));
    assert_eq!(record.total(), 54, "the last mark is how far it got");
}

#[test]
fn a_finished_start_keeps_neither_whatever_the_window_said_after_it() {
    let mut clock = Clock::press(Way::NewThread, "claude", 1_000_000);
    clock.mark(Stage::ComposerReady, 800);
    clock.lived(2_000);
    clock.stopped_by(Stopped::PaneClosed);
    let record = clock.finish();
    assert!(record.done);
    assert_eq!((record.lived_ms, record.stopped), (None, None), "how long it took is its last mark");
}

#[test]
fn the_notes_of_the_server_that_are_taken_after_the_end_do_not_finish_the_start_and_leave_what_the_window_said() {
    let mut clock = Clock::press(Way::NewThread, "claude", 1_000_000);
    clock.mark(Stage::FieldReady, 54);
    clock.lived(3_000);
    clock.stopped_by(Stopped::GaveUp);
    // The notes of the server are read after the window has stopped looking: the stages it noted join the record, and the composer, which only the window's own look ends a start by, does not.
    assert!(clock.external(Stage::AcpStarted, 1_000_000 + 900));
    assert!(!clock.external(Stage::ComposerReady, 1_000_000 + 2_500));
    let record = clock.finish();
    assert!(!record.done);
    assert_eq!((record.lived_ms, record.stopped), (Some(3_000), Some(Stopped::GaveUp)));
    assert_eq!(record.ms_of(Stage::AcpStarted), Some(900));
}

#[test]
fn a_record_that_is_done_is_written_with_the_keys_it_always_had() {
    let mut clock = Clock::press(Way::ToThread, "codex", 5_000);
    clock.mark(Stage::ComposerReady, 900);
    let json = serde_json::to_value(clock.finish()).unwrap();
    let mut keys: Vec<&str> = json.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["agent", "at", "done", "how", "marks", "way"], "a build that reads these lines finds what it knew");
}

#[test]
fn a_line_of_an_older_build_is_read_without_the_new_keys_and_a_cause_this_build_does_not_know_is_other() {
    let old = r#"{"at":1,"way":"new_thread","agent":"claude","done":false,"how":"","marks":[{"stage":"press","ms":0},{"stage":"field_ready","ms":54}]}"#;
    let record: Record = serde_json::from_str(old).expect("a line that has none of the new keys");
    assert_eq!((record.lived_ms, record.stopped, record.session), (None, None, false));
    let newer = r#"{"at":1,"way":"new_thread","agent":"claude","done":false,"how":"","marks":[{"stage":"press","ms":0}],"lived_ms":5,"stopped":"moved_to_mars","session":true}"#;
    let record: Record = serde_json::from_str(newer).expect("a cause that a later build adds is no reason to lose the line");
    assert_eq!((record.lived_ms, record.stopped, record.session), (Some(5), Some(Stopped::Other), true));
}

#[test]
fn the_table_says_for_how_long_and_why_and_leaves_the_line_of_a_finished_start_as_it_was() {
    let text = table(&[
        unfinished(Some(90_000), Some(Stopped::GaveUp)),
        unfinished(Some(540), Some(Stopped::PaneClosed)),
        unfinished(Some(2_000), None),
        unfinished(None, Some(Stopped::Silent)),
        unfinished(None, None),
    ]);
    assert!(text.contains(&format!(": 54 ms, not finished after 90.0 s: {}\n", Stopped::GaveUp.label())), "{text}");
    assert!(text.contains(&format!(": 54 ms, not finished after 540 ms: {}\n", Stopped::PaneClosed.label())), "{text}");
    assert!(text.contains(": 54 ms, not finished after 2.0 s\n"), "a start that was given no cause still says how long: {text}");
    assert!(text.contains(&format!(": 54 ms, not finished: {}\n", Stopped::Silent.label())), "a row of the build before the duration has the cause alone: {text}");
    assert!(text.lines().any(|line| line.ends_with(": 54 ms, not finished")), "a record of an older build has neither: {text}");
    let mut clock = Clock::press(Way::ToThread, "codex", 5_000);
    clock.mark(Stage::ComposerReady, 900);
    let done = table(&[clock.finish()]);
    assert!(done.lines().next().unwrap().ends_with("codex: 900 ms"), "{done}");
}

#[test]
fn a_start_that_goes_back_to_a_session_says_so_in_its_record_and_its_line() {
    let mut clock = Clock::press(Way::NewThread, "claude", 1_000_000);
    clock.goes_back_to_a_session();
    clock.mark(Stage::ComposerReady, 1_500);
    let record = clock.finish();
    assert!(record.session);
    assert!(table(&[record]).lines().next().unwrap().contains("(back to a session)"));
    let mut plain = Clock::press(Way::NewThread, "claude", 1_000_000);
    plain.mark(Stage::ComposerReady, 1_500);
    let plain = plain.finish();
    assert!(!plain.session);
    assert!(!serde_json::to_string(&plain).unwrap().contains("session"), "a Thread that is no return to a session writes no key for it");
}

#[test]
fn what_a_start_waits_for_follows_the_last_stage_that_the_programs_of_its_pane_noted() {
    let home = Scratch::new("timeline_awaiting");
    let dir = home.join("switch-marks");
    assert_eq!(awaiting_in(&dir, 3), Some(Awaiting::Shell), "nothing noted: the shell has not started the program");
    let cases = [
        (Stage::ShellUp, Some(Awaiting::Shell)),
        (Stage::ShellSlow, Some(Awaiting::Shell)),
        (Stage::LineTyped, Some(Awaiting::Shell)),
        (Stage::AcpStarted, Some(Awaiting::Agent)),
        (Stage::AdapterReady, Some(Awaiting::Agent)),
        (Stage::AdapterSpawned, Some(Awaiting::Agent)),
        (Stage::Hello, Some(Awaiting::Agent)),
        (Stage::Initialized, Some(Awaiting::Session)),
        (Stage::LoadSent, Some(Awaiting::Session)),
        (Stage::FirstUpdate, Some(Awaiting::Replay)),
        (Stage::Ready, None),
        (Stage::ComposerReady, None),
    ];
    for (n, (stage, waits)) in cases.into_iter().enumerate() {
        let pane = 10 + n as u32;
        note_in(&dir, pane, &[(stage, 100)], None).unwrap();
        assert_eq!(awaiting_in(&dir, pane), waits, "{stage:?}");
    }
}

#[test]
fn the_stage_that_came_last_in_time_is_the_one_that_says_what_is_waited_for() {
    let home = Scratch::new("timeline_awaiting_last");
    let dir = home.join("switch-marks");
    note_in(&dir, 5, &[(Stage::ShellUp, 300), (Stage::LineTyped, 310), (Stage::AcpStarted, 900), (Stage::AdapterSpawned, 940)], None).unwrap();
    assert_eq!(awaiting_in(&dir, 5), Some(Awaiting::Agent));
    note_in(&dir, 5, &[(Stage::Initialized, 4_000), (Stage::LoadSent, 4_010)], None).unwrap();
    assert_eq!(awaiting_in(&dir, 5), Some(Awaiting::Session), "the notes are read as they grow and the answer moves on with them");
    note_in(&dir, 5, &[(Stage::Ready, 7_000)], None).unwrap();
    assert_eq!(awaiting_in(&dir, 5), None, "the agent is up: nothing is waited for");
}
