//! Quick Look of the links on the screen (`quicklook.rs`, b3544; Command-Y and the palette's row): the files that the Terminal in front names, in the system's panel. The pane
//! reads its own screen (`view::quick_look`); this is the window's part: which pane is asked, and the one line that says why nothing was shown when nothing was.

use super::*;
use crate::quicklook::{self, Seen as OnScreen};

impl Workspace {
    /// The key and the palette's row ask the same thing (`Command::QuickLook`).
    pub(super) fn on_quick_look(&mut self, _: &QuickLook, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::QuickLook, window, cx);
    }

    /// Shows the files that the screen of the focused Terminal names. A Thread, the Browser and a window with no pane have no screen of text to read, and the line says so; a
    /// screen with no file on it, or one that is another computer's, says that. A web address is left to the click: it is said when it is all the screen has.
    pub(super) fn quick_look(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.focused_pane().filter(|pane| !pane.shows_chat() && pane.browser.is_none()).map(|pane| pane.view.clone()) else {
            return self.say_here(tr!("Quick Look looks at the screen of a Terminal").to_string(), false, cx);
        };
        let words = match view.read(cx).quick_look_found(cx) {
            OnScreen::Files(files) => {
                if quicklook::show(&files) {
                    return;
                }
                tr!("Quick Look did not open")
            }
            OnScreen::Nothing { web: 0 } => tr!("No file on this screen to look at"),
            OnScreen::Nothing { .. } => tr!("No file on this screen to look at: a web address opens with a click"),
            OnScreen::Elsewhere => tr!("The files on this screen are on another computer"),
        };
        self.say_here(words.to_string(), false, cx);
    }
}
