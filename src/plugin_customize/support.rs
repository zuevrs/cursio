//! Tests only: the places of a computer made in a folder of the test's own, and the plugins to put in them.

use super::Places;
use crate::plugin_proto::{BACKGROUNDS_SINCE, LUAU_SINCE};
use crate::testkit::picture_heads;
use crate::testkit::scratch::Scratch;
use std::fs;
use std::path::{Path, PathBuf};

/// A computer's places in one folder that goes away with the test.
pub(super) struct Home {
    _folder: Scratch,
    pub places: Places,
}

impl Home {
    /// The folder that holds all of it (the plugins' folder and the data folder are inside).
    pub(super) fn root(&self) -> &Path {
        self.places.plugins_dir.parent().expect("the folder of the plugins has a parent")
    }
}

/// The places of a computer with no plugin, no approval and no settings file.
pub(super) fn home(name: &str) -> Home {
    let folder = Scratch::new(name);
    folder.create();
    let places = Places { plugins_dir: folder.join("plugins"), data_dir: folder.join("data"), config_file: Some(folder.join("config.toml")), included: None };
    fs::create_dir_all(&places.plugins_dir).expect("the folder of the plugins");
    fs::create_dir_all(places.data_dir.join("plugins")).expect("the folder of the data");
    Home { _folder: folder, places }
}

/// What a plugin of the tests is made of.
pub(super) enum Kind {
    /// Luau code, `init.luau`, and scenes.
    Luau(&'static str),
    /// Scenes and words only.
    Scenes,
}

/// A plugin called `id` in the folder `plugins`: its manifest, with a scene for each `(scene id, picture)` that it is given, the code if it has some, and a picture file for each scene. Returns its folder.
pub(super) fn plugin(plugins: &Path, id: &str, kind: Kind, scenes: &[(&str, &str)]) -> PathBuf {
    let dir = plugins.join(id);
    fs::create_dir_all(&dir).expect("the plugin's folder");
    let engine = if matches!(kind, Kind::Luau(_)) { LUAU_SINCE } else { BACKGROUNDS_SINCE };
    let mut text = format!("id = \"{id}\"\nname = \"Demo\"\nversion = \"0.1.0\"\ndescription = \"A demo\"\n");
    if matches!(kind, Kind::Luau(_)) {
        text.push_str("kind = \"luau\"\n");
    }
    text.push_str(&format!("capabilities = [\"places\"]\n\n[engines]\ncursio = \"{engine}\"\n"));
    for (scene, picture) in scenes {
        text.push_str(&format!("\n[[backgrounds]]\nid = \"{scene}\"\nname = \"{scene}\"\n[[backgrounds.layers]]\npicture = \"{picture}\"\ndepth = 0\n"));
        let file = dir.join(picture);
        fs::create_dir_all(file.parent().expect("a picture has a folder")).expect("the folder of the picture");
        fs::write(&file, picture_heads::png(160, 100)).expect("the picture");
    }
    fs::write(dir.join("plugin.toml"), text).expect("the manifest");
    if let Kind::Luau(code) = kind {
        fs::write(dir.join("init.luau"), code).expect("the code");
    }
    dir
}

/// Every file under `dir` with its bytes, by path: what a test sets against what it was before to see that nothing was changed.
pub(super) fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let mut entries: Vec<_> = fs::read_dir(dir).expect("the folder").flatten().collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).expect("what the entry is");
            if meta.is_dir() {
                walk(root, &path, out);
            } else if meta.is_file() {
                out.push((path.strip_prefix(root).expect("below the root").display().to_string(), fs::read(&path).expect("the file")));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out
}
