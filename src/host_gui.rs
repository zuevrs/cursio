//! The window's half of `host`: what only a program with a window has (the log, the languages of the system, the regular expressions of a page's
//! `input`, the decoder of the scripted app's pictures, the listening to a plugin's folder, the list of what happened to the window, the file of the window's own log and the checks of strict mode that the scripted app runs), which `main` hands to the engine when it starts.
//! A test of a build with a window finds the same.

use std::fmt::Arguments;

use crate::host::{Hooks, Level, Listening};

/// What this program has of each.
pub fn hooks() -> Hooks {
    Hooks { say: Some(say), languages: Some(languages), matches: Some(matches), decoder: decoder(), plugin_watch: Some(plugin_watch), window_note: Some(window_note), window_log: Some(crate::window_log::note), strict: strict() }
}

fn say(level: Level, target: &str, words: Arguments<'_>) {
    match level {
        Level::Warn => log::warn!(target: target, "{words}"),
        Level::Info => log::info!(target: target, "{words}"),
    }
}

/// The scripted app holds every line that it builds for an agent against the protocol's schema (`acp::strict`); the app that people run carries none of it.
#[cfg(feature = "offscreen")]
fn strict() -> Option<&'static dyn crate::host::Strict> {
    Some(&crate::acp::strict::CHECKS)
}

#[cfg(not(feature = "offscreen"))]
fn strict() -> Option<&'static dyn crate::host::Strict> {
    None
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
