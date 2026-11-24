//! The MCP group of Grok's card (b3781): the file that `grok mcp add` writes and the TOML shape it is in, what the Customize view makes of them, and what the Tools page and the Library
//! make of them. Facts of the card as data: no window, no real agent.

use super::*;
use crate::mcp_setup::{Apart, apart};

#[test]
fn grok_names_its_servers_file_and_shape_and_is_an_agent_of_the_library_for_servers_and_not_for_skills() {
    let card = VendorId::Grok.spec();
    assert_eq!((card.mcp_config_rel, card.mcp_shape), (Some("config.toml"), Some(McpConfigShape::CodexToml)), "`grok mcp add -s user` writes `[mcp_servers.NAME]` into `config.toml` of its folder");
    assert_eq!(card.mcp_project_discovery_rels, [".grok/config.toml"], "and `-s project` into the one in `.grok` of the folder it is run in");
    assert_eq!((card.mcp_remote_url_key, card.mcp_entry_has_type), ("url", false), "a server that is reached is `url = \"...\"`, with no `type`");
    assert!(matches!(card.customize.servers, crate::vendors::customize::Cell::Has(_)), "the Customize view reads the file");

    // Cursio writes no table of its own into it: `grok mcp add` is the way in, and the Tools page says that the way is not Cursio's yet, not that the place is unknown.
    assert!(!card.mcp_install && card.mcp_cli_setup.is_none());
    assert_eq!(apart(VendorId::Grok), Some(Apart::NoWay));

    // The Library gives it servers, and gives it no skills for the reason the card says.
    let agent = crate::library::Agent::try_from(VendorId::Grok).expect("the Library lists Grok");
    assert!(crate::library::Agent::all().contains(&agent));
    // The file that it writes a server into is that one, in the folder of the agent.
    let home = std::path::Path::new("h");
    assert_eq!(crate::library::Folders::under(home).mcp_file(agent), home.join(".grok").join("config.toml"));
    assert!(!agent.has_skills() && agent.no_skills_because().is_some_and(|why| !why.is_empty()));
}
