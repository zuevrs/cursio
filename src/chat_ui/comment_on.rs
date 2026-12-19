//! A comment on a part of a picture (`picture_viewer::region`). A picture of the Thread has the line `Comment on a part…` in its menu, and the list of the plus has `Comment on an image…`: the
//! window opens the sheet of the picture for choosing a part, and the part that is chosen comes back as a picture of its own (`Cropped`) that goes into the draft as a pasted picture does, at the
//! caret, with the keyboard in the field for the comment. Nothing is sent: what is written round it is the person's, and Return is the person's too.
//!
//! The part is only pixels. It is no part of a page and says nothing of one: the sheet says in its bar that it is of an image.

use super::picture_menu::ThreadPicture;
use super::*;

impl ChatView {
    /// Whether this Thread can take a picture along with what is written: it is on this computer (a file cannot go to another one), and its agent has not said that it takes no pictures. Where it
    /// cannot, the lines that comment on a picture are not offered.
    pub(super) fn can_comment_on_a_picture(&self, cx: &App) -> bool {
        self.local && self.terminal.read(cx).chat().is_none_or(|log| !log.no_images)
    }

    /// `Comment on a part…` on a picture of the Thread: the window is asked for the sheet that chooses the part (it holds the sheets), and the part comes back to `attach_fragment`.
    pub(super) fn comment_on_picture(&mut self, picture: ThreadPicture, cx: &mut Context<Self>) {
        if self.can_comment_on_a_picture(cx) {
            cx.emit(ChatEvent::CommentOn(picture));
        }
    }

    /// `Comment on an image…`: the newest picture that the Thread has is the one, and where it has none the system's dialog asks for an image of the person's own. The others are chosen from
    /// by their own menu. The row of the plus is dim where the Thread cannot take a picture, but the pill of a page that has no web view to point at (`visual::comment_of`) is offered whatever the Thread
    /// is, so a press that finds no room for a picture says so, as the pill that points at the page does.
    pub(super) fn comment_on_an_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_comment_on_a_picture(cx) {
            self.picture_note(tr!("This Thread cannot take a picture along with a comment").to_string(), cx);
            return;
        }
        // The gallery lists the newest first.
        if let Some(newest) = self.gallery_pictures(cx).into_iter().next() {
            cx.emit(ChatEvent::CommentOn(newest));
            return;
        }
        let asked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr!("Choose").into()) });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await
                && let Some(path) = paths.into_iter().next()
            {
                this.update(cx, |this, cx| this.comment_on_file(path, cx)).ok();
            }
        })
        .detach();
    }

    /// An image that the dialog gave: the sheet for choosing a part of it. What is no picture is said, and nothing opens.
    fn comment_on_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !crate::links::is_picture_file(&path) {
            self.picture_note(tr!("Choose an image: a PNG, a JPEG, a GIF or a WebP").to_string(), cx);
            return;
        }
        self.comment_on_picture(ThreadPicture::file(path, ""), cx);
    }

    /// The part that the sheet made: it goes into the draft as a picture that was pasted does, in the words where the caret is (where the field has words) or in the row of files, and the
    /// keyboard is in the field for the comment. What was written, the files that were there and the other Threads are not touched, and nothing is sent.
    pub(crate) fn attach_fragment(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let _ = self.attach_in_words(std::slice::from_ref(&path.to_path_buf()), window, cx);
        self.composer.update(cx, |input, cx| input.focus(window, cx));
    }
}
