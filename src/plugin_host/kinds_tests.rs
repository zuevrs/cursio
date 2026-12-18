//! What the turn-on says of a plugin by what it holds that runs: scenes and nothing else (data only), Luau code, a program, and a package of scenes with code too. The list says that a plugin is data only from
//! its manifest alone, a package of scenes and code is told by its code, and the engine starts nothing for a plugin that is data only. Nothing here starts a program: manifests are read, the pure engine is
//! asked what it would do, and the words are asked for.

use super::needs::places_line;
use super::places::{Fill, TABLE, words_of_places};
use super::*;
use crate::plugin_proto::{BACKGROUNDS_SINCE, LUAU_SINCE};
use crate::testkit::scratch::Scratch;

/// A manifest with `head` (the lines that make it a program, Luau code or neither), the Cursio that reads it, the word that lets it fill places, and one scene when `scene` is true.
fn manifest(head: &str, cursio: &str, scene: bool) -> String {
    let scenes = if scene { "[[backgrounds]]\nid = \"dawn\"\nname = \"Forest dawn\"\n[[backgrounds.layers]]\npicture = \"sky.png\"\n" } else { "" };
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\n{head}capabilities = [\"places\"]\nengines = {{ cursio = \"{cursio}\" }}\n{scenes}")
}

const PROGRAM: &str = "run = [\"sh\", \"run.sh\"]\n";
const LUAU: &str = "kind = \"luau\"\n";

/// The kinds, each as (what it is, its head, the Cursio it names, whether it gives a scene, and whether the list calls it data only): the three that a plugin is, and the two packages that give scenes and hold code.
const KINDS: [(&str, &str, &str, bool, bool); 5] = [
    ("scenes alone", "", BACKGROUNDS_SINCE, true, true),
    ("Luau code", LUAU, LUAU_SINCE, false, false),
    ("a program", PROGRAM, BACKGROUNDS_SINCE, false, false),
    ("scenes and a program", PROGRAM, BACKGROUNDS_SINCE, true, false),
    ("scenes and Luau code", LUAU, LUAU_SINCE, true, false),
];

#[test]
fn only_scenes_with_no_code_are_data_only_and_a_package_with_code_is_told_by_its_code() {
    for (what, head, cursio, scene, data_only) in KINDS {
        let read = parse_manifest(&manifest(head, cursio, scene), "demo").unwrap_or_else(|why| panic!("{what}: {why}"));
        assert_eq!(read.is_data_only(), data_only, "{what}");
        assert_eq!(read.is_luau(), head == LUAU, "{what}");
    }
}

#[test]
fn a_package_that_gives_scenes_and_asks_a_program_to_answer_for_something_is_refused_not_called_data_only() {
    // No `run` and a command: nothing would answer the command, so the manifest is not read at all, and no plugin that holds code can pass as the plugin that holds none.
    let said = parse_manifest(&format!("{}[[commands]]\nid = \"go\"\ntitle = \"Go\"\n", manifest("", BACKGROUNDS_SINCE, true)), "demo").unwrap_err();
    assert!(said.contains("is data only") && said.contains("`commands`"), "{said}");
}

#[test]
fn the_turn_on_tells_scenes_alone_the_places_that_their_manifest_fills_and_every_other_kind_all_of_them() {
    let every_place: Vec<&str> = TABLE.iter().map(|place| place.what).collect();
    let filled_by_a_manifest: Vec<&str> = TABLE.iter().filter(|place| matches!(place.fill, Fill::Manifest(_))).map(|place| place.what).collect();
    assert!(!filled_by_a_manifest.is_empty() && filled_by_a_manifest.len() < every_place.len(), "some places are filled by a manifest and some only by code");
    assert_eq!(words_of_places(true), filled_by_a_manifest);
    assert_eq!(words_of_places(false), every_place);
    for (what, head, cursio, scene, data_only) in KINDS {
        let read = parse_manifest(&manifest(head, cursio, scene), "demo").unwrap_or_else(|why| panic!("{what}: {why}"));
        let words = if data_only { &filled_by_a_manifest } else { &every_place };
        assert_eq!(places_line(&read), Some(format!("Places: {}", words.join(", "))), "{what}");
    }
}

/// The summary of each kind as the engine lists it, from a folder that holds the manifest as the kind has it (and the entry file that Luau code starts from), with the plugin approved and turned on:
/// the list's word and what the engine would do, which for scenes is nothing.
#[test]
fn the_list_says_data_only_of_scenes_alone_and_the_engine_starts_no_program_for_them() {
    for (number, (what, head, cursio, scene, data_only)) in KINDS.into_iter().enumerate() {
        let dir = Scratch::new(&format!("kinds-{number}"));
        dir.create();
        std::fs::write(dir.join("plugin.toml"), manifest(head, cursio, scene)).unwrap();
        std::fs::write(dir.join("init.luau"), "return 1").unwrap();
        let found = discover_one("demo", &dir);
        assert!(found.manifest.is_ok(), "{what}: {:?}", found.manifest);
        let mut approvals = ApprovalStore::default();
        approvals.approve("demo", found.manifest_sha256.as_deref().expect("a digest of the manifest"), "cli", 1);
        let mut engine = Engine::new(Budgets::default(), dir.join("data"), None, false);
        let effects = engine.sync(vec![found], &HashSet::from(["demo".to_string()]), &approvals, &BTreeMap::new(), Instant::now());
        assert_eq!(engine.slots["demo"].summary().data_only, data_only, "{what}");
        if data_only || head == LUAU {
            let started = effects.iter().any(|effect| matches!(effect, EngineEffect::Spawn { .. } | EngineEffect::BuildAndStart { .. }));
            assert!(!started, "{what}: no program is started for it: {effects:?}");
        }
        if data_only {
            assert_eq!(engine.slots["demo"].status, PluginStatus::Running, "{what}: it counts as on with no process behind it");
        }
    }
}

#[test]
fn a_plugin_that_cannot_be_read_is_not_called_data_only() {
    let dir = Scratch::new("kinds-unreadable");
    dir.create();
    std::fs::write(dir.join("plugin.toml"), "id = [").unwrap();
    let mut engine = Engine::new(Budgets::default(), dir.join("data"), None, false);
    engine.sync(vec![discover_one("demo", &dir)], &HashSet::new(), &ApprovalStore::default(), &BTreeMap::new(), Instant::now());
    let summary = engine.slots["demo"].summary();
    assert!(matches!(summary.status, PluginStatus::Invalid(_)) && !summary.data_only, "{summary:?}");
}
