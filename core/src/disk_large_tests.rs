//! A project or a folder that is too large to be read whole is not read whole: the walk that lists the files of a project and the reading of the names of one folder each have a time they may take, and a
//! folder that gave up is noted as a large one, which the window says once (`with_large`, `tab_facts::say_large_folders`). A test hands in the time (`Duration::ZERO` for none), and no test goes by the clock of
//! the machine.

use super::*;

/// The folders that were found large since this was last asked, taken out as the window takes them.
fn take_large() -> Vec<PathBuf> {
    with_large(std::mem::take)
}

/// A folder of `count` small files, made with nothing noted as large yet on this thread (a thread that ran another test before may have left something).
fn folder_of_files(name: &str, count: usize) -> PathBuf {
    let _ = take_large();
    let dir = crate::atomic_file::kit::folder(name);
    for number in 0..count {
        std::fs::write(dir.join(format!("f{number:05}.txt")), "x").unwrap();
    }
    dir
}

#[test]
fn a_walk_that_has_no_time_ends_with_what_it_has_and_the_project_is_noted_as_large() {
    let dir = folder_of_files("disk-large-walk", 40);
    let whole = index_within(&dir, INDEXED, Duration::from_secs(600));
    assert_eq!(whole.len(), 40, "a walk that has the time is the whole of the project, as it always was");
    assert!(take_large().is_empty(), "and a project that was read whole is not said to be large");
    let part = index_within(&dir, INDEXED, Duration::ZERO);
    assert!(part.len() < whole.len(), "a walk that has no time is not made to go on: it found {} of {}", part.len(), whole.len());
    assert_eq!(take_large(), vec![dir.clone()], "and the project is noted as a large one");
    assert!(take_large().is_empty(), "once");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_walk_that_reached_the_most_files_it_lists_is_noted_as_large_too() {
    let dir = folder_of_files("disk-large-cap", 40);
    assert_eq!(index_within(&dir, 10, Duration::from_secs(600)).len(), 10);
    assert_eq!(take_large(), vec![dir.clone()], "what is listed of it is a part");
    assert_eq!(index_up_to(&dir, 100).len(), 40);
    assert!(take_large().is_empty(), "a project that is under the most is not large");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_first_look_that_stops_at_its_most_does_not_note_the_project_as_large_and_the_whole_walk_that_stops_at_its_own_does() {
    let dir = folder_of_files("disk-large-first", 12);
    assert_eq!(first_files(&dir, 5, &[], None).len(), 5, "the first look ends at its most, as any walk does");
    assert!(take_large().is_empty(), "and says nothing of the project: the whole walk that follows it is the one that says whether it is large");
    assert_eq!(walk_files(&dir, 5, &[], None, None).len(), 5);
    assert_eq!(take_large(), vec![dir.clone()], "the whole walk that stops at its most notes the project, as it always did");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_names_of_a_folder_are_read_to_the_end_when_there_is_time_and_stop_at_a_look_of_the_clock_when_there_is_none() {
    // A folder with more names than are read between two looks at the clock, and more than a listing keeps.
    let total = CLOCK_EVERY + MOST / 2 + 100;
    let dir = folder_of_files("disk-large-list", total);
    let whole = list_in_time(&dir, false, MOST_LOOKED_AT, Duration::from_secs(600));
    assert_eq!((whole.entries.len(), whole.more), (MOST, total - MOST), "with the time that it has, the folder is read to its end and what is past the rows is counted");
    assert!(take_large().is_empty());
    let part = list_in_time(&dir, false, MOST_LOOKED_AT, Duration::ZERO);
    assert_eq!(part.entries.len(), CLOCK_EVERY, "with none it stops when the clock is looked at: after the names that are read between two looks");
    assert_eq!(part.more, 0);
    assert_eq!(take_large(), vec![dir.clone()], "and the folder is noted as a large one");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_with_fewer_names_than_are_read_between_two_looks_is_always_read_whole() {
    let dir = folder_of_files("disk-large-small", CLOCK_EVERY - 1);
    let listing = list_in_time(&dir, false, MOST_LOOKED_AT, Duration::ZERO);
    assert_eq!(listing.entries.len(), CLOCK_EVERY - 1, "the clock is not looked at in a folder this size: it is as it always was");
    assert!(take_large().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_a_few_large_folders_are_kept_to_be_said_and_each_one_once() {
    let _ = take_large();
    for number in 0..LARGE_KEPT + 20 {
        note_large(Path::new(&format!("/large-test/{number}")));
        note_large(Path::new("/large-test/0"));
    }
    let said = take_large();
    assert_eq!(said.len(), LARGE_KEPT, "no more than that are kept");
    assert_eq!(said.iter().filter(|folder| folder.ends_with("0")).count(), 1, "and one that is noted again is one");
}
