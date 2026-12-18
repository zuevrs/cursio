//! The presses that the window took before any pane could hear them, so that the release of each is no key's to tell.
//!
//! A press goes to the interceptors of the app first (`Explain a shortcut`, a key mode, a held Escape), then to the key bindings (Control-Shift-C, Alt-Left), and last to the listeners of the elements, the
//! pane's `key_down` among them; one that is taken on the way never comes to the pane. A release has no such way: no binding is looked for, it goes to the listeners alone, to whatever has the keyboard
//! when it comes. So the release of a press that a binding ran, that a wait took, or that was made in the line of another element finds a pane that was told nothing of the press, and a program that hears
//! of releases (`TermMode::REPORT_EVENT_TYPES`) would be told of a key that it never saw go down. The pane that has the keyboard by then is not always the one that had it (Alt-Left moves it), nor is
//! the window (a command that opens one).
//!
//! ONE interceptor on the app (`install`) writes down every key that is pressed and not yet let go of; it hears every press, whoever takes it, and the keyboard is one for all the windows. The pane's
//! `key_down` says that it heard the press (`reached`), so a key that is still written down as not heard when it is let go of (`released`) was taken before a pane could tell of it. A key that the table
//! does not know was never pressed here: the system kept the press for itself (the key that shows the Quick Terminal is registered with it, and the Tab of Alt-Tab is its own) and the release
//! came to whatever has the keyboard by then, so it is taken too, and a program is told of a release only for a press that came to a pane. A PC only (`os_words::windows_keys`): what a Mac does is
//! kept, where nothing is written down.

use gpui_kit::{App, Global, Subscription};
use std::cell::RefCell;
use std::collections::HashMap;

/// More keys than a hand holds down at once: a table that grows to this keeps releases that never came. It gives up what no pane heard first, and starts over if that is not enough.
const MOST: usize = 64;

thread_local! {
    /// The keys that are down, by name, on the thread of the windows (as the keymap's are): whether the press of each was taken before a pane could hear it.
    static DOWN: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
}

/// The app has the interceptor.
struct Installed {
    _subscription: Subscription,
}

impl Global for Installed {}

/// Puts the interceptor on the app, once. It takes nothing: every press goes on as it would, and is only written down.
pub(super) fn install(cx: &mut App) {
    if cx.has_global::<Installed>() {
        return;
    }
    let subscription = cx.intercept_keystrokes(|event, _, _| {
        let key = event.keystroke.key.as_str();
        // A tap of a modifier is told as a keystroke too, and is no key that is down.
        if !crate::os_words::windows_keys() || matches!(key, "shift" | "control" | "alt" | "platform" | "function") {
            return;
        }
        heard(key);
    });
    cx.set_global(Installed { _subscription: subscription });
}

/// A press of `key` came to the app: it is taken until a pane says that it heard it. A key that is down already is a repeat of it, or a press that no release came between, and says nothing new.
fn heard(key: &str) {
    DOWN.with(|down| {
        let mut down = down.borrow_mut();
        if down.len() >= MOST {
            // A key that is not written down is taken as one that no pane heard (`released`), so those go first, and the keys that a pane told of keep the release that is waited for.
            down.retain(|_, taken| !*taken);
            if down.len() >= MOST {
                down.clear();
            }
        }
        down.entry(key.to_string()).or_insert(true);
    });
}

/// The pane's `key_down` has the press of `key`: what became of it is the pane's own table's to say (`text_keys`).
pub(super) fn reached(key: &str) {
    DOWN.with(|down| {
        if let Some(taken) = down.borrow_mut().get_mut(key) {
            *taken = false;
        }
    });
}

/// `key` is let go of: whether its press was taken before a pane could hear it, or never came to the app (the system kept it). The key is no longer down. On a PC a key that is not written down is
/// one of those; elsewhere nothing is written down, and every release is told as it was.
pub(super) fn released(key: &str) -> bool {
    DOWN.with(|down| down.borrow_mut().remove(key).unwrap_or_else(crate::os_words::windows_keys))
}
