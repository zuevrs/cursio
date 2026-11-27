//! `Copy Thread as markdown`, `Export Thread...` and `Export Thread as markdown...`, three lines of the head menu of a pane that shows a Thread (`chat::export` writes the Markdown document,
//! `chat::thread_file` the file that `Import Thread...` opens again): the first puts the Thread of that pane on the clipboard and says so in the pane, and writes nothing to a disk; the
//! second asks the system's dialog for a place and writes the file there, whole or not at all; the third keeps the document of the first as a file, the same way. The palette has the
//! second and the third too, for the Thread in front.

use super::*;
use crate::chat::thread_file;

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
        self.say(id, tr!("Thread copied as markdown").to_string(), false, cx);
        cx.emit(WorkspaceEvent::Tell(tr!("Thread copied as markdown").to_string()));
    }

    /// What `Export Thread...` writes for the Thread of `id` and the name that it offers for the file: none where the pane is gone, shows no Thread or has had nothing said in it.
    /// The Thread is written as it stands now, so what the agent says while the dialog is open is not in the file.
    fn thread_file_of(&self, id: PaneId, cx: &gpui_kit::App) -> Option<(String, String)> {
        if !self.has_thread_document(id, cx) {
            return None;
        }
        let terminal = self.panes.get(&id)?.terminal.read(cx);
        let log = terminal.chat()?;
        let title = thread_file::title_of(log, terminal.title.as_deref().unwrap_or_default());
        let folder = terminal.cwd.clone().or_else(|| log.folder()).map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
        Some((thread_file::to_json(log, &title, &folder)?, thread_file::file_name(&title)))
    }

    /// `Export Thread...`: the system's dialog asks where to keep the file (it opens in the person's Downloads folder, with a name made of the Thread's title, and it is the one
    /// that asks before a file is replaced), and what it answers goes to `export_thread_chosen`. Nothing is asked where there is no document to keep.
    pub(super) fn export_thread(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some((text, name)) = self.thread_file_of(id, cx) else { return };
        self.keep_in_a_place(id, text, name, window, cx);
    }

    /// What `Export Thread as markdown...` writes for the Thread of `id` and the name that it offers for the file: the document that `Copy Thread as markdown` puts on the clipboard, and
    /// none where the pane is gone, shows no Thread or has had nothing said in it. It is written as the Thread stands now, as the other file is.
    fn thread_document_of(&self, id: PaneId, cx: &gpui_kit::App) -> Option<(String, String)> {
        if !self.has_thread_document(id, cx) {
            return None;
        }
        let terminal = self.panes.get(&id)?.terminal.read(cx);
        let log = terminal.chat()?;
        let document = crate::chat::export::thread_markdown(&log.who, &log.items);
        if document.is_empty() {
            return None;
        }
        let title = thread_file::title_of(log, terminal.title.as_deref().unwrap_or_default());
        Some((document, thread_file::markdown_name(&title)))
    }

    /// `Export Thread as markdown...`: the same dialog as `Export Thread...`, for the document that `Copy Thread as markdown` makes, so that the Thread is kept as a file that any program
    /// reads (Cursor's `Export Chat as Markdown`). Where the file went, or why it did not, is said as it is for the other file.
    pub(super) fn export_thread_markdown(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some((text, name)) = self.thread_document_of(id, cx) else { return };
        self.keep_in_a_place(id, text, name, window, cx);
    }

    /// Asks the system's dialog where to keep `text` under `name`, and what it answers goes to `export_thread_chosen`.
    fn keep_in_a_place(&mut self, id: PaneId, text: String, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_new_path(&export_folder(), Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(path))) = asked.await {
                let _ = this.update_in(cx, |this, window, cx| this.export_thread_chosen(id, text, path, window, cx));
            }
        })
        .detach();
    }

    /// A place was chosen for the file: this is the one place that the answer of the dialog goes to, and where the tests of the window come. The text is written whole or not at all
    /// (`atomic_file`), away from the window's thread, and a line in the pane and to the shell says where it went or why it did not.
    pub(super) fn export_thread_chosen(&mut self, id: PaneId, text: String, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let target = path.clone();
        cx.spawn_in(window, async move |this, cx| {
            let wrote = cx.background_executor().spawn(async move { crate::atomic_file::write(&target, text.as_bytes(), crate::atomic_file::Mode::Usual) }).await;
            let _ = this.update_in(cx, |this, _, cx| this.thread_exported(id, &path, wrote, cx));
        })
        .detach();
    }

    fn thread_exported(&mut self, id: PaneId, path: &Path, wrote: std::io::Result<()>, cx: &mut Context<Self>) {
        let (line, bad) = match wrote {
            Ok(()) => (tr_f!("Thread exported to {file}", file = crate::agent_sheet::tilde_in(&crate::os_paths::home_dir(), path)), false),
            Err(error) => (tr_f!("Thread was not exported: {why}", why = crate::io_words::why_at(path, &error)), true),
        };
        // A sentence with a place in it, which is read to the end: over the Thread's field, where it stays as long as a settled note does, and not the second of a `Copied`.
        self.say_why(id, line.clone(), bad, cx);
        cx.emit(WorkspaceEvent::Tell(line));
    }
}

/// Where the dialog of `Export Thread...` opens: the person's Downloads folder where there is one, and their home folder where there is not. The Thread's own folder is not it: a file
/// that holds the commands of a Thread and the paths of what it was given is not one to leave in a project, where a commit would take it.
fn export_folder() -> PathBuf {
    let home = crate::os_paths::home_dir();
    let downloads = home.join("Downloads");
    if downloads.is_dir() { downloads } else { home }
}
