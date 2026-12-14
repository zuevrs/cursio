//! `Go to folder...` (b3545): Rex Beta's `pane.go_to_directory`, on Shift-Command-G while no find is open. The folders that a shell may be taken to are listed, and the one that is
//! picked is gone to by the shell itself: `cd` into it is typed on the shell's line and run, as a person would, so that the shell's own prompt, hooks and history see it and the
//! pane's folder follows (`OSC 7`). What is listed is the list of `Insert recent path...` (`recent_path_list`) with the files left out and without the folder that the pane is in already.
//! A pane that has a program in it (an agent, an editor) or shows a Thread is never given a line to run: the row is not listed there, the key is Find previous's, and a pick that
//! comes late says why.

use super::*;
use crate::recent_paths::seen::Seen;
use crate::recent_paths::{self, Sources as Looked};

/// What the list says when it has nothing in it.
fn nothing() -> String {
    tr!("No other folder yet").to_string()
}

/// What a window of another computer says: the folders that are remembered are this Mac's.
fn not_here() -> String {
    tr_f!("The folders to go to are {}'s: a window of another computer lists none.", crate::this_computer::in_a_sentence())
}

/// The line that takes the shell of a pane that runs `program` (`Terminal::program`; none for the login shell) into `folder`: `cd` with the name quoted for that shell
/// (`os_shell::typed_form_in`; the shell that a new pane starts with where `program` is no shell), without the line break that runs it. None when the name of the folder holds a control character, which nothing is typed for.
pub(super) fn cd_command(folder: &Path, program: Option<&[String]>) -> Option<String> {
    let form = crate::os_shell::typed_form_in(program);
    Some(form.enter(&form.quote(&folder.to_string_lossy())?))
}

impl Workspace {
    /// Whether the pane `id` is a shell that stands at its prompt and may be given a line: not a Thread, not a page of the browser or the start page, and no program (an agent, an
    /// editor, a pager) in front of the shell. A pane that is none of the shells' (its program is not known) is taken for a shell, as `put_on_line` takes it.
    pub(super) fn at_a_shell_prompt(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&id).is_some_and(|pane| !pane.shows_chat() && pane.browser.is_none() && !pane.page && pane.terminal.read(cx).process.as_deref().is_none_or(is_shell))
    }

    /// Whether Shift-Command-G, which is Find previous's, lists the folders in its place: this Mac's pane in front is a shell at its prompt and has no find open, and no change is looked at over
    /// the panes (its bar is a find too, and the shell is behind it). Where a find is open the key steps through it, and anywhere else it is what it was.
    pub(super) fn folders_in_place_of_find(&self, cx: &gpui_kit::App) -> bool {
        let Some(tab) = self.tabs.get(self.active) else { return false };
        !self.peek_takes_find()
            && !self.page_find_is_open()
            && !self.preview_find_is_open()
            && self.machine.is_none()
            && self.at_a_shell_prompt(tab.focused, cx)
            && self.panes.get(&tab.focused).is_some_and(|pane| pane.view.read(cx).find.is_none())
    }

    /// The list of folders to go to, in a palette of its own as the other lists are opened (one that is open is put away first).
    pub(super) fn open_folders_to_go_to(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(front) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        if !self.at_a_shell_prompt(front, cx) {
            self.say_here(tr!("Go to folder types a cd, so it needs a shell at its prompt: this pane has a program in it").to_string(), true, cx);
            return;
        }
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let (entries, nothing) = self.folder_entries(cx);
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::folders_to_go_to(entries, nothing, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// The rows of the list, newest first, and the sentence for an empty one: the folders of the panes of the tab in front (the pane that has the keyboard before the rest), then the
    /// folders that the last commands ran in or named (`recent_paths::recent`), each folder that is there, and not the one that the pane in front is in. A window of another computer
    /// has none: what the record holds is this Mac's.
    fn folder_entries(&self, cx: &gpui_kit::App) -> (Vec<Entry>, String) {
        if self.machine.is_some() {
            return (Vec::new(), not_here());
        }
        let here = self.focused_pane().and_then(|pane| pane.terminal.read(cx).cwd.clone());
        let panes = self.pane_folders(cx);
        let runs = self.history.own().runs();
        let home = crate::procinfo::home();
        let sources = Looked { panes: &panes, runs: runs.as_slice(), home: home.as_deref() };
        // The disk is asked once, together, away from this thread (`recent_paths::seen`): a mount that does not answer must not hold the opening of the list.
        let seen = Seen::of(&self.seen_notes, recent_paths::candidates(&sources));
        let found = recent_paths::recent(&sources, &|path: &Path| seen.exists(path));
        let entries = found
            .iter()
            .filter(|path| seen.is_dir(path) && Some(path.as_path()) != here.as_deref())
            .map(|path| Entry::folder_to_go_to(path, &recent_paths::shown_folder(path, home.as_deref())))
            .collect();
        (entries, nothing())
    }

    /// `Go to folder in new tab...`: the folders that a typed path names, in a palette of its own as the other lists are opened (one that is open is put away first). It needs no shell and no pane:
    /// what a person picks is a place to open a tab in, and the disk it reads is this Mac's, so a window of another computer lists none.
    pub(super) fn open_folders_by_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let (entries, nothing) = self.folders_by_path_entries(cx);
        let theme = self.theme;
        let home = crate::procinfo::home();
        let palette = cx.new(|cx| Palette::folders_by_path(entries, nothing, theme, window, cx).browsing_folders(home));
        self.show_palette(palette, window, cx);
    }

    /// A folder of that list was picked or named: a new tab opens in it, as Open Folder... opens one, but the folder is not made a project: a path is a place to go to, and the projects are
    /// the folders that were opened to work in. A folder that is not there, is not one or cannot be read says so in one line and opens nothing.
    pub(super) fn open_folder_in_new_tab(&mut self, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        if let Some(trouble) = super::project_follow::folder_trouble(&folder) {
            let home = crate::procinfo::home();
            cx.emit(WorkspaceEvent::Tell(format!("{} {trouble}.", projects::shown(&folder, home.as_deref()))));
            return;
        }
        self.open_tab(Some(folder), None, window, cx);
    }

    /// A folder of the list was picked: `cd` into it is typed on the line of the pane that has the keyboard, in place of what was there, and run; the keyboard goes back to the pane.
    /// The pane is looked at again here, for it may have gone into a program since the list was opened, and a line typed into a program is typed into its box.
    pub(super) fn go_to_folder(&mut self, folder: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some(front) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        if !self.at_a_shell_prompt(front, cx) {
            self.say_here(tr!("Go to folder types a cd, so it needs a shell at its prompt: this pane has a program in it").to_string(), true, cx);
            return;
        }
        let program = self.panes.get(&front).and_then(|pane| pane.terminal.read(cx).program.clone());
        let Some(line) = cd_command(folder, program.as_deref()) else {
            self.say_here(tr!(crate::view::NOT_TYPED).to_string(), true, cx);
            return;
        };
        self.put_on_line(&line, true, cx);
        self.focus_current(window, cx);
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::*;

    #[cfg(unix)]
    #[test]
    fn the_line_is_a_cd_into_the_folder_quoted_for_the_shell_and_none_for_a_name_with_a_control_character() {
        assert_eq!(cd_command(Path::new("/p/app"), None).as_deref(), Some("cd /p/app"));
        assert_eq!(cd_command(Path::new("/p/my app"), None).as_deref(), Some("cd '/p/my app'"));
        assert_eq!(cd_command(Path::new("/p/it's"), None).as_deref(), Some("cd '/p/it'\\''s'"));
        assert_eq!(cd_command(Path::new("/p/two\nlines"), None), None, "a line break would end the line: nothing is typed for it");
    }
}
