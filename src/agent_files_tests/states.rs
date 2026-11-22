//! Tests only: the states that the file of an agent's settings can be found in, made by hand in a folder that is the test's own, and the
//! small things that look at what a writer did to one. Nothing here touches the real home, a real program or the network: a state is
//! a folder under `Scratch`, the person's keys are made up, and the one secret in them (`SECRET`) is there so that a test can see that
//! no line of words repeats the person's file.

use std::collections::BTreeMap;
use crate::os_fs::symlink;
use std::path::{Path, PathBuf};

use serde::Serialize as _;
use serde_json::Value;
use serde_json::{Map, json};

/// A secret of the person's own: the states that have a file put it in a value and, where there are comments, in a comment. A line
/// of words that carries it has printed the person's file.
pub const SECRET: &str = "SENTINEL-key-7f3a91c2";

pub type Added = Result<Option<(String, Vec<&'static str>)>, String>;

/// What a writer's verb says: the lines it tells, and the one thing that went wrong.
pub type Told = (Vec<String>, Option<String>);

/// One agent whose hooks are in a JSON file that Cursio reads, changes and writes again.
#[derive(Clone, Copy)]
pub struct Kind {
    pub key: &'static str,
    /// The agent's folder, under the test's home.
    pub folder: &'static str,
    /// The file, from the agent's folder.
    pub file: &'static str,
    pub add: fn(Option<&str>) -> Added,
    /// What an earlier Cursio wrote for the command of a hook (it did not reach an agent that runs outside a pane).
    pub older: &'static str,
    /// Whether Cursio makes the file when it is not there. An agent that makes its own file the first time it runs is not given one: Cursio says so in one line and writes nothing.
    pub makes_file: bool,
}

/// A kind, by what it is called, where it is, what adds its hook and what an earlier Cursio wrote.
fn kind(key: &'static str, folder: &'static str, file: &'static str, add: fn(Option<&str>) -> Added, older: &'static str) -> Kind {
    Kind { key, folder, file, add, older, makes_file: true }
}

/// What Devin is set to run: nothing at all outside a Cursio pane, as the others' words are (`RUN_CLAUDE`; Devin's card keeps no copy of its own).
const RUN_DEVIN: &str = r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook devin"#;

pub fn json_kinds() -> Vec<Kind> {
    use crate::vendors::{claude, codex, cursor, devin, gemini, grok};
    vec![
        kind("claude", ".claude", "settings.json", claude::claude_add, claude::RUN_CLAUDE),
        kind("codex", ".codex", "hooks.json", crate::codex_hooks::add, codex::RUN_CODEX),
        kind("gemini", ".gemini", "settings.json", gemini::gemini_add, gemini::RUN_GEMINI),
        kind("cursor", ".cursor", "hooks.json", cursor::cursor_add, cursor::RUN_CURSOR),
        kind("grok", ".grok", "hooks/cursio.json", grok::grok_add, grok::RUN_GROK),
        // Devin's `config.json` is Devin's own: it makes the file when it first runs, so Cursio does not (`devin_command_at`).
        Kind { makes_file: false, ..kind("devin", crate::vendors::VendorId::Devin.spec().default_home_rel, "config.json", devin::devin_add, RUN_DEVIN) },
    ]
}

/// What an agent's hooks writer is, by its key, as the window and `cursio hooks` reach it.
pub fn vendor(key: &str) -> &'static dyn crate::vendors::VendorHooks {
    crate::vendors::by_key(key).and_then(|vendor| vendor.spec().hooks).unwrap_or_else(|| panic!("{key} has no hooks writer"))
}

/// Whether a test may make a symbolic link here. A Unix always may; a Windows that has neither Developer Mode nor an administrator account
/// refuses with error 1314 (`os_fs::symlink`), and a table whose cell is a link leaves that cell out there: the cell is not run, and a line says so.
pub fn links_allowed() -> bool {
    if cfg!(unix) {
        return true;
    }
    static ALLOWED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ALLOWED.get_or_init(|| {
        let scratch = crate::testkit::scratch::Scratch::new("agent-files-links");
        let folder = scratch.create().to_path_buf();
        std::fs::write(folder.join("target"), b"x").is_ok() && symlink(folder.join("target"), folder.join("link")).is_ok()
    })
}

/// The states, in the order of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// The agent's folder is not there.
    NoFolder,
    /// The folder is there, the file is not.
    NoFile,
    Empty,
    /// Only spaces and newlines.
    Spaces,
    /// Valid, the person's own keys in their own order, laid out as Cursio lays out a file that it writes.
    Plain,
    Crlf,
    Tabs,
    FourSpaces,
    NoFinalNewline,
    Bom,
    OneLine,
    /// `//` and `/* */` comments in it, which an editor of settings allows.
    Comments,
    TrailingComma,
    /// A hook of another tool in the same lists that Cursio's go in, and in one that it does not use.
    OtherTools,
    /// Cursio's hooks are there, written by this Cursio.
    OursCurrent,
    /// Cursio's hooks are there, as an earlier Cursio worded them.
    OursOlder,
    /// Cursio's hook is twice in each list.
    OursTwice,
    /// Cursio's hook is there, and its command has been changed by hand (still Cursio's by what it says).
    OursEdited,
    FiveMegabytes,
    NotUtf8,
    LinkToOtherFolder,
    LinkToNowhere,
    ReadOnly,
    IsAFolder,
}

pub const STATES: [State; 24] = [
    State::NoFolder,
    State::NoFile,
    State::Empty,
    State::Spaces,
    State::Plain,
    State::Crlf,
    State::Tabs,
    State::FourSpaces,
    State::NoFinalNewline,
    State::Bom,
    State::OneLine,
    State::Comments,
    State::TrailingComma,
    State::OtherTools,
    State::OursCurrent,
    State::OursOlder,
    State::OursTwice,
    State::OursEdited,
    State::FiveMegabytes,
    State::NotUtf8,
    State::LinkToOtherFolder,
    State::LinkToNowhere,
    State::ReadOnly,
    State::IsAFolder,
];

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::NoFolder => "folder absent",
            State::NoFile => "file absent",
            State::Empty => "empty",
            State::Spaces => "spaces and newlines only",
            State::Plain => "valid, the person's keys",
            State::Crlf => "CRLF",
            State::Tabs => "tab indent",
            State::FourSpaces => "4 spaces",
            State::NoFinalNewline => "no final newline",
            State::Bom => "BOM",
            State::OneLine => "one line",
            State::Comments => "comments // and /* */",
            State::TrailingComma => "trailing comma",
            State::OtherTools => "another tool's hooks in the lists",
            State::OursCurrent => "ours, current",
            State::OursOlder => "ours, an older Cursio's",
            State::OursTwice => "ours, twice",
            State::OursEdited => "ours, edited by hand",
            State::FiveMegabytes => "5 MB",
            State::NotUtf8 => "bytes not UTF-8",
            State::LinkToOtherFolder => "link to a file in another folder",
            State::LinkToNowhere => "link to nowhere",
            State::ReadOnly => "read-only",
            State::IsAFolder => "path is a folder",
        }
    }

    /// A file that a strict reader cannot read whole, or that is not a file: a writer must leave it alone and say so.
    pub fn is_unreadable(self) -> bool {
        matches!(self, State::Comments | State::TrailingComma | State::NotUtf8 | State::IsAFolder)
    }

    /// A state that is a symbolic link: it cannot be made where `links_allowed` says no, and a table leaves it out there.
    pub fn is_a_link(self) -> bool {
        matches!(self, State::LinkToOtherFolder | State::LinkToNowhere)
    }

    /// A state in which the writer may refuse for what it cannot WRITE (the file reads whole): the refusal is not about the content.
    pub fn may_refuse_to_write(self) -> bool {
        matches!(self, State::ReadOnly | State::LinkToNowhere)
    }

    /// Cursio's own entries are in the file.
    pub fn has_ours(self) -> bool {
        matches!(self, State::OursCurrent | State::OursOlder | State::OursTwice | State::OursEdited)
    }
}

impl Kind {
    /// What Cursio writes for this agent when there is no file.
    pub fn ours(&self) -> Value {
        let text = (self.add)(None).expect("a new file is made").expect("it has something in it").0;
        serde_json::from_str(&text).expect("what is written is JSON")
    }

    /// The events that Cursio hooks for this agent.
    pub fn events(&self) -> Vec<String> {
        self.ours()["hooks"].as_object().map(|hooks| hooks.keys().cloned().collect()).unwrap_or_default()
    }

    /// A hook of another tool, in the shape of Cursio's own for this agent: its entry with the commands put in other words.
    fn foreign(&self, event: &str) -> Value {
        let ours = self.ours();
        let mut entry = ours["hooks"].as_object().and_then(|hooks| hooks.values().next()).and_then(|list| list.get(0)).cloned().unwrap_or_else(|| json!({}));
        reword(&mut entry, &format!("/usr/local/bin/other-tool {event}"));
        entry
    }

    /// The person's own settings: keys in an order that is not alphabetical, a secret, text that is not ASCII, and, where `with_hooks`, hooks
    /// of another tool in the lists that Cursio's go in and in one that it does not use.
    pub fn person(&self, with_hooks: bool) -> Value {
        let mut map = Map::new();
        map.insert("zeta".into(), json!(1));
        map.insert("model".into(), json!("opus"));
        map.insert("apiKeyHelper".into(), json!(SECRET));
        map.insert("env".into(), json!({ "API_BASE": "https://example.invalid/v1//x", "NAME": "é ü 😀", "A": "" }));
        map.insert("alpha".into(), json!([3, 1, 2, { "deep": { "z": null, "a": [true, false, 1.5] } }]));
        for (key, value) in self.ours().as_object().into_iter().flatten() {
            if key != "hooks" {
                map.insert(key.clone(), value.clone());
            }
        }
        if with_hooks {
            let mut hooks = Map::new();
            hooks.insert("preCompactOfAnotherTool".into(), json!([self.foreign("preCompactOfAnotherTool")]));
            for event in self.events() {
                hooks.insert(event.clone(), json!([self.foreign(&event)]));
            }
            map.insert("hooks".into(), Value::Object(hooks));
        }
        Value::Object(map)
    }
}

/// Puts every `command` in a value in other words.
fn reword(value: &mut Value, command: &str) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map.iter_mut() {
                if key == "command" && inner.is_string() {
                    *inner = Value::String(command.to_string());
                } else {
                    reword(inner, command);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| reword(item, command)),
        _ => {}
    }
}

/// The text of a value as Cursio writes a settings file: two spaces, LF, a final newline.
pub fn plain(value: &Value) -> String {
    crate::hooks::pretty_json(value)
}

/// A value as compact text, which keeps the order of the keys (so two values are the same only if they say it in the same order).
pub fn compact(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

fn indented(value: &Value, indent: &[u8]) -> String {
    let mut out = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(indent);
    let mut serializer = serde_json::Serializer::with_formatter(&mut out, formatter);
    value.serialize(&mut serializer).expect("a value is written");
    String::from_utf8(out).expect("JSON is UTF-8")
}

/// The commands of some hooks, each with the event it is in.
pub type Commands = Vec<(String, String)>;

/// Every command in the hooks of a value, with the event it is in, in the order it is found, split into the ones that are Cursio's (by
/// what an agent's hook of Cursio says: `CURSIO_BIN` and `hook AGENT`) and the others.
pub fn commands(value: &Value, agent: &str) -> (Commands, Commands) {
    let (mut ours, mut others) = (Vec::new(), Vec::new());
    fn walk(value: &Value, event: &str, agent: &str, ours: &mut Vec<(String, String)>, others: &mut Vec<(String, String)>) {
        match value {
            Value::Object(map) => {
                for (key, inner) in map {
                    match inner {
                        Value::String(command) if key == "command" => {
                            let mine = crate::install::ours(command, agent);
                            (if mine { &mut *ours } else { &mut *others }).push((event.to_string(), command.clone()));
                        }
                        _ => walk(inner, event, agent, ours, others),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|item| walk(item, event, agent, ours, others)),
            _ => {}
        }
    }
    if let Some(hooks) = value.get("hooks").and_then(Value::as_object) {
        for (event, list) in hooks {
            walk(list, event, agent, &mut ours, &mut others);
        }
    }
    (ours, others)
}

/// What a test has made of a state: where the writer finds the file, where its bytes are, and what the person has in it.
pub struct Setup {
    pub folder: PathBuf,
    pub path: PathBuf,
    /// The place the bytes are: `path`, or what a link at `path` points to.
    pub real: PathBuf,
    pub link: bool,
    /// The bytes that are there, None where there is no file (or none that can be read as one).
    pub before: Option<Vec<u8>>,
    /// The person's own settings as the file says them, where it says them as JSON a strict reader reads: what has to be there still after
    /// Cursio's hooks have come and gone again.
    pub person: Option<Value>,
}

/// Makes `state` of `kind` in the temporary home `home` (which is there already).
pub fn build(state: State, kind: &Kind, home: &Path) -> Setup {
    let folder = home.join(kind.folder);
    let path = folder.join(kind.file);
    let with_hooks = matches!(state, State::OtherTools) || state.has_ours();
    let person = kind.person(with_hooks);
    let base = plain(&person);
    let mut real = path.clone();
    let mut link = false;
    let mut valid: Option<Value> = Some(person.clone());
    let put = |bytes: &[u8]| {
        std::fs::create_dir_all(path.parent().expect("a file is in a folder")).unwrap();
        std::fs::write(&path, bytes).unwrap();
    };
    match state {
        State::NoFolder => valid = None,
        State::NoFile => {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            valid = None;
        }
        State::Empty => {
            put(b"");
            valid = None;
        }
        State::Spaces => {
            put(b"  \n\n \n");
            valid = None;
        }
        State::Plain | State::OtherTools => put(base.as_bytes()),
        State::Crlf => put(base.replace('\n', "\r\n").as_bytes()),
        State::Tabs => put(indented(&person, b"\t").add_newline().as_bytes()),
        State::FourSpaces => put(indented(&person, b"    ").add_newline().as_bytes()),
        State::NoFinalNewline => put(base.trim_end_matches('\n').as_bytes()),
        State::Bom => put(format!("\u{feff}{base}").as_bytes()),
        State::OneLine => put(format!("{}\n", compact(&person)).as_bytes()),
        State::Comments => {
            let with = base.replacen("{\n", &format!("{{\n  // my settings, key {SECRET}\n"), 1).replacen("  \"model\"", "  /* the model */ \"model\"", 1);
            put(format!("{with}// the end\n").as_bytes());
            valid = None;
        }
        State::TrailingComma => {
            let with = base.trim_end().strip_suffix("\n}").map(|head| format!("{head},\n}}\n")).unwrap_or(base.clone());
            put(with.as_bytes());
            valid = None;
        }
        State::OursCurrent => put(plain(&with_ours(kind, &person, |_| {})).as_bytes()),
        State::OursOlder => put(plain(&with_ours(kind, &person, |command| *command = kind.older.to_string())).as_bytes()),
        State::OursTwice => {
            let mut doubled = with_ours(kind, &person, |_| {});
            if let Some(hooks) = doubled.get_mut("hooks").and_then(Value::as_object_mut) {
                for list in hooks.values_mut().filter_map(Value::as_array_mut) {
                    // only the entries that are Cursio's: the lists of another tool's events are not doubled
                    let ours: Vec<Value> = list.iter().filter(|entry| has_ours_command(entry, kind.key)).cloned().collect();
                    list.extend(ours);
                }
            }
            put(plain(&doubled).as_bytes());
        }
        State::OursEdited => put(plain(&with_ours(kind, &person, |command| command.push_str(" # tuned by hand"))).as_bytes()),
        State::FiveMegabytes => {
            let mut big = person.clone();
            big.as_object_mut().unwrap().insert("history".into(), Value::String("x".repeat(5_000_000)));
            valid = Some(big.clone());
            put(plain(&big).as_bytes());
        }
        State::NotUtf8 => {
            let mut bytes = base.clone().into_bytes();
            let at = base.find("opus").expect("the model is in it");
            bytes.splice(at..at + 4, [b'c', b'a', b'f', 0xe9]);
            put(&bytes);
            valid = None;
        }
        State::LinkToOtherFolder => {
            let theirs = home.join("dotfiles").join(format!("{}-{}", kind.key, kind.file.replace('/', "-")));
            std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
            std::fs::write(&theirs, base.as_bytes()).unwrap();
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            symlink(&theirs, &path).unwrap();
            real = theirs;
            link = true;
        }
        State::LinkToNowhere => {
            let nowhere = home.join("dotfiles").join("gone").join("nothing.json");
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            symlink(&nowhere, &path).unwrap();
            real = nowhere;
            link = true;
            valid = None;
        }
        State::ReadOnly => {
            put(base.as_bytes());
            crate::os_fs::set_mode(&path, 0o444).unwrap();
        }
        State::IsAFolder => {
            std::fs::create_dir_all(&path).unwrap();
            valid = None;
        }
    }
    let before = std::fs::read(&path).ok();
    Setup { folder, path, real, link, before, person: valid }
}

trait AddNewline {
    fn add_newline(self) -> String;
}

impl AddNewline for String {
    fn add_newline(mut self) -> String {
        self.push('\n');
        self
    }
}

/// Whether an entry of a list of hooks has a command of Cursio's in it, at any depth.
fn has_ours_command(value: &Value, agent: &str) -> bool {
    match value {
        Value::Object(map) => map.iter().any(|(key, inner)| match inner {
            Value::String(command) if key == "command" => crate::install::ours(command, agent),
            _ => has_ours_command(inner, agent),
        }),
        Value::Array(items) => items.iter().any(|item| has_ours_command(item, agent)),
        _ => false,
    }
}

/// The person's settings with Cursio's hooks in them as this Cursio writes them, and `change` done to the command of each of them.
fn with_ours(kind: &Kind, person: &Value, change: impl Fn(&mut String)) -> Value {
    let text = (kind.add)(Some(&plain(person))).expect("the person's file takes Cursio's hooks").expect("there is something to add").0;
    let mut value: Value = serde_json::from_str(&text).unwrap();
    fn walk(value: &mut Value, agent: &str, change: &impl Fn(&mut String)) {
        match value {
            Value::Object(map) => {
                for (key, inner) in map.iter_mut() {
                    match inner {
                        Value::String(command) if key == "command" && crate::install::ours(command, agent) => change(command),
                        _ => walk(inner, agent, change),
                    }
                }
            }
            Value::Array(items) => items.iter_mut().for_each(|item| walk(item, agent, change)),
            _ => {}
        }
    }
    walk(&mut value, kind.key, &change);
    value
}

/// Files that a writer has left beside the one it was changing (the ones that a crash or a failure would leave), not the copy that it keeps
/// on purpose.
pub fn leftovers(setup: &Setup) -> Vec<String> {
    let mut found = Vec::new();
    for dir in [setup.path.parent(), setup.real.parent(), Some(setup.folder.as_path())].into_iter().flatten() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if (name.contains(".cursio-new") || name.ends_with(".tmp") || name.ends_with(".part") || name.ends_with(".new")) && !found.contains(&name) {
                found.push(name);
            }
        }
    }
    found
}

/// The words of a line that a person is told: one line, no `(os error N)`, no word of a Rust type, none of the person's file.
pub fn words_fault(words: &str) -> Option<String> {
    if words.trim().is_empty() {
        return Some("it says nothing".into());
    }
    if words.contains('\n') {
        return Some(format!("more than one line: {}", words.replace('\n', " / ")));
    }
    if words.contains(SECRET) {
        return Some("it carries the person's secret".into());
    }
    ["os error", "Error(", "Utf8Error", "InvalidData", "serde_json", "ErrorKind", "Custom {", "called `Result", "panicked"]
        .iter()
        .find(|bad| words.contains(*bad))
        .map(|bad| format!("it says `{bad}`: {words}"))
}

/// The whole home as a list: each path, and what is at it (a folder, a link and where it goes, a file and what is in it). The copy that Cursio
/// keeps beside a file on purpose is left out, so that "nothing changed" is not spoiled by the one thing that is meant to change.
pub fn snapshot(home: &Path) -> BTreeMap<String, String> {
    use std::hash::{Hash as _, Hasher as _};
    fn walk(root: &Path, dir: &Path, into: &mut BTreeMap<String, String>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = path.strip_prefix(root).unwrap().display().to_string();
            let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
            if name.ends_with(".cursio-backup") {
                continue;
            }
            if meta.file_type().is_symlink() {
                into.insert(name, format!("link -> {}", std::fs::read_link(&path).unwrap().display()));
            } else if meta.is_dir() {
                into.insert(name, "folder".to_string());
                walk(root, &path, into);
            } else {
                let bytes = std::fs::read(&path).unwrap_or_default();
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                bytes.hash(&mut hasher);
                into.insert(name, format!("file {} bytes {:x}", bytes.len(), hasher.finish()));
            }
        }
    }
    let mut into = BTreeMap::new();
    walk(home, home, &mut into);
    into
}

/// What each ask of a cell found wrong, by the ask's letter. A letter that begins with `n-` is a NOTE, not a fault: a deviation that is known
/// and decided (the report says each, and where it waits for the owner). A note is told in the log of the run and never fails a cell, and
/// a cell whose state does not have the reason for a note makes it a fault, so that a note is pinned to the states it is known for.
#[derive(Default)]
pub struct Broken(pub Vec<(&'static str, String)>);

impl Broken {
    pub fn ask(&mut self, letter: &'static str, ok: bool, why: impl FnOnce() -> String) {
        if !ok {
            self.0.push((letter, why()));
        }
    }

    /// A deviation that is known: kept for the report, never a fault. `expected` is whether the state is one that the note is known for;
    /// when it is not, the same deviation is a fault of the ask `letter`.
    pub fn note(&mut self, class: &'static str, letter: &'static str, expected: bool, text: impl FnOnce() -> String) {
        self.0.push((if expected { class } else { letter }, text()));
    }

    pub fn faults(&self) -> String {
        self.0.iter().filter(|(ask, _)| !ask.starts_with("n-")).map(|(ask, why)| format!("{ask}: {why}")).collect::<Vec<_>>().join(" ; ")
    }

    pub fn notes(&self) -> String {
        self.0.iter().filter(|(ask, _)| ask.starts_with("n-")).map(|(ask, why)| format!("{ask}: {why}")).collect::<Vec<_>>().join(" ; ")
    }

    /// The line of the log for a cell, and what the matrix takes it for: the faults fail it, the notes do not.
    pub fn verdict(&self, table: &str, cell: &str, outcome: &str) -> Result<(), String> {
        eprintln!("CELL {table} | {cell} | {outcome} | {}{}", self.faults(), if self.notes().is_empty() { String::new() } else { format!("NOTE {}", self.notes()) });
        let faults = self.faults();
        if faults.is_empty() { Ok(()) } else { Err(faults) }
    }

    pub fn words(&mut self, what: &str, told: &Told) {
        for line in told.0.iter().chain(told.1.iter()) {
            if let Some(fault) = words_fault(line) {
                self.0.push(("i", format!("the words of {what}: {fault}")));
            }
        }
    }
}


/// The variable that tells this test binary it was started by `run_child_with` for one test, and names the folder that the test works in.
pub const CHILD: &str = "CURSIO_AGENT_FILES_CHILD";

/// The folder that this process works in when it is the child of `run_child_with`, and None in the process of the test run itself.
pub fn child_folder() -> Option<PathBuf> {
    std::env::var_os(CHILD).map(PathBuf::from)
}

/// The variables that agents read to find their own folder, and that Cursio reads after them. A child starts with none of them, so that what
/// the test says of one is what it sets.
pub const AGENT_VARIABLES: [&str; 12] = [
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "GEMINI_CLI_HOME",
    "GROK_HOME",
    "PI_CODING_AGENT_DIR",
    "OMP_CODING_AGENT_DIR",
    "OPENCODE_CONFIG_DIR",
    "XDG_CONFIG_HOME",
    "DSH_HOME",
    "CURSOR_CONFIG_DIR",
    "CURSIO_HOME",
    "CURSIO_CONFIG",
];

/// Runs the test with the whole path `test` again, alone, as a child process of this test binary with `folder` for its folder (`child_folder`),
/// `HOME` at `home`, none of the variables that agents read, and the ones that the test names. Panics, with what the child printed, when it did
/// not pass: the test that is run says `if let Some(folder) = child_folder() { ...; return; }` first.
pub fn run_child_with(test: &str, folder: &Path, home: &Path, envs: &[(&str, &Path)]) {
    let exe = std::env::current_exe().expect("the test binary");
    let mut command = std::process::Command::new(exe);
    command.args([test, "--exact", "--nocapture", "--test-threads=1"]).env(CHILD, folder).env("HOME", home);
    // A Windows program reads its home from `USERPROFILE` and takes no word from `HOME`: without this the child's home is the person's own.
    if cfg!(windows) {
        command.env("USERPROFILE", home);
    }
    for variable in AGENT_VARIABLES {
        command.env_remove(variable);
    }
    for (name, value) in envs {
        command.env(name, value);
    }
    let out = command.output().expect("the child starts");
    let (stdout, stderr) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "the child failed:\n{stdout}\n{stderr}");
    assert!(stdout.contains("1 passed"), "the child did not run the test: {stdout}");
}

/// A link at `path` right now, and what its target says: asked right after the first install, because a later verb may have taken the file away.
pub struct LinkFacts {
    pub still_a_link: bool,
    pub target: Option<Vec<u8>>,
}

pub fn link_facts(path: &Path, real: &Path) -> LinkFacts {
    LinkFacts { still_a_link: std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink()), target: std::fs::read(real).ok() }
}
