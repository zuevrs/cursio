//! The files that are open in the window, told to every Thread in it: the `@` list of a Thread names them before the files that the Thread worked on (`ChatView::recent_files`).
//!
//! The window is the one that knows which files are open (a Thread knows only its own folder), so it sends the list: it looks at each frame, and a Thread is told only when what it was told last is
//! not what is open now, which is when a file was opened in the panel, or shut.

use super::*;

impl Workspace {
    /// The files that are open in the window: the file that is looked at in the panel (`preview_path`), which is the one file that the window holds open. The first is the one that is in front.
    pub(super) fn open_file_paths(&self) -> Vec<PathBuf> {
        self.preview_path().into_iter().collect()
    }

    /// Tells each Thread of the window which files are open, when that is not what it was told last. Called with every frame by `follow_files`, and does something only when something is different.
    pub(super) fn follow_open_files(&mut self, cx: &mut Context<Self>) {
        let open = self.open_file_paths();
        let chats: Vec<Entity<ChatView>> = self.panes.values().filter_map(|pane| pane.chat.clone()).collect();
        for chat in chats {
            if chat.read(cx).open_files() != open.as_slice() {
                chat.update(cx, |chat, _| chat.set_open_files(open.clone()));
            }
        }
    }
}
