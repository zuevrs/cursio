//! The plugins that come with the app (`plugins/SHIPPED`, which the bundle's script reads): the list names folders that are there and no program, what the bundle copies of such a folder is a whole
//! plugin, every scene of it has all its layers and each of its pictures is large enough to be painted over a window, the pictures stay light, and a person who has said nothing has the scenes
//! while a person's no, and a folder of their own, are kept. Nothing here reads what a picture looks like, only what the host and the bundle need of the files.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::plugin_host::ApprovalStore;
use crate::plugin_included::{self, Roots};
use crate::plugin_install::{MAX_SINGLE_FILE_BYTES, MAX_TOTAL_BYTES, validate_staged_plugin};
use crate::plugin_proto::PluginManifest;
use crate::plugin_scenes::{Found, read_pack, scenes_in};
use crate::testkit::scratch::Scratch;

/// The programs that the repository keeps beside the plugins of Luau code: none of them comes with the app, because a program is started by a person's say-so and never by the app's.
const PROGRAMS: [&str; 3] = ["open-prs", "test-watch", "reviewer"];

/// Together, what the pictures of the plugins that come with the app may weigh: ten mebibytes, where it was six, since the app carried thirty-two scenes (the twelve painted ones of
/// project-grounds and the twenty of open-scenes), which weighed a little under eight and a half. The app carries thirty-eight now, those of open-scenes alone (twenty in parts and eighteen
/// that a program draws, each with its still picture), which weigh under four.
const PICTURES_TOGETHER: u64 = 10 * 1024 * 1024;

/// The least a picture of a scene is across and down, so that it covers a pane of an ordinary window without being blown up: of a layer that is the whole picture, its own size, and of a part, the size of the
/// canvas it is cut from (its own over the share of the canvas that its frame covers).
const AT_LEAST: (u32, u32) = (1600, 900);

pub(super) fn plugins() -> PathBuf {
    crate::testkit::tree::root().join("plugins")
}

/// The ids that `plugins/SHIPPED` names: one a line, and a line that begins with `#` is a note.
pub(super) fn shipped() -> Vec<String> {
    let list = fs::read_to_string(plugins().join("SHIPPED")).expect("the list of the plugins that the app carries");
    list.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).map(str::to_string).collect()
}

pub(super) fn manifest_of(dir: &Path) -> PluginManifest {
    validate_staged_plugin(dir, None, MAX_TOTAL_BYTES, MAX_SINGLE_FILE_BYTES).unwrap_or_else(|why| panic!("{}: {why}", dir.display()))
}

/// What the bundle's script copies of a folder: its manifest, its Luau files (not the ones under `tools`, which holds the scripts that make the pictures) and the files of `img`
/// that do not begin with a dot.
pub(super) fn bundled(from: &Path, to: &Path) {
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

/// The files of `img` of a folder, with what each weighs.
fn pictures_of(folder: &Path) -> Vec<(PathBuf, u64)> {
    let mut found: Vec<(PathBuf, u64)> = fs::read_dir(folder.join("img"))
        .map(|files| files.flatten().map(|entry| (entry.path(), entry.metadata().map(|meta| meta.len()).unwrap_or(0))).collect())
        .unwrap_or_default();
    found.sort();
    found
}

#[test]
fn the_list_names_folders_that_are_there_and_no_program() {
    let names = shipped();
    assert!(!names.is_empty(), "an app that carries a plugin names it in plugins/SHIPPED");
    assert_eq!(names.iter().collect::<BTreeSet<_>>().len(), names.len(), "a folder is named once: {names:?}");
    for name in &names {
        assert!(!PROGRAMS.contains(&name.as_str()), "{name} is a program, which comes with nobody's app");
        assert!(crate::plugin_host::is_valid_plugin_id(name), "{name} is no plugin's id");
        let manifest = manifest_of(&plugins().join(name));
        assert_eq!(&manifest.id, name, "the folder and the id of its manifest are one name");
        assert!(manifest.is_luau(), "{name} is not Luau code, and only code that starts no program comes on by itself");
    }
}

#[test]
fn every_scene_of_a_plugin_that_comes_with_the_app_has_its_layers_and_each_picture_is_large_enough() {
    for name in shipped() {
        let dir = plugins().join(&name);
        let manifest = manifest_of(&dir);
        let found = read_pack(&manifest, &dir);
        assert!(found.skipped.is_empty(), "{name} leaves a scene out: {:?}", found.skipped);
        assert_eq!(found.scenes.len(), manifest.backgrounds.len(), "{name}: a scene for every one that the manifest names");
        let mut ids = BTreeSet::new();
        for scene in &found.scenes {
            assert!(ids.insert(scene.id.clone()), "{name}: the scene {} is named twice", scene.id);
            if scene.shader.is_some() {
                // MENDED to the new fact (rule 8): a scene that a program of the app draws is its one still picture, and the program is what moves and answers the hand, so it has no layers to set against
                // one another; what is asked of it is that the program it names is one the app carries.
                assert_eq!(scene.layers.len(), 1, "{name}/{}: a scene that a program draws is its still picture", scene.id);
                #[cfg(all(feature = "gui", target_os = "macos"))]
                assert!(crate::chat_ui::shader_scenes::program(scene.shader.as_deref().unwrap_or_default()).is_some(), "{name}/{}: the program it names is not one the app carries", scene.id);
            } else {
                assert!(scene.layers.len() >= 2, "{name}/{}: a scene of one layer has no depth", scene.id);
                let depths: Vec<f32> = scene.layers.iter().map(|layer| layer.depth).collect();
                // MENDED to the new fact (rule 8): the layers of a scene are the cuts of one drawing now, so the parts of one plane share a depth, and a far part that nothing covers (the stars of Honu Lagoon) is drawn
                // last and keeps the depth of the back layer. Each layer lies at least as deep as the one behind it, or no deeper than the back layer, and the scene has more than one depth.
                let back = depths[0];
                assert!(depths.windows(2).all(|pair| pair[0] <= pair[1] || pair[1] <= back), "{name}/{}: each layer lies as deep as the one behind it or deeper: {depths:?}", scene.id);
                assert!(depths.iter().any(|depth| *depth > back), "{name}/{}: every layer lies as deep as the back one, so nothing moves against another: {depths:?}", scene.id);
                assert!(scene.travels(), "{name}/{}: a scene that cannot move with the pointer is no scene of this plugin", scene.id);
            }
            for layer in &scene.layers {
                // A layer with no picture only carries the parts that follow it.
                if layer.is_node() {
                    continue;
                }
                let bytes = fs::read(&layer.file).unwrap_or_else(|why| panic!("{}: {why}", layer.file.display()));
                let (width, height) = crate::term_images::image_dimensions(&bytes).unwrap_or_else(|| panic!("{} is no picture that the window knows", layer.file.display()));
                // MENDED to the new fact (rule 8): a part is a cut of the canvas and lies in a frame of it, so the size that is asked of it is the size of the canvas it was cut from, which is its own size over the share of
                // the canvas that its frame covers; the layer that is the whole picture is asked as it was.
                let (across, down) = layer.frame.map_or((1.0, 1.0), |frame| (frame.width, frame.height));
                let canvas = (width as f32 / across, height as f32 / down);
                assert!(
                    canvas.0 >= AT_LEAST.0 as f32 && canvas.1 >= AT_LEAST.1 as f32,
                    "{} is {width} by {height} for {across} by {down} of its canvas, which makes the canvas {:.0} by {:.0}: a picture of a scene is cut from at least {} by {}",
                    layer.file.display(),
                    canvas.0,
                    canvas.1,
                    AT_LEAST.0,
                    AT_LEAST.1
                );
            }
        }
    }
}

#[test]
fn the_pictures_of_the_plugins_that_come_with_the_app_weigh_less_than_ten_mebibytes_together() {
    let mut together = 0;
    for name in shipped() {
        let dir = plugins().join(&name);
        let pictures = pictures_of(&dir);
        together += pictures.iter().map(|(_, bytes)| bytes).sum::<u64>();
        let named: BTreeSet<PathBuf> = manifest_of(&dir).backgrounds.iter().flat_map(|scene| scene.layers.iter().map(|layer| dir.join(&layer.picture))).collect();
        for (file, _) in &pictures {
            assert!(named.contains(file), "{} comes with the app and no scene names it", file.display());
        }
    }
    assert!(together < PICTURES_TOGETHER, "the pictures of the plugins that come with the app weigh {together} bytes, and the app takes less than {PICTURES_TOGETHER}");
}

#[test]
fn what_the_bundle_copies_of_a_plugin_is_whole_without_its_tools_folder() {
    for name in shipped() {
        let scratch = Scratch::new("shipped-bundle");
        let copy = scratch.create().join(&name);
        bundled(&plugins().join(&name), &copy);
        assert!(!copy.join("tools").exists(), "the scripts that make the pictures stay in the repository");
        let (own, copied) = (manifest_of(&plugins().join(&name)), manifest_of(&copy));
        assert_eq!(own.id, copied.id);
        let (whole, bundle) = (read_pack(&own, &plugins().join(&name)), read_pack(&copied, &copy));
        assert!(bundle.skipped.is_empty(), "{name}: the bundle's copy leaves a scene out: {:?}", bundle.skipped);
        let ids = |found: &Found| found.scenes.iter().map(|scene| (scene.id.clone(), scene.layers.len())).collect::<Vec<_>>();
        assert_eq!(ids(&whole), ids(&bundle), "{name}: the bundle's copy has the scenes of the folder");
        #[cfg(feature = "luau")]
        {
            let report = crate::plugin_check::check_folder(&copy, None);
            assert!(report.ok, "{name}: the bundle's copy is not a plugin that loads:\n{}", report.words());
        }
    }
}

#[test]
fn a_fresh_install_has_the_scenes_of_the_plugins_that_come_with_the_app_and_a_no_takes_them_away() {
    let scratch = Scratch::new("shipped-fresh");
    let base = scratch.create();
    let (own, app) = (base.join("own"), base.join("app"));
    fs::create_dir_all(&own).expect("the person's folder");
    for name in shipped() {
        bundled(&plugins().join(&name), &app.join(&name));
    }
    let roots = Roots { own: own.clone(), included: Some(app.clone()) };
    let approvals = ApprovalStore::default().with_included(Some(app.as_path()));
    let config = |text: &str| Config::parse(text).unwrap_or_else(|why| panic!("{text:?}: {why}"));
    let sorted = |mut ids: Vec<String>| {
        ids.sort();
        ids
    };

    let on = plugin_included::on(&config(""), &roots);
    assert_eq!(sorted(on.clone()), sorted(shipped()), "a file that says nothing turns on every plugin that comes with the app");
    let found = scenes_in(&roots, &on, &approvals, false, &|_| None);
    assert!(found.skipped.is_empty(), "{:?}", found.skipped);
    let expected: usize = shipped().iter().map(|name| manifest_of(&app.join(name)).backgrounds.len()).sum();
    assert!(expected >= 8 && found.scenes.len() == expected, "the row `Empty Thread background` has every scene of the app's plugins: {} of {expected}", found.scenes.len());

    let disabled = shipped().join("\", \"");
    let off = plugin_included::on(&config(&format!("[plugins]\ndisabled = [\"{disabled}\"]\n")), &roots);
    assert!(off.is_empty(), "the person's no is kept: {off:?}");
    assert!(scenes_in(&roots, &off, &approvals, false, &|_| None).scenes.is_empty(), "a plugin that is off gives no scene");

    for name in shipped() {
        assert!(roots.removal_refusal(&name).is_some(), "{name} comes with the app and has no Remove");
        // A folder of the person's with the same name is theirs: it is not on by itself, it can be removed, and the app's is not the plugin any more.
        fs::create_dir_all(own.join(&name)).expect("the person's own copy");
        assert!(roots.removal_refusal(&name).is_none() && !roots.on_by_default().contains(&name), "{name}: the person's folder wins");
        fs::remove_dir_all(own.join(&name)).expect("the person's own copy");
    }
}
