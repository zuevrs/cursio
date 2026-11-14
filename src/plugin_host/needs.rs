//! What a plugin says about itself that a turn-on shows: the words it declares for what it uses (`capabilities`).
//!
//! None of it is a promise that Cursio keeps for the plugin. A declared word is shown to the person who turns the plugin on and is not enforced:
//! the plugin runs as the person either way, and the card says so. A manifest that declares nothing shows nothing new.

use super::*;

/// The most words that a plugin may declare, and the most letters of one.
pub const CAPABILITIES_MOST: usize = 24;
pub const CAPABILITY_LONGEST: usize = 40;

/// The quiet words that stand with the declared ones, on the card and in a terminal.
pub const NOT_ENFORCED: &str = "declared, not enforced";

/// Whether `word` is a plain word for a capability: lower-case letters and digits with `.`, `-` and `_` among them, from a letter (`panes.read`,
/// `ui.panel`).
pub fn is_capability_word(word: &str) -> bool {
    let bytes = word.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= CAPABILITY_LONGEST
        && bytes[0].is_ascii_lowercase()
        && bytes.iter().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'-' | b'_'))
}

/// What the plugin declares, each word once, in the order it wrote them.
pub fn declared(manifest: &PluginManifest) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for word in &manifest.capabilities {
        if !words.contains(word) {
            words.push(word.clone());
        }
    }
    words
}

/// The line of the turn-on that says what a plugin declares, or none when it declares nothing: `Declares: panes.read, ui.panel`.
pub fn declares_line(manifest: &PluginManifest) -> Option<String> {
    let words = declared(manifest);
    (!words.is_empty()).then(|| format!("Declares: {}", words.join(", ")))
}

/// What `validate_manifest` asks of the words: no more than `CAPABILITIES_MOST` of them, each of them plain.
pub fn check_declared(manifest: &PluginManifest, raw: &str) -> Result<(), String> {
    if manifest.capabilities.len() > CAPABILITIES_MOST {
        let line = line_of(raw, "capabilities");
        return Err(format!("line {line}: plugin declares {} capabilities (at most {CAPABILITIES_MOST} allowed)", manifest.capabilities.len()));
    }
    for word in &manifest.capabilities {
        if !is_capability_word(word) {
            let line = line_of(raw, "capabilities");
            return Err(format!(
                "line {line}: capability `{}` is not a plain word (lower-case letters and digits with `.`, `-` and `_`, from a letter, at most {CAPABILITY_LONGEST} long)",
                shown(word, 40)
            ));
        }
    }
    Ok(())
}
