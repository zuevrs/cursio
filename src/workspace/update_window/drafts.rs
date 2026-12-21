//! The words that only the windows hold, as the restart of an update names them for its last look (`restart_drafts`).
//!
//! The press that begins a restart asks about each kind of them that stands (`update_inside_may_leave`), and the quit that the restart ends in asks nothing (`update_is_leaving`), so the person's yes
//! is for the words as they stood when it was said. What stands right before the app exits is compared with them draft by draft, in this window and in the windows of the agents that were taken
//! out of it, and a draft that was not part of the yes stops the restart for the press that asks again: one that came after it, words that were written over at the same count, one in another window.
//! A comment that was confirmed and stands as it was is not one of those, though the yes leaves it in the window until the quit (`comments_given_up` takes only its files).

use super::*;
use crate::restart_drafts::{Draft, Drafts, HERE, Kind};

impl Workspace {
    /// What this window alone holds that a restart would drop, added to `out` as the drafts of `window`: the text that was changed and not saved, told by its file, with its words; the review comments
    /// that no prompt has taken, told by their file and line, with what they say; the words that a dictation kept, told by their pane. A comment that was handed over and stands as the person sent it
    /// (`Comment::is_ready`) is no draft: it is on a prompt.
    fn drafts_here(&self, window: u64, cx: &gpui_kit::App, out: &mut Drafts) {
        for (path, words) in self.files.card.unsaved_words(cx) {
            out.add(Draft::new(Kind::Text, window, path.to_string_lossy(), &words));
        }
        if let Some(review) = self.files.card.review.as_ref() {
            for comment in review.comments.iter().filter(|comment| comment.is_ready()) {
                out.add(Draft::new(Kind::Comment, window, format!("{} {}", comment.path, comment.line), &comment.said));
            }
        }
        self.kept_drafts(window, cx, out);
    }

    /// Every draft that a restart would drop now: those of this window, those of the windows that hold an agent taken out of it (each under a number of its own), and the words of a spoken call that
    /// were not sent, which the window holds for the conversation wherever its Thread is.
    pub(in crate::workspace) fn restart_drafts(&self, cx: &gpui_kit::App) -> Drafts {
        let mut out = Drafts::default();
        self.drafts_here(HERE, cx, &mut out);
        for window in self.agent_window_workspaces() {
            window.read(cx).drafts_here(window.entity_id().as_u64(), cx, &mut out);
        }
        if let Some(held) = self.call_unsent.as_ref() {
            out.add(Draft::new(Kind::Call, HERE, format!("{}/{}", held.agent, held.pane.unwrap_or_default()), &held.words));
        }
        out
    }

    /// Every question of the press is answered: what stands now is what the person confirmed, and what the last look compares with.
    pub(super) fn update_drafts_confirmed(&mut self, cx: &gpui_kit::App) {
        let now = self.restart_drafts(cx);
        if let Some(inside) = self.update.inside.as_mut() {
            inside.confirmed = Some(now);
        }
    }

    /// Whether a draft stands that the person did not confirm: one that came after the yes, words that were written over, one of another window. Before any yes there is nothing confirmed, and any
    /// draft is news.
    pub(super) fn update_drafts_new(&self, cx: &gpui_kit::App) -> bool {
        let nothing = Drafts::default();
        let confirmed = self.update.inside.as_ref().and_then(|inside| inside.confirmed.as_ref()).unwrap_or(&nothing);
        self.restart_drafts(cx).is_new_since(confirmed)
    }
}
