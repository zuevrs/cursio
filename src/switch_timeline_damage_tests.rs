//! What the doctor shows and the next start keeps when the file of records has a line that is not text, and what a note that cannot be of the start does to the
//! clock it is read for.

use super::*;
use crate::testkit::scratch::Scratch;

/// A start of the second `at` that ended at its composer.
fn one(at: u64) -> Record {
    let mut clock = Clock::press(Way::ToThread, "claude", at * 1000);
    clock.mark(Stage::ComposerReady, 40);
    clock.finish()
}

#[test]
fn a_line_that_is_not_text_costs_the_file_that_line_and_no_other() {
    let home = Scratch::new("timeline_not_text");
    let file = home.join("switch-timeline.jsonl");
    for at in 1..=3 {
        keep_in(&file, &one(at)).unwrap();
    }
    // A line of bytes that are no UTF-8 (a disk that went bad, a tool that wrote in another encoding), after the three.
    let mut bytes = std::fs::read(&file).unwrap();
    bytes.extend_from_slice(b"\xff\xfe not a record at all\n");
    std::fs::write(&file, &bytes).unwrap();
    let all = read_in(&file);
    assert_eq!(all.iter().map(|record| record.at).collect::<Vec<_>>(), [1, 2, 3], "the doctor shows the records that can be read, and not that no start was ever made");
    assert!(doctor_table_of(&file).contains("claude"), "{}", doctor_table_of(&file));
    // The next start is added to the three, and the file is text again.
    keep_in(&file, &one(4)).unwrap();
    assert_eq!(read_in(&file).iter().map(|record| record.at).collect::<Vec<_>>(), [1, 2, 3, 4]);
    assert!(std::fs::read_to_string(&file).is_ok(), "what is written back is text");
}

/// The table that the doctor prints for the last starts of the file `file`.
fn doctor_table_of(file: &Path) -> String {
    table(&last_in(file, SHOWN))
}

#[test]
fn a_note_stamped_past_the_end_of_time_is_no_note_of_the_start_and_adds_nothing_that_overflows() {
    let mut clock = Clock::press(Way::ToThread, "claude", 10_000);
    for stamp in [u64::MAX, u64::MAX - 1, u64::MAX - SKEW_MS + 1] {
        assert!(!clock.external(Stage::Hello, stamp), "a note stamped {stamp} is of no start");
    }
    assert!(!clock.has(Stage::Hello));
    // What is only late is a time of the start, as it was.
    assert!(clock.external(Stage::Hello, 10_500));
    assert_eq!(clock.finish().ms_of(Stage::Hello), Some(500));
}
