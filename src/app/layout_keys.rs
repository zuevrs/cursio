//! The window's shortcuts on a keyboard that does not type them as written (b314 for the digits; k1 of `build83_keys_layer` for every command chord).
//!
//! GPUI tells a key press by the character that the key types, so a chord of the keymap works only where some key types its character under the
//! modifiers it names. `cmd-1` to `cmd-9` do not on a French AZERTY keyboard (the key of `1` types `&`), `cmd-[` and `cmd-]` do not on a French,
//! a German or a Turkish Q one, and a chord with a sign and Shift in it (`cmd-shift-]`) does not on ANY keyboard, because the press arrives as
//! `cmd-}`: it reached the person only through a menu, which AppKit matches its own way, and a command with no menu item never did. The window binds a
//! TWIN of each such chord beside it: the chord that the key which stands for it on the layout in use arrives as, by the rule that Apple's own menus
//! keep (`keymap/layout.rs` has the rule and the arithmetic; the layout is read from the system, `keymap/system.rs`, with the table of moved shortcuts
//! that GPUI keeps for it, `PlatformKeyboardMapper::get_key_equivalents`). The chord itself stays bound, so what worked still does. The twins are
//! bound again when the system says the layout is another (`on_keyboard_layout_change`); each carries a mark, so that the next time takes the old
//! ones out.
//!
//! A twin is made for every binding of the window itself (not the component library's, which are its text fields' own) that holds Command or
//! Control with a character key, in the context of the binding it twins, so the palette's quiet keys and the field's are followed too, and a twin
//! never takes a chord that another binding of the same context already has.

use super::*;
use crate::keymap::{chord::Chord, layout::Layout};
use gpui_kit::{App, KeyBindingMetaIndex};
use std::cell::Cell;
use std::collections::HashMap;

/// The mark of a binding that was made here ("twin" in ASCII): what the next binding takes out before it puts the new ones in.
const TWIN: KeyBindingMetaIndex = KeyBindingMetaIndex(0x7477_696e);

thread_local! {
    /// How many bindings were in the keymap before the window's own: the component library's, which are left alone.
    static LIBRARY: Cell<usize> = const { Cell::new(0) };
}

/// The twins of the window's own bindings on `layout`, to be bound after them, each with its mark. `bindings` is the whole keymap in its order,
/// `library` how many of its first bindings are the component library's, and the twins that are in it from before are ignored.
pub(super) fn twins(bindings: &[KeyBinding], library: usize, layout: &Layout) -> Vec<KeyBinding> {
    let ours: Vec<&KeyBinding> = bindings.iter().skip(library).filter(|binding| binding.meta() != Some(TWIN)).collect();
    let mut made: Vec<KeyBinding> = Vec::new();
    for binding in &ours {
        let [stroke] = binding.keystrokes() else { continue };
        // The unbinding of a library key has no twin: there is nothing of the library's on the moved key to take away.
        if binding.action().as_any().is::<gpui_kit::Unbind>() {
            continue;
        }
        let Some(chord) = Chord::parse(&stroke.inner().unparse()) else { continue };
        let Some(twin) = layout.twin_of(&chord) else { continue };
        let written = twin.unparse();
        // A chord that another binding of the context has is not taken, and a twin that was made already is made once. The two are compared as chords:
        // GPUI spells the key of the system itself as the system does (`win` on Windows, `super` on Linux), and the twin is spelled `cmd`.
        let taken = |other: &KeyBinding| {
            matches!(other.keystrokes(), [other_stroke] if Chord::parse(&other_stroke.inner().unparse()).as_ref() == Some(&twin)) && other.predicate() == binding.predicate()
        };
        if ours.iter().any(|other| taken(other)) || made.iter().any(taken) {
            continue;
        }
        if let Ok(copy) = KeyBinding::load(&written, binding.action().boxed_clone(), binding.predicate(), false, binding.action_input(), &gpui_kit::DummyKeyboardMapper) {
            made.push(copy.with_meta(TWIN));
        }
    }
    made
}

/// Puts the twins for `layout` in the keymap, in place of the ones that were bound last time (none at the start). With no layout (a platform that
/// cannot be asked) there are none, and the keymap is as `bind_keys` left it.
pub(super) fn install(cx: &mut App, library: usize, layout: Option<&Layout>) {
    let before: Vec<KeyBinding> = cx.key_bindings().borrow().bindings().cloned().collect();
    let kept: Vec<KeyBinding> = before.iter().filter(|binding| binding.meta() != Some(TWIN)).cloned().collect();
    let fresh = layout.map(|layout| twins(&kept, library, layout)).unwrap_or_default();
    if kept.len() != before.len() {
        cx.clear_key_bindings();
        cx.bind_keys(kept);
    }
    cx.bind_keys(fresh);
}

/// The layout in use, as the system has it and GPUI's mapper has its table of moved shortcuts; none where the system cannot be asked.
pub(super) fn in_use(cx: &App) -> Option<Layout> {
    let moved: HashMap<char, char> = cx.keyboard_mapper().get_key_equivalents().map(|table| table.iter().map(|(from, to)| (*from, *to)).collect()).unwrap_or_default();
    crate::keymap::system::read(moved)
}

/// Binds the twins for the layout in use, and again each time the system says the layout is another. Called once, after the window's own keys are
/// bound (and swapped, where they are); `library` is how many bindings were in the keymap before them.
pub(super) fn follow(cx: &mut App, library: usize) {
    LIBRARY.set(library);
    rebind(cx);
    cx.on_keyboard_layout_change(rebind).detach();
}

/// How many bindings of the keymap are the component library's, which a new binding of the window's own keys leaves where they are.
pub(super) fn library() -> usize {
    LIBRARY.get()
}

/// The twins for the layout in use, put in the keymap again: what the layout's change, and a change of the keys themselves (`keymap::apply`), ask for.
pub(crate) fn rebind(cx: &mut App) {
    let layout = in_use(cx);
    // The prefix is compared as it arrives on this layout (`keymap::listen`).
    crate::keymap::live::layout_is(layout.clone());
    install(cx, LIBRARY.get(), layout.as_ref());
}
