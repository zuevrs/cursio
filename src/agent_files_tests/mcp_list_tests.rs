//! Tests only: the three files in which an agent keeps its list of tool servers and that Cursio writes its own entry into itself, because the
//! agent has no command for it (Cursor's `mcp.json`, Omp's `mcp.json`, OpenCode's `opencode.json`: `mcp_setup::write_entry`), each against
//! the states a file can be found in, and the same asks of every cell as for the hooks files (`json_hooks_tests`). `mcp_setup::listed_in`
//! is what the window and `cursio mcp status` read these files with, so it is asked too: it must not say less of a file than install does.

use crate::os_fs::symlink;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::states::*;
use crate::install::Wrote;
use crate::mcp_setup::Agent;
use crate::mcp_setup::{Listed, listed_in, write_entry};
use crate::testkit::matrix::Matrix;
use crate::testkit::scratch::Scratch;

const EXE: &str = "/opt/cursio/cursio";
const OLDER_EXE: &str = "/Applications/Old Cursio.app/Contents/MacOS/cursio";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Doc {
    NoFolder,
    NoFile,
    Empty,
    Spaces,
    Plain,
    Crlf,
    Tabs,
    FourSpaces,
    NoFinalNewline,
    OneLine,
    Bom,
    Comments,
    TrailingComma,
    OursCurrent,
    OursOlder,
    OursEdited,
    NotAnObject,
    ServersNotAnObject,
    FiveMegabytes,
    NotUtf8,
    Link,
    LinkToNowhere,
    ReadOnly,
    IsAFolder,
}

const DOCS: [Doc; 24] = [
    Doc::NoFolder,
    Doc::NoFile,
    Doc::Empty,
    Doc::Spaces,
    Doc::Plain,
    Doc::Crlf,
    Doc::Tabs,
    Doc::FourSpaces,
    Doc::NoFinalNewline,
    Doc::OneLine,
    Doc::Bom,
    Doc::Comments,
    Doc::TrailingComma,
    Doc::OursCurrent,
    Doc::OursOlder,
    Doc::OursEdited,
    Doc::NotAnObject,
    Doc::ServersNotAnObject,
    Doc::FiveMegabytes,
    Doc::NotUtf8,
    Doc::Link,
    Doc::LinkToNowhere,
    Doc::ReadOnly,
    Doc::IsAFolder,
];

impl Doc {
    fn name(self) -> &'static str {
        match self {
            Doc::NoFolder => "folder absent",
            Doc::NoFile => "file absent",
            Doc::Empty => "empty",
            Doc::Spaces => "spaces and newlines only",
            Doc::Plain => "valid, the person's keys and servers",
            Doc::Crlf => "CRLF",
            Doc::Tabs => "tab indent",
            Doc::FourSpaces => "4 spaces",
            Doc::NoFinalNewline => "no final newline",
            Doc::OneLine => "all on one line",
            Doc::Bom => "BOM",
            Doc::Comments => "comments in it",
            Doc::TrailingComma => "comma after the last item",
            Doc::OursCurrent => "ours, current",
            Doc::OursOlder => "ours, another program's path",
            Doc::OursEdited => "ours, a key of the person's in it",
            Doc::NotAnObject => "a list, not an object",
            Doc::ServersNotAnObject => "the servers are not an object",
            Doc::FiveMegabytes => "5 MB",
            Doc::NotUtf8 => "bytes not UTF-8",
            Doc::Link => "link to a file in another folder",
            Doc::LinkToNowhere => "link to nowhere",
            Doc::ReadOnly => "read-only",
            Doc::IsAFolder => "path is a folder",
        }
    }

    /// What Cursio cannot read as the format says, or what is not a file: it is left alone and says so.
    fn is_refused(self) -> bool {
        // A Windows reads the mark in front of the text off (`os_fs::read_text`): a list that has one is read, added to, and written without it.
        (self == Doc::Bom && !cfg!(windows))
            || matches!(
                self,
                Doc::Comments | Doc::TrailingComma | Doc::NotAnObject | Doc::ServersNotAnObject | Doc::NotUtf8 | Doc::IsAFolder
            )
    }

    /// The states whose layout is not the one Cursio writes (two spaces, LF, a final newline).
    fn is_restyled(self) -> bool {
        matches!(self, Doc::Crlf | Doc::Tabs | Doc::FourSpaces | Doc::NoFinalNewline | Doc::OneLine)
    }
}

/// Where the agent keeps its list, in a home that is the test's own.
fn folder_of(agent: Agent, home: &Path) -> PathBuf {
    match agent {
        Agent::Cursor => home.join(".cursor"),
        Agent::Omp => home.join(".omp").join("agent"),
        Agent::OpenCode => home.join(".config").join("opencode"),
        other => panic!("{other:?} has a command of its own for its list"),
    }
}

fn entry_of(agent: Agent, exe: &str) -> Value {
    agent.entry(Path::new(exe), &[]).expect("an agent without a command has an entry to write")
}

/// The person's own file: keys in an order that is not alphabetical, a secret, text that is not ASCII, a server of their own, and the list
/// of servers in the middle of it. `ours` is Cursio's entry on the list, when the state has it.
fn person(agent: Agent, ours: Option<Value>) -> Value {
    let mut map = Map::new();
    map.insert("zeta".into(), json!(1));
    map.insert("model".into(), json!("opus"));
    map.insert("apiKeyHelper".into(), json!(SECRET));
    map.insert("env".into(), json!({ "NAME": "é ü 😀", "A": "" }));
    let mut servers = Map::new();
    servers.insert("mine".into(), json!({ "command": "node", "args": ["a.js", "--flag"], "env": { "TOKEN": SECRET } }));
    if let Some(ours) = ours {
        servers.insert("cursio".into(), ours);
    }
    map.insert(agent.spec().mcp_top_key().into(), Value::Object(servers));
    map.insert("alpha".into(), json!([3, 1, 2, { "deep": { "z": null, "a": [true, false, 1.5] } }]));
    Value::Object(map)
}

struct Made {
    path: PathBuf,
    real: PathBuf,
    link: bool,
    before: Option<Vec<u8>>,
    /// The person's own, as a value, where the file says it as JSON that a strict reader reads.
    wanted: Option<Value>,
}

fn indented(value: &Value, indent: &[u8]) -> String {
    use serde::Serialize as _;
    let mut out = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(indent);
    let mut serializer = serde_json::Serializer::with_formatter(&mut out, formatter);
    value.serialize(&mut serializer).expect("a value is written");
    let mut text = String::from_utf8(out).expect("JSON is UTF-8");
    text.push('\n');
    text
}

fn make(agent: Agent, state: Doc, home: &Path) -> Made {
    let folder = folder_of(agent, home);
    let path = agent.spec().mcp_file_in_folder(&folder).expect("the agent's list is a file");
    let mut real = path.clone();
    let mut link = false;
    let theirs = person(agent, None);
    let base = plain(&theirs);
    let mut wanted = Some(theirs.clone());
    let put = |bytes: &[u8]| {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
    };
    match state {
        Doc::NoFolder => wanted = None,
        Doc::NoFile => {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            wanted = None;
        }
        Doc::Empty => {
            put(b"");
            wanted = None;
        }
        Doc::Spaces => {
            put(b"  \n\n \n");
            wanted = None;
        }
        Doc::Plain => put(base.as_bytes()),
        Doc::Crlf => put(base.replace('\n', "\r\n").as_bytes()),
        Doc::Tabs => put(indented(&theirs, b"\t").as_bytes()),
        Doc::FourSpaces => put(indented(&theirs, b"    ").as_bytes()),
        Doc::NoFinalNewline => put(base.trim_end_matches('\n').as_bytes()),
        Doc::OneLine => put(format!("{}\n", compact(&theirs)).as_bytes()),
        Doc::Bom => {
            put(format!("\u{feff}{base}").as_bytes());
            // what a Windows reads is the list without the mark
            if !cfg!(windows) {
                wanted = None;
            }
        }
        Doc::Comments => {
            put(base.replacen("{\n", &format!("{{\n  // my settings, key {SECRET}\n"), 1).as_bytes());
            wanted = None;
        }
        Doc::TrailingComma => {
            let with = base.trim_end().strip_suffix("\n}").map(|head| format!("{head},\n}}\n")).unwrap_or(base.clone());
            put(with.as_bytes());
            wanted = None;
        }
        Doc::OursCurrent => put(plain(&person(agent, Some(entry_of(agent, EXE)))).as_bytes()),
        Doc::OursOlder => put(plain(&person(agent, Some(entry_of(agent, OLDER_EXE)))).as_bytes()),
        Doc::OursEdited => {
            let mut entry = entry_of(agent, EXE);
            entry["note"] = json!("a note of my own");
            put(plain(&person(agent, Some(entry))).as_bytes());
        }
        Doc::NotAnObject => {
            put(b"[1, 2]\n");
            wanted = None;
        }
        Doc::ServersNotAnObject => {
            let mut value = theirs.clone();
            value[agent.spec().mcp_top_key()] = json!([]);
            put(plain(&value).as_bytes());
            wanted = None;
        }
        Doc::FiveMegabytes => {
            let mut big = theirs.clone();
            big.as_object_mut().unwrap().insert("history".into(), Value::String("x".repeat(5_000_000)));
            put(plain(&big).as_bytes());
            wanted = Some(big);
        }
        Doc::NotUtf8 => {
            let mut bytes = base.clone().into_bytes();
            let at = base.find("opus").unwrap();
            bytes.splice(at..at + 4, [b'c', b'a', b'f', 0xe9]);
            put(&bytes);
            wanted = None;
        }
        Doc::Link => {
            let target = home.join("dotfiles").join(format!("{}-mcp.json", agent.word()));
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::write(&target, base.as_bytes()).unwrap();
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            symlink(&target, &path).unwrap();
            real = target;
            link = true;
        }
        Doc::LinkToNowhere => {
            let nowhere = home.join("dotfiles").join("gone").join("mcp.json");
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            symlink(&nowhere, &path).unwrap();
            real = nowhere;
            link = true;
            wanted = None;
        }
        Doc::ReadOnly => {
            put(base.as_bytes());
            crate::os_fs::set_mode(&path, 0o444).unwrap();
        }
        Doc::IsAFolder => {
            std::fs::create_dir_all(&path).unwrap();
            wanted = None;
        }
    }
    let before = std::fs::read(&path).ok();
    Made { path, real, link, before, wanted }
}

fn leftovers_beside(made: &Made) -> Vec<String> {
    let mut found = Vec::new();
    for dir in [made.path.parent(), made.real.parent()].into_iter().flatten() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.contains(".cursio-new") || name.ends_with(".tmp") || name.ends_with(".part") || name.ends_with(".new") {
                found.push(name);
            }
        }
    }
    found
}

/// The servers of a value (a missing list is no servers).
fn servers_of(agent: Agent, value: &Value) -> Map<String, Value> {
    value.get(agent.spec().mcp_top_key()).and_then(Value::as_object).cloned().unwrap_or_default()
}

fn exercise(agent: Agent, state: Doc) -> (Broken, String) {
    let scratch = Scratch::new("agent-files-mcp-list");
    let home = scratch.create().to_path_buf();
    let here = home.display().to_string();
    let made = make(agent, state, &home);
    let mut broken = Broken::default();
    let entry = entry_of(agent, EXE);

    let start = snapshot(&home);
    let listed0 = listed_in(agent, &made.path);
    let install = |entry: &Value| write_entry(agent, &made.path, Some(entry.clone()));
    let inst1 = install(&entry);
    let after1 = snapshot(&home);
    let bytes1 = std::fs::read(&made.path).ok();
    // what is true of the files right after the first install, asked now: a later verb changes them again
    let link1 = link_facts(&made.path, &made.real);
    let left1 = leftovers_beside(&made);
    let listed1 = listed_in(agent, &made.path);
    let inst2 = install(&entry);
    let after2 = snapshot(&home);
    let uninst = write_entry(agent, &made.path, None);
    let bytes3 = std::fs::read(&made.path).ok();
    let link3 = link_facts(&made.path, &made.real);
    let left3 = leftovers_beside(&made);
    let after3 = snapshot(&home);
    let listed3 = listed_in(agent, &made.path);
    let uninst2 = write_entry(agent, &made.path, None);
    let after4 = snapshot(&home);

    // (i) the words: one line, in words, and none of the person's file
    for (what, result) in [("install", &inst1), ("install again", &inst2), ("uninstall", &uninst), ("uninstall again", &uninst2)] {
        if let Err(why) = result
            && let Some(fault) = words_fault(why) {
                broken.0.push(("i", format!("the words of {what}: {fault}")));
            }
    }
    if let Listed::Unreadable(why) = &listed0
        && let Some(fault) = words_fault(why) {
            broken.0.push(("i", format!("the words of the status: {fault}")));
        }

    if state == Doc::Bom && cfg!(windows) {
        broken.note("n-mark", "f", true, || "a list that begins with a byte-order mark is read without it, and written without it, on Windows (`os_fs::read_text`)".into());
    }
    let installed = inst1.is_ok();
    let outcome = match &inst1 {
        Ok(Wrote::Nothing) => "already there".to_string(),
        Ok(Wrote::Changed { .. }) => "installed".to_string(),
        Err(why) => format!("refused: {}", why.replace(&here, "~")),
    };
    if state.is_refused() {
        // (f) a file that cannot be read as the format says is left alone with one line, and the status does not say it is fine
        broken.ask("f", !installed, || "wrote into a file that it could not read whole".into());
        broken.ask("f", after1 == start, || "a refused install changed something".into());
        broken.ask("f", uninst.is_err() || after3 == start, || "uninstall changed what it could not read".into());
        if !matches!(listed0, Listed::Unreadable(_)) {
            // `listed_in` reads OpenCode's list as its own reader does (comments are fine for it) and the other lists strictly: a list that
            // is not an object, or whose servers are not one, is read as "not there"
            broken.note(
                "n-status",
                "f",
                matches!(state, Doc::NotAnObject | Doc::ServersNotAnObject | Doc::Comments | Doc::TrailingComma) || agent == Agent::OpenCode,
                || format!("status says {listed0:?} of a file that install refuses ({:?})", inst1.as_ref().err()),
            );
        }
    } else if matches!(state, Doc::ReadOnly | Doc::LinkToNowhere) {
        broken.ask("f", !installed && after1 == start, || format!("a refused install: {outcome}; changed something: {}", after1 != start));
    } else {
        broken.ask("f", installed, || format!("refused a file it can read: {:?}", inst1.as_ref().err()));
        broken.ask("f", !matches!(listed0, Listed::Unreadable(_)), || format!("status says {listed0:?} of a file that can be read"));
    }

    if installed {
        let value1: Option<Value> = bytes1.as_deref().and_then(|bytes| serde_json::from_slice(bytes).ok());
        broken.ask("k", value1.is_some(), || "what install wrote is not JSON".into());
        let said_yes = matches!(&listed1, Listed::Yes { command, .. } if command == EXE);
        broken.ask("k", said_yes, || format!("status after install says {listed1:?}"));
        // (b) a second install changes nothing
        broken.ask("b", matches!(inst2, Ok(Wrote::Nothing)) && after2 == after1, || format!("a second install changed something ({inst2:?})"));
        broken.ask("h", left1.is_empty(), || format!("left {left1:?}"));
        if made.link {
            broken.ask("e", link1.still_a_link, || "the link was replaced by a file".into());
            broken.ask("e", link1.target == bytes1 && bytes1 != made.before, || "the target of the link does not have the change".into());
        }
        // (d) what is not Cursio's is where it was: the person's keys in their order, and their servers
        if let (Some(value), Some(wanted)) = (&value1, &made.wanted) {
            let keys = |value: &Value| value.as_object().map(|map| map.keys().cloned().collect::<Vec<_>>());
            let mut wanted_keys = keys(wanted).unwrap_or_default();
            if !wanted_keys.iter().any(|key| key == agent.spec().mcp_top_key()) {
                wanted_keys.push(agent.spec().mcp_top_key().to_string());
            }
            broken.ask("d", keys(value).unwrap_or_default() == wanted_keys, || format!("the person's keys are {:?} and were {wanted_keys:?}", keys(value)));
            let mut theirs = servers_of(agent, value);
            theirs.shift_remove("cursio");
            let mut had = servers_of(agent, wanted);
            had.shift_remove("cursio");
            broken.ask("d", compact(&Value::Object(theirs)) == compact(&Value::Object(had)), || "a server of the person's was changed, moved or dropped".into());
            let rest = |value: &Value| {
                let mut value = value.clone();
                value.as_object_mut().map(|map| map.shift_remove(agent.spec().mcp_top_key()));
                compact(&value)
            };
            broken.ask("d", rest(value) == rest(wanted), || "a value of the person's own was changed".into());
            broken.ask("d", servers_of(agent, value).get("cursio") == Some(&entry), || "the entry is not what Cursio writes".into());
        }
        // (g) an entry that another program put (the program has moved) is brought up to date, once
        if state == Doc::OursOlder {
            broken.ask("g", matches!(&listed0, Listed::Yes { command, .. } if command != EXE), || format!("status says {listed0:?} of an entry whose program is not this one"));
            if let Some(value) = &value1 {
                broken.ask("g", servers_of(agent, value).get("cursio") == Some(&entry), || "install did not bring the entry up to date".into());
                broken.ask("g", servers_of(agent, value).keys().filter(|key| key.starts_with("cursio")).count() == 1, || "a second copy of the entry".into());
            }
        }
        if state == Doc::OursEdited
            && let Some(value) = &value1
                && servers_of(agent, value).get("cursio") == Some(&entry) {
                    broken.note("n-edit", "d", true, || "an entry of Cursio's with a key of the person's own in it is put back to the plain entry".into());
                }
        // (c) the way back
        if uninst.is_ok() {
            let value3: Option<Value> = bytes3.as_deref().and_then(|bytes| serde_json::from_slice(bytes).ok());
            match (&made.wanted, &value3) {
                (Some(wanted), Some(back)) => {
                    let exact = bytes3.as_deref() == Some(plain(wanted).as_bytes());
                    let same_values = compact(back) == compact(wanted);
                    if !exact {
                        if same_values {
                            broken.note("n-style", "c", state.is_restyled(), || {
                                format!("the way back is the same keys and order in Cursio's layout, not the file as it was ({})", state.name())
                            });
                        } else {
                            broken.0.push(("c", "the way back is not the person's file".into()));
                        }
                    }
                }
                (None, Some(back)) => {
                    // a file that was not there, or had nothing in it: what is left is an object with an empty list of servers
                    let only_empty_list = back.as_object().is_some_and(|map| map.iter().all(|(key, value)| key == agent.spec().mcp_top_key() && value.as_object().is_some_and(Map::is_empty)));
                    broken.ask("c", only_empty_list, || "the way back leaves something that is not an empty list of servers".into());
                    broken.note("n-made", "c", matches!(state, Doc::NoFolder | Doc::NoFile | Doc::Empty | Doc::Spaces), || {
                        "a file that Cursio made (or that had nothing in it) stays as an object with an empty list of servers".into()
                    });
                }
                _ => {}
            }
            broken.ask("k", !matches!(listed3, Listed::Yes { .. }), || format!("status after uninstall says {listed3:?}"));
            broken.ask("b", matches!(uninst2, Ok(Wrote::Nothing)) && after4 == after3, || format!("a second uninstall changed something ({uninst2:?})"));
            broken.ask("h", left3.is_empty(), || format!("left {left3:?}"));
            if made.link {
                broken.ask("e", link3.still_a_link, || "uninstall replaced the link by a file".into());
            }
        } else {
            broken.ask("c", false, || format!("uninstall after install: {:?}", uninst.as_ref().err()));
        }
    } else {
        broken.ask("h", left1.is_empty(), || format!("left {left1:?}"));
    }
    (broken, outcome)
}

fn run_matrix(agent: Agent) {
    let mut matrix = Matrix::new(&format!("mcp list {}", agent.word()));
    for state in DOCS {
        if matches!(state, Doc::Link | Doc::LinkToNowhere) && !links_allowed() {
            eprintln!("CELL mcp-list {} | {} | NOT RUN: no right to make a symbolic link here", agent.word(), state.name());
            continue;
        }
        let size = if state == Doc::FiveMegabytes { 5_000_000 } else { 4_000 };
        let times = if state == Doc::FiveMegabytes { 14 } else { 3 };
        matrix.cell_costing(state.name(), size, 1, times, || {
            let (broken, outcome) = exercise(agent, state);
            broken.verdict(&format!("mcp-list {}", agent.word()), state.name(), &outcome)
        });
    }
    matrix.end();
}

#[test]
fn cursors_mcp_json_against_every_state() {
    run_matrix(Agent::Cursor);
}

#[test]
fn omps_mcp_json_against_every_state() {
    run_matrix(Agent::Omp);
}

#[test]
fn opencodes_json_against_every_state() {
    run_matrix(Agent::OpenCode);
}
