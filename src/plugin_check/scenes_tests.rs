//! The scenes of the plugin folders of the repository, the two that give painted pictures (`project-grounds`, which is Cursio's own, and `open-scenes`, which is adapted from the work of other
//! people): every scene is within the limits that the host holds a plugin to, counted here from the manifest and the files and not from what the reader lets through; every picture that a layer
//! names is there; the scenes of the two plugins stand in the list together, each with a label of its own, also where two of them have one name; and a folder that adapts the work of other
//! people says whose it is and under which licence in each place that a person can read (the Apache License asks for a copy of itself and for a statement of what was changed).
//! Nothing here reads what a picture looks like.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use super::shipped_tests::{manifest_of, plugins, shipped};
use crate::plugin_proto::{MAX_BACKGROUND_LAYERS, MAX_BACKGROUND_NAME, MAX_BACKGROUNDS, MAX_LAYER_DEPTH, MAX_PARALLAX, MAX_PICTURE_BYTES, MAX_PICTURE_PATH, MAX_SCENE_BYTES};

/// The folders of `plugins/` that give scenes, with the name of each, whether the app carries them or not.
fn scene_folders() -> Vec<(String, PathBuf)> {
    let mut found: Vec<(String, PathBuf)> = fs::read_dir(plugins())
        .expect("the folder of plugins")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("plugin.toml").is_file() && !manifest_of(path).backgrounds.is_empty())
        .map(|path| (path.file_name().expect("a name").to_string_lossy().into_owned(), path))
        .collect();
    found.sort();
    found
}

fn root() -> PathBuf {
    crate::testkit::tree::root().to_path_buf()
}

#[test]
fn every_scene_of_every_plugin_folder_is_within_the_limits_of_the_host_and_every_picture_it_names_is_there() {
    let folders = scene_folders();
    let names: Vec<&str> = folders.iter().map(|(name, _)| name.as_str()).collect();
    assert!(names.contains(&"project-grounds") && names.contains(&"open-scenes"), "the two plugins that give painted scenes are both there: {names:?}");
    for (name, dir) in &folders {
        let manifest = manifest_of(dir);
        assert!(manifest.backgrounds.len() <= MAX_BACKGROUNDS, "{name}: {} scenes, and at most {MAX_BACKGROUNDS} are read", manifest.backgrounds.len());
        let (mut ids, mut shown) = (BTreeSet::new(), BTreeSet::new());
        for scene in &manifest.backgrounds {
            let at = format!("{name}/{}", scene.id);
            assert!(ids.insert(scene.id.clone()), "{at}: the id is used twice");
            assert!(shown.insert(scene.name.to_lowercase()), "{at}: the name {:?} is used twice, and the row would have two that read alike", scene.name);
            let letters = scene.name.chars().count();
            assert!((1..=MAX_BACKGROUND_NAME).contains(&letters) && scene.name == scene.name.trim(), "{at}: the name {:?} is {letters} letters, and one to {MAX_BACKGROUND_NAME} are allowed", scene.name);
            assert!((1..=MAX_BACKGROUND_LAYERS).contains(&scene.layers.len()), "{at}: {} layers, and one to {MAX_BACKGROUND_LAYERS} are allowed", scene.layers.len());
            assert!(scene.parallax.x.abs() <= MAX_PARALLAX && scene.parallax.y.abs() <= MAX_PARALLAX, "{at}: the parallax is more than {MAX_PARALLAX} points on an axis");
            let mut together = 0;
            for layer in &scene.layers {
                assert!(layer.picture.len() <= MAX_PICTURE_PATH, "{at}: the path {} is longer than {MAX_PICTURE_PATH} bytes", layer.picture);
                assert!((0.0..=MAX_LAYER_DEPTH).contains(&layer.depth), "{at}: the depth {} of {} is outside 0 to {MAX_LAYER_DEPTH}", layer.depth, layer.picture);
                // A layer with no picture only carries the parts that follow it: there is no file to find.
                if layer.picture.is_empty() {
                    continue;
                }
                let bytes = fs::metadata(dir.join(&layer.picture)).unwrap_or_else(|why| panic!("{at}: the picture {} is not there: {why}", layer.picture)).len();
                assert!(bytes <= MAX_PICTURE_BYTES, "{at}: {} is {bytes} bytes, and a picture is at most {MAX_PICTURE_BYTES}", layer.picture);
                together += bytes;
            }
            assert!(together <= MAX_SCENE_BYTES, "{at}: the pictures weigh {together} bytes together, and a scene is at most {MAX_SCENE_BYTES}");
        }
    }
}

#[test]
fn open_scenes_comes_with_the_app_the_way_project_grounds_does_and_the_catalog_lists_it_with_its_licence() {
    assert!(shipped().iter().any(|name| name == "open-scenes"), "plugins/SHIPPED names the plugin, so that the app carries it as it carries project-grounds");
    let raw = fs::read_to_string(plugins().join("index.toml")).expect("the catalog of the first-party plugins");
    let catalog: toml::Table = raw.parse().expect("the catalog is TOML");
    let row = catalog["plugin"].as_array().expect("the rows of the catalog").iter().find(|row| row["id"].as_str() == Some("open-scenes")).expect("a row for open-scenes in the catalog");
    assert_eq!(row["license"].as_str(), Some("Apache-2.0"), "the row says the licence of the work that the plugin adapts");
    assert_eq!(row["source"].as_str(), Some("plugins/open-scenes"));
    assert!(root().join(row["source"].as_str().unwrap_or_default()).join("plugin.toml").is_file(), "the row names a folder that is there");
    let about = row["description"].as_str().unwrap_or_default();
    assert!(about.contains("Anthropic") && about.contains("Apache-2.0"), "the row says whose work it adapts and under which licence: {about:?}");
}

#[test]
fn open_scenes_says_whose_work_it_adapts_and_under_which_licence_in_each_place_a_person_can_read() {
    let dir = plugins().join("open-scenes");
    let read = |file: &str| fs::read_to_string(dir.join(file)).unwrap_or_else(|why| panic!("plugins/open-scenes/{file}: {why}"));

    // The card of the plugin in Settings, Plugins reads its description.
    let manifest = manifest_of(&dir);
    assert_eq!(manifest.id, "open-scenes");
    assert!(manifest.description.contains("adapted from the theme-examples plugin of Anthropic (Apache-2.0)"), "the card says where the pictures come from: {:?}", manifest.description);

    // The licence as it was given, whole.
    let licence = read("LICENSE");
    for phrase in ["Apache License", "Version 2.0, January 2004", "TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION", "END OF TERMS AND CONDITIONS"] {
        assert!(licence.contains(phrase), "plugins/open-scenes/LICENSE is not the text of the Apache License 2.0: it has no {phrase:?}");
    }

    // The notice: the source, the author, the licence and what was changed.
    let notice = read("NOTICE");
    for phrase in ["theme-examples", "Anthropic", "anthropics/claude-plugins-official", "Apache License, Version 2.0", "LICENSE"] {
        assert!(notice.contains(phrase), "plugins/open-scenes/NOTICE does not say {phrase:?}");
    }
    let lower = notice.to_lowercase();
    for change in ["rendered", "layers"] {
        assert!(lower.contains(change), "plugins/open-scenes/NOTICE does not say what was changed: no word {change:?}");
    }

    // The notices of the repository, which the licences page of the app opens.
    let notices = fs::read_to_string(root().join("NOTICES.md")).expect("NOTICES.md");
    let line = notices.lines().find(|line| line.contains("open-scenes")).expect("a line of NOTICES.md that names open-scenes");
    for phrase in ["Anthropic", "theme-examples", "Apache License 2.0", "plugins/open-scenes"] {
        assert!(line.contains(phrase), "the line of NOTICES.md about open-scenes does not say {phrase:?}: {line}");
    }
}

#[cfg(feature = "gui")]
#[test]
fn the_scenes_of_both_plugins_are_in_the_list_together_each_with_a_label_of_its_own() {
    use super::shipped_tests::bundled;
    use crate::chat_ui::backdrops;
    use crate::config::Config;
    use crate::plugin_host::ApprovalStore;
    use crate::plugin_included::{self, Roots};
    use crate::plugin_scenes::scenes_in;
    use crate::testkit::scratch::Scratch;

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
    let both = ["project-grounds", "open-scenes"];
    for name in both {
        assert!(shipped().iter().any(|shipped| shipped == name), "{name} comes with the app");
        bundled(&plugins().join(name), &app.join(name));
    }
    let roots = Roots { own, included: Some(app.clone()) };
    let approvals = ApprovalStore::default().with_included(Some(app.as_path()));
    let on = plugin_included::on(&Config::parse("").expect("an empty file"), &roots);
    let found = scenes_in(&roots, &on, &approvals, false, &|_| None);
    assert!(found.skipped.is_empty(), "{:?}", found.skipped);
    let expected: usize = both.iter().map(|name| manifest_of(&plugins().join(name)).backgrounds.len()).sum();
    assert_eq!(found.scenes.len(), expected, "every scene of both plugins is read");
    for name in both {
        assert!(found.scenes.iter().any(|scene| scene.plugin == name), "{name} gives scenes to the list");
    }

    let _given = Given;
    backdrops::set_scenes(found.scenes.iter().cloned().map(std::sync::Arc::new).collect());
    let list = backdrops::all();
    let labels = backdrops::labels(&list);
    assert_eq!(list.len(), backdrops::LIST.len() + expected, "the five of the window and then every scene");
    let distinct: BTreeSet<String> = labels.iter().map(|label| label.to_string()).collect();
    assert_eq!(distinct.len(), labels.len(), "two entries of the list never read alike, where the scenes of two plugins have one name too: {labels:?}");
    let keys: BTreeSet<String> = list.iter().map(|entry| entry.key.to_string()).collect();
    assert_eq!(keys.len(), list.len(), "each entry has a key of its own, `plugin/scene`");
}
