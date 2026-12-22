//! The history of the automations is a file that a person may edit and a bad write may damage, and `load` takes the times of a run as they stand in it. The words
//! of the history are differences of seconds (`schedule_cmd`, `schedule_words`, `zone`), and a start or an end that no clock holds makes one wrap in the shipped
//! build, which says nonsense, and stops a test build. A run with such a time is one that no scheduler wrote: it is passed over where the file is read, as a line
//! that cannot be read is, and the runs beside it are read.

use super::*;

fn run(id: u64, started: i64, finished: Option<i64>) -> Run {
    Run {
        id,
        schedule: "nightly".to_string(),
        started,
        finished,
        status: if finished.is_some() { Status::Done } else { Status::Running },
        why: "schedule".to_string(),
        seats: Vec::new(),
        note: None,
        read: false,
        finding: None,
        spent: None,
    }
}

#[test]
fn a_run_with_a_time_that_no_clock_holds_is_passed_over_where_the_history_is_read() {
    let path = crate::testkit::scratch::fresh("runs-instants").join("history.jsonl");
    let last = crate::asked::LAST_SECOND as i64;
    // The first and the last second that a calendar of four digits holds are times, and the runs that stand beside the others in the file are read.
    let kept = [run(1, 0, Some(60)), run(2, 1_760_000_000, None), run(3, last - 60, Some(last))];
    let passed_over = [
        run(4, i64::MAX, None),
        run(5, i64::MIN, None),
        run(6, 1_760_000_000, Some(i64::MAX)),
        run(7, 1_760_000_000, Some(i64::MIN)),
        run(8, -1, None),
        run(9, last + 1, None),
        run(10, 1_760_000_000, Some(last + 1)),
        run(11, 1_760_000_000, Some(-1)),
    ];
    for one in kept.iter().chain(&passed_over) {
        record(&path, one).unwrap();
    }
    let ids: Vec<u64> = load(&path).iter().map(|run| run.id).collect();
    assert_eq!(ids, [1, 2, 3], "only the runs whose times a clock holds are the history");
}

#[test]
fn a_run_that_changed_to_a_time_that_no_clock_holds_is_not_kept_by_the_line_it_had_before() {
    // A run is its last line: a later line that has a time of no clock does not leave the run as an earlier line had it, it is a line that is passed over.
    let path = crate::testkit::scratch::fresh("runs-instants-later").join("history.jsonl");
    let mut one = run(1, 1_760_000_000, None);
    record(&path, &one).unwrap();
    one.finished = Some(i64::MAX);
    one.status = Status::Done;
    record(&path, &one).unwrap();
    let loaded = load(&path);
    assert_eq!(loaded.len(), 1, "{loaded:?}");
    assert_eq!((loaded[0].status, loaded[0].finished), (Status::Running, None), "the line that has no clock's time is passed over and the earlier line stands");
}
