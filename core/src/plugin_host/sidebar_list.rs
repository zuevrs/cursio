//! A plugin's own list of Threads at the side of the window: what `[[sidebar_lists]]` of `plugin.toml` says, the word that a plugin must declare for it, and the choice of the person that puts it there.
//!
//! This is a surface of its own, with its own table, its own word (`sidebar.list`, which Cursio keeps: `needs::ENFORCED_WORDS`) and its own contract number (`API`), and it is not the Board's
//! (`board_sections`). A plugin that registers a list has not changed the window: the list at the side is the window's own until a person chooses the plugin's (Settings, the plugin's card, or
//! `[plugin.ID] sidebar_list = "LIST"` in the file), and it is the window's own again, at once, whenever the plugin's list cannot be drawn (`workspace/plugin_list.rs`). Nothing turns it on.
//!
//! The function that answers a list is named from its id (`function_of`: the list `waiting-first` is `sidebar_waiting_first`), is given a bounded picture of the Threads (`workspace/plugin_list/snapshot.rs`:
//! no transcript, no path, no command line) and gives back a document of groups and rows that name the Threads by the ids it was given (`workspace/plugin_list/document.rs`). What a row does when it is
//! pressed, what the keys do, what the search at the foot finds and what the foot, the head and the recovery strip are, is the window's and never the plugin's.

use serde::{Deserialize, Serialize};

use super::registration::{self, Entry, Surface};
use super::*;

/// The word of `capabilities` that gives a plugin the list at the side. Cursio keeps it: a plugin that did not declare it has no list, whatever else its manifest says.
pub const PERMISSION: &str = "sidebar.list";

/// The first Cursio that reads `[[sidebar_lists]]`.
pub const SINCE: &str = "0.1.0-alpha.15";

/// The contract of the list that this Cursio speaks.
pub const API: u32 = 1;

/// The most lists that one plugin may register.
pub const MOST: usize = 4;

/// The key of `[plugin.ID]` that holds the list that the person chose of this plugin: the id of one of its lists, and nothing (or an empty text) for none.
pub const CHOICE_KEY: &str = "sidebar_list";

/// The key of `[plugin.ID]` that says that the person put this plugin into the plugin lists as an add-on: `true`. Nothing, `false` and anything that is not `true` is no choice. Settings writes it on the
/// plugin's card (`Pick::SidebarAddOn`) and the plugin cannot.
pub const ADD_ON_KEY: &str = "sidebar_add_on";

/// The room that a list may leave in each of its rows for other plugins (`slots`): a small icon at the end of the title's line, and a line in the menu of the row.
pub const SLOT_ICON: &str = "icon";
pub const SLOT_MENU: &str = "menu";

/// The words that `slots` may hold.
pub const SLOTS: [&str; 2] = [SLOT_ICON, SLOT_MENU];

/// The most icons that a row wears for add-ons: the row is one line, which the title, the pin and the badge share.
pub const MOST_ICONS: usize = 3;

/// The most lines that add-ons put in the menu of a row.
pub const MOST_MENU_LINES: usize = 4;

pub const SURFACE: Surface = Surface { table: "sidebar_lists", permission: PERMISSION, since: SINCE, api: API, most: MOST, noun: "list", prefix: "sidebar" };

/// One list that a plugin registers, declared in `[[sidebar_lists]]` of `plugin.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spec {
    /// A plain word (`waiting-first`): the list's name for the window, the file and the code.
    pub id: String,
    /// What the person reads in Settings.
    pub title: String,
    /// The sentence under the title in Settings: what the list does.
    #[serde(default)]
    pub description: String,
    /// The contract that the list is written for (`API`). It must be said: a list that does not name one cannot say which Cursio it was written for.
    #[serde(default)]
    pub api: u32,
    /// The room that the list leaves in each row for other plugins (`SLOTS`): `icon`, `menu` or both. A list that names none is given nothing, whoever a person puts into the lists.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slots: Vec<String>,
}

impl Spec {
    /// Whether the list leaves the room `room` (`SLOT_ICON`, `SLOT_MENU`) in its rows.
    pub fn has_slot(&self, room: &str) -> bool {
        self.slots.iter().any(|slot| slot == room)
    }
}

/// What `[[sidebar_lists]]` of `manifest` is asked (`registration::check`), and of each list that its `slots` name only the rooms there are, each once.
pub fn check(manifest: &PluginManifest, raw: &str) -> Result<(), String> {
    let entries: Vec<Entry<'_>> = manifest.sidebar_lists.iter().map(|spec| Entry { id: &spec.id, title: &spec.title, api: spec.api }).collect();
    registration::check(&SURFACE, manifest, raw, &entries)?;
    for spec in &manifest.sidebar_lists {
        let line = line_of(raw, &format!("\"{}\"", spec.id));
        let mut seen: Vec<&str> = Vec::new();
        for room in &spec.slots {
            if !SLOTS.contains(&room.as_str()) {
                return Err(format!("line {line}: list `{}` leaves room for `{}`, which is not one (the rooms are `{SLOT_ICON}` and `{SLOT_MENU}`)", spec.id, shown(room, 20)));
            }
            if seen.contains(&room.as_str()) {
                return Err(format!("line {line}: list `{}` names the room `{room}` twice", spec.id));
            }
            seen.push(room);
        }
    }
    Ok(())
}

/// The name of the function of the plugin's code that answers the list `id`.
pub fn function_of(id: &str) -> String {
    registration::function_of(&SURFACE, id)
}

/// Whether the plugin declares the word that gives it a list.
pub fn declares(manifest: &PluginManifest) -> bool {
    registration::declares(&SURFACE, manifest)
}

/// Whether `manifest` is a plugin that may be asked for its list `id`: Luau code that declares the word and registers the list.
pub fn allows(manifest: &PluginManifest, id: &str) -> bool {
    let ids: Vec<&str> = manifest.sidebar_lists.iter().map(|spec| spec.id.as_str()).collect();
    registration::allows(&SURFACE, manifest, &ids, id)
}

/// The lists of a plugin as a window may offer them: none unless the plugin declares the word and is Luau code (a manifest that did not is refused by `check`, so this is what a plugin that was
/// read by an older check would give).
pub fn offered(manifest: &PluginManifest) -> Vec<Spec> {
    if manifest.is_luau() && declares(manifest) { manifest.sidebar_lists.clone() } else { Vec::new() }
}

/// The line of the turn-on that says which list a plugin may put at the side, or none where it has no list: `Thread list: Waiting first`. It is what the person is turning on, said before they do; the
/// list is still theirs to choose after it.
pub fn line(manifest: &PluginManifest) -> Option<String> {
    let lists = offered(manifest);
    (!lists.is_empty()).then(|| {
        let titles: Vec<String> = lists.iter().map(|list| shown(&list.title, registration::TITLE_LETTERS)).collect();
        format!("Thread list: {}", titles.join(", "))
    })
}

/// A list that a person chose: the plugin and the id of its list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    pub plugin: String,
    pub list: String,
}

/// The lists that the file chose, in the order of the plugins' ids: a plugin's table `[plugin.ID]` says `sidebar_list = "LIST"`. Only one list can stand at the side, so a window uses the first and Settings
/// says that the others are not used; a table that says something that is not a plain id (or nothing, or an empty text) chooses nothing.
pub fn chosen(config: &crate::config::Config) -> Vec<Chosen> {
    config
        .plugin
        .iter()
        .filter_map(|(plugin, entry)| {
            let list = entry.settings.get(CHOICE_KEY)?.as_str()?.trim();
            registration::is_plain_id(list).then(|| Chosen { plugin: plugin.clone(), list: list.to_string() })
        })
        .collect()
}

/// The plugins that the file put into the plugin lists as add-ons, in the order of the plugins' ids: a plugin's table `[plugin.ID]` says `sidebar_add_on = true`. Anything else (`false`, a word, no key) is no
/// choice. What an add-on fills is read from the places that it put things in (`workspace/plugin_list_slots.rs`): nothing of it runs for the list.
pub fn add_ons(config: &crate::config::Config) -> Vec<String> {
    config.plugin.iter().filter(|(_, entry)| entry.settings.get(ADD_ON_KEY).and_then(serde_json::Value::as_bool) == Some(true)).map(|(plugin, _)| plugin.clone()).collect()
}

#[cfg(test)]
#[path = "sidebar_slots_tests.rs"]
mod slots_tests;
