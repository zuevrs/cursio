//! The row `Import theme` of the Appearance page (b3521: Rex Beta's `Import Theme`, a title, the line «Import a Ghostty or iTerm theme file» and one button). The button opens the system's file
//! panel for ANY file, because a theme has no name or extension that all of them share (a Ghostty theme has none, an iTerm one ends in `.itermcolors`). What is chosen is read by
//! `import::theme_file` for its colours alone, written into the folder of looks, and worn at once, as a look chosen from the list of looks is; a file that is no theme is said on the page and
//! changes nothing. The row stands in the card `Import`, before `Import from another terminal`, which brings the settings of a whole terminal along and not a look.
//!
//! The press only asks for the panel (`choose_theme_file`) and what the panel answers is `theme_file_chosen`, so that a test gives it the file without a panel.

use super::*;
use std::path::Path;

/// What the row says under its title.
pub(super) const ABOUT: &str = tr_const!("A Ghostty or iTerm theme file, from any folder; its background says whether it stands under Light Mode or Dark Mode");

/// What the search finds the row by, besides its title: the formats, the words for a look, and what a person who has a file says.
pub(super) const WORDS: &str = "import theme file ghostty iterm itermcolors colour colours color colors scheme look palette custom add load bring download";

impl SettingsView {
    /// The row: one button, `Import…` (`import-theme`), that asks for the file panel.
    pub(super) fn theme_import_item(&self, cx: &mut Context<Self>) -> Item {
        let button = named(
            widgets::button("import-theme", tr!("Import\u{2026}"), Kind::Secondary, self.theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.choose_theme_file(cx))),
            || "import-theme".to_string(),
        );
        self.row(tr!("Import theme"), tr!(ABOUT), WORDS, button)
    }

    /// The file panel, for one file of any name: what it answers is `theme_file_chosen`. A panel that is closed with no file changes nothing.
    pub(super) fn choose_theme_file(&mut self, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr!("Import").into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| this.theme_file_chosen(&path, cx));
            }
        })
        .detach();
    }

    /// A file was chosen: it is read as a theme and kept in the folder of looks, the folder is read again so that the look is in the list now and not when the listening to the folder hears
    /// it, and the look is picked as the window's own (written in the config, as a choice in the list is). A file that gives no look says why on the page, and nothing is written or picked.
    pub(super) fn theme_file_chosen(&mut self, path: &Path, cx: &mut Context<Self>) {
        let dir = crate::import::schemes_dir();
        match crate::import::theme_file::bring(path, &dir) {
            Ok(look) => {
                for problem in crate::theme::custom::reload(&dir) {
                    eprintln!("cursio: a look in the folder of looks: {problem}");
                }
                self.pick(Pick::Theme(ThemeChoice::from_word(&look.id)), cx);
            }
            Err(why) => self.fail(tr_f!("Couldn\u{2019}t import a theme: {why}", why = why), cx),
        }
    }
}
