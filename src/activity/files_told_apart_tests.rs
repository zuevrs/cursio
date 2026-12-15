//! A turn says how many files its edits changed, whatever their number. The count was cut at the sixty-fourth file, so that a turn that changed a hundred said sixty-four and went
//! on saying it; every file is counted once now, and the line that the name of the one file stands in is the same as before.

use super::*;

/// `count` different paths.
fn paths(count: usize) -> Vec<String> {
    (0..count).map(|at| format!("src/part{at}/file{at}.rs")).collect()
}

/// A turn that changed each of `list` by one call that told one line added.
fn changed(list: &[String]) -> Tally {
    let mut tally = Tally::default();
    for path in list {
        tally.edit(&[path.as_str()], Some((1, 0)));
    }
    tally
}

#[test]
fn every_file_that_the_edits_changed_is_counted_once_however_many_there_are() {
    for count in [1, 2, 3, 63, 64, 65, 100, 1_000] {
        let list = paths(count);
        let mut tally = changed(&list);
        assert_eq!((tally.files as usize, tally.edited as usize, tally.added as usize), (count, count, count), "{count} files, one call each");
        // The same files again, the other way round: a file that is changed twice is still one file, and every call is still a call.
        for path in list.iter().rev() {
            tally.edit(&[path.as_str()], None);
        }
        assert_eq!((tally.files as usize, tally.edited as usize), (count, 2 * count), "{count} files, changed twice");
    }
}

#[test]
fn the_line_of_a_turn_says_the_number_of_files_that_it_changed() {
    for count in [64, 65, 100, 1_000] {
        let said = changed(&paths(count)).words();
        assert!(said.contains(&count.to_string()), "{count} files: {said}");
    }
}

#[test]
fn one_call_that_changed_several_files_counts_each_of_them_once() {
    let mut tally = Tally::default();
    let list = paths(70);
    let all: Vec<&str> = list.iter().map(String::as_str).collect();
    tally.edit(&all, None);
    tally.edit(&all[60..], None);
    assert_eq!((tally.files, tally.edited), (70, 2));
}

#[test]
fn the_one_file_that_a_turn_changed_is_still_named_and_two_are_not() {
    let mut tally = Tally::default();
    for _ in 0..200 {
        tally.edit(&["src/lone.rs"], None);
    }
    assert_eq!((tally.files, tally.edited), (1, 200));
    assert!(tally.phrase_as(false, Files::Named).plain().contains("lone.rs"), "{:?}", tally.phrase_as(false, Files::Named));
    tally.edit(&["src/other.rs"], None);
    assert_eq!(tally.files, 2);
    assert!(!tally.phrase_as(false, Files::Named).plain().contains("lone.rs"));
}

#[test]
fn a_tally_that_came_over_the_wire_has_its_count_and_no_names() {
    let sent = serde_json::to_string(&changed(&paths(100))).unwrap();
    let read: Tally = serde_json::from_str(&sent).unwrap();
    assert_eq!((read.files, read.edited), (100, 100));
    assert!(read.words().contains("100"), "{}", read.words());
    // A count of one with no path told is a count, not a name.
    let one: Tally = serde_json::from_str(&serde_json::to_string(&changed(&paths(1))).unwrap()).unwrap();
    assert_eq!(one.files, 1);
    assert!(!one.phrase_as(false, Files::Named).plain().contains("file0.rs"));
}
