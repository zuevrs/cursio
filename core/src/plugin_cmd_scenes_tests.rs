//! What `cursio plugin enable` says of a plugin that gives scenes and of one that has no program (b2697): the Run line says that nothing runs, the scenes are named as the plugin
//! named them between what it declares and what it is given, and a plugin that gives none is told as it always was (the lines are `enable_lines`). Nothing here starts a program.

use super::*;
use crate::plugin_proto::{BACKGROUNDS_SINCE, PluginManifest};
use crate::testkit::scratch::Scratch;

/// The scenes of a plugin that declares `places`, which a plugin that gives scenes must (`plugin_cmd_places_tests` says what `enable` tells of one that does not).
fn scenes() -> String {
    format!(
        "capabilities = [\"places\"]\n[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n[[backgrounds]]\nid = \"dawn\"\nname = \"Forest dawn\"\n[[backgrounds.layers]]\npicture = \"sky.png\"\n[[backgrounds]]\nid = \"dusk\"\nname = \" Forest dusk \"\n[[backgrounds.layers]]\npicture = \"sky.png\"\n"
    )
}

fn manifest(program: &str, extra: &str) -> PluginManifest {
    plugin_host::parse_manifest(&format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\n{program}{extra}"), "demo").expect("the manifest of the test reads")
}

#[test]
fn enable_says_that_a_plugin_with_no_program_runs_nothing_and_names_the_scenes_it_gives() {
    let dir = Scratch::new("enable-scenes-data");
    dir.create();
    let lines = enable_lines(&manifest("", &scenes()), &dir, None, "none");
    let said = lines.join("\n");
    assert!(lines.iter().any(|line| line == "Run:     none (data only: the window draws its scenes and no program runs)"), "{said}");
    assert_eq!(lines.iter().find(|line| line.starts_with("Scenes:")).map(String::as_str), Some("Scenes:  Forest dawn, Forest dusk"), "named as the plugin named them, without the blanks at the ends\n{said}");
    let at = |start: &str| lines.iter().position(|line| line.starts_with(start));
    assert!(at("Run:") < at("Scenes:") && at("Scenes:") < at("Env:"), "after what runs, before what it is given\n{said}");
    assert_eq!(lines.last().map(String::as_str), Some("Env:     none"));
}

#[test]
fn enable_names_the_scenes_of_a_plugin_that_has_a_program_too_and_says_nothing_of_them_where_there_are_none() {
    let dir = Scratch::new("enable-scenes-both");
    dir.create();
    let both = enable_lines(&manifest("run = [\"sh\", \"run.sh\"]\n", &scenes()), &dir, None, "none");
    assert!(both.iter().any(|line| line == "Run:     sh run.sh"), "the program is what runs: {both:?}");
    assert!(both.iter().any(|line| line == "Scenes:  Forest dawn, Forest dusk"), "{both:?}");

    let plain = enable_lines(&manifest("run = [\"sh\", \"run.sh\"]\n", ""), &dir, None, "none");
    assert_eq!(plain.len(), 4, "a plugin that gives no scene is told as it always was: {plain:?}");
    assert!(plain.iter().all(|line| !line.starts_with("Scenes:")), "{plain:?}");
}
