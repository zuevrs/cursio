//! The copy of a plugin: its own id and folder, what goes with it and what does not, what stops it, and what a stop leaves behind.

use super::copy::{copy_id, copy_name, make, renamed, tidy_unfinished};
use super::support::{Kind, home, plugin, snapshot};
use crate::plugin_host::{self, ApprovalStore};
use std::fs;

const CODE: &str = "-- a demo\nfunction ground_for(project) return { scene = \"dawn\" } end\n";

fn scenes() -> [(&'static str, &'static str); 2] {
    [("dawn", "img/dawn.png"), ("dusk", "img/dusk.png")]
}

fn names_in(folder: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder).expect("the folder").flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn a_copy_is_a_plugin_of_its_own_and_takes_nothing_that_the_original_was_given() {
    let home = home("customize-copy");
    let original = plugin(&home.places.plugins_dir, "demo", Kind::Luau(CODE), &scenes());
    // What the original was given: an approval, a turn-on, a word of its own table and something that it stored.
    let found = plugin_host::discover_one("demo", &original);
    let mut approvals = ApprovalStore::default();
    approvals.approve("demo", found.manifest_sha256.as_deref().expect("a manifest that read"), "test", 1);
    approvals.save(&home.places.data_dir).expect("the approval is kept");
    let config = home.root().join("config.toml");
    fs::write(&config, "[plugins]\nenabled = [\"demo\"]\n\n[plugin.demo]\nparallax = \"deep\"\n").expect("the settings file");
    let stored = plugin_host::plugin_kv_path(&home.places.data_dir, "demo");
    fs::create_dir_all(stored.parent().expect("a folder of its own")).expect("the folder of what it stored");
    fs::write(&stored, "{\"word\":\"kept\"}").expect("what it stored");
    let (before, data_before, config_before) = (snapshot(&original), snapshot(&home.places.data_dir), fs::read(&config).expect("the settings"));

    let copied = make(&original, "demo", &home.places).expect("the copy is made");

    assert_eq!(copied.dir, home.places.plugins_dir.join(&copied.id), "its folder is its id");
    assert_ne!(copied.id, "demo");
    assert!(copied.name.starts_with("Demo") && copied.name.contains("copy"), "its name says what it is: {}", copied.name);
    assert_eq!(snapshot(&original), before, "the original is read and not touched");
    assert_eq!(snapshot(&home.places.data_dir), data_before, "no approval, no stored word and no note was written");
    assert_eq!(fs::read(&config).expect("the settings"), config_before, "and no word of the settings file");
    let copy = plugin_host::discover_one(&copied.id, &copied.dir);
    let manifest = copy.manifest.as_ref().expect("the copy reads as a plugin");
    assert_eq!((manifest.id.as_str(), manifest.name.as_str()), (copied.id.as_str(), copied.name.as_str()));
    let approvals = ApprovalStore::load(&home.places.data_dir);
    assert!(!approvals.is_approved(&copied.id, copy.manifest_sha256.as_deref(), copy.run_sha256.as_deref()), "it asks for a review as a plugin just put there does");
    assert!(!approvals.plugins.contains_key(&copied.id));
    assert!(!plugin_host::plugin_data_dir(&home.places.data_dir, &copied.id).exists(), "it has stored nothing");
    // The files are the original's, whole, but for the manifest, which says another id and name.
    let made = snapshot(&copied.dir);
    for (path, bytes) in before.iter().filter(|(path, _)| path != "plugin.toml") {
        assert!(made.iter().any(|(there, same)| there == path && same == bytes), "{path} is copied whole");
    }
    assert_eq!(made.len(), before.len(), "and it has no file that the original has not");
    assert_eq!(copy.run_sha256, found.run_sha256, "the code that it holds is the code that the original holds");
}

#[test]
fn the_next_copy_takes_the_next_id_and_an_id_that_anything_stands_under_is_passed_over() {
    let home = home("customize-ids");
    let original = plugin(&home.places.plugins_dir, "demo", Kind::Scenes, &scenes());
    let first = make(&original, "demo", &home.places).expect("a first copy");
    let second = make(&original, "demo", &home.places).expect("a second copy");
    assert_ne!(first.id, second.id);
    assert_ne!(first.name, second.name, "the list of plugins tells the copies apart");
    assert_ne!(first.dir, second.dir);
    // Each id from the third on has something under it that is not a plugin's folder of that exact name.
    fs::create_dir_all(home.places.plugins_dir.join("DEMO-COPY-3")).expect("a folder of another case");
    fs::create_dir_all(plugin_host::plugin_data_dir(&home.places.data_dir, "demo-copy-4")).expect("what an earlier plugin stored");
    let mut approvals = ApprovalStore::default();
    approvals.approve("demo-copy-5", "abc", "test", 1);
    approvals.save(&home.places.data_dir).expect("an approval is kept");
    fs::write(home.root().join("config.toml"), "[plugins]\nenabled = [\"demo-copy-6\"]\n").expect("the settings file");
    let next = make(&original, "demo", &home.places).expect("a copy past all of them");
    assert_eq!(next.id, "demo-copy-7", "none of those is the copy's, so that nothing of an earlier plugin is");
    assert!(next.dir.join("plugin.toml").is_file());
}

#[cfg(unix)]
#[test]
fn links_secrets_and_the_folders_of_tools_stay_behind_and_are_counted() {
    let home = home("customize-left-behind");
    let original = plugin(&home.places.plugins_dir, "demo", Kind::Luau(CODE), &scenes());
    let outside = home.root().join("outside.txt");
    fs::write(&outside, "not for the copy").expect("a file outside");
    std::os::unix::fs::symlink(&outside, original.join("out-link")).expect("a link out");
    std::os::unix::fs::symlink("init.luau", original.join("in-link.luau")).expect("a link in");
    for (name, body) in [(".env", "KEY=1"), ("token.json", "{}"), ("my_secret.txt", "x"), ("key.pem", "x"), ("id_rsa", "x"), ("token_scanner.py", "print(1)")] {
        fs::write(original.join(name), body).expect("a file");
    }
    fs::create_dir_all(original.join(".git")).expect("a tool's folder");
    fs::write(original.join(".git").join("config"), "x").expect("a file of it");

    let copied = make(&original, "demo", &home.places).expect("the copy is made");

    let kept: Vec<String> = snapshot(&copied.dir).into_iter().map(|(path, _)| path).collect();
    for gone in [".env", "token.json", "my_secret.txt", "key.pem", "id_rsa", ".git/config", "out-link", "in-link.luau"] {
        assert!(!kept.iter().any(|path| path == gone), "{gone} stays behind");
    }
    assert!(kept.iter().any(|path| path == "token_scanner.py"), "a source file named for a secret is code, and goes with the plugin");
    assert!(fs::symlink_metadata(copied.dir.join("out-link")).is_err() && fs::symlink_metadata(copied.dir.join("in-link.luau")).is_err(), "a link is not made again");
    assert_eq!(copied.left_out.count, 8, "each of the eight is counted once, a folder as one");
    assert_eq!(copied.left_out.first.as_deref(), Some(".env"), "and the first, by name, is told");
    assert_eq!(fs::read(&outside).expect("the file outside"), b"not for the copy", "what a link led to is as it was");
}

#[test]
fn a_folder_that_is_too_big_is_refused_and_no_folder_of_the_copy_is_left() {
    let home = home("customize-too-big");
    let original = plugin(&home.places.plugins_dir, "demo", Kind::Scenes, &scenes());
    let big = fs::File::create(original.join("big.bin")).expect("a big file");
    big.set_len(crate::plugin_install::MAX_SINGLE_FILE_BYTES + 1).expect("its length");
    let why = make(&original, "demo", &home.places).expect_err("a file over the cap");
    assert!(why.contains("big.bin"), "the file is named: {why}");
    assert_eq!(names_in(&home.places.plugins_dir), ["demo"], "neither a copy nor the folder that it was made in is left");
}

#[test]
fn a_manifest_that_does_not_read_is_not_copied_and_the_folder_of_the_plugins_is_not_copied_into_itself() {
    let home = home("customize-refused");
    let broken = home.places.plugins_dir.join("broken");
    fs::create_dir_all(&broken).expect("a folder");
    fs::write(broken.join("plugin.toml"), "id = [unclosed").expect("a manifest that does not read");
    assert!(make(&broken, "broken", &home.places).is_err());
    assert!(make(home.root(), "demo", &home.places).is_err(), "a folder that holds the place of the plugins is refused");
    assert_eq!(names_in(&home.places.plugins_dir), ["broken"], "nothing was left by either");
}

#[test]
fn a_copy_that_a_program_that_is_gone_left_half_made_is_taken_away_and_one_that_is_being_made_is_not() {
    let home = home("customize-tidy");
    let plugins = &home.places.plugins_dir;
    let gone = plugins.join(".customize-2000000000-1-1");
    let mine = plugins.join(format!(".customize-{}-1-2", std::process::id()));
    let odd = plugins.join(".customize-not-a-number-1-3");
    let plain = plugins.join("demo");
    for folder in [&gone, &mine, &odd, &plain] {
        fs::create_dir_all(folder).expect("a folder");
        fs::write(folder.join("half.txt"), "x").expect("a file");
    }
    tidy_unfinished(plugins);
    assert!(!gone.exists(), "begun by a program that is not running");
    assert!(mine.exists() && odd.exists() && plain.exists(), "a running program's, a name that is not one of ours, and a plugin are left");
    // A copy that is made after a stop is not in the way of what the stop left.
    let original = plugin(plugins, "other", Kind::Scenes, &scenes());
    fs::create_dir_all(plugins.join(".customize-2000000000-9-9")).expect("another half");
    make(&original, "other", &home.places).expect("a copy is made");
    assert!(!plugins.join(".customize-2000000000-9-9").exists(), "and it tidied what was left");
}

#[test]
fn the_manifest_of_a_copy_says_its_own_id_and_name_and_keeps_the_rest_as_it_was() {
    let text = "# my plugin\nid = \"demo\" # the id\nname = \"Demo\"\nversion = \"0.1.0\"\n\n[engines]\ncursio = \"0.1.0-alpha.6\"\n";
    let out = renamed(text, "demo-copy", "Demo (copy)").expect("it is renamed");
    assert!(out.starts_with("# my plugin\n"), "{out}");
    assert!(out.contains("id = \"demo-copy\" # the id"), "a note on a line stays: {out}");
    assert!(out.contains("[engines]\ncursio = \"0.1.0-alpha.6\""), "{out}");
    // A manifest that has neither is given both, in the table that holds the top keys and not in the one that follows.
    let given = renamed("version = \"1\"\n\n[engines]\ncursio = \"x\"\n", "a-copy", "A (copy)").expect("they are added");
    let table: toml::Table = toml::from_str(&given).expect("it still reads");
    assert_eq!((table.get("id").and_then(|id| id.as_str()), table.get("name").and_then(|name| name.as_str())), (Some("a-copy"), Some("A (copy)")), "{given}");
    assert!(renamed("id = [unclosed", "a", "A").is_err());
}

#[test]
fn the_id_of_a_copy_keeps_to_what_an_install_takes_and_to_forty_letters() {
    let free = |_: &str| false;
    assert_eq!(copy_id("demo", &free).expect("an id"), ("demo-copy".to_string(), 1));
    assert_eq!(copy_id("my_demo", &free).expect("an id").0, "my-demo-copy", "a `_` is a `-`");
    let long = "a".repeat(40);
    let (id, number) = copy_id(&long, &free).expect("an id");
    assert_eq!(number, 1);
    assert!(id.len() <= 40 && plugin_host::is_valid_plugin_id(&id) && id.ends_with("-copy"), "{id}");
    let (second, number) = copy_id(&long, &|taken| taken == id).expect("an id");
    assert_eq!(number, 2);
    assert!(second.len() <= 40 && second != id && second.ends_with("-copy-2"), "{second}");
    assert!(copy_id("demo", &|_| true).expect_err("no id is left").contains("99"));
}

#[test]
fn the_name_of_a_copy_is_the_originals_with_an_ending_and_still_fits_a_name() {
    assert_ne!(copy_name("Demo", 1), copy_name("Demo", 2));
    assert!(copy_name("Demo", 1).starts_with("Demo") && copy_name("Demo", 12).starts_with("Demo"));
    let long = copy_name(&"x".repeat(300), 3);
    assert!(long.chars().count() <= plugin_host::MAX_NAME_LETTERS && long.contains("copy 3"), "{long}");
}
