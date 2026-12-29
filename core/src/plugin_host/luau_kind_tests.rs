//! The kind `luau` of `plugin.toml` (b2707): a plugin that is Luau code and no program. The kind is read (and a word that is none of the two kinds
//! is refused in words), a Luau manifest has no `run` and no `build` and names the Cursio that first reads it, a Cursio that is older than that
//! refuses to turn the plugin on and says which it needs, and the approval pins every `.luau` file of the folder where it used to pin the files that
//! `run` names. Nothing here starts a program: manifests are read, files are looked at, and no engine for Luau code exists to be started.

use super::needs::turn_on_refusal;
use super::*;
use crate::plugin_proto::{LUAU_SINCE, PluginSummary};
use crate::testkit::scratch::Scratch;

fn text(extra: &str) -> String {
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\n{extra}")
}

/// A manifest of kind `luau` that names the Cursio that reads it, then `extra` (tables go last).
fn luau(extra: &str) -> String {
    text(&format!("kind = \"luau\"\nengines = {{ cursio = \"{LUAU_SINCE}\" }}\n{extra}"))
}

/// A manifest that says it is a program: the kind that every manifest was before there was a word for it.
fn program(extra: &str) -> String {
    text(&format!("run = [\"sh\", \"run.sh\"]\n{extra}"))
}

/// A folder `demo` of Luau code: the manifest and the files, as a person or an agent wrote them.
fn folder(name: &str, files: &[(&str, &str)]) -> Scratch {
    let dir = Scratch::new(name);
    dir.create();
    std::fs::write(dir.join("plugin.toml"), luau("")).unwrap();
    for (path, body) in files {
        let at = dir.join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, body).unwrap();
    }
    dir
}

#[test]
fn a_manifest_that_names_no_kind_is_a_program_and_a_word_that_is_no_kind_is_refused_in_words() {
    let plain = parse_manifest(&program(""), "demo").unwrap();
    assert_eq!(plain.kind, PluginKind::Process, "every manifest that was written before the kind is a program");
    assert!(plain.unknown.is_empty(), "{:?}", plain.unknown);
    assert!(!plain.is_luau() && !plain.is_data_only());

    let said = parse_manifest(&program("kind = \"process\"\n"), "demo").unwrap();
    assert_eq!(said.kind, PluginKind::Process, "the first kind may be named");

    let code = parse_manifest(&luau(""), "demo").expect("a manifest of Luau code reads");
    assert_eq!(code.kind, PluginKind::Luau);
    assert!(code.unknown.is_empty(), "`kind` is a key that this Cursio knows: {:?}", code.unknown);
    assert!(code.is_luau(), "it is code");
    assert!(!code.is_data_only(), "and it is not a plugin that holds scenes and nothing else: it has code to run");
    assert!(code.run.is_empty());

    let other = parse_manifest(&program("kind = \"wasm\"\n"), "demo").unwrap_err();
    assert!(other.starts_with("line 5:") && other.contains("wasm") && other.contains("luau") && other.contains("process"), "{other}");
    let loud = parse_manifest(&program("kind = \"Luau\"\n"), "demo").unwrap_err();
    assert!(loud.contains("Luau"), "the kind is a lower case word, as the other words of the manifest are: {loud}");
    assert!(parse_manifest(&program("kind = 2\n"), "demo").is_err(), "a number is no kind");

    // A manifest that wraps its header in `[plugin]` says the kind there too.
    let wrapped = format!("[plugin]\nid = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nkind = \"luau\"\nengines = {{ cursio = \"{LUAU_SINCE}\" }}\n");
    assert_eq!(parse_manifest(&wrapped, "demo").unwrap().kind, PluginKind::Luau);
}

#[test]
fn a_luau_manifest_has_no_run_and_no_build_and_names_the_cursio_that_reads_it() {
    let refused: Vec<(&str, String, Vec<&str>)> = vec![
        ("a program", luau("run = [\"sh\", \"run.sh\"]\n"), vec!["line 6:", "`run`", "kind `luau`"]),
        ("a program that is not even safe", luau("run = [\"../out\"]\n"), vec!["`run`"]),
        ("a build", luau("build = [\"cargo\", \"build\"]\n"), vec!["line 6:", "`build`", "kind `luau`"]),
        ("a build of nothing", luau("build = []\n"), vec!["`build`"]),
        ("no Cursio named", text("kind = \"luau\"\n"), vec!["line 4:", "engines.cursio", LUAU_SINCE]),
        ("a table of engines that names none", text("kind = \"luau\"\nengines = { node = \"20\" }\n"), vec!["engines.cursio", LUAU_SINCE]),
        ("a Cursio from before Luau", text("kind = \"luau\"\nengines = { cursio = \"0.1.0-alpha.5\" }\n"), vec!["engines.cursio", LUAU_SINCE, "0.1.0-alpha.5"]),
        ("an older release", text("kind = \"luau\"\nengines = { cursio = \"0.0.9\" }\n"), vec![LUAU_SINCE, "0.0.9"]),
        ("a word that is no version", text("kind = \"luau\"\nengines = { cursio = \"soon\" }\n"), vec!["engines.cursio", "is not a version"]),
    ];
    for (what, raw, words) in &refused {
        let said = parse_manifest(raw, "demo").expect_err(what);
        assert!(said.starts_with("line "), "{what}: a line says where: {said}");
        for word in words {
            assert!(said.contains(word), "{what}: {said:?} should say {word:?}");
        }
    }

    for named in [LUAU_SINCE, "0.1.0", "0.2.0-alpha.1", "1.0.0"] {
        let raw = text(&format!("kind = \"luau\"\nengines = {{ cursio = \"{named}\" }}\n"));
        assert!(parse_manifest(&raw, "demo").is_ok(), "a manifest that names {named} is read");
    }
    let table = text(&format!("kind = \"luau\"\n\n[engines]\ncursio = \"{LUAU_SINCE}\"\n"));
    assert!(parse_manifest(&table, "demo").is_ok(), "and the table says it as well as the inline one");

    // The kind that was always there is not asked for any of it: a program has `run` and may have `build`, and names no Cursio.
    assert!(parse_manifest(&program("build = [\"make\"]\n"), "demo").is_ok());
    let none = parse_manifest(&text("kind = \"process\"\n"), "demo").unwrap_err();
    assert!(none.contains("`run` must be a non-empty argv list"), "a program with no `run` still says what it said: {none}");
}

#[test]
fn a_luau_manifest_may_hold_what_a_plugin_may_for_the_code_to_answer() {
    let raw = luau("capabilities = [\"panes.read\", \"places\"]\n\n[[commands]]\nid = \"hello\"\ntitle = \"Say hello\"\n\n[[rail]]\nid = \"chip\"\ntitle = \"Chip\"\n");
    let manifest = parse_manifest(&raw, "demo").unwrap_or_else(|why| panic!("{why}"));
    assert_eq!(manifest.commands.len(), 1);
    assert_eq!(manifest.rail.len(), 1);
    assert_eq!(manifest.capabilities, ["panes.read", "places"], "the word that the host keeps is declared as a program declares it");
    assert!(manifest.unknown.is_empty(), "{:?}", manifest.unknown);
}

#[test]
fn a_cursio_from_before_luau_refuses_the_turn_on_and_says_which_cursio_it_needs() {
    let dir = Scratch::new("luau-turn-on");
    dir.create();
    let manifest = parse_manifest(&luau(""), "demo").unwrap();
    let words = turn_on_refusal(&manifest, &dir, "0.1.0-alpha.5").expect("the build before Luau refuses it");
    assert_eq!(
        words,
        format!("plugin `demo` needs Cursio {LUAU_SINCE} or newer, and this is Cursio 0.1.0-alpha.5: update Cursio, then turn it on"),
        "the words of every plugin that needs a newer Cursio"
    );
    assert!(turn_on_refusal(&manifest, &dir, "0.0.1").is_some());
    assert_eq!(turn_on_refusal(&manifest, &dir, LUAU_SINCE), None, "the build that first reads it turns it on");
    assert_eq!(turn_on_refusal(&manifest, &dir, "0.1.0"), None);
    assert_eq!(turn_on_refusal(&manifest, &dir, "0.2.0-alpha.1"), None);
}

#[test]
fn the_build_that_first_reads_luau_is_a_version_and_not_before_the_one_that_first_read_scenes() {
    assert!(crate::update_version::is_version(LUAU_SINCE), "{LUAU_SINCE} is a version a manifest may name");
    assert!(
        !crate::update_version::is_newer(LUAU_SINCE, crate::plugin_proto::BACKGROUNDS_SINCE),
        "a kind that came later is not named by an earlier build than the scenes were"
    );
    assert_eq!(crate::plugin_proto::LUAU_ENTRY, "init.luau");
    assert_eq!(crate::plugin_proto::LUAU_EXTENSION, "luau");
}

#[test]
fn the_summary_that_a_window_reads_says_the_kind_only_where_it_is_not_the_first() {
    let program = PluginSummary { id: "script".into(), ..Default::default() };
    let json = serde_json::to_value(&program).unwrap();
    assert!(json.get("kind").is_none(), "a summary of a program is the bytes it was: {json}");
    let code = PluginSummary { id: "code".into(), kind: PluginKind::Luau, ..Default::default() };
    let json = serde_json::to_value(&code).unwrap();
    assert_eq!(json["kind"], "luau");
    let back: PluginSummary = serde_json::from_value(json).unwrap();
    assert_eq!(back.kind, PluginKind::Luau);
    let older: PluginSummary = serde_json::from_value(serde_json::to_value(&program).unwrap()).unwrap();
    assert_eq!(older.kind, PluginKind::Process, "a server that does not say the kind is one whose plugins are programs");
}

#[test]
fn discovery_pins_the_luau_files_and_a_folder_with_no_entry_is_invalid_in_words() {
    let dir = folder("luau-discover", &[("init.luau", "return 1"), ("lib/util.luau", "return 2"), ("README.md", "notes")]);
    let found = discover_one("demo", &dir);
    assert!(found.manifest.is_ok(), "{:?}", found.manifest);
    assert!(found.manifest_sha256.is_some());
    assert!(found.run_sha256.is_some(), "the code of the folder is pinned beside the manifest");

    let bare = folder("luau-discover-bare", &[("lib/util.luau", "return 2")]);
    let found = discover_one("demo", &bare);
    let why = found.manifest.expect_err("a Luau plugin with no `init.luau` cannot be read");
    assert!(why.starts_with("line 4:") && why.contains("init.luau"), "{why}");
    assert_eq!(found.run_sha256, None, "nothing was pinned");
    assert!(found.manifest_sha256.is_some(), "the manifest is still the one that was read");

    // A plugin that is a program keeps what it had: its own files are pinned, and a Luau file beside it is not its code.
    let script = Scratch::new("luau-discover-program");
    script.create();
    std::fs::write(script.join("plugin.toml"), program("")).unwrap();
    std::fs::write(script.join("run.sh"), "echo one\n").unwrap();
    let before = discover_one("demo", &script).run_sha256;
    assert!(before.is_some());
    std::fs::write(script.join("lib.luau"), "return 1").unwrap();
    assert_eq!(discover_one("demo", &script).run_sha256, before, "a program is pinned by the files that `run` names, whatever else lies in its folder");
}

#[test]
fn the_approval_pins_every_luau_file_and_nothing_else_of_the_folder() {
    let dir = folder("luau-approval", &[("init.luau", "return 1"), ("lib/util.luau", "return 2"), ("README.md", "notes")]);
    let first = discover_one("demo", &dir);
    let mut approvals = ApprovalStore::default();
    approvals.approve("demo", first.manifest_sha256.as_deref().unwrap(), "cli", 1);
    assert!(approvals.look_at_files("demo", first.manifest_sha256.as_deref(), first.run_sha256.as_deref()), "the first look pins the code");
    let approved = || {
        let found = discover_one("demo", &dir);
        approvals.is_approved("demo", found.manifest_sha256.as_deref(), found.run_sha256.as_deref())
    };
    assert!(approved());

    std::fs::write(dir.join("README.md"), "other notes entirely").unwrap();
    std::fs::write(dir.join("data.json"), "{}").unwrap();
    assert!(approved(), "a file that is no code is not what the person approved");

    std::fs::write(dir.join("lib/util.luau"), "return os").unwrap();
    assert!(!approved(), "a Luau file that was written again needs the person again");
    std::fs::write(dir.join("lib/util.luau"), "return 2").unwrap();
    assert!(approved(), "and the file as it was is the approval it had");

    std::fs::write(dir.join("lib/more.luau"), "return 3").unwrap();
    assert!(!approved(), "a Luau file that was added is code that nobody approved");
    std::fs::remove_file(dir.join("lib/more.luau")).unwrap();
    assert!(approved());

    std::fs::write(dir.join("plugin.toml"), luau("[[commands]]\nid = \"hello\"\ntitle = \"Say hello\"\n")).unwrap();
    assert!(!approved(), "the manifest is pinned as it was");
}

#[test]
fn the_summary_of_a_luau_plugin_says_its_kind_and_has_no_build() {
    let dir = folder("luau-summary", &[("init.luau", "return 1")]);
    std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    let found = discover_one("demo", &dir);
    let mut engine = Engine::new(Budgets::default(), dir.join("data"), None, false);
    engine.sync(vec![found], &HashSet::new(), &ApprovalStore::default(), &BTreeMap::new(), Instant::now());
    let summary = engine.slots["demo"].summary();
    assert_eq!(summary.kind, PluginKind::Luau);
    assert_eq!(summary.build_words, None, "Luau code is not built, even in a folder that has a Cargo.toml");
}
