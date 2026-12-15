//! Words typed for a comment on a line and left in the place of the comment without being put down. Escape, Cancel, another line that is opened and a keyboard that went elsewhere let go of the place, and
//! the next line that was opened wrote its own words over what stood in it. They are kept here for their lines, in the memory of the window, and come back when the line is opened again.

use crate::diff;
use std::path::{Path, PathBuf};

/// The most lines whose words are kept: the oldest goes first.
const MOST: usize = 8;

/// The words that were left unsaid, each with the line they were typed for and the project of the line.
#[derive(Default)]
pub(in crate::workspace) struct Unsaid(Vec<(PathBuf, diff::Comment)>);

impl Unsaid {
    /// The words as they stand in the place of the comment after they were typed for `line` of `root`, against what the review holds for that line (`saved`): kept when they are words and not the ones
    /// that are written down, and the older ones of that line go either way.
    pub(super) fn keep(&mut self, root: &Path, line: &diff::Comment, typed: &str, saved: &str) {
        self.0.retain(|(at, note)| !(at == root && note.is_on_the_line_of(line)));
        let typed = typed.trim();
        if typed.is_empty() || typed == saved.trim() {
            return;
        }
        if self.0.len() == MOST {
            self.0.remove(0);
        }
        self.0.push((root.to_path_buf(), diff::Comment { said: typed.to_string(), ..line.clone() }));
    }

    /// The words left unsaid on `line` of `root`: they go back into the place of the comment, and are kept again when they are let go of again.
    pub(super) fn take(&mut self, root: &Path, line: &diff::Comment) -> Option<String> {
        let at = self.0.iter().position(|(at, note)| at == root && note.is_on_the_line_of(line))?;
        Some(self.0.remove(at).1.said)
    }

    /// The words left unsaid for the lines of `root`, one comment for each line: what a file of them (`typed_keep`) holds.
    pub(in crate::workspace) fn of(&self, root: &Path) -> Vec<diff::Comment> {
        self.0.iter().filter(|(at, _)| at == root).map(|(_, note)| note.clone()).collect()
    }

    /// Words that the file of the project held when this window began (`typed_keep`): they are left unsaid for their lines as if they were let go of here, and come back when a line is opened.
    pub(in crate::workspace) fn bring_back(&mut self, root: &Path, held: Vec<diff::Comment>) {
        for note in held {
            let words = note.said.clone();
            self.keep(root, &note, &words, "");
        }
    }

    /// The lines of the file `path` of `root` moved: the words go with their lines, as the comments do (`diff::follow`).
    pub(super) fn follow(&mut self, root: &Path, path: &str, shown: &diff::Diff) {
        for (_, note) in self.0.iter_mut().filter(|(at, _)| at == root) {
            diff::follow(std::slice::from_mut(note), path, shown);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines of one change, and the comment that is on the line at `ix` of it.
    fn on(ix: usize) -> diff::Comment {
        let shown = diff::parse("@@ -1,3 +1,3 @@\n-old line\n+new line\n context\n+tail\n");
        diff::Comment::on("README.md", &shown.hunks[0].lines[ix], "")
    }

    fn root(name: &str) -> PathBuf {
        PathBuf::from(format!("/work/{name}"))
    }

    #[test]
    fn words_that_were_let_go_of_come_back_on_their_own_line_and_once() {
        let mut unsaid = Unsaid::default();
        unsaid.keep(&root("a"), &on(1), "  rename this  ", "");
        assert_eq!(unsaid.take(&root("a"), &on(2)), None, "another line has none of them");
        assert_eq!(unsaid.take(&root("b"), &on(1)), None, "nor has the same line of another project");
        assert_eq!(unsaid.take(&root("a"), &on(1)).as_deref(), Some("rename this"));
        assert_eq!(unsaid.take(&root("a"), &on(1)), None, "they are taken: the place of the comment holds them from then on");
    }

    #[test]
    fn nothing_is_kept_of_words_that_are_empty_or_are_the_ones_that_are_written_down() {
        let mut unsaid = Unsaid::default();
        unsaid.keep(&root("a"), &on(1), "first try", "");
        // The person put them down, or took them back to what the review has: the older words of that line are no longer the person's.
        unsaid.keep(&root("a"), &on(1), "the written words", "the written words");
        assert_eq!(unsaid.take(&root("a"), &on(1)), None);
        unsaid.keep(&root("a"), &on(2), "second try", "");
        unsaid.keep(&root("a"), &on(2), " \n ", "something");
        assert_eq!(unsaid.take(&root("a"), &on(2)), None, "blanks are an empty box, and an empty box is nothing to keep");
    }

    #[test]
    fn words_typed_over_a_written_comment_are_kept_and_the_newest_words_of_a_line_win() {
        let mut unsaid = Unsaid::default();
        unsaid.keep(&root("a"), &on(1), "written and more", "written");
        unsaid.keep(&root("a"), &on(1), "written and even more", "written");
        assert_eq!(unsaid.take(&root("a"), &on(1)).as_deref(), Some("written and even more"));
    }

    #[test]
    fn only_the_eight_newest_lines_are_kept() {
        let mut unsaid = Unsaid::default();
        for ix in 0..MOST + 1 {
            unsaid.keep(&root(&ix.to_string()), &on(1), "words", "");
        }
        assert_eq!(unsaid.take(&root("0"), &on(1)), None, "the oldest went to make room");
        assert!(unsaid.take(&root("1"), &on(1)).is_some());
        assert!(unsaid.take(&root(&MOST.to_string()), &on(1)).is_some());
    }
}
