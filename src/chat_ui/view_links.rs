//! Where a web link of the Thread goes (the setting `Web links`, `[terminal] web_links`, b2674): the browser of the system, as a link always went, or Cursio's own Browser, which
//! only the window can open, so the Thread asks it (`ChatEvent::OpenBrowser`, as a localhost pill does: the page stands beside the Thread). A pane's output asks the same question
//! of the same setting (`TerminalView::open_link`, `links::goes_to_cursio`), so the choice holds for what a Thread says as it holds for what a program prints.

use super::*;
use crate::config::WebLinks;
use crate::reasons::Spot;

/// What a press on a link does from a place that holds the Thread's view as its `door` (a row of the words, a chip, a card of a tool): the view says where the address goes
/// (`ChatView::open_link`). A view that is gone leaves the address to the system, as every link went before the setting was read here.
pub(super) fn follow(door: &WeakEntity<ChatView>, url: &str, cx: &mut App) {
    if door.update(cx, |view, cx| view.open_link(url, cx)).is_err() {
        crate::links::clicked(url, cx);
    }
}

impl ChatView {
    /// The window tells the Thread what the setting says when it moves (a Thread that is made reads it itself). A view that nothing in the window listens to (the rows of a
    /// side, which ask the Thread beside them) keeps what it read, and never needs it.
    pub fn set_web_links(&mut self, links: WebLinks) {
        self.web_links = links;
    }

    /// What this Thread has for the setting, as the window's tests read it.
    #[cfg(test)]
    pub(crate) fn web_links(&self) -> WebLinks {
        self.web_links
    }

    /// What a press on a link in the words of the Thread, on a row of its tools or on a chip does: the address goes where the setting says, and only what a click may open is
    /// opened at all (`links::clicked`).
    pub(super) fn open_link(&mut self, url: &str, cx: &mut Context<Self>) {
        // The rows of a side are drawn by a view of their own that nothing in the window listens to: the Thread that the side is beside holds the setting, and is the one that is heard.
        if let Some(thread) = self.thread_beside()
            && thread.update(cx, |thread, cx| thread.open_link(url, cx)).is_ok()
        {
            return;
        }
        if crate::links::goes_to_cursio(self.web_links, url) {
            cx.emit(ChatEvent::OpenBrowser(url.trim().to_string()));
        } else if crate::links::click_opens(url) {
            crate::links::clicked(url, cx);
        } else {
            // A press that opens nothing says why, as a key of the field does (`quiet_once`: the same press again is not said twice in a row).
            self.quiet_once(crate::links::why_not_opened(url).at(Spot::Note), cx);
        }
    }
}
