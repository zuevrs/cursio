//! `Copy Thread as Markdown`, the line of the head menu of a pane that shows a Thread (`chat::export` writes the document): a press puts the Thread of that pane on the clipboard
//! and says so in the pane. Nothing is written to a disk.

use super::*;

impl Workspace {
    /// Whether the pane shows a Thread that has had something said in it, which is when it has a document to copy.
    pub(super) fn has_thread_document(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&id).is_some_and(|pane| pane.shows_chat() && pane.terminal.read(cx).chat().is_some_and(|log| crate::chat::export::has_words(&log.items)))
    }

    /// The Thread of `id` goes on the clipboard as a Markdown document, and a line in the pane and in the foot says so. Where the pane is gone, shows no Thread or has had
    /// nothing said in it nothing is put there: what the person copied stays on the clipboard.
    pub(super) fn copy_thread_markdown(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if !self.has_thread_document(id, cx) {
            return;
        }
        let Some(document) = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat().map(|log| crate::chat::export::thread_markdown(&log.who, &log.items))) else { return };
        if document.is_empty() {
            return;
        }
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(document));
        self.say(id, "Thread copied as Markdown".to_string(), false, cx);
        cx.emit(WorkspaceEvent::Tell("Thread copied as Markdown".to_string()));
    }
}
