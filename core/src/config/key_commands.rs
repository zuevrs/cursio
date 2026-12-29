//! `[[key_commands]]` (b3659; Cursor's `runCommands`, and the shortcuts of Rex that hold a list): one key that runs several commands of the window one after
//! another.
//!
//! ```toml
//! [[key_commands]]
//! keys = ["alt-cmd-r"]            # one key, or a list of them: each is one chord that holds Command, Control or Option (or is a function key),
//!                                 # and not a sequence, a key after the prefix or a double tap
//! commands = ["split-right", "focus-pane-right", "new-terminal"]
//!                                 # the ids that `[keys]` takes, in the order they run
//! name = "A terminal on the right" # not said: the names of the commands, one after another
//! ```
//!
//! This module only READS the text, as `key_runs.rs` does: the words stay words (a chord is not parsed here and an id is not looked up), so the headless
//! build keeps and writes the table whole, and what is wrong with a table that is readable is told by the window's side, `keymap::run_commands`.
//! What cannot be read at all is left out with a line in `KeyCommands::problems`, and the file keeps it: this module never writes.

/// The most entries a file may have: a key that runs a few commands is a few of the person's own, and a longer list is a second palette.
pub const MOST_ENTRIES: usize = 32;

/// The most keys one entry may have.
pub const MOST_KEYS: usize = 8;

/// The most commands one entry may run: a longer run is a program, and `[[key_run]]` is where a program goes.
pub const MOST_COMMANDS: usize = 8;

/// The most letters of a name: the page says it as it is.
pub const MOST_NAME: usize = 40;

/// One entry, as the file says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyCommand {
    /// What the file calls it; none says the names of its commands.
    pub name: Option<String>,
    /// The keys that run it, each as the file says it (`alt-cmd-r`).
    pub keys: Vec<String>,
    /// The ids of the commands, in the order they run, each as the file says it (`split-right`).
    pub commands: Vec<String>,
}

/// What `[[key_commands]]` says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyCommands {
    pub entries: Vec<KeyCommand>,
    /// What could not be read, a line each, in plain words.
    pub problems: Vec<String>,
}

/// What an entry may say, for the line that names a word that is none of them.
const SETTINGS: &str = "keys, commands, name";

impl KeyCommands {
    /// Reads the file's `key_commands` (its value in the file's table), a table at a time: one that is wrong is told and left out, the others are kept.
    pub fn read(value: Option<&toml::Value>) -> KeyCommands {
        let mut read = KeyCommands::default();
        let Some(value) = value else { return read };
        let toml::Value::Array(tables) = value else {
            read.problems.push("key_commands is not a list of tables ([[key_commands]]): it is left out".to_string());
            return read;
        };
        for (at, table) in tables.iter().enumerate() {
            if read.entries.len() >= MOST_ENTRIES {
                read.problems.push(format!("key_commands: more than {MOST_ENTRIES} entries, from the {} on they are left out", at + 1));
                break;
            }
            let toml::Value::Table(table) = table else {
                read.problems.push(format!("key_commands {} is not a table: it is left out", at + 1));
                continue;
            };
            if let Some(entry) = read_one(at + 1, table, &mut read.problems) {
                read.entries.push(entry);
            }
        }
        read
    }
}

/// A word of the file as one short line of plain text: no control letter, none of the marks that turn a line round (`wire::is_turning`, which a name in a file that was
/// copied from somewhere may carry, and which would set the line that tells of it the other way), cut on a whole cluster.
fn short(text: &str, most: usize) -> String {
    let shown: String = text.trim().chars().filter(|letter| !letter.is_control()).collect();
    let shown = crate::wire::without_turning(&shown);
    crate::graphemes::head(&shown, most).to_string()
}

/// How an entry is called in a line of words that is about it: its name, else its place in the file.
fn called(at: usize, table: &toml::Table) -> String {
    match table.get("name") {
        Some(toml::Value::String(text)) if !text.trim().is_empty() => format!("key_commands \"{}\"", short(text, 40)),
        _ => format!("key_commands {at}"),
    }
}

/// One table of `[[key_commands]]`; `at` counts from one, for the words of a table that has no name.
fn read_one(at: usize, table: &toml::Table, problems: &mut Vec<String>) -> Option<KeyCommand> {
    let who = called(at, table);
    let mut keys: Vec<String> = Vec::new();
    let mut commands: Vec<String> = Vec::new();
    let mut name: Option<String> = None;
    for (key, value) in table {
        match (key.as_str(), value) {
            ("keys", toml::Value::String(text)) => keys.push(text.trim().to_string()),
            ("keys", toml::Value::Array(items)) => {
                for item in items {
                    match item {
                        toml::Value::String(text) if !text.trim().is_empty() => {
                            if keys.len() >= MOST_KEYS {
                                problems.push(format!("{who}: more than {MOST_KEYS} keys, the rest are left out"));
                                break;
                            }
                            keys.push(text.trim().to_string());
                        }
                        _ => problems.push(format!("{who}: a key that is not text is left out")),
                    }
                }
            }
            ("keys", _) => problems.push(format!("{who}: keys is not a key or a list of keys: the entry has none")),
            ("commands", toml::Value::String(text)) => commands.push(text.trim().to_string()),
            ("commands", toml::Value::Array(items)) => {
                for item in items {
                    match item {
                        toml::Value::String(text) if !text.trim().is_empty() => {
                            if commands.len() >= MOST_COMMANDS {
                                problems.push(format!("{who}: more than {MOST_COMMANDS} commands, the rest are left out"));
                                break;
                            }
                            commands.push(text.trim().to_string());
                        }
                        _ => problems.push(format!("{who}: a command that is not text is left out")),
                    }
                }
            }
            ("commands", _) => problems.push(format!("{who}: commands is not a command or a list of commands: the entry has none")),
            ("name", toml::Value::String(text)) if !text.trim().is_empty() => name = Some(short(text, MOST_NAME)),
            ("name", toml::Value::String(_)) => {}
            ("name", _) => problems.push(format!("{who}: name is not text: the names of the commands are used")),
            (other, _) => problems.push(format!("{who}: {other} is not a setting of a key that runs commands ({SETTINGS}): ignored, and left in the file")),
        }
    }
    keys.retain(|word| !word.is_empty());
    commands.retain(|word| !word.is_empty());
    if commands.is_empty() {
        problems.push(format!("{who} has no commands: it is left out"));
        return None;
    }
    if keys.is_empty() {
        problems.push(format!("{who} has no key: nothing would run it, so it is left out"));
        return None;
    }
    Some(KeyCommand { name, keys, commands })
}
