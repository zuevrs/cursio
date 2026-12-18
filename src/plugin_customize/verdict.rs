//! What a copy comes to, as it stands against the plugin that it was made from, and so what may be done with it before the person has turned it on.
//!
//! The look is by data alone: the manifests are read, the folder is looked over as an install looks over one, the scenes are read as the window reads them, and the pictures are compared. No program
//! is started and no code is run, so a copy that an agent has just written is judged without anything of it being let loose. A change that only moves what the window reads as data (the scenes
//! and the words of the manifest) is `Visual`: the window may show it beside the original before anything is turned on. A change to the code, to what the plugin puts in the window or runs, or to
//! the access that it asks for is `Review`: nothing is shown of it, and the review that turns a plugin on stays the only way to run it. What is no plugin is `Broken`.

use crate::plugin_host::{self, DiscoveredPlugin};
use crate::plugin_install::{MAX_SINGLE_FILE_BYTES, MAX_TOTAL_BYTES, validate_staged_plugin};
use crate::plugin_proto::{MAX_PICTURE_BYTES, PluginManifest};
use std::fs;
use std::path::{Component, Path};

/// Why a copy waits for the review.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Because {
    /// The files that run (the Luau code, or the program and its scripts) are not the original's.
    Code,
    /// It asks for words of access that the original did not.
    Access(Vec<String>),
    /// It puts something else in the window or runs something else (commands, panels, settings, tools, the program it names), or asks for less.
    Declares,
    /// There is nothing to set it against: the original is gone, or does not read.
    NoOriginal,
}

/// What a copy comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// It is the original but for its id and name: nothing has been changed yet.
    Same,
    /// Only what the window reads as data changed. `scenes` are the ids of the scenes that are new or look otherwise; there may be none (the words of the manifest alone, or a scene taken away).
    Visual { scenes: Vec<String> },
    /// Code or access changed: it is looked at by the review that turns a plugin on, and by nothing before.
    Review(Vec<Because>),
    /// It is no plugin as it stands, and why.
    Broken(Vec<String>),
}

impl Verdict {
    /// Whether the window may show the copy beside the original before it is turned on: its look changed, by data alone, and there is a scene to show.
    pub(crate) fn offers_preview(&self) -> bool {
        matches!(self, Verdict::Visual { scenes } if !scenes.is_empty())
    }
}

/// `manifest` with what a change of look may move cleared, so that two of them are equal exactly where nothing else differs.
fn apart_from_look(manifest: &PluginManifest) -> PluginManifest {
    PluginManifest {
        id: String::new(),
        name: String::new(),
        description: String::new(),
        version: String::new(),
        backgrounds: Vec::new(),
        capabilities: Vec::new(),
        declares_said: false,
        ..manifest.clone()
    }
}

/// Whether two pictures hold the same bytes: both are plain files of the same size, no bigger than a picture of a scene may be, and the same to the last byte. Anything that cannot be read is not the same.
fn same_bytes(a: &Path, b: &Path) -> bool {
    let (Ok(a_meta), Ok(b_meta)) = (fs::metadata(a), fs::metadata(b)) else { return false };
    if !a_meta.is_file() || !b_meta.is_file() || a_meta.len() != b_meta.len() || a_meta.len() > MAX_PICTURE_BYTES {
        return false;
    }
    matches!((fs::read(a), fs::read(b)), (Ok(left), Ok(right)) if left == right)
}

/// Whether the picture that a scene names (a path below the plugin's folder) is the same file in both folders.
fn same_picture(original: &Path, copy: &Path, picture: &str) -> bool {
    let rel = Path::new(picture);
    rel.components().all(|part| matches!(part, Component::Normal(_))) && same_bytes(&original.join(rel), &copy.join(rel))
}

/// The ids of the scenes of `copy` that are new, or are drawn by other words or other pictures than the scene of the same id in `original`.
fn changed_scenes(original: &PluginManifest, original_dir: &Path, copy: &PluginManifest, copy_dir: &Path) -> Vec<String> {
    copy.backgrounds
        .iter()
        .filter(|scene| match original.backgrounds.iter().find(|old| old.id == scene.id) {
            None => true,
            Some(old) => old != *scene || scene.layers.iter().any(|layer| !layer.picture.is_empty() && !same_picture(original_dir, copy_dir, &layer.picture)),
        })
        .map(|scene| scene.id.clone())
        .collect()
}

/// What a theme that was added from a file comes to. There is no original to set it against: a theme file is a look and nothing else, so the copy is `Visual` with all its scenes for as long as it
/// is still only that (a plugin that reads, whose scenes the window reads whole, with no code, no program and no word of access but `places`); anything else that it has become since (an agent
/// added code to it) waits for the review like any change of code.
pub(crate) fn judge_imported(copy_id: &str, copy_dir: &Path) -> Verdict {
    let copy: DiscoveredPlugin = plugin_host::discover_one(copy_id, copy_dir);
    let manifest = match &copy.manifest {
        Ok(manifest) => manifest,
        Err(why) => return Verdict::Broken(vec![why.clone()]),
    };
    if let Err(why) = validate_staged_plugin(copy_dir, Some(copy_id), MAX_TOTAL_BYTES, MAX_SINGLE_FILE_BYTES) {
        return Verdict::Broken(vec![why]);
    }
    let found = crate::plugin_scenes::read_pack(manifest, copy_dir);
    if !found.skipped.is_empty() {
        return Verdict::Broken(found.skipped.iter().map(|left| format!("scene {}: {}", left.scene, left.why)).collect());
    }
    if manifest.is_luau() || !manifest.is_data_only() {
        return Verdict::Review(vec![Because::Code]);
    }
    if manifest.capabilities.iter().any(|word| word != crate::plugin_host::places::PERMISSION) || !manifest.unknown.is_empty() {
        return Verdict::Review(vec![Because::Declares]);
    }
    Verdict::Visual { scenes: found.scenes.iter().map(|scene| scene.id.clone()).collect() }
}

/// What the copy in `copy_dir` (the plugin `copy_id`) comes to against `original`, the id and the folder of the plugin that it was made from (none where that is gone).
pub(crate) fn judge(original: Option<(&str, &Path)>, copy_id: &str, copy_dir: &Path) -> Verdict {
    let copy: DiscoveredPlugin = plugin_host::discover_one(copy_id, copy_dir);
    let manifest = match &copy.manifest {
        Ok(manifest) => manifest,
        Err(why) => return Verdict::Broken(vec![why.clone()]),
    };
    if let Err(why) = validate_staged_plugin(copy_dir, Some(copy_id), MAX_TOTAL_BYTES, MAX_SINGLE_FILE_BYTES) {
        return Verdict::Broken(vec![why]);
    }
    let found = crate::plugin_scenes::read_pack(manifest, copy_dir);
    if !found.skipped.is_empty() {
        return Verdict::Broken(found.skipped.iter().map(|left| format!("scene {}: {}", left.scene, left.why)).collect());
    }
    let Some((original_id, original_dir)) = original else { return Verdict::Review(vec![Because::NoOriginal]) };
    let before = plugin_host::discover_one(original_id, original_dir);
    let Ok(was) = &before.manifest else { return Verdict::Review(vec![Because::NoOriginal]) };

    let mut because = Vec::new();
    if before.run_sha256 != copy.run_sha256 {
        because.push(Because::Code);
    }
    let added: Vec<String> = manifest.capabilities.iter().filter(|word| !was.capabilities.contains(word)).cloned().collect();
    let dropped = was.capabilities.iter().any(|word| !manifest.capabilities.contains(word));
    if !added.is_empty() {
        because.push(Because::Access(added));
    }
    if apart_from_look(was) != apart_from_look(manifest) || (dropped && !because.iter().any(|reason| matches!(reason, Because::Access(_)))) {
        because.push(Because::Declares);
    }
    if !because.is_empty() {
        return Verdict::Review(because);
    }
    let scenes = changed_scenes(was, original_dir, manifest, copy_dir);
    let taken_away = was.backgrounds.iter().any(|old| !manifest.backgrounds.iter().any(|scene| scene.id == old.id));
    if scenes.is_empty() && !taken_away && was.description == manifest.description && was.version == manifest.version {
        return Verdict::Same;
    }
    Verdict::Visual { scenes }
}
