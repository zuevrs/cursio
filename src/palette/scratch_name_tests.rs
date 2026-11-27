//! What a row of the one search calls the folder of a hit (`Sources::project_name`): the folder that was made for a Thread with no project is its two words, as its chip and its tab say it
//! (`thread_scratch::display_name`), a name that was given to a project wins over them, and every other folder is its last part, as it always was.

use super::*;

#[test]
fn a_hit_in_the_folder_of_a_thread_with_no_project_is_its_two_words_and_a_given_name_and_any_other_folder_are_what_they_were() {
    let dir = crate::thread_scratch::root().join("2026-11-26-1922-38f27d");
    let words = crate::thread_scratch::display_name(&dir).expect("a folder of a Thread has two words");
    let sources = Sources::default();
    assert_eq!(sources.project_name(&dir), words);
    assert_eq!(sources.project_name(Path::new("/work/api")), "api", "any other folder is its last part");
    assert_eq!(sources.project_name(&dir.join("src")), "src", "and so is a folder inside the Thread's own");
    let given = Sources { labels: Arc::new(vec![(dir.clone(), "Notes".to_string())]), ..Sources::default() };
    assert_eq!(given.project_name(&dir), "Notes", "the words that were given to the project are what its row says");
}
