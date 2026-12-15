//! Control-G in the field of a Thread, at the window's end (`chat_ui/view_editor.rs` is the Thread's): the window asks the person's login shell which editor they have, makes a file of the draft in the Thread's
//! folder, and runs the editor on it in a tab of its own. The tab is a terminal pane that runs a program, which is what a terminal editor needs and a window editor (`code -w`) does not mind: it holds the tab
//! until its own window is closed, which is the end that is waited for. When the program ends, what the editor left in the file goes back to the Thread and the tab goes as any program's tab goes. The file
//! goes with the hand-off, whatever ended it: the editor, a tab that was closed, a Thread that was, a window that is.

use super::*;
use crate::draft_editor::{self, Ended};

/// One draft that is with the person's editor, or is about to be.
pub(super) struct Edit {
    /// The Thread that the words came from and go back to.
    pub(super) thread: PaneId,
    /// The words that the file is made from, and that the field is compared with when the editor is done.
    was: String,
    /// The pane of the tab that runs the editor; none while the shell is still asked which editor there is.
    pub(super) tab: Option<PaneId>,
    /// The file that the editor was given; none until it is made.
    pub(super) file: Option<PathBuf>,
}

impl Drop for Edit {
    fn drop(&mut self) {
        if let Some(file) = &self.file {
            let _ = std::fs::remove_file(file);
            if let Some(state) = crate::scrollsave::draft_state_dir() {
                draft_editor::left::forget(&state, file);
            }
        }
    }
}

impl Workspace {
    /// Control-G in the Thread at `thread`, whose field holds `words`: the person's shell is asked, out of the way of the window, which editor they have (`draft_edit_begin` goes on from its answer). A second
    /// Control-G while the first is with the editor takes the person to that editor's tab and begins nothing.
    pub(super) fn draft_edit_start(&mut self, thread: PaneId, words: String, window: &mut Window, cx: &mut Context<Self>) {
        if !self.draft_edit_wait(thread, words, window, cx) {
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            let editor = cx.background_executor().spawn(async { draft_editor::named_by_the_shell() }).await;
            let _ = this.update_in(cx, |this, window, cx| this.draft_edit_begin(thread, editor, window, cx));
        })
        .detach();
    }

    /// The hand-off of the draft of `thread` is noted, to be begun when the editor is known. False where this Thread has one already (and its tab, where it has one, is shown).
    pub(super) fn draft_edit_wait(&mut self, thread: PaneId, words: String, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(held) = self.draft_edits.iter().find(|edit| edit.thread == thread).map(|edit| edit.tab) {
            if let Some(tab) = held {
                let _ = self.go_to_pane(tab, window, cx);
            }
            return false;
        }
        self.draft_edits.push(Edit { thread, was: words, tab: None, file: None });
        true
    }

    /// The folder that the draft's file is made in: the one the Thread works in where it is there, else the person's home (`draft_editor::folder_for`).
    fn draft_edit_folder(&self, thread: PaneId, cx: &gpui_kit::App) -> PathBuf {
        let own = self.panes.get(&thread).map(|pane| {
            let terminal = pane.terminal.read(cx);
            // The words an agent said its folder with are `~/proj`, no path: the disk's own folder is what `ChatLog::folder` makes of them.
            [terminal.chat().and_then(|log| log.folder()), terminal.cwd.clone()]
        });
        draft_editor::folder_for(own.unwrap_or([None, None]), crate::os_paths::home_dir())
    }

    /// The shell has said which editor there is. None: the Thread says so and nothing else is done, not even a file. One: the draft is put in a file in the Thread's folder and the editor is run on it in a new
    /// tab, which has the keyboard.
    pub(super) fn draft_edit_begin(&mut self, thread: PaneId, editor: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.draft_edits.iter().position(|edit| edit.thread == thread && edit.tab.is_none() && edit.file.is_none()) else { return };
        let Some(editor) = editor else {
            self.draft_edits.remove(at);
            return self.draft_edit_told(thread, Ended::NoEditor, window, cx);
        };
        let folder = self.draft_edit_folder(thread, cx);
        let file = match draft_editor::put(&folder, &self.draft_edits[at].was) {
            Ok(file) => file,
            Err(error) => {
                self.draft_edits.remove(at);
                return self.draft_edit_told(thread, Ended::Unwritten(crate::io_words::why(&error)), window, cx);
            }
        };
        self.draft_edits[at].file = Some(file.clone());
        // What a window that ends with the editor open leaves is taken back by the Thread in the next one (`draft_editor::left`).
        let keys: Vec<String> = self
            .panes
            .get(&thread)
            .and_then(|pane| pane.chat.as_ref())
            .map(|chat| chat.read(cx).draft_keys_all(cx).into_iter().filter(|key| key.starts_with(draft_editor::left::SESSION_KEY)).collect())
            .unwrap_or_default();
        if let Some(state) = crate::scrollsave::draft_state_dir() {
            let handoff = draft_editor::left::Handoff { file: file.clone(), was: self.draft_edits[at].was.clone(), keys, window: std::process::id() };
            let _ = draft_editor::left::keep(&state, &handoff);
        }
        let waiting = tr!("Waiting for your editor: when you close the file there, the words go back to the Thread");
        let program = draft_editor::program(crate::os_paths::login_shell_path().as_deref(), &editor, &file, waiting);
        self.open_tab_with_program(Some(folder), None, Some(program), window, cx);
        match self.tabs.get(self.active).map(|tab| tab.focused) {
            Some(tab) => self.draft_edits[at].tab = Some(tab),
            None => {
                self.draft_edits.remove(at);
            }
        }
    }

    /// A pane said something (`panes.rs`). When it is the tab of an editor and its program ended, the words that the editor left go to the Thread, the file goes, and the tab goes as that of any program that ends
    /// well (one that ended badly at once stays, with what it said: `pane_exited`). The person is taken back to the Thread where they were looking at the editor's tab, and left where they are otherwise.
    /// Whether it was the editor's tab, and its end was done here.
    pub(super) fn draft_edit_heard(&mut self, id: PaneId, event: &TerminalEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let TerminalEvent::Exited(code) = event else { return false };
        let Some(at) = self.draft_edits.iter().position(|edit| edit.tab == Some(id)) else { return false };
        let edit = self.draft_edits.remove(at);
        let text = if *code == 0 { edit.file.as_deref().and_then(draft_editor::read_back) } else { None };
        let ended = match text {
            Some(text) => Ended::Edited { text, was: edit.was.clone() },
            None => Ended::Failed,
        };
        let thread = edit.thread;
        // The file goes now: the editor is over.
        drop(edit);
        let looking = self.tabs.get(self.active).is_some_and(|tab| self.float.holds(tab, id));
        self.pane_exited(id, *code, window, cx);
        self.draft_edit_told(thread, ended, window, cx);
        if looking && !self.panes.contains_key(&id) && self.panes.contains_key(&thread) {
            let _ = self.go_to_pane(thread, window, cx);
            self.focus_pane(thread, window, cx);
        }
        self.touch(cx);
        true
    }

    /// What came of the hand-off, told to the Thread at `thread`, where it is still there.
    fn draft_edit_told(&mut self, thread: PaneId, ended: Ended, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(chat) = self.panes.get(&thread).and_then(|pane| pane.chat.clone()) {
            chat.update(cx, |chat, cx| chat.draft_from_editor(ended, window, cx));
        }
    }

    /// The pane `id` is gone (`drop_pane`). The tab of an editor that is gone ends its hand-off and its file goes with it. A Thread that is gone while its shell is still asked ends it too; one that is gone
    /// while its editor is open leaves the hand-off to the tab: the words have nowhere to go when it ends, and the file is the editor's until then.
    pub(super) fn draft_edit_pane_gone(&mut self, id: PaneId) {
        self.draft_edits.retain(|edit| match edit.tab {
            Some(tab) => tab != id,
            None => edit.thread != id,
        });
    }
}
