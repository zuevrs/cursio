//! A write that is cut can stop in the middle of a letter that is more than one byte long (a note is in any language), and what is left of the letter is no text. The history is read line
//! by line, and the lines that are whole are the history, whatever else the file holds.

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
        finding: None,
        spent: None,
    }
}

fn file(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("runs-letter-{name}")).join("history.jsonl")
}

/// What a disk that filled up leaves of the line of run 9: the start of its note, and the first byte of a letter that is two bytes long.
const CUT_IN_A_LETTER: &[u8] = b"{\"id\":9,\"schedule\":\"late\",\"note\":\"\xd0";

fn ids(path: &Path) -> Vec<u64> {
    load(path).iter().map(|run| run.id).collect()
}

#[test]
fn a_line_cut_inside_a_letter_does_not_take_the_whole_lines_with_it() {
    let path = file("read");
    record(&path, &run(1, "morning")).unwrap();
    record(&path, &run(2, "noon")).unwrap();
    let mut bytes = std::fs::read(&path).unwrap();
    bytes.extend_from_slice(CUT_IN_A_LETTER);
    std::fs::write(&path, &bytes).unwrap();
    assert_eq!(ids(&path), [1, 2], "one cut line made the whole history no history");
    // The run that is written next is a line of its own, as after a line that was cut at an ordinary place.
    record(&path, &run(3, "evening")).unwrap();
    assert_eq!(ids(&path), [1, 2, 3]);
}

#[test]
fn a_file_that_is_made_over_keeps_its_runs_when_one_line_was_cut_inside_a_letter() {
    let path = file("tidy");
    // Past the size at which the file is written again, so that the run written next makes it over from what was read.
    let mut text = String::new();
    for id in 1..=150 {
        let mut one = run(id, "every-minute");
        one.note = Some("n".repeat(2000));
        text.push_str(&serde_json::to_string(&one).unwrap());
        text.push('\n');
    }
    assert!(text.len() as u64 > TIDY_BYTES);
    let mut bytes = text.into_bytes();
    bytes.extend_from_slice(CUT_IN_A_LETTER);
    std::fs::write(&path, &bytes).unwrap();
    record(&path, &run(151, "late")).unwrap();
    let kept = ids(&path);
    assert_eq!((kept.len(), kept.first(), kept.last()), (151, Some(&1), Some(&151)), "the file was made over from nothing and the history was lost");
}
