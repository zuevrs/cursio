//! `[[key_run]]` (k3 of `build184_rex_keys_sequences_modes_scripts`; Rex's `rex.action`): a key that runs a program of the person's own.
//!
//! ```toml
//! [[key_run]]
//! keys = ["cmd-shift-u"]          # one key, or a list of them: each is one chord that holds Command, Control or Option (or is a function key),
//!                                 # and not a sequence, a key after the prefix or a double tap
//! run = "~/bin/thing --flag"      # the command line, split into words as it stands: no shell (a pipe is `sh -c '...'`)
//! in = "background"               # not said: background. Or `pane` (a new pane beside the one in front, which runs the program itself) or
//!                                 # `new-terminal` (a new tab, whose shell is typed the line, so that its output stays to be read)
//! cwd = "~/work"                  # not said: the folder of the pane in front
//! name = "Thing"                  # not said: the program's name
//! ```
//!
//! This module only READS the text, as `key_modes.rs` does: the words stay words (a chord is not parsed here and a line is not split), so the headless
//! build keeps and writes the table whole, and what is wrong with a table that is readable is told by the window's side, `keymap::scripts`.
//! What cannot be read at all is left out with a line in `KeyRuns::problems`, and the file keeps it: this module never writes.

/// The most entries a file may have: a key that runs a program is a few of the person's own, and a longer list is a second launcher.
pub const MOST_RUNS: usize = 32;

/// The most keys one entry may have.
pub const MOST_KEYS: usize = 8;

/// The most letters of a command line (`[[service]]` has the same).
pub const MOST_LINE: usize = 1000;

/// The most letters of a name: the sheet and the notice say it as it is.
pub const MOST_NAME: usize = 40;

/// Where the program runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    /// Out of sight, with its output read (a little of it) and a failure told in one line. What an entry that says nothing has.
    #[default]
    Background,
    /// In a new pane beside the one in front, which runs the program itself as its own process: nothing is typed, and the pane closes when the program ends.
    Pane,
    /// In a new Terminal tab: the line is typed into its shell, so what it prints stays to be read.
    NewTerminal,
}

impl Place {
    /// The word the file has for it, for the tests that read it back.
    #[cfg(any(test, test_support))]
    pub fn word(self) -> &'static str {
        match self {
            Place::Background => "background",
            Place::Pane => "pane",
            Place::NewTerminal => "new-terminal",
        }
    }

    fn of(word: &str) -> Option<Place> {
        match word.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "background" => Some(Place::Background),
            "pane" => Some(Place::Pane),
            "new-terminal" => Some(Place::NewTerminal),
            _ => None,
        }
    }
}

/// One entry, as the file says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyRun {
    /// What the file calls it; none says the program's own name.
    pub name: Option<String>,
    /// The keys that run it, each as the file says it (`cmd-shift-u`).
    pub keys: Vec<String>,
    /// The command line, as one line.
    pub run: String,
    pub place: Place,
    /// The folder it runs in, as the file says it (`~/work`); none is the folder of the pane in front.
    pub cwd: Option<String>,
}

/// What `[[key_run]]` says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyRuns {
    pub runs: Vec<KeyRun>,
    /// What could not be read, a line each, in plain words.
    pub problems: Vec<String>,
}

/// What an entry may say, for the line that names a word that is none of them.
const SETTINGS: &str = "keys, run, in, cwd, name";

impl KeyRuns {
    /// Reads the file's `key_run` (its value in the file's table), a table at a time: one that is wrong is told and left out, the others are kept.
    pub fn read(value: Option<&toml::Value>) -> KeyRuns {
        let mut read = KeyRuns::default();
        let Some(value) = value else { return read };
        let toml::Value::Array(tables) = value else {
            read.problems.push("key_run is not a list of tables ([[key_run]]): it is left out".to_string());
            return read;
        };
        for (at, table) in tables.iter().enumerate() {
            if read.runs.len() >= MOST_RUNS {
                read.problems.push(format!("key_run: more than {MOST_RUNS} entries, from the {} on they are left out", at + 1));
                break;
            }
            let toml::Value::Table(table) = table else {
                read.problems.push(format!("key_run {} is not a table: it is left out", at + 1));
                continue;
            };
            if let Some(run) = read_one(at + 1, table, &mut read.problems) {
                read.runs.push(run);
            }
        }
        read
    }

    /// Whether the file has no entry that could be read, for the tests (the window asks `Scripts`, which is what is left after the keys are judged).
    #[cfg(any(test, test_support))]
    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }
}

/// How an entry is called in a line of words that is about it: its name, else its command line cut short, else its place in the file.
fn called(at: usize, table: &toml::Table) -> String {
    let word = |key: &str| match table.get(key) {
        Some(toml::Value::String(text)) if !text.trim().is_empty() => {
            let shown: String = text.trim().chars().filter(|letter| !letter.is_control()).collect();
            Some(crate::graphemes::head(&shown, 40).to_string())
        }
        _ => None,
    };
    match word("name").or_else(|| word("run")) {
        Some(name) => format!("key_run \"{name}\""),
        None => format!("key_run {at}"),
    }
}

/// One table of `[[key_run]]`; `at` counts from one, for the words of a table that has no name.
fn read_one(at: usize, table: &toml::Table, problems: &mut Vec<String>) -> Option<KeyRun> {
    let who = called(at, table);
    let mut run: Option<String> = None;
    let mut keys: Vec<String> = Vec::new();
    let mut place = Place::Background;
    let mut cwd: Option<String> = None;
    let mut name: Option<String> = None;
    let mut whole = true;
    for (key, value) in table {
        match (key.as_str(), value) {
            ("run", toml::Value::String(text)) if text.trim().is_empty() => {
                problems.push(format!("{who}: run is empty: it is left out"));
                whole = false;
            }
            ("run", toml::Value::String(text)) if text.chars().any(char::is_control) => {
                problems.push(format!("{who}: run is more than one line (a command line is one line; for a script, name the script): it is left out"));
                whole = false;
            }
            ("run", toml::Value::String(text)) if text.trim().chars().count() > MOST_LINE => {
                problems.push(format!("{who}: run is longer than {MOST_LINE} letters: it is left out"));
                whole = false;
            }
            ("run", toml::Value::String(text)) => run = Some(text.trim().to_string()),
            ("run", _) => {
                problems.push(format!("{who}: run is not text: it is left out"));
                whole = false;
            }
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
            ("in", toml::Value::String(word)) => match Place::of(word) {
                Some(found) => place = found,
                None => {
                    problems.push(format!("{who}: in is {}, which is none of background, pane and new-terminal: it is left out", crate::graphemes::head(word.trim(), 24)));
                    whole = false;
                }
            },
            ("in", _) => {
                problems.push(format!("{who}: in is not background, pane or new-terminal: it is left out"));
                whole = false;
            }
            ("cwd", toml::Value::String(text)) if !text.trim().is_empty() => cwd = Some(text.trim().to_string()),
            ("cwd", _) => {
                problems.push(format!("{who}: cwd is not the name of a folder: it is left out"));
                whole = false;
            }
            ("name", toml::Value::String(text)) if !text.trim().is_empty() => {
                let shown: String = text.trim().chars().filter(|letter| !letter.is_control()).collect();
                name = Some(crate::graphemes::head(&shown, MOST_NAME).to_string());
            }
            ("name", toml::Value::String(_)) => {}
            ("name", _) => problems.push(format!("{who}: name is not text: the program's name is used")),
            (other, _) => problems.push(format!("{who}: {other} is not a setting of a key that runs a program ({SETTINGS}): ignored, and left in the file")),
        }
    }
    let Some(run) = run.filter(|_| whole) else {
        if whole {
            problems.push(format!("{who} has no run: it is left out"));
        }
        return None;
    };
    keys.retain(|word| !word.is_empty());
    if keys.is_empty() {
        problems.push(format!("{who} has no key: nothing would run it, so it is left out"));
        return None;
    }
    Some(KeyRun { name, keys, run, place, cwd })
}
