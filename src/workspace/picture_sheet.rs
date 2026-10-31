//! The sheet that shows a picture as large as the window lets it (`chat_ui::PictureViewer`), over the panes and the bar and under the palette.
//! It opens from a double click on a picture of a Thread, from a press on the picture of a tool's card or of a question
//! (`ChatEvent::ViewPicture`), and from a click on the picture of the Files preview. Escape, the close button and `Esc` of a script put it
//! away, and the keyboard goes back to where it was.

use super::*;
use crate::chat_ui::{PictureViewer, ThreadPicture};

impl Workspace {
    /// Opens the sheet over the window for this picture. One sheet at a time: the one that is open covers the rest of the window, so a second
    /// ask can only come from a script or a key, and it is not taken.
    pub(super) fn open_viewer(&mut self, picture: ThreadPicture, window: &mut Window, cx: &mut Context<Self>) {
        if self.viewer.is_some() {
            return;
        }
        let (theme, back_to) = (self.theme, window.focused(cx));
        let viewer = cx.new(|cx| PictureViewer::new(picture, theme, back_to, cx));
        let id = viewer.entity_id();
        cx.subscribe_in(&viewer, window, move |this, _, _: &gpui_kit::DismissEvent, _, cx| {
            // A sheet that was put away is not the one that is held now, if another was opened in the meantime.
            if this.viewer.as_ref().is_some_and(|open| open.entity_id() == id) {
                this.viewer = None;
                cx.notify();
            }
        })
        .detach();
        viewer.update(cx, |viewer, cx| viewer.take_keyboard(window, cx));
        self.viewer = Some(viewer);
        cx.notify();
    }
}
