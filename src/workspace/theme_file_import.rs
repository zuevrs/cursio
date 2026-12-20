//! `Import theme file...`, a line of the palette (b5145, Rex Beta's `Import Theme File...`): ONE theme file, picked by hand. The system's file panel opens for a file of any name (a Ghostty theme has none and an
//! iTerm one ends in `.itermcolors`, so the panel cannot ask for a kind), and what it answers is told apart by what is written in it, as the `Import...` button of the Appearance page tells it
//! (`settings_ui/theme_import.rs`):
//! - a file that says it is a Thread theme (scenes and pictures shared as one file, `thread_theme`) has no colours to read: it is handed to the settings, which open on Appearance with the sheet that says what
//!   the file holds, and what is not in it, before anything is added (`settings_ui/thread_theme_sheet.rs`); nothing is read, kept or worn here;
//! - a theme of VS Code is handed to the shell with its colours mapped, to be looked at in the sheet over the window before anything is kept (`Shell::open_theme_review`); nothing is kept or worn here either;
//! - any other file is read for its colours alone (a Ghostty theme or an iTerm one), kept in the folder of looks and worn at once: the same reader, the same folder, the same pick of the look, so there is one way
//!   to take a file in and no second store.
//!
//! The file is looked at away from the window's thread, and is never changed. A file that is no theme says why in one line that stays until it is put away, and changes nothing. The dialog that brings the
//! settings and the colours of a whole other terminal along is the line `Import from another terminal...`.

use super::*;
use crate::import::SchemeFile;
use crate::import::theme_file::{self, Chosen};

/// What a chosen file is for, known once the start of it has been looked at.
enum Routed {
    /// The file says it is a Thread theme: it is for the sheet of the settings, which looks at all of it and writes nothing until the person says `Add`.
    ThreadTheme(PathBuf),
    /// A theme of VS Code, its colours mapped and nothing written: it is for the sheet that the person looks at it in.
    Review(Box<crate::import::vscode::Reading>),
    /// A Ghostty or an iTerm file, read for its colours and kept as a look, or the words that say why it is not.
    Look(Result<SchemeFile, String>),
}

/// What the file at `path` is for: a file that says it is a Thread theme is only claimed here (the sheet that looks at it is the settings'), a theme of VS Code is read and not written, and any other file is
/// read for its colours and kept in `dir`.
fn route(path: PathBuf, dir: &Path) -> Routed {
    if crate::thread_theme::import::claims(&path) {
        return Routed::ThreadTheme(path);
    }
    match theme_file::choose(&path) {
        Ok(Chosen::Review(reading)) => Routed::Review(Box::new(reading)),
        Ok(Chosen::Look(look)) => Routed::Look(theme_file::keep(dir, &look).map(|_| look)),
        Err(why) => Routed::Look(Err(why)),
    }
}

impl Workspace {
    /// `Import theme file...`: the system's panel for one file, and what it answers goes to `theme_file_chosen`. A panel that is closed with no file changes nothing.
    pub(super) fn import_theme_file(&mut self, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr!("Import").into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| this.theme_file_chosen(path, cx));
            }
        })
        .detach();
    }

    /// A file was chosen: the one place that the answer of the panel goes to, and where the tests of the window and a script's `answer_paths` come. What it is for is decided, and a file that is a look is read and
    /// kept, away from the window's thread.
    pub(super) fn theme_file_chosen(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        // The folder of looks is asked for here, on the window's own thread: a test that has a folder of its own says it for that thread alone.
        let dir = crate::import::schemes_dir();
        cx.spawn(async move |this, cx| {
            let kept_in = dir.clone();
            let routed = cx.background_executor().spawn(async move { route(path, &kept_in) }).await;
            let _ = this.update(cx, |this, cx| this.theme_file_routed(routed, &dir, cx));
        })
        .detach();
    }

    /// The file was looked at: a Thread theme goes to the settings, which look at all of it in their sheet, a theme of VS Code goes to the sheet that shows its colours, and a file that was read for its colours
    /// goes on as `theme_file_brought` says.
    fn theme_file_routed(&mut self, routed: Routed, dir: &Path, cx: &mut Context<Self>) {
        match routed {
            Routed::ThreadTheme(path) => cx.emit(WorkspaceEvent::ThreadThemeFile(path)),
            Routed::Review(reading) => cx.emit(WorkspaceEvent::ReviewLook(reading)),
            Routed::Look(brought) => self.theme_file_brought(brought, dir, cx),
        }
    }

    /// The file was read and kept, or was not: the folder is read again so that the look is in the list now and not when the listening to the folder hears it, and the look is picked as the window's own (written
    /// in the config, as a choice in the list of looks is). A file that gives no look says why, and nothing is written or picked.
    fn theme_file_brought(&mut self, brought: Result<SchemeFile, String>, dir: &Path, cx: &mut Context<Self>) {
        match brought {
            Ok(look) => {
                for problem in crate::theme::custom::reload(dir) {
                    eprintln!("cursio: a look in the folder of looks: {problem}");
                }
                cx.emit(WorkspaceEvent::Setting(Pick::Theme(crate::config::ThemeChoice::from_word(&look.id))));
                self.notice(tr_f!("Imported the theme {name}", name = look.name), false, cx);
            }
            Err(why) => self.notice_error(tr_f!("Couldn\u{2019}t import a theme: {why}", why = why), cx),
        }
    }
}
