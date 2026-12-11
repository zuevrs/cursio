//! A file that is dragged over the field of a Thread, or over the card of a question that takes files, is met with one quiet thing: the ground lifts by
//! the design's one wash (`ask_card::drop_ground`). The field used to put a line of the accent colour two points thick all round for it, the loudest thing
//! the window did for a hand. The window side (that the drop still lands and that no box moves) is in `window_tests/file_drop_quiet.rs`.

use super::*;

#[test]
fn a_file_that_is_put_in_arrives_for_as_long_as_the_spring_runs_and_one_that_was_there_from_the_start_does_not() {
    let time = crate::design::springs::POP.ease_run();
    let start = Instant::now();
    let mut known = Vec::new();
    // The first frame only learns what there is: a draft that is restored with its files does not bring them in.
    assert_eq!(motion::arriving_files(&mut known, true, &["/a/one.txt"], start, time), [false]);
    assert_eq!(motion::arriving_files(&mut known, false, &["/a/one.txt"], start + time / 4, time), [false], "and it stays as it was");
    // A second file that is dropped later comes, and the first is not moved by it.
    let later = start + Duration::from_secs(5);
    assert_eq!(motion::arriving_files(&mut known, false, &["/a/one.txt", "/a/two.txt"], later, time), [false, true]);
    assert_eq!(motion::arriving_files(&mut known, false, &["/a/one.txt", "/a/two.txt"], later + time / 2, time), [false, true], "half way it is still coming");
    assert_eq!(motion::arriving_files(&mut known, false, &["/a/one.txt", "/a/two.txt"], later + time, time), [false, false], "and when the spring is done it has come");
    // The first one is taken away and put in again: it comes again, as a new one does.
    assert_eq!(motion::arriving_files(&mut known, false, &["/a/two.txt"], later + time * 2, time), [false]);
    assert_eq!(motion::arriving_files(&mut known, false, &["/a/two.txt", "/a/one.txt"], later + time * 3, time), [false, true]);
    // Nothing in the field, nothing known.
    assert!(motion::arriving_files(&mut known, false, &[], later + time * 4, time).is_empty());
    assert!(known.is_empty(), "a file that has gone is forgotten: {known:?}");
}
