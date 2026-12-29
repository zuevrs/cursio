//! A list of the names of a folder that is very large is made of the first of them: Tab is not made to wait for a folder of a million names, and the list says that it is only the first part
//! (`Choices::is_cut`). The bound itself is `REACH`; these give a smaller one to a folder that the test made.

use super::*;
use crate::testkit::scratch::Scratch;

fn words_of(list: &[Candidate]) -> Vec<&str> {
    list.iter().map(|candidate| candidate.word.as_str()).collect()
}

/// A folder of `files` empty files, `name-00000` and on.
fn folder_of(name: &str, files: usize) -> Scratch {
    let folder = Scratch::new(name);
    let dir = folder.create();
    for number in 0..files {
        std::fs::write(dir.join(format!("name-{number:05}")), "").unwrap();
    }
    folder
}

/// Time enough for a test that is not about the time.
const LONG: Duration = Duration::from_secs(3600);

#[test]
fn a_folder_of_more_names_than_the_bound_is_read_as_far_as_the_bound_and_the_list_says_it_is_cut() {
    let folder = folder_of("reach-entries", 300);
    let dir = folder.path();
    let list = Choices::new(complete_paths_within(dir, dir, "", false, Reach { entries: 100, time: LONG }), "");
    assert!(list.is_cut(), "the folder was not read to its end");
    assert_eq!(list.len(), 100, "no name past the bound is read");
}

#[test]
fn a_folder_of_just_as_many_names_as_the_bound_is_read_whole_and_is_not_said_to_be_cut() {
    let folder = folder_of("reach-whole", 100);
    let dir = folder.path();
    let list = Choices::new(complete_paths_within(dir, dir, "", false, Reach { entries: 100, time: LONG }), "");
    assert!(!list.is_cut());
    assert_eq!(list.len(), 100);
}

#[test]
fn a_read_that_is_out_of_time_ends_at_the_next_look_at_the_clock() {
    let folder = folder_of("reach-time", CLOCK_EVERY * 3);
    let dir = folder.path();
    // No time at all: the first look at the clock, after CLOCK_EVERY entries, ends the read.
    let list = Choices::new(complete_paths_within(dir, dir, "", false, Reach { entries: usize::MAX, time: Duration::ZERO }), "");
    assert!(list.is_cut());
    assert_eq!(list.len(), CLOCK_EVERY, "what was read before the look");
}

#[test]
fn more_names_than_a_list_holds_are_said_to_be_cut_as_well() {
    let folder = folder_of("reach-limit", LIMIT + 20);
    let dir = folder.path();
    let list = Choices::new(complete_paths_within(dir, dir, "", false, REACH), "");
    assert!(list.is_cut(), "the names past the list are not shown");
    assert_eq!(list.len(), LIMIT);
    // A word that begins the names of a few of them is a list of those, and is not cut.
    let few = Choices::new(complete_paths_within(dir, dir, "name-0001", false, REACH), "name-0001");
    assert!(!few.is_cut());
}

#[test]
fn the_mark_of_a_cut_is_no_word_to_choose_and_is_never_taken() {
    let list = Choices::new(vec![Candidate::new("a", ""), Candidate::cut_mark(), Candidate::new("b", "")], "");
    assert!(list.is_cut());
    assert_eq!(list.len(), 2);
    let taken: Vec<String> = (0..list.len()).filter_map(|row| list.take_at(row)).collect();
    assert_eq!(taken, ["a ", "b "], "every row that Return could take is a word");
    assert!(!Choices::new(vec![Candidate::new("a", ""), Candidate::new("b", "")], "").is_cut());
}

#[test]
fn a_list_that_is_arranged_keeps_the_mark_of_a_cut_at_its_end_and_makes_none_of_its_own() {
    let list = arrange(vec![Candidate::new("b", ""), Candidate::cut_mark(), Candidate::new("a", "")]);
    assert_eq!(words_of(&list), ["a", "b", ""]);
    assert!(list.last().is_some_and(Candidate::is_cut_mark));
    let many: Vec<Candidate> = (0..LIMIT + 5).map(|n| Candidate::new(&format!("w{n:04}"), "")).collect();
    assert!(!arrange(many).iter().any(Candidate::is_cut_mark), "a list of other words is cut as it always was, with no mark");
}

#[cfg(unix)]
#[test]
fn a_link_is_offered_as_a_folder_where_it_leads_to_one_and_a_link_that_leads_nowhere_is_none() {
    use std::os::unix::fs::symlink;
    let folder = Scratch::new("reach-links");
    let dir = folder.create();
    std::fs::create_dir(dir.join("real-folder")).unwrap();
    std::fs::write(dir.join("real-file"), "").unwrap();
    symlink(dir.join("real-folder"), dir.join("to-folder")).unwrap();
    symlink(dir.join("real-file"), dir.join("to-file")).unwrap();
    symlink(dir.join("nowhere"), dir.join("to-nothing")).unwrap();
    assert_eq!(words_of(&complete_paths(dir, dir, "", true)), ["real-folder/", "to-folder/"], "only folders for `cd`");
    assert_eq!(words_of(&complete_paths(dir, dir, "", false)), ["real-file", "real-folder/", "to-file", "to-folder/", "to-nothing"]);
}
