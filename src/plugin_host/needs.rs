//! What a plugin says about itself that a turn-on reads: the words it declares for what it uses (`capabilities`), the lowest Cursio it runs on
//! (`engines.cursio`) and the SDK it was made with (the stamp on the first line of its copy of the SDK: `src/cursio_plugin.rs`, `.py` or `.mjs`, the one that its language has).
//!
//! A declared word is shown to the person who turns the plugin on, and SEVEN of them are promises that Cursio keeps: `places` (`places::PERMISSION`, b2702), which a plugin must have
//! declared to fill any place of the window, `files` (`file_viewers::PERMISSION`), which it must have declared to be given the file that a person opens with it, `messages`
//! (`messages::PERMISSION`), which it must have declared to draw the messages of a Thread, `blocks` (`blocks::PERMISSION`), which it must have declared to draw the blocks of an answer, `sidebar.list` and `board.sections` (`sidebar_list::PERMISSION`, `board_sections::PERMISSION`),
//! which it must have declared to give a list of Threads for the side or a section of the Board, and `actions` (`actions::PERMISSION`), which it must have declared to add lines to the menus of a
//! message and of the draft and to be given the words that a person chose one of them for; the card says of each that it is enforced. Every other word is not enforced: the plugin runs as the
//! person either way, and the card says so. The other two keys only tell whether THIS Cursio is new enough, so a plugin that needs a newer one is refused at the turn-on in words that say which, and not at its
//! first call to something that is not there. A manifest that says none of these, and a plugin with no copy of the SDK, are as they always were.

use super::*;

/// The most words that a plugin may declare, and the most letters of one.
pub const CAPABILITIES_MOST: usize = 24;
pub const CAPABILITY_LONGEST: usize = 40;

/// The quiet words that stand with the declared ones, on the card and in a terminal.
pub const NOT_ENFORCED: &str = tr_const!("declared, not enforced");

/// The quiet words that stand with a declared word that Cursio keeps (`ENFORCED_WORDS`).
pub const ENFORCED: &str = tr_const!("declared, enforced");

/// The words of `capabilities` that Cursio keeps and does not only show. A word that is not here is only declared.
pub const ENFORCED_WORDS: [&str; 7] = [
    places::PERMISSION,
    file_viewers::PERMISSION,
    messages::PERMISSION,
    sidebar_list::PERMISSION,
    board_sections::PERMISSION,
    blocks::PERMISSION,
    actions::PERMISSION,
];

/// Where a plugin keeps its copy of the SDK, by the language it is written in: Rust, Python and Node (`plugin_scaffold::Language::sdk_file` writes them).
const SDK_FILES: [&str; 3] = ["src/cursio_plugin.rs", "src/cursio_plugin.py", "src/cursio_plugin.mjs"];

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

/// Whether Cursio keeps the word (`ENFORCED_WORDS`) and does not only show it.
pub fn is_enforced(word: &str) -> bool {
    ENFORCED_WORDS.contains(&word)
}

/// Of the words that a plugin declares, the ones that Cursio does NOT keep: what `declared, not enforced` is said of.
pub fn not_enforced(words: &[String]) -> Vec<&str> {
    words.iter().map(String::as_str).filter(|word| !is_enforced(word)).collect()
}

/// Whether the words that a plugin declares have the one that lets it fill the places of the window.
pub fn declares_places(words: &[String]) -> bool {
    words.iter().any(|word| word == places::PERMISSION)
}

/// Whether the words that a plugin declares have the one that lets it be given a file that the person opens with one of its viewers (`file_viewers`).
pub fn declares_files(words: &[String]) -> bool {
    words.iter().any(|word| word == file_viewers::PERMISSION)
}

/// What that word gives, said in a phrase for a line of the turn-on: one file at a time, the one the person opens with the plugin, the head of it as text, to read.
pub fn files_words() -> String {
    format!("the text of a file that you open with it, up to {} KiB of it, to read and nothing else", viewer_grant::MAX_BYTES / 1024)
}

/// The line of the turn-on for a plugin that declared `file_viewers`: `Files: the text of a file that you open with it, up to 256 KiB of it, to read and nothing else`. The bound is the one that the grant holds.
pub fn files_line(manifest: &PluginManifest) -> Option<String> {
    declares_files(&declared(manifest)).then(|| format!("Files: {}", files_words()))
}

/// The line of the turn-on that says what a plugin declares and Cursio does not keep, or none when there is none: `Declares: panes.read, ui.panel`. The word that Cursio keeps
/// has its own line (`places_line`).
pub fn declares_line(manifest: &PluginManifest) -> Option<String> {
    let words = declared(manifest);
    let words = not_enforced(&words);
    (!words.is_empty()).then(|| format!("Declares: {}", words.join(", ")))
}

/// The line of the turn-on that says which places of the window a plugin may fill, or none when it did not declare `places`: `Places: the ground behind an empty Thread, a chip by
/// the title of each pane's head`. The places are the rows of the table that the host checks (`places::TABLE`), so a place that is added is said here with no line of its own. A plugin that is data only
/// (`PluginManifest::is_data_only`) is told only the places that its manifest fills, as it has no code to fill the others with.
pub fn places_line(manifest: &PluginManifest) -> Option<String> {
    declares_places(&declared(manifest)).then(|| format!("Places: {}", places::words_of_places(manifest.is_data_only()).join(", ")))
}

/// Whether the words that a plugin declares have the one that lets it draw the messages of a Thread (`messages::PERMISSION`).
pub fn declares_messages(words: &[String]) -> bool {
    messages::declares(words)
}

/// The line of the turn-on that says what a plugin may do with the word `messages`, or none when it did not declare it: `Messages: draws what you and an agent say ...`.
pub fn messages_line(manifest: &PluginManifest) -> Option<String> {
    messages::line(manifest)
}

/// Whether the words that a plugin declares have the one that lets it add lines to the menus of a message and of the draft (`actions::PERMISSION`).
pub fn declares_actions(words: &[String]) -> bool {
    actions::declares(words)
}

/// The line of the turn-on that says what a plugin may do with the word `actions`, or none when it did not declare it: `Actions: the words that you select, ...`.
pub fn actions_line(manifest: &PluginManifest) -> Option<String> {
    actions::line(manifest)
}

/// What `validate_manifest` asks of the two keys: no more than `CAPABILITIES_MOST` words, each of them plain, and a lowest Cursio that is a version.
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
    if let Some(needs) = manifest.engines.cursio.as_deref()
        && !crate::update_version::is_version(needs)
    {
        let line = line_of(raw, "engines");
        return Err(format!("line {line}: engines.cursio `{}` is not a version (like `0.2.0` or `0.2.0-alpha.1`)", shown(needs, 40)));
    }
    Ok(())
}

/// An SDK stamp, read: its number is `MAJOR` or `MAJOR.MINOR` (`1` is `1.0`), and a copy that Cursio made also says which Cursio it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdkStamp {
    pub major: u32,
    pub minor: u32,
    pub cursio: Option<String>,
}

/// One number of a stamp: up to four digits and nothing else.
fn stamp_number(text: &str) -> Option<u32> {
    if text.is_empty() || text.len() > 4 || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// The Cursio that a copy of the SDK says it came from, in the note after the number: `(cursio 0.1.0-alpha.4, build 1a2b3c4d)`.
fn cursio_of_note(note: &str) -> Option<String> {
    let inner = note.strip_prefix('(')?.strip_prefix("cursio ")?;
    let version = inner.split([',', ')']).next()?.trim();
    crate::update_version::is_version(version).then(|| version.to_string())
}

/// The stamp on `line`: nothing when the line is not a stamp (a copy of the SDK that has none, or no copy), and for a stamp whose number is not
/// `MAJOR` or `MAJOR.MINOR` what was written there, cut to be shown (empty for a stamp that says nothing). A line comment of the language begins it:
/// `//` in a Rust or a Node copy and `#` in a Python one.
pub fn read_sdk_stamp(line: &str) -> Option<Result<SdkStamp, String>> {
    let line = line.trim_start();
    let comment = line.strip_prefix("//").or_else(|| line.strip_prefix('#'))?;
    let rest = comment.trim_start().strip_prefix("cursio-plugin-sdk:")?.trim();
    let (number, note) = match rest.split_once(char::is_whitespace) {
        Some((number, note)) => (number, note.trim()),
        None => (rest, ""),
    };
    let parts: Vec<&str> = number.split('.').collect();
    let read = match parts.as_slice() {
        [major] => stamp_number(major).map(|major| (major, 0)),
        [major, minor] => stamp_number(major).zip(stamp_number(minor)),
        _ => None,
    };
    Some(match read {
        Some((major, minor)) => Ok(SdkStamp { major, minor, cursio: cursio_of_note(note) }),
        None => Err(shown(number, 40)),
    })
}

/// The SDK that this Cursio has: the stamp on its own copy (`plugin_scaffold::RAW_SDK_RS`), the newest that a plugin may have been made with.
pub fn host_sdk() -> (u32, u32) {
    match crate::plugin_scaffold::RAW_SDK_RS.lines().next().and_then(read_sdk_stamp) {
        Some(Ok(stamp)) => (stamp.major, stamp.minor),
        _ => (1, 0),
    }
}

/// The copy of the SDK that the plugin in `dir` has (the first of `SDK_FILES` that is there), with the stamp on its first line: nothing where the plugin has
/// none to read. It reads no more than the start of the file, whatever the file is.
fn sdk_copy_in(dir: &Path) -> Option<(&'static str, Result<SdkStamp, String>)> {
    use std::io::Read;
    let (file, opened) = SDK_FILES.iter().find_map(|file| Some((*file, std::fs::File::open(dir.join(file)).ok()?)))?;
    let mut start = Vec::new();
    opened.take(512).read_to_end(&mut start).ok()?;
    Some((file, read_sdk_stamp(String::from_utf8_lossy(&start).lines().next().unwrap_or_default())?))
}

/// The stamp of the plugin in `dir`, from the first line of its copy of the SDK: nothing where the plugin has none to read.
#[cfg(test)]
pub fn sdk_stamp_in(dir: &Path) -> Option<Result<SdkStamp, String>> {
    sdk_copy_in(dir).map(|(_, stamp)| stamp)
}

/// The Cursio that is running: the version of this build.
pub const RUNNING: &str = env!("CARGO_PKG_VERSION");

/// Why `running` Cursio will not turn the plugin in `dir` on, in words that say which Cursio it needs; nothing when nothing stands in the way:
/// the lowest Cursio that its manifest names is newer than this one, the SDK that it was made with is newer than this Cursio's, or the stamp of
/// its SDK is not a number that can be read. A manifest with no `engines` and a plugin with no stamp are not refused for either. A plugin that comes with the app is made with this very
/// Cursio, so it is never too new for it (a build that has not been given its release number yet is the one that would say so).
pub fn turn_on_refusal(manifest: &PluginManifest, dir: &Path, running: &str) -> Option<String> {
    let id = &manifest.id;
    if let Some(needs) = manifest.engines.cursio.as_deref()
        && !crate::plugin_included::holds(dir)
        && crate::update_version::is_newer(running, needs)
    {
        return Some(format!("plugin `{id}` needs Cursio {} or newer, and this is Cursio {running}: update Cursio, then turn it on", shown(needs, 40)));
    }
    let (file, stamp) = sdk_copy_in(dir)?;
    match stamp {
        Err(bad) => {
            let said = if bad.is_empty() { "it says nothing".to_string() } else { format!("it says `{bad}`") };
            Some(format!("plugin `{id}` has a bad SDK stamp on the first line of {file} ({said}): it should be a number like `1` or `1.2`"))
        }
        Ok(stamp) => {
            let (major, minor) = host_sdk();
            if (stamp.major, stamp.minor) <= (major, minor) {
                return None;
            }
            let from = stamp.cursio.as_deref().map(|cursio| format!(" (from Cursio {cursio})")).unwrap_or_default();
            Some(format!(
                "plugin `{id}` was made with SDK {}.{}{from}, and this Cursio has SDK {major}.{minor}: update Cursio, then turn it on",
                stamp.major, stamp.minor
            ))
        }
    }
}
