//! The note that says macOS keeps the Thread's folder from the app (`chat::closed_folder`): its words whole, as the engine said them, and at their end one plain button,
//! `Open System Settings`, which opens the pane where the person lets Cursio into the folder (Privacy & Security, Files & Folders). The words name that pane already; the button is the
//! way there, since an address of System Settings written in words is no link that a click follows (`links::click_opens`). Only a Thread on this Mac has the button: the folder of
//! a Thread on another computer is that computer's, and the System Settings that would open here are not its. The row is `button.rs`'s.

use super::*;

/// The word of the button, the same that the page of macOS permissions has for the same act.
const OPEN_SETTINGS: &str = tr_const!("Open System Settings");

/// The row of the note number `ix`: its words and its button.
pub(super) fn row(ix: usize, text: &str, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let offer = button::Offer {
        label: tr!(OPEN_SETTINGS),
        words: "chat-note-closed-folder",
        button: "chat-note-closed-folder-settings",
        bad: true,
        press: |this, _, cx| this.open_folder_settings(cx),
    };
    button::row(ix, text, offer, theme, view, cx)
}

impl ChatView {
    /// The button of the note: System Settings, at the pane of Files & Folders. The address is the system's own and fixed, never a word of the note.
    pub(super) fn open_folder_settings(&mut self, cx: &mut Context<Self>) {
        crate::links::open(crate::screen::FILES_AND_FOLDERS_PANE, cx);
    }
}
