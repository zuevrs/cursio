//! The card `Ask first` of the General page (`ask_before_close_running`, `ask_before_unpin`, `ask_before_archive`): three switches, each of which makes one press that takes something away ask first, and
//! the same press again, once the question could be read, do it. All three are off as the window comes, and what each press did before is what it still does. What asks, and how, is the workspace's
//! (`workspace/ask_first.rs`); this file draws the rows and says nothing of what they do.
//!
//! There is no row for deleting: nothing in the window is deleted by one press that does not ask already (a tag, a look, a branch, a schedule and a Worktree each ask), and a session is put away,
//! never deleted, with an Undo.

use super::*;

/// The word over the card.
fn head() -> &'static str {
    tr!("Ask first")
}

fn close_running_title() -> &'static str {
    tr!("Ask before closing a running terminal")
}
fn close_running_about() -> &'static str {
    tr!("A tab or pane with a program running in it asks once; close it again to confirm")
}
const CLOSE_RUNNING_WORDS: &str =
    "ask question confirm sure close closing running terminal tab pane program build server command process stop end kill quit";

fn unpin_title() -> &'static str {
    tr!("Ask before unpinning a tab")
}
fn unpin_about() -> &'static str {
    tr!("Unpin asks once; unpin it again to confirm")
}
const UNPIN_WORDS: &str = "ask question confirm sure unpin unpinning pinned pin tab let go";

fn archive_title() -> &'static str {
    tr!("Ask before archiving a session")
}
fn archive_about() -> &'static str {
    tr!("Archive on a row of the Sessions panel asks once; press it again to confirm")
}
const ARCHIVE_WORDS: &str = "ask question confirm sure archive archiving archived session sessions panel put away hide delete remove";

/// The three rows as the search's table has them, in the order the page draws them: the page's rows and this table are made from the same words.
pub(super) fn planned() -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
    vec![
        (close_running_title(), close_running_about().to_string(), CLOSE_RUNNING_WORDS, None),
        (unpin_title(), unpin_about().to_string(), UNPIN_WORDS, None),
        (archive_title(), archive_about().to_string(), ARCHIVE_WORDS, None),
    ]
}

impl SettingsView {
    /// The card: its word and the three rows. Each switch shows what the file says and writes its own key, both ways.
    pub(super) fn ask_first_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let config = &self.config;
        let close = self.switch("ask-close-running", config.ask_before_close_running, Pick::AskBeforeCloseRunning, cx);
        let unpin = self.switch("ask-unpin", config.ask_before_unpin, Pick::AskBeforeUnpin, cx);
        let archive = self.switch("ask-archive", config.ask_before_archive, Pick::AskBeforeArchive, cx);
        vec![
            Item::Heading(head()),
            self.row(close_running_title(), close_running_about(), CLOSE_RUNNING_WORDS, close),
            self.row(unpin_title(), unpin_about(), UNPIN_WORDS, unpin),
            self.row(archive_title(), archive_about(), ARCHIVE_WORDS, archive),
        ]
    }
}
