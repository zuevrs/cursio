//! Tapping a modifier twice (k6 of `build83_keys_layer`): a command may be bound to a double tap of Command, Option, Control or Shift, as `double-cmd`
//! in the file. A tap is a modifier pressed and let go with no other key between, which is what the window is told as a key named for the modifier
//! (`platform`, `alt`, `control`, `shift`: GPUI says it when the modifier is let go alone), and a double tap is two of the same within `DOUBLE`
//! with no other key between them.
//!
//! This is the arithmetic and holds no window: the time is given by whoever asks, so a test steps it by hand and never sleeps. `listen.rs` reads the
//! presses and runs the command, and the Keyboard page records a double tap with the same `Taps`.
//!
//! It works in Cursio's own windows only. A double tap of a key that no window has focus for (the quick-entry bar from another app) would need the
//! system to hand every key to Cursio, which is a permission (Accessibility or Input Monitoring) that Cursio does not ask for, so the global hotkeys
//! (`[hotkey]`, `[quick_entry]`) stay chords and no double tap is global.

use super::chord::Mods;
use std::time::{Duration, Instant};

/// How long apart the two taps may be. Short enough that two taps made for two reasons are never one, long enough for a hand that is not hurrying.
pub const DOUBLE: Duration = Duration::from_millis(300);

/// A modifier that can be tapped twice. The function key is not one: it is not on every keyboard and the system keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tap {
    Cmd,
    Alt,
    Ctrl,
    Shift,
}

impl Tap {
    pub const ALL: [Tap; 4] = [Tap::Cmd, Tap::Alt, Tap::Ctrl, Tap::Shift];

    /// The word the file has after `double-`.
    pub fn word(self) -> &'static str {
        match self {
            Tap::Cmd => "cmd",
            Tap::Alt => "alt",
            Tap::Ctrl => "ctrl",
            Tap::Shift => "shift",
        }
    }

    /// The modifier as the key map holds it.
    fn mods(self) -> Mods {
        match self {
            Tap::Cmd => Mods { cmd: true, ..Mods::NONE },
            Tap::Alt => Mods { alt: true, ..Mods::NONE },
            Tap::Ctrl => Mods { ctrl: true, ..Mods::NONE },
            Tap::Shift => Mods { shift: true, ..Mods::NONE },
        }
    }

    /// How the key is drawn on the keys of the system the window runs on: a Mac's glyph, and on a PC the word on its cap (`Mods::glyphs`).
    pub fn glyph(self) -> String {
        self.glyph_as(super::windows::windows_keys())
    }

    /// `glyph` for a window of a PC (`pc`) or not, so that one test says both.
    pub fn glyph_as(self, pc: bool) -> String {
        if pc { self.mods().pc_words() } else { self.mods().mac_glyphs() }
    }

    /// A double tap of the key as a person reads it: the glyph twice on a Mac (`⌘⌘`), and `Double Shift` on a PC, where two words that run together would read as one.
    pub fn twice(self) -> String {
        self.twice_as(super::windows::windows_keys())
    }

    /// `twice` for a window of a PC (`pc`) or not, so that one test says both.
    pub fn twice_as(self, pc: bool) -> String {
        let key = self.glyph_as(pc);
        if pc { tr_f!("Double {key}", key = key) } else { format!("{key}{key}") }
    }

    /// The key that the window is told when the modifier is let go alone.
    pub fn key(self) -> &'static str {
        match self {
            Tap::Cmd => "platform",
            Tap::Alt => "alt",
            Tap::Ctrl => "control",
            Tap::Shift => "shift",
        }
    }

    /// The modifier a word of the file names: GPUI's own spellings are taken, so `double-option` is `double-alt`.
    pub fn parse(word: &str) -> Option<Tap> {
        match word.trim().to_ascii_lowercase().as_str() {
            "cmd" | "command" | "super" => Some(Tap::Cmd),
            "alt" | "option" | "opt" => Some(Tap::Alt),
            "ctrl" | "control" => Some(Tap::Ctrl),
            "shift" => Some(Tap::Shift),
            _ => None,
        }
    }

    /// The modifier that a key of the window is, when it is the key of a lone modifier.
    pub fn of_key(key: &str) -> Option<Tap> {
        Tap::ALL.into_iter().find(|tap| tap.key() == key)
    }
}

/// Whether a second tap at `now` is close enough to a first at `first`.
pub fn is_double(first: Instant, now: Instant) -> bool {
    now.saturating_duration_since(first) <= DOUBLE
}

/// The last tap and when it was, so that the next one can say whether it is the second. A window's, and a press in another window starts over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Taps {
    last: Option<(Tap, Instant)>,
}

impl Taps {
    /// What a press does to the count: the second tap of the same modifier within `DOUBLE` says which modifier was tapped twice. Any key that is
    /// not a modifier tapped alone, the function key included, starts the count over: a double tap has no other key between its taps.
    pub fn press(&mut self, key: &str, now: Instant) -> Option<Tap> {
        let Some(tap) = Tap::of_key(key) else {
            self.last = None;
            return None;
        };
        let doubled = self.last.take().is_some_and(|(first, at)| first == tap && is_double(at, now));
        if doubled {
            return Some(tap);
        }
        self.last = Some((tap, now));
        None
    }

    /// The count starts over.
    pub fn reset(&mut self) {
        self.last = None;
    }

    /// The modifier that was tapped once, and is waited on for a second tap at `now`.
    #[cfg(test)]
    pub fn waiting(&self, now: Instant) -> Option<Tap> {
        self.last.filter(|(_, at)| is_double(*at, now)).map(|(tap, _)| tap)
    }
}
