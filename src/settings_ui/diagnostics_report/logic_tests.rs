//! What the snapshot of the report holds (`diagnostics_report.rs`), from a canned look and canned plugin lines whose words carry sentinels: a home folder that is not any person's, and keys and tokens
//! that no service ever handed out. Nothing here reads the computer or asks the session server.

use super::*;
use crate::testkit::doctor::standing::sample_look_at;

const HOME: &str = "/Users/sentinel-person-7f3a";
const KEY: &str = "sk-ant-sentinel0123456789abcdefghij";
const TOKEN: &str = "ghp_sentinel0123456789abcdefghijklmnop";

/// A plugin whose failure words carry a path under the home, a flag with a key, and a token on its own: the kinds of text that a program says when it fails.
fn leaky_plugin() -> PluginLine {
    PluginLine {
        id: "leaky".to_string(),
        name: String::new(),
        status: "failed".to_string(),
        ok: false,
        diagnosis: format!("failed: spawn {HOME}/bin/tool --api-key {KEY} --verbose (see {HOME}/logs/build.log) {TOKEN}"),
    }
}

#[test]
fn the_snapshot_holds_nothing_of_the_persons_own_home_and_no_key_or_token() {
    let look = sample_look_at(HOME);
    let preview = snapshot(&look, &[leaky_plugin()], true, HOME);
    for sentinel in ["sentinel-person-7f3a", KEY, TOKEN, "sentinel0123456789"] {
        assert!(!preview.text.contains(sentinel), "{sentinel:?} is in the report:\n{}", preview.text);
    }
    // The paths are still paths, with the home written `~`, so that a report can be read.
    assert!(preview.text.contains("~/logs/build.log"), "{}", preview.text);
    assert!(preview.text.contains("~/Library/Application Support/Cursio"), "{}", preview.text);
}

#[test]
fn the_snapshot_is_the_text_that_the_palette_copies_and_is_made_once_from_what_it_is_given() {
    let look = sample_look_at(HOME);
    let lines = [leaky_plugin()];
    let preview = snapshot(&look, &lines, true, HOME);
    assert_eq!(preview.text, standing::report_text(&look, &lines, true, HOME), "one report, whichever door copies it");
    assert_eq!(snapshot(&look, &lines, true, HOME), preview, "the same facts make the same snapshot");
    // A snapshot of a computer whose server hosts no plugins does not tell the plugins as if it did.
    let unhosted = snapshot(&look, &lines, false, HOME);
    assert_ne!(unhosted.text, preview.text);
    assert!(!unhosted.text.contains("leaky"), "{}", unhosted.text);
}

#[test]
fn the_snapshot_remembers_what_it_was_made_from_so_that_a_stale_one_can_be_told() {
    let look = sample_look_at(HOME);
    let lines = [leaky_plugin()];
    let preview = snapshot(&look, &lines, true, HOME);
    assert_eq!((preview.made, preview.hosted, preview.plugins.as_slice()), (look.made, true, lines.as_slice()));
}
