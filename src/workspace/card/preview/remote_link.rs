//! `Copy remote URL`: the link to a file on the page of the host that keeps the project's remote, put on the clipboard, with the lines that are picked in the viewer when the file is the one that
//! is read. Git is asked out of the way of the window (`gitops::file_link`, which says what stops a link: no remote, a host that is not known, a file that the remote does not have), and what
//! stops it is said on the line of the pane, in place of the copy. The door is a row of the palette while a file of this computer is read (the line of the menu of a file in the Files tree is `files_remote_url`, b3385, which the stack had first).

use super::*;
use crate::gitops;

impl Workspace {
    /// Whether the palette offers `Copy remote URL`: a file of this computer is looked at in the viewer, as the folder has it.
    pub(in crate::workspace) fn preview_can_link(&self) -> bool {
        self.files.card.preview.as_ref().is_some_and(|preview| !preview.far && preview.at.is_none())
    }

    /// The command: the link to the file that is looked at, and to the lines that were picked in it.
    pub(in crate::workspace) fn preview_copy_remote(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_ref().filter(|preview| !preview.far && preview.at.is_none()) else { return };
        let (root, rel, lines) = (preview.root.clone(), preview.rel.clone(), picked_lines(preview));
        self.copy_remote_link(root, rel, lines, cx);
    }

    /// Asks git for the link out of the way of the window, and puts it on the clipboard and says so; what stopped it is said in its place.
    fn copy_remote_link(&mut self, root: PathBuf, rel: String, lines: Option<(usize, usize)>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { gitops::file_link(&root, &rel, lines) }).await;
            let _ = this.update(cx, |this, cx| match found {
                Ok(link) => {
                    cx.write_to_clipboard(ClipboardItem::new_string(link));
                    this.say_here(tr!("Copied the remote URL").to_string(), false, cx);
                }
                Err(why) => this.say_here(why.words(), true, cx),
            });
        })
        .detach();
    }
}

/// The lines that were picked in the viewer, from the first to the last, if any were.
fn picked_lines(preview: &Preview) -> Option<(usize, usize)> {
    preview.picked.map(|picked| {
        let range = picked.range();
        (range.first, range.last)
    })
}
