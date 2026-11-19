//! The field of glyphs behind the room of an empty Thread: a grid of letters and digits in the quietest ink, thicker and a little larger toward the rim of the
//! room than where the Thread's words stand, whose letters change by slow waves that cross the pane and which breathes once in nine seconds, in which a few
//! soft patches light, swell, travel outwards and fade (design37, the owner's «сделать более премиальной»: the depth, the waves and the breath are its way A).
//! The study is `design30_thread_glyph_field` (the owner's «хочу как на видео сделать фон для треда»); this is its way A: the room of a Thread that has no
//! message yet, the first message takes it away in 400 ms, and the key `thread_background` (`glyphs`, the default, `off`, or one of the three pictures that
//! `chat_ui::backdrops` draws by the same clock: `aurora`, `dots`, `dusk`) says what stands there instead.
//!
//! It is built in five slices: `engine` is the field's life as arithmetic of a seed and a time (a cell and an
//! instant in, the letter it shows and how lit it is out), `rhythm` decides WHICH moment is shown and what asks the window for a frame (it moves only while the
//! window is in front and the pane has the keyboard, rests after twenty seconds of quiet and then asks for nothing), `wake` keeps what the clicks have done
//! (the field answers a click on the room: a ring begins at the place of the click and travels out, as in the owner's video, `build246_glyph_field_pointer`),
//! `paint` is the one canvas under everything that draws it, with the inks, and `surface` is the ground under the letters (a soft lift from the top of the room
//! to its foot and a thin light along its top edge: the owner's A949h, "the background is simple"; the glow that stood behind the composer for a day is out, his
//! A998b) which, unlike the letters, is the same in a frame that moves and in one that stands still.

use crate::config::ThreadBackground;

/// The field's life as arithmetic.
pub(super) mod engine;
/// The layer that paints the field, and the inks it is painted in.
pub(super) mod paint;
/// When the field moves and when it rests, and what asks the window for a frame.
pub(super) mod rhythm;
/// The ground under the letters: the lift and the rim.
pub(super) mod surface;
/// What the clicks have done over the pane: the rings they send out.
pub(super) mod wake;
/// The table that asks the strongest ink of the whole show of every scheme's words.
#[cfg(test)]
mod legibility_tests;

/// What the process draws behind an empty Thread: the setting `thread_background`, which the window sets when it starts and again when the file changes
/// (as it does the marks' look, `mark::set_shell_icons`), so that a frame never reads the config file. A test has one for each thread, as the marks do.
/// It is kept as the setting itself, the word of one of the five or the key of a plugin's scene, and NOT as a place in the list of `backdrops`: that list grows and shrinks as plugins are
/// turned on and off (b2695), and a place in it would then point at another background. A slot that was never set holds the field of glyphs.
#[cfg(not(test))]
static BACKGROUND: std::sync::RwLock<Option<ThreadBackground>> = std::sync::RwLock::new(None);

#[cfg(test)]
std::thread_local! {
    static BACKGROUND: std::cell::RefCell<Option<ThreadBackground>> = const { std::cell::RefCell::new(None) };
}

/// Tells the Threads what the setting says now (the setting itself or a borrow of it).
pub fn set_background(setting: impl std::borrow::Borrow<ThreadBackground>) {
    let setting = setting.borrow().clone();
    #[cfg(not(test))]
    if let Ok(mut slot) = BACKGROUND.write() {
        *slot = Some(setting);
    }
    #[cfg(test)]
    BACKGROUND.with(|slot| *slot.borrow_mut() = Some(setting));
}

/// What the setting says.
pub fn background() -> ThreadBackground {
    #[cfg(not(test))]
    let held = BACKGROUND.read().ok().and_then(|slot| slot.clone());
    #[cfg(test)]
    let held = BACKGROUND.with(|slot| slot.borrow().clone());
    held.unwrap_or_default()
}
