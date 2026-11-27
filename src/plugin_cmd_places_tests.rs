//! What `cursio plugin enable` says of the one word that Cursio keeps (b2702): `Places: ...` with the quiet words `declared, enforced`, the places named from the table that the host checks, and
//! `Declares: ...` only for the words that are not kept; and that the scenes of a plugin that did not declare `places` are left out, which its author is told here (the lines are `enable_lines`).
//! Nothing here starts a program.

use super::*;
use crate::plugin_proto::{BACKGROUNDS_SINCE, PluginManifest};
use crate::testkit::scratch::Scratch;

fn manifest(program: &str, extra: &str) -> PluginManifest {
    plugin_host::parse_manifest(&format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\n{program}{extra}"), "demo").expect("the manifest of the test reads")
}

fn line<'a>(lines: &'a [String], start: &str) -> Option<&'a str> {
    lines.iter().find(|line| line.starts_with(start)).map(String::as_str)
}

#[test]
fn enable_says_which_places_a_plugin_may_fill_and_that_the_word_is_enforced_and_declares_only_what_is_not() {
    let dir = Scratch::new("enable-places");
    dir.create();
    let run = "run = [\"sh\", \"run.sh\"]\n";
    let lines = enable_lines(&manifest(run, "capabilities = [\"panes.read\", \"places\"]\n"), &dir, None, "none");
    let said = lines.join("\n");
    assert_eq!(line(&lines, "Declares:"), Some("Declares: panes.read (declared, not enforced)"), "the word that is kept is not among those that are not\n{said}");
    // Mended to the new fact (b2607): the table has two rows more, so the literal sentence that stood here (a pin of the words of the line) is deleted; the line is the table's own words in its order.
    let words = plugin_host::places::TABLE.iter().map(|place| place.what).collect::<Vec<_>>().join(", ");
    assert_eq!(line(&lines, "Places:"), Some(format!("Places: {words} (declared, enforced)").as_str()), "the places are the rows of the table\n{said}");
    let at = |start: &str| lines.iter().position(|line| line.starts_with(start));
    assert!(at("Declares:") < at("Places:") && at("Places:") < at("Env:"), "after what is only declared, before what it is given\n{said}");

    let only = enable_lines(&manifest(run, "capabilities = [\"places\"]\n"), &dir, None, "none");
    assert!(line(&only, "Declares:").is_none() && line(&only, "Places:").is_some(), "{only:?}");

    let plain = enable_lines(&manifest(run, ""), &dir, None, "none");
    assert_eq!(plain.len(), 4, "a plugin that declares nothing is told as it always was: {plain:?}");
    assert!(plain.iter().all(|line| !line.starts_with("Places:")), "{plain:?}");
}

#[test]
fn enable_tells_the_author_of_a_plugin_that_gives_scenes_and_did_not_declare_places_that_they_are_left_out() {
    let dir = Scratch::new("enable-places-scenes");
    dir.create();
    let scenes = format!("[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n[[backgrounds]]\nid = \"dawn\"\nname = \"Forest dawn\"\n[[backgrounds.layers]]\npicture = \"sky.png\"\n");
    let without = enable_lines(&manifest("", &scenes), &dir, None, "none");
    assert_eq!(line(&without, "Scenes:"), Some("Scenes:  Forest dawn (left out: it did not declare `places`)"), "{without:?}");
    assert!(line(&without, "Places:").is_none(), "it declared none: {without:?}");

    let with = enable_lines(&manifest("capabilities = [\"places\"]\n", &scenes), &dir, None, "none");
    assert_eq!(line(&with, "Scenes:"), Some("Scenes:  Forest dawn"), "{with:?}");
    assert!(line(&with, "Places:").is_some(), "{with:?}");
}
