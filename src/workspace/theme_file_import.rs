//! `Import theme file...`, a line of the palette (b5145, Rex Beta's `Import Theme File...`): ONE theme file, picked by hand. The system's file panel opens for a file of any name (a Ghostty theme has none and an
//! iTerm one ends in `.itermcolors`, so the panel cannot ask for a kind), and what it answers is read for its colours alone, kept in the folder of looks and worn at once, as the `Import...` button of the
//! Appearance page does it (`settings_ui/theme_import.rs`): the same reader, the same folder, the same pick of the look, so there is one way to take a file in and no second store. The file is read away from
//! the window's thread. A file that is no theme says why in one line that stays until it is put away, and changes nothing. The dialog that brings the settings and the colours of a whole other terminal along is
//! the line `Import from another terminal...`.

use super::*;
use crate::import::SchemeFile;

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

    /// A file was chosen: the one place that the answer of the panel goes to, and where the tests of the window and a script's `answer_paths` come. The file is read and kept away from the window's thread.
    pub(super) fn theme_file_chosen(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        // The folder of looks is asked for here, on the window's own thread: a test that has a folder of its own says it for that thread alone.
        let dir = crate::import::schemes_dir();
        cx.spawn(async move |this, cx| {
            let kept_in = dir.clone();
            let brought = cx.background_executor().spawn(async move { crate::import::theme_file::bring(&path, &kept_in) }).await;
            let _ = this.update(cx, |this, cx| this.theme_file_brought(brought, &dir, cx));
        })
        .detach();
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
