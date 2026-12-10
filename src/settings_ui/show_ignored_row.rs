//! The switch "Show ignored files" of the Projects page (`show_ignored_files`, pack_wv_set_links item 8): whether the Files panel lists what git leaves out
//! (`node_modules`, `target`, build output, anything a `.gitignore` names), in a quieter ink. It is on until the file says it is off. The row stands right after the
//! Editor row, which is the other row of the Files panel. What the key does to the tree is `files::Tree::set_show_ignored` and `disk::list_with`; the window applies it at once
//! (`workspace/settings.rs`, `files_panel.rs`).

use super::*;

/// The title of the row, what stands under it and the words that find it besides.
pub(super) const IGNORED_TITLE: &str = tr_const!("Show ignored files");
pub(super) const IGNORED_ABOUT: &str = tr_const!("The Files panel also lists what git ignores: node_modules, target");
pub(super) const IGNORED_WORDS: &str = "ignored files git gitignore ignore node modules target build output hidden files panel folders show list";

impl SettingsView {
    /// The switch's row.
    pub(super) fn show_ignored_row(&self, cx: &mut Context<Self>) -> Item {
        let on = self.switch("settings-show-ignored-files", self.config.show_ignored_files, Pick::ShowIgnoredFiles, cx);
        calm::calmed(self.row(tr!(IGNORED_TITLE), tr!(IGNORED_ABOUT), IGNORED_WORDS, on))
    }

    /// The row as the search reads it, in the order of `project_items`.
    pub(super) fn show_ignored_searchable(&self) -> (&'static str, String, &'static str, Option<&'static str>) {
        (tr!(IGNORED_TITLE), tr!(IGNORED_ABOUT).to_string(), IGNORED_WORDS, Some(roots::MORE_ID))
    }

    /// The line a script reads: whether the Files panel lists what git leaves out.
    pub(super) fn show_ignored_describe(&self) -> String {
        format!("  files: show ignored {}\n", if self.config.show_ignored_files { "on" } else { "off" })
    }
}
