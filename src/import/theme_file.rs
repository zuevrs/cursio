//! A theme file that a person chooses by hand (Settings, Appearance, `Import theme`, b3521: Rex Beta's `Import Theme`, «Import a Ghostty or iTerm theme file»).
//!
//! The file panel offers every file there is, so what a file is comes from what is written in it and not from its name: a property list (an iTerm `.itermcolors` file, or a whole
//! iTerm preferences file, whose default profile is read for its colours; XML, or the binary form that `plutil` turns into XML) goes to the iTerm reader, and any other text is read
//! as Ghostty reads a theme file, lines of `key = value` with `background`, `foreground`, `cursor-color`, `selection-background` and the sixteen `palette = N=#rrggbb`. Only the
//! colours are taken: a whole config that was chosen by mistake gives its colours and its fonts and keys stay where they were (the dialog of `Import from another terminal` is for those).
//! The look is called what the file is called, so a file `Nord` or `Nord.itermcolors` is `Nord` in the list of looks, and the same file chosen again is the same look.
//!
//! A text that is JSON, with comments in it or not, is a theme of VS Code (`vscode`): `choose` does not write it, it gives the colours that were mapped and a report of what has no place in
//! a look, and the window shows both in the sheet of looks, where nothing is kept until the person keeps it.

use super::*;

/// What is shown of a file's name when it is long: the same sixty letters that a look's own file may name itself by.
const NAME_LETTERS: usize = 60;

/// The name of a look that was made of a file that has none to give (its name is only dots or control characters).
const NAMELESS: &str = "Imported theme";

/// How a file that is a property list is written: as XML, which is read from the bytes at hand, or in the binary form, which only `plutil` reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Written {
    Xml,
    Binary,
}

/// Whether the bytes are a property list, and which kind: XML (with or without the line that says so, and with a byte-order mark before it) or the binary form.
fn plist_kind(bytes: &[u8]) -> Option<Written> {
    if bytes.starts_with(b"bplist") {
        return Some(Written::Binary);
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]);
    let head = head.trim_start_matches('\u{feff}').trim_start();
    ["<?xml", "<!DOCTYPE plist", "<plist"].iter().any(|start| head.starts_with(start)).then_some(Written::Xml)
}

/// What the look is called: the file's name without its last extension, with no control character, at most `NAME_LETTERS` letters (cut between whole clusters).
fn name_of(path: &Path) -> String {
    let stem = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    let stem: String = stem.chars().filter(|ch| !ch.is_control()).collect();
    let name = crate::graphemes::head(stem.trim(), NAME_LETTERS).trim().to_string();
    if name.is_empty() { NAMELESS.to_string() } else { name }
}

/// The look that is in the file at `path`, ready to be written: its colours, and nothing else of what the file says. A file that cannot be read, is too big, is saved as UTF-16 or
/// has no colour in it is an error, in words that go after `Couldn't import a theme:`.
pub fn read(path: &Path) -> Result<SchemeFile, String> {
    let bytes = read_limited(path, MOST_BYTES)?;
    if let Some(line) = wide_line(path, &bytes) {
        return Err(line);
    }
    look_of(path, &bytes)
}

/// What a theme file chosen by hand is: a look to be kept as it is, or the colours of a VS Code theme, which a person is shown before they are kept.
#[derive(Clone, Debug, PartialEq)]
pub enum Chosen {
    /// A Ghostty or iTerm file: its look, whole.
    Look(SchemeFile),
    /// A theme of VS Code, mapped to the colours of a look and with the report of what was left out.
    Review(vscode::Reading),
}

/// The theme file at `path`, read and not written: what is in it decides what it is (`vscode::looks_like` for JSON with or without comments, a property list for iTerm, any
/// other text for Ghostty), so a file is read by what it says and not by what it is called.
pub fn choose(path: &Path) -> Result<Chosen, String> {
    let bytes = read_limited(path, MOST_BYTES)?;
    if let Some(line) = wide_line(path, &bytes) {
        return Err(line);
    }
    if plist_kind(&bytes).is_none() {
        let text = String::from_utf8_lossy(&bytes);
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        if vscode::looks_like(text) {
            return vscode::read(text, &name_of(path)).map(Chosen::Review).map_err(|why| format!("{} {why}", path.display()));
        }
    }
    look_of(path, &bytes).map(Chosen::Look)
}

/// The look of the bytes of a Ghostty or an iTerm file that was read from `path`.
fn look_of(path: &Path, bytes: &[u8]) -> Result<SchemeFile, String> {
    let said_by = |why: String| format!("{} {why}", path.display());
    let imported = match plist_kind(bytes) {
        Some(Written::Binary) => plist::parse_iterm(&plist::read_xml(path)?).map_err(said_by)?,
        Some(Written::Xml) => {
            let text = String::from_utf8_lossy(bytes);
            plist::parse_iterm(text.strip_prefix('\u{feff}').unwrap_or(&text)).map_err(said_by)?
        }
        None => {
            let text = String::from_utf8_lossy(bytes);
            ghostty::parse(text.strip_prefix('\u{feff}').unwrap_or(&text), &|_| None)
        }
    }
    .finish();
    let Some(palette) = &imported.colours else {
        return Err(format!("{} has no colours in it: a theme file says a background, a text colour and a palette", path.display()));
    };
    let name = name_of(path);
    Ok(SchemeFile::from_palette(scheme_id(imported.source, Some(&name)), name, palette))
}

/// Writes the look into the folder of looks as an import does, whole or not at all, and says where. The same file chosen again writes the same file.
pub fn keep(dir: &Path, scheme: &SchemeFile) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|error| crate::io_words::cannot("make", dir.display(), &crate::atomic_file::folder_cause(dir, error)))?;
    let path = dir.join(format!("{}.toml", scheme.id));
    crate::atomic_file::write(&path, scheme.render().as_bytes(), crate::atomic_file::Mode::Usual).map_err(|error| crate::io_words::cannot("write", path.display(), &error))?;
    Ok(path)
}

/// A theme file chosen by hand, read and kept in the folder of looks in one go: the look it made. The folder is the caller's (`schemes_dir()` for the window).
pub fn bring(path: &Path, dir: &Path) -> Result<SchemeFile, String> {
    let scheme = read(path)?;
    keep(dir, &scheme)?;
    Ok(scheme)
}
