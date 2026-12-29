//! What a server of an agent's own list says of being on, by the flag that the agent's own file has for it (`VendorSpec::mcp_switch`), and why a server has no switch where its agent has a flag:
//! the list is YAML, the JSON file has comments that writing it again would lose, or the server is in the project's own file. Throwaway homes, nothing of the real one.

use super::test_home::TestHome as Home;
use super::*;

fn server<'a>(facts: &'a Facts, name: &str) -> &'a ServerFact {
    facts.servers.iter().find(|server| server.name == name).unwrap_or_else(|| panic!("no server {name}: {:?}", facts.servers))
}

/// The agent's own list of servers, as the card names it for this home, written with `text`.
fn put(home: &Home, vendor: VendorId, text: &str) {
    let file = Places::under(vendor, home.home()).user_servers.expect("the card names a list of servers");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

#[test]
fn a_server_of_an_agent_with_a_flag_is_on_or_off_as_its_entry_says_and_one_that_does_not_say_is_on() {
    let home = Home::new("switch-opencode");
    put(&home, VendorId::OpenCode, r#"{"mcp":{"docs":{"type":"local","command":["npx","-y","docs-server"],"enabled":false},"wiki":{"type":"remote","url":"https://w.example/mcp"},"cursio":{"type":"local","command":["cursio","mcp"],"enabled":true}}}"#);
    let facts = home.facts(VendorId::OpenCode);
    assert_eq!(server(&facts, "docs").switch, ServerSwitch::Off);
    assert_eq!(server(&facts, "wiki").switch, ServerSwitch::On);
    assert_eq!(server(&facts, "cursio").switch, ServerSwitch::None, "Cursio's own tools are not one of the person's servers to switch from this list");
}

#[test]
fn grok_is_off_by_its_list_whatever_its_table_says_and_codex_keeps_the_comments_of_its_file_and_still_has_the_switch() {
    let home = Home::new("switch-toml");
    put(&home, VendorId::Grok, "disabled_mcp_servers = [\"docs\"]\n\n[mcp_servers.docs]\ncommand = \"docs-server\"\nenabled = true\n\n[mcp_servers.wiki]\ncommand = \"wiki-server\"\nenabled = true\n");
    let facts = home.facts(VendorId::Grok);
    assert_eq!((server(&facts, "docs").switch, server(&facts, "wiki").switch), (ServerSwitch::Off, ServerSwitch::On));

    put(&home, VendorId::Codex, "# mine\n[mcp_servers.files]\ncommand = \"npx\"\nenabled = false # for now\n");
    let facts = home.facts(VendorId::Codex);
    assert_eq!(server(&facts, "files").switch, ServerSwitch::Off, "TOML is edited in place: comments in it are no reason to refuse");
}

#[test]
fn a_json_file_with_comments_has_no_switch_and_says_why_and_the_same_file_without_them_has_one() {
    let home = Home::new("switch-comments");
    put(&home, VendorId::Antigravity, "{\n  // mine\n  \"mcpServers\": {\"local\": {\"command\": \"npx\", \"disabled\": true}}\n}\n");
    let facts = home.facts(VendorId::Antigravity);
    assert_eq!(server(&facts, "local").switch, ServerSwitch::Cannot(NoSwitch::Comments));
    assert!(facts.servers_notes.is_empty(), "the file reads: it is only that writing it again would lose the comment: {:?}", facts.servers_notes);

    put(&home, VendorId::Antigravity, r#"{"mcpServers":{"local":{"command":"npx","disabled":true}}}"#);
    let facts = home.facts(VendorId::Antigravity);
    assert_eq!(server(&facts, "local").switch, ServerSwitch::Off, "its own word is `disabled`, and it is the other way round");
}

#[test]
fn a_server_of_the_projects_own_file_a_yaml_list_and_an_agent_with_no_flag_have_no_switch_and_the_first_two_say_why() {
    let home = Home::new("switch-none");
    put(&home, VendorId::Codex, "[mcp_servers.mine]\ncommand = \"mine\"\n");
    home.write("project/.codex/config.toml", "[mcp_servers.shared]\nurl = \"https://s.example/mcp\"\n");
    let facts = home.facts(VendorId::Codex);
    assert_eq!(server(&facts, "mine").switch, ServerSwitch::On);
    assert_eq!(server(&facts, "shared").switch, ServerSwitch::Cannot(NoSwitch::Project), "the project's file is the project's to change");

    home.write(".hermes/config.yaml", "mcp_servers:\n  filesystem:\n    command: \"npx\"\n  cursio:\n    command: \"cursio\"\n");
    let facts = home.facts(VendorId::Hermes);
    assert_eq!((server(&facts, "filesystem").switch, server(&facts, "cursio").switch), (ServerSwitch::Cannot(NoSwitch::Yaml), ServerSwitch::None));

    put(&home, VendorId::Claude, r#"{"mcpServers":{"docs":{"command":"docs","enabled":false}}}"#);
    let facts = home.facts(VendorId::Claude);
    assert_eq!(server(&facts, "docs").switch, ServerSwitch::None, "Claude Code keeps whether a server is on elsewhere: its own screen is the door");
}
