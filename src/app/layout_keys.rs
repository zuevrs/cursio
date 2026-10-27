//! The digit keys of the window on a keyboard that does not type the digit under Command (b314, `fix93_tern_faults` t5).
//!
//! `cmd-1` to `cmd-9` select a tab, and GPUI tells a press by the character that the key types under Command. On a US, a Turkish or a German
//! keyboard that is the digit; on a French AZERTY keyboard the key of `1` types `&`, which is the shortcut that the system's own menus give to
//! `cmd-1` there (a shortcut that cannot be typed as written moves to the key that makes the same place). `SelectTab` is in no menu, so the
//! system never moved it, and the window's keymap did not know the moved key: the nine worked on that keyboard only with Shift held, where the
//! key is told as the digit. The window binds the moved key beside the digit now, from the table that GPUI keeps for the layout in use
//! (`PlatformKeyboardMapper::get_key_equivalents`, Apple's own table of moved shortcuts), and binds again when the layout changes
//! (`on_keyboard_layout_change`). The digit stays bound as well: it is what Shift gives, and what has worked since the window had keys.

use super::*;
use gpui_kit::{App, Keystroke, NoAction};
use std::cell::RefCell;

thread_local! {
    /// The keys that the window bound for the layout in use, as `moved` wrote them: what the next binding takes out before it puts the new ones in.
    static BOUND: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The key that each digit moves to on the layout in use, as `(the keys to bind, the index of the tab)`. `equivalent` says what the layout
/// types under Command for a digit when it is not the digit itself (`None` for the layouts that type the digit: nothing moves there); `lead` is
/// the modifier that the window's shortcuts have (`cmd`, or `ctrl` when the keys are read swapped back, `swap_keys`).
pub(super) fn moved(equivalent: impl Fn(char) -> Option<char>, lead: &str) -> Vec<(String, usize)> {
    ('1'..='9')
        .zip(0usize..)
        .filter_map(|(digit, tab)| {
            // A digit that moves to a digit is another layout's number row and not a moved shortcut; leave it to the digit's own binding.
            let typed = equivalent(digit).filter(|typed| *typed != digit && !typed.is_ascii_digit())?;
            Some((format!("{lead}-{typed}"), tab))
        })
        .collect()
}

/// Whether a binding is one of the moved keys that were bound last time (the tab's and the palette's twin of it).
fn was_bound(binding: &gpui_kit::KeyBinding, before: &[Keystroke]) -> bool {
    let is_ours = binding.action().as_any().is::<SelectTab>() || binding.action().as_any().is::<NoAction>();
    is_ours && matches!(binding.keystrokes(), [stroke] if before.contains(stroke.inner()))
}

/// Puts the moved keys in the keymap, in place of the ones that were bound last time (none at the start): each selects its tab in the window,
/// and does nothing while the palette is open, as the digit's own key does not (the keys belong to the palette then).
pub(super) fn bind(cx: &mut App, moved: Vec<(String, usize)>) {
    let before = BOUND.with(|bound| bound.replace(moved.iter().map(|(keys, _)| keys.clone()).collect()));
    if !before.is_empty() {
        let before: Vec<Keystroke> = before.iter().filter_map(|keys| Keystroke::parse(keys).ok()).collect();
        let kept: Vec<gpui_kit::KeyBinding> =
            cx.key_bindings().borrow().bindings().filter(|binding| !was_bound(binding, &before)).cloned().collect();
        cx.clear_key_bindings();
        cx.bind_keys(kept);
    }
    let mut bindings = Vec::new();
    for (keys, tab) in &moved {
        bindings.push(KeyBinding::new(keys, SelectTab(*tab), Some("Workspace")));
        bindings.push(KeyBinding::new(keys, NoAction, Some("Palette")));
    }
    cx.bind_keys(bindings);
}

/// Binds the moved keys of the layout in use, and again each time the system says the layout is another. Called once, after the window's own
/// keys are bound (and swapped, where they are).
pub(super) fn follow(cx: &mut App) {
    rebind(cx);
    cx.on_keyboard_layout_change(rebind).detach();
}

fn rebind(cx: &mut App) {
    let lead = if swap_keys::on() { "ctrl" } else { "cmd" };
    let moved = moved(|digit| cx.keyboard_mapper().get_key_equivalents().and_then(|table| table.get(&digit).copied()), lead);
    bind(cx, moved);
}
