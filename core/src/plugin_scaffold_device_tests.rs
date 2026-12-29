//! What `plugin new` says of an id that Windows keeps for a device (`aux`, `con`, `nul`, `prn`, `com1` to `com9`, `lpt1` to `lpt9`): `plugins\nul` is that device and no folder, so the
//! folder of the plugin could not be made and the words were `failed to create ...\nul\src: it is not there`, which say nothing of why (an id of one of the other names has no folder of
//! its own either on a Windows that keeps them all). The install refuses the same ids in words that say why (`plugin_install::refuse_a_device_id`); a Mac and a Linux keep making them.

use super::*;
use crate::testkit::scratch::Scratch;

#[test]
fn an_id_that_windows_keeps_for_a_device_is_refused_there_in_words_and_made_on_every_other_system() {
    let root = Scratch::new("scaffold-device-ids");
    root.create();
    // `nul` first: it is the one that is the device under a folder on every build of Windows, so it is the one whose refusal was the words of a failed `create_dir_all`.
    for id in ["nul", "aux", "con", "prn", "com1", "lpt9"] {
        let told = scaffold_plugin(&root, id, None);
        if cfg!(windows) {
            let said = told.expect_err("the name of a device is no name of a folder on Windows");
            assert!(said.contains(&format!("`{id}`")) && said.contains("name that Windows keeps for a device"), "{said}");
            assert!(!root.join(id).join("plugin.toml").exists(), "{id}: nothing is made in the name of a device");
        } else {
            let dir = told.unwrap_or_else(|why| panic!("{id}: {why}"));
            assert!(dir.join("plugin.toml").is_file(), "{id}: a system that keeps no such names makes the plugin");
        }
    }
}

#[test]
fn an_id_that_only_begins_with_the_name_of_a_device_is_a_folder_like_any_other() {
    let root = Scratch::new("scaffold-device-prefixes");
    root.create();
    for id in ["auxiliary", "aux-tools", "com10", "nulled", "console", "lpt0-tool"] {
        let dir = scaffold_plugin(&root, id, None).unwrap_or_else(|why| panic!("{id}: {why}"));
        assert!(dir.join("plugin.toml").is_file(), "{id}");
    }
}
