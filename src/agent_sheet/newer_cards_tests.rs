//! The sheets of the agents that came after the first nine (Droid, Devin, Grok and Hermes Agent): what each says of a file that has only the keys that were seen on a real one, what none of
//! them says or counts, and that what each reads for rules is what its Customize slice lists. Throwaway homes, nothing of the real home, no real agent.

use super::test_home::TestHome as Home;
use super::*;
use serde_json::json;

/// A value that stands where a real secret or an identifier would be: no page says it or counts it.
const SECRET: &str = "FAKE-SECRET-VALUE-5151";

/// The cards that this file reads, which grow as a sheet is added to one.
const NEWER: &[VendorId] = &[VendorId::Droid, VendorId::Devin, VendorId::Grok, VendorId::Hermes];

/// Devin's own folder under a home: where it keeps its settings, its tool servers and its global rules (`.config/devin` on a Mac, `AppData/Roaming/devin` on a PC, as its card says).
const DEVIN_HOME: &str = if cfg!(windows) { "AppData/Roaming/devin" } else { ".config/devin" };

fn shown<'a>(facts: &'a Facts, id: &str) -> Option<&'a str> {
    facts.settings.iter().find(|setting| setting.key.id == id).unwrap_or_else(|| panic!("no key {id}: {:?}", facts.settings)).shown.as_deref()
}

// ---- Droid ----------------------------------------------------------------------------------------------------------------------------

#[test]
fn droid_says_what_its_file_sets_in_the_two_keys_that_were_seen_and_counts_the_folders_without_naming_one() {
    let home = Home::new("droid-seen");
    home.json(
        ".factory/settings.json",
        &json!({
            "logoAnimation": "once",
            "trustedFolders": {
                "/Users/someone/work/alpha": { "trustedAt": "2026-11-02T10:00:00Z" },
                "/Users/someone/work/beta": { "trustedAt": "2026-11-20T09:30:00Z" },
            },
        }),
    );
    let facts = home.facts(VendorId::Droid);
    assert_eq!(facts.title, "Droid");
    let file = facts.file.as_ref().expect("a settings file");
    assert_eq!(file.label, "~/.factory/settings.json");
    assert_eq!(file.format, FileFormat::Json);
    assert!(matches!(file.state, FileState::Found { .. }) && facts.can_open_file() && facts.folder_exists);
    // The one key of the card that was seen and is read as it stands, and the folders only counted.
    assert_eq!(facts.settings.len(), 1);
    assert_eq!(shown(&facts, "logo"), Some("once"));
    assert_eq!(facts.file_notes, ["2 trusted folders are set here. Their values are not shown."]);
    // Not one folder's path or time is in anything that the page says, and nothing of Droid's file is written by the page.
    let said = format!("{facts:?}");
    assert!(!said.contains("alpha") && !said.contains("beta") && !said.contains("2026-11"), "{said}");
    assert!(!facts.writes() && !facts.can_change());
}

#[test]
fn droid_reads_nothing_of_the_keys_that_were_not_seen_and_says_that_nothing_is_set() {
    let home = Home::new("droid-unseen");
    home.json(
        ".factory/settings.json",
        &json!({
            "permissionRules": { "allow": ["Bash(ls)"], "deny": ["Bash(rm)"] },
            "commandAllowlist": ["ls"],
            "commandDenylist": ["rm"],
            "commandBlocklist": ["sudo"],
            "customModels": [{ "model": "x", "apiKey": SECRET }],
        }),
    );
    let facts = home.facts(VendorId::Droid);
    assert!(matches!(facts.file.as_ref().map(|file| &file.state), Some(FileState::Found { .. })));
    assert_eq!(shown(&facts, "logo"), None, "the key that was seen is not in this file");
    assert!(facts.file_notes.is_empty(), "no folder is trusted here: {:?}", facts.file_notes);
    assert!(!format!("{facts:?}").contains(SECRET));
    // No key of the card reads one of the keys that were not seen, and none counts rules.
    let sheet = VendorId::Droid.spec().settings_sheet.expect("a sheet");
    for key in sheet.keys {
        assert_ne!(key.kind, KeyKind::PermissionRules, "{}", key.id);
        assert!(key.paths.iter().all(|path| path[0] == "logoAnimation"), "{}: {:?}", key.id, key.paths);
    }
    assert!(sheet.counted.iter().all(|counted| counted.path == ["trustedFolders"]));
}

#[test]
fn droid_names_the_rule_files_that_its_customize_slice_lists_and_says_which_are_there() {
    let home = Home::new("droid-rules");
    home.write("project/AGENTS.md", "one\ntwo\n");
    home.write("project/.factory/AGENTS.md", "one\n");
    home.write("project/CLAUDE.md", "one\ntwo\nthree\n");
    home.write(".factory/AGENTS.md", "mine\n");
    let facts = home.facts(VendorId::Droid);
    let found: Vec<(&str, usize)> = facts.rules.iter().map(|rule| (rule.label.as_str(), rule.lines)).collect();
    assert_eq!(found, [("AGENTS.md", 2), (".factory/AGENTS.md", 1), ("CLAUDE.md", 3), ("~/.factory/AGENTS.md", 1)]);
    assert!(facts.rules.iter().all(|rule| rule.state == RuleState::Read));
}

// ---- Devin ----------------------------------------------------------------------------------------------------------------------------

#[test]
fn devin_says_its_theme_and_whether_its_shell_setup_is_complete_and_never_the_organization() {
    let home = Home::new("devin-seen");
    home.json(
        &format!("{DEVIN_HOME}/config.json"),
        &json!({ "version": 3, "devin": { "org_id": SECRET }, "shell": { "setup_complete": true }, "theme_mode": "auto" }),
    );
    let facts = home.facts(VendorId::Devin);
    assert_eq!(facts.title, "Devin");
    let file = facts.file.as_ref().expect("a settings file");
    assert_eq!(file.label, format!("~/{DEVIN_HOME}/config.json"));
    assert_eq!(file.format, FileFormat::Json);
    assert!(matches!(file.state, FileState::Found { .. }) && facts.can_open_file());
    assert_eq!(facts.settings.len(), 2);
    assert_eq!(shown(&facts, "theme"), Some("auto"));
    assert_eq!(shown(&facts, "shell_setup"), Some("On"));
    assert!(facts.file_notes.is_empty(), "{:?}", facts.file_notes);
    // The organization is in no key and in no count of the card, and nothing of it is in what the page says.
    let sheet = VendorId::Devin.spec().settings_sheet.expect("a sheet");
    assert!(sheet.counted.is_empty());
    for key in sheet.keys {
        assert!(key.paths.iter().all(|path| path[0] != "devin"), "{}: {:?}", key.id, key.paths);
    }
    assert!(!format!("{facts:?}").contains(SECRET));
    assert!(!facts.writes() && !facts.can_change());
}

#[test]
fn devin_shows_the_switch_as_it_stands_and_a_file_that_has_neither_key_as_nothing_set() {
    let home = Home::new("devin-switch");
    home.json(&format!("{DEVIN_HOME}/config.json"), &json!({ "shell": { "setup_complete": false } }));
    let facts = home.facts(VendorId::Devin);
    assert_eq!(shown(&facts, "shell_setup"), Some("Off"));
    assert_eq!(shown(&facts, "theme"), None);
    let bare = Home::new("devin-bare-file");
    bare.json(&format!("{DEVIN_HOME}/config.json"), &json!({ "version": 3, "devin": { "org_id": SECRET }, "hooks": { "Stop": [] } }));
    let facts = bare.facts(VendorId::Devin);
    assert!(facts.settings.iter().all(|setting| setting.shown.is_none()), "{:?}", facts.settings);
    assert!(!format!("{facts:?}").contains(SECRET));
}

#[test]
fn devin_names_the_rule_files_of_its_customize_slice_and_the_rules_folder_of_the_project_and_no_other() {
    let home = Home::new("devin-rules");
    home.write("project/AGENTS.md", "one\n");
    home.write("project/CLAUDE.md", "one\ntwo\n");
    home.write("project/.devin/rules/style.md", "a\nb\nc\n");
    home.write("project/.devin/rules/notes.txt", "not a rule\n");
    home.write("project/GEMINI.md", "another agent's\n");
    home.write(&format!("{DEVIN_HOME}/AGENTS.md"), "mine\n");
    home.write(".devin/rules/mine.md", "the folder of rules of the home is no place of the sheet\n");
    let facts = home.facts(VendorId::Devin);
    let found: Vec<(&str, usize)> = facts.rules.iter().map(|rule| (rule.label.as_str(), rule.lines)).collect();
    assert_eq!(found, [("AGENTS.md", 1), (format!("~/{DEVIN_HOME}/AGENTS.md").as_str(), 1), ("CLAUDE.md", 2), (".devin/rules/style.md", 3)]);
}

#[test]
fn devin_lists_its_servers_from_its_own_file_and_from_the_two_files_of_the_project() {
    let home = Home::new("devin-servers");
    home.json(&format!("{DEVIN_HOME}/mcp_config.json"), &json!({ "mcpServers": { "own": { "command": "npx", "args": ["-y", "own-server"], "transport": "stdio" } } }));
    home.json("project/.devin/mcp_config.json", &json!({ "mcpServers": { "shared": { "url": "https://docs.example.com/mcp" } } }));
    home.json("project/.devin/mcp_config.local.json", &json!({ "mcpServers": { "private": { "command": "node" } } }));
    let facts = home.facts(VendorId::Devin);
    let servers: Vec<(&str, &str)> = facts.servers.iter().map(|server| (server.name.as_str(), server.scope)).collect();
    assert_eq!(servers, [("own", "you"), ("shared", "project"), ("private", "project")]);
    assert!(facts.servers_notes.is_empty(), "{:?}", facts.servers_notes);
}

// ---- Grok -----------------------------------------------------------------------------------------------------------------------------

#[test]
fn grok_counts_its_marketplace_sources_and_names_none_and_has_no_key() {
    let home = Home::new("grok-seen");
    home.write(
        ".grok/config.toml",
        &format!(
            "[cli]\ninstaller = \"npm\"\n\n[marketplace]\ndefault_skills_installs_purged = true\nofficial_marketplace_auto_installed = true\n\n\
             [[marketplace.sources]]\nname = \"alpha\"\ngit = \"https://user:{SECRET}@git.example.com/alpha.git\"\n\n\
             [[marketplace.sources]]\nname = \"beta\"\ngit = \"https://git.example.com/beta.git\"\n"
        ),
    );
    let facts = home.facts(VendorId::Grok);
    // Mended to the new fact (the tail of 2026-12-06): the card is named Grok Build since the unified program (`display_name`), and the chip keeps the word Grok.
    assert_eq!(facts.title, "Grok Build");
    let file = facts.file.as_ref().expect("a settings file");
    assert_eq!(file.label, "~/.grok/config.toml");
    assert_eq!(file.format, FileFormat::Toml);
    assert!(matches!(file.state, FileState::Found { .. }) && facts.can_open_file());
    assert!(facts.settings.is_empty(), "none of the keys that were seen is a choice for a Thread, so the card names none");
    assert_eq!(facts.file_notes, ["2 marketplace sources are set here. Their values are not shown."]);
    // Not a source's name or address is in what the page says, and nothing of the file is written by the page.
    let said = format!("{facts:?}");
    assert!(!said.contains(SECRET) && !said.contains("alpha") && !said.contains("beta") && !said.contains("git.example.com"), "{said}");
    assert!(!facts.writes() && !facts.can_change());
}

#[test]
fn grok_says_one_source_in_the_singular_and_nothing_for_a_file_that_has_none() {
    let home = Home::new("grok-one");
    home.write(".grok/config.toml", "[[marketplace.sources]]\nname = \"x\"\ngit = \"https://git.example.com/x.git\"\n");
    assert_eq!(home.facts(VendorId::Grok).file_notes, ["1 marketplace source is set here. Its value is not shown."]);
    let bare = Home::new("grok-bare-file");
    bare.write(".grok/config.toml", "[cli]\ninstaller = \"npm\"\n\n[mcp_servers.docs]\ncommand = \"npx\"\n");
    assert!(bare.facts(VendorId::Grok).file_notes.is_empty());
}

#[test]
fn grok_names_agents_md_and_the_rules_folder_of_the_project_and_no_other_file() {
    let home = Home::new("grok-rules");
    home.write("project/AGENTS.md", "one\n");
    home.write("project/CLAUDE.md", "the file of another agent's card\n");
    home.write("project/.grok/rules/style.md", "a\nb\n");
    home.write(".grok/rules/mine.md", "the folder of rules of its own folder is no place of the sheet\n");
    let facts = home.facts(VendorId::Grok);
    let found: Vec<(&str, usize)> = facts.rules.iter().map(|rule| (rule.label.as_str(), rule.lines)).collect();
    assert_eq!(found, [("AGENTS.md", 1), (".grok/rules/style.md", 2)]);
}

#[test]
fn grok_lists_its_servers_from_its_own_file_and_from_the_file_of_the_project() {
    let home = Home::new("grok-servers");
    home.write(".grok/config.toml", "[mcp_servers.docs]\ncommand = \"npx\"\nargs = [\"-y\", \"docs-pkg\"]\n");
    home.write("project/.grok/config.toml", "[mcp_servers.local]\ncommand = \"node\"\n");
    let facts = home.facts(VendorId::Grok);
    let servers: Vec<(&str, &str)> = facts.servers.iter().map(|server| (server.name.as_str(), server.scope)).collect();
    assert_eq!(servers, [("docs", "you"), ("local", "project")]);
    assert!(facts.servers_notes.is_empty(), "{:?}", facts.servers_notes);
}

// ---- Hermes Agent ---------------------------------------------------------------------------------------------------------------------

/// The `config.yaml` of a person who has two servers of their own and Cursio's, with the values that no page says.
fn hermes_config() -> String {
    format!(
        "model:\n  default: x\nmcp_servers:\n  filesystem:\n    command: \"npx\"\n    args: [\"-y\", \"srv\", \"{SECRET}\"]\n  \"remote one\":\n    url: \"https://mcp.example.com/mcp\"\n    headers:\n      Authorization: \"Bearer {SECRET}\"\n  cursio:\n    command: \"/opt/cursio\"\n"
    )
}

#[test]
fn hermes_has_a_door_and_no_settings_file_and_lists_the_names_of_its_servers_and_nothing_else_of_them() {
    let home = Home::new("hermes-seen");
    home.write(".hermes/config.yaml", &hermes_config());
    let facts = home.facts(VendorId::Hermes);
    assert_eq!(facts.title, "Hermes Agent");
    assert!(facts.file.is_none() && !facts.can_open_file(), "its settings are YAML, which nothing here reads, so the sheet names no file");
    assert!(facts.settings.is_empty() && facts.file_notes.is_empty() && facts.folder_exists);
    assert!(!facts.writes() && !facts.can_change());
    let servers: Vec<(&str, &str, &str, bool)> = facts.servers.iter().map(|server| (server.name.as_str(), server.how.as_str(), server.scope, server.ours)).collect();
    assert_eq!(servers, [("filesystem", "", "you", false), ("remote one", "", "you", false), ("cursio", "", "you", true)], "the names in the order of the file, none of what starts a server");
    assert_eq!(facts.servers_from, ["~/.hermes/config.yaml"]);
    assert!(facts.servers_notes.is_empty(), "{:?}", facts.servers_notes);
    assert!(!format!("{facts:?}").contains(SECRET), "no argument and no header is read");
}

#[test]
fn hermes_names_the_rule_files_of_its_customize_slice_and_its_own_soul_and_no_other_file() {
    let home = Home::new("hermes-rules");
    home.write("project/.hermes.md", "one\n");
    home.write("project/AGENTS.md", "one\ntwo\n");
    home.write("project/CLAUDE.md", "one\n");
    home.write("project/.cursorrules", "the file of another agent's card\n");
    home.write(".hermes/SOUL.md", "mine\n");
    let facts = home.facts(VendorId::Hermes);
    let found: Vec<(&str, usize)> = facts.rules.iter().map(|rule| (rule.label.as_str(), rule.lines)).collect();
    assert_eq!(found, [("~/.hermes/SOUL.md", 1), (".hermes.md", 1), ("AGENTS.md", 2), ("CLAUDE.md", 1)]);
    assert!(facts.rules.iter().all(|rule| rule.state == RuleState::Read), "no file is marked as skipped: no run has shown which of them wins");
}

#[test]
fn hermes_reads_the_names_of_its_servers_from_a_yaml_file_whatever_has_happened_to_the_file() {
    /// What a file that was damaged in one way is read as.
    enum Reads {
        /// These names, and no line in words.
        Names(&'static [&'static str]),
        /// No name and one line in words that has the file's name in it and not a word of JSON.
        Words,
        /// Whatever it reads as: only what holds for every file is held.
        Whatever,
    }
    let cases: Vec<(&str, Vec<u8>, Reads)> = vec![
        ("a file of no bytes", Vec::new(), Reads::Names(&[])),
        ("a fresh file whose servers are an example in comments", b"# Hermes\nmodel:\n  default: x\n# mcp_servers:\n#   filesystem:\n#     command: npx\n".to_vec(), Reads::Names(&[])),
        ("a file with other keys only", b"model:\n  default: x\nhooks_auto_accept: false\n".to_vec(), Reads::Names(&[])),
        ("two servers", b"mcp_servers:\n  a:\n    command: x\n  b:\n    url: \"https://x.example.com/mcp\"\nmodel: y\n".to_vec(), Reads::Names(&["a", "b"])),
        ("the key with nothing after it and then the end", b"mcp_servers:\n".to_vec(), Reads::Names(&[])),
        ("a byte order mark first", b"\xEF\xBB\xBFmcp_servers:\n  a:\n    command: x\n".to_vec(), Reads::Whatever),
        ("lines that end in a carriage return", b"mcp_servers:\r\n  a:\r\n    command: x\r\n".to_vec(), Reads::Whatever),
        ("a NUL byte between two lines", b"mcp_servers:\n  a:\n\0    command: x\n".to_vec(), Reads::Whatever),
        ("bytes that are no text", vec![0xff, 0xfe, 0x00, 0x80, 0xc3, 0x28], Reads::Words),
        ("the servers written on one line", b"mcp_servers: {a: {command: x}}\nmodel: y\n".to_vec(), Reads::Words),
        ("a tab under the key", b"mcp_servers:\n\ta:\n\t\tcommand: x\n".to_vec(), Reads::Words),
        ("a list under the key", b"mcp_servers:\n  - a\n  - b\n".to_vec(), Reads::Words),
    ];
    for (what, bytes, reads) in cases {
        let home = Home::new("hermes-yaml");
        let path = home.path(".hermes/config.yaml");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let before = home.snapshot();
        let facts = home.facts(VendorId::Hermes);
        assert_eq!(home.snapshot(), before, "{what}: reading changed what is in the home");
        let names: Vec<&str> = facts.servers.iter().map(|server| server.name.as_str()).collect();
        match reads {
            Reads::Names(want) => assert!(names == want && facts.servers_notes.is_empty(), "{what}: {names:?} {:?}", facts.servers_notes),
            Reads::Words => {
                assert!(names.is_empty() && facts.servers_notes.len() == 1, "{what}: {names:?} {:?}", facts.servers_notes);
                let note = &facts.servers_notes[0];
                assert!(note.contains("config.yaml") && !note.to_lowercase().contains("json"), "{what}: {note}");
            }
            Reads::Whatever => assert!(facts.servers_notes.len() <= 1, "{what}: {:?}", facts.servers_notes),
        }
        assert!(facts.file.is_none(), "{what}: the sheet names no file");
    }
    // A folder in the place of the file is not a plain file, said in words and with no name, and nothing is made or taken away.
    let home = Home::new("hermes-yaml-folder");
    std::fs::create_dir_all(home.path(".hermes/config.yaml")).unwrap();
    let before = home.snapshot();
    let facts = home.facts(VendorId::Hermes);
    assert!(facts.servers.is_empty() && facts.servers_notes == ["~/.hermes/config.yaml: It is not a plain file."], "{:?}", facts.servers_notes);
    assert_eq!(home.snapshot(), before);
}

// ---- all of them ----------------------------------------------------------------------------------------------------------------------

/// What the card's Customize slice lists for rules, as a sheet can say a rule: a file of the agent's own folder or of the project, a folder of the project that holds a rule in each file, and the shared rules file
/// of the project where the card reads it. A folder of the agent's own folder or of the home is a place that a sheet has no word for.
fn listed_by_customize(vendor: VendorId) -> Vec<(&'static str, String)> {
    use crate::vendors::customize::{Base, SHARED, Shape};
    let place = vendor.spec().customize.rules.place().expect("the card reads rules");
    let mut listed: Vec<(&'static str, String)> = Vec::new();
    for spot in place.spots {
        match (spot.base, spot.shape) {
            (Base::Agent, Shape::File) => listed.push(("a file of its folder", spot.path.to_string())),
            (Base::Project, Shape::File) => listed.push(("a file of the project", spot.path.to_string())),
            (Base::Project, Shape::Files(_)) => listed.push(("a folder of the project", spot.path.to_string())),
            _ => {}
        }
    }
    if place.shared {
        listed.extend(SHARED.rules.iter().map(|spot| ("a file of the project", spot.path.to_string())));
    }
    listed.sort();
    listed
}

fn named_by_the_sheet(vendor: VendorId) -> Vec<(&'static str, String)> {
    let sheet = vendor.spec().settings_sheet.expect("a sheet");
    let mut named: Vec<(&'static str, String)> = sheet
        .rules
        .iter()
        .map(|rule| match rule {
            Rule::File { base: RuleBase::Project, name, .. } => ("a file of the project", name.to_string()),
            Rule::File { base: RuleBase::AgentFolder, name, .. } => ("a file of its folder", name.to_string()),
            Rule::Folder { dir } => ("a folder of the project", dir.to_string()),
        })
        .collect();
    named.sort();
    named
}

#[test]
fn the_rule_files_of_each_sheet_are_exactly_those_that_its_customize_slice_lists() {
    for vendor in NEWER {
        assert_eq!(named_by_the_sheet(*vendor), listed_by_customize(*vendor), "{vendor:?}: the sheet names none of its own and leaves none of the card's out");
    }
}

#[test]
fn the_words_of_each_say_what_a_file_holds_and_say_nothing_of_a_running_agent_or_of_a_way_to_ask_nothing() {
    for vendor in NEWER {
        let sheet = vendor.spec().settings_sheet.expect("a sheet");
        let mut said: Vec<&str> = vec![sheet.door];
        for key in sheet.keys {
            said.extend([key.label, key.about]);
            said.extend(key.kind.words().into_iter().map(|word| word.shown));
        }
        for counted in sheet.counted {
            said.extend([counted.one, counted.many]);
        }
        for text in said {
            let lower = text.to_lowercase();
            let tokens: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).collect();
            for claim in ["now", "already", "applied", "immediately", "instantly", "live", "running", "thread", "threads"] {
                assert!(!tokens.contains(&claim), "{vendor:?}: {text:?} says {claim:?}");
            }
            for word in ["bypass", "dangerously", "yolo", "skip permissions", "set it", "change it", "turn it on", "turn it off", "click to", "toggle", "chat", "conversation", "workspace", "machine", "repositor", "hook", "please", "successfully"] {
                assert!(!lower.contains(word), "{vendor:?}: {text:?} has {word:?}");
            }
        }
        // Mended to the new fact (the tail of 2026-12-06): the door of Grok keeps the chip's word, as the menu tests say (`agent_door_tests`), while its card is named Grok Build.
        let named = if matches!(vendor, VendorId::Grok) { "Grok" } else { vendor.spec().display_name };
        assert_eq!(sheet.door, format!("{named} settings"), "{vendor:?}");
    }
}

#[test]
fn a_project_that_is_no_folder_has_no_server_files_and_is_no_fault_of_any_card() {
    // The Customize view of a window with no project reads the project's files below a path under `/dev/null`: a file below a path that is no folder is a file that is not there, and says nothing.
    for vendor in VendorId::ALL {
        if vendor.spec().settings_sheet.is_none() {
            continue;
        }
        let home = Home::new("no-project");
        let facts = Facts::read_in(vendor, &Places::under(vendor, home.home()), Path::new("/dev/null/no-project")).expect("a sheet");
        assert!(facts.servers.is_empty() && facts.servers_notes.is_empty(), "{vendor:?}: {:?} {:?}", facts.servers, facts.servers_notes);
    }
}

#[test]
fn reading_the_files_of_each_changes_no_byte_and_makes_no_file_or_folder_and_a_bare_home_gets_none() {
    let home = Home::new("newer-never-writes");
    home.json(".factory/settings.json", &json!({ "logoAnimation": "once", "trustedFolders": { "/a": { "trustedAt": "x" } } }));
    home.json(&format!("{DEVIN_HOME}/config.json"), &json!({ "theme_mode": "auto", "shell": { "setup_complete": true } }));
    home.json(&format!("{DEVIN_HOME}/mcp_config.json"), &json!({ "mcpServers": { "own": { "command": "npx" } } }));
    home.json("project/.devin/mcp_config.json", &json!({ "mcpServers": { "shared": { "url": "https://docs.example.com/mcp" } } }));
    home.write("project/.devin/rules/style.md", "a\n");
    home.write(".grok/config.toml", "[[marketplace.sources]]\nname = \"x\"\ngit = \"https://git.example.com/x.git\"\n\n[mcp_servers.docs]\ncommand = \"npx\"\n");
    home.write("project/.grok/config.toml", "[mcp_servers.local]\ncommand = \"node\"\n");
    home.write("project/.grok/rules/style.md", "a\n");
    home.write(".hermes/config.yaml", &hermes_config());
    home.write(".hermes/SOUL.md", "mine\n");
    home.write("project/.hermes.md", "one\n");
    home.write("project/AGENTS.md", "one\n");
    let before = home.snapshot();
    for vendor in NEWER {
        for _ in 0..2 {
            let facts = home.facts(*vendor);
            let _ = facts.can_open_file();
        }
        assert_eq!(home.snapshot(), before, "{vendor:?}: reading its sheet wrote a byte, made a file or a folder, or took one away");
    }
    for vendor in NEWER {
        let bare = Home::new("newer-bare");
        let before = bare.snapshot();
        let facts = bare.facts(*vendor);
        assert!(!facts.folder_exists, "{vendor:?}: its folder is not there, and the sheet says so");
        assert_eq!(bare.snapshot(), before, "{vendor:?}: a read made a folder or a file where the agent has none");
    }
}
