//! The sheet that shows a picture as large as the window lets it (`chat_ui::PictureViewer`), over the panes and the bar and under the palette.
//! It opens from a double click on a picture of a Thread, from a press on the picture of a tool's card or of a question
//! (`ChatEvent::ViewPicture`), and from a click on the picture of the Files preview. Escape, the close button and `Esc` of a script put it
//! away, and the keyboard goes back to where it was.
//!
//! It opens for drawing too (`open_markup`): the pencil on the thumbnail of a picture that goes along with what is being written
//! (`ChatEvent::MarkUp`). What is drawn comes back as a copy of the picture (`Marked`) and takes the place of the picture in that Thread's field.

use super::*;
use crate::chat_ui::{ChatView, GalleryEvent, Marked, PictureGallery, PictureViewer, ThreadPicture};
use std::path::PathBuf;

impl Workspace {
    /// Opens the sheet over the window for this picture. One sheet at a time: the one that is open covers the rest of the window, so a second
    /// ask can only come from a script or a key, and it is not taken.
    pub(super) fn open_viewer(&mut self, picture: ThreadPicture, window: &mut Window, cx: &mut Context<Self>) {
        self.show_sheet(picture, None, window, cx);
    }

    /// Opens the sheet for drawing on the picture at `path`, which goes along with what is being written in `chat`: the copy that is made when the person
    /// is done is put in the field of that Thread where the picture was, and the picture itself is left as it was.
    pub(super) fn open_markup(&mut self, path: PathBuf, chat: Entity<ChatView>, window: &mut Window, cx: &mut Context<Self>) {
        self.show_sheet(ThreadPicture::file(path.clone(), ""), Some((chat, path)), window, cx);
    }

    fn show_sheet(&mut self, picture: ThreadPicture, drawing_for: Option<(Entity<ChatView>, PathBuf)>, window: &mut Window, cx: &mut Context<Self>) {
        if self.viewer.is_some() {
            return;
        }
        let (theme, back_to) = (self.theme, window.focused(cx));
        let marking = drawing_for.is_some();
        let viewer = cx.new(|cx| if marking { PictureViewer::for_marking(picture, theme, back_to, cx) } else { PictureViewer::new(picture, theme, back_to, cx) });
        let id = viewer.entity_id();
        cx.subscribe_in(&viewer, window, move |this, _, _: &gpui_kit::DismissEvent, _, cx| {
            // A sheet that was put away is not the one that is held now, if another was opened in the meantime.
            if this.viewer.as_ref().is_some_and(|open| open.entity_id() == id) {
                this.viewer = None;
                cx.notify();
            }
        })
        .detach();
        if let Some((chat, was)) = drawing_for {
            let was = was.to_string_lossy().into_owned();
            cx.subscribe_in(&viewer, window, move |_, _, marked: &Marked, _, cx| {
                chat.update(cx, |chat, cx| chat.replace_attached(&was, &marked.0, cx));
            })
            .detach();
        }
        viewer.update(cx, |viewer, cx| viewer.take_keyboard(window, cx));
        self.viewer = Some(viewer);
        cx.notify();
    }

    /// Opens the gallery of the Thread that has the keyboard (Shift-Command-'): its pictures side by side over the window, under the viewer that a press on one of them opens. The key that
    /// opened it puts it away. Where the pane in front is no Thread there are no pictures to list, and the corner of the pane says so. One sheet at a time: while the viewer is open the key
    /// does nothing, as a second ask for the viewer does nothing.
    pub(super) fn open_gallery(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.viewer.is_some() {
            return;
        }
        if let Some(open) = self.picture_gallery.clone() {
            open.update(cx, |gallery, cx| gallery.close(window, cx));
            return;
        }
        let chat = self.tabs.get(self.active).and_then(|tab| self.panes.get(&tab.focused)).filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone());
        let Some(chat) = chat else {
            self.say_here(tr!("This pane is not a Thread, so it has no pictures to show").to_string(), false, cx);
            return;
        };
        let pictures = chat.read(cx).gallery_pictures(cx);
        let (theme, back_to) = (self.theme, window.focused(cx));
        let gallery = cx.new(|cx| PictureGallery::new(pictures, theme, back_to, cx));
        let id = gallery.entity_id();
        cx.subscribe_in(&gallery, window, move |this, _, _: &gpui_kit::DismissEvent, _, cx| {
            // A sheet that was put away is not the one that is held now, if another was opened in the meantime.
            if this.picture_gallery.as_ref().is_some_and(|open| open.entity_id() == id) {
                this.picture_gallery = None;
                cx.notify();
            }
        })
        .detach();
        cx.subscribe_in(&gallery, window, |this, _, event: &GalleryEvent, window, cx| match event {
            GalleryEvent::View(picture) => this.open_viewer(picture.clone(), window, cx),
        })
        .detach();
        gallery.update(cx, |gallery, cx| gallery.take_keyboard(window, cx));
        self.picture_gallery = Some(gallery);
        cx.notify();
    }
}
