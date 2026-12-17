//! The part of a check that runs the code of a plugin of kind `luau` (b2709): the VM, the engine that answers its calls, and what the engine says it was asked for.
//!
//! The VM is the window's own (`luau_host::Vm`, held to `api::limits` of the engine's `Budgets`) and the door is the engine's own (`plugin_host::luau_door`), so a plugin is let in, refused, held to
//! ten a second and cut off at its deadline exactly as it would be in the window. The engine is made for this one plugin with an approval that is made up here and never kept, and it is not told of
//! any window: what it would have said to one is read back as it came (`Heard`) and folded into what the plugin stands at the end, the newest chip of each place and the newest document of each panel.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use serde::Serialize;
use serde_json::Value;

use super::{Ask, Report, say};
use crate::luau_host::{Spec, Vm, api};
use crate::plugin_host::luau_door::{EngineDoor, Heard};
use crate::plugin_host::{ApprovalStore, Budgets, Engine, EngineEffect, discover_one};
use crate::plugin_proto::{LUAU_ENTRY, PlaceChip, PluginManifest, shown};

/// A chip that the code filled a place with, as the window would be told it.
#[derive(Debug, Serialize)]
pub struct Chip {
    pub place: String,
    pub text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tip: String,
    /// Only what the picture is (`64x40`): the file that the engine kept is taken away with the check.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
}

/// A panel that the code gave a document, as the window would be told it: how much it holds and its outline.
#[derive(Debug, Serialize)]
pub struct Panel {
    pub panel: String,
    pub nodes: usize,
    pub text_bytes: usize,
    /// The first nodes, parents before children, one line for each: the kind, and the words that it shows.
    pub outline: Vec<String>,
}

/// What a function that was asked for gave (the function and its data are `Report::asked`).
#[derive(Debug, Serialize)]
pub struct Answer {
    pub gave: Value,
    /// For the function that draws a message (`render_message`): that the window would take what it gave as a tree, and how big it is. Not there for another function, nor for a tree
    /// that the window would refuse, which is a problem of the report instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tree: Option<String>,
}

/// The most nodes of a panel that are written out in its outline, and the most lines that the code printed which are kept.
const OUTLINE_LINES: usize = 40;
const PRINTED_LINES: usize = 50;

/// The face of a node that shows words: the first of the properties that a kind keeps them in.
const FACES: [&str; 4] = ["text", "label", "name", "title"];

/// A folder made for one check and taken away with it: where the engine is told its data lives, and where the pictures that code sends are kept. It is made new, by `mkdir` with mode 0700, and
/// never by a name that anyone could make first (the temporary folder may be `/tmp`, which is anyone's).
pub(super) struct Scratch(pub(super) PathBuf);

impl Scratch {
    pub(super) fn new() -> Result<Scratch, String> {
        crate::atomic_file::fresh_private_folder(&std::env::temp_dir(), "cursio-plugin-check").map(Scratch).map_err(|error| crate::io_words::why(&error))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The lines that the human report has for what the code did.
pub(super) fn rows(report: &Report) -> Vec<(&'static str, String)> {
    let mut rows = Vec::new();
    if !report.files.is_empty() {
        rows.push(("loaded", format!("{} in {} ms, {} KiB held", report.files.join(", "), report.load_ms, report.memory_bytes.div_ceil(1024))));
    }
    for chip in &report.places {
        let tone = chip.tone.map(|tone| format!(", tone {tone}")).unwrap_or_default();
        let picture = chip.picture.as_ref().map(|picture| format!(", picture {picture}")).unwrap_or_default();
        rows.push(("chip", format!("{}: \"{}\"{tone}{picture}", chip.place, chip.text)));
    }
    for panel in &report.panels {
        let mut text = format!("{}: {} nodes, {} bytes of text", panel.panel, panel.nodes, panel.text_bytes);
        for line in &panel.outline {
            text.push_str(&format!("\n  {line}"));
        }
        if panel.nodes > panel.outline.len() {
            text.push_str(&format!("\n  and {} more", panel.nodes - panel.outline.len()));
        }
        rows.push(("panel", text));
    }
    if !report.printed.is_empty() {
        rows.push(("printed", report.printed.join("\n")));
    }
    if let (Some(asked), Some(answer)) = (&report.asked, &report.answer) {
        rows.push(("called", format!("{}({}) gave {}", say(&asked.function), asked.with, answer.gave)));
        if let Some(tree) = &answer.tree {
            rows.push(("tree", tree.clone()));
        }
    }
    rows
}

/// What the window would make of what `render_message` gave for the message that was made up (`ask.with`): the tree is read by the function that reads every answer in the window, so a tree
/// that the window would refuse is a problem here, in the same words, and one that it takes is described in a line. None for any other function.
fn tree_check(ask: &Ask, gave: &Value, report: &mut Report) -> Option<String> {
    if ask.function != crate::plugin_message::FUNCTION {
        return None;
    }
    let listed = ask.with.get("blocks").and_then(Value::as_array).map_or(0, Vec::len);
    match crate::plugin_message::tree::parse(gave, listed) {
        Ok(tree) => {
            let nodes = format!("{} node{}", tree.nodes, if tree.nodes == 1 { "" } else { "s" });
            let message = match (tree.body, tree.blocks.len()) {
                (true, _) => "the whole message is placed in it".to_string(),
                (false, 0) => "the words of the message are not placed in it, so Cursio would not show them".to_string(),
                (false, one) => format!("{one} block{} of the message {} placed in it", if one == 1 { "" } else { "s" }, if one == 1 { "is" } else { "are" }),
            };
            Some(format!("taken, {nodes}; {message}"))
        }
        Err(refusal) => {
            report.fail(format!("the tree that `{}` gave is not taken: {}", crate::plugin_message::FUNCTION, say(&refusal.to_string())));
            None
        }
    }
}

/// Runs the code of the plugin in `dir` once, and reads what the engine was asked for.
pub(super) fn run(manifest: &PluginManifest, dir: &Path, ask: Option<&Ask>, report: &mut Report) {
    let found = discover_one(&manifest.id, dir);
    if let Err(why) = &found.manifest {
        return report.fail(format!("plugin.toml, {}", say(why)));
    }
    let id = found.id.clone();
    let (sha, run_sha) = (found.manifest_sha256.clone(), found.run_sha256.clone());
    let scratch = match Scratch::new() {
        Ok(scratch) => scratch,
        Err(why) => return report.fail(format!("the check could not make a folder to keep its work in: {why}")),
    };
    // The approval is made up so that the engine takes the plugin as the window would after a person turned it on; it lives in this function and is never written.
    let mut approvals = ApprovalStore::default();
    if let Some(sha) = sha.as_deref() {
        approvals.approve(&id, sha, "check", 1);
        approvals.look_at_files(&id, Some(sha), run_sha.as_deref());
    }
    let mut engine = Engine::new(Budgets::default(), scratch.0.clone(), None, false);
    engine.sync(vec![found], &HashSet::from([id.clone()]), &approvals, &BTreeMap::new(), Instant::now());
    if !engine.slots.contains_key(&id) {
        return report.fail("the engine did not take the plugin");
    }
    let door = Arc::new(EngineDoor::new(engine, &id, &scratch.0.join("pictures")));
    let mut spec = Spec::new(format!("check {id}"), dir);
    spec.entry = LUAU_ENTRY.strip_suffix(".luau").unwrap_or(LUAU_ENTRY).to_string();
    spec.natives = api::natives(door.clone());
    spec.limits = api::limits(&Budgets::default());
    let began = Instant::now();
    let started = Vm::start(spec);
    report.load_ms = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
    let loaded = match &started {
        Ok(vm) => {
            if let Some(ask) = ask {
                match vm.call(&ask.function, ask.with.clone()) {
                    Ok(gave) => {
                        let tree = tree_check(ask, &gave, report);
                        report.answer = Some(Answer { gave, tree });
                    }
                    Err(failure) => report.fail(format!("calling `{}` failed: {}", say(&ask.function), say(&failure.to_string()))),
                }
            }
            report.files = vm.modules();
            report.memory_bytes = u64::try_from(vm.memory()).unwrap_or(u64::MAX);
            let printed = vm.log();
            report.printed = printed.iter().take(PRINTED_LINES).map(|line| say(line)).collect();
            if printed.len() > PRINTED_LINES {
                let more = printed.len() - PRINTED_LINES;
                report.printed.push(format!("and {more} more line{}", if more == 1 { "" } else { "s" }));
            }
            true
        }
        Err(failure) => {
            report.fail(say(&failure.to_string()));
            false
        }
    };
    fold(door.hear(), loaded, report);
}

/// What the engine was asked for, as it stands at the end: the newest chip of each place and the newest document of each panel, and a problem for each call that was refused (when the code
/// did not load, the refusal is in the words of the failure already) and for each chip or document that the engine could not take when its turn came.
fn fold(heard: Heard, loaded: bool, report: &mut Report) {
    let mut places: BTreeMap<String, Chip> = BTreeMap::new();
    let mut panels: BTreeMap<String, Panel> = BTreeMap::new();
    for effect in heard.effects {
        match effect {
            EngineEffect::PlaceSet { place, chip: Some(chip), .. } => {
                places.insert(place.clone(), chip_of(&place, &chip));
            }
            EngineEffect::PlaceSet { place, chip: None, .. } => {
                places.remove(&place);
            }
            EngineEffect::PanelNews { panel, news, .. } if crate::tsp::panel::is_open(&news) => {
                panels.insert(panel.clone(), panel_of(&panel, &news));
            }
            EngineEffect::PanelNews { panel, .. } | EngineEffect::PanelClosed { panel, .. } => {
                panels.remove(&panel);
            }
            EngineEffect::BroadcastToast { title, sub, .. } => {
                report.fail(format!("{}{}", say(&title), sub.map(|sub| format!(": {}", say(&sub))).unwrap_or_default()));
            }
            _ => {}
        }
    }
    if loaded {
        for refused in heard.refused {
            report.fail(format!("{} was refused: {}: {}", refused.call, refused.code, say(&refused.words)));
        }
    }
    report.places = places.into_values().collect();
    report.panels = panels.into_values().collect();
}

/// A chip as it is reported: the words of the plugin, made fit for a terminal.
fn chip_of(place: &str, chip: &PlaceChip) -> Chip {
    Chip {
        place: place.to_string(),
        text: say(&chip.text),
        icon: say(&chip.icon),
        tone: chip.tone.map(|tone| tone.word()),
        command: chip.command.as_deref().map(say),
        tip: say(&chip.tip),
        picture: chip.picture.as_ref().map(|picture| format!("{}x{}", picture.width, picture.height)),
    }
}

/// The bytes of text in the strings of a node's properties, however deep.
fn text_in(value: &Value) -> usize {
    match value {
        Value::String(text) => text.len(),
        Value::Array(items) => items.iter().map(text_in).sum(),
        Value::Object(fields) => fields.values().map(text_in).sum(),
        _ => 0,
    }
}

/// A panel as it is reported. The news that a window is told is flat, one `add` for each node with its parent named and the parents first (`tsp::panel`), so the outline reads the depth of a node
/// from its parent's.
fn panel_of(panel: &str, news: &crate::tsp::Native) -> Panel {
    let mut held = Panel { panel: panel.to_string(), nodes: 0, text_bytes: 0, outline: Vec::new() };
    let crate::tsp::Native::Snapshot { surfaces, .. } = news else { return held };
    let mut depth: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for op in surfaces.iter().flat_map(|opened| opened.ops.iter()) {
        let Some(parts) = op.as_array().filter(|parts| parts.first().and_then(Value::as_str) == Some("add")) else { continue };
        let id = parts.get(1).and_then(Value::as_str).unwrap_or_default();
        let level = parts.get(2).and_then(Value::as_str).and_then(|parent| depth.get(parent)).map_or(0, |parent| parent + 1);
        depth.insert(id, level);
        let node = parts.get(4);
        let props = node.and_then(|node| node.get("p")).and_then(Value::as_object);
        held.nodes += 1;
        held.text_bytes += props.map_or(0, |props| props.values().map(text_in).sum());
        if held.outline.len() < OUTLINE_LINES {
            let kind = node.and_then(|node| node.get("k")).and_then(Value::as_str).unwrap_or("?");
            let face = props.and_then(|props| FACES.iter().find_map(|name| props.get(*name).and_then(Value::as_str)));
            let words = face.map(|face| format!(" \"{}\"", shown(face, 60))).unwrap_or_default();
            held.outline.push(format!("{}{kind}{words}", "  ".repeat(level)));
        }
    }
    held
}
