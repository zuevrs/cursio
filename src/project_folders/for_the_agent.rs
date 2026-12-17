//! What the window puts on the agent's line about the folders of a Project, for the agent to read: these are words for a program and stay as they are in every language (as the requests that
//! the window makes of an agent do), and they are never window text, so they stand apart from `words`.

use std::path::Path;

/// What the request to review the changes of another repository says besides what it says of any: the folder, and that the agent reads them there, since it works in the folder it was started in and its own `git
/// status` is of that one. A mark that would end the line is never in the folder's name: a control character is made one that is shown.
pub fn elsewhere_note(folder: &Path) -> String {
    let place: String = folder.display().to_string().chars().map(|ch| if ch.is_control() { '\u{fffd}' } else { ch }).collect();
    format!(
        "\n\nThese changes are in the folder `{place}`, which is not the folder you work in: run git there (`git -C \"{place}\" status`, `git -C \"{place}\" diff HEAD`, and so on) and read its files by that path."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
