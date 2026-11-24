//! A server that Grok's own `mcp disable` switched off (b4019). `grok mcp disable NAME` writes `enabled = false` in the table of the server AND the name in a top-level `disabled_mcp_servers` of
//! the file, and the agent leaves a server off while its name is in that list, whatever its `enabled` says. Giving the server to Grok again from the Library is the way to switch it on: the entry is
//! put back as the Library has it, switched on, and the name is taken out of the list. Stand-in homes, nothing of the real home, no real agent.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::vendors::VendorId;

/// Whether the file lists `name` among the servers that the agent leaves off.
fn listed_off(text: &str, name: &str) -> bool {
    let table: toml::Table = toml::from_str(text).expect("the file is TOML");
    table.get("disabled_mcp_servers").and_then(toml::Value::as_array).is_some_and(|names| names.iter().any(|listed| listed.as_str() == Some(name)))
}

#[test]
fn a_server_that_grok_switched_off_is_on_again_once_the_library_gives_it() {
    let place = Scratch::new("library-grok-switched-off");
    let home = crate::os_fs::canonical(&place.create()).unwrap().join("home");
    let file = home.join(".grok/config.toml");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "[cli]\ninstaller = \"npm\"\n").unwrap();
    let library = Library::at(home.join("lib"));
    library.add_server(Server::stdio("docs", "npx", &["-y", "docs-server"]), false).unwrap();
    let folders = Folders::under(&home);
    let grok = Agent::try_from(VendorId::Grok).expect("the library lists Grok");
    let words = |said: &[Line]| said.iter().map(|line| line.text.clone()).collect::<Vec<_>>();

    // The Library gives the server: it is on.
    let said = change(&library, &folders, grok, &["docs".to_string()], false, false);
    assert!(said.iter().all(|line| !line.bad), "{:?}", words(&said));

    // `grok mcp disable docs`: the table says `enabled = false`, and the name is in the list at the top of the file.
    let given = std::fs::read_to_string(&file).unwrap();
    assert!(given.contains("enabled = true"), "the premise: {given}");
    std::fs::write(&file, format!("disabled_mcp_servers = [\"docs\"]\n{}", given.replace("enabled = true", "enabled = false"))).unwrap();
    let standing = states(&library, &folders, grok).unwrap();
    assert!(standing.iter().all(|(_, state)| *state != State::Installed), "a server that is off in the agent is not installed as the library has it: {standing:?}");

    // Enable: the Library gives it again, and the server is on, as the agent reads the file.
    let said = change(&library, &folders, grok, &["docs".to_string()], false, false);
    assert!(said.iter().all(|line| !line.bad), "{:?}", words(&said));
    let text = std::fs::read_to_string(&file).unwrap();
    let entries: BTreeMap<String, Value> = read_entries(grok, Some(&text)).unwrap().into_iter().collect();
    assert_eq!(entries["docs"]["enabled"], json!(true), "the server is switched on: {text}");
    assert!(!listed_off(&text, "docs"), "and the agent does not list it among the servers it leaves off: {text}");
    assert!(text.contains("[cli]\ninstaller = \"npm\""), "what else the file had is as it was: {text}");
    let standing: Vec<(String, State)> = states(&library, &folders, grok).unwrap();
    assert!(standing.iter().all(|(_, state)| *state == State::Installed), "{standing:?}");
}
