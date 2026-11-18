//! What a person is told when git cannot take a task's folder away because a program holds a file in it (b2460). On Windows git says `failed to delete 'FOLDER': Invalid argument`: the
//! folder and not the file, and the C library's number for a reason; by then it has taken away another file of the task. The person reads one plain line, and a line of git's that is
//! about anything else is read as git wrote it.

use super::*;

/// The line that Git for Windows writes of a folder that it could not delete while a program held a file in it (seen when a task with a held file was archived on a PC).
const GIT_SAYS: &str = "failed to delete 'C:/Users/me/app-worktrees/fix': Invalid argument";

#[test]
fn git_s_failed_delete_of_a_folder_is_a_program_that_holds_a_file_on_windows_and_git_s_own_words_elsewhere() {
    assert_eq!(removal_words(GIT_SAYS.to_string(), true), HOLDS_A_FILE);
    assert_eq!(removal_words(GIT_SAYS.to_string(), false), GIT_SAYS, "a Mac or a Linux has no held file to say it of: git's own words are the words");
    for why in ["Permission denied", "Device or resource busy", "Directory not empty"] {
        let said = format!("failed to delete 'C:/Users/me/app-worktrees/fix': {why}");
        assert_eq!(removal_words(said, true), HOLDS_A_FILE, "{why}");
    }
    // The folder's own name may have the marks of the line in it: the reason is what stands after the last of them.
    let odd = "failed to delete 'C:/Users/it': s/Тест проект/fix': Invalid argument";
    assert_eq!(removal_words(odd.to_string(), true), HOLDS_A_FILE);
    assert!(HOLDS_A_FILE.starts_with("a program holds a file"), "{HOLDS_A_FILE}");
    assert!(!HOLDS_A_FILE.contains("failed to delete") && !HOLDS_A_FILE.contains("Invalid argument") && !HOLDS_A_FILE.contains("os error"), "{HOLDS_A_FILE}");
}

#[test]
fn what_git_says_of_anything_but_a_held_file_is_left_as_it_wrote_it_on_windows_too() {
    for said in [
        "failed to delete 'C:/Users/me/app-worktrees/fix': Filename too long",
        "failed to delete 'C:/Users/me/app-worktrees/fix': No such file or directory",
        "'C:/Users/me/app-worktrees/fix' contains modified or untracked files, use --force to delete it",
        "cannot remove a locked working tree, lock reason: by hand",
        "git failed without saying why",
        "",
    ] {
        assert_eq!(removal_words(said.to_string(), true), said, "{said:?}");
    }
}

#[test]
fn the_line_of_git_is_read_from_what_it_wrote_and_told_in_the_same_plain_line() {
    // `error: ` is git's word for it, and a line before it says what it was doing; `complaint` finds the line and `removal_words` tells it.
    let said = Said { ok: false, out: String::new(), err: format!("error: {GIT_SAYS}\n") };
    assert_eq!(said.complaint(), GIT_SAYS);
    assert_eq!(removal_words(said.complaint(), true), HOLDS_A_FILE);
    let said = Said { ok: false, out: String::new(), err: format!("Removing worktree\nfatal: {GIT_SAYS}\n") };
    assert_eq!(removal_words(said.complaint(), true), HOLDS_A_FILE);
}
