//! `cursio setting`: every setting of the settings file, by its id (b3520).
//!
//! The window changes the file through `config_edit` and the window that runs follows the file when it changes, so a program that wants to change a
//! setting needs only a word for the key and a way of being told that it was wrong. This is that: `list` says every setting there is with what it is
//! now, `get ID` says one (and the older keys that the file still says for it), `set ID VALUE` writes it, and `reset ID` takes it out of the file so that its default answers again. The id of a key at the
//! top of the file is the key (`chain_hints`), and of a key in a table the table and the key (`terminal.scrollback`), as the file says them.
//!
//! Nothing here is a list of keys written by hand. The template of the file (`config::TEMPLATE`) names each key with the value it has when it is left out,
//! so its lines are what a setting may be, and a key that is added to the template is a setting that this knows by itself. But the template is comments
//! and says nothing true of where a key lives (a key that was added later stands under the header of the table that was last in the text), so WHERE a key
//! is read is not taken from it: it is asked of the reader of the config, which is the one that knows. A value that is of no type that the key takes is
//! refused by the reader at that key and nowhere else (`reads`), so a key is a setting in the table where such a value is refused. A reader that takes any
//! value and answers a word it does not know with the default and a line in the log (`font.cell_width`, `terminal.cursor_shape`) refuses nothing, so a
//! key like that stays in the table that the template put it under, when the reader has that table (`home`).
//! What is written is what Settings writes: the change goes through `config_edit::save_in`, which reads the file back as a config before it writes, and
//! does not make a change that would leave one that cannot be read, so a value that the reader refuses is refused here, in its words, and nothing is
//! written. Keys that stand in a list of tables (`[[machine]]`, `[[schedule]]`) or in a table that a person names (`[projects."..."]`) are entries and
//! not settings: their verbs are `machine`, `schedule` and `project`.

use crate::config::{self, Config};
use crate::config_edit::{self, Change, Setting};
use crate::install::Wrote;
use serde_json::{Value as Json, json};
use std::io::Write;
use std::path::Path;
use std::sync::OnceLock;
use toml_edit::{DocumentMut, TableLike, Value};

/// What a setting holds, as the value that the template shows for it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bool,
    Int,
    Float,
    Text,
    /// A list of words.
    List,
}

impl Kind {
    /// The word that `--json` says it by.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Bool => "bool",
            Kind::Int => "int",
            Kind::Float => "float",
            Kind::Text => "text",
            Kind::List => "list",
        }
    }
}

/// One setting: where it stands in the file, what it holds, and the value it has when the file does not say it (as the template writes it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The table of the key, or nothing for a key at the top of the file.
    pub table: &'static str,
    pub key: &'static str,
    pub kind: Kind,
    pub default: &'static str,
}

impl Entry {
    /// The word a program names it by: `chain_hints`, `terminal.scrollback`.
    pub fn id(&self) -> String {
        if self.table.is_empty() { self.key.to_string() } else { format!("{}.{}", self.table, self.key) }
    }
}

/// A line of the template that may be a setting: the key, what it holds, its default, and the table whose header was the last one above it, which is a guess
/// at where the key lives and no more.
struct Candidate {
    hint: &'static str,
    key: &'static str,
    kind: Kind,
    default: &'static str,
}

fn candidates() -> &'static [Candidate] {
    static ALL: OnceLock<Vec<Candidate>> = OnceLock::new();
    ALL.get_or_init(|| parse(for_the_life_of_the_program(config::template())))
}

/// A template that lasts as long as the program: `TEMPLATE` itself on a Mac and on Linux, and on Windows the one that is made from it (`config::template`: the keys that only a Mac has are left out and
/// the words are Windows') and kept, which is asked for once. A list of the settings that was read from `TEMPLATE` there would name keys that do nothing on a PC and give the defaults in a Mac's words.
fn for_the_life_of_the_program(template: std::borrow::Cow<'static, str>) -> &'static str {
    match template {
        std::borrow::Cow::Borrowed(text) => text,
        std::borrow::Cow::Owned(text) => Box::leak(text.into_boxed_str()),
    }
}

/// The tables that the template has a header for, once each: the places a key may be looked for.
fn hints() -> &'static [&'static str] {
    static ALL: OnceLock<Vec<&'static str>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut tables: Vec<&'static str> = Vec::new();
        for candidate in candidates() {
            if !candidate.hint.is_empty() && !tables.contains(&candidate.hint) {
                tables.push(candidate.hint);
            }
        }
        tables
    })
}

/// The candidates of a template: a line `# key = value`. The template is comments, so a line that says a header is `# [table]`; a list of tables
/// (`# [[machine]]`) and a table with a name of its own (`# [projects."..."]`, `# [plugin.example]`) hold entries, and what stands under them is not a setting.
/// A line that is a sentence which happens to say ` = ` is none either: its value is no value.
fn parse(template: &'static str) -> Vec<Candidate> {
    let mut hint: &'static str = "";
    let mut apart = false;
    let mut found: Vec<Candidate> = Vec::new();
    for line in template.lines() {
        let line = line.trim_end();
        let bare = line.strip_prefix("# ").unwrap_or(line);
        if bare.starts_with('[') && bare.ends_with(']') && !bare.contains(' ') {
            let inner = bare.trim_start_matches('[').trim_end_matches(']');
            if bare.starts_with("[[") || inner.contains('.') || inner.contains('"') {
                apart = true;
            } else {
                (hint, apart) = (inner, false);
            }
            continue;
        }
        if apart {
            continue;
        }
        let Some((key, text)) = bare.split_once(" = ") else { continue };
        let a_key = key.starts_with(|first: char| first.is_ascii_lowercase()) && key.chars().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '_');
        if !a_key {
            continue;
        }
        let Some((value, default)) = value_of(text.trim()) else { continue };
        let Some(kind) = kind_of(&value) else { continue };
        if found.iter().any(|one| one.hint == hint && one.key == key) {
            continue;
        }
        found.push(Candidate { hint, key, kind, default });
    }
    found
}

/// The value that `text` says, and the part of it that said it: a trailing comment (` # points`) is not part of the value.
fn value_of(text: &'static str) -> Option<(Value, &'static str)> {
    if let Ok(value) = text.parse::<Value>() {
        return Some((value, text));
    }
    let before = text.split_once(" #")?.0.trim();
    before.parse::<Value>().ok().map(|value| (value, before))
}

fn kind_of(value: &Value) -> Option<Kind> {
    match value {
        Value::Boolean(_) => Some(Kind::Bool),
        Value::Integer(_) => Some(Kind::Int),
        Value::Float(_) => Some(Kind::Float),
        Value::String(_) => Some(Kind::Text),
        Value::Array(items) if items.iter().all(Value::is_str) => Some(Kind::List),
        _ => None,
    }
}

/// What a value that no key takes is written as: a table and a list in a list. A key that the reader reads refuses both, and a key that it does not read is not asked.
const NO_KEY_TAKES: [&str; 2] = ["{ cursio_probe = 1 }", "[[1]]"];

/// Whether the reader of the config reads `key` in `table` (the top of the file for an empty `table`). It is asked by giving the key a value of a type that no key takes: a
/// key that is read refuses it, and the reader says so at that very key (`parse_keeping_the_good_keys` leaves it out and tells where); a key that is not read is ignored, as every
/// key of a newer build is.
fn reads(table: &str, key: &str) -> bool {
    let path = if table.is_empty() { key.to_string() } else { format!("{table}.{key}") };
    NO_KEY_TAKES.iter().any(|value| {
        let text = if table.is_empty() { format!("{key} = {value}\n") } else { format!("[{table}]\n{key} = {value}\n") };
        Config::parse_keeping_the_good_keys(&text).is_ok_and(|(_, left_out)| left_out.iter().any(|left| left.key == path))
    })
}

/// Whether the reader of the config has a table of this name. A table that is given a value which no table is (a whole number) is refused at its name, and one
/// that the reader does not have is ignored, as every table of a newer build is.
fn has_table(table: &str) -> bool {
    !table.is_empty() && Config::parse_keeping_the_good_keys(&format!("{table} = 1\n")).is_ok_and(|(_, left_out)| left_out.iter().any(|left| left.key == table))
}

/// The tables of the template that have keys of their own. A table that takes a key of any name (the starred models and the small-job model of each agent are kept
/// by the agent's name) answers for every key that is asked of it, so it is no place to look for a key that does not stand under its header.
fn fixed_tables() -> &'static [&'static str] {
    static ALL: OnceLock<Vec<&'static str>> = OnceLock::new();
    ALL.get_or_init(|| hints().iter().copied().filter(|table| !reads(table, "cursio_probe_key")).collect())
}

/// The table where the reader reads the key of a candidate, when it does: the table that the template put it under, else a table with keys of its own where a key
/// that was added under another header lives, else, for a key whose reader refuses nothing, the table of the template when the reader has it.
fn home(candidate: &Candidate) -> Option<&'static str> {
    let elsewhere = std::iter::once("").chain(fixed_tables().iter().copied());
    std::iter::once(candidate.hint)
        .chain(elsewhere)
        .find(|table| reads(table, candidate.key))
        .or_else(|| has_table(candidate.hint).then_some(candidate.hint))
}

/// Every setting that the template names, in the order it names them, each in the table where the reader reads it. Keys that the reader does not read at all are not here.
pub fn entries() -> &'static [Entry] {
    static ALL: OnceLock<Vec<Entry>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<Entry> = Vec::new();
        for candidate in candidates() {
            let Some(table) = home(candidate) else { continue };
            if !all.iter().any(|one| one.table == table && one.key == candidate.key) {
                all.push(Entry { table, key: candidate.key, kind: candidate.kind, default: candidate.default });
            }
        }
        all
    })
}

/// The setting that the word `id` names, when there is one: asked of the reader for this one key only, so that a line about one setting does not wait for all of them.
pub fn lookup(id: &str) -> Option<Entry> {
    let id = id.trim();
    let (table, key) = id.split_once('.').unwrap_or(("", id));
    let candidate = candidates().iter().find(|one| one.key == key && one.hint == table).or_else(|| candidates().iter().find(|one| one.key == key))?;
    let table = home(candidate).filter(|found| *found == table)?;
    Some(Entry { table, key: candidate.key, kind: candidate.kind, default: candidate.default })
}

/// A value as the file writes it, without what is said around it.
fn shown(value: &Value) -> String {
    match value {
        Value::String(text) => format!("{:?}", text.value()),
        Value::Integer(number) => number.value().to_string(),
        Value::Float(number) => format!("{:?}", number.value()),
        Value::Boolean(flag) => flag.value().to_string(),
        Value::Array(items) => format!("[{}]", items.iter().map(shown).collect::<Vec<_>>().join(", ")),
        other => other.to_string().trim().to_string(),
    }
}

fn json_of(value: &Value) -> Json {
    match value {
        Value::String(text) => json!(text.value()),
        Value::Integer(number) => json!(number.value()),
        Value::Float(number) => json!(number.value()),
        Value::Boolean(flag) => json!(flag.value()),
        Value::Array(items) => Json::Array(items.iter().map(json_of).collect()),
        other => json!(other.to_string().trim()),
    }
}

/// What the words after `set ID` are, for a setting of this kind, as a program may type them: a yes or a no is `true`, `on`, `yes` or `1` and `false`, `off`, `no` or `0`; a number
/// that is whole stays whole; text is the words as they were given; a list is the file's own `["a", "b"]`, or words with commas between them (`Menlo, Fira Code`), or, with no comma
/// in them, one entry for each word as it was given (`"Fira Code" Menlo`). Words that are not that are said, and nothing is written.
fn typed(entry: &Entry, words: &[String]) -> Result<Setting, String> {
    let id = entry.id();
    let text = words.join(" ");
    let said = crate::graphemes::head(&text, 40);
    match entry.kind {
        Kind::Bool => match text.trim().to_ascii_lowercase().as_str() {
            "true" | "on" | "yes" | "1" => Ok(Setting::Bool(true)),
            "false" | "off" | "no" | "0" => Ok(Setting::Bool(false)),
            _ => Err(format!("{id} takes yes or no, not {said:?}")),
        },
        Kind::Int | Kind::Float => {
            let number = text.trim();
            if entry.kind == Kind::Int
                && let Ok(whole) = number.parse::<i64>()
            {
                return Ok(Setting::Int(whole));
            }
            match number.parse::<f64>() {
                Ok(part) if part.is_finite() => Ok(Setting::Float(part)),
                _ => Err(format!("{id} takes a number, not {said:?}")),
            }
        }
        Kind::Text => Ok(Setting::Text(text)),
        Kind::List => {
            let trimmed = text.trim();
            if trimmed.starts_with('[') {
                let Ok(Value::Array(items)) = trimmed.parse::<Value>() else {
                    return Err(format!("{id} takes words, as `a, b` or [\"a\", \"b\"], not {said:?}"));
                };
                let entries: Option<Vec<String>> = items.iter().map(|item| item.as_str().map(str::to_string)).collect();
                return entries.map(Setting::List).ok_or_else(|| format!("{id} takes words, and a list of words has only words in it"));
            }
            let parts: Vec<&str> = if trimmed.contains(',') { trimmed.split(',').collect() } else { words.iter().map(String::as_str).collect() };
            Ok(Setting::List(parts.into_iter().map(str::trim).filter(|part| !part.is_empty()).map(str::to_string).collect()))
        }
    }
}

/// The settings that the word may have meant, for a line that says there is none: the ids that have it in them, or that end in it as a key.
fn near(word: &str) -> Vec<String> {
    let word = word.trim().to_ascii_lowercase();
    if word.is_empty() {
        return Vec::new();
    }
    entries().iter().map(Entry::id).filter(|id| id.contains(&word) || id.rsplit('.').next().is_some_and(|key| word.contains(key))).take(3).collect()
}

fn find(id: &str) -> Result<Entry, String> {
    lookup(id).ok_or_else(|| {
        let id = id.trim();
        let more = near(id);
        if more.is_empty() { format!("no setting is called {id}") } else { format!("no setting is called {id} (did you mean {}?)", more.join(" or ")) }
    })
}

/// The file as a document: one that is not there says nothing (every default answers), one that cannot be read or is not TOML is said.
fn read(file: &Path) -> Result<DocumentMut, String> {
    let text = match crate::os_fs::read_text(file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(format!("{}: {}", file.display(), crate::io_words::why(&error))),
    };
    text.parse::<DocumentMut>().map_err(|error| format!("{}: has a mistake, which has to be put right first ({})", file.display(), error.message()))
}

/// What the file says at a table (empty for the top) and a key, when it says it.
fn written_at(doc: &DocumentMut, table: &str, key: &str) -> Option<Value> {
    let top: &dyn TableLike = doc.as_table();
    let table: &dyn TableLike = if table.is_empty() { top } else { top.get(table)?.as_table_like()? };
    table.get(key)?.as_value().cloned()
}

/// What the file says of a setting, when it says it.
fn written(doc: &DocumentMut, entry: &Entry) -> Option<Value> {
    written_at(doc, entry.table, entry.key)
}

/// The older keys that a setting took the place of, as (table, key) with the table empty for a key at the top: the keys that the row of Settings takes out of the file with the key, when it writes
/// it and when it puts it back. The reader still reads them where the key says nothing, and for some of them over what the key says (`thread_calls = "grouped"` beside a `hide_calls`,
/// `bold_italic = "both"` beside a `force_styles`, a `cursor_blink_interval` beside a `cursor_blink_speed` that is not `custom`), so a `set` that left them would not be what the reader reads, and a
/// `reset` that left them would bring the older word back. `min_contrast` is the older name of `terminal_min_contrast`, which the reader takes for it: both in a table are the key given twice, which it refuses.
pub fn older_keys(entry: &Entry) -> &'static [(&'static str, &'static str)] {
    match (entry.table, entry.key) {
        ("font", "stroke_weight") => &[("font", "weight"), ("font", "thicken"), ("font", "thin")],
        ("", "thread_calls") => &[("", "show_thoughts"), ("", "hide_calls")],
        ("font", "bold_italic") => &[("font", "force_styles")],
        ("terminal", "cursor_blink_interval") => &[("terminal", "cursor_blink_speed")],
        ("terminal", "terminal_min_contrast") => &[("terminal", "min_contrast")],
        _ => &[],
    }
}

/// Whether the file has an older key that the setting took the place of: the reader still reads it, so the setting is not at its default while it is there.
fn has_older_keys(doc: &DocumentMut, entry: &Entry) -> bool {
    older_keys(entry).iter().any(|&(table, key)| written_at(doc, table, key).is_some())
}

/// The ids of the older keys that the file still says for the setting, as a program names a setting (`font.weight`): what `get` lists, since the value that it prints is the key's
/// own (or its default) and the reader may be reading one of these instead.
fn older_keys_said(doc: &DocumentMut, entry: &Entry) -> Vec<String> {
    older_keys(entry)
        .iter()
        .filter(|&&(table, key)| written_at(doc, table, key).is_some())
        .map(|&(table, key)| if table.is_empty() { key.to_string() } else { format!("{table}.{key}") })
        .collect()
}

/// The change to a setting's key, and the taking out of the older keys that it took the place of, as the row of Settings does it.
fn with_older_keys(entry: &Entry, change: Change) -> Vec<Change> {
    let older = older_keys(entry).iter().map(|&(table, key)| Change::Unset { table, key });
    std::iter::once(change).chain(older).collect()
}

fn default_of(entry: &Entry) -> Value {
    entry.default.parse::<Value>().unwrap_or_else(|_| Value::from(entry.default))
}

/// One setting as a program reads it: its id, what it holds, what it is now, what it is when the file leaves it out, and whether the file says it.
fn entry_json(entry: &Entry, now: Option<&Value>) -> Json {
    let default = default_of(entry);
    json!({
        "id": entry.id(),
        "kind": entry.kind.word(),
        "value": json_of(now.unwrap_or(&default)),
        "default": json_of(&default),
        "set": now.is_some(),
    })
}

const USAGE: &str = "usage: cursio setting [--json] list [--changed] [WORDS...] | get ID | set ID VALUE... | reset ID";

/// `cursio setting ...` on this computer's file. The exit is 0 for what was done, 1 for a setting or a value that was refused (nothing is written then) and 2 for words that are no command.
pub fn command(args: &[String]) -> i32 {
    run(args, &config::config_path(), &mut std::io::stdout(), &mut std::io::stderr())
}

fn run(args: &[String], file: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut json = false;
    let mut at = 0;
    while let Some(flag) = args.get(at).filter(|word| word.starts_with("--")) {
        match flag.as_str() {
            "--json" => json = true,
            other => {
                let _ = writeln!(err, "cursio setting: unknown option {other}\n{USAGE}");
                return 2;
            }
        }
        at += 1;
    }
    let rest = &args[at..];
    let Some(verb) = rest.first() else {
        let _ = writeln!(err, "cursio setting: list, get, set or reset?\n{USAGE}");
        return 2;
    };
    let words = &rest[1..];
    match verb.as_str() {
        "list" => list(words, json, file, out, err),
        "get" | "set" | "reset" => {
            let Some(id) = words.first() else {
                let _ = writeln!(err, "cursio setting: {verb} which setting?\n{USAGE}");
                return 2;
            };
            let more = &words[1..];
            match verb.as_str() {
                "set" if more.is_empty() => {
                    let _ = writeln!(err, "cursio setting: set {id} to what?\n{USAGE}");
                    2
                }
                "set" => set(id, more, json, file, out, err),
                _ => {
                    // One setting, and `--json` after it as it has always been taken: any other word is a mistake of the line, said and not dropped (`reset ID 5` is no `set ID 5`).
                    if let Some(extra) = more.iter().find(|word| *word != "--json") {
                        let said = if extra.starts_with("--") { format!("unknown option {extra}") } else { format!("{verb} takes one setting, and {extra} is not wanted") };
                        let _ = writeln!(err, "cursio setting: {said}\n{USAGE}");
                        return 2;
                    }
                    let json = json || !more.is_empty();
                    if verb == "get" { get(id, json, file, out, err) } else { reset(id, json, file, out, err) }
                }
            }
        }
        other => {
            let _ = writeln!(err, "cursio setting: {other}? (list, get, set or reset)\n{USAGE}");
            2
        }
    }
}

fn refused(err: &mut dyn Write, words: &str) -> i32 {
    let _ = writeln!(err, "cursio setting: {words}");
    1
}

fn list(words: &[String], json: bool, file: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut changed = false;
    let mut json = json;
    let mut filters: Vec<String> = Vec::new();
    for word in words {
        match word.as_str() {
            "--changed" => changed = true,
            "--json" => json = true,
            other if other.starts_with("--") => {
                let _ = writeln!(err, "cursio setting: unknown option {other}\n{USAGE}");
                return 2;
            }
            other => filters.push(other.to_ascii_lowercase()),
        }
    }
    let doc = match read(file) {
        Ok(doc) => doc,
        Err(words) => return refused(err, &words),
    };
    let rows: Vec<(&Entry, Option<Value>)> = entries()
        .iter()
        .filter(|entry| filters.iter().all(|word| entry.id().contains(word.as_str())))
        .map(|entry| (entry, written(&doc, entry)))
        .filter(|(_, now)| !changed || now.is_some())
        .collect();
    if json {
        let all: Vec<Json> = rows.iter().map(|(entry, now)| entry_json(entry, now.as_ref())).collect();
        let _ = writeln!(out, "{}", serde_json::to_string_pretty(&all).unwrap_or_default());
        return 0;
    }
    let width = rows.iter().map(|(entry, _)| entry.id().chars().count()).max().unwrap_or(0);
    for (entry, now) in &rows {
        let (value, note) = match now {
            Some(value) => (shown(value), ""),
            None => (entry.default.to_string(), "  (default)"),
        };
        let _ = writeln!(out, "{:<width$}  {value}{note}", entry.id());
    }
    0
}

fn get(id: &str, json: bool, file: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let entry = match find(id) {
        Ok(entry) => entry,
        Err(words) => return refused(err, &words),
    };
    let doc = match read(file) {
        Ok(doc) => doc,
        Err(words) => return refused(err, &words),
    };
    let now = written(&doc, &entry);
    let older = older_keys_said(&doc, &entry);
    if json {
        let mut said = entry_json(&entry, now.as_ref());
        if !older.is_empty() {
            said["older_keys"] = json!(older);
        }
        let _ = writeln!(out, "{}", serde_json::to_string_pretty(&said).unwrap_or_default());
    } else {
        let _ = writeln!(out, "{}", now.as_ref().map_or_else(|| entry.default.to_string(), shown));
        // The value stays alone on the line for whoever reads it; what the file also says is for the person.
        if !older.is_empty() {
            let _ = writeln!(
                err,
                "cursio setting: {} is also said by the older {} {} in the file, which Cursio still reads; set or reset {} to take {} out",
                entry.id(),
                if older.len() == 1 { "key" } else { "keys" },
                older.join(", "),
                entry.id(),
                if older.len() == 1 { "it" } else { "them" },
            );
        }
    }
    0
}

fn set(id: &str, words: &[String], json: bool, file: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let entry = match find(id) {
        Ok(entry) => entry,
        Err(words) => return refused(err, &words),
    };
    let setting = match typed(&entry, words) {
        Ok(setting) => setting,
        Err(words) => return refused(err, &format!("{words}, so nothing was written")),
    };
    let wrote = match config_edit::save_in(file, &with_older_keys(&entry, Change::Set { table: entry.table, key: entry.key, value: setting })) {
        Ok(wrote) => wrote,
        Err(words) => return refused(err, &format!("{}: {words}, so nothing was written", entry.id())),
    };
    let now = read(file).ok().and_then(|doc| written(&doc, &entry));
    let value = now.as_ref().map_or_else(|| entry.default.to_string(), shown);
    if json {
        let mut said = entry_json(&entry, now.as_ref());
        said["wrote"] = json!(matches!(wrote, Wrote::Changed { .. }));
        let _ = writeln!(out, "{}", serde_json::to_string_pretty(&said).unwrap_or_default());
    } else if matches!(wrote, Wrote::Nothing) {
        let _ = writeln!(out, "{} is already {value}", entry.id());
    } else {
        let _ = writeln!(out, "{} = {value}", entry.id());
    }
    0
}

fn reset(id: &str, json: bool, file: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let entry = match find(id) {
        Ok(entry) => entry,
        Err(words) => return refused(err, &words),
    };
    let was_set = match read(file) {
        Ok(doc) => written(&doc, &entry).is_some() || has_older_keys(&doc, &entry),
        Err(words) => return refused(err, &words),
    };
    if was_set && let Err(words) = config_edit::save_in(file, &with_older_keys(&entry, Change::Unset { table: entry.table, key: entry.key })) {
        return refused(err, &format!("{}: {words}, so nothing was written", entry.id()));
    }
    if json {
        let mut said = entry_json(&entry, None);
        said["wrote"] = json!(was_set);
        let _ = writeln!(out, "{}", serde_json::to_string_pretty(&said).unwrap_or_default());
    } else if was_set {
        let _ = writeln!(out, "{} is back at its default, {}", entry.id(), entry.default);
    } else {
        let _ = writeln!(out, "{} was not set: it is at its default, {}", entry.id(), entry.default);
    }
    0
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod template_walk_tests;
#[cfg(test)]
mod non_finite_tests;
#[cfg(test)]
mod older_keys_tests;
#[cfg(test)]
mod extra_words_tests;
#[cfg(test)]
mod template_tests;
