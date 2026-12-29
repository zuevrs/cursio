//! What a real `agy` 1.5.11 was SEEN to keep and where (2026-11-21), as the card says it and as Cursio reads it: the version words, the settings sheet's two keys that a real file held, the
//! places of the Customize view and the servers' file with its two spellings of an address. Every read goes through a home that the test made, never the real one, and runs no agent.

use super::customize::{Base, Cell, Kind, MD, Shape, Standing};
use super::*;
use crate::agent_sheet::{Facts, Places};
use crate::customize::{Customize, Entry, Scope, World, read};
use std::fs;
use std::path::{Path, PathBuf};

fn card() -> &'static VendorSpec {
    VendorId::Antigravity.spec()
}

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-antigravity-files-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A home in which the agent has been run: its state root is there.
fn home_of(dir: &Path) -> PathBuf {
    let home = dir.join("home");
    fs::create_dir_all(card().default_home_in(&home)).unwrap();
    home
}

fn config_in(home: &Path) -> PathBuf {
    home.join(".gemini").join("config")
}

/// What was found for it: Gemini CLI's `~/.gemini` holds its folders, so a home made for one has the other's folder in it, and a thing that both read is one entry with both marks.
fn its(list: &Customize, kind: Kind) -> Vec<&Entry> {
    list.entries[kind.index()].iter().filter(|entry| entry.agent == Some(VendorId::Antigravity) || entry.readers.contains(&VendorId::Antigravity)).collect()
}

fn names(list: &Customize, kind: Kind) -> Vec<String> {
    let mut found: Vec<String> = its(list, kind).iter().map(|entry| entry.name.clone()).collect();
    found.sort();
    found
}

fn entry<'a>(list: &'a Customize, kind: Kind, name: &str) -> &'a Entry {
    its(list, kind).into_iter().find(|entry| entry.name == name).unwrap_or_else(|| panic!("no {name} among {:?}", names(list, kind)))
}

// ---- the version -----------------------------------------------------------------------------------------------------------------

#[test]
fn its_version_is_asked_with_a_flag_because_the_word_is_an_error() {
    assert_eq!(card().version_args, Some(&["--version"][..]), "SEEN: `agy --version` prints `1.5.11`, one line");
    let source = crate::testkit::tree::read("core/src/vendors/antigravity.rs");
    assert!(source.contains("`agy version` is an ERROR (`unexpected argument \"version\"`)"), "the card says why it is not the word: `agy version` is an error");
    // The first-run check asks a card with no words `--version` anyway (`firstrun.rs`): the card now says the word itself, as a fact of the real program and not as a default.
}

// ---- the settings sheet ----------------------------------------------------------------------------------------------------------

#[test]
fn the_sheet_shows_the_provider_a_real_file_held_and_counts_the_folders_it_trusts_without_naming_them() {
    let sheet = card().settings_sheet.expect("it has a settings sheet");
    let provider = sheet.keys.iter().find(|key| key.id == "modelProvider").expect("`modelProvider` was seen in a real settings file (it worked as `gemini`)");
    assert_eq!((provider.paths, provider.kind), (&[&["modelProvider"][..]][..], super::settings_sheet::KeyKind::Text));
    assert_eq!(sheet.counted.iter().map(|counted| counted.path).collect::<Vec<_>>(), [&["trustedWorkspaces"][..]], "`trustedWorkspaces` was seen: its folders are counted, never listed");
    let dir = folder("sheet");
    let home = home_of(&dir);
    put(
        &card().default_home_in(&home).join("settings.json"),
        r#"{"modelProvider": "gemini", "trustedWorkspaces": ["/work/one", "/work/two", "/work/three"], "model": "gemini-4-carbon-low"}"#,
    );
    let facts = Facts::read_in(VendorId::Antigravity, &Places::under(VendorId::Antigravity, &home), &dir.join("project")).expect("it has a sheet");
    let shown = |id: &str| facts.settings.iter().find(|setting| setting.key.id == id).and_then(|setting| setting.shown.clone());
    assert_eq!(shown("modelProvider").as_deref(), Some("gemini"));
    assert_eq!(shown("model").as_deref(), Some("gemini-4-carbon-low"));
    assert_eq!(facts.file_notes, ["3 trusted folders are set here. Their values are not shown."]);
    let told = format!("{facts:?}");
    assert!(!told.contains("/work/one"), "the folders a person trusts are not shown: {told}");
    // Only those two keys were seen in a real file; the sheet's other keys are its page's table.
    let source = crate::testkit::tree::read("core/src/vendors/antigravity.rs");
    assert!(source.contains("`trustedWorkspaces`") && source.contains("`modelProvider`") && source.contains("and no other"), "the card says that these two keys were seen");
}

// ---- the Customize view ----------------------------------------------------------------------------------------------------------

#[test]
// Mended to the new fact (its subagents, 2026-12-06): five kinds are read and two stay unknown, for the card reads the subagents of a project from `.agents/agents` (`gemini_antigravity_subagents_tests`); the name said
// "four kinds ... and three stay unknown".
fn five_kinds_are_read_from_the_places_its_guide_names_and_two_stay_unknown() {
    let custom = card().customize;
    let standing: Vec<Standing> = Kind::ALL.iter().map(|kind| custom.cell(*kind).standing()).collect();
    assert_eq!(
        standing,
        [Standing::Reads, Standing::Reads, Standing::Reads, Standing::DoesNotRead, Standing::Reads, Standing::Reads, Standing::DoesNotRead],
        "skills, servers, rules, hooks and subagents are read; commands and plugins are not"
    );
    for (kind, cell) in [(Kind::Commands, custom.commands), (Kind::Plugins, custom.plugins)] {
        assert!(matches!(cell, Cell::Unknown), "{}: nothing seen gives Cursio a place it can read", kind.slug());
    }
    let subagents = custom.subagents.place().unwrap().spots;
    assert_eq!(
        subagents.iter().map(|spot| (spot.base, spot.path, spot.shape, spot.slash)).collect::<Vec<_>>(),
        [(Base::Project, ".agents/agents", MD, false)],
        "a project's `.agents/agents` and no other spelling of it and no folder of a person's; none is offered to the `/` menu"
    );
    let skills = custom.skills.place().unwrap().spots;
    assert_eq!(
        skills.iter().map(|spot| (spot.base, spot.path, spot.shape, spot.slash)).collect::<Vec<_>>(),
        [
            (Base::Home, ".gemini/config/skills", Shape::SkillDirs, false),
            (Base::Project, ".agents/skills", Shape::SkillDirs, false),
            (Base::Project, ".agent/skills", Shape::SkillDirs, false),
            (Base::Project, "_agents/skills", Shape::SkillDirs, false),
            (Base::Project, "_agent/skills", Shape::SkillDirs, false),
        ],
        "a person's skills in the `config/` root and a project's under `.agents/` and its three other spellings; none is offered to the `/` menu"
    );
    let rules = custom.rules.place().unwrap().spots;
    assert_eq!(
        rules.iter().map(|spot| (spot.base, spot.path, spot.shape)).collect::<Vec<_>>(),
        [
            (Base::Project, "GEMINI.md", Shape::File),
            (Base::Project, "AGENTS.md", Shape::File),
            (Base::Project, ".agents/rules", MD),
            (Base::Project, ".agent/rules", MD),
            (Base::Project, "_agents/rules", MD),
            (Base::Project, "_agent/rules", MD),
        ]
    );
    assert!(!custom.skills.place().unwrap().shared && !custom.rules.place().unwrap().shared, "nothing seen says it reads the places that several agents share");
    assert_eq!(custom.servers.place(), Some(super::customize::Place::FROM_CARD));
    assert_eq!(custom.hooks.place(), Some(super::customize::Place::FROM_CARD));
    // Its skills are not under the card's own folder, so the card has no `skills_subdir`; so it is not one of the library's agents either.
    assert!(card().skills_subdir.is_none() && crate::library::Agent::try_from(VendorId::Antigravity).is_err());
}

#[test]
fn what_is_in_those_places_is_found_and_marked_as_its_own() {
    let dir = folder("read");
    let (home, project) = (home_of(&dir), dir.join("project"));
    put(&config_in(&home).join("skills/global-one/SKILL.md"), "---\nname: global-one\ndescription: a skill of the person's\n---\nDo it.");
    put(&project.join(".agents/skills/project-one/SKILL.md"), "---\nname: project-one\ndescription: a skill of the project's\n---\nDo it.");
    put(&project.join("_agent/skills/old-spelling/SKILL.md"), "---\nname: old-spelling\n---\nDo it.");
    put(&project.join("GEMINI.md"), "Be brief.\n");
    put(&project.join("AGENTS.md"), "Run the tests.\n");
    put(&project.join(".agents/rules/style.md"), "---\ndescription: house style\n---\nTabs.");
    put(&config_in(&home).join("hooks.json"), r#"{"orb": {"Stop": [{"type": "command", "command": "/bin/orb"}]}}"#);
    let list = read(&World::under(&home, Some(&project)));
    assert!(list.here.contains(&VendorId::Antigravity), "its state root being there is what says it has been here");
    assert_eq!(names(&list, Kind::Skills), ["global-one", "old-spelling", "project-one"]);
    assert_eq!(entry(&list, Kind::Skills, "global-one").scope, Scope::User);
    assert_eq!(entry(&list, Kind::Skills, "project-one").scope, Scope::Project);
    assert_eq!(entry(&list, Kind::Skills, "project-one").agent, Some(VendorId::Antigravity));
    assert_eq!(entry(&list, Kind::Skills, "project-one").readers, vec![VendorId::Antigravity]);
    let rules = names(&list, Kind::Rules);
    // A file of a rules folder is named by its path in the folder (the Customize view names it so), the two files of the project by their own names. A path under the project is told as the system writes
    // one (`label` of `find_in`): with its own separator, which is not the `/` that the person's `~/` has on every system.
    let style = format!(".agents{0}rules{0}style.md", std::path::MAIN_SEPARATOR);
    for want in ["AGENTS.md", "GEMINI.md", style.as_str()] {
        assert!(rules.iter().any(|name| name == want), "{want} among {rules:?}");
    }
    // Hooks: how Cursio's own stand (not set up here), and not the person's `orb`: the top level of its file is hook NAMES, which no `HookShape` reads (a reader of that shape is owed).
    assert_eq!(names(&list, Kind::Hooks), ["Cursio status"]);
    assert_eq!(entry(&list, Kind::Hooks, "Cursio status").note, "Not set up");
    // What is not read says so: nothing of the two unknown kinds is listed. Mended to the new fact (its subagents, 2026-12-06): the subagents are read, and none was put in this project, so none is listed.
    assert!(names(&list, Kind::Commands).is_empty() && names(&list, Kind::Subagents).is_empty() && names(&list, Kind::Plugins).is_empty());
}

// ---- its servers -----------------------------------------------------------------------------------------------------------------

#[test]
fn its_servers_file_is_in_the_config_root_counted_from_the_home_and_has_no_type_key() {
    let card = card();
    assert_eq!(card.mcp_config_rel, Some(".gemini/config/mcp_config.json"));
    assert!(card.mcp_config_in_home_root && card.mcp_config_alt_rels.is_empty(), "the root is beside the card's folder, so the path is counted from the home");
    assert_eq!(card.mcp_shape, Some(McpConfigShape::StandardMcpServers { top_key: "mcpServers" }));
    assert!(!card.mcp_entry_has_type, "SEEN: `agy mcp add` writes no `type` key, for stdio or for http");
    assert_eq!(card.mcp_remote_url_key, "url", "its guide documents `url`; `serverUrl` is legacy but accepted, while the command writes `serverUrl`: Cursio writes `url` and reads both");
    assert_eq!(card.mcp_top_key(), "mcpServers");
    let home = Path::new("/h/person");
    assert_eq!(card.mcp_file_under_home(home), Some(home.join(".gemini").join("config").join("mcp_config.json")));
    assert!(card.current_mcp_file().unwrap().ends_with(Path::new(".gemini").join("config").join("mcp_config.json")));
}

#[test]
fn both_spellings_of_an_address_are_read_and_a_project_has_its_own_file() {
    let dir = folder("servers");
    let (home, project) = (home_of(&dir), dir.join("project"));
    // `agy mcp add` wrote the first two keys, sorted, with `disabled` (stdio: command, args, env; http: serverUrl, headers); the third is the documented spelling.
    put(
        &config_in(&home).join("mcp_config.json"),
        r#"{"mcpServers": {
            "local": {"args": ["-y", "some-package"], "command": "npx", "disabled": false, "env": {"TOKEN": "x"}},
            "legacy": {"disabled": false, "headers": {"Authorization": "secret"}, "serverUrl": "https://legacy.example.com/mcp"},
            "current": {"url": "https://current.example.com:8443/mcp"}
        }}"#,
    );
    put(&project.join(".agents/mcp_config.json"), r#"{"mcpServers": {"here": {"command": "/usr/bin/tool"}}}"#);
    let facts = Facts::read_in(VendorId::Antigravity, &Places::under(VendorId::Antigravity, &home), &project).expect("it has a sheet");
    let found: Vec<(String, String, &str)> = facts.servers.iter().map(|server| (server.name.clone(), server.how.clone(), server.scope)).collect();
    assert_eq!(
        found,
        [
            ("local".to_string(), "npx some-package".to_string(), "you"),
            ("legacy".to_string(), "legacy.example.com".to_string(), "you"),
            ("current".to_string(), "current.example.com:8443".to_string(), "you"),
            ("here".to_string(), "tool".to_string(), "project"),
        ],
        "`serverUrl` and `url` are both read, and what could be a secret (the env, the headers) is not"
    );
    assert!(facts.servers_notes.is_empty(), "{:?}", facts.servers_notes);
    assert!(!format!("{facts:?}").contains("secret"));
    // The same through the Customize view.
    let list = read(&World::under(&home, Some(&project)));
    assert_eq!(names(&list, Kind::Servers), ["current", "here", "legacy", "local"]);
    assert_eq!(entry(&list, Kind::Servers, "here").scope, Scope::Project);
}

#[test]
fn a_servers_file_of_no_bytes_is_a_list_of_none() {
    // SEEN: `agy` leaves `mcp_config.json` at ZERO bytes in a fresh home, and `{"mcpServers": {}}` after a server is removed: neither is a fault.
    let dir = folder("empty");
    let home = home_of(&dir);
    for text in ["", "\n  \n", r#"{"mcpServers": {}}"#] {
        put(&config_in(&home).join("mcp_config.json"), text);
        let facts = Facts::read_in(VendorId::Antigravity, &Places::under(VendorId::Antigravity, &home), &dir.join("project")).expect("it has a sheet");
        assert!(facts.servers.is_empty() && facts.servers_notes.is_empty(), "{text:?}: {:?}", facts.servers_notes);
        // With a project of its own: a tab that has none is given a path below `/dev/null`, whose files are said to be unreadable for every card that names a project's servers file (not this card's
        // doing, and the pin of it is not here).
        let list = read(&World::under(&home, Some(&dir.join("project"))));
        assert!(names(&list, Kind::Servers).is_empty(), "{text:?}");
        assert!(list.notes.iter().all(|note| note.kind != Kind::Servers), "{text:?}: {:?}", list.notes);
    }
    // A file that is not JSON is still said so.
    put(&config_in(&home).join("mcp_config.json"), "{ not json");
    let facts = Facts::read_in(VendorId::Antigravity, &Places::under(VendorId::Antigravity, &home), &dir.join("project")).unwrap();
    assert_eq!(facts.servers_notes.len(), 1);
}

#[test]
fn cursios_own_tools_are_put_on_its_list_by_its_own_command_and_the_card_says_what_was_run() {
    // Mended to the new fact (A1061b item 2, 2026-11-22): it was off while the only way in was Cursio's own writer, whose `{"command","args"}` no run had shown to be taken. Since then
    // `agy mcp add cursio -- PROGRAM mcp` (it wrote `command`, `args` and `disabled`), `agy mcp list` (`cursio stdio enabled PROGRAM mcp`) and `agy mcp remove cursio` were run against a real 1.5.14 in a private home.
    let card = card();
    assert!(card.mcp_install, "on: the agent's own command writes the entry, and `agy mcp list` took it");
    let cli = card.mcp_cli_setup.expect("the card says how a server is added and taken off");
    assert_eq!(cli.add_prefix, ["mcp", "add", "cursio", "--"], "flags go before the name, and `--` ends them before the program");
    assert_eq!(cli.remove_args, ["mcp", "remove", "cursio"]);
    assert!(crate::mcp_setup::Agent::try_from(VendorId::Antigravity).is_ok());
    let source = crate::testkit::tree::read("core/src/vendors/antigravity.rs");
    assert!(source.contains("`agy mcp add cursio -- PROGRAM mcp`") && source.contains("SEEN, 2026-11-22"), "the card says what was run");
    // Mended to the new fact (two real runs of 1.5.14 and 1.5.17, 2026-11-26): whether `agy acp` takes `--tools` was NOT seen. A `session/new` with one stdio entry was taken and a turn called its tool, so the
    // card says that was seen and, beside it, that the answer of the tool reaching the model was not proved.
    assert!(source.contains("SEEN on 1.5.14 and 1.5.17 (2026-11-26, over `agy acp`): a `session/new` with one stdio entry was taken"), "and that a stdio entry of `session/new` was seen taken");
    assert!(source.contains("That the answer of the tool reaches the model was not proved"), "and what was not proved");
    assert_eq!(card.tools_door, ToolsDoor::Stdio, "its `initialize` has no `mcpCapabilities`, and the door stays the protocol's baseline");
}
