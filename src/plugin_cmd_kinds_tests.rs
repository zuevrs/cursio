//! What `cursio plugin enable` says of a plugin by what it holds that runs: scenes alone (nothing runs), Luau code, a program, and a package of scenes with code too, which is told by its code. The warning
//! that code carries is not said of a plugin that has none, the places that only code could fill are not said of it, and nothing is built for it. Nothing here starts a program.

use super::*;
use crate::plugin_proto::{BACKGROUNDS_SINCE, LUAU_SINCE, PluginManifest};
use crate::testkit::scratch::Scratch;

const PROGRAM: &str = "run = [\"sh\", \"run.sh\"]\n";
const NOT_BUILT_YET: &str = "run = [\"target/release/demo\"]\n";
const LUAU: &str = "kind = \"luau\"\n";

/// A manifest with `head` (the lines that make it a program, Luau code or neither), the Cursio that reads it, the word that lets it fill places, and one scene when `scene` is true.
fn manifest(head: &str, cursio: &str, scene: bool) -> PluginManifest {
    let scenes = if scene { "[[backgrounds]]\nid = \"dawn\"\nname = \"Forest dawn\"\n[[backgrounds.layers]]\npicture = \"sky.png\"\n" } else { "" };
    let raw = format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\n{head}capabilities = [\"places\"]\nengines = {{ cursio = \"{cursio}\" }}\n{scenes}");
    plugin_host::parse_manifest(&raw, "demo").unwrap_or_else(|why| panic!("{raw:?}: {why}"))
}

#[test]
fn enable_says_that_code_runs_only_of_a_plugin_that_has_code() {
    let warning = |head: &str, cursio: &str, scene: bool| enable_warning(&manifest(head, cursio, scene), "demo");
    let scenes = warning("", BACKGROUNDS_SINCE, true);
    let luau = warning(LUAU, LUAU_SINCE, false);
    let program = warning(PROGRAM, BACKGROUNDS_SINCE, false);
    assert!(scenes != luau && luau != program && scenes != program, "each kind is told what it is:\n{scenes}\n{luau}\n{program}");
    // The fault that was seen on the card: a plugin of scenes was told that its code runs on this machine with the person's access.
    assert!(!scenes.contains("runs its") && !scenes.contains("THIS MACHINE"), "a plugin with no code is not warned of code: {scenes}");
    assert!(program.contains("THIS MACHINE"), "a program is: {program}");
    // A package of scenes with code too is told by its code, in either kind.
    assert_eq!(warning(PROGRAM, BACKGROUNDS_SINCE, true), program, "scenes and a program");
    assert_eq!(warning(LUAU, LUAU_SINCE, true), luau, "scenes and Luau code");
}

#[test]
fn enable_says_of_scenes_only_the_places_that_a_manifest_fills_and_of_code_every_place() {
    let dir = Scratch::new("enable-kinds-places");
    dir.create();
    let places = |head: &str, cursio: &str, scene: bool| {
        enable_lines(&manifest(head, cursio, scene), &dir, None, "none").into_iter().find(|line| line.starts_with("Places:"))
    };
    let said = |data_only: bool| Some(format!("Places: {} ({})", plugin_host::places::words_of_places(data_only).join(", "), plugin_host::needs::ENFORCED));
    assert_eq!(places("", BACKGROUNDS_SINCE, true), said(true), "scenes alone");
    assert_eq!(places(LUAU, LUAU_SINCE, false), said(false), "Luau code");
    assert_eq!(places(PROGRAM, BACKGROUNDS_SINCE, false), said(false), "a program");
    assert_eq!(places(PROGRAM, BACKGROUNDS_SINCE, true), said(false), "scenes and a program");
    assert_eq!(places(LUAU, LUAU_SINCE, true), said(false), "scenes and Luau code");
    assert!(plugin_host::places::words_of_places(true).len() < plugin_host::places::words_of_places(false).len());
}

#[test]
fn enable_builds_nothing_for_scenes_or_for_luau_code_whatever_lies_in_the_folder() {
    let dir = Scratch::new("enable-kinds-build");
    dir.create();
    std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    assert!(!builds_at_turn_on(&manifest("", BACKGROUNDS_SINCE, true), &dir), "scenes alone have no program to build");
    assert!(!builds_at_turn_on(&manifest(LUAU, LUAU_SINCE, false), &dir), "Luau code has none either");
    assert!(!builds_at_turn_on(&manifest(LUAU, LUAU_SINCE, true), &dir), "nor scenes with Luau code");
    // A program that is not there yet, in a folder that can make it, is built as it always was, and a package of scenes with that program too.
    assert!(builds_at_turn_on(&manifest(NOT_BUILT_YET, BACKGROUNDS_SINCE, false), &dir));
    assert!(builds_at_turn_on(&manifest(NOT_BUILT_YET, BACKGROUNDS_SINCE, true), &dir));
    // And one that is there, or that has nothing to make it from, is not.
    std::fs::remove_file(dir.join("Cargo.toml")).unwrap();
    assert!(!builds_at_turn_on(&manifest(NOT_BUILT_YET, BACKGROUNDS_SINCE, false), &dir));
}
