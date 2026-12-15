//! The words in a pull request sheet that is closed before it did its work. The sheet is closed by Escape, by its cross, by Cancel and by another project coming to the front, and it held a title and a
//! description that the person wrote or changed and that nothing else keeps. They are kept for the project and the pull request that the sheet was for, and come back into the next sheet that is opened for
//! the same. A sheet that made or changed its pull request has no words left to keep.

use std::path::{Path, PathBuf};

/// The title and the description of a sheet that was closed, and what it was for.
pub(in crate::workspace) struct SheetWords {
    root: Option<PathBuf>,
    /// The pull request that the sheet changed; none for a sheet that makes a new one.
    number: Option<u64>,
    pub title: String,
    pub body: String,
}

impl SheetWords {
    /// What to keep of a sheet that is being closed: its words when the person changed them from what the sheet began with (`started`: what it put into its fields itself, the subject of the last commit or
    /// what GitHub had), and nothing when the pull request was made, when the words are as they were, or when both fields are empty.
    pub(super) fn of(root: Option<&Path>, number: Option<u64>, started: (&str, &str), now: (&str, &str), made: bool) -> Option<SheetWords> {
        let unchanged = super::same_words(started.0, now.0) && super::same_words(started.1, now.1);
        let empty = now.0.trim().is_empty() && now.1.trim().is_empty();
        if made || unchanged || empty {
            return None;
        }
        Some(SheetWords { root: root.map(Path::to_path_buf), number, title: now.0.to_string(), body: now.1.to_string() })
    }

    /// Whether these are the words of a sheet for `root` that changes the pull request `number` (none: that makes one).
    pub(super) fn are_for(&self, root: Option<&Path>, number: Option<u64>) -> bool {
        self.root.as_deref() == root && self.number == number
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(started: (&str, &str), now: (&str, &str), made: bool) -> Option<SheetWords> {
        SheetWords::of(Some(Path::new("/p")), None, started, now, made)
    }

    #[test]
    fn words_that_the_person_changed_are_kept_and_words_that_are_as_they_were_are_not() {
        let started = ("Fix the build", "");
        let words = kept(started, ("Fix the build on Windows", "It failed on the long paths."), false).expect("changed words are kept");
        assert_eq!((words.title.as_str(), words.body.as_str()), ("Fix the build on Windows", "It failed on the long paths."));
        assert!(kept(started, ("Fix the build", "A description alone is a change."), false).is_some());
        assert!(kept(started, ("Another title alone is one too", ""), false).is_some());
        assert!(kept(started, started, false).is_none(), "a sheet closed as it was opened has nothing to keep");
        // A line end of Windows and the lines that trail are no change.
        assert!(kept(("T", "a\nb"), ("T", "a\r\nb\n\n"), false).is_none());
    }

    #[test]
    fn a_sheet_that_did_its_work_or_was_emptied_keeps_nothing() {
        assert!(kept(("Fix", ""), ("Fix it all", "Text"), true).is_none(), "the pull request is made: the words are on it");
        assert!(kept(("Fix", "Text"), ("", ""), false).is_none(), "both fields were emptied");
        assert!(kept(("Fix", "Text"), (" ", "\n"), false).is_none());
    }

    #[test]
    fn the_words_come_back_for_the_same_project_and_the_same_pull_request_only() {
        let words = kept(("a", ""), ("b", ""), false).unwrap();
        assert!(words.are_for(Some(Path::new("/p")), None));
        assert!(!words.are_for(Some(Path::new("/other")), None), "another project");
        assert!(!words.are_for(Some(Path::new("/p")), Some(7)), "a sheet that changes a pull request is another sheet");
        assert!(!words.are_for(None, None), "no project");
        let edit = SheetWords::of(Some(Path::new("/p")), Some(7), ("a", ""), ("b", ""), false).unwrap();
        assert!(edit.are_for(Some(Path::new("/p")), Some(7)) && !edit.are_for(Some(Path::new("/p")), Some(8)));
    }
}
