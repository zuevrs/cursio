//! A plugin's own named sections of the Board: what `[[board_sections]]` of `plugin.toml` says, the word that a plugin must declare for it, and the choice of the person that shows them.
//!
//! This is a surface of its own, with its own table, its own word (`board.sections`, which Cursio keeps: `needs::ENFORCED_WORDS`) and its own contract number (`API`), and it is not the list's at the side
//! (`sidebar_list`): a plugin may have either, or both, and the person chooses each. A section is ADDED beside the Board's own and never takes the place of one or hides one; it is drawn from a document of
//! rows that name Threads by the ids that the window gave (`plugin_list/document.rs`, the same bounded form as the list's), by the window's own controls, and only while the Board is open and the person
//! chose it (Settings, the plugin's card, or `[plugin.ID] board_sections = ["SECTION"]` in the file). A section whose code fails is left out with a quiet line that says so, and the Board is what it was.
//!
//! The function that answers a section is named from its id (`function_of`: the section `waiting` is `board_waiting`).

use serde::{Deserialize, Serialize};

use super::registration::{self, Entry, Surface};
use super::*;

/// The word of `capabilities` that gives a plugin sections of the Board. Cursio keeps it: a plugin that did not declare it has none, whatever else its manifest says.
pub const PERMISSION: &str = "board.sections";

/// The first Cursio that reads `[[board_sections]]`.
pub const SINCE: &str = "0.1.0-alpha.15";

/// The contract of the section that this Cursio speaks.
pub const API: u32 = 1;

/// The most sections that one plugin may register.
pub const MOST: usize = 4;

/// The key of `[plugin.ID]` that holds the sections that the person chose to show: a list of ids of this plugin's sections.
pub const CHOICE_KEY: &str = "board_sections";

pub const SURFACE: Surface = Surface { table: "board_sections", permission: PERMISSION, since: SINCE, api: API, most: MOST, noun: "section", prefix: "board" };

/// One section that a plugin registers, declared in `[[board_sections]]` of `plugin.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spec {
    /// A plain word (`waiting`): the section's name for the window, the file and the code.
    pub id: String,
    /// The name of the section, drawn as the heading of it on the Board, and what the person reads in Settings.
    pub title: String,
    /// The sentence under the title in Settings: what the section shows.
    #[serde(default)]
    pub description: String,
    /// The contract that the section is written for (`API`). It must be said.
    #[serde(default)]
    pub api: u32,
}

/// What `[[board_sections]]` of `manifest` is asked (`registration::check`).
pub fn check(manifest: &PluginManifest, raw: &str) -> Result<(), String> {
    let entries: Vec<Entry<'_>> = manifest.board_sections.iter().map(|spec| Entry { id: &spec.id, title: &spec.title, api: spec.api }).collect();
    registration::check(&SURFACE, manifest, raw, &entries)
}

/// The name of the function of the plugin's code that answers the section `id`.
pub fn function_of(id: &str) -> String {
    registration::function_of(&SURFACE, id)
}

/// Whether the plugin declares the word that gives it sections.
pub fn declares(manifest: &PluginManifest) -> bool {
    registration::declares(&SURFACE, manifest)
}

/// Whether `manifest` is a plugin that may be asked for its section `id`: Luau code that declares the word and registers the section.
pub fn allows(manifest: &PluginManifest, id: &str) -> bool {
    let ids: Vec<&str> = manifest.board_sections.iter().map(|spec| spec.id.as_str()).collect();
    registration::allows(&SURFACE, manifest, &ids, id)
}

/// The sections of a plugin as a window may offer them: none unless the plugin declares the word and is Luau code.
pub fn offered(manifest: &PluginManifest) -> Vec<Spec> {
    if manifest.is_luau() && declares(manifest) { manifest.board_sections.clone() } else { Vec::new() }
}

/// The line of the turn-on that says which sections a plugin may add to the Board, or none where it has none: `Board: Waiting`. The person is told before they turn the plugin on; showing a section is a
/// choice that stands after it.
pub fn line(manifest: &PluginManifest) -> Option<String> {
    let sections = offered(manifest);
    (!sections.is_empty()).then(|| {
        let titles: Vec<String> = sections.iter().map(|section| shown(&section.title, registration::TITLE_LETTERS)).collect();
        format!("Board: {}", titles.join(", "))
    })
}

/// A section that a person chose: the plugin and the id of its section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    pub plugin: String,
    pub section: String,
}

/// The sections that the file chose to show, in the order of the plugins' ids and then of the file's own list: `[plugin.ID] board_sections = ["SECTION"]`. An entry that is not a plain id is no choice, and
/// an id that appears twice is one.
pub fn chosen(config: &crate::config::Config) -> Vec<Chosen> {
    let mut out: Vec<Chosen> = Vec::new();
    for (plugin, entry) in &config.plugin {
        let Some(words) = entry.settings.get(CHOICE_KEY).and_then(|value| value.as_array()) else { continue };
        for word in words.iter().filter_map(|word| word.as_str()).map(str::trim) {
            if registration::is_plain_id(word) && !out.iter().any(|have| have.plugin == *plugin && have.section == word) {
                out.push(Chosen { plugin: plugin.clone(), section: word.to_string() });
            }
        }
    }
    out
}

/// The ids to write for a plugin when its section `id` is turned `on` or off and `on_now` are the ones that are on: the sections that the plugin offers, in its own order, so that a name that it no
/// longer offers drops out of the file with the next press instead of staying there for ever.
pub fn toggled(offered: &[Spec], on_now: &[String], id: &str, on: bool) -> Vec<String> {
    offered.iter().filter(|spec| if spec.id == id { on } else { on_now.iter().any(|word| *word == spec.id) }).map(|spec| spec.id.clone()).collect()
}
