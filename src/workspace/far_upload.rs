//! A file of this Mac that is chosen to be sent to a folder of another computer. The folder is picked in the files of a project there (`Send a file here`), and the file in the panel of the
//! system, one file and no folder. Nothing is sent from here: both go into the sheet that sends, in the settings, and the person presses `Send file` there, which asks before it replaces
//! anything. A panel that is closed with no file changes nothing.

use super::*;

impl Workspace {
    /// The panel of the system that picks the file that goes to `folder` there: what it answers is `file_to_send_chosen`.
    pub(super) fn choose_file_to_send(&mut self, folder: String, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr!("Choose").into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await
                && let Some(file) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| this.file_to_send_chosen(file, folder, cx));
            }
        })
        .detach();
    }

    /// A file was chosen: the sheet that sends is shown with it and the folder in it.
    pub(super) fn file_to_send_chosen(&mut self, file: PathBuf, folder: String, cx: &mut Context<Self>) {
        self.computer_do(crate::settings_ui::Computing::Upload { file: file.to_string_lossy().into_owned(), folder }, cx);
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "far_upload_tests.rs"]
mod far_upload_tests;
