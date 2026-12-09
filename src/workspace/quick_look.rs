//! Quick Look of the links on the screen (`quicklook.rs`, b3544; Command-Y, the palette's row and the menu's line over a link): the files that the Terminal in front names, in the system's
//! panel, with the one that the pointer is on first, and the page of the web address that the pointer is on. The pane reads its own screen (`view::quick_look`); this is the window's part:
//! which pane is asked, what the pointer is on, the page that is fetched for an address, and the one line that says why nothing was shown when nothing was.

use super::*;
use crate::quicklook::{self, Seen as OnScreen, Target, fetch};

impl Workspace {
    /// The key and the palette's row ask the same thing (`Command::QuickLook`).
    pub(super) fn on_quick_look(&mut self, _: &QuickLook, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::QuickLook, window, cx);
    }

    /// Shows what the screen of the focused Terminal names, and what the pointer is on. A web address that the pointer is on is fetched and its page shown (`quick_look_address`); a file that it
    /// is on stands first among the files of the screen, which the panel steps through with the arrows. A Thread, the Browser and a window with no pane have no screen of text to read, and the
    /// line says so; a screen with no file on it, or one that is another computer's, says that. A web address that the pointer is not on is left to the click: it is said when it is all
    /// the screen has. The key pressed again while a page is coming stops it.
    pub(super) fn quick_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if fetch::cancel() {
            return;
        }
        let Some(view) = self.focused_pane().filter(|pane| !pane.shows_chat() && pane.browser.is_none()).map(|pane| pane.view.clone()) else {
            return self.say_plain_here(tr!("Quick Look looks at the screen of a Terminal").to_string(), cx);
        };
        let pointed = view.read(cx).quick_look_under(window.mouse_position(), window, cx);
        let pointed_file = match pointed {
            Some(Target::Web(address)) => return self.quick_look_address(address, cx),
            Some(Target::File(path)) => Some(path),
            None => None,
        };
        let words = match (view.read(cx).quick_look_found(cx), pointed_file) {
            (OnScreen::Files(files), pointed) => return self.show_or_say(&quicklook::pointed_first(files, pointed.as_deref()), cx),
            (_, Some(path)) => return self.show_or_say(&[path], cx),
            (OnScreen::Nothing { web: 0 }, None) => tr!("No file on this screen to look at"),
            (OnScreen::Nothing { .. }, None) => tr!("No file on this screen to look at: point at a web address to look at it"),
            (OnScreen::Elsewhere, None) => tr!("The files on this screen are on another computer"),
        };
        self.say_plain_here(words.to_string(), cx);
    }

    /// Hands the files to the panel. Where it did not open the line says so, as a fault; where it did the panel is the answer and nothing is said.
    fn show_or_say(&mut self, files: &[std::path::PathBuf], cx: &mut Context<Self>) {
        if !quicklook::show(files) {
            self.say_here(tr!("Quick Look did not open").to_string(), true, cx);
        }
    }

    /// The menu's line `Quick Look` over a link: what that link is, as the key would take it with the pointer on it.
    pub(super) fn quick_look_target(&mut self, target: Target, cx: &mut Context<Self>) {
        match target {
            Target::Web(address) => {
                if !fetch::cancel() {
                    self.quick_look_address(address, cx);
                }
            }
            Target::File(path) => self.show_or_say(&[path], cx),
        }
    }

    /// Fetches the page behind a web address that the pointer was on, off the window's thread, and shows it when it is there. The one line over the pane says that it is coming, for as long as it may
    /// take (`fetch::MOST_SECONDS`); the key pressed again stops it, and pressed while the panel of the page before is up it only puts that panel away.
    fn quick_look_address(&mut self, address: String, cx: &mut Context<Self>) {
        if quicklook::put_away() {
            return;
        }
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        let coming = tr!("Downloading for Quick Look\u{2026} press again to stop").to_string();
        self.say_plain_for(id, coming, Duration::from_secs(fetch::MOST_SECONDS + 2), cx);
        let which = self.notes;
        cx.spawn(async move |this, cx| {
            let got = crate::read_later::off_the_window(cx.background_executor(), move || fetch::fetch(&address)).await;
            let _ = this.update(cx, |this, cx| this.quick_looked(got, id, which, cx));
        })
        .detach();
    }

    /// The page of an address came, or did not: the line that said it was coming goes (unless the pointer is on it), and the panel shows the page, or the line says why there is none: a stop that the
    /// person asked for is only told, and every other way that it did not come is a fault.
    pub(super) fn quick_looked(&mut self, got: fetch::Fetched, id: PaneId, which: u64, cx: &mut Context<Self>) {
        self.note_ended(id, which, cx);
        let words = match got {
            fetch::Fetched::File(file) => return self.show_or_say(&[file], cx),
            fetch::Fetched::Stopped => return self.say_plain_here(tr!("Download for Quick Look stopped").to_string(), cx),
            fetch::Fetched::Refused(number) => tr_f!("That address answered {number}", number = number),
            fetch::Fetched::TooBig => tr_f!("That page is bigger than {size} MB, which is too big for Quick Look", size = fetch::MOST_BYTES / (1024 * 1024)),
            fetch::Fetched::TooSlow => tr!("That page took too long to come").to_string(),
            fetch::Fetched::Failed => tr!("Quick Look could not get that page").to_string(),
        };
        self.say_here(words, true, cx);
    }
}
