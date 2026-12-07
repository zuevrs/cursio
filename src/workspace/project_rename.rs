//! `Rename project...` (b5106; Rex Beta's palette renames a session where ours had the field `Name` of Settings' `Your projects` only, and a session there is a project here): the palette asks for
//! a name for the project the tab in front is in, with the name it is drawn by in the line.
//!
//! The answer is the pick that the field makes (`Pick::ProjectName`, handed on as `WorkspaceEvent::Setting`), under the table the file already has for the project, so the file, a Settings page that is
//! open and every place that draws the project follow as they do for a press there, and no second place keeps a name. A name that is left empty takes the key out, and the project is called by its
//! folder's name again, as the page's `Use the folder's name` does; a name the page refuses (too long, or of more than one line) is asked again with what is wrong said where the question was, and
//! nothing is written. The logo is the page's: this question never touches it.

use super::*;
use crate::palette::{Ask, Palette};
use crate::settings_ui::your_projects::name_fault;

/// Which question an answer of the palette is for.
pub(super) const PROJECT_NAME: &str = "project-name";

impl Workspace {
    /// The folder of the project the tab in front is in, if it is in one.
    fn project_in_front(&self) -> Option<PathBuf> {
        self.tabs.get(self.active).and_then(|tab| self.tab_group(tab)).map(Path::to_path_buf)
    }

    /// The question for the project at `root`, with `preset` already in the line and `hint` under it. The folder goes with the question and comes back with the answer, so the answer is for the project that was asked about.
    fn ask_about_project(&mut self, root: &Path, preset: String, hint: String, window: &mut Window, cx: &mut Context<Self>) {
        let ask = Ask { what: PROJECT_NAME, state: root.to_string_lossy().into_owned(), hint, preset };
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::asking(ask, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// `Rename project...`: the name the project is drawn by (its logo is not part of it) is in the line, which is the folder's name where none was given. A tab that is in no project has none to rename.
    pub(super) fn ask_project_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.project_in_front() else {
            self.say_here(tr!("This tab is not in a project: there is nothing to rename").to_string(), false, cx);
            return;
        };
        let hint = tr!("Type a name for this project, or nothing to use the folder's name. Enter sets it, Esc leaves.").to_string();
        let preset = self.config.project_name(&root);
        self.ask_about_project(&root, preset, hint, window, cx);
    }

    /// An answer of the palette that was this file's question: whether it was. The folder is the one the question was asked about.
    pub(super) fn project_rename_answered(&mut self, what: &str, state: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if what != PROJECT_NAME {
            return false;
        }
        let root = PathBuf::from(state);
        let name = text.trim();
        if let Some(why) = name_fault(name) {
            let hint = tr_f!("{why}. Type it again, or press Esc to leave.", why = why);
            self.ask_about_project(&root, name.to_string(), hint, window, cx);
            return true;
        }
        let given = self.config.project_about(&root).name.is_some();
        if name.is_empty() {
            // Nothing typed is the folder's name again; for a project that was never given one there is no key to take out.
            if given {
                let key = self.project_table_key(&root);
                cx.emit(WorkspaceEvent::Setting(Pick::ProjectName(key, None)));
            }
            self.notice(tr!("Project is called by its folder's name"), false, cx);
        } else if name != self.config.project_name(&root) {
            // The name it already has is what stands in the line to begin with, so an answer that is that name is no change, and a project that was never given one is not given its folder's name as one.
            let key = self.project_table_key(&root);
            cx.emit(WorkspaceEvent::Setting(Pick::ProjectName(key, Some(name.to_string()))));
            self.notice(tr_f!("Project is now called {name}", name = name), false, cx);
        }
        true
    }

    /// The folder as the config writes the table of the project: the table that is there already, as the file spells it, else the folder itself, so that a project is never given a second table.
    fn project_table_key(&self, root: &Path) -> String {
        self.config.project_table_key(root).map_or_else(|| root.to_string_lossy().into_owned(), str::to_string)
    }
}
