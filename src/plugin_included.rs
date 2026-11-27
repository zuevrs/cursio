//! The plugins that come with the app: a folder inside the app that holds them (`Contents/Resources/plugins` of the bundle), read as a second place for plugins after the person's own folder,
//! and never written to.
//!
//! What sets such a plugin apart from one that a person put in their own folder: it is on until the file says otherwise (`[plugins] disabled` is where a person who turned it off keeps that, and
//! `enabled` stays for the plugins that are not the app's); it needs no approval of its own, because the app that carries it is what the person installed and it is Luau code, which starts no program
//! (`ApprovalStore::load` makes one record for each from what the folder holds now, so code that was changed after the app was made is code that nobody vouched for); and it cannot be removed,
//! because the folder is not the person's to take things out of. In every other way it is a plugin as any: the page lists it and says what it declares, it is turned off and on, and it keeps its own
//! settings. A folder of the person's with the same name wins, and then none of this is true of it.
//!
//! `CURSIO_SHIPPED_PLUGINS_DIR` names another folder in place of the app's own, so that a script or a test can give the program one; empty is no name.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::config::Config;
use crate::plugin_host::{ApprovalRecord, DiscoveredPlugin, discover_plugins, is_valid_plugin_id};

/// The variable that names another folder in place of the app's own.
pub const DIR_VAR: &str = "CURSIO_SHIPPED_PLUGINS_DIR";

/// What the record of a plugin that comes with the app says it was approved by.
const VIA: &str = "included";

/// The folder of the plugins that come with this program, when it has one: the folder that `CURSIO_SHIPPED_PLUGINS_DIR` names, else `Resources/plugins` of the bundle that holds the running
/// program. Read once: the environment and the program do not change while it runs.
pub fn dir() -> Option<PathBuf> {
    static HERE: OnceLock<Option<PathBuf>> = OnceLock::new();
    HERE.get_or_init(|| folder_for(std::env::var_os(DIR_VAR), std::env::current_exe().ok())).clone()
}

/// `dir` for a variable and a program that are given. A variable that names a folder that is not there leaves the program with no folder of the app's, which is how a script says that it wants none.
pub(crate) fn folder_for(var: Option<OsString>, program: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(named) = var.filter(|named| !named.is_empty()) {
        let named = PathBuf::from(named);
        return named.is_dir().then_some(named);
    }
    // The program is `Cursio.app/Contents/MacOS/cursio`, or a link to it that a person put on their PATH.
    let program = program?;
    let program = std::fs::canonicalize(&program).unwrap_or(program);
    let beside = program.parent()?.parent()?.join("Resources").join("plugins");
    beside.is_dir().then_some(beside)
}

/// Whether `folder` is a folder of the app's own.
pub fn holds(folder: &Path) -> bool {
    dir().is_some_and(|root| folder.starts_with(root))
}

/// The two places that plugins are looked for: the person's own folder, and the app's after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roots {
    pub own: PathBuf,
    pub included: Option<PathBuf>,
}

impl Roots {
    /// The person's folder at `own`, and the app's where this program has one.
    pub fn of(own: &Path) -> Roots {
        Roots { own: own.to_path_buf(), included: dir() }
    }

    /// This computer's own folder, and the app's.
    pub fn here() -> Roots {
        Roots::of(&crate::config::plugins_dir())
    }

    /// The folder of the plugin called `id`: the person's where they have one, else the app's where it has one, else the person's (where the plugin is not).
    pub fn folder(&self, id: &str) -> PathBuf {
        let own = self.own.join(id);
        match &self.included {
            Some(root) if is_valid_plugin_id(id) && !own.exists() && root.join(id).is_dir() => root.join(id),
            _ => own,
        }
    }

    /// Every folder of both places read as `discover_plugins` reads one, in the order of their ids. Where both have a folder of a name it is the person's.
    pub fn discover(&self) -> Vec<DiscoveredPlugin> {
        let mut found = discover_plugins(&self.own);
        let Some(root) = &self.included else { return found };
        let taken: Vec<String> = found.iter().map(|plugin| plugin.id.clone()).collect();
        found.extend(discover_plugins(root).into_iter().filter(|plugin| !taken.contains(&plugin.id)));
        found.sort_by(|a, b| a.id.cmp(&b.id));
        found
    }

    /// Whether the plugin called `id` is the app's: the app has a folder of that name and the person has none.
    pub fn is_included(&self, id: &str) -> bool {
        is_valid_plugin_id(id)
            && self.included.as_ref().is_some_and(|root| root.join(id).join("plugin.toml").is_file())
            && !self.own.join(id).exists()
    }

    /// Why the plugin called `id` cannot be removed, when it cannot: its folder is the app's, which is not the person's to take things out of.
    pub fn removal_refusal(&self, id: &str) -> Option<String> {
        self.is_included(id).then(|| format!("plugin `{id}` comes with Cursio and cannot be removed: turn it off instead"))
    }

    /// The ids of the plugins that are on for a person whose file says nothing of them: the app's Luau code that the person has no folder of the same name for.
    pub fn on_by_default(&self) -> Vec<String> {
        let Some(root) = &self.included else { return Vec::new() };
        luau_plugins(root).into_iter().map(|plugin| plugin.id).filter(|id| !self.own.join(id).exists()).collect()
    }
}

/// The valid plugins of Luau code in the app's folder: the only kind that comes on by itself and with no approval, because none of them starts a program.
fn luau_plugins(root: &Path) -> Vec<DiscoveredPlugin> {
    discover_plugins(root).into_iter().filter(|plugin| plugin.manifest.as_ref().is_ok_and(|manifest| manifest.is_luau())).collect()
}

/// One approval for each plugin of Luau code in the app's folder, made from the folder as it is now: the hash of its manifest and the digest of its code, which is what `is_approved` asks of a record.
pub fn records(root: &Path) -> BTreeMap<String, ApprovalRecord> {
    luau_plugins(root)
        .into_iter()
        .filter_map(|plugin| {
            let record = ApprovalRecord { sha256: plugin.manifest_sha256?, run_sha256: plugin.run_sha256, approved_at: 0, via: VIA.to_string() };
            Some((plugin.id, record))
        })
        .collect()
}

/// The ids that are on, in the order that they are first named: what `[plugins] enabled` names and the plugins that are on by themselves (`by_default`), less every id that `[plugins] disabled`
/// names. An id that is in both lists is off: the person's no is the more careful word.
pub fn on_ids(enabled: &[String], disabled: &[String], by_default: &[String]) -> Vec<String> {
    let mut on: Vec<String> = Vec::new();
    for id in enabled.iter().chain(by_default) {
        if !disabled.contains(id) && !on.contains(id) {
            on.push(id.clone());
        }
    }
    on
}

/// The ids that this computer's file turns on, with the app's plugins that it does not turn off.
pub fn on(config: &Config, roots: &Roots) -> Vec<String> {
    on_ids(&config.plugins.enabled, &config.plugins.disabled, &roots.on_by_default())
}

#[cfg(test)]
#[path = "plugin_included_tests.rs"]
mod tests;
