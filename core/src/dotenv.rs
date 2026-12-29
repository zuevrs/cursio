//! The dotenv file that the tool `request_secret` writes (`mcp::secret`, `acp::engine::secret_ask`): the lines of it that are not the secrets' are kept,
//! and the file is whole or not at all, for the person alone.
//!
//! A file of this kind is a list of `NAME=value` lines (`export NAME=value` too) with `#` comments and blank lines between. What is written here is the
//! lines of the names that were asked for and no other: a line that sets one of those names is changed where it stands (every line that sets it, so that
//! no copy of the old value is left behind), a name that has no line is added at the end, and every other byte of the file stays as it was, the kind of
//! line end too (`atomic_file::edit_keeping_line_ends`). The file is made by `atomic_file::write` with `PRIVATE`: 0600 from its first byte on a Mac,
//! whatever the mode of the file that it replaces was, and through a link where the file is one.
//!
//! A value is never in an error, a line of a log or a print of anything in this module: what goes wrong is told with the file and the cause that the system
//! gives (`io_words::why`), and `Written` has the names and the number of lines of the file, and no value.

use std::io::ErrorKind;
use std::path::Path;

/// The file that is written when the tool is not told another: the one that every loader of this kind reads first.
pub const FILE: &str = ".env";

/// The most letters of one value, and of one name. A token or a password is far shorter; what is longer is a file (a key in PEM form), which is
/// not one line and is not asked for here.
pub const MOST_VALUE: usize = 4096;
pub const MOST_NAME: usize = 64;

/// The files that are made to be shared, which a secret must never be written into: they are in the repository, and the person reads them to see what
/// a project needs.
const SHARED: [&str; 4] = ["example", "sample", "template", "dist"];

/// Whether `name` can be the name of a variable of this file: letters, digits and underscores, not beginning with a digit.
pub fn is_name(name: &str) -> bool {
    let mut letters = name.chars();
    letters.next().is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && letters.all(|letter| letter.is_ascii_alphanumeric() || letter == '_')
        && name.len() <= MOST_NAME
}

/// Why `file` is not a dotenv file that a secret may be written into, said to the agent that named it: None where it is `.env`, or `.env.` and one word
/// (`.env.local`, `.env.test`). A folder in the name, a name that is any other file and a file that is made to be shared (`.env.example`) are refused.
pub fn refuses_file(file: &str) -> Option<&'static str> {
    if file == FILE {
        return None;
    }
    let Some(word) = file.strip_prefix(".env.") else {
        return Some("it is the name of a dotenv file in the project's folder: `.env`, or `.env.` and a word, such as `.env.local`");
    };
    if word.is_empty() || word.len() > 32 || !word.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '_' || letter == '-') {
        return Some("it is the name of a dotenv file in the project's folder: `.env`, or `.env.` and a word, such as `.env.local`");
    }
    SHARED.contains(&word.to_ascii_lowercase().as_str()).then_some("that file is made to be shared, and a secret is not written into one")
}

/// What a value is cleaned to before it is written: what the person copied may carry the line end of the line it was copied from, which is no part of it.
pub fn cleaned(value: &str) -> &str {
    value.trim_end_matches(['\r', '\n'])
}

/// Why `value` cannot be a line of this file, in words that say nothing of what it is: None where it can.
pub fn refuses_value(value: &str) -> Option<&'static str> {
    if value.is_empty() {
        Some("it is empty")
    } else if value.chars().count() > MOST_VALUE {
        Some("it is too long for one line")
    } else if value.contains(['\r', '\n', '\0']) {
        Some("it has more than one line")
    } else {
        None
    }
}

/// A value as it stands on a line: as it is where it is made of letters, digits and the signs that no loader reads for anything; between single quotes
/// (read as they are by the shell, by Compose and by every loader of the languages that Cursio's agents write, as long as there is no backslash or single
/// quote in it) where it is not; and between double quotes, with the backslash and the double quote escaped, where it has either. A loader that expands
/// `$` inside double quotes would read such a value otherwise; it is the one case left.
fn written(value: &str) -> String {
    let plain = |letter: char| letter.is_ascii_alphanumeric() || "_@%+=:,./-".contains(letter);
    if value.chars().all(plain) {
        return value.to_string();
    }
    if !value.contains(['\'', '\\']) {
        return format!("'{value}'");
    }
    let mut quoted = String::with_capacity(value.len() + 2);
    quoted.push('"');
    for letter in value.chars() {
        if letter == '\\' || letter == '"' {
            quoted.push('\\');
        }
        quoted.push(letter);
    }
    quoted.push('"');
    quoted
}

/// What the line sets, if it sets a name: what stands before the name (the mark that a Windows editor puts in front of a file, the indent and `export `),
/// and the name. A comment, a blank line and anything that is not `NAME=` is none.
fn sets(line: &str) -> Option<(&str, &str)> {
    let body = line.trim_end_matches('\r');
    let mark = if body.starts_with('\u{feff}') { '\u{feff}'.len_utf8() } else { 0 };
    let indent = body.len() - body[mark..].trim_start().len();
    let rest = &body[indent..];
    if rest.starts_with('#') {
        return None;
    }
    let (before, rest) = match rest.strip_prefix("export") {
        Some(after) if after.starts_with([' ', '\t']) => (body.len() - after.trim_start().len(), after.trim_start()),
        _ => (indent, rest),
    };
    let name = &rest[..rest.find(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '_')).unwrap_or(rest.len())];
    if name.is_empty() || !rest[name.len()..].trim_start().starts_with('=') {
        return None;
    }
    Some((&body[..before], name))
}

/// What the file holds once `pairs` (a name and its value) are in it, for a file that has line ends of one kind, `\n`: see `with_values`.
fn with_values_lf(text: &str, pairs: &[(&str, &str)]) -> String {
    let mut lines: Vec<String> = if text.is_empty() { Vec::new() } else { text.strip_suffix('\n').unwrap_or(text).split('\n').map(str::to_string).collect() };
    let mut done = vec![false; pairs.len()];
    for line in &mut lines {
        let Some((before, name)) = sets(line) else { continue };
        let Some(at) = pairs.iter().position(|(wanted, _)| *wanted == name) else { continue };
        let carriage = if line.ends_with('\r') { "\r" } else { "" };
        *line = format!("{before}{name}={}{carriage}", written(pairs[at].1));
        done[at] = true;
    }
    let mut appended = false;
    for ((name, value), done) in pairs.iter().zip(&done) {
        if !done {
            lines.push(format!("{name}={}", written(value)));
            appended = true;
        }
    }
    let mut after = lines.join("\n");
    if appended || text.ends_with('\n') {
        after.push('\n');
    }
    after
}

/// What the file holds once `pairs` are in it: the lines of those names changed where they stand, the names that had none added at the end, and every
/// other byte as it was. A file that has CRLF at every line end has it still.
pub fn with_values(text: &str, pairs: &[(&str, &str)]) -> String {
    crate::atomic_file::edit_keeping_line_ends(text, |text| Ok::<String, std::convert::Infallible>(with_values_lf(text, pairs))).unwrap_or_default()
}

/// What was written: the names, and how many lines the file has now. Never a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub names: Vec<String>,
    pub lines: usize,
}

/// Why a secret is not written into `folder` on this computer, in words that say nothing of what it is: None where the file will be one that only the
/// account can read. On a Mac the file's own mode is enough (`PRIVATE`: 0600 from its first byte). Windows has no such bits: a new file takes the rights of
/// its folder, and only the user's own folder gives them to the account alone (the folders of a drive give them to every account of the computer), so there a
/// secret goes only into a folder inside the user's own, and where it is not, nothing is written and the agent is told why.
pub fn refuses_place(folder: &Path) -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    let profile = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from);
    refuses_place_in(folder, profile.as_deref())
}

/// `refuses_place` for a user's folder that is given. Both are looked at as they are on the disk, links followed: a link from the user's folder to a
/// place outside it is that place, and a folder that is not there, or a user's folder that is not known, is no place that is known to be private.
fn refuses_place_in(folder: &Path, profile: Option<&Path>) -> Option<String> {
    let inside = profile
        .and_then(|profile| Some((std::fs::canonicalize(profile).ok()?, std::fs::canonicalize(folder).ok()?)))
        .is_some_and(|(profile, folder)| folder.starts_with(profile));
    (!inside).then(|| "a secret is written only into a folder inside your own user folder, where only your account can read it, and this folder is not".to_string())
}

/// Writes the values into `file` of `folder`: the other lines of the file are kept, and the file is private (`atomic_file::PRIVATE`, and `refuses_place`
/// for what a Windows computer needs besides) and whole or not at all. A file that is there and cannot be read (it is not text, or not the person's to
/// read) is not replaced: what it holds could not be given back. The error is words for the person and the agent, with the file and the cause, and never
/// a value. `file` is one that `refuses_file` let by, and each value one that `refuses_value` let by (`cleaned` first).
pub fn write(folder: &Path, file: &str, pairs: &[(String, String)]) -> Result<Written, String> {
    if let Some(why) = refuses_place(folder) {
        return Err(format!("{file} was not written: {why}"));
    }
    let path = folder.join(file);
    let before = match crate::os_fs::read_their_text(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(error) => return Err(format!("{file} could not be read, so it was left as it is: {}", crate::io_words::why(&error))),
    };
    let borrowed: Vec<(&str, &str)> = pairs.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect();
    let after = with_values(&before, &borrowed);
    crate::atomic_file::write(&path, after.as_bytes(), crate::atomic_file::PRIVATE).map_err(|error| format!("{file} could not be written: {}", crate::io_words::why(&error)))?;
    Ok(Written { names: pairs.iter().map(|(name, _)| name.clone()).collect(), lines: after.lines().count() })
}

#[cfg(test)]
mod tests;
