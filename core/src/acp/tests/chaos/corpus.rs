//! The recorded wires of `src/vendors/traces/`, each with the card that reads it and the way it is replayed.
//!
//! The two tables that already replay them are the ones that are read, so a wire that is added to one of them is damaged here with no further word:
//! `CELLS` of `trace_cells_tests` (a person at the window: the file holds the person's own moves) and `ACP_WIRE_TRACES` of `trace_tests` (the first
//! message is given at the start). A file in the folder that neither table names is told by `unnamed`, which a test fails on, never skipped quietly.

use super::*;
use crate::acp::trace_cells_tests::{CELLS, DOOR};
use crate::acp::trace_tests::{ACP_WIRE_TRACES, TRACES_THAT_ASK};
use crate::vendors::VendorId;

/// One thing of a wire, in the order that it happens.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Item {
    /// A line that the agent wrote, as the bytes of its pipe, with no line end.
    Line(Vec<u8>),
    /// The line that follows is read in two parts, the first this many bytes long.
    Split(usize),
    /// A move of the person (`{"person": ...}` of the file).
    Person(Value),
    /// A silence of the recording, in seconds.
    Pause(f64),
    /// The agent's output ends here and its program is gone, with this code if it had one.
    End(Option<i32>),
}

impl Item {
    /// The item on one line, for a person who reads what a failure was made of.
    pub(super) fn short(&self) -> String {
        match self {
            Item::Line(bytes) => {
                let text = String::from_utf8_lossy(bytes);
                let head: String = text.chars().take(150).collect();
                if text.chars().count() > 150 { format!("{head}... ({} bytes)", bytes.len()) } else { head }
            }
            Item::Split(at) => format!("-- the next line is read in two parts, the first {at} bytes long"),
            Item::Person(value) => format!("-- the person: {value}"),
            Item::Pause(secs) => format!("-- a silence of {secs} s"),
            Item::End(code) => format!("-- the agent ends (exit {code:?})"),
        }
    }
}

/// How a wire is replayed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// With a person at the window: the person's moves are lines of the file, and a Stop and a second message come when the person made them.
    Person,
    /// The first message is given when the Thread starts. Where `held`, every ask is a card that is answered with the first offer that allows once; else every ask is allowed.
    Plain { prompt: &'static str, held: bool },
}

/// One recorded wire with the card that reads it.
#[derive(Clone)]
pub(super) struct Wire {
    pub(super) vendor: VendorId,
    /// The folder and the file without its extension, as the tables write it: `grok/grok_helper`.
    pub(super) name: String,
    pub(super) items: Vec<Item>,
    /// The Thread's door to the tools is open (`DOOR` of `trace_cells_tests`).
    pub(super) door: bool,
    pub(super) way: Way,
}

fn traces_dir() -> std::path::PathBuf {
    crate::testkit::tree::root().join("core/src/vendors/traces")
}

/// The items of a file of the corpus: the agent's lines as they are, the person's moves and the silences in place; the places where a long stream of thoughts was cut leave nothing.
pub(super) fn items_of(raw: &str) -> Vec<Item> {
    let mut items = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let value: Option<Value> = serde_json::from_str(line).ok();
        match value {
            Some(value) if value.get("pause").and_then(Value::as_f64).is_some() => items.push(Item::Pause(value["pause"].as_f64().unwrap_or_default())),
            Some(value) if value.get("cut").is_some() => {}
            Some(value) if value.get("person").is_some() => items.push(Item::Person(value)),
            _ => items.push(Item::Line(line.as_bytes().to_vec())),
        }
    }
    items
}

fn load(vendor: VendorId, name: &str, way: Way, door: bool) -> Wire {
    let path = traces_dir().join(format!("{name}.jsonl"));
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("[{name}] failed to read {}: {e}", path.display()));
    Wire { vendor, name: name.to_string(), items: items_of(&raw), door, way }
}

/// Every wire that a table names, with the card that reads it.
pub(super) fn corpus() -> Vec<Wire> {
    let mut wires = Vec::new();
    for cell in CELLS {
        wires.push(load(cell.vendor, cell.trace, Way::Person, DOOR.contains(&cell.trace)));
    }
    for case in ACP_WIRE_TRACES {
        let held = TRACES_THAT_ASK.contains(&case.trace_file);
        wires.push(load(case.vendor, case.trace_file.trim_end_matches(".jsonl"), Way::Plain { prompt: case.prompt, held }, false));
    }
    wires
}

/// The files of the folder that no table of the replays names and that are read by another test, with what each is. The go-backs are read by `vendors::wake_traces_tests` and the
/// fork by `hermes_fork_real`; they are `session/load` wires, which are damaged by their own rows of the pack (the loads), not by the replay of a Thread's turns.
const READ_ELSEWHERE: &[(&str, &str)] = &[
    ("claude/session.jsonl", "a session file of the agent's own, read by the session store"),
    ("codex/session.jsonl", "a session file of the agent's own, read by the session store"),
    ("omp/session.jsonl", "a session file of the agent's own, read by the session store"),
    ("pi/session.jsonl", "a session file of the agent's own, read by the session store"),
    ("antigravity/antigravity_resume.jsonl", "a go-back by session/load"),
    ("devin/devin_resume.jsonl", "a go-back by session/load"),
    ("droid/droid_resume.jsonl", "a go-back by session/load"),
    ("gemini/gemini_resume.jsonl", "a go-back by session/load"),
    ("grok/grok_resume.jsonl", "a go-back by session/load"),
    ("hermes/hermes_resume.jsonl", "a go-back by session/load"),
    ("hermes/hermes_fork.jsonl", "a fork by session/fork"),
];

/// The files of the folder that neither table names and that are not in the list of what is read elsewhere.
pub(super) fn unnamed() -> Vec<String> {
    let named: Vec<String> = corpus().iter().map(|wire| format!("{}.jsonl", wire.name)).collect();
    let mut left = Vec::new();
    let root = traces_dir();
    let mut folders: Vec<_> = std::fs::read_dir(&root).expect("the folder of the traces").flatten().map(|entry| entry.path()).filter(|path| path.is_dir()).collect();
    folders.sort();
    for folder in folders {
        let mut files: Vec<_> = std::fs::read_dir(&folder).expect("a folder of traces").flatten().map(|entry| entry.path()).collect();
        files.sort();
        for file in files {
            if file.extension().and_then(|ext| ext.to_str()) != Some("jsonl") {
                continue;
            }
            let name = format!("{}/{}", folder.file_name().and_then(|n| n.to_str()).unwrap_or("?"), file.file_name().and_then(|n| n.to_str()).unwrap_or("?"));
            if !named.contains(&name) && !READ_ELSEWHERE.iter().any(|(read, _)| *read == name) {
                left.push(name);
            }
        }
    }
    left
}

/// The entries of the list of what is read elsewhere that are not in the folder (a file that was renamed or removed).
pub(super) fn read_elsewhere_gone() -> Vec<&'static str> {
    READ_ELSEWHERE.iter().filter(|(name, _)| !traces_dir().join(name).exists()).map(|(name, _)| *name).collect()
}
