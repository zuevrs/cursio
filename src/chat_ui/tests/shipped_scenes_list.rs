//! The scenes that come with the app, in the list of backdrops of the window: after the looks that are no scene, each with a label of its own, also where the scenes of two plugins
//! have one name. The plugin folders are the repository's, read through the kit.

use crate::chat_ui::backdrops;
use crate::config::Config;
use crate::plugin_host::ApprovalStore;
use crate::plugin_included::{self, Roots};
use crate::testkit::plugin_folders::{bundled, manifest_of, plugins, shipped};
use crate::testkit::plugin_scenes::scenes_in;
use crate::testkit::scratch::Scratch;
use std::collections::BTreeSet;
use std::fs;

#[test]
fn the_scenes_that_come_with_the_app_are_in_the_list_after_the_looks_that_are_no_scene_each_with_a_label_of_its_own() {
    /// The scenes that the test gave to the list, taken away when it ends.
    struct Given;
    impl Drop for Given {
        fn drop(&mut self) {
            backdrops::set_scenes(Vec::new());
        }
    }

    let scratch = Scratch::new("scenes-both");
    let base = scratch.create();
    let (own, app) = (base.join("own"), base.join("app"));
    fs::create_dir_all(&own).expect("the person's folder");
    let both: Vec<String> = shipped();
    for name in &both {
        bundled(&plugins().join(name), &app.join(name));
    }
    let roots = Roots { own, included: Some(app.clone()) };
    let approvals = ApprovalStore::default().with_included(Some(app.as_path()));
    let on = plugin_included::on(&Config::parse("").expect("an empty file"), &roots);
    let found = scenes_in(&roots, &on, &approvals, false, &|_| None);
    assert!(found.skipped.is_empty(), "{:?}", found.skipped);
    let expected: usize = both.iter().map(|name| manifest_of(&plugins().join(name)).backgrounds.len()).sum();
    assert_eq!(found.scenes.len(), expected, "every scene of the plugins that come with the app is read");
    for name in &both {
        assert!(found.scenes.iter().any(|scene| scene.plugin == *name), "{name} gives scenes to the list");
    }

    let _given = Given;
    backdrops::set_scenes(found.scenes.iter().cloned().map(std::sync::Arc::new).collect());
    let list = backdrops::all();
    let labels = backdrops::labels(&list);
    assert_eq!(list.len(), backdrops::LIST.len() + expected, "the looks of the window that are no scene and then every scene");
    let distinct: BTreeSet<String> = labels.iter().map(|label| label.to_string()).collect();
    assert_eq!(distinct.len(), labels.len(), "two entries of the list never read alike, where the scenes of two plugins have one name too: {labels:?}");
    let keys: BTreeSet<String> = list.iter().map(|entry| entry.key.to_string()).collect();
    assert_eq!(keys.len(), list.len(), "each entry has a key of its own, `plugin/scene`");
}
