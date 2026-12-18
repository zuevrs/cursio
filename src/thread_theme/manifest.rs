//! The `plugin.toml` of a plugin that is a theme and nothing else.
//!
//! It is written from the checked scenes and settings and from nothing else of the file, in a fixed shape, so that what a theme file says can never reach a manifest in a key of its own:
//! the plugin has no `run`, no `kind`, no commands, and the one word of access that it asks is `places`, which is what lets the window read the scenes of a folder at all.

use super::file::array_of_tables;
use crate::plugin_proto::{BACKGROUNDS_SINCE, PluginBackgroundSpec, PluginSettingSpec};
use crate::plugin_scaffold::toml_basic;

/// What the list of plugins says of a theme that came from a file.
const DESCRIPTION: &str = "A Thread theme that was added from a file. It holds pictures and scene settings only, and no code.";

/// The text of the manifest of the theme `name`, to be put in the folder `id`.
pub(super) fn render(id: &str, name: &str, scenes: &[PluginBackgroundSpec], settings: &[PluginSettingSpec]) -> Result<String, String> {
    // The id stands between quotes as it is, so it must be one that cannot bend the line.
    if !crate::plugin_host::is_valid_plugin_id(id) {
        return Err(format!("`{id}` is not a plugin id"));
    }
    let mut out = format!(
        "id = \"{id}\"\nname = \"{}\"\nversion = \"1.0.0\"\ndescription = \"{}\"\ncapabilities = [\"places\"]\n\n[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n",
        toml_basic(name),
        toml_basic(DESCRIPTION)
    );
    for part in [array_of_tables("settings", settings)?, array_of_tables("backgrounds", scenes)?] {
        if !part.is_empty() {
            out.push('\n');
            out.push_str(&part);
        }
    }
    Ok(out)
}
