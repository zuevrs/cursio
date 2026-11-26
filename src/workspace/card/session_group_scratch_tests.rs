//! The head of a group of the Sessions list that is named by a folder: the folder of a Thread that has no project has two words (`thread_scratch::display_name`), as the chip and the tab say it, and
//! every other folder is named by its own last word, as it always was.

use super::*;
use crate::thread_scratch;

#[test]
fn a_session_that_ran_in_the_folder_of_a_thread_is_grouped_under_its_two_words() {
    let dir = thread_scratch::root().join("2026-11-26-1922-38f27d");
    let words = thread_scratch::display_name(&dir).expect("a folder of a Thread has two words");
    assert_eq!(folder_of(&dir).folder_name, words, "the group by folder");
    let place = place_of(&dir, None);
    assert_eq!(place.project_name, words, "the group by project of a folder that is no project is the folder's own, in its two words");
    assert_eq!(place.folder_name, words);
    assert_eq!(place.folder, dir.to_string_lossy(), "the folder keeps its name: it is what a session is found by");
}

#[test]
fn every_other_folder_keeps_its_own_name_in_the_head_of_its_group() {
    let others = [Path::new("/work/app"), Path::new("/work/2026-11-26-1922-38f27d")];
    for dir in others {
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(folder_of(dir).folder_name, name, "{dir:?}");
        assert_eq!(place_of(dir, None).project_name, name, "{dir:?}");
    }
    let mine = thread_scratch::root().join("my-notes");
    assert_eq!(folder_of(&mine).folder_name, "my-notes", "a folder of a person's own under the scratch root");
}
