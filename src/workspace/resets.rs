//! What the two resets of the Diagnostics page do in a window (his b6168). `Reset window sizes` lets go of every width that a hand gave to the panels of the window: the list at the side (at either
//! edge), the panel at the right (for the Tab in front and for each Tab that put its own away) and the tree of its files, so that each is as wide as it begins. Everything else of them stays: the page
//! the panel shows, the side the list is on, what is open. `Forget saved answers` takes back the yes that the window kept so as not to ask again: the kinds of link that were said `Always open this
//! kind` (`links::apps`) and the lines of `[[key_run]]` that were said `Run` (`key_run.rs`). The layout is written without them; the settings, the keys, the Threads and the tabs are not touched.
//! What the shell does for the windows themselves is in `shell/resets.rs`.

use super::*;

impl Workspace {
    /// `Reset window sizes`, for the panels of this window: each goes back to the width it begins with, at once.
    pub(crate) fn reset_panel_sizes(&mut self, cx: &mut Context<Self>) {
        self.sidebar.width = None;
        self.sidebar.width_right = None;
        self.files.width = None;
        self.files.tree_width = None;
        self.files.memory.forget_widths();
        self.touch(cx);
        cx.notify();
    }

    /// `Forget saved answers`: every kept yes is taken back, and the layout is written with the lists as they are now. True when there was one to take back.
    pub(crate) fn forget_saved_answers(&mut self, cx: &mut Context<Self>) -> bool {
        let links = crate::links::apps::forget_all();
        let keys = self.key_run.forget_all();
        if links || keys {
            self.touch(cx);
        }
        links || keys
    }
}
