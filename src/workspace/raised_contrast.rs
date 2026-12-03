//! A window that is drawn on the other ground than the one that its programs chose their colours for (b4939; Rex Beta's `RaisedTextContrastNotice`: "programs chose colors for dark background. Rex raises text contrast until
//! you use the terminal on this device").
//!
//! The server keeps one palette for the programs that ask a terminal for their colours, the one of the window that sent it last (`server_appearance.rs`), and tells each window which ground that was
//! (`News::ProgramsFor`). In a window of the other mode a grey that read on the one ground does not read on the other, so the text of every terminal of the window is held to a higher floor of contrast
//! (`theme::RAISED_MIN_CONTRAST`, whatever `terminal_min_contrast` says) and one line says why, once each time it begins, and only where a terminal is in front to show it. The first key that is typed in a terminal
//! here gives the programs this window's palette (`Session::input`), the server tells the window that the programs now chose for its own ground, the floor is what it was and the line that said it is put away.

use super::*;

/// The line that says the floor is raised, for the ground the programs chose their colours for.
fn raised_words(dark: bool) -> &'static str {
    if dark {
        tr!("Another window uses a dark look: text contrast is raised until you use a terminal here")
    } else {
        tr!("Another window uses a light look: text contrast is raised until you use a terminal here")
    }
}

impl Workspace {
    /// The server said which ground its programs chose their colours for (`dark`), and whether that is not the ground of this window (`other_ground`): the terminals are held to the raised floor while it is not.
    /// The line says why when that begins in a window that has a terminal in front (a window of Threads only has no terminal text to hold higher, and a line about it would say nothing that is seen), and
    /// goes when the floor goes down (it would say what is no longer so; a line about something else stays).
    pub(super) fn programs_for_told(&mut self, dark: bool, other_ground: bool, cx: &mut Context<Self>) {
        let was = self.panes.values().any(|pane| pane.view.read(cx).raised_contrast);
        self.raise_contrast(other_ground, cx);
        if !other_ground {
            if self.notices.shown().is_some_and(|notice| notice.text == raised_words(true) || notice.text == raised_words(false)) {
                self.notices.dismiss();
                cx.notify();
            }
        } else if !was && self.panes.values().any(|pane| !pane.shows_chat() && pane.browser.is_none()) {
            self.tell_to_read(raised_words(dark).to_string(), cx);
        }
    }

    /// Every terminal of this window holds its text to the raised floor, or no longer does.
    pub(super) fn raise_contrast(&self, raised: bool, cx: &mut Context<Self>) {
        for pane in self.panes.values() {
            pane.view.update(cx, |view, cx| {
                if view.raised_contrast != raised {
                    view.raised_contrast = raised;
                    cx.notify();
                }
            });
        }
    }
}
