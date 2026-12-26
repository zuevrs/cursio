//! Validate the source again when a review is reopened for a subset of recipients.
use super::*;

impl Workspace {
    pub(super) fn pending_handover(&self, pane: PaneId, handing: &crate::chat_ui::Handing, removed: &[std::ops::Range<usize>], cx: &gpui_kit::App) -> bool {
        let Some(chat) = self.panes.get(&pane).and_then(|pane| pane.chat.as_ref()) else { return false };
        let view = chat.read(cx);
        crate::assistants::mentions::review::pending(
            &handing.draft, &view.draft(cx), removed, handing.at..handing.at.saturating_add(handing.typed.len()),
        ) && view.attached() == handing.files && view.bar_words().unwrap_or_default() == handing.selection
    }
}
