//! The presses that the window took before any pane could hear them, so that the release of each is no key's to tell, and the presses that a pane heard, so that the release of each goes to that pane
//! wherever the keyboard is by then.
//!
//! A press goes to the interceptors of the app first (`Explain a shortcut`, a key mode, a held Escape), then to the key bindings (Control-Shift-C, Alt-Left), and last to the listeners of the elements, the
//! pane's `key_down` among them; one that is taken on the way never comes to the pane. A release has no such way: no binding is looked for, it goes to the listeners alone, to whatever has the keyboard
//! when it comes. So the release of a press that a binding ran, that a wait took, or that was made in the line of another element finds a pane that was told nothing of the press, and a program that hears
//! of releases (`TermMode::REPORT_EVENT_TYPES`) would be told of a key that it never saw go down. The pane that has the keyboard by then is not always the one that had it (Alt-Left moves it), nor is
//! the window (a command that opens one).
//!
//! ONE interceptor on the app (`install`) writes down every key that is pressed and not yet let go of; it hears every press, whoever takes it, and the keyboard is one for all the windows. The pane's
//! `key_down` says that it heard the press, and which pane it is (`reached`), so a key that is still written down as not heard when it is let go of (`released`) was taken before a pane could tell of it. A key
//! that the table does not know was never pressed here: the system kept the press for itself (the key that shows the Quick Terminal is registered with it, and the Tab of Alt-Tab is its own) and the release
//! came to whatever has the keyboard by then, so it is taken too, and a program is told of a release only for a press that came to a pane.
//!
//! A press that a pane heard is that pane's, and so is its release. The keyboard moves between the panes and the windows while a key is held (a click, Alt-Left, a pane that closes under it), and the release
//! comes to whatever has the keyboard by then. The program that saw the key go down is told of the release, once (`released` says whose it is, and `hand_over` carries it from the root of the window where
//! nothing in the line of the keyboard would), and the pane that has the keyboard now is told of none: its program never saw the key go down. The same holds for the repeats of the held key: they are the old
//! press going on, and a pane that did not hear the press tells its program of none (`Press::Theirs`). A pane that is closed, or put in another's place, is no one's to tell, and a pane that takes its place is
//! not that pane: the release is told to nobody. What AltGr typed is the case of it that is seen: let go of before the key, it says the key alone, and what the pane did with the press (the text, which told
//! no program of any key) is its own table's to say again for the release (`text_keys`), where the release is let go of or handed over. A PC only (`os_words::windows_keys`): what a Mac does is kept, where
//! nothing is written down.
//!
//! Two things make an owner that is written down untrue, and neither is guessed at. A key can be let go of where this app is not given the keyboard: no release comes, and the next press of the key, in a
//! window that is not a pane (the settings, a field), would be let go of to the pane of the old one. A press that is new, no repeat of a key that is held, is said by the root of every such window before the line
//! of the keyboard hears it (`arrived`), and it ends the old owner: the press that is here is no pane's until a pane says so (`reached`), and its release is told to nobody. And the layout can change while a key
//! is held, so that the release says another key than the press did, and no table of names can say which press it ends. The system says that the layout changed (`layout_changed`): each key that a pane heard is
//! let go of to that pane then, once, as it was pressed, and what is said of any key after that finds nothing written down, so it is told to nobody.

use super::TerminalView;
use gpui_kit::{App, EntityId, Global, Keystroke, Subscription, WeakEntity, Window};
use std::cell::RefCell;
use std::collections::HashMap;

/// More keys than a hand holds down at once: a table that grows to this keeps releases that never came. It gives up what no pane heard first, and starts over if that is not enough.
const MOST: usize = 64;

/// Who heard the press of a key that is down.
#[derive(Clone)]
enum Heard {
    /// No pane: the window took the press, or it is still on its way to a pane.
    Nobody,
    /// This pane's `key_down`. What the pane did with the press is its own table's to say (`text_keys`); the release is the pane's to tell, and no other's, wherever the keyboard is when it comes. The handle is
    /// weak, so that a pane that is gone is told of nothing and kept alive by nothing. The press is kept as the system gave it, for the release that the pane is told when the layout changes (`layout_changed`).
    By { pane: WeakEntity<TerminalView>, press: Keystroke },
}

thread_local! {
    /// The keys that are down, by name, on the thread of the windows (as the keymap's are): which pane heard the press of each, if one did.
    static DOWN: RefCell<HashMap<String, Heard>> = RefCell::new(HashMap::new());
}

/// The app has the interceptor, and hears that the layout changed.
struct Installed {
    _subscription: Subscription,
    _layout: Subscription,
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
    let layout = cx.on_keyboard_layout_change(layout_changed);
    cx.set_global(Installed { _subscription: subscription, _layout: layout });
}

/// A press of `key` came to the app: it is taken until a pane says that it heard it. A key that is down already is a repeat of it, or a press that no release came between, and says nothing new.
fn heard(key: &str) {
    DOWN.with(|down| {
        let mut down = down.borrow_mut();
        if down.len() >= MOST {
            // A key that is not written down is taken as one that no pane heard (`released`), so those go first, and the keys that a pane told of keep the release that is waited for.
            down.retain(|_, heard| matches!(heard, Heard::By { .. }));
            if down.len() >= MOST {
                down.clear();
            }
        }
        down.entry(key.to_string()).or_insert(Heard::Nobody);
    });
}

/// What a pane is to make of the press that it has in its `key_down` (`reached`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Press {
    /// The pane's: no pane heard the key before, or this one did. The pane does with it as it does with any press.
    Own,
    /// A repeat of a key that another pane heard, which the keyboard has left since: the old press going on. The pane's program never saw the key go down, so it is told of no repeat, and the key stays that pane's.
    Theirs,
}

/// The pane has the press `press` in its `key_down`, as the system gave it: what became of it is the pane's own table's to say (`text_keys`). A press is the pane's from here on. So is a repeat that no pane had
/// heard the press of, or that this pane had; a repeat of a key that another pane heard is that pane's still (`Press::Theirs`): the keyboard moved while the key was held, and the release goes to the pane that
/// heard the press.
pub(super) fn reached(press: &Keystroke, pane: &WeakEntity<TerminalView>, repeat: bool) -> Press {
    DOWN.with(|down| {
        let mut down = down.borrow_mut();
        let Some(heard) = down.get_mut(press.key.as_str()) else {
            return Press::Own;
        };
        if repeat && matches!(&*heard, Heard::By { pane: owner, .. } if owner != pane) {
            return Press::Theirs;
        }
        *heard = Heard::By { pane: pane.clone(), press: press.clone() };
        Press::Own
    })
}

/// A key goes down at the root of a window, before the line of the keyboard hears it, and nothing has told a pane of it yet. A press that is new, which the system does not say is held (`repeat`), ends what is
/// written down of the key: a pane that heard a press of it before has been left without its release (the key was let go of where this app had no keyboard), and the press that is here is no pane's until a
/// pane says that it heard it (`reached`). So the release of this press, in the settings or a field, is told to nobody, and not to the pane of the old one. A repeat is the press of an owner going on, and says nothing.
pub(super) fn arrived(key: &str, repeat: bool) {
    if repeat {
        return;
    }
    DOWN.with(|down| {
        if let Some(heard) = down.borrow_mut().get_mut(key) {
            *heard = Heard::Nobody;
        }
    });
}

/// Whose a release is (`released`).
pub(super) enum Release {
    /// The pane's own, or a Mac's, where nothing is written down: the pane tells its program as its own table says (`text_keys`).
    Own,
    /// No pane's: the press was taken before one could hear it, or the system kept it, or it never came to the app. No program is told.
    Nobody,
    /// Another pane heard the press, and the keyboard has left it for the pane that hears the release. The pane that heard it is told, if it is still there, and the pane that has the keyboard tells of none.
    Theirs(WeakEntity<TerminalView>),
}

/// `key` is let go of, to the pane `pane` that has the keyboard: whose release it is. The key is no longer down, so a release is told once. On a PC a key that is not written down is no pane's; elsewhere nothing is
/// written down, and every release is the pane's as it was.
pub(super) fn released(key: &str, pane: EntityId) -> Release {
    DOWN.with(|down| match down.borrow_mut().remove(key) {
        Some(Heard::By { pane: owner, .. }) if owner.entity_id() == pane => Release::Own,
        Some(Heard::By { pane: owner, .. }) => Release::Theirs(owner),
        Some(Heard::Nobody) => Release::Nobody,
        None if crate::os_words::windows_keys() => Release::Nobody,
        None => Release::Own,
    })
}

/// A key is let go of in `window`, wherever the keyboard is there (another pane, a field, nothing): a press that a pane heard is let go of to that pane, once, when the keyboard has left it. Said by the root of a
/// window, which hears every release before the line of the keyboard does, and so also where nothing in that line would carry it to the pane. A pane that has the keyboard hears the release itself (`released`)
/// and is left to; so is a key that no pane heard, which is no pane's to tell. A pane that is gone is told nothing, and its key is let go of.
pub(super) fn hand_over(keystroke: &Keystroke, window: &Window, cx: &mut App) {
    let key = keystroke.key.as_str();
    let owner = DOWN.with(|down| match down.borrow().get(key) {
        Some(Heard::By { pane, .. }) => Some(pane.clone()),
        _ => None,
    });
    let Some(owner) = owner else {
        return;
    };
    let Some(pane) = owner.upgrade() else {
        DOWN.with(|down| down.borrow_mut().remove(key));
        return;
    };
    if pane.read(cx).focus.contains_focused(window, cx) {
        return;
    }
    DOWN.with(|down| down.borrow_mut().remove(key));
    pane.update(cx, |pane, cx| pane.let_go(keystroke, false, cx));
}

/// The system says that the keyboard layout changed. A key that is held across it may be let go of under another name than the press had, and no one can say from the names which press that release ends, so none
/// is guessed: each key that a pane heard is let go of to that pane now, once, as it was pressed (the name that its program was told), and is no longer written down. The pane that has the keyboard is told of
/// nothing that it did not hear; a pane that is gone is told nothing; the presses that no pane heard stay no one's. What is said of any key after this finds nothing written down for it, and no program is told.
pub(super) fn layout_changed(cx: &mut App) {
    let mut held = Vec::new();
    DOWN.with(|down| {
        down.borrow_mut().retain(|_, heard| match heard {
            Heard::By { pane, press } => {
                held.push((pane.clone(), press.clone()));
                false
            }
            Heard::Nobody => true,
        });
    });
    for (pane, press) in held {
        let Some(pane) = pane.upgrade() else {
            continue;
        };
        pane.update(cx, |pane, cx| pane.let_go(&press, false, cx));
    }
}

/// No key is down: where a test that shares its thread with the others begins.
#[cfg(all(test, windows, feature = "offscreen"))]
pub(super) fn forget_all() {
    DOWN.with(|down| down.borrow_mut().clear());
}
