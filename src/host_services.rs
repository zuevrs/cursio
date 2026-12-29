//! Desktop services used both at startup and by engine tests without a GPUI window.
use crate::host::{Level, Listening};
use std::fmt::Arguments;
use std::io::Read;

pub(super) fn say(level: Level, target: &str, words: Arguments<'_>) {
    match level {
        Level::Warn => log::warn!(target: target, "{words}"),
        Level::Info => log::info!(target: target, "{words}"),
    }
}

/// What a program goes to another computer as, at the second of the nine levels of compression: the program of a Mac (104.6 MB) is 45.0 MB at the second and
/// 42.5 at the sixth, which is the one that ssh has when it compresses by itself, but the second takes 1.2 s of a core and the sixth 3.1: a line that is quicker
/// than that is hardly slowed down by it (a gigabit line takes 0.95 s to carry the program as it is, and 1.2 with this), and one that is slower carries 57% fewer
/// bytes. The first level takes 0.6 s and leaves 50.5 MB, and the third 1.6 s for 43.5 MB (measured on a busy Mac, so the times are the more). The compression is
/// done here, and not asked of ssh, because ssh compresses at the sixth level only and leaves it off on a connection that is shared (`ControlMaster`).
pub(super) fn squeeze<'a>(file: Box<dyn Read + 'a>) -> Box<dyn Read + 'a> {
    Box::new(flate2::read::GzEncoder::new(file, flate2::Compression::new(2)))
}

/// Whether the text matches the whole of the pattern, as a pattern of an `input` does (`^(?:pattern)$`); none where it cannot be said (a pattern that
/// does not compile here).
pub(super) fn matches(pattern: &str, text: &str) -> Option<bool> {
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
pub(super) fn decoder() -> Option<crate::host::Decoder> {
    Some(|bytes| {
        let rgba = image::load_from_memory(bytes).ok()?.to_rgba8();
        Some((rgba.width(), rgba.height(), rgba.into_raw()))
    })
}

#[cfg(not(feature = "offscreen"))]
pub(super) fn decoder() -> Option<crate::host::Decoder> {
    None
}

pub(super) fn plugin_watch(root: &std::path::Path) -> Option<Listening> {
    let (watch, wake) = crate::watch::start_plugin(root).ok()?;
    Some((Box::new(watch), wake))
}
