//! The scenes that plugins give for the background of an empty Thread (b2695, b2697, b2698): what a scene IS, and the key it is chosen by in `thread_background`.
//!
//! A scene is DATA ONLY: layers of pictures from the back to the front, each with a depth, how far the layers follow the pointer, and what the scene does when the window asks for less
//! motion. A plugin never computes its own animation and no program of a plugin runs for a scene: the window draws the layers itself (`chat_ui::backdrops`) from what its own plugin
//! folder holds, so a window that shows another Computer wears the scenes of THIS computer's plugins, and nothing of the other machine's folder is read or sent.
//!
//! The server of a computer with no window has the data types (the manifest's `[[backgrounds]]` is read and checked by every build) and no use for the rest.

use crate::plugin_host::is_valid_plugin_id;
use serde::{Deserialize, Serialize};

/// What a scene does when the window asks for less motion (the system's setting, and a scripted run): `still` draws the picture with its layers at rest, as the pictures of Cursio's own
/// backgrounds do, and `off` draws nothing, as the field of letters does. A scene that says nothing is `still`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReducedMotion {
    #[default]
    Still,
    Off,
}

/// A scene that a plugin gives: everything the window needs to draw it, and nothing that runs. At first it is what the list of backgrounds needs, who gives it and what it is called; the layers of
/// its pictures, the shift that follows the pointer and what it does for reduced motion come with the reading of the plugin's folder (b2698).
#[derive(Clone, Debug, PartialEq)]
pub struct SceneData {
    /// The plugin's id, and the scene's own id inside it: together they are the key (`key`).
    pub plugin: String,
    pub id: String,
    /// What the row of Settings calls it: the plugin's own words, shown as they are.
    pub name: String,
}

impl SceneData {
    /// The key the scene is chosen by: `thread_background = "plugin-id/scene-id"`.
    pub fn key(&self) -> String {
        key_of(&self.plugin, &self.id)
    }

    /// What the window knows of the scene, as one line for the dump that scripts read (`SettingsView::describe`): the key and the name.
    pub fn dump_line(&self) -> String {
        format!("{} \"{}\"", self.key(), self.name)
    }

    /// A scene as the window holds one once a plugin has given it, for the tests of what is made of the data.
    #[cfg(test)]
    pub fn sample(plugin: &str, id: &str, name: &str) -> SceneData {
        SceneData { plugin: plugin.to_string(), id: id.to_string(), name: name.to_string() }
    }
}

/// Whether `id` is a plain id for a scene: the same as a plugin's (`[a-z0-9][a-z0-9_-]{0,39}`), so that a key is one word of the file and a path of nothing.
pub fn is_valid_scene_id(id: &str) -> bool {
    is_valid_plugin_id(id)
}

/// The key of a scene in the setting `thread_background`: the plugin's id and the scene's, one `/` between them (`forest/dawn`).
pub fn key_of(plugin: &str, scene: &str) -> String {
    format!("{plugin}/{scene}")
}

/// The plugin and the scene that a key names, when it is written as a key is: an id on each side of one `/`. Whether that plugin is there, is on, or has such a scene is not asked here: a
/// key is read as it stands, and looked for when the Thread is drawn, so that turning a plugin off does not lose the person's choice.
pub fn parse_key(key: &str) -> Option<(&str, &str)> {
    let (plugin, scene) = key.split_once('/')?;
    (is_valid_plugin_id(plugin) && is_valid_scene_id(scene)).then_some((plugin, scene))
}
