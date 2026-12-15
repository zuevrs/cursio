//! A key that is held down is sent again and again by the system, and the window hears each repeat as a press. `KeyDownEvent::is_held` is the only mark of it, and only the listeners
//! of the elements are shown it: the interceptors of the window and the key bindings come first and are given the keystroke alone. For the keys that put a thing away or turn a surface on
//! and off that is a fault: a held Escape put away the menu, then the card under it, then the line under the card, and a held shortcut of the palette opened it and shut it again.
//!
//! ONE interceptor on the whole app (`install`) keeps, for each window, the table of the keys that are down. A press of a key that is still down, and that comes soon after the last press of it, is the
//! system's repeat and no second press of a hand: the interceptor takes the repeat of Escape and of a key that turns a surface on and off for itself, so that no binding and no
//! listener hears it, and tells the others that put something away (`repeats`). The system does not tell a window that a key was let go of while Command is held, so a chord is told by its
//! rhythm alone and a key with no modifier by its release too. The root of a window tells the table when a key is let go of (`released`), and when the system says that a press is
//! held (`heard`), which also drops a held Escape from the listeners that the interceptor cannot reach. Arrows and the other keys are not touched: they repeat, and so does Backspace in a
//! field; only the Backspace that would leave a page of the palette asks (`palette.rs`).
//!
//! A person's session is judged from the first press of a window whose root has told the table that it hears the keys (`heard`, `released`): every Mac repeats keys, so the first repeat of the very first hold
//! of a session is taken as the repeat it is, and not as one more press of a hand that puts one more layer away or turns a surface on and off once more. A scripted run and a test send presses and no
//! releases, and the second Escape of a script is a press of its own: there nothing is taken in a window until the system has said once, by `is_held`, to the root of THAT window that it repeats keys.
//! A window that does not tell the table when a key is let go of (the first screen, a window of a few buttons) is never judged at all. A press that the app makes itself (`synthetic`: a chord given back to the window, a chord that was kept from a page) is no press of a hand and is not entered.

use crate::actions::{
    ToggleActivityFilter, ToggleAppearance, ToggleFiles, ToggleFilesFill, ToggleFullScreen, TogglePalette, ToggleSecureKeyboardEntry, ToggleSessions, ToggleTabLayout, ToggleTabList,
};
use crate::widgets;
use gpui_kit::{App, Global, KeyDownEvent, Keystroke, Modifiers, Subscription, Window, WindowId};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How soon after the last press of a key that is down the next one is the system's repeat: the first repeat comes after the pause that the person set (about 0.4 s as it comes) and the
/// rest every few tens of milliseconds. A key that has been "down" for longer than this without a press was most likely let go of where the window could not hear it, and its next press is
/// a press of its own, so that a release that was lost costs one second and not a key that does nothing.
const CHAIN: Duration = Duration::from_millis(1000);

/// The same for a chord: a window is not told that a key was let go of while Command is held, so only the rhythm says that a chord is held down, and a press of it that comes later than this
/// is a press of its own (`workspace::confirm::KEY_CHAIN` is the same number for the same reason). A pause longer than this makes the first repeat of a hold a press, as it would be for a hand.
const CHORD_CHAIN: Duration = Duration::from_millis(700);

/// The keys that are down, and what was made of the press that is being given to the window.
#[derive(Default)]
struct Keys {
    /// The root of the window has told the table that it hears the keys, so a key that is let go of is heard to be: a window that tells nothing is never judged.
    wired: bool,
    /// The system repeats keys, so a release is to be waited for: a person's session is taken to from the start (`of_a_run`), a scripted run or a test waits until a press is marked as held.
    armed: bool,
    /// The keys that are down, by name, with when the last press of each came and the modifiers it came with.
    down: HashMap<String, (Instant, Modifiers)>,
    /// The press that the interceptor heard last, and whether it was a repeat: what the others ask for in the same dispatch (`repeats`).
    verdict: Option<(String, bool)>,
}

impl Keys {
    /// The table of a window as the run is. A person's session repeats keys from its first press, as every Mac does; a scripted run or a test (`driven`: `flavour::scripted`) sends presses and no releases,
    /// and waits until the system says that a press is held.
    fn of_a_run(driven: bool) -> Keys {
        Keys { armed: !driven, ..Keys::default() }
    }

    /// The root of the window has told the table that it hears the keys.
    fn wire(&mut self) {
        self.wired = true;
    }

    /// A press of `key` with `modifiers` at `now`: true when it is a repeat of one that is still down. The key is down from now on.
    fn press(&mut self, key: &str, modifiers: Modifiers, now: Instant) -> bool {
        let within = if modifiers.modified() { CHORD_CHAIN } else { CHAIN };
        let repeat = self.wired && self.armed && self.down.get(key).is_some_and(|(last, with)| *with == modifiers && now.saturating_duration_since(*last) < within);
        self.down.insert(key.to_string(), (now, modifiers));
        self.verdict = Some((key.to_string(), repeat));
        repeat
    }

    /// The system says that a press of `key` is held: it repeats keys, and the key is down whatever the table heard before.
    fn held(&mut self, key: &str, modifiers: Modifiers, now: Instant) {
        self.wired = true;
        self.armed = true;
        self.down.insert(key.to_string(), (now, modifiers));
    }

    /// `key` is let go of.
    fn released(&mut self, key: &str) {
        self.wired = true;
        self.down.remove(key);
    }

    /// Whether the press that was heard last is `key`'s and was a repeat.
    fn repeats(&self, key: &str) -> bool {
        self.verdict.as_ref().is_some_and(|(last, repeat)| *repeat && last == key)
    }
}

thread_local! {
    /// The keys of each window, on the thread of the windows (as everything of the keymap is, `keymap::live`): a person's hand is on one window at a time, and what one window heard of the system's repeats
    /// says nothing of another.
    static KEYS: RefCell<HashMap<WindowId, Keys>> = RefCell::new(HashMap::new());
    /// Whether a press that the app makes itself is being given to the window.
    static SYNTHETIC: Cell<bool> = const { Cell::new(false) };
}

/// What the table holds for a window that has closed goes with it: no window that is opened later is given its number, so a table that stayed was kept for as long as the app ran.
fn forget_window(window: WindowId) {
    KEYS.with(|all| all.borrow_mut().remove(&window));
}

/// Runs `work` on the keys of `window`. A script or a test (`flavour::scripted`) sends presses and no releases, so what a person's hand does with a key is not to be judged from them.
fn with_keys<T>(window: &Window, work: impl FnOnce(&mut Keys) -> T) -> T {
    let id = window.window_handle().window_id();
    KEYS.with(|all| work(all.borrow_mut().entry(id).or_insert_with(|| Keys::of_a_run(crate::flavour::scripted()))))
}

/// The app has the interceptor.
struct Installed {
    _subscription: Subscription,
}

impl Global for Installed {}

/// Puts the interceptor on the app, once. It has to be put on before the interceptors of the windows are, as it is the first to see a press: they ask it (`repeats`) what it made of the press.
pub fn install(cx: &mut App) {
    if cx.has_global::<Installed>() {
        return;
    }
    let subscription = cx.intercept_keystrokes(|event, window, cx| {
        let keystroke = &event.keystroke;
        // A tap of a modifier is told as a keystroke too, and is no key that is down.
        if SYNTHETIC.with(Cell::get) || matches!(keystroke.key.as_str(), "shift" | "control" | "alt" | "platform" | "function") {
            return;
        }
        let repeat = with_keys(window, |keys| keys.press(&keystroke.key, keystroke.modifiers, widgets::now()));
        if repeat && takes(keystroke, window, cx) {
            cx.stop_propagation();
        }
    });
    cx.set_global(Installed { _subscription: subscription });
    cx.on_window_closed(|_, window| forget_window(window)).detach();
}

/// The first listener of a window's root, for every press: a press that the system says is held (`KeyDownEvent::is_held`) tells the table that it repeats keys, and a held Escape goes no
/// further, so that what is listening for it under the root hears it once. It is also heard when an interceptor has taken the press: the first listener of a window is still called then.
pub fn heard(event: &KeyDownEvent, window: &Window, cx: &mut App) {
    if !event.is_held {
        with_keys(window, Keys::wire);
        return;
    }
    with_keys(window, |keys| keys.held(&event.keystroke.key, event.keystroke.modifiers, widgets::now()));
    if is_escape(&event.keystroke) {
        cx.stop_propagation();
    }
}

/// The first listener of a window's root, for every key that is let go of.
pub fn released(window: &Window, keystroke: &Keystroke) {
    with_keys(window, |keys| keys.released(&keystroke.key));
}

/// Whether the press that is being given to the window (the one the interceptor heard last) is the system's repeat of a key that is still down. A handler that puts something away, or
/// leaves a page, asks this of its own keystroke before it acts, and does nothing when it is true.
pub fn repeats(window: &Window, keystroke: &Keystroke) -> bool {
    with_keys(window, |keys| keys.repeats(&keystroke.key))
}

/// Gives `press` a press that the app makes itself (a chord given back to the window, a chord that was kept from a page): it is no press of a hand, and no key stays down for it.
pub fn synthetic<T>(press: impl FnOnce() -> T) -> T {
    let before = SYNTHETIC.with(|synthetic| synthetic.replace(true));
    let result = press();
    SYNTHETIC.with(|synthetic| synthetic.set(before));
    result
}

fn is_escape(keystroke: &Keystroke) -> bool {
    keystroke.key == "escape" && !keystroke.modifiers.modified()
}

/// Whether a repeat of this press is not given to the window: Escape, and the key of a command that turns a surface on and off, which each repeat would turn again.
fn takes(keystroke: &Keystroke, window: &Window, cx: &App) -> bool {
    is_escape(keystroke) || toggles(keystroke, window, cx)
}

/// Whether the keymap gives this press, as the window is now, to a command that turns something on and off. The command is the one that the press would run (`Keymap::bindings_for_input`,
/// with the rows that quiet or take away a key, as the dispatch reads it): `Window::possible_bindings_for_input` lists only the bindings that a longer sequence of keys would complete, and
/// never one that a single press completes, as the key of every command here is.
fn toggles(keystroke: &Keystroke, window: &Window, cx: &App) -> bool {
    if !keystroke.modifiers.modified() {
        return false;
    }
    let (given, _) = cx.key_bindings().borrow().bindings_for_input(std::slice::from_ref(keystroke), &window.context_stack());
    given.first().is_some_and(|binding| {
        let action = binding.action().as_any();
        action.is::<TogglePalette>()
            || action.is::<ToggleSessions>()
            || action.is::<ToggleFiles>()
            || action.is::<ToggleFilesFill>()
            || action.is::<ToggleTabList>()
            || action.is::<ToggleTabLayout>()
            || action.is::<ToggleAppearance>()
            || action.is::<ToggleActivityFilter>()
            || action.is::<ToggleFullScreen>()
            || action.is::<ToggleSecureKeyboardEntry>()
    })
}

#[cfg(test)]
mod tests;

#[cfg(all(test, feature = "offscreen"))]
mod closed_window_tests;
