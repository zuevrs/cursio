//! Tests only: Claude Code's `statusLine` in `settings.json`, which `cursio hooks install claude --usage` takes for Cursio's (`cursio statusline`)
//! and sets the person's own aside in a file of Cursio's, to put it back at `uninstall`, against the states that the settings and the set-aside
//! file can be in; and the wrapper that runs the person's line inside it (`limits::statusline`) against the programs that a person has.

use crate::os_fs::PermissionsExt as _;
use crate::os_fs::symlink;
use std::path::PathBuf;
use std::path::Path;

use serde_json::{Value, json};

use super::states::*;
use crate::install::usage_command_at;
use crate::testkit::matrix::Matrix;
use crate::testkit::scratch::Scratch;

/// A program that counts for Cursio's by its name.
const PROGRAM: &str = "/opt/cursio/cursio";
const OWN_COMMAND: &str = "~/bin/mystatus.sh --short";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    NoFolder,
    NoFile,
    Empty,
    Without,
    Own,
    OwnLineCrlf,
    OwnLineIsAString,
    OwnLineIsNotACommand,
    OwnLineHasNoCommand,
    CursioWithAside,
    CursioNoAside,
    CursioAsideMissing,
    CursioAsideBroken,
    CursioFromAnotherPath,
    Comments,
    NotUtf8,
    Link,
    LinkToNowhere,
    ReadOnly,
    IsAFolder,
    FiveMegabytes,
}

const LINES: [Line; 21] = [
    Line::NoFolder,
    Line::NoFile,
    Line::Empty,
    Line::Without,
    Line::Own,
    Line::OwnLineCrlf,
    Line::OwnLineIsAString,
    Line::OwnLineIsNotACommand,
    Line::OwnLineHasNoCommand,
    Line::CursioWithAside,
    Line::CursioNoAside,
    Line::CursioAsideMissing,
    Line::CursioAsideBroken,
    Line::CursioFromAnotherPath,
    Line::Comments,
    Line::NotUtf8,
    Line::Link,
    Line::LinkToNowhere,
    Line::ReadOnly,
    Line::IsAFolder,
    Line::FiveMegabytes,
];

impl Line {
    fn name(self) -> &'static str {
        match self {
            Line::NoFolder => "folder absent",
            Line::NoFile => "file absent",
            Line::Empty => "empty",
            Line::Without => "no statusLine",
            Line::Own => "the person's own statusLine",
            Line::OwnLineCrlf => "own statusLine, CRLF",
            Line::OwnLineIsAString => "statusLine is a string",
            Line::OwnLineIsNotACommand => "statusLine of another type",
            Line::OwnLineHasNoCommand => "statusLine with an empty command",
            Line::CursioWithAside => "Cursio's, own line set aside",
            Line::CursioNoAside => "Cursio's, there was none before",
            Line::CursioAsideMissing => "Cursio's, the set-aside file is gone",
            Line::CursioAsideBroken => "Cursio's, the set-aside file is not JSON",
            Line::CursioFromAnotherPath => "Cursio's, another Cursio's path",
            Line::Comments => "comments in the settings",
            Line::NotUtf8 => "bytes not UTF-8",
            Line::Link => "settings are a link into dotfiles",
            Line::LinkToNowhere => "link to nowhere",
            Line::ReadOnly => "settings read-only",
            Line::IsAFolder => "settings path is a folder",
            Line::FiveMegabytes => "5 MB",
        }
    }
}

/// The person's settings, with their own status line among the keys, or none.
fn person(line: Option<Value>) -> Value {
    let claude = &json_kinds()[0];
    let base = claude.person(false);
    let mut map = serde_json::Map::new();
    for (at, (key, value)) in base.as_object().unwrap().iter().enumerate() {
        map.insert(key.clone(), value.clone());
        if at == 1
            && let Some(line) = &line
        {
            map.insert("statusLine".into(), line.clone());
        }
    }
    Value::Object(map)
}

fn own_line() -> Value {
    json!({ "type": "command", "command": OWN_COMMAND, "padding": 2 })
}

struct Placed {
    path: PathBuf,
    real: PathBuf,
    aside: PathBuf,
    link: bool,
    /// What the settings are to be after the way back, to the byte; None where nothing is said.
    wanted: Option<String>,
}

fn place(state: Line, home: &Path) -> Placed {
    let folder = home.join(".claude");
    let path = folder.join("settings.json");
    let aside = home.join("cursio-data").join("usage").join(crate::limits::ORIGINAL_FILE);
    let mut real = path.clone();
    let mut link = false;
    let with_own = person(Some(own_line()));
    let without = person(None);
    let mut wanted = Some(plain(&with_own));
    let put = |bytes: &[u8]| {
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(&path, bytes).unwrap();
    };
    let installed = |text: &Value, program: &str| {
        put(plain(text).as_bytes());
        let told = usage_command_at(&path, &aside, program, "install", false);
        assert!(told.1.is_none(), "the set-up installs: {:?}", told.1);
    };
    match state {
        Line::NoFolder => wanted = None,
        Line::NoFile => {
            std::fs::create_dir_all(&folder).unwrap();
            wanted = None;
        }
        Line::Empty => {
            put(b"");
            wanted = None;
        }
        Line::Without => {
            put(plain(&without).as_bytes());
            wanted = Some(plain(&without));
        }
        Line::Own => put(plain(&with_own).as_bytes()),
        Line::OwnLineCrlf => {
            let text = plain(&with_own).replace('\n', "\r\n");
            put(text.as_bytes());
            wanted = Some(text);
        }
        Line::OwnLineIsAString => {
            let text = plain(&person(Some(json!("~/bin/x"))));
            put(text.as_bytes());
            wanted = Some(text);
        }
        Line::OwnLineIsNotACommand => {
            let text = plain(&person(Some(json!({ "type": "static", "text": "hi" }))));
            put(text.as_bytes());
            wanted = Some(text);
        }
        Line::OwnLineHasNoCommand => {
            let text = plain(&person(Some(json!({ "type": "command", "command": "  " }))));
            put(text.as_bytes());
            wanted = Some(text);
        }
        Line::CursioWithAside => installed(&with_own, PROGRAM),
        Line::CursioNoAside => {
            installed(&without, PROGRAM);
            wanted = Some(plain(&without));
        }
        Line::CursioAsideMissing => {
            installed(&with_own, PROGRAM);
            std::fs::remove_file(&aside).unwrap();
            wanted = Some(plain(&without));
        }
        Line::CursioAsideBroken => {
            installed(&with_own, PROGRAM);
            std::fs::write(&aside, "{ not json").unwrap();
            wanted = None;
        }
        Line::CursioFromAnotherPath => installed(&with_own, "/Applications/Cursio.app/Contents/MacOS/cursio"),
        Line::Comments => {
            let text = plain(&with_own).replacen("{\n", &format!("{{\n  // my settings, key {SECRET}\n"), 1);
            put(text.as_bytes());
            wanted = Some(text);
        }
        Line::NotUtf8 => {
            let mut bytes = plain(&with_own).into_bytes();
            bytes.splice(0..0, [0xe9, 0xff]);
            put(&bytes);
            wanted = None;
        }
        Line::Link => {
            let theirs = home.join("dotfiles").join("claude-settings.json");
            std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
            std::fs::write(&theirs, plain(&with_own)).unwrap();
            std::fs::create_dir_all(&folder).unwrap();
            symlink(&theirs, &path).unwrap();
            real = theirs;
            link = true;
        }
        Line::LinkToNowhere => {
            let nowhere = home.join("dotfiles").join("gone").join("settings.json");
            std::fs::create_dir_all(&folder).unwrap();
            symlink(&nowhere, &path).unwrap();
            real = nowhere;
            link = true;
            wanted = None;
        }
        Line::ReadOnly => {
            put(plain(&with_own).as_bytes());
            crate::os_fs::set_mode(&path, 0o444).unwrap();
        }
        Line::IsAFolder => {
            std::fs::create_dir_all(&path).unwrap();
            wanted = None;
        }
        Line::FiveMegabytes => {
            let mut big = with_own.clone();
            big.as_object_mut().unwrap().insert("history".into(), Value::String("x".repeat(5_000_000)));
            let text = plain(&big);
            put(text.as_bytes());
            wanted = Some(text);
        }
    }
    Placed { path, real, aside, link, wanted }
}

fn exercise(state: Line) -> Broken {
    let scratch = Scratch::new("agent-files-line");
    let home = scratch.create().to_path_buf();
    let placed = place(state, &home);
    let mut broken = Broken::default();
    let run = |verb: &str, dry: bool| usage_command_at(&placed.path, &placed.aside, PROGRAM, verb, dry);
    let settings = || std::fs::read(&placed.path).ok();

    let start = snapshot(&home);
    let status0 = run("status", false);
    let dry = run("install", true);
    let after_dry = snapshot(&home);
    let inst1 = run("install", false);
    let after1 = snapshot(&home);
    let bytes1 = settings();
    // what is true of the files right after the first install, asked now: a later verb takes the change away again
    let link1 = link_facts(&placed.path, &placed.real);
    let left1 = leftovers(&placed);
    let aside1 = std::fs::metadata(&placed.aside).ok().map(|meta| meta.permissions().mode() & 0o777);
    let status1 = run("status", false);
    let inst2 = run("install", false);
    let after2 = snapshot(&home);
    let uninst = run("uninstall", false);
    let after3 = snapshot(&home);
    let bytes3 = settings();
    let link3 = link_facts(&placed.path, &placed.real);
    let uninst2 = run("uninstall", false);
    let after4 = snapshot(&home);

    for (what, told) in [("status", &status0), ("dry run", &dry), ("install", &inst1), ("status after", &status1), ("install again", &inst2), ("uninstall", &uninst), ("uninstall again", &uninst2)] {
        broken.words(what, told);
    }
    broken.ask("j", after_dry == start, || "a dry run changed something".into());
    if dry.1.is_some() != inst1.1.is_some() {
        broken.ask("j", false, || format!("dry run said {:?}, the real install said {:?}", dry.1, inst1.1));
    }

    let refused_for_content = matches!(state, Line::OwnLineIsAString | Line::OwnLineIsNotACommand | Line::OwnLineHasNoCommand | Line::Comments | Line::NotUtf8 | Line::IsAFolder);
    let installed = inst1.1.is_none();
    if refused_for_content {
        broken.ask("f", !installed, || "installed into settings that it cannot take a status line into".into());
        broken.ask("f", after1 == start, || "a refused install changed something (the settings, or what is set aside)".into());
        broken.ask("f", status0.1.is_some() || matches!(state, Line::OwnLineIsAString | Line::OwnLineIsNotACommand | Line::OwnLineHasNoCommand), || format!("the status verb says {:?} of settings that it cannot read", status0));
    } else if matches!(state, Line::ReadOnly | Line::LinkToNowhere) {
        // the person's own line is set aside first and the settings refused after it: an inert private file stays
        if !installed && after1 != start {
            broken.note("n-half", "f", state == Line::ReadOnly, || "a refused install (the settings are read only) left the copy of the person's own status line that it had set aside first".into());
        }
    } else {
        broken.ask("f", installed, || format!("refused settings that it can take a status line into: {:?}", inst1.1));
    }
    if installed {
        let value1: Option<Value> = bytes1.as_deref().and_then(|bytes| serde_json::from_slice(bytes).ok());
        broken.ask("k", value1.is_some(), || "what install wrote is not JSON".into());
        broken.ask("k", status1.0.iter().any(|line| line.contains("Cursio's status line is in")), || format!("status after install says {:?}", status1));
        broken.ask("b", inst2.1.is_none() && after2 == after1, || "a second install changed something".into());
        broken.ask("h", left1.is_empty(), || format!("left {:?}", left1));
        // what was set aside is private (a Unix mode: Windows has no such bits, and the file is in the person's own folder)
        if let Some(mode) = aside1.filter(|_| cfg!(unix)) {
            broken.ask("p", mode & 0o077 == 0, || format!("the set-aside file has mode {mode:o}"));
        }
        if placed.link {
            broken.ask("e", link1.still_a_link, || "the link was replaced by a file".into());
            broken.ask("e", link1.target == bytes1, || "the target of the link has not the change".into());
        }
        // (d) the person's other keys are where they were
        if let (Some(value), Some(wanted)) = (&value1, &placed.wanted)
            && let Ok(back) = serde_json::from_str::<Value>(wanted) {
                let keys = |value: &Value| value.as_object().map(|map| map.keys().filter(|key| *key != "statusLine").cloned().collect::<Vec<_>>());
                broken.ask("d", keys(value) == keys(&back), || "the person's keys were moved or dropped".into());
            }
        if uninst.1.is_none() {
            match (&placed.wanted, &bytes3) {
                (Some(wanted), Some(back)) if wanted.as_bytes() != back.as_slice() => {
                    let same = serde_json::from_slice::<Value>(back).ok().zip(serde_json::from_str::<Value>(wanted).ok()).is_some_and(|(a, b)| compact(&a) == compact(&b));
                    let text = format!("the way back is not the file: {} bytes against {}", back.len(), wanted.len());
                    if same {
                        broken.note("n-style", "c", state == Line::OwnLineCrlf, || text);
                    } else {
                        broken.0.push(("c", text));
                    }
                }
                (None, Some(back)) => {
                    let empty = serde_json::from_slice::<Value>(back).ok().is_some_and(|value| value.as_object().is_some_and(|map| map.is_empty()));
                    broken.ask("c", empty, || "the way back leaves something where there was no file".into());
                    broken.note("n-made", "c", matches!(state, Line::NoFolder | Line::NoFile | Line::Empty) && empty, || "settings that Cursio made stay as an empty object after uninstall".into());
                }
                _ => {}
            }
            broken.ask("c", !placed.aside.exists(), || "what was set aside is still there after the way back".into());
            broken.ask("b", uninst2.1.is_none() && after4 == after3, || "a second uninstall changed something".into());
            if placed.link {
                broken.ask("e", link3.still_a_link, || "uninstall replaced the link by a file".into());
            }
        } else {
            let refusal_is_ours_to_make = state == Line::CursioAsideBroken;
            broken.ask("c", refusal_is_ours_to_make && after3 == after2, || format!("uninstall after install: {:?}", uninst.1));
        }
    }
    broken
}

fn leftovers(placed: &Placed) -> Vec<String> {
    let mut names = Vec::new();
    for dir in [placed.path.parent(), placed.real.parent(), placed.aside.parent()].into_iter().flatten() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.contains(".cursio-new") || name.ends_with(".tmp") || name.ends_with(".part") || name.ends_with(".new") {
                names.push(name);
            }
        }
    }
    names
}

#[test]
fn claude_status_line_against_every_state() {
    let mut matrix = Matrix::new("statusline claude");
    for state in LINES {
        if matches!(state, Line::Link | Line::LinkToNowhere) && !links_allowed() {
            eprintln!("CELL statusline | {} | NOT RUN: no right to make a symbolic link here |", state.name());
            continue;
        }
        let size = if state == Line::FiveMegabytes { 5_000_000 } else { 4_000 };
        let times = if state == Line::FiveMegabytes { 14 } else { 3 };
        matrix.cell_costing(state.name(), size, 1, times, || {
            let broken = exercise(state);
            broken.verdict("statusline", state.name(), "")
        });
    }
    matrix.end();
}
