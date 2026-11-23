//! What the buttons of the draft line ask of `cursio git`: `pr ready` with the number of the pull request and, to put it back in draft, the one
//! flag `--undo`, and no other word that a program on another computer would have to be taught.

use super::*;

#[test]
fn the_buttons_of_the_draft_line_ask_for_pr_ready_by_number_and_never_another_word() {
    assert_eq!(Do::PrDraft { number: 21, draft: false }.words(), ["pr", "ready", "21"]);
    assert_eq!(Do::PrDraft { number: 21, draft: true }.words(), ["pr", "ready", "--undo", "21"]);
}

#[test]
fn a_folder_is_changing_only_while_its_ask_is_out() {
    let folder = Folder::new(Some("feature".to_string()));
    assert!(!folder.changing(), "a new folder has asked for nothing");
}
