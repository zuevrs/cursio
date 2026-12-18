//! The theme file itself: its parts, how it is written and how it is read.
//!
//! It is one TOML file in a fixed shape: a header (`format`, `version`, `name`, and `left_out`, the things that the maker's plugin did besides that a file cannot carry), the window's own
//! choices of motion and effect (`[[settings]]`), the scenes (`[[scenes]]`, the same tables as `[[backgrounds]]` of a plugin) and the pictures that the scenes use (`[[resources]]`, each by a
//! name that its bytes make, with its size, its SHA-256 and the bytes in base64). Nothing in it is read as anything but data, and nothing outside this shape is let in: a key that is not
//! in the shape is a refusal, so a newer file never loses a part of itself unseen and no table can carry a command, a program or a permission in under a name that this reader skips.

use super::refusal::{Reason, Refusal};
use crate::plugin_proto::PluginBackgroundSpec;
use serde::{Deserialize, Serialize};

/// What `format` says in a theme file.
pub(crate) const FORMAT: &str = "cursio-thread-theme";
/// The version of the file's shape that this Cursio writes and the only one it reads. A file of a higher one is told apart (`Reason::Newer`): it was made by a newer Cursio.
pub(crate) const VERSION: u32 = 1;
/// The ending of a theme file's name.
pub(crate) const EXTENSION: &str = "cursio-theme";

/// The most bytes of a theme file: the pictures it may hold (`MOST_PICTURE_BYTES`) a third larger as base64, and the scenes, which must fit a manifest.
pub(crate) const MOST_FILE_BYTES: usize = 24 << 20;
/// The most scenes in one file.
pub(crate) const MOST_SCENES: usize = 16;
/// The most pictures in one file.
pub(crate) const MOST_PICTURES: usize = 512;
/// The most that the pictures of one file weigh together once they are decoded.
pub(crate) const MOST_PICTURE_BYTES: u64 = 16 << 20;
/// The most things that a file may say its maker's plugin did besides.
pub(crate) const MOST_LEFT_OUT: usize = 32;

/// The first lines of a file that Cursio writes: what it is, for a person who opens it in an editor.
const HEADER: &str = "# A Thread theme made by Cursio: the look of the ground behind an empty Thread, as scenes and the pictures they are made of.\n\
# It holds no code and no permissions, and Cursio never runs anything that comes from it. Open it in Cursio to look at it before it is added.\n";

/// One picture that the scenes use, carried inside the file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Resource {
    /// The name that the layers call it by: made from its bytes, so that the same picture is one resource. It is never a place on the disk: the importer gives each picture a name of its own.
    pub name: String,
    /// How many bytes it is.
    pub bytes: u64,
    /// The SHA-256 of its bytes, as 64 lower-case hexadecimal digits.
    pub sha256: String,
    /// Its bytes, in base64.
    pub data: String,
}

/// One of the choices that the window answers for a scene by itself (`parallax`, `motion`, `effect`, `effect_strength`, `effect_characters`): what it is called, where it begins and the steps it offers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ThemeSetting {
    pub key: String,
    pub label: String,
    pub default: String,
    pub choices: Vec<String>,
}

/// The file, as it is read and as it is written.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Envelope {
    pub format: String,
    pub version: u32,
    /// What the theme is called: the name of the plugin that is made of it.
    pub name: String,
    /// Codes of what the maker's plugin did besides showing scenes (`lost`): a file cannot carry it, and says so, so that the person who adds the theme is told what is not in it.
    #[serde(default)]
    pub left_out: Vec<String>,
    #[serde(default)]
    pub settings: Vec<ThemeSetting>,
    /// A file that has none is no theme: `read` says so in the words of a scene's rules, not as a missing key.
    #[serde(default)]
    pub scenes: Vec<PluginBackgroundSpec>,
    #[serde(default)]
    pub resources: Vec<Resource>,
}

/// Keys that would make something run, ask for a permission or put something where a theme has nothing, in the manifest of a plugin or in a table that an author might try: a theme file says in
/// its own words why such a key is not there, and not only that it is unknown.
const EXECUTABLE: &[&str] = &[
    "run", "build", "kind", "command", "commands", "exec", "execute", "script", "scripts", "code", "luau", "lua", "program", "args", "shell", "hook", "hooks", "capabilities", "permissions",
    "engines", "protocol", "tools", "cli", "rail", "panels", "fences", "pane_actions", "composer_actions", "openers", "file_viewers", "messages", "checks_turns", "entry", "main", "url", "href",
    "include", "import", "eval", "env", "sidebar_lists", "board_sections",
];

/// The keys of a scene's tables that are written only when they say something (`MotionKey::rotate`, `skew` and `along`, `LayerStrokes::at_rest`, and `phase` and `opacity` of a line): what stands
/// at nothing (or, for the opacity, at all) is left out of a table that Cursio writes, and a person may write it, so a file that has one at that value is not read as one with an unknown key.
const WRITTEN_WHEN_SAID: &[(&str, f64)] = &[("rotate", 0.0), ("skew", 0.0), ("along", 0.0), ("at_rest", 0.0), ("phase", 0.0), ("opacity", 1.0)];

/// `text` as a line to show: cut short, with no control character in it.
fn shown(text: &str) -> String {
    crate::program_status::shown(text, 40)
}

/// The refusal for a key that has no place where it stands.
fn unknown_key(key: &str, place: &str) -> Refusal {
    let named = shown(key);
    if EXECUTABLE.contains(&key) {
        Refusal::new(
            Reason::Code,
            format!("`{named}` in {place} would be code or a permission, and a theme file holds pictures and scene settings only"),
        )
    } else {
        Refusal::new(Reason::Code, format!("`{named}` in {place} is not part of a theme file (this Cursio reads version {VERSION})"))
    }
}

/// Refuses the first key of `table` that is not one of `known`.
fn only_keys(table: &toml::Table, known: &[&str], place: &str) -> Result<(), Refusal> {
    match table.keys().find(|key| !known.contains(&key.as_str())) {
        Some(key) => Err(unknown_key(key, place)),
        None => Ok(()),
    }
}

/// The keys of `given` (what the file said) that `kept` (what was made of it and written again) does not have, by their path: a key that the reading did not take is one this Cursio does not know.
fn extra_keys(given: &toml::Value, kept: &toml::Value, path: &str, found: &mut Vec<(String, String)>) {
    match (given, kept) {
        (toml::Value::Table(given), toml::Value::Table(kept)) => {
            for (key, value) in given {
                let here = format!("{path}.{key}");
                match kept.get(key) {
                    Some(other) => extra_keys(value, other, &here, found),
                    None if left_out_at_rest(key, value) => {}
                    None => found.push((key.clone(), here)),
                }
            }
        }
        (toml::Value::Array(given), toml::Value::Array(kept)) => {
            for (at, (value, other)) in given.iter().zip(kept).enumerate() {
                extra_keys(value, other, &format!("{path}[{at}]"), found);
            }
        }
        _ => {}
    }
}

/// Whether `key` with `value` is a key that is left out when written because it says nothing.
fn left_out_at_rest(key: &str, value: &toml::Value) -> bool {
    let number = match value {
        toml::Value::Float(number) => *number,
        toml::Value::Integer(number) => *number as f64,
        _ => return false,
    };
    WRITTEN_WHEN_SAID.iter().any(|(name, rest)| *name == key && number == *rest)
}

/// The theme file in `bytes`, as far as its shape goes: text, TOML, ours, of a version that this Cursio reads, with nothing in it that the shape does not have. What the parts say is looked at by `read`.
pub(super) fn parse(bytes: &[u8]) -> Result<Envelope, Refusal> {
    if bytes.len() > MOST_FILE_BYTES {
        return Err(Refusal::new(Reason::TooBig, format!("the file is {} MiB; a theme file is at most {} MiB", bytes.len() >> 20, MOST_FILE_BYTES >> 20)));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Refusal::new(Reason::NotATheme, "it is not text"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let raw: toml::Table = toml::from_str(text).map_err(|error| {
        let line = error.span().map_or(1, |span| text.bytes().take(span.start).filter(|byte| *byte == b'\n').count() + 1);
        Refusal::new(Reason::NotATheme, format!("line {line}: {}", error.message()))
    })?;
    match raw.get("format") {
        Some(toml::Value::String(format)) if format == FORMAT => {}
        _ => return Err(Refusal::new(Reason::NotATheme, format!("its `format` is not `{FORMAT}`"))),
    }
    match raw.get("version") {
        Some(toml::Value::Integer(version)) if *version == i64::from(VERSION) => {}
        Some(toml::Value::Integer(version)) if *version > i64::from(VERSION) => {
            return Err(Refusal::new(Reason::Newer, format!("it is version {version} of the file; this Cursio reads version {VERSION}")));
        }
        _ => return Err(Refusal::new(Reason::NotATheme, "its `version` is missing or not a whole number from 1")),
    }
    only_keys(&raw, &["format", "version", "name", "left_out", "settings", "scenes", "resources"], "the file")?;
    for (key, known, place) in [("settings", &["key", "label", "default", "choices"][..], "a setting"), ("resources", &["name", "bytes", "sha256", "data"][..], "a picture")] {
        if let Some(toml::Value::Array(rows)) = raw.get(key) {
            for row in rows {
                if let toml::Value::Table(row) = row {
                    only_keys(row, known, place)?;
                }
            }
        }
    }
    let envelope: Envelope = toml::Value::Table(raw.clone()).try_into().map_err(|error: toml::de::Error| Refusal::new(Reason::Corrupt, error.message().to_string()))?;
    // A scene is read into the plugin's own type, which skips what it does not know. What it skipped is found by writing the scenes again and looking for the keys that did not come back.
    let kept = toml::Value::try_from(&envelope.scenes).map_err(|error| Refusal::new(Reason::Corrupt, error.to_string()))?;
    if let Some(given) = raw.get("scenes") {
        let mut found = Vec::new();
        extra_keys(given, &kept, "scenes", &mut found);
        if let Some((key, path)) = found.first() {
            return Err(unknown_key(key, &shown(path)));
        }
    }
    Ok(envelope)
}

/// `value` with each number that was a 32-bit one written as the shortest text that reads back as the same 32-bit number (`0.3`, not `0.30000001192092896`).
pub(super) fn shorten_numbers(value: &mut toml::Value) {
    match value {
        toml::Value::Float(number) if number.is_finite() => {
            if let Ok(short) = (*number as f32).to_string().parse::<f64>() {
                *number = short;
            }
        }
        toml::Value::Array(rows) => rows.iter_mut().for_each(shorten_numbers),
        toml::Value::Table(table) => table.iter_mut().for_each(|(_, one)| shorten_numbers(one)),
        _ => {}
    }
}

/// `rows` as the text of an array of tables called `key` (`[[key]]`), with the numbers of its scenes short; nothing for no rows.
pub(super) fn array_of_tables<T: Serialize>(key: &str, rows: &[T]) -> Result<String, String> {
    if rows.is_empty() {
        return Ok(String::new());
    }
    let mut value = toml::Value::try_from(rows).map_err(|error| error.to_string())?;
    shorten_numbers(&mut value);
    let mut table = toml::Table::new();
    table.insert(key.to_string(), value);
    toml::to_string(&table).map_err(|error| error.to_string())
}

/// The text of a theme file for `envelope`, in a fixed order that a person can read: the header, the settings, the scenes, the pictures.
pub(super) fn render(envelope: &Envelope) -> Result<String, String> {
    let basic = crate::plugin_scaffold::toml_basic;
    let mut out = String::from(HEADER);
    out.push_str(&format!("format = \"{}\"\nversion = {}\nname = \"{}\"\n", basic(&envelope.format), envelope.version, basic(&envelope.name)));
    if !envelope.left_out.is_empty() {
        let codes: Vec<String> = envelope.left_out.iter().map(|code| format!("\"{}\"", basic(code))).collect();
        out.push_str(&format!("left_out = [{}]\n", codes.join(", ")));
    }
    for part in [
        array_of_tables("settings", &envelope.settings)?,
        array_of_tables("scenes", &envelope.scenes)?,
        array_of_tables("resources", &envelope.resources)?,
    ] {
        if !part.is_empty() {
            out.push('\n');
            out.push_str(&part);
        }
    }
    Ok(out)
}

#[cfg(test)]
#[path = "file_tests.rs"]
mod tests;
