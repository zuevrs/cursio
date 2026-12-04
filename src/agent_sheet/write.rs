//! The one writer of the settings sheet: a key of an agent's own TOML or JSON file, set, taken out, or put back as it was, and one rule of the permissions list of an
//! agent whose file has one (`forget_rule`, `put_back_rule`). The page calls it when a person presses a control, `Remove` or `Undo`, for the keys that a card marks `Pick` or
//! `Toggle` and for nothing else; the readers have no call that writes and no other place calls it (`never_tests`). It keeps what the person wrote as they wrote it, and each
//! promise is a test (`write/tests.rs`, `write/refusal_tests.rs`, `write/json_tests.rs`, `write/rules_tests.rs`):
//! - It writes ONLY a key that the agent's card names and marks as written, at the path the card gives. Any other path (a provider, a token, a header, a
//!   server, a key the card has never heard of) is refused before the file is read, so a table that may hold a secret is never opened. A file of JSON that the agent
//!   itself reads with comments in it (`FileFormat::Jsonc`) is never written.
//! - It changes ONE value. Every comment, blank line and key that it does not know stays, in the order they were in (`toml_edit` keeps the format of a TOML file; a JSON
//!   file is changed by its text, `json.rs`, and not printed again); a table is made only for a key that needs one, and a key that is taken out leaves its comments on
//!   the line beside it. The line ends of the file (LF, or CRLF throughout), its byte order mark and its mode (0600 stays 0600) stay too, and a file that `toml_edit`
//!   would not print back exactly as it read it, or an edit of a JSON file that does not read back as that one change, is not made at all.
//! - A file that is not valid TOML (or JSON), not text, not a plain file, very large, read-only or with two kinds of line ends is not touched, and the refusal says
//!   so in words that carry nothing of the file (`Refusal::words`).
//! - Before the first change of a day it keeps the text as it was, in Cursio's own folder (`settings-backups/<agent>/`, never beside the person's file),
//!   and goes on only when that backup is on the disk. A later change of the same day does not replace it: it is how the file stood when the day began.
//!   When a backup is kept, those of more than `KEEP_DAYS` days before it are taken away, by the day in their names, except the newest `KEEP_COPIES` (a clock
//!   that jumps ahead does not take the history away at once); the folder does not grow for as long as the program is used, and what is no backup of the
//!   file stays.
//! - The new file is whole or not at all, and a link stays a link (`atomic_file::write`). If somebody else wrote the file after it was read (the agent
//!   itself edits it), nothing is written.

use super::rules::{self, RuleList};
use super::{MAX_BYTES, json, line_at};
use crate::atomic_file::{self, Mode, PRIVATE};
use crate::io_words;
use crate::os_fs::PermissionsExt as _;
use crate::vendors::settings_sheet::{FileFormat, KeyKind, SettingKey, SettingsSheet};
use crate::vendors::VendorId;
use std::borrow::Cow;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};
use toml_edit::{Decor, DocumentMut, Item, RawString, Table, TableLike, Value};

#[cfg(test)]
mod json_tests;
#[cfg(test)]
mod keys_tests;
#[cfg(test)]
mod refusal_tests;
#[cfg(test)]
mod rules_tests;
#[cfg(test)]
mod tests;

/// What a key is to be set to: one of the card's words for a choice, or the side of a switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Put<'a> {
    Word(&'a str),
    /// A switch of the file.
    Flag(bool),
}

/// What a key held before a change, as the file spelled it: what `put_back` writes again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Was {
    /// The file did not set the key.
    Unset,
    /// The value as the file spelled it, without the spaces and the comment around it (TOML: `"never"`, `true`, `'never'`; JSON: `"dark"`, `false`).
    Value(String),
}

/// What a change did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Done {
    pub was: Was,
    /// False when the file already said so: nothing was written and no backup was kept.
    pub changed: bool,
}

/// Why nothing was written. Each says so in words (`words`) that carry nothing of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The key is not one that the agent's card lets the page write: a provider, a token, a header, a server, or no key of the card's.
    NotAKey,
    /// The value is not one of the card's words for the key, or is not the kind of value that the key takes.
    NotAChoice,
    /// The file is not valid TOML. `line` is where the parser met the mistake.
    NotValid { line: Option<usize> },
    /// The file is not valid JSON (a comment, a comma that ends a list, a single quote and a name with no quotes are not JSON to the agent either). `line` is where the text stopped being JSON.
    NotValidJson { line: Option<usize> },
    /// A name stands twice in an object on the way to the key: the agent reads one of them, and which is not Cursio's to guess.
    Twice,
    /// The file holds a list or a table where one value goes (or a table where a table is needed holds a value), and that is not replaced.
    NotOneValue,
    NotAFile,
    TooBig,
    NotText,
    /// Some lines end in CRLF and some in LF: no editor can keep both.
    MixedBreaks,
    /// The file is valid, and `toml_edit` would print it back differently from how it is written: the edit would change more than one value.
    Reformats,
    /// The agent's folder is not there, and none is made for it.
    NoFolder,
    /// The file is not what it was when it was read: somebody else wrote it.
    Changed,
    /// The backup of the day could not be kept (the cause, in `io_words`' words), so the file was not changed.
    NoBackup(String),
    /// The write itself failed, or the file may not be written (the cause, in `io_words`' words).
    Failed(String),
}

impl Refusal {
    /// What the page says, for the agent called `title`: a sentence, with no text of the file and none of the system's own words in it.
    pub fn words(&self, title: &str) -> String {
        match self {
            Refusal::NotAKey => tr!("Cursio changes only the settings listed on this page.").to_string(),
            Refusal::NotAChoice => tr!("That is not one of the choices for this setting.").to_string(),
            Refusal::NotValid { line: Some(line) } => tr_f!("The file is not valid TOML at line {line}, so Cursio left it as it is. Mend it in the file.", line = line),
            Refusal::NotValid { line: None } => tr!("The file is not valid TOML, so Cursio left it as it is. Mend it in the file.").to_string(),
            Refusal::NotValidJson { line: Some(line) } => tr_f!("The file is not valid JSON at line {line}, so Cursio left it as it is. Mend it in the file.", line = line),
            Refusal::NotValidJson { line: None } => tr!("The file is not valid JSON, so Cursio left it as it is. Mend it in the file.").to_string(),
            Refusal::Twice => tr!("A name stands twice in the file, so Cursio could not tell which of them the agent reads and left it as it is. Edit it in the file.").to_string(),
            Refusal::NotOneValue => tr!("The file holds more than one value there, so Cursio left it as it is. Edit it in the file.").to_string(),
            Refusal::NotAFile => tr!("The settings file is not a plain file, so Cursio left it as it is.").to_string(),
            Refusal::TooBig => tr!("The settings file is very large, so Cursio left it as it is.").to_string(),
            Refusal::NotText => tr!("The settings file is not text, so Cursio left it as it is.").to_string(),
            Refusal::MixedBreaks => tr!("The file ends its lines in two ways, so Cursio left it as it is.").to_string(),
            Refusal::Reformats => tr!("Cursio could not change the file without rewriting how it is laid out, so it left it as it is.").to_string(),
            Refusal::NoFolder => tr_f!("{title} has no folder here yet, so there is nowhere to save this.", title = title),
            Refusal::Changed => tr!("The file changed while Cursio was saving, so Cursio left it as it is. Try again.").to_string(),
            Refusal::NoBackup(why) => tr_f!("Cursio could not keep a backup of the file first ({why}), so it changed nothing.", why = why),
            Refusal::Failed(why) => tr_f!("The file was not saved: {why}.", why = why),
        }
    }
}

/// Sets `path` of `vendor`'s settings file to `put`.
pub fn set(vendor: VendorId, file: &Path, path: &[&str], put: Put<'_>) -> Result<Done, Refusal> {
    change(&Place::here(vendor, file), path, Act::Set(put))
}

/// Takes `path` out of the file: the agent is on its own default for it again.
pub fn unset(vendor: VendorId, file: &Path, path: &[&str]) -> Result<Done, Refusal> {
    change(&Place::here(vendor, file), path, Act::Unset)
}

/// Puts `path` back as `was` says (`Done::was` of the change that is undone): the value as it was spelled, or no value.
pub fn put_back(vendor: VendorId, file: &Path, path: &[&str], was: &Was) -> Result<Done, Refusal> {
    change(&Place::here(vendor, file), path, Act::Back(was))
}

/// A rule that `forget_rule` took out of a list, with the place it stood in: what `put_back_rule` needs to put it back where it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gone {
    pub list: RuleList,
    pub text: String,
    /// Where in the list the rule stood (0 is the first); where the rule was not there any more, 0.
    pub at: usize,
    /// False when the list did not hold the rule (somebody took it out before the press): nothing was written and no backup was kept.
    pub changed: bool,
}

/// Takes the rule `text` out of the list `list` of `permissions` in the file of `vendor`, and out of that list alone: the first string of it that reads as `text` (a rule that stands in
/// the other list stays, and so does a second copy in this one), found by what it says and not by the place it had when the page read the file. Every other key, the order of
/// the keys and the indentation stay as they are. For the agents whose card has the rules (`rules::takes_out`) and for no other.
pub fn forget_rule(vendor: VendorId, file: &Path, list: RuleList, text: &str) -> Result<Gone, Refusal> {
    forget_rule_at(&Place::here(vendor, file), list, text)
}

/// Puts the rule `text` back into the list `list` before the rule that stands at `at` now (or at its end), as `Gone` says: what an `Undo` of `forget_rule` does.
/// None of it is done for a rule that the list holds already, so a second press changes nothing. It is the one thing that `forget_rule` is undone by; the
/// file is read again, so a rule that somebody added since stays.
pub fn put_back_rule(vendor: VendorId, file: &Path, gone: &Gone) -> Result<bool, Refusal> {
    put_back_rule_at(&Place::here(vendor, file), gone)
}

fn rule_list(place: &Place<'_>, list: RuleList) -> Result<[&'static str; 2], Refusal> {
    if rules::takes_out(place.vendor) { Ok(["permissions", list.key()]) } else { Err(Refusal::NotAKey) }
}

fn forget_rule_at(place: &Place<'_>, list: RuleList, text: &str) -> Result<Gone, Refusal> {
    let path = rule_list(place, list)?;
    let found = edit_json(place, false, |base| json::remove_element(base, &path, text))?;
    let (at, changed) = found.unwrap_or((0, false));
    Ok(Gone { list, text: text.to_string(), at, changed })
}

fn put_back_rule_at(place: &Place<'_>, gone: &Gone) -> Result<bool, Refusal> {
    let path = rule_list(place, gone.list)?;
    let element = json::json_string(&gone.text);
    // A rule that is in the list already is not put in a second time: what the person did since stays, and a second `Undo` is nothing.
    let held = |base: &str| json::elements(base, &path).map(|held| held.is_some_and(|held| held.iter().any(|one| one.is_string && one.text == gone.text)));
    let done = edit_json(place, false, |base| {
        if held(base)? { Ok(None) } else { json::insert_element(base, &path, gone.at, &element).map(|new| Some((new, ()))) }
    })?;
    Ok(done.is_some_and(|(_, changed)| changed))
}

/// Where a change happens: the agent, its file, the folder of Cursio's own that keeps the day's backup, and the day.
struct Place<'a> {
    vendor: VendorId,
    file: &'a Path,
    copies: PathBuf,
    day: String,
}

impl<'a> Place<'a> {
    fn here(vendor: VendorId, file: &'a Path) -> Place<'a> {
        Place {
            vendor,
            file,
            copies: crate::config::data_dir().join("settings-backups").join(vendor.spec().key),
            day: crate::project::threads::day_of(std::time::SystemTime::now()),
        }
    }
}

enum Act<'a> {
    Set(Put<'a>),
    Unset,
    Back(&'a Was),
}

/// The key of `vendor`'s card that the page writes at `path`, and the format of the file it is in: the one question that decides whether a file is opened at all. A file whose
/// agent also reads comments in it (JSONC) is never written.
fn written_key(vendor: VendorId, path: &[&str]) -> Result<(SettingKey, FileFormat), Refusal> {
    written_in(vendor.spec().settings_sheet.ok_or(Refusal::NotAKey)?, path)
}

/// `written_key` for a card that is given: what a card may have written is decided by its own words alone.
fn written_in(sheet: &SettingsSheet, path: &[&str]) -> Result<(SettingKey, FileFormat), Refusal> {
    let file = sheet.file.ok_or(Refusal::NotAKey)?;
    if !matches!(file.format, FileFormat::Toml | FileFormat::Json) {
        return Err(Refusal::NotAKey);
    }
    let key = sheet.keys.iter().find(|key| key.kind.is_written() && key.paths.contains(&path)).copied().ok_or(Refusal::NotAKey)?;
    Ok((key, file.format))
}

/// The word or the switch that a key is told to be, as the card allows it: only the card's own words for a choice, and the two sides of a switch.
enum Told {
    Word(&'static str),
    Flag(bool),
}

fn told(key: &SettingKey, put: Put<'_>) -> Result<Told, Refusal> {
    match (key.kind, put) {
        (KeyKind::Pick(pick), Put::Word(word)) => pick.words.iter().find(|own| own.value == word).map(|own| Told::Word(own.value)).ok_or(Refusal::NotAChoice),
        (KeyKind::Toggle, Put::Flag(on)) => Ok(Told::Flag(on)),
        _ => Err(Refusal::NotAChoice),
    }
}

/// The value a TOML key takes for what it is told to be.
fn value_for(key: &SettingKey, put: Put<'_>) -> Result<Value, Refusal> {
    Ok(match told(key, put)? {
        Told::Word(word) => Value::from(word),
        Told::Flag(on) => Value::from(on),
    })
}

/// The value a JSON key takes for what it is told to be, as JSON text.
fn json_for(key: &SettingKey, put: Put<'_>) -> Result<String, Refusal> {
    Ok(match told(key, put)? {
        Told::Word(word) => json::json_string(word),
        Told::Flag(on) => on.to_string(),
    })
}

/// A value that a change of a JSON file recorded, read again: one string, number, switch or null, as it was spelled, with nothing around it.
fn json_scalar(text: &str) -> Result<String, Refusal> {
    match serde_json::from_str::<serde_json::Value>(text) {
        Ok(serde_json::Value::String(_) | serde_json::Value::Number(_) | serde_json::Value::Bool(_) | serde_json::Value::Null) if text.trim() == text => Ok(text.to_string()),
        _ => Err(Refusal::NotOneValue),
    }
}

/// A value that a change recorded, read again: one word, number, date or switch, as it was spelled. What a change recorded has no space and no comment
/// around it, so a text that has either, or holds a list or a table, was not recorded by one.
fn scalar(text: &str) -> Result<Value, Refusal> {
    match text.parse::<Value>() {
        Ok(mut value @ (Value::String(_) | Value::Integer(_) | Value::Float(_) | Value::Boolean(_) | Value::Datetime(_))) if spelled(&value) == text => {
            *value.decor_mut() = Decor::default();
            Ok(value)
        }
        _ => Err(Refusal::NotOneValue),
    }
}

fn change(place: &Place<'_>, path: &[&str], act: Act<'_>) -> Result<Done, Refusal> {
    let (key, format) = written_key(place.vendor, path)?;
    match format {
        FileFormat::Json => change_json(place, &key, path, act),
        _ => change_toml(place, &key, path, act),
    }
}

/// The change of a key of a JSON file: the value is set in the place it stands, or put after the last key of its object; a key that is taken out takes its comma with it. The text
/// of the file is changed in the one place (`json.rs`) and nothing else of it is printed again.
fn change_json(place: &Place<'_>, key: &SettingKey, path: &[&str], act: Act<'_>) -> Result<Done, Refusal> {
    let wanted = match act {
        Act::Set(put) => Some(json_for(key, put)?),
        Act::Back(Was::Value(text)) => Some(json_scalar(text)?),
        Act::Back(Was::Unset) | Act::Unset => None,
    };
    let none = Done { was: Was::Unset, changed: false };
    Ok(match wanted {
        // No file: taking a key out of nothing is nothing, and putting one in makes the file, in a folder that is there.
        Some(value) => match edit_json(place, true, |base| json::set(base, path, &value).map(Some))? {
            Some((was, changed)) => Done { was: was.map_or(Was::Unset, Was::Value), changed },
            None => none,
        },
        None => match edit_json(place, false, |base| json::unset(base, path))? {
            Some((was, changed)) => Done { was: Was::Value(was), changed },
            None => none,
        },
    })
}

/// What a file with nothing in it holds for a JSON agent, and what a file that is made holds before its first key: an object with nothing in it.
const NEW_JSON: &str = "{}\n";

/// The fault of the text as a refusal that says where the text stopped being JSON.
fn refused(text: &str, fault: json::Fault) -> Refusal {
    match fault {
        json::Fault::Invalid(at) => Refusal::NotValidJson { line: Some(json::line_of(text, at)) },
        json::Fault::Twice => Refusal::Twice,
        json::Fault::NotOneValue => Refusal::NotOneValue,
        json::Fault::Reformats => Refusal::Reformats,
    }
}

/// What every change of a JSON file has in common: the turn of the folder, the file read (and refused where it may not be changed), its line ends and its byte order mark kept, `edit` run on
/// its text, and what `edit` made saved at the same door as a TOML file is (the backup of the day, the mode, the check that nobody wrote the file since it was read). `edit` says none where there
/// is nothing to change, and what it found where there is. A file that is not there is made for an edit that needs one (`create`), in a folder that is there; a file with nothing in it is read as
/// an object with nothing in it. What comes back is what `edit` found and whether the file was written; none where `edit` had nothing to change.
fn edit_json<T>(place: &Place<'_>, create: bool, edit: impl FnOnce(&str) -> Result<Option<(String, T)>, json::Fault>) -> Result<Option<(T, bool)>, Refusal> {
    let _turn = crate::install::hold(&atomic_file::resolved(place.file).unwrap_or_else(|_| place.file.to_path_buf()));
    let Some(disk) = read(place.file)? else {
        if !create {
            return Ok(None);
        }
        folder_is_there(place.file)?;
        let Some((new, found)) = edit(NEW_JSON).map_err(|fault| refused(NEW_JSON, fault))? else { return Ok(None) };
        save(place, None, new)?;
        return Ok(Some((found, true)));
    };
    let breaks = Breaks::of(&disk.text)?;
    let (mark, body) = match disk.text.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", disk.text.as_str()),
    };
    let plain = breaks.to_lf(body);
    let base: &str = if plain.trim().is_empty() { NEW_JSON } else { &plain };
    let Some((new, found)) = edit(base).map_err(|fault| refused(base, fault))? else { return Ok(None) };
    if new == base {
        return Ok(Some((found, false)));
    }
    save(place, Some(&disk), format!("{mark}{}", breaks.to_file(new)))?;
    Ok(Some((found, true)))
}

fn change_toml(place: &Place<'_>, key: &SettingKey, path: &[&str], act: Act<'_>) -> Result<Done, Refusal> {
    let wanted = match act {
        Act::Set(put) => Some(value_for(key, put)?),
        Act::Back(Was::Value(text)) => Some(scalar(text)?),
        Act::Back(Was::Unset) | Act::Unset => None,
    };
    // `cursio hooks install codex` writes its trust tables into this same file under the turn of the folder (`install::hold`): this waits for that
    // turn, and that waits for this, so that neither writes over what the other did between its reading and its writing.
    let _turn = crate::install::hold(&atomic_file::resolved(place.file).unwrap_or_else(|_| place.file.to_path_buf()));
    let Some(disk) = read(place.file)? else {
        // No file: taking a key out of nothing is nothing, and putting one in makes the file, in a folder that is there.
        let Some(value) = wanted else { return Ok(Done { was: Was::Unset, changed: false }) };
        folder_is_there(place.file)?;
        let mut doc = DocumentMut::new();
        let was = put_value(&mut doc, path, value)?;
        save(place, None, doc.to_string())?;
        return Ok(Done { was, changed: true });
    };
    let breaks = Breaks::of(&disk.text)?;
    let (mark, body) = match disk.text.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", disk.text.as_str()),
    };
    let plain = breaks.to_lf(body);
    let mut doc = plain.parse::<DocumentMut>().map_err(|error| Refusal::NotValid { line: error.span().map(|span| line_at(&plain, span.start)) })?;
    // `toml_edit` ends the line of the last key it prints, so a file whose last line has no line end is printed with one more: that is all it may add.
    let printed = doc.to_string();
    if printed != *plain && printed.strip_suffix('\n') != Some(&*plain) {
        return Err(Refusal::Reformats);
    }
    let was = match wanted {
        Some(value) => put_value(&mut doc, path, value)?,
        None => take_out(&mut doc, path)?,
    };
    let after = doc.to_string();
    if after == printed {
        return Ok(Done { was, changed: false });
    }
    let new = format!("{mark}{}", breaks.to_file(after));
    save(place, Some(&disk), new)?;
    Ok(Done { was, changed: true })
}

// ---- the file ------------------------------------------------------------------------------------------------------------------------

/// What the file held when it was read.
struct Disk {
    text: String,
    /// Who may use it: the new file has the same.
    mode: u32,
}

/// The file as it is, or none when it is not there. A file that is there and may not be changed says why.
fn read(file: &Path) -> Result<Option<Disk>, Refusal> {
    let meta = match std::fs::metadata(file) {
        Ok(meta) => meta,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Refusal::Failed(io_words::why(&error))),
    };
    if !meta.is_file() {
        return Err(Refusal::NotAFile);
    }
    if meta.len() > MAX_BYTES {
        return Err(Refusal::TooBig);
    }
    // A write that makes a new file beside this one and renames it over would take no notice of the bit: the person's word is kept.
    if meta.permissions().readonly() {
        return Err(Refusal::Failed(io_words::why(&Error::from(ErrorKind::PermissionDenied))));
    }
    let bytes = std::fs::read(file).map_err(|error| Refusal::Failed(io_words::why(&error)))?;
    let text = String::from_utf8(bytes).map_err(|_| Refusal::NotText)?;
    Ok(Some(Disk { text, mode: meta.permissions().mode() & 0o7777 }))
}

/// The folder where the file is made: it is there, or nothing is made.
fn folder_is_there(file: &Path) -> Result<(), Refusal> {
    let target = atomic_file::resolved(file).map_err(|error| Refusal::Failed(io_words::why(&error)))?;
    let folder = target.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    if folder.is_dir() { Ok(()) } else { Err(Refusal::NoFolder) }
}

/// How the lines of a file end: all the same, or the file is left alone (`toml_edit` prints every line with LF).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Breaks {
    Lf,
    Crlf,
}

impl Breaks {
    fn of(text: &str) -> Result<Breaks, Refusal> {
        let crlf = text.matches("\r\n").count();
        if crlf == 0 {
            Ok(Breaks::Lf)
        } else if crlf == text.matches('\n').count() {
            Ok(Breaks::Crlf)
        } else {
            Err(Refusal::MixedBreaks)
        }
    }

    fn to_lf(self, text: &str) -> Cow<'_, str> {
        match self {
            Breaks::Lf => Cow::Borrowed(text),
            Breaks::Crlf => Cow::Owned(text.replace("\r\n", "\n")),
        }
    }

    fn to_file(self, text: String) -> String {
        match self {
            Breaks::Lf => text,
            Breaks::Crlf => text.replace('\n', "\r\n"),
        }
    }
}

/// Keeps the backup of the day, then writes `new`: with the mode that the file had (a new file is for the person alone).
fn save(place: &Place<'_>, disk: Option<&Disk>, new: String) -> Result<(), Refusal> {
    if let Some(disk) = disk {
        // The agent edits this file too. What it wrote since it was read is not ours to take away.
        if std::fs::read(place.file).ok().as_deref() != Some(disk.text.as_bytes()) {
            return Err(Refusal::Changed);
        }
        keep_the_days_copy(place, disk.text.as_bytes())?;
    }
    let mode = disk.map_or(PRIVATE, |disk| Mode::Exact(disk.mode));
    atomic_file::write(place.file, new.as_bytes(), mode).map_err(|error| Refusal::Failed(io_words::why(&error)))
}

/// What the name of a backup of `file` has before its day and after it: `config-` and `.toml` for `config.toml`, `settings-` and nothing for a file that has
/// no name of its own.
fn copy_frame(file: &Path) -> (String, String) {
    let stem = file.file_stem().map_or_else(|| "settings".to_string(), |stem| stem.to_string_lossy().into_owned());
    let end = file.extension().map_or_else(String::new, |extension| format!(".{}", extension.to_string_lossy()));
    (format!("{stem}-"), end)
}

/// The name of the day's backup: the file's own name with the day before its extension, so an editor still knows what it is.
fn copy_name(file: &Path, day: &str) -> String {
    let (before, after) = copy_frame(file);
    format!("{before}{day}{after}")
}

/// The day that the name of a backup of `file` says, as a day number, and none for a name that is not one of its backups: another file's, one with an
/// extension that is not the file's, or one whose day is not a day of the calendar.
fn copy_day(file: &Path, name: &str) -> Option<i64> {
    let (before, after) = copy_frame(file);
    read_day(name.strip_prefix(before.as_str())?.strip_suffix(after.as_str())?)
}

/// The number of a day as `day_of` writes it, `2026-11-10` (four digits, two and two, with a dash between), counted from 1970-01-01; none for anything else,
/// the 30th of February too.
fn read_day(text: &str) -> Option<i64> {
    let mut parts = text.split('-');
    let (Some(year), Some(month), Some(day), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else { return None };
    let digits = |part: &str, count: usize| part.len() == count && part.bytes().all(|byte| byte.is_ascii_digit());
    if !(digits(year, 4) && digits(month, 2) && digits(day, 2)) {
        return None;
    }
    let (year, month, day) = (year.parse::<i64>().ok()?, month.parse::<i64>().ok()?, day.parse::<i64>().ok()?);
    ((1..=12).contains(&month) && (1..=crate::zone::days_in_month(year, month)).contains(&day)).then(|| crate::zone::days_from_civil(year, month, day))
}

/// How many days a backup is kept: when a new one is kept, the ones whose day is further back than this from the day of that change go (when they are beyond the newest
/// `KEEP_COPIES` too), so the folder does not grow for as long as the program is used. A person may want how the file stood a while ago (an agent can spoil its own file
/// and nobody sees it at once), so it is long, three months; a backup is only the size of a settings file, so it is not the disk that sets it. A backup of exactly this
/// many days back stays.
const KEEP_DAYS: i64 = 90;

/// How many of the newest backups stay whatever the clock says: the one of the day and the ninety before it, which is all that a clock that keeps time has in those days
/// (a backup is one for a day). A clock that jumps ahead makes every backup old at once, and the history of years went in one change; with these kept it takes away what the right
/// clock would have taken, the ones beyond them, and the days that a person did not change anything stay as they were.
const KEEP_COPIES: usize = KEEP_DAYS as usize + 1;

/// The text as it was before the first change of the day, in Cursio's folder: one file for each day, never replaced by a later change of that day.
fn keep_the_days_copy(place: &Place<'_>, text: &[u8]) -> Result<(), Refusal> {
    if text.is_empty() {
        return Ok(());
    }
    let copy = place.copies.join(copy_name(place.file, &place.day));
    if copy.exists() {
        return Ok(());
    }
    atomic_file::keep_copy(place.file, &copy, text).map_err(|error| Refusal::NoBackup(io_words::why(&error)))?;
    // The change goes on for the backup that is on the disk: what could not be tidied after it is no reason to refuse it.
    forget_old_copies(place, &copy);
    Ok(())
}

/// Takes away the backups of `place.file` whose day is more than `KEEP_DAYS` before the day of `place`, once `written` (the backup that was just kept) is on the
/// disk. Only a name that is a backup of this file (`copy_day`) is looked at, so what is not one stays, a folder of that name too; `written` and the newest `KEEP_COPIES`
/// backups there are stay whatever the clock says, and a backup that cannot be taken away stays. What comes back is how many went.
fn forget_old_copies(place: &Place<'_>, written: &Path) -> usize {
    let Some(today) = read_day(&place.day) else { return 0 };
    let Ok(entries) = std::fs::read_dir(&place.copies) else { return 0 };
    let mut copies: Vec<(i64, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let day = copy_day(place.file, entry.file_name().to_str()?)?;
            entry.metadata().ok()?.is_file().then(|| (day, entry.path()))
        })
        .collect();
    // The newest first: what is old by the clock is looked at only beyond the ones that stay.
    copies.sort_by_key(|(day, _)| std::cmp::Reverse(*day));
    let mut gone = 0;
    for (day, path) in copies.into_iter().skip(KEEP_COPIES) {
        if today - day > KEEP_DAYS && path != written && std::fs::remove_file(&path).is_ok() {
            gone += 1;
        }
    }
    gone
}

// ---- the tree --------------------------------------------------------------------------------------------------------------------------

/// The table that holds the last name of a path, below `doc`: made on the way (`make`) for a name that is not there, and none when it is not there and
/// none is made. A value where a table is needed is not replaced.
fn holder<'a>(doc: &'a mut DocumentMut, parents: &[&str], make: bool) -> Result<Option<&'a mut dyn TableLike>, Refusal> {
    let mut table: &mut dyn TableLike = doc.as_table_mut();
    for name in parents {
        let item = if make { Some(table.entry(name).or_insert(Item::Table(Table::new()))) } else { table.get_mut(name) };
        let Some(item) = item else { return Ok(None) };
        table = match item {
            Item::Table(inner) => inner,
            Item::Value(Value::InlineTable(inner)) => inner,
            _ => return Err(Refusal::NotOneValue),
        };
    }
    Ok(Some(table))
}

/// The one value at `leaf`, or none when the key is not there; a list or a table is not one value.
fn one_value<'a>(table: &'a dyn TableLike, leaf: &str) -> Result<Option<&'a Value>, Refusal> {
    match table.get(leaf) {
        None | Some(Item::None) => Ok(None),
        Some(Item::Value(Value::Array(_) | Value::InlineTable(_))) | Some(Item::Table(_)) | Some(Item::ArrayOfTables(_)) => Err(Refusal::NotOneValue),
        Some(Item::Value(value)) => Ok(Some(value)),
    }
}

/// A value as TOML, without the spaces and the comment around it.
fn spelled(value: &Value) -> String {
    let mut bare = value.clone();
    *bare.decor_mut() = Decor::default();
    bare.to_string()
}

/// Sets the key at `path` to `value`. A key that is there keeps its place, its comments, and the spaces and the comment after its value; a key that is
/// not there goes at the end of the keys of its table, and the table is made only when it is not there.
fn put_value(doc: &mut DocumentMut, path: &[&str], mut value: Value) -> Result<Was, Refusal> {
    let (leaf, parents) = path.split_last().ok_or(Refusal::NotAKey)?;
    let holder = holder(doc, parents, true)?.ok_or(Refusal::NotOneValue)?;
    let old = one_value(&*holder, leaf)?.map(|old| (old.decor().clone(), spelled(old)));
    let was = match old {
        Some((decor, text)) => {
            *value.decor_mut() = decor;
            Was::Value(text)
        }
        None => Was::Unset,
    };
    match holder.get_mut(leaf) {
        // In place: `insert` of a key that is there would format its key again, and the comments above it are part of that.
        Some(item) if !item.is_none() => *item = Item::Value(value),
        _ => {
            holder.insert(leaf, Item::Value(value));
        }
    }
    Ok(was)
}

/// What stood with a key beyond its value: the lines above it (blank lines and comments, whole lines) and the comment at the end of its line, which
/// is a line of its own once the key is gone.
fn words_of(table: &dyn TableLike, leaf: &str) -> String {
    let Some((key, item)) = table.get_key_value(leaf) else { return String::new() };
    let mut words = String::new();
    // The lines above the key, whole: what stands before the key on its own line (its indent) goes with the key.
    if let Some(above) = key.leaf_decor().prefix().and_then(RawString::as_str)
        && let Some(end) = above.rfind('\n')
    {
        words.push_str(&above[..=end]);
    }
    let after = match item {
        Item::Value(value) => value.decor().suffix().and_then(RawString::as_str),
        _ => None,
    };
    if let Some(after) = after
        && let Some(at) = after.find('#')
    {
        words.push_str(after[at..].trim_end());
        words.push('\n');
    }
    words
}

/// Gives `words` to the key after the one that was taken out (as lines above it), or else, with `back`, to the one before it (as lines after its
/// value); what no key of the table can take is given back.
fn hand_on(table: &mut dyn TableLike, order: &[String], at: usize, words: String, back: bool) -> Option<String> {
    for name in &order[at + 1..] {
        match table.get_mut(name) {
            Some(Item::Value(_)) => {
                if let Some(mut key) = table.key_mut(name) {
                    let decor = key.leaf_decor_mut();
                    let rest = decor.prefix().and_then(RawString::as_str).unwrap_or("").to_string();
                    decor.set_prefix(format!("{words}{rest}"));
                    return None;
                }
            }
            // A table with a header of its own. A dotted one and one that only holds others (`[a.b]` makes `a`) print no decor of their own.
            Some(Item::Table(next)) if !next.is_dotted() && !next.is_implicit() => {
                let rest = next.decor().prefix().and_then(RawString::as_str).unwrap_or("").to_string();
                next.decor_mut().set_prefix(format!("{words}{rest}"));
                return None;
            }
            _ => {}
        }
    }
    for name in order[..at].iter().rev().filter(|_| back) {
        if let Some(Item::Value(value)) = table.get_mut(name) {
            let rest = value.decor().suffix().and_then(RawString::as_str).unwrap_or("").to_string();
            value.decor_mut().set_suffix(format!("{rest}\n{}", words.trim_end_matches('\n')));
            return None;
        }
    }
    Some(words)
}

/// Whether a decor has no comment in it.
fn quiet(decor: &Decor) -> bool {
    let plain = |raw: Option<&RawString>| raw.and_then(RawString::as_str).is_none_or(|text| !text.contains('#'));
    plain(decor.prefix()) && plain(decor.suffix())
}

/// Takes the key at the end of `path` out, below `table`: what it was, and the words that stood with it that no neighbour could take. A table that has
/// nothing left and no comment of its own goes with it (the one that was made for the key, or one that prints as nothing), and its neighbour takes
/// the words in its place.
fn remove_at(table: &mut dyn TableLike, path: &[&str]) -> Result<Option<(Was, String)>, Refusal> {
    let Some((first, rest)) = path.split_first() else { return Ok(None) };
    if rest.is_empty() {
        let Some(old) = one_value(&*table, first)? else { return Ok(None) };
        let was = Was::Value(spelled(old));
        let words = words_of(&*table, first);
        let order: Vec<String> = table.iter().map(|(name, _)| name.to_string()).collect();
        let at = order.iter().position(|name| name == first).unwrap_or(0);
        table.remove(first);
        let left = if words.is_empty() { String::new() } else { hand_on(table, &order, at, words, true).unwrap_or_default() };
        return Ok(Some((was, left)));
    }
    let child: &mut dyn TableLike = match table.get_mut(first) {
        None | Some(Item::None) => return Ok(None),
        Some(Item::Table(inner)) => inner,
        Some(Item::Value(Value::InlineTable(inner))) => inner,
        Some(_) => return Err(Refusal::NotOneValue),
    };
    let Some((was, left)) = remove_at(child, rest)? else { return Ok(None) };
    let empty = matches!(table.get(first), Some(Item::Table(inner)) if inner.is_empty() && quiet(inner.decor()));
    if left.is_empty() && !empty {
        return Ok(Some((was, left)));
    }
    let order: Vec<String> = table.iter().map(|(name, _)| name.to_string()).collect();
    let at = order.iter().position(|name| name == first).unwrap_or(0);
    if empty {
        table.remove(first);
    }
    // The words that came up are given to what follows the table; a table that is gone may give them to what stood before it too, and one that stays
    // gives them up to the end of the file where it is the last.
    let left = if left.is_empty() { left } else { hand_on(table, &order, at, left, empty).unwrap_or_default() };
    Ok(Some((was, left)))
}

/// Takes the key at `path` out of the document; the words that stood with it and fit nowhere else go to the end of the file.
fn take_out(doc: &mut DocumentMut, path: &[&str]) -> Result<Was, Refusal> {
    let Some((was, left)) = remove_at(doc.as_table_mut(), path)? else { return Ok(Was::Unset) };
    if !left.is_empty() {
        let rest = doc.trailing().as_str().unwrap_or("").to_string();
        doc.set_trailing(format!("{left}{rest}"));
    }
    Ok(was)
}
