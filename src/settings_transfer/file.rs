//! The settings file: what it says, how it is written out of a person's own `config.toml`, and how a file that someone else wrote is read.
//!
//! The file is TOML of one shape and no other: three words at the top (`format`, `version`, `from`) and one table for each section that travels, whose entries are one word, one number or one
//! switch each, and a list of key words for a shortcut. It is data: it has no table inside a table, no path, no link to another file and no variable that is filled in when it is read, and
//! nothing reads a file or a folder because of what is in it (`read` is a function of the text alone). Anything else in a file is named to the person, left as it is and never applied.
//!
//! A file is read strictly, and the answer to a doubt is no: a value of another kind than its setting takes, a word that is not one of the setting's, a number outside its range, a key that is not
//! in the one spelling a file has, a name twice, more than the file may have, are each left behind and said. A file of another format or a newer version, or one that is too big or does not
//! read as TOML, is refused whole.

use super::allow::{self, Field, Left, Place, Section, Why, tidy};
use super::keys::{self, KeyEntry, MOST_KEYS_OF_ONE, Portable};
use super::Platform;
use toml::Value;

/// What the first line of the data says it is.
pub const FORMAT: &str = "cursio-settings";

/// The version of the file's shape. A file with a greater number is of a Cursio that has more than this one; a number that is not one of the shapes this Cursio reads is never guessed at.
pub const VERSION: i64 = 1;

/// The most bytes that a file has. A settings file of everything it carries is about three thousand.
pub const MOST_BYTES: usize = 64 * 1024;

/// The most entries, in all the tables of a file, that are read. More than any Cursio writes (about a hundred and fifty), and still too few for a file made to be slow to read.
const MOST_ENTRIES: usize = 400;

/// The most bytes of one text of the file that is looked at.
const MOST_TEXT_BYTES: usize = 200;

/// Why a file is not taken at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    TooBig,
    /// Not TOML, or not text. The line where the reading stopped, counted from 1; none when it is not known.
    Unreadable { line: Option<usize> },
    /// TOML, but not one of these: no `format` or another one.
    NotOurs,
    /// Of a later shape than this Cursio reads.
    Newer(i64),
    /// The first words are there but make no sense (`version` is a word, `from` is neither `mac` nor `windows`).
    Heading,
    /// A table or a list inside a list where an entry is: no settings file has one.
    Nested,
    TooMany,
    /// The file could not be opened or read at all: what the system said, in words.
    Unopened(String),
}

impl Refusal {
    pub fn words(&self) -> String {
        match self {
            Refusal::TooBig => tr!("This file is too big to be a settings file").to_string(),
            Refusal::Unreadable { line: Some(line) } => tr_f!("This file has a mistake at line {line}, so it cannot be read", line = line),
            Refusal::Unreadable { line: None } => tr!("This file cannot be read as a settings file").to_string(),
            Refusal::NotOurs => tr!("This is not a Cursio settings file").to_string(),
            Refusal::Newer(_) => tr!("This file is from a newer Cursio. Update Cursio to open it").to_string(),
            Refusal::Heading => tr!("The start of this file does not say what it is").to_string(),
            Refusal::Nested => tr!("A setting in this file holds another table, which a settings file never does").to_string(),
            Refusal::TooMany => tr!("This file has more settings than a settings file holds").to_string(),
            Refusal::Unopened(words) => words.clone(),
        }
    }
}

/// A file that has been read: what it carries, and what it names that is not taken.
#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub from: Platform,
    /// The settings of the list that the file has, each with a value that its setting takes, in the order of the list.
    pub values: Vec<(&'static Field, Value)>,
    /// The shortcuts of the list that the file has, in the order of the keymap's table.
    pub keys: Vec<KeyEntry>,
    /// What the file has that is not taken, and why.
    pub unsupported: Vec<Left>,
}

/// A file made from a person's settings.
#[derive(Clone, Debug)]
pub struct Made {
    pub text: String,
    /// How many each section carries; a section that has nothing is not in it.
    pub counts: Vec<(Section, usize)>,
    /// What the person has in those sections that the file leaves behind, and why.
    pub left: Vec<Left>,
}

impl Made {
    pub fn carries(&self) -> usize {
        self.counts.iter().map(|(_, count)| count).sum()
    }
}

/// The settings that a file would say, made from the text of the person's `config.toml` (none when there is no such file yet) for the sections picked. Nothing is read but what the lists allow
/// (`allow.rs`), and nothing is written to any place: the text is the whole of the answer.
pub fn export(config: Option<&str>, from: Platform, picked: &[Section]) -> Result<Made, Refusal> {
    let settings = match config {
        Some(text) => parse_table(text)?,
        None => toml::Table::new(),
    };
    let mut doc = toml_edit::DocumentMut::new();
    doc["format"] = toml_edit::value(FORMAT);
    doc["version"] = toml_edit::value(VERSION);
    doc["from"] = toml_edit::value(from.word());
    let mut counts = Vec::new();
    let mut left = Vec::new();
    for section in Section::ALL.into_iter().filter(|section| picked.contains(section)) {
        let mut table = toml_edit::Table::new();
        let mut count = 0;
        if section == Section::Keys {
            let (entries, behind) = keys::from_settings(&settings, from);
            left.extend(behind);
            // The table of the keymap is the order the page lists them in; the list of ids is only a list.
            for entry in entries {
                let mut chords = toml_edit::Array::new();
                for chord in &entry.chords {
                    chords.push(chord.word());
                }
                table.insert(entry.id, toml_edit::value(chords));
                count += 1;
            }
        } else {
            for field in allow::fields_of(section) {
                let Some(raw) = field.read(&settings) else { continue };
                let value = if field.is_look() { allow::own_look_word(&raw) } else { raw };
                match field.domain.accept(&value) {
                    Ok(value) => {
                        table.insert(field.id, toml_edit::Item::Value(edit_value(&value)));
                        count += 1;
                    }
                    Err(why) => left.push(Left { place: Place::Setting(field), why }),
                }
            }
        }
        if count > 0 {
            table.set_implicit(false);
            doc[section.word()] = toml_edit::Item::Table(table);
            counts.push((section, count));
        }
    }
    Ok(Made { text: format!("{HEADER}{doc}"), counts, left })
}

/// The lines that open a file, for a person who opens it in an editor.
const HEADER: &str = "# Cursio settings, saved to carry to another computer.\n# This is plain data: nothing in it runs, and it names no account, folder, project or program.\n# Cursio shows what it would change before it changes anything.\n";

fn edit_value(value: &Value) -> toml_edit::Value {
    match value {
        Value::Boolean(on) => toml_edit::Value::from(*on),
        Value::Integer(number) => toml_edit::Value::from(*number),
        Value::Float(number) => toml_edit::Value::from(*number),
        Value::String(text) => toml_edit::Value::from(text.as_str()),
        // `accept` takes no other kind.
        other => toml_edit::Value::from(other.to_string()),
    }
}

/// A TOML text as a table, or the line where it stopped being one.
fn parse_table(text: &str) -> Result<toml::Table, Refusal> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    toml::from_str::<toml::Table>(text).map_err(|error| {
        let line = error.span().map(|span| text.get(..span.start).unwrap_or_default().matches('\n').count() + 1);
        Refusal::Unreadable { line }
    })
}

/// What a file says. Nothing is applied here: this is only the reading, which a preview is made from.
pub fn read(text: &str) -> Result<Document, Refusal> {
    if text.len() > MOST_BYTES {
        return Err(Refusal::TooBig);
    }
    let table = parse_table(text)?;
    if table.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(Refusal::NotOurs);
    }
    let version = table.get("version").and_then(Value::as_integer).ok_or(Refusal::Heading)?;
    if version > VERSION {
        return Err(Refusal::Newer(version));
    }
    if version < 1 {
        return Err(Refusal::Heading);
    }
    let from = table.get("from").and_then(Value::as_str).and_then(Platform::from_word).ok_or(Refusal::Heading)?;
    let mut seen = 0usize;
    let mut doc = Document { from, values: Vec::new(), keys: Vec::new(), unsupported: Vec::new() };
    for (name, value) in &table {
        seen += 1;
        match (name.as_str(), value) {
            ("format" | "version" | "from", _) => {}
            (word, Value::Table(entries)) if Section::from_word(word).is_some() => {
                let section = Section::from_word(word).unwrap_or(Section::Appearance);
                read_section(section, entries, &mut seen, &mut doc)?;
            }
            (other, _) => doc.unsupported.push(Left { place: Place::Named(tidy(other)), why: Why::NotCarried }),
        }
        if seen > MOST_ENTRIES {
            return Err(Refusal::TooMany);
        }
    }
    // The order of the lists, and not the order of the file, so that two files that say the same read the same.
    doc.values.sort_by_key(|(field, _)| allow::FIELDS.iter().position(|each| each.id == field.id && each.section == field.section));
    doc.keys.sort_by_key(|entry| keys::SAFE_ACTIONS.iter().position(|id| *id == entry.id));
    Ok(doc)
}


/// The file at `path`, read within the bounds of a settings file: only a plain file is opened (a pipe or a device may never end, and a link to one is no different), and no more than the most that a
/// settings file has is ever taken into memory, whatever the size of what is there.
pub fn read_path(path: &std::path::Path) -> Result<Document, Refusal> {
    use std::io::Read as _;
    let unopened = |error: std::io::Error| Refusal::Unopened(crate::io_words::cannot_at("read", path, &error));
    let metadata = std::fs::metadata(path).map_err(unopened)?;
    if !metadata.is_file() {
        return Err(Refusal::Unreadable { line: None });
    }
    if metadata.len() > MOST_BYTES as u64 {
        return Err(Refusal::TooBig);
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path).map_err(unopened)?.take(MOST_BYTES as u64 + 1).read_to_end(&mut bytes).map_err(unopened)?;
    if bytes.len() > MOST_BYTES {
        return Err(Refusal::TooBig);
    }
    let text = String::from_utf8(bytes).map_err(|_| Refusal::Unreadable { line: None })?;
    read(&text)
}

fn read_section(section: Section, entries: &toml::Table, seen: &mut usize, doc: &mut Document) -> Result<(), Refusal> {
    for (id, value) in entries {
        *seen += 1;
        if *seen > MOST_ENTRIES {
            return Err(Refusal::TooMany);
        }
        if matches!(value, Value::Table(_)) {
            return Err(Refusal::Nested);
        }
        if let Value::Array(list) = value {
            if list.iter().any(|one| matches!(one, Value::Table(_) | Value::Array(_))) {
                return Err(Refusal::Nested);
            }
        }
        if let Value::String(text) = value {
            // A family that the exporter accepted may use four UTF-8 bytes per letter.
            let limit = if section == Section::Terminal && id == "font_family" { 4 * allow::MOST_FAMILY_LETTERS } else { MOST_TEXT_BYTES };
            if text.len() > limit {
                doc.unsupported.push(Left { place: Place::Named(tidy(id)), why: Why::OutOfRange });
                continue;
            }
        }
        if section == Section::Keys {
            match key_entry(id, value) {
                Ok(entry) => doc.keys.push(entry),
                Err(why) => doc.unsupported.push(Left { place: Place::Named(tidy(id)), why }),
            }
            continue;
        }
        let Some(field) = allow::field_of(section, id) else {
            doc.unsupported.push(Left { place: Place::Named(tidy(id)), why: Why::NotCarried });
            continue;
        };
        match field.domain.accept(value) {
            Ok(value) => doc.values.push((field, value)),
            // A look that is not one of the named ones is one that the person who wrote the file had and this Cursio does not.
            Err(Why::OwnLook) => doc.unsupported.push(Left { place: Place::Setting(field), why: Why::UnknownLook }),
            Err(why) => doc.unsupported.push(Left { place: Place::Setting(field), why }),
        }
    }
    Ok(())
}

fn key_entry(id: &str, value: &Value) -> Result<KeyEntry, Why> {
    let id = keys::safe_id(id).ok_or(Why::NotCarried)?;
    let Value::Array(list) = value else { return Err(Why::WrongKind) };
    if list.len() > MOST_KEYS_OF_ONE {
        return Err(Why::OutOfRange);
    }
    let mut chords: Vec<Portable> = Vec::new();
    for word in list {
        let word = word.as_str().ok_or(Why::WrongKind)?;
        let one = Portable::parse(word).ok_or(Why::NotOneKey)?;
        if chords.contains(&one) {
            return Err(Why::Said2x);
        }
        chords.push(one);
    }
    Ok(KeyEntry { id, chords })
}
