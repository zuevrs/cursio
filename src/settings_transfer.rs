//! Carrying a person's own settings from one computer to another, as one file that they save and open themselves: the look of the window, the font and cursor of the Terminal, and the
//! keys they changed, between a Mac and a Windows PC (Settings, General, Move settings).
//!
//! What was there to build on (read before this was written, so that none of it is made twice):
//! - `config.toml` is the one file of a person's settings. `config_edit::apply` changes it in place and keeps what a person wrote there (the comments, the order, the keys that this Cursio does
//!   not know), and reads the result back through `Config::parse` before it is allowed to stand; `config_edit::save_in` puts it on disk whole or not at all, under the folder's lock
//!   (`install::rewrite_keeping_first`). The Settings rows write through `Pick::changes`; this writes through the same `Change` values, so a setting that arrives is the one a row would have left.
//! - What may be a shortcut on each computer is the Keyboard page's (`keymap::edit`: the keys Windows keeps, a key a program in a pane is given, a chord that two commands would share, and
//!   `keymap::reserved` for the keys a Mac keeps); a key that arrives is held to the same rules, and the same words say what is wrong.
//! - The themes that a person made or imported are files, with the theme archive; a look travels here by its name only.
//! - Bringing in the settings of another terminal (`import.rs`, `import_ui.rs`) is the pattern for a copy that is made and can be undone: a record of what was written, and an undo that
//!   touches only what is still what the import wrote.
//!
//! The parts: `allow` (the lists of what may travel, and the values each takes), `keys` (the commands that may travel and a key said so that it means the same on both computers), `file`
//! (the file: made from a person's settings, and read strictly), `preview` (what would change on this computer, row by row, with what is unsupported or in the way), `apply`
//! (the ticked rows, checked again under the lock, written in one piece, and undone without touching what was changed after), `target` (which settings file a way back was kept for, so that it is
//! used by that file and by no other, and the last look at the name of the file before a write).

pub mod allow;
pub mod apply;
pub mod file;
pub mod keys;
pub mod preview;
pub mod target;

#[cfg(test)]
mod allow_tests;
#[cfg(test)]
mod apply_tests;
#[cfg(test)]
mod file_tests;
#[cfg(test)]
pub(crate) mod fixtures_tests;
#[cfg(test)]
mod keys_tests;
#[cfg(test)]
mod mixed_tests;
#[cfg(test)]
mod order_tests;
#[cfg(test)]
mod preview_tests;
#[cfg(test)]
mod target_tests;
#[cfg(test)]
mod undo_held_tests;
#[cfg(test)]
mod undo_race_tests;
#[cfg(test)]
mod undo_target_tests;

/// The kinds of computer a settings file is written on or read on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Mac,
    Windows,
}

impl Platform {
    /// The computer this window runs on, as the keymap tells it (`os_words::windows_keys`: the real system, and a test that says it is a PC).
    pub fn here() -> Platform {
        if crate::os_words::windows_keys() { Platform::Windows } else { Platform::Mac }
    }

    /// What a file says, and never changes.
    pub const fn word(self) -> &'static str {
        match self {
            Platform::Mac => "mac",
            Platform::Windows => "windows",
        }
    }

    pub fn from_word(word: &str) -> Option<Platform> {
        [Platform::Mac, Platform::Windows].into_iter().find(|platform| platform.word() == word)
    }

    pub const fn is_pc(self) -> bool {
        matches!(self, Platform::Windows)
    }
}
