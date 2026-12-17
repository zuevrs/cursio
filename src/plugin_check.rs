//! `cursio plugin check DIR` (b2709): a plugin's folder looked at, loaded and drawn once, with nothing of the person's touched.
//!
//! The folder is read as the plugin install reads one (`plugin_install::validate_staged_plugin`: the manifest, the caps of the tree, the links that lead out of it, the files of a Luau plugin), so what
//! passes a check is what a person can install. Then it is looked at as far as it can be with no window: the scenes that its manifest names are read as the window reads them (`plugin_scenes`), and a
//! plugin of kind `luau` is RUN, once (`luau`): its code is loaded in a VM held to the limits that the window holds it to, and what it asked for while it ran is read back from the engine's own answers
//! (`plugin_host::luau_door`): each place it filled, each panel it drew and each call that was refused. A function of the code can be called once too (`Ask`), with data made up for it, so that what
//! the code does for a project, a pane or a turn can be seen before the window is there to hand it one. A plugin that is a program is not started: only its manifest and its scenes are looked at.
//!
//! A check changes nothing: the engine it uses lives in memory, its approval is a made-up one that is never written, and the pictures that code sends are kept in a folder that is taken away at the
//! end. Every fault is a line of `Report::problems`, and a report that has one is a failed check (`ok` is false, and `cursio plugin check` ends with 1). The same function runs in `cargo test`, so
//! that the plugins of the repository and the ones a person writes are loaded headless by the very code that the command runs.

use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};

use crate::plugin_install::{MAX_SINGLE_FILE_BYTES, MAX_TOTAL_BYTES, validate_staged_plugin};
use crate::plugin_proto::{PluginManifest, shown};

#[cfg(feature = "luau")]
mod luau;

/// A function of the plugin's code to call once after it has loaded, and the data made up to call it with.
#[derive(Clone, Debug, Serialize)]
pub struct Ask {
    pub function: String,
    pub with: Value,
}

/// A scene of the plugin's `[[backgrounds]]`, read as the window reads it.
#[derive(Debug, Serialize)]
pub struct Scene {
    pub id: String,
    pub name: String,
    pub layers: usize,
    pub bytes: u64,
}

/// What a check found. `problems` is what is wrong: with any, `ok` is false.
#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub ok: bool,
    /// The folder as it was named.
    pub folder: String,
    pub id: String,
    pub name: String,
    pub version: String,
    /// `luau` (code that runs in the window), `process` (a program) or `scenes` (data only, no program), or nothing when the manifest was not read.
    pub kind: &'static str,
    /// The `.luau` files that were loaded, in the order that they ran.
    pub files: Vec<String>,
    pub scenes: Vec<Scene>,
    /// The chips that the code filled places with, and the panels that it gave documents, as the windows would be told them.
    #[cfg(feature = "luau")]
    pub places: Vec<luau::Chip>,
    #[cfg(feature = "luau")]
    pub panels: Vec<luau::Panel>,
    /// What the code printed.
    pub printed: Vec<String>,
    /// The function that the check was asked to call, with its data: it stays in the report when the call failed and there is no answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asked: Option<Ask>,
    /// What the function that was asked for gave.
    #[cfg(feature = "luau")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<luau::Answer>,
    /// How long the load took, and how much memory the VM held after it.
    pub load_ms: u64,
    pub memory_bytes: u64,
    /// What the check did not do, which is no fault.
    pub notes: Vec<String>,
    pub problems: Vec<String>,
}

impl Report {
    fn fail(&mut self, why: impl Into<String>) {
        self.problems.push(why.into());
    }

    /// The report as the command prints it for a person.
    pub fn words(&self) -> String {
        let mut out = String::new();
        let kind = match self.kind {
            "luau" => "Luau code, which runs in the window and starts no program",
            "process" => "a program",
            "scenes" => "scenes only, with no program",
            _ => "",
        };
        if self.id.is_empty() {
            out.push_str(&format!("{}\n", shown(&self.folder, 200)));
        } else {
            out.push_str(&format!("{} {} ({}): {kind}\n", shown(&self.name, 60), shown(&self.version, 40), shown(&self.id, 40)));
        }
        let mut rows: Vec<(&str, String)> = Vec::new();
        #[cfg(feature = "luau")]
        rows.extend(luau::rows(self));
        for scene in &self.scenes {
            rows.push(("scene", format!("{} ({}): {} layers, {} bytes", shown(&scene.id, 40), shown(&scene.name, 40), scene.layers, scene.bytes)));
        }
        rows.extend(self.notes.iter().map(|note| ("note", note.clone())));
        rows.extend(self.problems.iter().map(|problem| ("problem", problem.clone())));
        for (label, text) in rows {
            for (at, line) in text.lines().enumerate() {
                out.push_str(&format!("  {:<8} {line}\n", if at == 0 { label } else { "" }));
            }
        }
        match self.problems.len() {
            0 => out.push_str("ok\n"),
            1 => out.push_str("not ok: 1 problem\n"),
            many => out.push_str(&format!("not ok: {many} problems\n")),
        }
        out
    }

    /// The report as a program reads it.
    pub fn json(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|error| json!({ "ok": false, "problems": [error.to_string()] }))
    }
}

/// A line of what a plugin's folder or code said, made fit for a terminal.
fn say(text: &str) -> String {
    shown(text, 400)
}

/// Loads the folder `dir` and draws it once. `ask` is a function of its code to call once after the load. A fault of any kind is a line of `problems`; nothing here fails any other way.
pub fn check_folder(dir: &Path, ask: Option<&Ask>) -> Report {
    let mut report = Report { folder: dir.display().to_string(), asked: ask.cloned(), ..Report::default() };
    look(dir, ask, &mut report);
    report.ok = report.problems.is_empty();
    report
}

fn look(dir: &Path, ask: Option<&Ask>, report: &mut Report) {
    let real = match std::fs::canonicalize(dir) {
        Ok(real) => real,
        Err(error) => return report.fail(format!("the folder cannot be opened: {}", crate::io_words::why_at(dir, &error))),
    };
    if !real.is_dir() {
        return report.fail("that is not a folder: a plugin is a folder with a plugin.toml in it");
    }
    let manifest = match validate_staged_plugin(&real, None, MAX_TOTAL_BYTES, MAX_SINGLE_FILE_BYTES) {
        Ok(manifest) => manifest,
        Err(why) => {
            // A line number is the manifest's unless the words already say which file it is.
            let why = say(&why);
            return report.fail(if why.starts_with("line ") && !why.contains("plugin.toml") { format!("plugin.toml, {why}") } else { why });
        }
    };
    report.id = manifest.id.clone();
    report.name = manifest.name.clone();
    report.version = manifest.version.clone();
    report.kind = if manifest.is_luau() {
        "luau"
    } else if manifest.is_data_only() {
        "scenes"
    } else {
        "process"
    };
    turn_on(&manifest, &real, report);
    scenes(&manifest, &real, report);
    if manifest.is_luau() {
        run_code(&manifest, &real, ask, report);
        return;
    }
    if let Some(ask) = ask {
        let own = if report.kind == "process" { "a program" } else { "only scenes" };
        report.fail(format!("`{}` cannot be called: only a plugin of kind `luau` has code of its own to call, and this one is {own}", say(&ask.function)));
    }
    if report.kind == "process" {
        report.notes.push("its program is not started by a check: `cursio plugin enable` turns it on and `cursio plugin doctor` says how it stands".to_string());
    }
}

/// What the turn-on would say to this Cursio (`needs::turn_on_refusal`). A manifest that names a newer Cursio than this one is no fault of the plugin (it is written for the next build), so that is a
/// note and the rest of the check goes on; any other refusal, a bad SDK stamp, is a problem.
fn turn_on(manifest: &PluginManifest, dir: &Path, report: &mut Report) {
    use crate::plugin_host::needs;
    let Some(refusal) = needs::turn_on_refusal(manifest, dir, needs::RUNNING) else { return };
    let for_a_newer = manifest.engines.cursio.as_deref().is_some_and(|named| crate::update_version::is_newer(needs::RUNNING, named));
    if for_a_newer {
        report.notes.push(format!("{}; the rest of this check goes on all the same", say(&refusal)));
    } else {
        report.fail(say(&refusal));
    }
}

/// The scenes of the manifest, read as the window reads them: each whole, or left out with its reason, which is a problem here.
fn scenes(manifest: &PluginManifest, dir: &Path, report: &mut Report) {
    if manifest.backgrounds.is_empty() {
        return;
    }
    let found = crate::plugin_scenes::read_pack(manifest, dir);
    for scene in found.scenes {
        report.scenes.push(Scene { bytes: scene.layers.iter().map(|layer| layer.bytes).sum(), layers: scene.layers.len(), id: scene.id, name: scene.name });
    }
    for skipped in found.skipped {
        report.fail(format!("scene `{}` is left out: {}", say(&skipped.scene), say(&skipped.why)));
    }
}

#[cfg(feature = "luau")]
fn run_code(manifest: &PluginManifest, dir: &Path, ask: Option<&Ask>, report: &mut Report) {
    luau::run(manifest, dir, ask, report);
}

/// The session server's build has no engine for Luau (it is C++ and the server is built for other systems), so a plugin of kind `luau` can be read there and not run.
#[cfg(not(feature = "luau"))]
fn run_code(_manifest: &PluginManifest, _dir: &Path, _ask: Option<&Ask>, report: &mut Report) {
    report.fail("this build of Cursio has no engine for Luau code (the session server is built without it): check the plugin with the app's build");
}

#[cfg(test)]
mod tests;
#[cfg(all(test, feature = "luau"))]
mod luau_tests;
#[cfg(all(test, feature = "luau"))]
mod example_tests;
#[cfg(all(test, feature = "luau"))]
mod blocks_example_tests;
#[cfg(test)]
mod shipped_tests;
#[cfg(test)]
mod scenes_tests;
#[cfg(test)]
mod claude_set_tests;
