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

    /// Whether the palette has this door: there is something to open, and an editor to open it in (for the chosen one that is
    /// the config's, or what Auto takes when the config names none or names one that is not installed).
    pub(super) fn editor_door_listed(&self, which: Which, found: &[editor::Found]) -> bool {
        self.editor_subject().is_some() && editor::listed(which, self.editor_ask(), found)
    }

    /// The row of a door in the palette. Its title says where it opens when that is another computer, and the one for the
    /// chosen editor says which editor that is.
    pub(super) fn editor_command_entry(&self, command: Command, entry: Entry, found: &[editor::Found]) -> Entry {
        let title = match self.machine.as_deref() {
            Some(machine) => tr_f!("{title} on {machine}", title = entry.title, machine = machine),
            None => entry.title.clone(),
        };
        let entry = Entry { title, ..entry };
        if command != Command::OpenInEditor {
            return entry;
        }
        let subject = self.editor_subject();
        self.chosen_editor_shown(entry, found, subject.as_ref().map(|(path, _)| path.as_path()))
    }

    /// The row of a door that has no editor of its own, with the name of the editor it opens in at its right (`Zed`): for the file at `path` when there is one, whose kind may have an
    /// editor of its own (`[editor_kinds]`). A named editor that is gone is Auto's now, so the row never says `not found`: `Absent` is only for a door that names its editor.
    pub(super) fn chosen_editor_shown(&self, entry: Entry, found: &[editor::Found], path: Option<&Path>) -> Entry {
        match editor::choose(Which::Chosen, self.editor_ask_for(path), found) {
            Chosen::Is(have) => entry.showing(Show::Value(have.editor.name().to_string())),
            Chosen::Absent(_) | Chosen::Nobody => entry,
        }
    }

    /// What the chosen editor's entry in a menu or a tip says here, for the file at `path` (the editor of its kind, where the config names one): the editor, its title ("Open in Zed", and
    /// "Open in Zed on devbox" for a project of another computer) and the line under it. None when no editor can be meant.
    pub(super) fn editor_door_words(&self, path: Option<&Path>) -> Option<(Editor, String, String)> {
        let editor = match editor::choose(Which::Chosen, self.editor_ask_for(path), &editor::found()) {
            Chosen::Is(have) => have.editor,
            Chosen::Absent(_) | Chosen::Nobody => return None,
        };
        let machine = self.machine.as_deref();
        Some((editor, editor::door_title(editor, machine), editor::door_hint(editor, machine)))
    }

    /// A door of the palette: the file the card shows, or the project's folder.
    pub(super) fn open_in_editor_door(&mut self, which: Which, cx: &mut Context<Self>) {
        match self.editor_subject() {
            Some((path, line)) => self.open_in_editor(which, path, line, cx),
            None => cx.emit(WorkspaceEvent::Tell(tr!("There is no project folder to open").to_string())),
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
                    cx.emit(WorkspaceEvent::Tell(tr_f!("{name} is not in the list of computers", name = name)));
                    return;
                }
            },
        };
        let project = if there.is_none() { self.editor_project_of(&path) } else { None };
        let place = Place { path, line, there, project };
        match editor::started(which, self.editor_ask_for(Some(&place.path)), &editor::found(), &place) {
            Ok(editor) => self.remember_editor(editor, cx),
            Err(said) => cx.emit(WorkspaceEvent::Tell(said)),
        }
    }

    /// The folder of the project that the file at `path` is in, as the window knows it: the folder the Files card shows, else the project of the file that the card is
    /// reading. None when neither holds the file or the folder is no project (`editor::is_a_project`: the home folder is none), and the file is then opened alone, as it was. A JetBrains editor is
    /// told it before the file (`editor::launch_args`).
    fn editor_project_of(&self, path: &Path) -> Option<PathBuf> {
        let home = crate::os_paths::home_dir();
        let tree = self.files.tree.as_ref().map(|tree| tree.root());
        tree.into_iter().chain(self.preview_project_root()).find(|folder| path.starts_with(folder) && editor::is_a_project(folder, &home)).map(Path::to_path_buf)
    }

    /// What decides which editor "the chosen one" is: the config's word, the editor a door started last, and the editor that `$VISUAL` or `$EDITOR`
    /// names (`editor::auto`).
    pub(super) fn editor_ask(&self) -> editor::Ask<'_> {
        self.editor_ask_for(None)
    }

    /// `editor_ask` for the file at `path`: its kind (`editor::FileKind`) and the config's `[editor_kinds]` go with it, so that a file whose kind has an editor of its own opens there
    /// and every other file, a folder and a door that opens no file (`None`) go to the one editor.
    pub(super) fn editor_ask_for(&self, path: Option<&Path>) -> editor::Ask<'_> {
        let env = match editor::environment() {
            editor::Environment::Is(editor, name) => Some((editor, name)),
            _ => None,
        };
        editor::Ask { word: self.config.editor.as_deref(), last: self.last_editor, env, kind: path.and_then(editor::FileKind::of), kinds: Some(&self.config.editor_kinds) }
    }

    /// The editor that a door started last: what Auto takes first, and what the settings say it is.
    pub(crate) fn last_editor(&self) -> Option<Editor> {
        self.last_editor
    }

    /// A door started `editor`. Auto goes by it from now on, and so does the next start of Cursio (`State::last_editor`; never the config).
    fn remember_editor(&mut self, editor: Editor, cx: &mut Context<Self>) {
        if self.last_editor != Some(editor) {
            self.last_editor = Some(editor);
            self.touch(cx);
        }
    }

    /// Whether the palette has `Open scrollback in editor`: the pane `pane` is a Terminal (a Thread's words are not a screen's history), and
    /// the editor is installed or named, as for the other doors.
    pub(super) fn scrollback_door_listed(&self, pane: PaneId, found: &[editor::Found]) -> bool {
        self.panes.get(&pane).is_some_and(|pane| !pane.shows_chat()) && editor::listed(Which::Chosen, self.editor_ask(), found)
    }

    /// `Open scrollback in editor` as the palette runs it: the editors this Mac has, the temporary folder.
    pub(super) fn open_scrollback_door(&mut self, cx: &mut Context<Self>) {
        self.open_scrollback_in_editor(&editor::found(), &scrollback_folder(), cx);
    }

    /// What the Terminal in front shows, with what has scrolled off above it, as text in a file of `folder`, opened in the chosen editor at
    /// its last line, where the newest output is. The editor is this Mac's whatever computer the pane is on: the text is held here, and
    /// the file is too (so this does not go through `open_in_editor`, which would ask that computer for the path). Nothing waits; what
    /// cannot be done is said in one line, and so is a pane that is on a program's own screen, whose file is that screen only
    /// (`OWN_SCREEN_NOTE`).
    pub(super) fn open_scrollback_in_editor(&mut self, found: &[editor::Found], folder: &Path, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        let Some(pane) = self.panes.get(&id) else { return };
        let said = if pane.shows_chat() {
            Some(tr!("A Thread has no screen to take the scrollback of; a Terminal has").to_string())
        } else {
            let (text, own_screen) = {
                let terminal = pane.terminal.read(cx);
                (terminal.tail_text(usize::MAX), terminal.term.lock().mode().contains(alacritty_terminal::term::TermMode::ALT_SCREEN))
            };
            match scrollback_place(folder, id, &text) {
                // A program that has the whole screen (an editor, an agent's own interface) has no scrollback: the file is its screen, and
                // the shell's history is kept behind it where only the program's end brings it back. Said once the editor is asked, so
                // that the person does not look in the file for what the program never printed there.
                Ok(Some(place)) => editor::go(Which::Chosen, self.editor_ask(), found, &place).or_else(|| own_screen.then(|| tr!(OWN_SCREEN_NOTE).to_string())),
                Ok(None) => Some(tr!("There is nothing in this pane to open yet").to_string()),
                Err(error) => Some(tr_f!("The scrollback could not be written: {why}", why = crate::io_words::why(&error))),
            }
        };
        if let Some(said) = said {
            cx.emit(WorkspaceEvent::Tell(said));
        }
    }
}

/// What is said when the file of a pane that has a program's own screen is opened (b323): the file is that screen and no more. It is
/// told on the window's line, which is one line cut at its end (about 100 characters at 1000 points: a first wording of 124 lost its last
/// words), so it stays short: `scrollback_alt_tests` pins its length.
pub(super) const OWN_SCREEN_NOTE: &str = tr_const!("A program has the whole screen: the file holds what it shows, not the scrollback");

/// The folder that the files of scrollback are in: one of Cursio's own in the temporary folder of this person. A macOS clears that folder in
/// time and a Windows does not by itself, so each file that is written in it holds it to a cap (`scrollback_place`).
pub(super) fn scrollback_folder() -> PathBuf {
    std::env::temp_dir().join("cursio-scrollback")
}

/// The file of the scrollback of the pane `pane`: one for each pane of this run of Cursio, so that two windows do not write over each
/// other's, and the same name each time so that an editor that has it open reads the new one.
pub(super) fn scrollback_file(folder: &Path, pane: PaneId) -> PathBuf {
    folder.join(format!("scrollback-{}-{pane}.txt", std::process::id()))
}

/// The scrollback of a pane written as text under `folder` (made for the person alone, as the file is), and what the editor is asked to
/// open: that file at its last line. Nothing when there is no text to open. The folder is held to `kept_pictures::MOST_TEMP_BYTES`.
pub(super) fn scrollback_place(folder: &Path, pane: PaneId, text: &str) -> std::io::Result<Option<Place>> {
    scrollback_place_within(folder, pane, text, crate::kept_pictures::MOST_TEMP_BYTES)
}

/// `scrollback_place` with the weight that the folder may have. Each run of Cursio writes files of its own name (`scrollback_file`), so the files of the runs
/// that were over would stay for good where nothing clears the folder: the one that was written longest ago goes once the folder weighs more than `most`.
pub(super) fn scrollback_place_within(folder: &Path, pane: PaneId, text: &str, most: u64) -> std::io::Result<Option<Place>> {
    if text.is_empty() {
        return Ok(None);
    }
    // A folder that someone else made first (the temporary folder is `/tmp`, anyone's, where `TMPDIR` says so) is not written in: the file
    // that is put in it is put through a link that they left under its name, and the text of a terminal is what is in it.
    crate::atomic_file::private_folder(folder)?;
    let path = scrollback_file(folder, pane);
    crate::atomic_file::write(&path, text.as_bytes(), crate::atomic_file::PRIVATE)?;
    crate::kept_pictures::held_to(&path, folder, most);
    Ok(Some(Place { path, line: u32::try_from(text.lines().count()).ok(), there: None, project: None }))
}
