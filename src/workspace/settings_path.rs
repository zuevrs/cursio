//! Copy config file path (`build132_rex_small_parity` t2, b649): the path of the config file on the clipboard, and a word that says so. The palette's
//! command comes here; the About page of the settings has a button of its own for the same line (`config::config_path_text`, one function).

use super::*;

impl Workspace {
    /// Puts the path of the config file (`config::config_path`) on the clipboard as one line of text: the file that the window reads and Settings writes.
    pub fn copy_settings_path(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(crate::config::config_path_text()));
        cx.emit(WorkspaceEvent::Tell(tr!("Copied the config file path").to_string()));
    }
}
