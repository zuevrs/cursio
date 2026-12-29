//! The walk of a Luau copy of an example that comes with the app, from the press to the choice that is given back: the copy is made beside the person's own things and changes none of them, what an agent
//! changes in it is judged by what it changed, only a change of look by data is shown before the review, and what cannot be a plugin shows nothing and gives the choice back. The examples are the ones of
//! the repository as the bundle holds them (`bundled`), in folders that go away with the test; nothing of any plugin is turned on, and an agent is stood in for by the files that it would write.

use super::Places;
use super::choice::mend;
use super::copy::renamed;
use super::record;
use super::start::change;
use super::support::{Home, home, snapshot};
use super::trial::read;
use super::verdict::{Because, Verdict, judge};
use crate::config::{Config, ThreadBackground};
use crate::plugin_host::discover_one;
use crate::plugin_proto::{MAX_MANIFEST_BYTES, PluginManifest};
use crate::testkit::picture_heads;
use crate::testkit::plugin_folders::{bundled, plugins};
use std::fs;
use std::path::{Path, PathBuf};

/// What the person has chosen for the Thread's background, and what they have set for the plugin of the app that gives it: their file, as they wrote it.
const SETTINGS: &str = "# my settings\ntheme = \"nord\"\nthread_background = \"open-scenes/halftone-dawn\"\n\n[plugin.open-scenes]\nparallax = \"deep\"\n";

/// A scene that an agent adds to a copy, and the picture that it names (`img/night-copy.png`).
const NIGHT: &str = "\n[[backgrounds]]\nid = \"night-copy\"\nname = \"Night\"\n[[backgrounds.layers]]\npicture = \"img/night-copy.png\"\ndepth = 0\n";

/// A computer with the app's own folder of plugins beside the person's, and the example in it as the bundle holds it.
struct Walk {
    home: Home,
    original: PathBuf,
}

impl Walk {
    fn places(&self) -> &Places {
        &self.home.places
    }

    fn settings(&self) -> PathBuf {
        self.home.root().join("config.toml")
    }
}

/// The example `id` of the repository, put in the app's folder of a computer of its own.
fn walk(name: &str, id: &str) -> Walk {
    let mut home = home(name);
    let app = home.root().join("app-plugins");
    let original = app.join(id);
    bundled(&plugins().join(id), &original);
    home.places.included = Some(app);
    Walk { home, original }
}

/// The ids of the scenes that a plugin's folder gives as the window reads them, and how many scenes the window had to leave out.
fn scenes_of(id: &str, dir: &Path) -> (Vec<String>, usize) {
    let manifest: PluginManifest = discover_one(id, dir).manifest.unwrap_or_else(|why| panic!("{id} reads: {why}"));
    let found = crate::plugin_scenes::read_pack(&manifest, dir);
    (found.scenes.into_iter().map(|scene| scene.id).collect(), found.skipped.len())
}

/// Whether `path`, as a snapshot spells it (below the folder that was looked at), is `prefix` or below it, whatever the system's separator is.
fn is_below(path: &str, prefix: &str) -> bool {
    let path = path.replace('\\', "/");
    path == prefix || path.starts_with(&format!("{prefix}/"))
}

#[test]
fn the_example_of_the_app_is_copied_beside_the_persons_own_things_and_none_of_them_is_touched() {
    let walk = walk("walk-copy", "open-scenes");
    let places = walk.places().clone();
    // What is the person's: a folder of their own where the first copy would stand, a loose file, their settings, and a word that another plugin stored.
    let mine = places.plugins_dir.join("open-scenes-copy");
    fs::create_dir_all(&mine).expect("a folder of their own");
    fs::write(mine.join("mine.txt"), "mine\n").expect("a file of their own");
    fs::write(places.plugins_dir.join("notes.txt"), "my notes\n").expect("a loose file");
    fs::write(walk.settings(), SETTINGS).expect("the settings file");
    let kept = places.data_dir.join("plugins").join("another");
    fs::create_dir_all(&kept).expect("what another plugin stored");
    fs::write(kept.join("kv.json"), "{\"word\":\"kept\"}").expect("a stored word");
    let (before, example_before) = (snapshot(walk.home.root()), snapshot(&walk.original));

    let started = change(&places, &walk.original, "open-scenes", "Open Scenes", "open-scenes/halftone-dawn").expect("the example is copied");

    assert_eq!(started.id, "open-scenes-copy-2", "the name that stands is theirs, and the copy takes the next");
    assert_eq!(started.dir, places.plugins_dir.join("open-scenes-copy-2"));
    assert_eq!(snapshot(&walk.original), example_before, "the example is read and never touched");
    // What was there is as it was, byte for byte; what is new is the copy's folder and its note, and nothing else.
    let after = snapshot(walk.home.root());
    for (path, bytes) in &before {
        assert!(after.iter().any(|(there, same)| there == path && same == bytes), "{path} is as it was");
    }
    let note = "data/plugins/.customize/open-scenes-copy-2.json";
    let added: Vec<&String> = after.iter().map(|(path, _)| path).filter(|path| !before.iter().any(|(old, _)| old == *path)).collect();
    assert!(!added.is_empty() && added.iter().all(|path| is_below(path, "plugins/open-scenes-copy-2") || is_below(path, note)), "only the copy and its note are new: {added:?}");
    assert!(added.iter().any(|path| is_below(path, note)), "the note is kept");

    // The copy holds the example's files whole, but for the manifest, and reads as the example does under its own id and name.
    let made = snapshot(&started.dir);
    assert_eq!(made.len(), example_before.len(), "it has every file of the example and none that the example has not");
    for (path, bytes) in example_before.iter().filter(|(path, _)| path != "plugin.toml") {
        assert!(made.iter().any(|(there, same)| there == path && same == bytes), "{path} is copied whole");
    }
    let (was, copy) = (discover_one("open-scenes", &walk.original), discover_one(&started.id, &started.dir));
    let (was_manifest, copy_manifest) = (was.manifest.as_ref().expect("the example reads"), copy.manifest.as_ref().expect("the copy reads"));
    assert_eq!((copy_manifest.id.as_str(), copy_manifest.name.as_str()), (started.id.as_str(), started.name.as_str()));
    assert_eq!(copy.run_sha256, was.run_sha256, "it holds the code that the example holds");
    assert_eq!(scenes_of(&started.id, &started.dir), scenes_of("open-scenes", &walk.original), "and gives the scenes that the example gives, none left out");
    assert!(!was_manifest.backgrounds.is_empty());
    assert_eq!(judge(Some(("open-scenes", &walk.original)), &started.id, &started.dir), Verdict::Same, "nothing is changed yet");
    assert!(read(&places, &[]).is_empty(), "and there is nothing to show");

    // The settings of the example are the example's: the copy has none, and the file that holds them is not written.
    let config = Config::parse(SETTINGS).expect("the settings read");
    assert_eq!(crate::plugin_scenes::setting_word(&config, "open-scenes", "parallax").as_deref(), Some("deep"));
    assert_eq!(crate::plugin_scenes::setting_word(&config, &started.id, "parallax"), None, "the copy starts from what its manifest says");
    // The note says where the copy came from, and the example is found where the app keeps it.
    let note = record::load(&places.data_dir, &started.id).expect("the note is kept");
    assert_eq!((note.from.as_str(), note.background.as_str()), ("open-scenes", "open-scenes/halftone-dawn"));
    assert_eq!(places.folder_of("open-scenes"), Some(walk.original.clone()));
}

#[test]
fn every_luau_example_of_the_repository_is_copied_whole_and_gives_the_scenes_of_its_original() {
    let mut seen = Vec::new();
    for entry in fs::read_dir(plugins()).expect("the plugins of the repository").flatten() {
        let (id, folder) = (entry.file_name().to_string_lossy().into_owned(), entry.path());
        if !folder.join("plugin.toml").is_file() || !discover_one(&id, &folder).manifest.is_ok_and(|manifest| manifest.is_luau()) {
            continue;
        }
        let walk = walk(&format!("walk-each-{id}"), &id);
        let started = change(walk.places(), &walk.original, &id, &id, "glyphs").unwrap_or_else(|why| panic!("{id} is not copied: {why}"));
        assert_eq!(judge(Some((&id, &walk.original)), &started.id, &started.dir), Verdict::Same, "{id}: the copy is the example but for its id and name");
        assert_eq!(scenes_of(&started.id, &started.dir), scenes_of(&id, &walk.original), "{id}: the same scenes, none left out");
        assert_eq!(discover_one(&started.id, &started.dir).run_sha256, discover_one(&id, &walk.original).run_sha256, "{id}: it holds the code that the example holds");
        seen.push(id);
    }
    assert!(seen.len() >= 5, "the repository keeps Luau examples: {seen:?}");
    assert!(seen.iter().any(|id| id == "open-scenes"), "and the one that the app carries is among them: {seen:?}");
}

#[test]
fn an_agents_change_is_judged_by_what_it_changed_and_only_a_change_of_look_is_shown_before_the_review() {
    let mut home = home("walk-edits");
    let app = home.root().join("app-plugins");
    let original = crate::plugin_scaffold_visual::scaffold_luau_in(&app, "starter", None).expect("the template is written");
    home.places.included = Some(app);
    let places = home.places.clone();
    let started = change(&places, &original, "starter", "Starter", "glyphs").expect("the example is copied");
    let (id, dir) = (started.id.clone(), started.dir.clone());
    let note = record::load(&places.data_dir, &id).expect("the note is kept");
    let (manifest, code) = (fs::read_to_string(dir.join("plugin.toml")).expect("the manifest"), fs::read_to_string(dir.join("init.luau")).expect("the code"));
    let (base, example_before) = (format!("{manifest}{NIGHT}"), snapshot(&original));
    let on_copy = ThreadBackground::Scene(format!("{id}/night-copy"));
    let judged = || judge(Some(("starter", &original)), &id, &dir);
    let shown = || read(&places, &[]).into_iter().map(|scene| (scene.plugin, scene.id)).collect::<Vec<_>>();
    // What an agent writes: a file of the copy, and the picture that a scene of its own names.
    let write = |file: &str, text: &str| fs::write(dir.join(file), text).expect("the agent writes a file");
    let restore = || {
        write("plugin.toml", &base);
        write("init.luau", &code);
    };
    fs::write(dir.join("img").join("night-copy.png"), picture_heads::png(160, 100)).expect("the agent paints a picture");

    assert_eq!(judged(), Verdict::Same, "nothing is changed yet, and the picture alone is no change that a plugin has");
    assert!(shown().is_empty());

    // The agent gives the copy a scene: a change of look by data, which the card may show beside the example's, and a choice on it stands.
    write("plugin.toml", &base);
    assert_eq!(judged(), Verdict::Visual { scenes: vec!["night-copy".to_string()] });
    assert_eq!(shown(), [(id.clone(), "night-copy".to_string())], "only the scene that is new");
    assert_eq!(mend(&places, &note, &on_copy), None, "the copy gives it, so a choice on it is left alone");

    // It adds code of its own: that waits for the review, and nothing of the copy is shown before it.
    write("init.luau", &format!("{code}\ncursio.place{{ place = \"pane.chip\", data = {{ text = \"mine\" }} }}\n"));
    assert_eq!(judged(), Verdict::Review(vec![Because::Code]));
    assert!(shown().is_empty(), "code is looked at by the review and by nothing before");
    restore();

    // What cannot be a plugin shows nothing, and the choice that was on the copy goes back to what it was before the copy was made.
    let too_big = format!("{base}\n# {}\n", "x".repeat(MAX_MANIFEST_BYTES));
    let invalid: Vec<(&str, Box<dyn Fn() + '_>)> = vec![
        ("a manifest that does not read", Box::new(|| write("plugin.toml", "id = \n"))),
        ("a scene that names a picture that is not there", Box::new(|| write("plugin.toml", &base.replace("img/night-copy.png", "img/none.png")))),
        ("the code taken away", Box::new(|| fs::remove_file(dir.join("init.luau")).expect("the code goes"))),
        ("a manifest bigger than a manifest may be", Box::new(|| write("plugin.toml", &too_big))),
        ("an id that is not the folder's", Box::new(|| write("plugin.toml", &renamed(&base, "other", "Other").expect("the manifest reads")))),
    ];
    for (what, edit) in &invalid {
        edit();
        assert!(matches!(judged(), Verdict::Broken(_)), "{what}: {:?}", judged());
        assert!(shown().is_empty(), "{what}: nothing is shown of it");
        assert_eq!(mend(&places, &note, &on_copy), Some(ThreadBackground::Glyphs), "{what}: the choice on the copy goes back");
        assert_eq!(mend(&places, &note, &ThreadBackground::Scene("starter/other".to_string())), None, "{what}: a choice that is not on the copy is left");
        restore();
    }
    assert_eq!(judged(), Verdict::Visual { scenes: vec!["night-copy".to_string()] }, "the agent mends it, and it is a change of look again");

    // The person puts the copy away: the choice on it goes back, and the note stays until that is written.
    fs::remove_dir_all(&dir).expect("the copy is put away");
    assert_eq!(mend(&places, &note, &on_copy), Some(ThreadBackground::Glyphs));
    assert!(shown().is_empty());
    assert!(record::load(&places.data_dir, &id).is_some(), "the note stays until the choice is written back");
    assert_eq!(snapshot(&original), example_before, "whatever the agent did, the example is as it was");
    assert!(!home.root().join("config.toml").exists(), "and no settings file was made");
}
