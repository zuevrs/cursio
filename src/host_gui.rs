//! The window's half of `host`: what only a program with a window has (the log, the languages of the system, the regular expressions of a page's
//! `input`, the decoder of the scripted app's pictures, the listening to a plugin's folder, the list of what happened to the window, the file of the window's own log, the squeezing of a program on its way to another computer and the checks of strict mode that the scripted app runs), which `main` hands to the engine when it starts.
//! A test of a build with a window finds the same.

use std::fmt::Arguments;
use std::io::Read;

use crate::host::{Hooks, Level, Listening};
use crate::settings_ui::agents_page;

#[path = "memory_gui.rs"]
mod memory_gui;

impl crate::host::SetupPreview for agents_page::Places {
    type Output = agents_page::PutIn;

    fn would_put_in(&self, agent: crate::welcome::Agent) -> Self::Output {
        agents_page::would_put_in(self, agent)
    }
}

/// What this program has of each.
pub fn hooks() -> Hooks {
    crate::screen::attended_visual::install_codec(
        |bytes| {
            let rgba = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?.into_rgba8();
            Some((rgba.width(), rgba.height(), rgba.into_raw()))
        },
        |w, h, rgba, x, y, cw, ch, out, rows| {
            let img = image::RgbaImage::from_raw(w, h, rgba)?;
            let crop = image::imageops::crop_imm(&img, x, y, cw, ch).to_image();
            let resized = image::imageops::resize(&crop, out, rows, image::imageops::FilterType::Lanczos3);
            let mut buf = std::io::Cursor::new(Vec::new());
            resized.write_to(&mut buf, image::ImageFormat::Png).ok()?;
            Some(buf.into_inner())
        },
    );
    Hooks { memory_watch: Some(memory_gui::listen), deterministic_clock: Some(crate::motion_flags::deterministic_clock), say: Some(say), languages: Some(languages), matches: Some(matches), decoder: decoder(), plugin_watch: Some(plugin_watch), window_note: Some(window_note), window_log: Some(crate::window_log::note), squeeze: Some(squeeze), strict: strict() }
}

fn say(level: Level, target: &str, words: Arguments<'_>) {
    match level {
        Level::Warn => log::warn!(target: target, "{words}"),
        Level::Info => log::info!(target: target, "{words}"),
    }
}

/// The scripted app holds every line that it builds for an agent against the protocol's schema (`acp::strict`); the app that people run carries none of it.
#[cfg(all(feature = "offscreen", not(test)))]
fn strict() -> Option<&'static dyn crate::host::Strict> {
    Some(&crate::scripted_strict::CHECKS)
}

#[cfg(any(not(feature = "offscreen"), test))]
fn strict() -> Option<&'static dyn crate::host::Strict> {
    None
}

/// What a program goes to another computer as, at the second of the nine levels of compression: the program of a Mac (104.6 MB) is 45.0 MB at the second and
/// 42.5 at the sixth, which is the one that ssh has when it compresses by itself, but the second takes 1.2 s of a core and the sixth 3.1: a line that is quicker
/// than that is hardly slowed down by it (a gigabit line takes 0.95 s to carry the program as it is, and 1.2 with this), and one that is slower carries 57% fewer
/// bytes. The first level takes 0.6 s and leaves 50.5 MB, and the third 1.6 s for 43.5 MB (measured on a busy Mac, so the times are the more). The compression is
/// done here, and not asked of ssh, because ssh compresses at the sixth level only and leaves it off on a connection that is shared (`ControlMaster`).
fn squeeze<'a>(file: Box<dyn Read + 'a>) -> Box<dyn Read + 'a> {
    Box::new(flate2::read::GzEncoder::new(file, flate2::Compression::new(2)))
}

fn window_note(words: &str) {
    crate::diag_live::events::record(crate::diag_live::events::Kind::Window, words);
}

fn languages() -> Vec<String> {
    sys_locale::get_locales().collect()
}

/// Whether the text matches the whole of the pattern, as a pattern of an `input` does (`^(?:pattern)$`); none where it cannot be said (a pattern that
/// does not compile here).
fn matches(pattern: &str, text: &str) -> Option<bool> {
    // `\d` and `\w` of a browser are the letters of ASCII, and of this crate's are every script's: they are said in ASCII here too.
    let mut ascii = String::with_capacity(pattern.len());
    let mut chars = pattern.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            ascii.push(ch);
            continue;
        }
        match chars.next() {
            Some('d') => ascii.push_str("[0-9]"),
            Some('w') => {
                ascii.push_str("[0-9");
                ascii.extend('A'..='Z');
                ascii.extend('a'..='z');
                ascii.push_str("_]");
            }
            Some(other) => {
                ascii.push('\\');
                ascii.push(other);
            }
            None => ascii.push('\\'),
        }
    }
    let regex = regex::RegexBuilder::new(&format!("^(?:{ascii})$")).size_limit(256 * 1024).dfa_size_limit(1024 * 1024).build().ok()?;
    Some(regex.is_match(text))
}

/// The scripted app carries a decoder of the pictures that are not PNG; the app that people run does not.
#[cfg(feature = "offscreen")]
fn decoder() -> Option<crate::host::Decoder> {
    Some(|bytes| {
        let rgba = image::load_from_memory(bytes).ok()?.to_rgba8();
        Some((rgba.width(), rgba.height(), rgba.into_raw()))
    })
}

#[cfg(not(feature = "offscreen"))]
fn decoder() -> Option<crate::host::Decoder> {
    None
}

fn plugin_watch(root: &std::path::Path) -> Option<Listening> {
    let (watch, wake) = crate::watch::start_plugin(root).ok()?;
    Some((Box::new(watch), wake))
}
