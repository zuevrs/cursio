//! The field of glyphs behind the room of an empty Thread: a grid of letters and digits in the quietest ink, re-rolled over time, in which a few soft
//! patches light, travel outwards and fade. The study is `design30_thread_glyph_field` (the owner's «хочу как на видео сделать фон для треда»); this is its
//! way A: the room of a Thread that has no message yet, the first message takes it away in 400 ms, and the key `thread_background` (`glyphs`, the default,
//! or `off`) turns it off.
//!
//! It is built in four slices that mirror the corner creature's (`mascot`): `engine` is the field's life as arithmetic of a seed and a time (a cell and an
//! instant in, the letter it shows and how lit it is out), `rhythm` decides WHICH moment is shown and what asks the window for a frame (it moves only while the
//! window is in front and the pane has the keyboard, rests after twenty seconds of quiet and then asks for nothing), `wake` keeps what the pointer has done
//! (the field answers it: a ring begins at the pointer's place and travels out, as in the owner's video, `build246_glyph_field_pointer`), and `paint` is
//! the one canvas under everything that draws it, with the inks.

use crate::config::ThreadBackground;

/// The field's life as arithmetic.
pub(super) mod engine;
/// The layer that paints the field, and the inks it is painted in.
pub(super) mod paint;
/// When the field moves and when it rests, and what asks the window for a frame.
pub(super) mod rhythm;
/// What the pointer has done over the pane: the rings it sends out and how much of the field it holds.
pub(super) mod wake;

/// What the process draws behind an empty Thread: the setting `thread_background`, which the window sets when it starts and again when the file changes
/// (as it does the marks' look, `mark::set_shell_icons`), so that a frame never reads the config file. A test has one for each thread, as the marks do.
#[cfg(not(test))]
static BACKGROUND: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

#[cfg(test)]
std::thread_local! {
    static BACKGROUND: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// Tells the Threads what the setting says now.
pub fn set_background(setting: ThreadBackground) {
    let raw = matches!(setting, ThreadBackground::Off) as u8;
    #[cfg(not(test))]
    BACKGROUND.store(raw, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    BACKGROUND.with(|slot| slot.set(raw));
}

/// What the setting says.
pub fn background() -> ThreadBackground {
    #[cfg(not(test))]
    let raw = BACKGROUND.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    let raw = BACKGROUND.with(std::cell::Cell::get);
    if raw == 0 { ThreadBackground::Glyphs } else { ThreadBackground::Off }
}
