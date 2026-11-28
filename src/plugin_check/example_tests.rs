//! The plugins of the repository, loaded headless by the very function that `cursio plugin check` runs (b2709, b2710): every folder of `plugins/` is one that a check finds whole, and the example of
//! Luau code, `project-grounds`, gives the empty Thread its scenes and chooses a ground for a project.

use std::path::PathBuf;

use super::*;

/// The folder `plugins/` of the repository.
fn plugins() -> PathBuf {
    crate::testkit::tree::root().join("plugins")
}

/// The example plugin that gives each project its own ground.
fn example() -> PathBuf {
    plugins().join("project-grounds")
}

/// What a check says when `ground_for` is called for a project of this name.
fn ground(name: &str) -> Report {
    let ask = Ask { function: "ground_for".to_string(), with: json!({ "name": name, "path": format!("/work/{name}") }) };
    check_folder(&example(), Some(&ask))
}

#[test]
fn every_plugin_of_the_repository_is_found_whole_by_a_check() {
    let mut folders: Vec<PathBuf> = std::fs::read_dir(plugins()).expect("the folder of plugins").flatten().map(|entry| entry.path()).filter(|path| path.join("plugin.toml").is_file()).collect();
    folders.sort();
    assert!(folders.len() >= 4, "the three programs and the example of Luau code: {folders:?}");
    let mut kinds = Vec::new();
    for folder in &folders {
        let report = check_folder(folder, None);
        assert!(report.ok, "{} is not whole:\n{}", folder.display(), report.words());
        kinds.push(report.kind);
    }
    assert!(kinds.contains(&"luau") && kinds.contains(&"process"), "{kinds:?}");
}

#[test]
fn the_example_loads_whole_with_its_scenes_and_draws_no_panel_and_no_chip() {
    let report = check_folder(&example(), None);
    assert!(report.ok, "{}", report.words());
    assert_eq!((report.kind, report.id.as_str()), ("luau", "project-grounds"));
    // The scenes that the check finds are the ones that the manifest names, each with the layers that it names. What a picture weighs is the script's to say when it draws them again, so it is not asked.
    let manifest = crate::plugin_install::validate_staged_plugin(&example(), None, crate::plugin_install::MAX_TOTAL_BYTES, crate::plugin_install::MAX_SINGLE_FILE_BYTES).expect("the manifest of the example");
    let named: Vec<(&str, usize)> = manifest.backgrounds.iter().map(|scene| (scene.id.as_str(), scene.layers.len())).collect();
    let scenes: Vec<(&str, usize)> = report.scenes.iter().map(|scene| (scene.id.as_str(), scene.layers)).collect();
    assert_eq!(scenes, named, "the check finds every scene that the manifest names, with its layers");
    for kept in ["dawn", "dusk", "night", "paper"] {
        assert!(scenes.iter().any(|(id, _)| *id == kept), "{kept} is a ground that a project may be given, and stays: {scenes:?}");
    }
    assert!(scenes.len() >= 12 && scenes.iter().all(|(_, layers)| *layers == 3), "twelve scenes or more, each of a sky, a far layer and a near one: {scenes:?}");
    assert_eq!(report.files.len(), 2, "the entry and the module that it requires: {:?}", report.files);
    assert!(report.places.is_empty(), "a plugin that is installed for a ground puts no chip on every pane");
    assert!(report.panels.is_empty(), "a plugin that comes with the app is on in every window, and puts no panel in any of them: {:?}", report.panels);
}

#[test]
fn the_example_gives_a_project_the_ground_it_is_named_for_and_otherwise_one_by_its_letters() {
    // By hand, whatever the case of the folder's name; and by the letters of the name, which are the same on every run. The letters choose among twelve scenes since the four of Ink Wash, Cloud Sea,
    // Lanterns and City were added (they were eight), so what `web`, `site`, `app` and `cli` are given changed with them, and four more names stand here so that every scene is reached.
    let expected = [
        ("cursio", "night"),
        ("CURSIO", "night"),
        ("docs", "paper"),
        ("Docs", "paper"),
        ("api", "dusk"),
        ("web", "city"),
        ("site", "harbor"),
        ("app", "inkwash"),
        ("cli", "city"),
        ("lib", "fjord"),
        ("infra", "dunes"),
        ("frontend", "harbor"),
        ("server", "cloudsea"),
        ("cloud", "forest"),
        ("ui", "dawn"),
        ("docs2", "lanterns"),
    ];
    let mut reached = std::collections::BTreeSet::new();
    for (name, scene) in expected {
        let report = ground(name);
        assert!(report.ok, "{name}: {}", report.words());
        let answer = report.answer.as_ref().unwrap_or_else(|| panic!("{name}: no answer: {}", report.words()));
        assert_eq!(answer.gave, json!({ "scene": scene, "key": format!("project-grounds/{scene}") }), "{name}");
        assert!(report.scenes.iter().any(|known| known.id == scene), "{name} is given a scene that the manifest does not have");
        reached.insert(scene);
    }
    assert_eq!(reached.len(), check_folder(&example(), None).scenes.len(), "every scene is some project's ground: {reached:?}");
    let again = ground("api");
    assert_eq!(again.answer.map(|answer| answer.gave), Some(json!({ "scene": "dusk", "key": "project-grounds/dusk" })), "the same project has the same ground on the next run");
}

#[test]
fn the_example_does_not_fall_over_a_project_that_has_no_name() {
    let ask = Ask { function: "ground_for".to_string(), with: json!({}) };
    let report = check_folder(&example(), Some(&ask));
    assert!(report.ok, "{}", report.words());
    let scene = report.answer.as_ref().and_then(|answer| answer.gave["scene"].as_str().map(str::to_string)).expect("a scene");
    assert!(report.scenes.iter().any(|known| known.id == scene), "{scene}");
}
