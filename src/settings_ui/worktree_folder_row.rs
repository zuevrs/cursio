//! The row of the folder where the Worktrees of the Tasks are made (the key `worktree_dir`, which had no row and was a line of the file to write by hand). It
//! stands in the rows of Worktrees under the one that says how a new Task starts: the place as it is now, in one line under the title, `Choose folder…` (the
//! system's picker for a folder, which a script answers with `answer_paths`) and, while the file names a folder, `Reset`, which takes the key out so that a
//! Task goes next to its project again, as it always did. What a folder means (`<folder>/<project>/<task>`, a whole path or one that begins with `~/`) is
//! `worktree::resolve_dir` and `worktree::holder`'s: the line is made from the first, so that what the page says is what the next Task does.

use super::*;
use std::path::Path;

/// The title of the row, and the words that find it.
pub(super) const FOLDER_TITLE: &str = tr_const!("Worktree folder");
pub(super) const FOLDER_WORDS: &str = "worktree worktrees folder directory place where tasks made new task put path choose location reset default next to project";

/// What stands under the row's title: where the Worktree of a new Task is made. The row, the search's table and the line a script reads say it with this one
/// function. The home folder is written `~`. A folder that is no whole path (a `worktree_dir` that was written by hand and begins with neither `/` nor `~/`) is
/// said so, as the Thread says it when it cannot make the Worktree for that reason.
pub(super) fn folder_about(setting: Option<&str>, home: Option<&Path>) -> String {
    let Some(text) = setting.map(str::trim).filter(|text| !text.is_empty()) else {
        return tr!("Next to each project, in <project>-worktrees").to_string();
    };
    match crate::worktree::resolve_dir(text, home) {
        Ok(dir) => tr_f!("In {folder}, one folder for each project", folder = crate::worktree::shown(&dir, home)),
        Err(_) => tr_f!("{folder} is not a whole path: choose a folder", folder = text),
    }
}

impl SettingsView {
    /// Whether the file names a folder for the Worktrees (a key of only spaces names none).
    fn worktree_folder_set(&self) -> bool {
        self.config.worktree_dir.as_deref().is_some_and(|text| !text.trim().is_empty())
    }

    /// What the row says under its title, from the config that is shown.
    pub(super) fn worktree_folder_about(&self) -> String {
        folder_about(self.config.worktree_dir.as_deref(), roots::home().as_deref())
    }

    /// The row: the place of the Worktrees, and the buttons that choose it and take the choice back.
    pub(super) fn worktree_folder_row(&self, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let choose = named(
            widgets::button("worktree-folder-choose", tr!("Choose folder\u{2026}"), Kind::Secondary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.choose_worktree_folder(cx))),
            || "worktree-folder-choose".to_string(),
        );
        let reset = self.worktree_folder_set().then(|| {
            named(
                widgets::button("worktree-folder-reset", tr!("Reset"), Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pick(Pick::WorktreeDir(String::new()), cx))),
                || "worktree-folder-reset".to_string(),
            )
        });
        let control = div().flex().items_center().gap(px(controls::SM)).child(choose).children(reset);
        drawn(self.row_told(tr!(FOLDER_TITLE), Some((SharedString::from(self.worktree_folder_about()), theme.text_dim)), FOLDER_WORDS, control))
    }

    /// `Choose folder…`: the system's picker for a folder (a script answers it with `answer_paths`).
    fn choose_worktree_folder(&mut self, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(tr!("Choose").into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| this.worktree_folder_chosen(&path, cx));
            }
        })
        .detach();
    }

    /// What the picker answered: it is written as the key `worktree_dir`, whole, and the row says the new place when the file is read back.
    pub(super) fn worktree_folder_chosen(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.pick(Pick::WorktreeDir(path.to_string_lossy().to_string()), cx);
    }

    /// The line a script reads for the row: the folder as the file says it, or that the Worktrees go next to the project.
    pub(super) fn worktree_folder_describe(&self) -> String {
        match self.config.worktree_dir.as_deref().map(str::trim).filter(|text| !text.is_empty()) {
            Some(text) => format!("  worktrees: folder {text}\n"),
            None => "  worktrees: folder next to each project\n".to_string(),
        }
    }
}
