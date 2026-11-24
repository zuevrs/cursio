//! `Open a link on the screen...` (`links/screen.rs`, b3628): the links that the screen of the Terminal with the keyboard shows, as a list to filter by what is typed, and the one that is
//! picked opened as a Command-click on it opens it. Which words of the screen are links, and in which order, is `links::screen`; what a pane does with one is `TerminalView::open_found`;
//! this is the window's side: which pane is asked, the list, and the keyboard going back to the pane.

use super::*;
use crate::links::screen::Found;

impl Workspace {
    /// The key and the palette's row ask the same thing (`Command::OpenScreenLink`).
    pub(super) fn on_open_screen_link(&mut self, _: &OpenScreenLink, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::OpenScreenLink, window, cx);
    }

    /// The view of the Terminal that has the keyboard: a Thread, the Browser and a window with no pane have no screen of text to read.
    fn screen_to_read(&self) -> Option<Entity<TerminalView>> {
        self.focused_pane().filter(|pane| !pane.shows_chat() && pane.browser.is_none()).map(|pane| pane.view.clone())
    }

    /// The list of the links of the screen in a palette of its own, as the other lists are opened (one that is open is put away first). A window that has no Terminal in front says so in the
    /// corner and opens none; a screen with no link opens the list with its sentence.
    pub(super) fn open_screen_links(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.screen_to_read() else {
            return self.say_here(tr!("Links are read from the screen of a Terminal").to_string(), false, cx);
        };
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let home = crate::procinfo::home();
        let entries: Vec<Entry> = view.read(cx).screen_links(cx).iter().map(|found| Entry::screen_link(found, home.as_deref())).collect();
        let nothing = tr!("No links on this screen. A web address, a link a program marked and the path of a file that is there are listed here.").to_string();
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::screen_links(entries, nothing, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// A link of the list was picked: the Terminal that had the keyboard opens it as a click would, and the keyboard goes back to its pane.
    pub(super) fn open_screen_link(&mut self, found: &Found, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.screen_to_read() else { return };
        view.update(cx, |view, cx| view.open_found(found, cx));
        self.focus_current(window, cx);
    }
}
