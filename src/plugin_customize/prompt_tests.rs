//! The draft that waits in the composer, and the reading of what a plugin is made of that it rests on: it points at the copy alone, ends where the person's words begin, and says where an agent cannot change a program.

use super::copy::Left;
use super::prompt::{Source, prompt, source_of};
use super::support::{Kind, home, plugin};
use crate::plugin_host::places;
use crate::plugin_proto::PluginManifest;
use std::fs;
use std::path::Path;

fn manifest_of(dir: &Path) -> PluginManifest {
    crate::plugin_host::discover_one(dir.file_name().and_then(|name| name.to_str()).expect("a folder name"), dir).manifest.expect("a manifest that reads")
}

const ELF: [u8; 8] = [0x7f, b'E', b'L', b'F', 2, 1, 1, 0];

/// A plugin that is a program: `run` names `program`, and the file is written with `bytes`.
fn program(plugins: &Path, id: &str, extra: &str, program: &str, bytes: &[u8]) -> std::path::PathBuf {
    let dir = plugins.join(id);
    fs::create_dir_all(&dir).expect("a folder");
    fs::write(dir.join("plugin.toml"), format!("id = \"{id}\"\nname = \"Prog\"\nversion = \"1.0.0\"\nrun = [\"{program}\"]\n{extra}")).expect("a manifest");
    fs::write(dir.join(program), bytes).expect("the program");
    dir
}

#[test]
fn what_a_plugin_is_made_of_is_read_from_its_manifest_and_its_folder() {
    let home = home("customize-source");
    let plugins = &home.places.plugins_dir;
    let luau = plugin(plugins, "luau-one", Kind::Luau("-- code\n"), &[("dawn", "img/dawn.png")]);
    let scenes = plugin(plugins, "scenes-one", Kind::Scenes, &[("dawn", "img/dawn.png")]);
    assert_eq!(source_of(&manifest_of(&luau), &luau), Source::Luau);
    assert_eq!(source_of(&manifest_of(&scenes), &scenes), Source::Scenes);

    let script = program(plugins, "script-one", "", "main.py", b"#!/usr/bin/env python3\nprint(1)\n");
    assert_eq!(source_of(&manifest_of(&script), &script), Source::Program, "a script is its own source");

    let built = program(plugins, "built-one", "", "tool", &ELF);
    assert_eq!(source_of(&manifest_of(&built), &built), Source::Built { file: "tool".to_string() }, "a program with nothing to make it from");

    let with_source = program(plugins, "source-one", "", "tool", &ELF);
    fs::write(with_source.join("main.rs"), "fn main() {}\n").expect("the source");
    assert_eq!(source_of(&manifest_of(&with_source), &with_source), Source::Program, "its source is beside it");

    let with_build = program(plugins, "build-one", "build = [\"make\"]\n", "tool", &ELF);
    assert_eq!(source_of(&manifest_of(&with_build), &with_build), Source::Program, "a build makes it, so there is something that it is made from");
}

#[test]
fn the_draft_points_at_the_copy_and_never_at_the_original_and_ends_where_the_persons_words_begin() {
    let home = home("customize-prompt");
    let copy = home.places.plugins_dir.join("demo-copy");
    let original_folder = home.places.plugins_dir.join("demo");
    for source in [Source::Luau, Source::Scenes, Source::Program, Source::Built { file: "tool".to_string() }] {
        let draft = prompt("Demo (copy)", &copy, "Demo", &source, &Left::default());
        assert!(draft.contains(&copy.display().to_string()), "the copy is named");
        // The copy's folder is the original's name and more (`demo-copy`): what is looked for is the original's path where the copy's is not.
        let apart = draft.replace(&copy.display().to_string(), "");
        assert!(!apart.contains(&original_folder.display().to_string()), "the original's folder is not");
        assert!(draft.ends_with(' ') && !draft.ends_with("\n"), "it stops in the middle of a sentence, for the person to go on: {draft:?}");
        assert!(draft.contains("cursio plugin --skill") && draft.contains("cursio plugin check"), "the guide and the check are named");
    }
}

#[test]
fn the_draft_names_the_places_of_the_table_for_a_plugin_that_runs_in_the_window() {
    let copy = Path::new("/work/plugins/demo-copy");
    for source in [Source::Luau, Source::Scenes] {
        let draft = prompt("Demo (copy)", copy, "Demo", &source, &Left::default());
        for place in places::TABLE.iter() {
            assert!(draft.contains(place.id), "{} is a place that the plugin may fill", place.id);
        }
    }
}

#[test]
fn a_program_with_no_source_is_told_to_the_agent_before_it_looks_and_what_was_left_out_is_told_once() {
    let copy = Path::new("/work/plugins/demo-copy");
    let built = prompt("Demo (copy)", copy, "Demo", &Source::Built { file: "tool".to_string() }, &Left::default());
    assert!(built.contains("`tool`"), "the program is named: {built}");
    let plain = prompt("Demo (copy)", copy, "Demo", &Source::Luau, &Left::default());
    assert!(!plain.contains("`tool`"), "only a plugin that holds such a program says so");
    let left = Left { count: 3, first: Some(".env".to_string()) };
    let told = prompt("Demo (copy)", copy, "Demo", &Source::Luau, &left);
    assert!(told.contains(".env") && told.contains('3'), "{told}");
    assert!(!plain.contains(".env"), "nothing is said where nothing was left out");
}
