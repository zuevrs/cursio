//! The ways out of a window that would let go of text that was changed in `Edit here` and not saved: closing the window, quitting, ending the panes, and the restart of an update. The window holds
//! such a text and nothing else does (`Drafts` live as long as the window), so these ask first, as the ways out that would drop review comments do (`peek.rs`): the first press brings the file with
//! the text into sight, where its Save is, and says how many files; the window stays; the same press again, after the time to read it, goes on and lets the text go. What is saved, or refused, is
//! the editor's own (`edit.rs`): a save that was refused leaves the text where it was, and the window that stayed is where the person finds it.

use super::*;
use std::time::Instant;

/// What marks the question "discard the text that is not saved?" among the questions that `closing_pinned` asks (it differs from the question of the review comments, `REVIEW_ENDS_ASKED`,
/// in the bit below, and no key of a pane or a tab has the top bit).
const TEXTS_END_ASKED: u64 = (1_u64 << 63) | (1_u64 << 60);

/// What a way out asks when `count` files have text that was changed and is not saved: the window keeps it nowhere else, so the end of the window lets it go.
fn texts_end_asks(count: usize) -> String {
    tr_n!(
        count,
        "Discard the unsaved changes in {n} file? Save it first, or do it again to confirm",
        "Discard the unsaved changes in {n} files? Save them first, or do it again to confirm"
    )
}

impl Workspace {
    /// How many files of this window have text that was changed and is not saved.
    pub fn unsaved_texts(&self) -> usize {
        self.files.card.unsaved_paths().len()
    }

    /// `unsaved_texts` of this window and of the windows that hold an agent taken out of it: text changed there is held by that window alone, and ends with it.
    pub fn unsaved_texts_everywhere(&self, cx: &gpui_kit::App) -> usize {
        self.unsaved_texts() + self.agent_window_workspaces().iter().map(|window| window.read(cx).unsaved_texts()).sum::<usize>()
    }

    /// Whether the end of the window may go on while `waiting` files have text that is not saved: the first press says how many and the window stays, the same press again, after the time to
    /// read it, says yes (`confirm.rs`). The yes lets the texts go (`texts_given_up`), as the question said, so that a question that comes after it is not met by them again. When the window
    /// that was pressed is at hand (`show`) the text is brought into sight before the question is put: what the panel says of its room is a note in the same place, and the question is the one
    /// that has to stay.
    pub fn ask_before_dropping_texts(&mut self, waiting: usize, show: Option<&mut Window>, cx: &mut Context<Self>) -> bool {
        if !self.closing_pinned.press(TEXTS_END_ASKED, Instant::now(), false) {
            if let Some(window) = show {
                self.show_unsaved_text(window, cx);
            }
            self.put_question(texts_end_asks(waiting), cx);
            return false;
        }
        self.question_over(cx);
        self.texts_given_up(cx);
        true
    }

    /// The texts of this window that were not saved, and those of the windows of the agents taken out of it, are let go: the person said yes to the question that named them.
    pub fn texts_given_up(&mut self, cx: &mut Context<Self>) {
        self.files.card.give_up_texts();
        for window in self.agent_window_workspaces() {
            window.update(cx, |window, cx| {
                window.files.card.give_up_texts();
                cx.notify();
            });
        }
        cx.notify();
    }

    /// The text that would go is brought into sight: its file is open in the panel, in its field, with its Save and what that says. A file that is open already stays as it is, the panel
    /// is only shown; one that was put away comes back with the cursor and the undo that it had (`preview_edit_restore`).
    pub fn show_unsaved_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.files.card.unsaved_paths().into_iter().next() else { return };
        if self.files.card.preview.as_ref().is_some_and(|preview| preview.path == path) {
            self.files_for_file(&path, window, cx);
        } else {
            self.preview_open(&path, window, cx);
        }
    }

    /// An answer that the question about the text was waiting for has come (a save that went through): the question goes with what it asked about, so that the line does not say `discard`
    /// over a text that is written.
    pub(super) fn texts_question_over(&mut self, cx: &mut Context<Self>) {
        if self.closing_pinned.asked() == Some(&TEXTS_END_ASKED) {
            self.question_over(cx);
        }
    }
}
