//! `Import Thread...`, a line of the palette: a Thread that was saved as a file (`chat::thread_file`) is opened in a tab of its own. The rows are the file's, each under the agent that said it,
//! and no agent runs in the tab: it is the Thread that a new tab is where none was found (`ChatLog::agentless`) with its rows put in it. Choosing an agent in its head goes on with the conversation
//! as it does for any Thread that has said something: the rows stay above, under the names of the agents that said them, and the agent is given a brief of them (`pick_agent_with`).
//! The file is read away from the window's thread, and nothing but that one file is asked of the disk. A file that is not a Thread opens nothing and says why in one line.

use super::*;
use crate::chat::thread_file::{self, Refused, Thread};
use crate::chat::Item;

/// The most graphemes of a file's name that a line of the window says: a name that is longer is cut.
const MOST_FILE: usize = 60;

impl Workspace {
    /// `Import Thread...`: the system's dialog for a file (this Mac's: a window of another computer has no agent here to go on with), and what it answers goes to `import_thread_chosen`.
    /// The dialog of the system cannot be asked for one kind of file, so any file can be chosen and a file that is not a Thread says so.
    pub fn import_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr!("Import").into()) });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| this.import_thread_chosen(path, window, cx));
            }
        })
        .detach();
    }

    /// A file was chosen to be imported: this is the one place that the answer of the dialog goes to, and where the tests of the window and a script's `answer_paths` come. The file is read away
    /// from the window's thread, and what comes back opens as a Thread (`thread_read`).
    pub(super) fn import_thread_chosen(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let name = shown_name(&path);
        cx.spawn_in(window, async move |this, cx| {
            let read = cx.background_executor().spawn(async move { thread_file::read_file(&path) }).await;
            let _ = this.update_in(cx, |this, window, cx| this.thread_read(&name, read, window, cx));
        })
        .detach();
    }

    /// The file was read: its Thread opens in a new tab, or the one line that says why it did not is said in the corner of the pane in front and to the shell.
    fn thread_read(&mut self, name: &str, read: Result<Thread, Refused>, window: &mut Window, cx: &mut Context<Self>) {
        match read {
            Ok(thread) => {
                self.open_imported_thread(name, thread, window, cx);
            }
            Err(refused) => {
                let line = tr_f!("{file} was not imported: {why}", file = name, why = refused.words());
                self.say_here_error(line.clone(), cx);
                cx.emit(WorkspaceEvent::Tell(line));
            }
        }
    }

    /// A tab that holds the Thread of a file: in the folder it worked in where that folder is here, and else in the folder of the pane in front. Its name is the Thread's, its rows are the
    /// file's with the agents that said them, and the last row is a line that says where it came from and what to do now: the agent is the person's to choose.
    pub(super) fn open_imported_thread(&mut self, name: &str, thread: Thread, window: &mut Window, cx: &mut Context<Self>) -> PaneId {
        let Thread { title, folder, rows, .. } = thread;
        let wrote_in = Some(PathBuf::from(&folder)).filter(|dir| !folder.is_empty() && super::project_follow::folder_asked(dir) == Some(true));
        let cwd = wrote_in.or_else(|| self.current_directory(cx));
        let pane = self.open_agentless_tab(cwd, window, cx);
        let note = tr_f!("Imported from {file} \u{b7} choose an agent to go on", file = name);
        // The line that closes the rows is put by the agent that said the last of them, so that it is no row of a voice of its own (`ChatLog::voice_starts`).
        let last = rows.last().map(|(_, by)| by.clone()).unwrap_or_default();
        if let Some(terminal) = self.panes.get(&pane).map(|held| held.terminal.clone()) {
            terminal.update(cx, |terminal, cx| {
                terminal.carries_title(Some(title));
                for (item, by) in rows {
                    terminal.chat_put_by(item, &by, cx);
                }
                terminal.chat_put_by(Item::Note { text: note, bad: false }, &last, cx);
            });
        }
        self.touch(cx);
        cx.notify();
        pane
    }
}

/// The name of the file as a line of the window says it: its own name without the folders, cut where it is long.
fn shown_name(path: &Path) -> String {
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string_lossy().into_owned());
    crate::graphemes::head(&name, MOST_FILE).to_string()
}
