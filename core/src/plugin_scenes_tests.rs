//! The scenes that plugins give, read from the folder of THIS computer's plugins (b2698): each layer is looked at (inside the folder, a plain file, within its size, a picture by its own
//! start), a scene is whole or left out with its reason, only a plugin that is on and approved as it stands gives any, and nothing of it goes over a wire. No program runs: files are
//! written in a scratch folder and read.

use super::*;
use crate::plugin_host::{Budgets, Engine, parse_manifest};
use crate::plugin_proto::{BACKGROUNDS_SINCE, PluginParallax};
use crate::testkit::scratch::Scratch;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::time::Instant;

// The starts of the three kinds of picture, each with a header that says 1 by 1: a layer is held to the size that its header says (`read_layer`), so a file that only starts like a picture is no layer.
fn png() -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, 1]);
    bytes
}

fn jpeg() -> Vec<u8> {
    vec![0xFF, 0xD8, 0xFF, 0xC0, 0, 0x0B, 8, 0, 1, 0, 1, 1, 1, 0x11, 0]
}

fn webp() -> Vec<u8> {
    let mut bytes = b"RIFF".to_vec();
    bytes.extend_from_slice(&[22, 0, 0, 0]);
    bytes.extend_from_slice(b"WEBPVP8X");
    bytes.extend_from_slice(&[10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    bytes
}

/// Writes `bytes` to `rel` under `dir`, with the folders above it.
fn put(dir: &Path, rel: &str, bytes: &[u8]) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().expect("a file has a folder")).expect("the folder");
    fs::write(path, bytes).expect("the file");
}

/// A file that weighs `size` bytes and starts like a PNG: only its start is written, the rest is a hole.
fn heavy(dir: &Path, rel: &str, size: u64) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().expect("a file has a folder")).expect("the folder");
    fs::write(&path, png()).expect("the start");
    fs::OpenOptions::new().write(true).open(&path).expect("the file").set_len(size).expect("its length");
}

/// The manifest of a plugin that is data only and gives `scenes` (the text of its `[[backgrounds]]`). It declares `places`, which a plugin that gives scenes must (`places_guard_tests` is where
/// one that does not is refused).
fn manifest_text(id: &str, scenes: &str) -> String {
    format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\nprotocol = 1\ncapabilities = [\"places\"]\n[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n{scenes}")
}

/// The text of one scene: its id, its name and its layers as (path, depth).
fn scene(id: &str, name: &str, layers: &[(&str, f32)]) -> String {
    let mut text = format!("[[backgrounds]]\nid = \"{id}\"\nname = \"{name}\"\nparallax = {{ x = 12, y = 6 }}\nreduced_motion = \"off\"\n");
    for (picture, depth) in layers {
        text.push_str(&format!("[[backgrounds.layers]]\npicture = '{picture}'\ndepth = {depth}\n"));
    }
    text
}

fn manifest(id: &str, scenes: &str) -> PluginManifest {
    let text = manifest_text(id, scenes);
    parse_manifest(&text, id).unwrap_or_else(|why| panic!("{text:?}: {why}"))
}

/// The folder of a plugin, made.
fn folder(root: &Path, id: &str) -> PathBuf {
    let dir = root.join(id);
    fs::create_dir_all(&dir).expect("the plugin's folder");
    dir
}

/// The folder of a plugin that gives scenes, with its manifest written.
fn plugin(root: &Path, id: &str, scenes: &str) -> PathBuf {
    let dir = folder(root, id);
    fs::write(dir.join("plugin.toml"), manifest_text(id, scenes)).expect("the manifest");
    dir
}

/// What a person approved: the manifests as they stand now.
fn approved(root: &Path, ids: &[&str]) -> ApprovalStore {
    let mut approvals = ApprovalStore::default();
    for id in ids {
        let sha = discover_one(id, &root.join(id)).manifest_sha256.expect("a manifest that is there");
        approvals.approve(id, &sha, "test", 1);
    }
    approvals
}

fn keys(found: &Found) -> Vec<String> {
    found.scenes.iter().map(SceneData::key).collect()
}

fn on(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

// ---- the start of a file --------------------------------------------------------------------------------

#[test]
fn a_picture_is_known_by_the_start_of_the_file_and_never_by_its_name() {
    assert_eq!(sniff(&png()), Some(PictureFormat::Png));
    assert_eq!(sniff(&jpeg()), Some(PictureFormat::Jpeg));
    assert_eq!(sniff(&webp()), Some(PictureFormat::Webp));
    for not in [&b""[..], b"GIF89a", b"<svg xmlns=", b"hello, a plain text file", &png()[..7], &jpeg()[..2], b"RIFF\0\0\0\0WAVE", b"RIFF\0\0\0\0WEB"] {
        assert_eq!(sniff(not), None, "{not:?}");
    }
}

#[test]
fn a_key_is_one_plugin_id_and_one_scene_id_with_a_slash_between_and_nothing_else() {
    assert_eq!(parse_key("forest/dawn"), Some(("forest", "dawn")));
    assert_eq!(parse_key("a_b-1/c_d-2"), Some(("a_b-1", "c_d-2")));
    for bad in ["", "forest", "/dawn", "forest/", "forest/dawn/x", "Forest/dawn", "forest/Dawn", "../x", "a b/c", "forest/da wn", "forest\\dawn", "glyphs "] {
        assert_eq!(parse_key(bad), None, "{bad:?}");
    }
    assert_eq!(key_of("forest", "dawn"), "forest/dawn");
    assert_eq!(SceneData::sample("forest", "dawn", "Forest dawn").key(), "forest/dawn");
}

#[test]
fn what_was_read_of_a_scene_is_told_in_one_line_for_the_scripts() {
    let one = SceneData::sample("forest", "dawn", "Forest dawn");
    assert_eq!(one.dump_line(), "forest/dawn \"Forest dawn\" layers [back.png depth 0 png 1 bytes] parallax 14 9 reduced motion still");
    let mut two = SceneData::sample("forest", "dusk", "Forest dusk");
    two.layers.push(SceneLayer { file: PathBuf::from("/nowhere/trees.webp"), depth: 1.5, bytes: 2048, format: PictureFormat::Webp, rest: 1.0, motion: None, bleed: 0.0, answer: Default::default(), frame: None, follows: None, pixels: 1, strokes: None });
    two.parallax = (-12.5, 0.0);
    two.reduced_motion = ReducedMotion::Off;
    assert_eq!(two.dump_line(), "forest/dusk \"Forest dusk\" layers [back.png depth 0 png 1 bytes; trees.webp depth 1.5 webp 2048 bytes] parallax -12.5 0 reduced motion off");
    assert_eq!([PictureFormat::Png.word(), PictureFormat::Jpeg.word(), PictureFormat::Webp.word()], ["png", "jpeg", "webp"]);
}

// ---- reading one plugin's folder ------------------------------------------------------------------------

#[test]
fn a_pack_is_read_whole_with_each_layer_looked_at_and_kept_in_the_order_it_was_written() {
    let root = Scratch::new("scenes-pack");
    root.create();
    let dir = folder(&root, "forest");
    put(&dir, "scenes/dawn/sky.png", &png());
    put(&dir, "scenes/dawn/trees.webp", &webp());
    put(&dir, "scenes/dawn/fog.jpg", &jpeg());
    let manifest = manifest("forest", &scene("dawn", "  Forest dawn ", &[("scenes/dawn/sky.png", 0.0), ("scenes/dawn/trees.webp", 1.0), ("scenes/dawn/fog.jpg", 2.5)]));
    let found = read_pack(&manifest, &dir);
    assert!(found.skipped.is_empty(), "{:?}", found.skipped);
    let [scene] = found.scenes.as_slice() else { panic!("one scene: {:?}", found.scenes) };
    assert_eq!((scene.key().as_str(), scene.name.as_str()), ("forest/dawn", "Forest dawn"), "the blanks at the ends of a name are not part of it");
    assert_eq!(scene.parallax, (12.0, 6.0));
    assert_eq!(scene.reduced_motion, ReducedMotion::Off);
    let layers: Vec<(PictureFormat, f32, u64)> = scene.layers.iter().map(|layer| (layer.format, layer.depth, layer.bytes)).collect();
    assert_eq!(layers, [(PictureFormat::Png, 0.0, png().len() as u64), (PictureFormat::Webp, 1.0, webp().len() as u64), (PictureFormat::Jpeg, 2.5, jpeg().len() as u64)], "back to front, as written");
    let inside = fs::canonicalize(&dir).expect("the folder");
    assert!(scene.layers.iter().all(|layer| layer.file.starts_with(&inside) && layer.file.is_file()), "every layer is a file inside the folder: {:?}", scene.layers);
}

#[test]
fn a_scene_with_a_layer_that_is_not_a_picture_is_left_out_with_its_reason_and_the_others_stay() {
    let root = Scratch::new("scenes-bad-layer");
    root.create();
    let dir = folder(&root, "forest");
    put(&dir, "good.png", &png());
    put(&dir, "text.png", b"hello, I am a text file named like a picture");
    put(&dir, "svg.png", b"<svg xmlns='http://www.w3.org/2000/svg'/>");
    fs::create_dir_all(dir.join("folder.png")).expect("a folder with a picture's name");
    let scenes = [
        scene("fine", "Fine", &[("good.png", 0.0)]),
        scene("text", "Text", &[("good.png", 0.0), ("text.png", 1.0)]),
        scene("svg", "Svg", &[("svg.png", 0.0)]),
        scene("missing", "Missing", &[("good.png", 0.0), ("nowhere.png", 1.0)]),
        scene("folder", "Folder", &[("folder.png", 0.0)]),
        scene("last", "Last", &[("good.png", 0.0)]),
    ]
    .concat();
    let found = read_pack(&manifest("forest", &scenes), &dir);
    assert_eq!(keys(&found), ["forest/fine", "forest/last"], "a scene that is left out stops none of the others");
    let why = |scene: &str| found.skipped.iter().find(|skipped| skipped.scene == scene).map(|skipped| skipped.why.clone()).unwrap_or_else(|| panic!("{scene} was not left out: {:?}", found.skipped));
    assert!(why("text").contains("picture `text.png` is not a PNG, JPEG or WebP picture"), "{}", why("text"));
    assert!(why("svg").contains("is not a PNG, JPEG or WebP picture"), "{}", why("svg"));
    assert!(why("missing").contains("picture `nowhere.png` cannot be read: "), "{}", why("missing"));
    assert!(why("folder").contains("picture `folder.png` is not a file"), "{}", why("folder"));
    assert!(found.skipped.iter().all(|skipped| skipped.plugin == "forest"));
    assert_eq!(found.skipped.len(), 4);
}

#[test]
fn a_picture_over_two_mebibytes_and_a_scene_over_eight_are_left_out_and_the_limits_themselves_are_not() {
    let root = Scratch::new("scenes-heavy");
    root.create();
    let dir = folder(&root, "forest");
    heavy(&dir, "exact.png", MAX_PICTURE_BYTES);
    heavy(&dir, "over.png", MAX_PICTURE_BYTES + 1);
    let scenes = [
        scene("exact", "Exact", &[("exact.png", 0.0), ("exact.png", 1.0), ("exact.png", 2.0), ("exact.png", 3.0)]),
        scene("one-over", "One over", &[("over.png", 0.0)]),
        scene("heavy", "Heavy", &[("exact.png", 0.0), ("exact.png", 1.0), ("exact.png", 2.0), ("exact.png", 3.0), ("exact.png", 4.0)]),
    ]
    .concat();
    let found = read_pack(&manifest("forest", &scenes), &dir);
    assert_eq!(keys(&found), ["forest/exact"], "four pictures of exactly two mebibytes are exactly eight");
    let why = |scene: &str| found.skipped.iter().find(|skipped| skipped.scene == scene).expect(scene).why.clone();
    assert!(why("one-over").contains("picture `over.png` is 2097153 bytes (at most 2 MiB allowed)"), "{}", why("one-over"));
    assert!(why("heavy").contains("its pictures weigh more than 8 MiB together"), "{}", why("heavy"));
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_out_of_the_plugins_folder_is_refused_and_one_that_stays_inside_is_read() {
    use std::os::unix::fs::symlink;
    let root = Scratch::new("scenes-links");
    root.create();
    let outside = root.join("outside");
    put(&outside, "secret.png", &png());
    let dir = folder(&root, "forest");
    put(&dir, "real/sky.png", &png());
    symlink("../outside/secret.png", dir.join("out.png")).expect("a link out");
    symlink(&outside, dir.join("scenes")).expect("a folder that is a link out");
    symlink(outside.join("secret.png"), dir.join("absolute.png")).expect("an absolute link out");
    symlink("real/sky.png", dir.join("in.png")).expect("a link that stays inside");
    let scenes = [
        scene("relative", "Relative", &[("out.png", 0.0)]),
        scene("through", "Through", &[("scenes/secret.png", 0.0)]),
        scene("absolute", "Absolute", &[("absolute.png", 0.0)]),
        scene("inside", "Inside", &[("in.png", 0.0)]),
    ]
    .concat();
    let found = read_pack(&manifest("forest", &scenes), &dir);
    assert_eq!(keys(&found), ["forest/inside"]);
    for escaped in ["relative", "through", "absolute"] {
        let why = &found.skipped.iter().find(|skipped| skipped.scene == escaped).expect(escaped).why;
        assert!(why.contains("lies outside the plugin's folder"), "{escaped}: {why}");
    }

    // A plugin's folder that is itself a link (a person keeps their plugins in a repository of their own) is read as the folder it leads to.
    let linked = root.join("linked");
    symlink(&dir, &linked).expect("the folder as a link");
    let found = read_pack(&manifest("forest", &scene("inside", "Inside", &[("in.png", 0.0)])), &linked);
    assert_eq!(keys(&found), ["forest/inside"], "{:?}", found.skipped);
}

#[test]
fn a_path_that_a_manifest_would_not_have_let_through_is_refused_again_when_the_pictures_are_read() {
    let root = Scratch::new("scenes-by-hand");
    root.create();
    let dir = folder(&root, "forest");
    put(&dir, "ok.png", &png());
    put(&root, "other.png", &png());
    // A manifest that was built by hand and not read: the reader does not trust it.
    let mut built = manifest("forest", &scene("by-hand", "By hand", &[("ok.png", 0.0)]));
    let template = built.backgrounds[0].clone();
    for (picture, wanted) in [("../other.png", "must not use"), ("/etc/hosts.png", "must lie inside"), ("ok.gif", "must be a PNG"), ("", "only carries other layers")] {
        let mut spec = template.clone();
        spec.layers[0].picture = picture.to_string();
        built.backgrounds = vec![spec];
        let found = read_pack(&built, &dir);
        assert!(found.scenes.is_empty(), "{picture:?}");
        assert!(found.skipped[0].why.contains(wanted), "{picture:?}: {}", found.skipped[0].why);
    }
    // Nor an id or a name that would break a key or a row.
    for (id, name) in [("a/b", "A"), ("A", "A"), ("", "A"), ("ok", ""), ("ok", "a\nb")] {
        let mut spec = template.clone();
        (spec.id, spec.name) = (id.to_string(), name.to_string());
        built.backgrounds = vec![spec];
        let found = read_pack(&built, &dir);
        assert!(found.scenes.is_empty(), "{id:?} {name:?}");
        assert!(found.skipped[0].why.contains("is not a plain one"), "{id:?} {name:?}: {}", found.skipped[0].why);
    }
    // Numbers that a manifest's reader would have refused are held to the ends and never go to the window as they are.
    let mut spec = template.clone();
    spec.layers[0].depth = f32::NAN;
    spec.parallax = PluginParallax { x: f32::INFINITY, y: -1000.0 };
    built.backgrounds = vec![spec];
    let found = read_pack(&built, &dir);
    assert_eq!(found.scenes[0].layers[0].depth, 0.0);
    assert_eq!(found.scenes[0].parallax, (0.0, -MAX_PARALLAX));
}

#[test]
fn a_folder_that_cannot_be_read_leaves_every_scene_of_the_plugin_out_with_one_reason() {
    let root = Scratch::new("scenes-no-folder");
    root.create();
    let manifest = manifest("forest", &[scene("a", "A", &[("a.png", 0.0)]), scene("b", "B", &[("b.png", 0.0)])].concat());
    let found = read_pack(&manifest, &root.join("not-there"));
    assert!(found.scenes.is_empty());
    assert_eq!(found.skipped.iter().map(|skipped| skipped.scene.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    assert!(found.skipped.iter().all(|skipped| skipped.why.starts_with("its folder cannot be read: ")), "{:?}", found.skipped);
    let program = parse_manifest("id = \"forest\"\nname = \"Forest\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n", "forest").expect("a plugin with a program and no scene");
    assert_eq!(read_pack(&program, &root), Found::default(), "a plugin with no scene gives none and says nothing");
}

// ---- which plugins give scenes --------------------------------------------------------------------------

#[test]
fn only_a_plugin_that_is_on_and_approved_as_it_stands_gives_scenes_in_the_order_of_the_ids() {
    let root = Scratch::new("scenes-on");
    root.create();
    for id in ["zeta", "alpha", "off", "unapproved", "edited"] {
        let dir = plugin(&root, id, &scene("one", &format!("One of {id}"), &[("a.png", 0.0)]));
        put(&dir, "a.png", &png());
    }
    let approvals_before_the_edit = approved(&root, &["zeta", "alpha", "off", "edited"]);
    // `edited` is changed after the person approved it: what is on the disk is no longer what was approved.
    let edited = root.join("edited").join("plugin.toml");
    let mut text = fs::read_to_string(&edited).expect("the manifest");
    text.push_str("# a line that a plugin added after it was approved\n");
    fs::write(&edited, text).expect("the edit");

    let enabled = on(&["zeta", "alpha", "unapproved", "edited", "not-a-folder", "../escape", "", "Alpha", "zeta"]);
    let found = scenes_on(&root, &enabled, &approvals_before_the_edit, false);
    assert_eq!(keys(&found), ["alpha/one", "zeta/one"], "on and approved as it stands, by the order of the ids and not of the file: {:?}", found.skipped);
    assert!(found.skipped.is_empty(), "a plugin that is not given is not a scene that was left out: {:?}", found.skipped);

    assert_eq!(scenes_on(&root, &enabled, &approvals_before_the_edit, true), Found::default(), "safe mode: no plugin is on");
    assert_eq!(keys(&scenes_on(&root, &on(&["off"]), &approvals_before_the_edit, false)), ["off/one"], "turned on, it gives them");
    assert_eq!(scenes_on(&root, &[], &approvals_before_the_edit, false), Found::default(), "turned off, it gives none");
    assert_eq!(scenes_on(&root.join("nowhere"), &enabled, &approvals_before_the_edit, false), Found::default(), "no folder of plugins");
}

#[test]
fn a_plugin_with_a_program_gives_its_scenes_as_one_with_none_does_and_one_that_gives_none_is_not_looked_into() {
    let root = Scratch::new("scenes-both-kinds");
    root.create();
    let dir = plugin(&root, "data", &scene("d", "D", &[("a.png", 0.0)]));
    put(&dir, "a.png", &png());
    let both = root.join("both");
    fs::create_dir_all(&both).expect("the folder");
    fs::write(
        both.join("plugin.toml"),
        format!("id = \"both\"\nname = \"Both\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\ncapabilities = [\"places\"]\n[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n{}", scene("b", "B", &[("a.png", 0.0)])),
    )
    .expect("the manifest");
    put(&both, "a.png", &jpeg());
    let plain = root.join("plain");
    fs::create_dir_all(&plain).expect("the folder");
    fs::write(plain.join("plugin.toml"), "id = \"plain\"\nname = \"Plain\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n").expect("the manifest");
    let broken = root.join("broken");
    fs::create_dir_all(&broken).expect("the folder");
    fs::write(broken.join("plugin.toml"), "this is not a manifest [[").expect("the manifest");
    let approvals = approved(&root, &["data", "both", "plain"]);
    let found = scenes_on(&root, &on(&["data", "both", "plain", "broken"]), &approvals, false);
    assert_eq!(keys(&found), ["both/b", "data/d"]);
}

// ---- nothing goes over a wire ---------------------------------------------------------------------------

#[test]
fn nothing_of_a_scene_goes_over_the_wire_the_summary_of_a_plugin_that_gives_scenes_has_the_keys_of_any_other() {
    let root = Scratch::new("scenes-wire");
    root.create();
    let t0 = Instant::now();
    let mut found_plugins = Vec::new();
    let mut approvals = ApprovalStore::default();
    let texts = [
        ("with-scenes", manifest_text("with-scenes", &scene("d", "D", &[("a.png", 0.0)]))),
        // It says the same word as the other one does, so that the two summaries are the same but for the scenes (a summary has `capabilities` only where a plugin declares some).
        ("without", "id = \"without\"\nname = \"Without\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\ncapabilities = [\"places\"]\n".to_string()),
    ];
    for (id, text) in &texts {
        let dir = root.join(id);
        fs::create_dir_all(&dir).expect("the folder");
        fs::write(dir.join("plugin.toml"), text).expect("the manifest");
        let found = discover_one(id, &dir);
        approvals.approve(id, found.manifest_sha256.as_deref().expect("a manifest"), "test", 1);
        found_plugins.push(found);
    }
    let mut engine = Engine::new(Budgets::default(), root.to_path_buf(), None, true);
    let enabled: HashSet<String> = texts.iter().map(|(id, _)| id.to_string()).collect();
    let _ = engine.sync(found_plugins.clone(), &enabled, &approvals, &BTreeMap::new(), t0);
    let summaries = engine.summaries();
    let keys_of = |id: &str| -> Vec<String> {
        let summary = summaries.iter().find(|summary| summary.id == id).unwrap_or_else(|| panic!("{id} is listed"));
        serde_json::to_value(summary).expect("a summary is json").as_object().expect("an object").keys().cloned().collect()
    };
    assert_eq!(keys_of("with-scenes"), keys_of("without"), "a summary says the same things of a plugin that gives scenes, and carries none of them");
    assert!(keys_of("with-scenes").iter().all(|key| !key.contains("scene") && !key.contains("background")));

    let wire = crate::testkit::tree::read("core/src/wire.rs").to_lowercase();
    assert!(!wire.contains("scene") && !wire.contains("backgrounds"), "the wire's own file names no scene: a scene is read where the window is");
}
