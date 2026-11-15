//! What `cursio plugin enable` says of what a plugin declares: one line, `Declares: ...`, with the quiet words `declared, not enforced`, between where the
//! plugin came from and what it is given, and none where the plugin declares nothing (the lines are `enable_lines`). Nothing here starts a program.

use super::*;
use crate::plugin_proto::PluginManifest;
use crate::testkit::scratch::Scratch;

fn manifest(extra: &str) -> PluginManifest {
    plugin_host::parse_manifest(&format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n{extra}"), "demo")
        .expect("the manifest of the test reads")
}

#[test]
fn enable_says_what_a_plugin_declares_and_that_it_is_not_enforced_and_nothing_where_it_declares_nothing() {
    let dir = Scratch::new("enable-declares");
    dir.create();
    let lines = enable_lines(&manifest("capabilities = [\"panes.read\", \"ui.panel\", \"panes.read\"]\n"), &dir, None, "none");
    let words = lines.join("\n");
    assert_eq!(
        lines.iter().find(|line| line.starts_with("Declares:")).map(String::as_str),
        Some("Declares: panes.read, ui.panel (declared, not enforced)"),
        "each word once, and the quiet words after them\n{words}"
    );
    let at = |start: &str| lines.iter().position(|line| line.starts_with(start));
    assert!(at("Run:") < at("Declares:") && at("Declares:") < at("Env:"), "after what runs, before what it is given\n{words}");
    assert_eq!(lines.last().map(String::as_str), Some("Env:     none"));

    let plain = enable_lines(&manifest(""), &dir, None, "none");
    assert_eq!(plain.len(), 4, "a plugin that declares nothing is told as it always was: {plain:?}");
    assert!(plain.iter().all(|line| !line.starts_with("Declares:")), "{plain:?}");
    let empty = enable_lines(&manifest("capabilities = []\n"), &dir, None, "none");
    assert_eq!(empty.len(), 4, "an empty list says nothing: {empty:?}");
}

#[test]
fn enable_says_that_a_plugin_checks_a_turn_at_its_end_and_what_that_does_not_let_it_do_and_nothing_where_it_does_not() {
    let dir = Scratch::new("enable-checks-turns");
    dir.create();
    let lines = enable_lines(&manifest("checks_turns = true\n"), &dir, None, "none");
    let words = lines.join("\n");
    assert_eq!(
        lines.iter().find(|line| line.starts_with("Checks a turn")).map(String::as_str),
        Some("Checks a turn at its end: can hold Done, never allow"),
        "{words}"
    );
    let at = |start: &str| lines.iter().position(|line| line.starts_with(start));
    assert!(at("Run:") < at("Checks a turn") && at("Checks a turn") < at("Env:"), "after what runs, before what it is given\n{words}");

    // After what it declares, where it declares something too.
    let both = enable_lines(&manifest("capabilities = [\"panes.read\"]\nchecks_turns = true\n"), &dir, None, "none");
    let at = |start: &str| both.iter().position(|line| line.starts_with(start));
    assert!(at("Declares:") < at("Checks a turn") && at("Checks a turn") < at("Env:"), "{both:?}");

    let off = enable_lines(&manifest("checks_turns = false\n"), &dir, None, "none");
    assert_eq!(off.len(), 4, "a plugin that does not check turns is told as it always was: {off:?}");
    assert!(off.iter().all(|line| !line.starts_with("Checks")), "{off:?}");
}
