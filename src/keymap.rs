//! The keys of the window: which chord does what, and which key a person presses for it on the keyboard layout in use.
//!
//! `chord` is a chord as data (modifiers and key, read and written as GPUI writes them, drawn as a Mac draws them). `layout` is what a keyboard layout
//! types and the rule for the key that stands for a chord on it (`system` reads the layout in use from the system). The window binds the result
//! beside the chords themselves (`app/layout_keys.rs`), so a shortcut works on a French, German, Turkish, Russian, Dvorak or Colemak keyboard as it
//! does on a US one. What the terminal receives is `keys.rs` and is not here.

pub mod chord;
pub mod layout;
pub mod system;

#[cfg(test)]
pub(crate) mod layout_fixtures_tests;
#[cfg(test)]
mod layout_tests;
