//! What the window puts on the agent's line about the folders of a Project, for the agent to read: these are words for a program and stay as they are in every language (as the requests that
//! the window makes of an agent do), and they are never window text, so they stand apart from `words`.

use std::path::Path;

/// What the request to review the changes of another repository says besides what it says of any: the folder, and that the agent reads them there, since it works in the folder it was started in and its own `git
/// status` is of that one. A mark that would end the line is never in the folder's name: a control character is made one that is shown.
pub fn elsewhere_note(folder: &Path) -> String {
    let place = shown_place(folder);
    format!(
        "\n\nThese changes are in the folder `{place}`, which is not the folder you work in: run git there (`git -C \"{place}\" status`, `git -C \"{place}\" diff HEAD`, and so on) and read its files by that path."
    )
}

/// A folder as the words about it say it: a mark that would end the line is never in the name.
fn shown_place(folder: &Path) -> String {
    folder.display().to_string().chars().map(|ch| if ch.is_control() { '\u{fffd}' } else { ch }).collect()
}

/// What the request to look at lines of what separates two commits says besides what any request about another repository says (`elsewhere_note`): the folder, and the two commits by their hashes. The
/// way back to both versions is then in the words and does not go by HEAD or by a branch, which move whenever the branch is switched (by the agent as well as by the person); a commit does not.
/// `from` and `to` are the hashes that the words about the lines name, whole and in the order the change goes.
pub fn elsewhere_pair_note(folder: &Path, from: &str, to: &str) -> String {
    let place = shown_place(folder);
    format!(
        "\n\nThese commits are in the folder `{place}`, which is not the folder you work in: run git there (`git -C \"{place}\" diff {from} {to}`, and so on) and name the commits by these hashes, never by HEAD or a branch."
    )
}

/// What is put on an agent's line about lines, a piece or the comments of a change, made to say where the change is when that is another repository than the agent's own: the words as they were, then the
/// folder (`elsewhere_note`). Two files of one name in two repositories are then never taken for each other, and the words keep naming the folder after the agent has stopped having it. `folder` is none for
/// a change in the folder that the agent works in, and the words are then exactly as they were.
pub fn with_origin(words: String, folder: Option<&Path>) -> String {
    match folder {
        Some(folder) => format!("{}{}", words.trim_end(), elsewhere_note(folder)),
        None => words,
    }
}

/// `with_origin` for words about lines of what separates two commits: where the folder is another repository than the agent's own, the words end with the folder and the two commits to be named by their hashes
/// there (`elsewhere_pair_note`), and not with the commands about the changes of the folder, which are about the commit it is on. `folder` is none for the agent's own folder, and the words are then exactly as they were.
pub fn with_pair_origin(words: String, folder: Option<&Path>, from: &str, to: &str) -> String {
    match folder {
        Some(folder) => format!("{}{}", words.trim_end(), elsewhere_pair_note(folder, from, to)),
        None => words,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUOTE: &str = "This part of the change in `src/lib.rs`:\n```diff\n-old line\n+new line\n```\n";

    #[test]
    fn words_about_a_change_in_the_agents_own_folder_are_left_exactly_as_they_were() {
        assert_eq!(with_origin(QUOTE.to_string(), None), QUOTE);
        assert_eq!(with_origin(String::new(), None), "");
    }

    #[test]
    fn a_change_in_another_repository_is_followed_by_its_folder_so_two_files_of_one_name_are_told_apart() {
        let web = with_origin(QUOTE.to_string(), Some(Path::new("/w/web")));
        let api = with_origin(QUOTE.to_string(), Some(Path::new("/w/api")));
        assert!(web.starts_with(QUOTE.trim_end()) && api.starts_with(QUOTE.trim_end()), "the words come first, whole: {web}");
        assert!(web.contains("`/w/web`") && !web.contains("/w/api"), "{web}");
        assert!(api.contains("`/w/api`") && !api.contains("/w/web"), "{api}");
        assert_ne!(web, api, "the same words about the same path in two repositories are two different messages");
        assert!(web.ends_with(&elsewhere_note(Path::new("/w/web"))), "the note is the one that the review of a repository carries: {web}");
    }

    #[test]
    fn the_note_stands_after_the_closed_fence_and_adds_no_fence_of_its_own() {
        let said = with_origin(QUOTE.to_string(), Some(Path::new("/w/web")));
        assert_eq!(said.matches("```").count(), 2, "{said}");
        let after = said.split("```\n").last().unwrap_or_default();
        assert!(after.starts_with("\nThese changes are in the folder"), "one blank line between the quote and the note: {said:?}");
        let comments = with_origin("Comments on the changes:\n\n1. `src/lib.rs` line 2: say why\n".to_string(), Some(Path::new("/w/web")));
        assert!(comments.starts_with("Comments on the changes:") && comments.contains("1. `src/lib.rs` line 2: say why\n\nThese changes are in the folder `/w/web`"), "{comments:?}");
    }

    #[test]
    fn the_review_of_changes_in_another_repository_names_the_folder_and_says_to_read_it_there() {
        let note = elsewhere_note(Path::new("/w/web"));
        assert!(note.contains("/w/web"), "{note}");
        assert!(note.contains("git -C"), "the agent works in another folder: the commands it is told to run name where: {note}");
    }

    #[test]
    fn a_control_character_in_the_name_of_the_folder_does_not_end_the_line() {
        let note = elsewhere_note(Path::new("/w/we\nb\u{1b}[31m"));
        assert!(!note.contains("we\nb") && !note.contains('\u{1b}'), "{note:?}");
    }

    const FROM: &str = "0123456789abcdef0123456789abcdef01234567";
    const TO: &str = "89abcdef0123456789abcdef0123456789abcdef";

    /// What is said of two lines of one file between two commits, as `selection_between` says it.
    fn between() -> String {
        format!("This part of the change in `src/lib.rs` between two commits (git diff {FROM} {TO}):\nBefore, in {FROM}: line 5\nAfter, in {TO}: line 5\n```diff\n-old line\n+new line\n```\n")
    }

    #[test]
    fn words_about_two_commits_in_the_agents_own_folder_are_left_exactly_as_they_were() {
        assert_eq!(with_pair_origin(between(), None, FROM, TO), between());
    }

    #[test]
    fn two_commits_in_another_repository_are_followed_by_its_folder_and_by_their_hashes_and_not_by_the_commands_about_its_changes() {
        let web = with_pair_origin(between(), Some(Path::new("/w/web")), FROM, TO);
        let api = with_pair_origin(between(), Some(Path::new("/w/api")), FROM, TO);
        assert!(web.starts_with(between().trim_end()), "the words come first, whole: {web}");
        assert!(web.contains("`/w/web`") && !web.contains("/w/api") && api.contains("`/w/api`") && !api.contains("/w/web"), "{web}\n{api}");
        assert_ne!(web, api, "the same lines of the same path between the same two commits in two repositories are two different messages");
        // The way back to both versions is in the words, by the hashes and in the folder that has them: what HEAD or the changes of the folder are is the commit it is on now.
        assert!(web.contains(&format!("git -C \"/w/web\" diff {FROM} {TO}")), "{web}");
        assert!(!web.contains("diff HEAD") && !web.contains("status"), "the commands of the review of the changes of a folder are not the way back to two commits: {web}");
        assert_eq!(web.matches("```").count(), 2, "the note adds no fence of its own: {web}");
        assert!(web.ends_with(&elsewhere_pair_note(Path::new("/w/web"), FROM, TO)), "{web}");
    }

    #[test]
    fn a_control_character_in_the_name_of_the_folder_does_not_end_the_line_of_the_note_about_two_commits() {
        let note = elsewhere_pair_note(Path::new("/w/we\nb\u{1b}[31m"), FROM, TO);
        assert!(!note.contains("we\nb") && !note.contains('\u{1b}'), "{note:?}");
    }
}
