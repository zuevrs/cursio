//! A plugin that gives scenes must have declared `places` (b2702): the ground behind an empty Thread is a place, so a scene of a plugin that did not is left out with `permission_denied` and the
//! words that say what to write, whatever else is right with it. The plugin is the fixture that the scene tests share (`testkit::scene_plugin`), with the word taken out of its manifest.

use super::*;
use crate::plugin_host::parse_manifest;
use crate::testkit::scene_plugin::{self, DECLARES, NIGHT, PALE, PLUGIN};

/// What a person approved: the manifest of the fixture as it stands now.
fn approved(dir: &Path) -> ApprovalStore {
    let mut approvals = ApprovalStore::default();
    let sha = discover_one(PLUGIN, dir).manifest_sha256.expect("a manifest that is there");
    approvals.approve(PLUGIN, &sha, "test", 1);
    approvals
}

#[test]
fn the_scenes_of_a_plugin_that_did_not_declare_places_are_left_out_with_permission_denied_and_those_of_one_that_did_are_read() {
    let fixture = scene_plugin::install("scenes-guard");
    assert_eq!(fixture.scenes.len(), 2, "the fixture declares the word and gives both scenes");

    // The same plugin as its author wrote it before the word: the line is taken out and the person approves the manifest as it stands, so that only the word is missing.
    let manifest_path = fixture.dir.join("plugin.toml");
    let text = std::fs::read_to_string(&manifest_path).expect("the manifest");
    assert!(text.contains(DECLARES), "the fixture declares `places`");
    std::fs::write(&manifest_path, text.replace(DECLARES, "")).expect("the manifest without the word");
    let found = scenes_on(&fixture.plugins, &[PLUGIN.to_string()], &approved(&fixture.dir), false);

    assert!(found.scenes.is_empty(), "no scene is given: {:?}", keys(&found));
    let left_out: Vec<(&str, &str)> = found.skipped.iter().map(|skipped| (skipped.plugin.as_str(), skipped.scene.as_str())).collect();
    assert_eq!(left_out, [(PLUGIN, PALE), (PLUGIN, NIGHT)], "each scene is left out, in the order of the manifest");
    for skipped in &found.skipped {
        assert!(skipped.why.starts_with("permission_denied: "), "the code first: {}", skipped.why);
        assert!(skipped.why.contains("did not declare `places`") && skipped.why.contains("capabilities = [\"places\"]") && skipped.why.contains("`thread.background`"), "{}", skipped.why);
    }

    // With the word put back (and approved again) the same files give both scenes: nothing else was wrong with them.
    std::fs::write(&manifest_path, text).expect("the manifest as it was");
    let again = scenes_on(&fixture.plugins, &[PLUGIN.to_string()], &approved(&fixture.dir), false);
    assert!(again.skipped.is_empty(), "{:?}", again.skipped);
    assert_eq!(keys(&again), [format!("{PLUGIN}/{PALE}"), format!("{PLUGIN}/{NIGHT}")]);
}

#[test]
fn a_plugin_that_declares_other_words_only_gives_no_scene_either_and_its_folder_is_not_read() {
    let fixture = scene_plugin::install("scenes-guard-other");
    let manifest_path = fixture.dir.join("plugin.toml");
    let text = std::fs::read_to_string(&manifest_path).expect("the manifest");
    std::fs::write(&manifest_path, text.replace(DECLARES, "capabilities = [\"panes.read\"]\n")).expect("the manifest with another word");
    // A folder that is gone says nothing of its pictures: the refusal comes before anything is read, so the reason is the permission and not the missing folder.
    let manifest = parse_manifest(&std::fs::read_to_string(&manifest_path).expect("the manifest"), PLUGIN).expect("it still reads");
    let found = read_pack(&manifest, &fixture.dir.join("not-there"));
    assert!(found.scenes.is_empty());
    assert_eq!(found.skipped.len(), 2);
    assert!(found.skipped.iter().all(|skipped| skipped.why.starts_with("permission_denied: ")), "{:?}", found.skipped);
}

fn keys(found: &Found) -> Vec<String> {
    found.scenes.iter().map(SceneData::key).collect()
}
