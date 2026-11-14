//! What a plugin declares (`capabilities` in `plugin.toml`, `needs::declared`): the words are read, a word that is not a plain one refuses the
//! manifest, the list carries them to the card that asks to turn the plugin on, and a manifest without them is as it was. Nothing here starts
//! a program: manifests are read, and the one engine that is asked for its list is never run.

use super::needs::{self, declares_line};
use super::*;
use crate::testkit::scratch::Scratch;

fn manifest(extra: &str) -> String {
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n{extra}")
}

fn parsed(extra: &str) -> PluginManifest {
    parse_manifest(&manifest(extra), "demo").unwrap_or_else(|why| panic!("{extra:?}: {why}"))
}

fn refused(extra: &str) -> String {
    parse_manifest(&manifest(extra), "demo").expect_err(extra)
}

#[test]
fn the_capabilities_a_plugin_declares_are_read_and_a_manifest_without_them_declares_nothing() {
    let with = parsed("capabilities = [\"panes.read\", \"ui.panel\", \"panes.read\"]\n");
    assert_eq!(with.capabilities, ["panes.read", "ui.panel", "panes.read"], "what was written, as it was");
    assert!(!with.unknown.contains(&"capabilities".to_string()), "it is a key that is read now, and no longer one that is ignored: {:?}", with.unknown);
    assert_eq!(needs::declared(&with), ["panes.read", "ui.panel"], "each word once, in the order it was written");
    assert_eq!(declares_line(&with).as_deref(), Some("Declares: panes.read, ui.panel"));

    let without = parsed("");
    assert!(without.capabilities.is_empty() && without.unknown.is_empty(), "nothing new: {without:?}");
    assert_eq!(declares_line(&without), None, "and nothing to say about it");
    assert_eq!(declares_line(&parsed("capabilities = []\n")), None, "an empty list says nothing either");
    // In the `[plugin]` section a header field is hoisted as the others are.
    let inside = parse_manifest("[plugin]\nid = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nrun = [\"sh\", \"run.sh\"]\ncapabilities = [\"kv\"]\n", "demo").unwrap();
    assert_eq!(inside.capabilities, ["kv"]);
}

#[test]
fn a_capability_that_is_not_a_plain_word_refuses_the_manifest_in_words_with_its_line() {
    let mut bad: Vec<String> = ["Read panes", "", "panes read", "Panes.Read", "panes/read", ".panes", "a\\u001b[2J"].iter().map(|word| format!("\"{word}\"")).collect();
    bad.push(format!("\"{}\"", "x".repeat(41)));
    for bad in bad {
        let said = refused(&format!("capabilities = [{bad}]\n"));
        assert!(said.starts_with("line 6:") && said.contains("is not a plain word"), "{bad}: {said}");
        assert!(!said.contains('\u{1b}') && said.chars().count() < 300, "what the author wrote is not given to a terminal whole: {said:?}");
    }
    let many: Vec<String> = (0..25).map(|n| format!("\"word{n}\"")).collect();
    let said = refused(&format!("capabilities = [{}]\n", many.join(", ")));
    assert!(said.contains("25 capabilities") && said.contains("at most 24"), "{said}");
    assert!(parse_manifest(&manifest(&format!("capabilities = [{}]\n", many[..24].join(", "))), "demo").is_ok(), "24 are allowed");
    assert!(parse_manifest(&manifest("capabilities = \"panes.read\"\n"), "demo").is_err(), "a word that is not a list is a refusal too");
}

#[test]
fn the_list_carries_what_a_plugin_declares_and_nothing_where_it_declares_none() {
    let base = Scratch::new("declares-list");
    base.create();
    let plugins = base.join("plugins");
    for (id, extra) in [("says", "capabilities = [\"panes.read\", \"ui.rail\"]\n"), ("quiet", "")] {
        let dir = plugins.join(id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("plugin.toml"), manifest(extra).replace("id = \"demo\"", &format!("id = \"{id}\""))).unwrap();
    }
    let mut engine = Engine::new(Budgets::default(), base.join("data"), None, true);
    engine.sync(discover_plugins(&plugins), &HashSet::new(), &ApprovalStore::default(), &BTreeMap::new(), Instant::now());
    let list = engine.summaries();
    let of = |id: &str| list.iter().find(|plugin| plugin.id == id).unwrap_or_else(|| panic!("{id}: {list:?}"));
    assert_eq!(of("says").capabilities, ["panes.read", "ui.rail"]);
    assert!(of("quiet").capabilities.is_empty());
    let json = serde_json::to_value(of("quiet")).unwrap();
    assert!(json.get("capabilities").is_none(), "a plugin that says nothing adds no key to the list: {json}");
}
