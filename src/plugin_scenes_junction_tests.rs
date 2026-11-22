//! What the reader of a scene pack does with a junction of Windows in a plugin's folder (`mklink /J` needs no right, where a symbolic link needs the right to make one, which a person who has not
//! turned on Developer Mode has not): one that leads out of the folder is refused for its pictures as the link of a Unix is (`a_link_that_leads_out_of_the_plugins_folder_is_refused_and_one_that_stays_inside_is_read`
//! of `plugin_scenes_tests`, which is for a Unix alone), and one that stays inside is read. `canonicalize` gives a path of the `\\?\` kind here, and the plugin's folder is given one too, so that one
//! lies under the other as it does on a Unix.

use super::*;
use crate::plugin_host::parse_manifest;
use crate::plugin_proto::BACKGROUNDS_SINCE;
use crate::testkit::scratch::Scratch;
use std::fs;

/// The start of a PNG whose header says 1 by 1: a layer is held to the size that its header says.
fn png() -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, 1]);
    bytes
}

/// Writes a picture to `rel` under `dir`, with the folders above it.
fn put(dir: &Path, rel: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().expect("a file has a folder")).expect("the folder");
    fs::write(path, png()).expect("the file");
}

/// A junction at `link` that leads to the folder `target`.
fn junction(link: &Path, target: &Path) {
    let made = std::process::Command::new("cmd").args(["/d", "/c", "mklink", "/J"]).arg(link).arg(target).output().expect("cmd runs");
    assert!(made.status.success(), "the junction: {}", String::from_utf8_lossy(&made.stdout));
}

/// The manifest of a plugin of the id `forest` that is data only and gives one scene of one layer for each `(id, picture)`.
fn manifest(scenes: &[(&str, &str)]) -> PluginManifest {
    // Mended to the NEW fact (b2702, b2703): a plugin that gives scenes declares `places`, or `read_pack` leaves every scene of it out.
    let mut text = format!("id = \"forest\"\nname = \"forest\"\nversion = \"0.1.0\"\nprotocol = 1\ncapabilities = [\"places\"]\n[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n");
    for (id, picture) in scenes {
        text.push_str(&format!("[[backgrounds]]\nid = \"{id}\"\nname = \"{id}\"\n[[backgrounds.layers]]\npicture = '{picture}'\ndepth = 0.0\n"));
    }
    parse_manifest(&text, "forest").unwrap_or_else(|why| panic!("{text:?}: {why}"))
}

#[test]
fn a_junction_that_leads_out_of_the_plugins_folder_is_refused_and_one_that_stays_inside_is_read() {
    let root = Scratch::new("scenes-junctions");
    root.create();
    let outside = root.join("outside");
    put(&outside, "secret.png");
    let dir = root.join("forest");
    put(&dir, "real/sky.png");
    junction(&dir.join("scenes"), &outside);
    junction(&dir.join("near"), &dir.join("real"));
    let found = read_pack(&manifest(&[("through", "scenes/secret.png"), ("inside", "near/sky.png")]), &dir);
    let keys: Vec<String> = found.scenes.iter().map(SceneData::key).collect();
    assert_eq!(keys, ["forest/inside"], "{:?}", found.skipped);
    assert!(found.skipped[0].why.contains("lies outside the plugin's folder"), "{}", found.skipped[0].why);
}
