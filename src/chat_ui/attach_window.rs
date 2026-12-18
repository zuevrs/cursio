//! `Attach <app>` and `Choose another window` of the `+` of the field (b2604, d). Where the capture of the window in front is on (Settings, macOS permissions), the list of the `+` has two
//! rows more under the three that it has: the first puts a picture of the window that lies behind Cursio (the one that the person was last in) in the message that is being written here,
//! and the second lists the other windows of the screen, each of which does the same. It is the key's capture (`window_capture`), asked for by hand and for a window of the person's
//! choosing: the picture is the card of the field and what the window is (the app, its title and, where that was switched on, its words) is the chip beside it. Nothing is sent.
//!
//! Whether it is on, and whether the words go along, are what the file says, read when the list opens (a press, never a frame). A capture that cannot be made says why in a line of
//! the Thread, in the words that the key's pill has.

use super::*;
use crate::glimpse::Glimpse;
use crate::screen::Window as Seen;
use crate::window_capture::{self, Eyes};
use std::sync::Arc;

/// The most windows that the two rows offer between them: a screen may have a hundred, and a list is no place to look for one among so many.
pub(super) const MOST_OFFERED: usize = 13;

/// What the file says of the capture: whether it is on, and whether the words of the window go along with its picture.
fn setting() -> (bool, bool) {
    #[cfg(test)]
    {
        SETTING_IN_TEST.with(|cell| cell.get())
    }
    #[cfg(not(test))]
    {
        let config = config_of_the_thread();
        (config.capture.enabled, config.capture.text)
    }
}

#[cfg(test)]
thread_local! {
    /// What a test says that the file says of the capture (the file is not read in a test, `config_of_the_thread`); the thread is the test's own.
    static SETTING_IN_TEST: std::cell::Cell<(bool, bool)> = const { std::cell::Cell::new((false, false)) };
    /// The screen that a test stands in the place of the Mac's.
    static EYES_IN_TEST: std::cell::RefCell<Option<Arc<dyn Eyes>>> = const { std::cell::RefCell::new(None) };
}

/// A test says whether the capture is on in the file, and whether the words of the window go along (`SETTING_IN_TEST`).
#[cfg(test)]
pub(super) fn setting_in_test(on: bool, text: bool) {
    SETTING_IN_TEST.with(|cell| cell.set((on, text)));
}

/// A test stands a screen of its own in the place of the Mac's, or takes it away (`EYES_IN_TEST`).
#[cfg(test)]
pub(super) fn eyes_in_test(eyes: Option<Arc<dyn Eyes>>) {
    EYES_IN_TEST.with(|cell| *cell.borrow_mut() = eyes);
}

/// What the capture asks of the system: the Mac, or in a test and in a run that a script drives a screen that is not there (`window_capture::eyes_of_the_run`): a script never takes
/// a picture of the real screen.
pub(super) fn eyes() -> Arc<dyn Eyes> {
    #[cfg(test)]
    if let Some(eyes) = EYES_IN_TEST.with(|cell| cell.borrow().clone()) {
        return eyes;
    }
    window_capture::eyes_of_the_run()
}

/// The windows of other apps that the `+` offers, from front to back, and none at all (`None`) where the capture is off.
fn offered() -> Option<Vec<Seen>> {
    let (on, _) = setting();
    on.then(|| window_capture::choices(&*eyes(), MOST_OFFERED))
}

/// What the row of the window behind Cursio says: `Attach Notes`.
pub(super) fn attach_words(seen: &Seen) -> String {
    let app = Glimpse::new(&seen.app, "", None).label();
    if app.is_empty() { tr!("Attach a window").to_string() } else { tr_f!("Attach {app}", app = app) }
}

/// What the row of a window in the list of the others says: its app and its title, as the chip is called.
pub(super) fn choice_words(seen: &Seen) -> String {
    let label = Glimpse::new(&seen.app, &seen.title, None).label();
    if label.is_empty() { tr!("A window").to_string() } else { label }
}

/// One row of the list: the words, the name that a script presses it by, and the window that it takes (none for a row that is only there, dimmed).
fn row(view: &WeakEntity<ChatView>, words: String, name: String, pick: Option<Seen>) -> PopupMenuItem {
    let (shown, view) = (SharedString::from(words), view.clone());
    crate::controls::menu_item(move |_, _| {
        let name = name.clone();
        named(div().w_full().text_size(px(MENU_WORDS)).child(shown.clone()), move || name)
    })
    .on_click(move |_, _, cx| {
        if let Some(seen) = pick.clone() {
            view.update(cx, |this, cx| this.attach_window(seen, cx)).ok();
        }
    })
}

/// What the list under the three rows of the `+` is made of, for the number of windows of other apps that can be taken: the one dimmed line that says there is none, the row of the window behind
/// Cursio alone, or that row and the submenu of the others. A row is there where it does something, so no line is dimmed that only repeats another, and the submenu is there only where there
/// is a window besides the first to choose from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lines {
    /// No other window: the one dimmed line that tells a person who switched the capture on that there is nothing to take.
    Nothing,
    /// One window: the row that takes it, and nothing to choose between.
    One,
    /// Two or more: the row of the first, and `Choose another window` for the others.
    Several,
}

/// The lines for `windows` windows offered.
pub(super) fn lines(windows: usize) -> Lines {
    match windows {
        0 => Lines::Nothing,
        1 => Lines::One,
        _ => Lines::Several,
    }
}

/// The rows under the three of the `+`, where the capture is on and the Thread can keep a file of this Mac: the window behind Cursio, and a list of the others. Where there is no other window one line
/// is there and dimmed, so that a person who switched the capture on is told that there is nothing to take; where there is one, its row stands alone (`lines`).
pub(super) fn rows(menu: PopupMenu, view: &WeakEntity<ChatView>, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    if !view.read_with(cx, |this, _| this.takes_window()).unwrap_or(false) {
        return menu;
    }
    let Some(windows) = offered() else { return menu };
    let menu = menu.separator();
    let Some((first, rest)) = windows.split_first() else {
        return menu.item(row(view, tr!("No other window to attach").to_string(), "chat-attach-window".to_string(), None).disabled(true));
    };
    let menu = menu.item(row(view, attach_words(first), "chat-attach-window".to_string(), Some(first.clone())));
    if lines(windows.len()) != Lines::Several {
        return menu;
    }
    let (rest, view) = (rest.to_vec(), view.clone());
    menu.submenu(tr!("Choose another window"), window, cx, move |sub, _, _| {
        rest.iter().fold(sub, |sub, seen| sub.item(row(&view, choice_words(seen), format!("chat-attach-window-{}", seen.id), Some(seen.clone()))))
    })
}

impl ChatView {
    /// A picture of the window `seen`, in the message that is being written here, with the app and the title (and the words, where the file says so) as the chip beside it. The picture is
    /// made off the window's thread; what could not be made is said in a line of the Thread, and nothing is sent either way.
    pub(super) fn attach_window(&mut self, seen: Seen, cx: &mut Context<Self>) {
        if !self.takes_window() {
            return;
        }
        let (_, text) = setting();
        let (eyes, into) = (eyes(), window_capture::next_path());
        cx.spawn(async move |this, cx| {
            let made = cx.background_executor().spawn(async move { window_capture::capture_one(&*eyes, &seen, &into, text) }).await;
            this.update(cx, |this, cx| match made {
                Ok(shot) => {
                    this.attach(std::slice::from_ref(&shot.path), cx);
                    this.add_window(&shot.about, cx);
                }
                Err(why) => this.terminal.update(cx, |terminal, cx| terminal.note(&why.words(), cx)),
            })
            .ok();
        })
        .detach();
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod lines_tests;
