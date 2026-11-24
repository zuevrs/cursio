//! The servers that the Library gives to Grok: its list is the TOML `[mcp_servers.NAME]` of `~/.grok/config.toml`, and `grok mcp add` writes `enabled = true` in the table of each, so an entry
//! that Cursio adds is on at once, as the agent's own is. No other agent's entry gains the key (OpenCode's always had it). Stand-in homes, nothing of the real home, no real agent.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::vendors::VendorId;

fn docs() -> Server {
    Server::stdio("docs", "npx", &["-y", "docs-server"])
}

fn wiki() -> Server {
    let mut server = Server::remote("wiki", "https://wiki.example.com/mcp");
    server.headers.insert("Authorization".to_string(), "Bearer t".to_string());
    server
}

#[test]
fn a_server_that_the_library_gives_to_grok_goes_into_its_toml_switched_on_and_what_was_there_stays() {
    let place = Scratch::new("library-grok-enabled");
    let home = crate::os_fs::canonical(&place.create()).unwrap().join("home");
    let file = home.join(".grok/config.toml");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let before = "[cli]\ninstaller = \"npm\"\n\n[mcp_servers.native]\ncommand = \"native-server\"\nenabled = true\n";
    std::fs::write(&file, before).unwrap();
    let library = Library::at(home.join("lib"));
    library.add_server(docs(), false).unwrap();
    library.add_server(wiki(), false).unwrap();
    let folders = Folders::under(&home);
    let grok = Agent::try_from(VendorId::Grok).expect("the library lists Grok");
    assert!(folders.here(grok), "its folder is here, so it is offered servers");

    let said = change(&library, &folders, grok, &["docs".to_string(), "wiki".to_string()], false, false);
    assert!(said.iter().all(|line| !line.bad), "{:?}", said.iter().map(|line| line.text.as_str()).collect::<Vec<_>>());
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("[cli]\ninstaller = \"npm\"\n"), "what the file began with is as it was: {text}");
    let entries: BTreeMap<String, Value> = read_entries(grok, Some(&text)).unwrap().into_iter().collect();
    assert_eq!(entries["native"], json!({ "command": "native-server", "enabled": true }), "the person's own server is as it was");
    assert_eq!(entries["docs"]["enabled"], json!(true), "a server that is added is on, as `grok mcp add` leaves it: {text}");
    assert_eq!(entries["wiki"]["enabled"], json!(true), "so is one that is reached by an address: {text}");
    assert_eq!(entries["wiki"]["headers"], json!({ "Authorization": "Bearer t" }), "and its headers are under the key that Grok reads");
    assert_eq!(entries["docs"], entry_for(grok, &docs()), "what is written is what the Library says it would write");

    // And the Library sees them there.
    let standing: Vec<(String, State)> = states(&library, &folders, grok).unwrap();
    assert!(standing.iter().all(|(_, state)| *state == State::Installed), "{standing:?}");
}

#[test]
fn no_other_agents_entry_has_an_enabled_key_but_opencodes_which_always_had_it() {
    for &agent in Agent::all() {
        for server in [docs(), wiki()] {
            let entry = entry_for(agent, &server);
            let says = entry.get("enabled").is_some();
            let should = matches!(agent.id(), VendorId::Grok | VendorId::OpenCode);
            assert_eq!(says, should, "{agent:?}: {entry}");
        }
    }
}
