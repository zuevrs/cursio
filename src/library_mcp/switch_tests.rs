//! A switch for each server of an agent's own list (`switch_server`): the flag that the agent's own file has for a server is written in place, whoever put the server there, and nothing else of the
//! file changes. Stand-in homes made by the test, nothing of the real home, no real agent.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::vendors::VendorId;

struct Stand {
    _place: Scratch,
    home: PathBuf,
    library: Library,
    folders: Folders,
}

fn stand(name: &str) -> Stand {
    let place = Scratch::new(name);
    let home = crate::os_fs::canonical(place.create()).unwrap().join("home");
    std::fs::create_dir_all(&home).unwrap();
    Stand { library: Library::at(home.join("lib")), folders: Folders::under(&home), home, _place: place }
}

impl Stand {
    fn agent(&self, id: VendorId) -> Agent {
        Agent::try_from(id).expect("the library lists the agent")
    }

    /// The agent's own list as its card names it: the library's place for an agent that it gives things to, the card's own for the others (Antigravity, Droid).
    fn file_of(&self, id: VendorId) -> PathBuf {
        match Agent::try_from(id) {
            Ok(agent) => self.folders.mcp_file(agent),
            Err(()) => id.spec().mcp_file_under_home(&self.home).expect("the card names a file"),
        }
    }

    /// The agent's list, written with `text`.
    fn write(&self, id: VendorId, text: &str) -> PathBuf {
        let file = self.file_of(id);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, text).unwrap();
        file
    }

    fn switch(&self, id: VendorId, name: &str, on: bool) -> Result<(), String> {
        switch_server(&self.library, id.spec(), &self.file_of(id), name, on)
    }
}

fn json_of(file: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).expect("the file is JSON")
}

fn keys(value: &Value) -> Vec<&str> {
    value.as_object().unwrap().keys().map(String::as_str).collect()
}

/// Whether the file lists `name` among the servers that the agent leaves off.
fn listed_off(text: &str, name: &str) -> bool {
    let table: toml::Table = toml::from_str(text).expect("the file is TOML");
    table.get("disabled_mcp_servers").and_then(toml::Value::as_array).is_some_and(|names| names.iter().any(|listed| listed.as_str() == Some(name)))
}

#[test]
fn a_json_flag_is_written_in_place_with_every_other_key_and_server_as_it_was_and_one_copy_of_the_file_is_kept() {
    let stand = stand("switch-opencode");
    let before = r#"{"$schema":"https://opencode.ai/config.json","theme":"mine","mcp":{"docs":{"type":"local","command":["npx","-y","docs-server"],"enabled":true},"wiki":{"type":"remote","url":"https://w.example/mcp"}}}"#;
    let file = stand.write(VendorId::OpenCode, before);

    stand.switch(VendorId::OpenCode, "docs", false).unwrap();
    let now = json_of(&file);
    assert_eq!(now["mcp"]["docs"]["enabled"], json!(false));
    assert_eq!(keys(&now), ["$schema", "theme", "mcp"], "the keys of the file keep their order");
    assert_eq!(keys(&now["mcp"]["docs"]), ["type", "command", "enabled"], "so do the keys of the server, the flag where it was");
    assert_eq!(now["mcp"]["wiki"], json!({"type": "remote", "url": "https://w.example/mcp"}), "another server is as it was, with no flag put in it");
    assert_eq!(now["theme"], json!("mine"));
    let copy = backup_path(&file);
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), before, "the first change keeps the file as it was beside it");

    // The same server on again, and one that said nothing set on: the copy is still the file as it was, made once.
    stand.switch(VendorId::OpenCode, "docs", true).unwrap();
    stand.switch(VendorId::OpenCode, "wiki", false).unwrap();
    let now = json_of(&file);
    assert_eq!((now["mcp"]["docs"]["enabled"].clone(), now["mcp"]["wiki"]["enabled"].clone()), (json!(true), json!(false)));
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), before, "one copy, the file as it was before the first change");
}

#[test]
fn a_toml_flag_is_set_in_its_place_with_the_comments_of_the_file_kept_and_a_missing_one_goes_at_the_end_of_the_table() {
    let stand = stand("switch-codex");
    let before = "# my settings\nmodel = \"gpt-5\"\n\n[mcp_servers.files]\ncommand = \"npx\"\n# kept off while I look into it\nenabled = false # since monday\n\n[mcp_servers.docs]\ncommand = \"docs-server\"\nargs = [\"--quiet\"]\n";
    let file = stand.write(VendorId::Codex, before);

    stand.switch(VendorId::Codex, "files", true).unwrap();
    stand.switch(VendorId::Codex, "docs", false).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(
        text,
        "# my settings\nmodel = \"gpt-5\"\n\n[mcp_servers.files]\ncommand = \"npx\"\n# kept off while I look into it\nenabled = true # since monday\n\n[mcp_servers.docs]\ncommand = \"docs-server\"\nargs = [\"--quiet\"]\nenabled = false\n",
        "only the two flags changed: {text}"
    );
    assert_eq!(std::fs::read_to_string(backup_path(&file)).unwrap(), before);
}

#[test]
fn grok_goes_off_by_its_flag_and_its_list_of_the_servers_it_leaves_off_and_on_by_taking_the_name_out_again() {
    let stand = stand("switch-grok");
    let file = stand.write(VendorId::Grok, "[cli]\ninstaller = \"npm\"\n\n[mcp_servers.docs]\ncommand = \"docs-server\"\nenabled = true\n\n[mcp_servers.wiki]\ncommand = \"wiki-server\"\nenabled = true\n");

    stand.switch(VendorId::Grok, "docs", false).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    let entries: BTreeMap<String, Value> = read_entries(stand.agent(VendorId::Grok), Some(&text)).unwrap().into_iter().collect();
    assert_eq!((&entries["docs"]["enabled"], &entries["wiki"]["enabled"]), (&json!(false), &json!(true)), "{text}");
    assert!(listed_off(&text, "docs") && !listed_off(&text, "wiki"), "Grok's own `mcp disable` writes the name in the list as well: {text}");
    assert!(text.starts_with("disabled_mcp_servers = [\"docs\"]"), "the list is at the top of the file, before its tables: {text}");

    stand.switch(VendorId::Grok, "wiki", false).unwrap();
    stand.switch(VendorId::Grok, "docs", true).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!listed_off(&text, "docs") && listed_off(&text, "wiki"), "{text}");
    let entries: BTreeMap<String, Value> = read_entries(stand.agent(VendorId::Grok), Some(&text)).unwrap().into_iter().collect();
    assert_eq!((&entries["docs"]["enabled"], &entries["wiki"]["enabled"]), (&json!(true), &json!(false)), "{text}");
    assert!(text.contains("[cli]\ninstaller = \"npm\""), "{text}");
}

#[test]
fn antigravity_and_droid_say_disabled_and_it_is_the_other_way_round() {
    for (id, key) in [(VendorId::Antigravity, "mcpServers"), (VendorId::Droid, "mcpServers")] {
        let stand = stand("switch-disabled");
        let file = stand.write(id, r#"{"mcpServers":{"local":{"command":"npx","args":["-y","package"],"disabled":false},"remote":{"serverUrl":"https://r.example/mcp","disabled":true}}}"#);
        stand.switch(id, "local", false).unwrap();
        stand.switch(id, "remote", true).unwrap();
        let now = json_of(&file);
        assert_eq!((now[key]["local"]["disabled"].clone(), now[key]["remote"]["disabled"].clone()), (json!(true), json!(false)), "{id:?}");
        assert_eq!(keys(&now[key]["local"]), ["command", "args", "disabled"], "{id:?}: the flag stays where the agent put it");
        assert!(now[key]["local"].get("enabled").is_none(), "{id:?}: no other spelling is put in");
    }
}

#[test]
fn a_file_with_comments_in_it_a_missing_server_and_an_agent_with_no_flag_are_refused_and_nothing_is_written() {
    let stand = stand("switch-refused");
    let commented = "{\n  // mine\n  \"mcpServers\": {\"local\": {\"command\": \"npx\", \"disabled\": false}}\n}\n";
    let file = stand.write(VendorId::Antigravity, commented);
    let why = stand.switch(VendorId::Antigravity, "local", false).unwrap_err();
    assert!(why.contains("comments"), "{why}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), commented, "the file is as it was");
    assert!(!backup_path(&file).exists(), "and no copy was made of a change that was not made");

    let file = stand.write(VendorId::Codex, "[mcp_servers.docs]\ncommand = \"docs\"\n");
    let why = stand.switch(VendorId::Codex, "nothing", false).unwrap_err();
    assert!(why.contains("has no server called \"nothing\""), "{why}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "[mcp_servers.docs]\ncommand = \"docs\"\n");

    let why = stand.switch(VendorId::Droid, "docs", false).unwrap_err();
    assert!(why.contains("is not there"), "a file that is not there has no server: {why}");

    stand.write(VendorId::Claude, r#"{"mcpServers":{"docs":{"command":"docs"}}}"#);
    let why = stand.switch(VendorId::Claude, "docs", false).unwrap_err();
    assert!(why.contains("keeps no flag"), "Claude Code keeps whether a server is on elsewhere: {why}");
}

#[test]
fn a_server_that_cursio_put_stays_cursios_when_the_person_switches_it_off_and_giving_it_again_switches_it_on() {
    let stand = stand("switch-ledger");
    let opencode = stand.agent(VendorId::OpenCode);
    let file = stand.write(VendorId::OpenCode, r#"{"mcp":{"own":{"type":"local","command":["own-server"],"enabled":true}}}"#);
    stand.library.add_server(Server::stdio("docs", "npx", &["-y", "docs-server"]), false).unwrap();
    let words = |said: &[Line]| said.iter().map(|line| line.text.clone()).collect::<Vec<_>>();
    let said = change(&stand.library, &stand.folders, opencode, &["docs".to_string()], false, false);
    assert!(said.iter().all(|line| !line.bad), "{:?}", words(&said));

    stand.switch(VendorId::OpenCode, "docs", false).unwrap();
    assert_eq!(json_of(&file)["mcp"]["docs"]["enabled"], json!(false));
    let standing = states(&stand.library, &stand.folders, opencode).unwrap();
    assert!(
        matches!(&standing[0], (name, State::Different(why)) if name == "docs" && why.contains("switched off")),
        "the agent has it off, and the page says so in those words: {standing:?}"
    );

    // Giving it again is what switches it on, as for Grok's own `mcp disable`.
    let said = change(&stand.library, &stand.folders, opencode, &["docs".to_string()], false, false);
    assert!(said.iter().all(|line| !line.bad), "{:?}", words(&said));
    assert_eq!(json_of(&file)["mcp"]["docs"]["enabled"], json!(true));
    assert!(states(&stand.library, &stand.folders, opencode).unwrap().iter().all(|(_, state)| *state == State::Installed));

    // Off once more, and taken back: the entry is still found as Cursio's own, the person's own server is left alone, and the file's first copy goes with the last of Cursio's.
    stand.switch(VendorId::OpenCode, "docs", false).unwrap();
    let said = change(&stand.library, &stand.folders, opencode, &["docs".to_string()], true, false);
    assert!(said.iter().all(|line| !line.bad), "{:?}", words(&said));
    let now = json_of(&file);
    assert!(now["mcp"].get("docs").is_none() && now["mcp"].get("own").is_some(), "{now}");
}

#[test]
fn a_switch_does_not_make_a_server_of_the_persons_own_cursios_and_the_ledger_stays_as_it_was() {
    let stand = stand("switch-own-ledger");
    stand.write(VendorId::Codex, "[mcp_servers.mine]\ncommand = \"mine\"\n");
    stand.switch(VendorId::Codex, "mine", false).unwrap();
    assert!(!stand.library.ledger_file().exists(), "a server that Cursio did not put there leaves no record");
}

#[test]
fn the_state_of_a_server_is_what_the_agents_own_flag_says_and_an_agent_with_none_has_no_switch() {
    let on = |id: VendorId, entry: Value, listed: &[&str]| {
        let listed: Vec<String> = listed.iter().map(|name| name.to_string()).collect();
        ServerSwitch::of(id.spec(), &entry, "docs", &listed)
    };
    assert_eq!(on(VendorId::Codex, json!({"command": "x", "enabled": false}), &[]), ServerSwitch::Off);
    assert_eq!(on(VendorId::Codex, json!({"command": "x"}), &[]), ServerSwitch::On, "an entry that does not say is on");
    assert_eq!(on(VendorId::OpenCode, json!({"enabled": true}), &[]), ServerSwitch::On);
    assert_eq!(on(VendorId::Antigravity, json!({"disabled": true}), &[]), ServerSwitch::Off);
    assert_eq!(on(VendorId::Antigravity, json!({"enabled": false}), &[]), ServerSwitch::On, "the other agent's word means nothing here");
    assert_eq!(on(VendorId::Droid, json!({"disabled": false}), &[]), ServerSwitch::On);
    assert_eq!(on(VendorId::Grok, json!({"enabled": true}), &["docs"]), ServerSwitch::Off, "Grok goes by its list, whatever the table says");
    assert_eq!(on(VendorId::Grok, json!({"enabled": false}), &[]), ServerSwitch::Off);
    for id in [VendorId::Claude, VendorId::Cursor, VendorId::Gemini, VendorId::Devin, VendorId::Pi, VendorId::Hermes, VendorId::Omp] {
        assert_eq!(on(id, json!({"enabled": false, "disabled": true}), &["docs"]), ServerSwitch::None, "{id:?} keeps no flag that Cursio writes");
    }
    assert_eq!((ServerSwitch::On.state(), ServerSwitch::Off.state(), ServerSwitch::None.state(), ServerSwitch::Cannot(NoSwitch::Yaml).state()), (Some(true), Some(false), None, None));
}
