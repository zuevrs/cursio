//! The dialog for a new file in a scripted run (b3827): the platform does not open the system's panel for it. The dialog waits in a queue, the oldest first, for the step `answer_save`, which
//! says where the file goes (a folder keeps the name that the app suggested) or cancels it. Export of a Thread and Save on a card that shows a picture are the dialogs that this is for.

use super::*;
use std::path::PathBuf;

type Asked = futures::channel::oneshot::Receiver<gpui_kit::Result<Option<PathBuf>>>;

/// What a dialog was answered with: none while it waits, and then the choice of the person (`Some(None)` is Cancel).
fn answer_of(asked: &mut Asked) -> Option<Option<PathBuf>> {
    asked.try_recv().expect("the dialog is still there").map(|answer| answer.expect("an answer and not an error"))
}

#[test]
fn the_dialogs_for_a_new_file_wait_in_the_order_they_were_asked_and_each_step_answers_the_oldest() {
    // One test for the whole queue, which belongs to the process: two that ran at once would answer each other's dialogs.
    let folder = std::env::temp_dir();
    assert!(!answer_save_prompt(None), "no dialog is waiting, and the step says so");
    let mut first = ask_for_a_new_path(Some("thread.md"));
    let mut second = ask_for_a_new_path(Some("table.csv"));
    let mut third = ask_for_a_new_path(None);
    assert_eq!(answer_of(&mut first), None, "a dialog waits for the step and the panel of the system is not opened");

    assert!(answer_save_prompt(Some(folder.clone())));
    assert_eq!(answer_of(&mut first), Some(Some(folder.join("thread.md"))), "a folder keeps the name that the app suggested");
    assert_eq!(answer_of(&mut second), None, "the oldest is answered and the next waits");

    let file = folder.join("kept-as-this.csv");
    assert!(answer_save_prompt(Some(file.clone())));
    assert_eq!(answer_of(&mut second), Some(Some(file)), "a path that is no folder is the file itself, whatever name the app suggested");

    assert!(answer_save_prompt(None));
    assert_eq!(answer_of(&mut third), Some(None), "no path is Cancel");
    assert!(!answer_save_prompt(Some(folder)), "all three were answered");
}

#[test]
fn a_folder_that_answers_the_dialog_keeps_the_suggested_name_and_any_other_path_stands_as_it_is() {
    let folder = std::env::temp_dir();
    assert_eq!(saved_at(&folder, Some("thread.md")), folder.join("thread.md"));
    assert_eq!(saved_at(&folder, None), folder, "a folder with no name suggested is what it is: the dialog did not offer one to keep");
    let file = folder.join("not-there-yet.md");
    assert_eq!(saved_at(&file, Some("thread.md")), file, "the file that the script named is not renamed");
}
