//! The row `Import theme` of the Appearance page (b3521: Rex Beta's `Import Theme`, a title, the line «Import a Ghostty or iTerm theme file» and one button). The button opens the system's file
//! panel for ANY file, because a theme has no name or extension that all of them share (a Ghostty theme has none, an iTerm one ends in `.itermcolors`, a VS Code one is `.json` or `.jsonc`).
//! What is chosen is read by `import::theme_file` for its colours alone. A Ghostty or iTerm file is written into the folder of looks and worn at once, as a look chosen from the list of looks is;
//! a VS Code theme is not: its colours are mapped to a look and shown in the sheet that edits a colour scheme with a report of what the file had that a look has no place for, the window wears
//! them while the sheet is open, and nothing is written until the person saves the look there (`SettingsEvent::ReviewLook`). A file that is no theme is said on the page and changes nothing. The row
//! stands in the card `Import`, before `Import settings`, which brings the settings of a whole terminal along and not a look (its dialog is `Import from another terminal`).
//!
//! A file that says it is a Thread theme (scenes and pictures shared as one file, `thread_theme`) is not read for colours: it goes to a sheet that shows what it holds and what is not in it before
//! anything is added (`thread_theme_sheet.rs`). The palette's `Import theme file…` (`workspace/theme_file_import.rs`) tells such a file the same way and brings it to the same sheet.
//!
//! The press only asks for the panel (`choose_theme_file`) and what the panel answers is `theme_file_chosen`, so that a test gives it the file without a panel.

use super::*;
use std::path::Path;

/// What the row says under its title.
pub(super) const ABOUT: &str = tr_const!("A Ghostty, iTerm, VS Code or Thread theme file; colors go under Light or Dark");

/// What the search finds the row by, besides its title: the formats, the words for a look, and what a person who has a file says.
pub(super) const WORDS: &str =
    "import theme file ghostty iterm itermcolors vscode vs code json jsonc colour colours color colors scheme look palette custom add load bring download thread scene scenes picture pictures cursio-theme share shared";

impl SettingsView {
    /// The row: one button, `Import…` (`import-theme`), that asks for the file panel.
    pub(super) fn theme_import_item(&self, cx: &mut Context<Self>) -> Item {
        let button = named(
            widgets::button("import-theme", tr!("Import\u{2026}"), Kind::Secondary, self.theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.choose_theme_file(cx))),
            || "import-theme".to_string(),
        );
        self.row(tr!("Import theme"), tr!(ABOUT), WORDS, button)
    }

    /// The file panel, for one file of any name: what it answers is `theme_file_chosen`. A panel that is closed with no file changes nothing, and an answer that comes for a press that is no
    /// longer the last (the panel was asked for again, or the page was left and came back, `import_asked`) is not taken up: only the file that the last press asked for is read.
    pub(super) fn choose_theme_file(&mut self, cx: &mut Context<Self>) {
        self.import_asked += 1;
        let asked_at = self.import_asked;
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr!("Import").into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| {
                    if this.import_asked == asked_at {
                        this.theme_file_chosen(&path, cx);
                    }
                });
            }
        })
        .detach();
    }

    /// A file was chosen: it is read as a theme. A file that says it is a Thread theme is shown in its own sheet and nothing is written until the person says `Add`. A Ghostty or iTerm file is kept in the folder of looks, the folder is read again so that the look is in the list now and not when the listening to the
    /// folder hears it, and the look is picked as the window's own (written in the config, as a choice in the list is). A VS Code theme is handed to the window to be looked at first
    /// (`SettingsEvent::ReviewLook`) and nothing is written or picked here. A file that gives no look says why on the page, and nothing is written or picked.
    pub(super) fn theme_file_chosen(&mut self, path: &Path, cx: &mut Context<Self>) {
        use crate::import::theme_file::{self, Chosen};
        // A file that says it is a Thread theme (scenes and pictures, shared as one file) has no colours to read: it is looked at in a sheet of its own, and what is not in it is said before it is added.
        if crate::thread_theme::import::claims(path) {
            self.thread_theme_offer(path, cx);
            return;
        }
        let dir = crate::import::schemes_dir();
        match theme_file::choose(path) {
            Ok(Chosen::Review(reading)) => {
                // A file that was refused before is not what this one is: the line that said so is taken away, as a pick of a look takes it away. A window that cannot take the
                // review (its sheet is open already) says so after this, in its own words.
                self.problem = None;
                cx.notify();
                cx.emit(SettingsEvent::ReviewLook(Box::new(reading)));
            }
            Ok(Chosen::Look(look)) => match theme_file::keep(&dir, &look) {
                Ok(_) => {
                    for problem in crate::theme::custom::reload(&dir) {
                        eprintln!("cursio: a look in the folder of looks: {problem}");
                    }
                    self.pick(Pick::Theme(ThemeChoice::from_word(&look.id)), cx);
                }
                Err(why) => self.fail(tr_f!("Couldn\u{2019}t import a theme: {why}", why = why), cx),
            },
            Err(why) => self.fail(tr_f!("Couldn\u{2019}t import a theme: {why}", why = why), cx),
        }
    }
}
