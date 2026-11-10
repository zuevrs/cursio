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
//!
//! Windows has the same two faults and gets the same twins by a rule of its own (k3 of `build205`): a chord with Control or Alt, Shift and a sign (`ctrl-shift-]`) is
//! `ctrl-}` once pressed, on any layout, and a Russian, Greek or Hebrew layout types its own letters on the keys of the signs (`ctrl-ъ` is where `ctrl-]` is on a US
//! keyboard). The layout is read by `keymap::system::read_windows`, and `Layout::twin_of` knows the difference.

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
pub(super) fn twins(bindings: &[KeyBinding], library: usize, layout: &Layout, cx: &App) -> Vec<KeyBinding> {
    let os = cx.platform_info().os;
    let ours: Vec<&KeyBinding> = bindings.iter().skip(library).filter(|binding| binding.meta() != Some(TWIN)).collect();
    let mut wanted: Vec<(&KeyBinding, Vec<Chord>)> = Vec::new();
    for binding in &ours {
        let [stroke] = binding.keystrokes() else { continue };
        // The unbinding of a library key has no twin: there is nothing of the library's on the moved key to take away.
        if binding.action().as_any().is::<gpui_kit::Unbind>() {
            continue;
        }
        let Some(chord) = Chord::parse(&stroke.inner().unparse(os)) else { continue };
        wanted.push((binding, layout.twins_of(&chord)));
    }
    let mut made: Vec<KeyBinding> = Vec::new();
    // The first twin of every binding is bound before the second of any: a layout that swaps two keys (Hebrew has its brackets the other way round) would give the
    // second twin of one the first of the other. A Mac's layout has one twin at most, so for it this is the one round that it always was.
    for round in 0..wanted.iter().map(|(_, twins)| twins.len()).max().unwrap_or(0) {
        for (binding, twins) in &wanted {
            let Some(twin) = twins.get(round) else { continue };
            let written = twin.unparse();
            // A chord that another binding of the context has is not taken, and a twin that was made already is made once. The two are compared as chords:
            // GPUI spells the key of the system itself as the system does (`win` on Windows, `super` on Linux), and the twin is spelled `cmd`.
            let taken = |other: &KeyBinding| {
                matches!(other.keystrokes(), [other_stroke] if Chord::parse(&other_stroke.inner().unparse(os)).as_ref() == Some(twin)) && other.predicate() == binding.predicate()
            };
            if ours.iter().any(|other| taken(other)) || made.iter().any(taken) {
                continue;
            }
            if let Ok(copy) = KeyBinding::load(&written, binding.action().boxed_clone(), binding.predicate(), false, binding.action_input(), cx) {
                made.push(copy.with_meta(TWIN));
            }
        }
    }
    made
}

/// Puts the twins for `layout` in the keymap, in place of the ones that were bound last time (none at the start). With no layout (a platform that
/// cannot be asked) there are none, and the keymap is as `bind_keys` left it.
pub(super) fn install(cx: &mut App, library: usize, layout: Option<&Layout>) {
    let before: Vec<KeyBinding> = cx.key_bindings().borrow().bindings().cloned().collect();
    let kept: Vec<KeyBinding> = before.iter().filter(|binding| binding.meta() != Some(TWIN)).cloned().collect();
    let fresh = layout.map(|layout| twins(&kept, library, layout, cx)).unwrap_or_default();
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
    // On Windows the layout is read another way (`system::read_windows`) and has its own twins: the key of a sign with Shift, and the key where a Russian, Greek or
    // Hebrew layout has its own letter in the place of a sign (`Layout::twin_of`, k3 of `build205`). It is for the twins only; the prefix reads the layout above.
    let twinned = layout.or_else(crate::keymap::system::read_windows);
    install(cx, LIBRARY.get(), twinned.as_ref());
}
