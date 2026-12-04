//! The plugin folders of the repository, as the tests of the plugins that come with the app read them: where they are, the list of the ones that the app carries, the manifest of
//! one, and what the bundle's script copies of one.

use crate::plugin_install::{MAX_SINGLE_FILE_BYTES, MAX_TOTAL_BYTES, validate_staged_plugin};
use crate::plugin_proto::PluginManifest;
use std::fs;
use std::path::{Path, PathBuf};

pub fn plugins() -> PathBuf {
    crate::testkit::tree::root().join("plugins")
}

/// The ids that `plugins/SHIPPED` names: one a line, and a line that begins with `#` is a note.
pub fn shipped() -> Vec<String> {
    let list = fs::read_to_string(plugins().join("SHIPPED")).expect("the list of the plugins that the app carries");
    list.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).map(str::to_string).collect()
}

pub fn manifest_of(dir: &Path) -> PluginManifest {
    validate_staged_plugin(dir, None, MAX_TOTAL_BYTES, MAX_SINGLE_FILE_BYTES).unwrap_or_else(|why| panic!("{}: {why}", dir.display()))
}

/// What the bundle's script copies of a folder: its manifest, its Luau files (not the ones under `tools`, which holds the scripts that make the pictures) and the files of `img`
/// that do not begin with a dot.
pub fn bundled(from: &Path, to: &Path) {
    fn copy(from: &Path, to: &Path, keep: &dyn Fn(&Path) -> bool) {
        fs::create_dir_all(to).expect("the folder");
        for entry in fs::read_dir(from).expect("the folder to copy").flatten() {
            let path = entry.path();
            if path.is_dir() {
                copy(&path, &to.join(entry.file_name()), keep);
            } else if keep(&path) {
                fs::copy(&path, to.join(entry.file_name())).expect("the file");
            }
        }
    }
    let luau = |file: &Path| file.extension().is_some_and(|extension| extension == "luau");
    fs::create_dir_all(to).expect("the folder");
    fs::copy(from.join("plugin.toml"), to.join("plugin.toml")).expect("the manifest");
    for entry in fs::read_dir(from).expect("the folder to copy").flatten() {
        let (name, path) = (entry.file_name(), entry.path());
        if path.is_dir() && name == "img" {
            copy(&path, &to.join(&name), &|file| !file.file_name().is_some_and(|file| file.to_string_lossy().starts_with('.')));
        } else if path.is_dir() && name != "tools" {
            copy(&path, &to.join(&name), &luau);
        } else if path.is_file() && luau(&path) {
            fs::copy(&path, to.join(&name)).expect("the file");
        }
    }
}
