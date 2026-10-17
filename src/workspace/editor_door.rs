//! The doors to the editor: the palette's "Open in Cursor / Zed / VS Code / Editor", the Files menu's "Open in …" and the
//! button of the preview. What is opened, how each editor is asked, and the line to say when it cannot be is `crate::editor`;
//! here is only what the window knows: which project, which computer, and whether it is connected.

use super::*;
use crate::editor::{self, Chosen, Editor, Place, There, Which};
use crate::palette::{Command, Entry, Show};
use crate::session::Condition;

impl Workspace {
    /// What the palette's doors open: the file the card shows, at the line that was picked in it, else the folder of the
    /// project.
    fn editor_subject(&self) -> Option<(PathBuf, Option<u32>)> {
        if let Some((path, line)) = self.preview_subject() {
            return Some((path, Some(line)));
        }
        self.files.tree.as_ref().map(|tree| (tree.root().to_path_buf(), None))
    }

    /// Whether the palette has this door: there is something to open, and the editor is installed (or, for the chosen one,
    /// named by the config, so that the row can say it is not found).
    pub(super) fn editor_door_listed(&self, which: Which, found: &[editor::Found]) -> bool {
        self.editor_subject().is_some() && editor::listed(which, self.config.editor.as_deref(), found)
    }

    /// The row of a door in the palette. Its title says where it opens when that is another computer, and the one for the
    /// chosen editor says which editor that is.
    pub(super) fn editor_command_entry(&self, command: Command, entry: Entry, found: &[editor::Found]) -> Entry {
        let title = match self.machine.as_deref() {
            Some(machine) => format!("{} on {machine}", entry.title),
            None => entry.title.clone(),
        };
        let entry = Entry { title, ..entry };
        if command != Command::OpenInEditor {
            return entry;
        }
        match editor::choose(Which::Chosen, self.config.editor.as_deref(), found) {
            Chosen::Is(have) => entry.showing(Show::Value(have.editor.name().to_string())),
            Chosen::Absent(editor) => entry.showing(Show::Value(format!("{} not found", editor.name()))),
            Chosen::Nobody => entry,
        }
    }

    /// What the chosen editor's entry in a menu or a tip says here: the editor, its title ("Open in Zed", and "Open in Zed on
    /// devbox" for a project of another computer) and the line under it. None when no editor can be meant.
    pub(super) fn editor_door_words(&self) -> Option<(Editor, String, String)> {
        let editor = match editor::choose(Which::Chosen, self.config.editor.as_deref(), &editor::found()) {
            Chosen::Is(have) => have.editor,
            Chosen::Absent(editor) => editor,
            Chosen::Nobody => return None,
        };
        let machine = self.machine.as_deref();
        Some((editor, editor::door_title(editor, machine), editor::door_hint(editor, machine)))
    }

    /// A door of the palette: the file the card shows, or the project's folder.
    pub(super) fn open_in_editor_door(&mut self, which: Which, cx: &mut Context<Self>) {
        match self.editor_subject() {
            Some((path, line)) => self.open_in_editor(which, path, line, cx),
            None => cx.emit(WorkspaceEvent::Tell("There is no project folder to open".to_string())),
        }
    }

    /// Opens `path` (a file at `line`, or a folder when there is none) in the editor `which` means. A project of another computer
    /// is opened over ssh from that computer's entry in the config, and only from it. A computer that is not connected, an
    /// editor that is not there and a program that will not start are each said in one line; nothing here waits.
    pub(super) fn open_in_editor(&mut self, which: Which, path: PathBuf, line: Option<u32>, cx: &mut Context<Self>) {
        let there = match self.machine.as_deref() {
            None => None,
            Some(name) => match self.config.machines.iter().find(|known| known.name == name) {
                Some(machine) => Some(There { machine: machine.clone(), up: matches!(self.session.condition(), Condition::Up) }),
                None => {
                    cx.emit(WorkspaceEvent::Tell(format!("{name} is not in the list of computers")));
                    return;
                }
            },
        };
        let place = Place { path, line, there };
        if let Some(said) = editor::go(which, self.config.editor.as_deref(), &editor::found(), &place) {
            cx.emit(WorkspaceEvent::Tell(said));
        }
    }
}
