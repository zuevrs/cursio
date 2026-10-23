//! The history of the automations is one line for each change of a run. A write that is cut leaves half a line at the end; the line
//! that is written next is a line of its own and is not lost with it.

use super::*;

fn run(id: u64, schedule: &str) -> Run {
    Run {
        id,
        schedule: schedule.to_string(),
        started: 1_000 + id as i64,
        finished: None,
        status: Status::Running,
        why: "manual".to_string(),
        seats: Vec::new(),
        note: None,
        read: false,
    }
}

fn file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-runs-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("history.jsonl")
}

#[test]
fn a_run_written_after_a_line_that_was_cut_is_not_lost_with_it() {
    let path = file("cut");
    record(&path, &run(1, "morning")).unwrap();
    // The power went out in the middle of the next line.
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("{\"id\":2,\"schedule\":\"morn");
    std::fs::write(&path, &text).unwrap();
    record(&path, &run(3, "evening")).unwrap();
    let ids: Vec<u64> = load(&path).iter().map(|run| run.id).collect();
    assert_eq!(ids, [1, 3], "the run written after the cut line was read as part of it");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_file_that_ends_in_a_line_end_is_not_given_a_blank_line() {
    let path = file("whole");
    record(&path, &run(1, "morning")).unwrap();
    record(&path, &run(2, "evening")).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(text.lines().count(), 2, "{text:?}");
    assert!(!text.contains("\n\n"), "{text:?}");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}
