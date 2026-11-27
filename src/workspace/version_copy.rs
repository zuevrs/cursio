//! Copy Version Info (build104, t4): the one line of `version_info::copy_line` on the clipboard, and a word that says so. The palette's command
//! and the Help menu's item (the shell passes it on to the window of this Mac) both come here, so there is one way to the clipboard.

use super::*;

impl Workspace {
    /// Puts the line that says which build this is on the clipboard: one line, with no path, no name and no setting in it (`version_info.rs`).
    pub fn copy_version_info(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(crate::version_info::copy_line()));
        cx.emit(WorkspaceEvent::Tell(tr!("Copied the version info").to_string()));
    }
}
