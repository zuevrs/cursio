//! The chords of Alt on a key that is a dead key on the layout in use (rule 8 of `windows.rs`).
//!
//! A key that makes an accent which waits for its letter (the acute and the grave accent of a German keyboard, the diaeresis of a French one, Shift and the `w` of a Greek one) is a dead key, and the system says so with
//! every press of it, whatever else is held (`prefer_character_input`, which GPUI reads off `ToUnicode`). A window that has a place for text in the focus (a pane, a field, the line of a Thread) then takes the press for
//! text and does not look in the keymap at all. That is right for the key alone and with Shift, where the accent is for the letter that comes after it. It is wrong with Alt: Alt with a key is a chord on every other
//! key, and the table has chords on the keys that some layouts make dead. The twin of Interface size: bigger (`alt-shift-=`) is Alt and the grave accent on a German keyboard, the twin of Previous computer
//! (`alt-shift-[`) is Alt and the diaeresis on a French one, and Close tab (`alt-shift-w`) is Alt, Shift and the `w` that a Greek keyboard makes an accent with. On those layouts the chord worked nowhere that a person
//! types, and nothing said so.
//!
//! The window's root hears the press first (it is a listener of the capture phase, which GPUI calls also where it prefers the text) and runs the chord that the keymap has for the press where the focus is. The press goes
//! no further then, and a press that the window handled is not translated again by the system, so no accent is left waiting for the next letter. What the keymap has no chord for is left as it was: the pane sends its
//! Escape and the key, and a field has the character.
//!
//! Alt is the only modifier that this is for. Control with Alt is AltGr, which is text that the layout has and never a chord (`edit::altgr_types`, and rule 4 of `windows.rs`: the table has no chord of it). Control alone is a
//! code that a program in a pane is given and the editing of a field of the library, and the few presses of it that Hebrew makes text (the direction marks) have no chord in the table.

use super::windows::windows_keys;
use gpui_kit::{App, KeyDownEvent, Window};

/// Whether a press is Alt, with Shift or not, that the system calls text: the press of a dead key with Alt held. Only a PC reads a press so (`windows_keys`).
pub fn is_a_chord(event: &KeyDownEvent) -> bool {
    let held = &event.keystroke.modifiers;
    windows_keys() && event.prefer_character_input && held.alt && !held.control && !held.platform && !held.function
}

/// Runs the chord that the keymap has for a press of `is_a_chord`'s where the focus is, and stops the press there. The command is run as GPUI runs the bindings of a press that it does not prefer to the text: the
/// bindings that the keymap finds in the contexts of the focus, in its order, the first that an action is listening for on the way to the focus. A press that no binding has, or that no action listens for, is left to go on.
pub fn heard(event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
    if !is_a_chord(event) {
        return;
    }
    let keymap = cx.key_bindings();
    let (found, pending) = keymap.borrow().bindings_for_input(std::slice::from_ref(&event.keystroke), &window.context_stack());
    // A chord of more presses that this one begins is the window's to wait for, which it does before any listener is called; and a press that comes while one is waited for is matched with the ones before it, as a
    // whole, which is no lookup of this press alone.
    if pending || window.has_pending_keystrokes() {
        return;
    }
    let Some(binding) = found.iter().find(|binding| window.is_action_available(binding.action(), cx)) else {
        return;
    };
    window.dispatch_action(binding.action().boxed_clone(), cx);
    cx.stop_propagation();
}
