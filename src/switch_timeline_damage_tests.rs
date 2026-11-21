//! What the doctor shows and the next start keeps when the file of records has a line that is not text.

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