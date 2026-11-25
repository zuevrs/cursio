//! A key that runs a program of the person's own (k3 of `build184_rex_keys_sequences_modes_scripts`; Rex's `rex.action`), written in the file as
//! `[[key_run]]` (`config/key_runs.rs` reads the words): `keys` (each ONE chord), `run` (a command line), `in` (`background`, `pane` or `new-terminal`)
//! and `cwd`. Nothing is run that the person did not write, and the first run of each command line asks once (`workspace/key_run.rs`).
//!
//! The entries are not rows of the table (`table.rs`) and not entries of `[keys]`: they name no command of the window. Each key is bound to the action
//! `RunKeyScript` with the entry's place in `Scripts`, which the window answers, and the Keyboard page tells what is wrong with them (`problems`).
//!
//! THE COMMAND LINE IS PARSED WHOLE and never given to a shell (`words_of`): it is split at blanks, a pair of `'` or of `"` makes one word of what is
//! between them (a `\"` and a `\\` are a quote and a backslash inside the double ones), a word that is `~` or begins with `~/` is that of the home folder,
//! and nothing else is special: no `$NAME`, no `*`, no `|`, no `;`. A person who wants a shell says so, `sh -c 'a | b'`, and the program is `sh`.
//! A quote that is not closed, or a line with no word, is not run and is told.

use super::bindings::bind;
use super::chord::Chord;
use super::edit::{self, Token, same_key};
use super::table;
use crate::config::KeysConfig;
use crate::config::key_runs::{KeyRun, Place};
use gpui_kit::{App, KeyBinding};
use std::path::Path;

/// The context that the keys of these entries live in: the whole window, as most commands do.
const CONTEXT: &str = "Workspace";

/// A readable entry of the file, as the window runs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Script {
    /// Its place in `Scripts`: what the action of its keys carries.
    pub at: usize,
    /// What it is called: the entry's `name`, else the program's own name (`thing` for `~/bin/thing`).
    pub name: String,
    /// The command line as the file says it: what the first question names, and what a person's yes is kept for.
    pub line: String,
    /// The line split into words, the program first, a leading `~` made the home folder.
    pub argv: Vec<String>,
    pub place: Place,
    /// The folder it runs in when it is not the pane's, with the `~` made the home folder.
    pub cwd: Option<String>,
    /// The keys that run it: one chord each, the same key not twice.
    pub keys: Vec<Chord>,
}

impl Script {
    /// What it does, in the words of the page and the question: `Runs ~/bin/thing in the background`.
    pub fn says(&self) -> String {
        // One whole sentence for each place, not the verb and `in_words` put together: a language has its own order for them.
        match self.place {
            Place::Background => tr_f!("Runs {} in the background", self.line),
            Place::Pane => tr_f!("Runs {} in a new pane beside this one", self.line),
            Place::NewTerminal => tr_f!("Runs {} in a new Terminal tab", self.line),
        }
    }
}

/// Where it runs, in words that follow a verb: `in the background`.
pub fn in_words(place: Place) -> &'static str {
    match place {
        Place::Background => tr!("in the background"),
        Place::Pane => tr!("in a new pane beside this one"),
        Place::NewTerminal => tr!("in a new Terminal tab"),
    }
}

/// The scripts of a file that can be run: the entries whose line is whole and that have a key that is one chord. The others are told by `problems`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scripts {
    list: Vec<Script>,
}

impl Scripts {
    pub fn of(keys: &KeysConfig) -> Scripts {
        let home = crate::procinfo::home();
        let mut list: Vec<Script> = Vec::new();
        for entry in &keys.runs.runs {
            let Ok(mut argv) = words_of(&entry.run) else { continue };
            let chords = chords_of(entry);
            if chords.is_empty() {
                continue;
            }
            for word in &mut argv {
                *word = expand_home(word, home.as_deref());
            }
            let name = entry.name.clone().unwrap_or_else(|| program_name(&argv[0]));
            let cwd = entry.cwd.as_deref().map(|dir| expand_home(dir, home.as_deref()));
            list.push(Script { at: list.len(), name, line: entry.run.clone(), argv, place: entry.place, cwd, keys: chords });
        }
        Scripts { list }
    }

    /// The script that the action of a key names.
    pub fn get(&self, at: usize) -> Option<&Script> {
        self.list.get(at)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Script> {
        self.list.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

/// Whether a key may run a program: one that holds Command, Control or Option, or a function key. A plain key, or Shift with a letter, is what is typed,
/// and a binding on it would take that letter from every field and every program in the window.
pub(super) fn may_run(chord: &Chord) -> bool {
    let function = chord.key.strip_prefix('f').is_some_and(|number| !number.is_empty() && number.chars().all(|digit| digit.is_ascii_digit()));
    chord.mods.cmd || chord.mods.ctrl || chord.mods.alt || function
}

/// The chords of an entry that are one chord each and may run a program, the same key once.
fn chords_of(entry: &KeyRun) -> Vec<Chord> {
    let mut out: Vec<Chord> = Vec::new();
    for chord in entry.keys.iter().filter_map(|word| Chord::parse(word)).filter(may_run) {
        if !out.iter().any(|held| same_key(held) == same_key(&chord)) {
            out.push(chord);
        }
    }
    out
}

/// What a program is called when the entry has no name: the last part of its path, `thing` for `~/bin/thing`.
fn program_name(program: &str) -> String {
    Path::new(program).file_name().and_then(|name| name.to_str()).filter(|name| !name.is_empty()).unwrap_or(program).to_string()
}

/// A word that is `~`, or begins with `~/`, with the home folder in its place; any other word as it is. Where the home folder is not known, as it is.
pub fn expand_home(word: &str, home: Option<&Path>) -> String {
    let Some(home) = home else { return word.to_string() };
    let home = home.to_string_lossy();
    if word == "~" {
        home.into_owned()
    } else if let Some(rest) = word.strip_prefix("~/") {
        format!("{}/{rest}", home.trim_end_matches('/'))
    } else {
        word.to_string()
    }
}

/// A command line split into its words, whole: nothing is left unread. The error is in words that go after the name of the entry.
pub fn words_of(line: &str) -> Result<Vec<String>, String> {
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut begun = false;
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\'' => {
                begun = true;
                loop {
                    match letters.next() {
                        Some('\'') => break,
                        Some(inside) => word.push(inside),
                        None => return Err(tr!("a ' is never closed").to_string()),
                    }
                }
            }
            '"' => {
                begun = true;
                loop {
                    match letters.next() {
                        Some('"') => break,
                        Some('\\') => match letters.next() {
                            Some(escaped @ ('"' | '\\')) => word.push(escaped),
                            Some(other) => {
                                word.push('\\');
                                word.push(other);
                            }
                            None => return Err(tr!("a \" is never closed").to_string()),
                        },
                        Some(inside) => word.push(inside),
                        None => return Err(tr!("a \" is never closed").to_string()),
                    }
                }
            }
            blank if blank.is_whitespace() => {
                if begun {
                    words.push(std::mem::take(&mut word));
                    begun = false;
                }
            }
            other => {
                begun = true;
                word.push(other);
            }
        }
    }
    if begun {
        words.push(word);
    }
    if words.first().is_none_or(|program| program.is_empty()) {
        return Err(tr!("the line has no program in it").to_string());
    }
    Ok(words)
}

/// The bindings of the scripts: one for each chord of each, to `RunKeyScript` in the window's context.
pub fn bindings(keys: &KeysConfig, cx: &App) -> Vec<KeyBinding> {
    let mut all = Vec::new();
    for script in Scripts::of(keys).iter() {
        for chord in &script.keys {
            all.extend(bind(&chord.unparse(), Box::new(crate::actions::RunKeyScript(script.at)), CONTEXT, cx));
        }
    }
    all
}

/// How an entry is called in the lines of `problems`: its name, else its line cut short.
fn who_of(entry: &KeyRun) -> String {
    let shown = entry.name.as_deref().unwrap_or(&entry.run);
    format!("key_run \"{}\"", crate::graphemes::head(shown, 40))
}

/// What is wrong with the entries, a line each, in plain words: what the file's reading could not take, a line that is not whole, a key that is not one
/// chord, and a key that something else has. What is right still works.
pub fn problems(keys: &KeysConfig) -> Vec<String> {
    let mut out = keys.runs.problems.clone();
    for entry in &keys.runs.runs {
        let who = who_of(entry);
        if let Err(why) = words_of(&entry.run) {
            out.push(tr_f!("{who}: {why}: it is left out", who = who, why = why));
            continue;
        }
        let mut held: Vec<Chord> = Vec::new();
        for word in &entry.keys {
            match Chord::parse(word) {
                Some(chord) if !may_run(&chord) => out.push(tr_f!(
                    "{who}: {word} is a key that is typed with: a key that runs a program holds {}, or is a function key: it is left out",
                    crate::os_words::held_with(),
                    who = who,
                    word = word
                )),
                Some(chord) if held.iter().any(|known| same_key(known) == same_key(&chord)) => {
                    out.push(tr_f!("{who}: {word} is there twice: once is enough", who = who, word = word));
                }
                Some(chord) => held.push(chord),
                None => out.push(match Token::parse(word) {
                    Some(_) => tr_f!(
                        "{who}: {word} is not one key: a key that runs a program is one chord, like {}, not a sequence, a key after the prefix or a double tap: it is left out",
                        crate::os_words::example_chord("cmd-shift-u"),
                        who = who,
                        word = word
                    ),
                    None => tr_f!(
                        "{who}: {word} is not a key (they are written like {}): it is left out",
                        crate::os_words::example_chord("cmd-shift-u"),
                        who = who,
                        word = word
                    ),
                }),
            }
        }
        if held.is_empty() {
            out.push(tr_f!("{who} has no key that works: it is left out", who = who));
        }
    }
    out.extend(clashes(keys));
    out
}

/// A key that a script has and that a command, a mode's entry or another script has too, where the keyboard can be in both: a line each. A script is
/// bound after the table, but a command bound for a nearer context (a pane's own) is heard first where the keyboard is in it, so which of the two runs is
/// not said: only that one of them does.
fn clashes(keys: &KeysConfig) -> Vec<String> {
    let scripts = Scripts::of(keys);
    let mut out: Vec<String> = Vec::new();
    for script in scripts.iter() {
        for chord in &script.keys {
            let key = same_key(chord);
            for row in table::all().iter().filter(|row| row.contexts().any(|context| edit::overlap(context, CONTEXT))) {
                let has = edit::tokens_of(row, keys).iter().any(|token| matches!(token, Token::Chord(held) if same_key(held) == key));
                if has {
                    out.push(tr_f!("key_run \"{}\" and {} both have {}: only one of them runs", script.name, tr!(row.words), chord.glyphs()));
                }
            }
            for other in scripts.iter().filter(|other| other.at > script.at) {
                if other.keys.iter().any(|held| same_key(held) == key) {
                    out.push(tr_f!("key_run \"{}\" and \"{}\" both have {}: only one of them runs", script.name, other.name, chord.glyphs()));
                }
            }
            for (id, _, words) in super::modes::entries(keys) {
                if words.iter().filter_map(|word| Chord::parse(word)).any(|held| same_key(&held) == key) {
                    out.push(tr_f!("key_run \"{}\" and keys.{id} both have {}: only one of them runs", script.name, chord.glyphs(), id = id));
                }
            }
        }
    }
    out
}
