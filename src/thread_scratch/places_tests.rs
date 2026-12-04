//! Where the two words of a folder of a Thread are said: every place that shows the last part of a folder's path asks `display_name` (`sessions::folder_name` for the note of a session opened in a new tab and the sheet of
//! sessions, `Config::project_name` for the head of a project and the Files panel, `tabs::is_default_title` for a program that titles itself by its folder), and a folder that is no Thread's is said by its own name, as it was.

use super::*;

fn thread_dir() -> PathBuf {
    root().join("2026-11-26-1922-38f27d")
}

#[test]
fn the_note_of_a_session_opened_in_a_new_tab_and_the_sheet_of_sessions_say_the_two_words_of_a_thread_folder() {
    let dir = thread_dir();
    let words = display_name(&dir).expect("a folder of a Thread has two words");
    assert_eq!(crate::sessions::folder_name(&dir), words);
    assert_eq!(crate::sessions::folder_name(Path::new("/Users/me/proj")), "proj", "any other folder is its last part");
    assert_eq!(crate::sessions::folder_name(&dir.join("src")), "src", "and so is a folder inside the Thread's own");
    assert_eq!(crate::sessions::folder_name(Path::new("/")), "/", "the root of the disk has the whole path for a name");
}

#[test]
fn a_folder_of_a_thread_is_drawn_as_a_project_by_its_two_words_and_every_other_folder_by_its_last_part() {
    let dir = thread_dir();
    let words = display_name(&dir).expect("two words");
    let config = crate::config::Config::default();
    assert_eq!(config.project_name(&dir), words, "the head of a project that was given no name, and the name of the folder in the Files panel");
    assert_eq!(config.project_label(&dir), words);
    assert_eq!(config.project_label(Path::new("/work/app")), "app");
    assert_eq!(config.project_label(&dir.join("src")), "src");
    assert_eq!(config.project_label(&root().join("my-notes")), "my-notes", "a folder that a person made under the same root keeps its name");
}

#[cfg(feature = "gui")]
#[test]
fn a_program_that_titles_itself_by_the_name_of_the_folder_on_the_disk_still_says_what_the_folder_is() {
    let words = display_name(&thread_dir()).expect("two words");
    assert!(crate::tab_names::is_default_title("2026-11-26-1922-38f27d", Some(&words)), "the name on the disk is no name that a person gave the tab");
    assert!(crate::tab_names::is_default_title("\u{2838} 2026-11-26-1922-38f27d", Some(&words)), "with the mark of a program at work before it");
    assert!(crate::tab_names::is_default_title(&words, Some(&words)));
    assert!(!crate::tab_names::is_default_title("Fix the login form", Some(&words)));
    assert!(!crate::tab_names::is_default_title("2026-11-26-1922", Some(&words)), "half of a name is a name");
    assert!(!crate::tab_names::is_default_title("2026-11-26-1922-38f27d notes", Some(&words)), "a name with more in it is the person's");
}
