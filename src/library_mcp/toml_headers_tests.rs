//! The key under which the headers of a remote server are written is a fact of the agent: Codex's TOML says `http_headers`, and the TOML table of another agent says `headers` (Grok's
//! `[mcp_servers.NAME.headers]`, as `grok mcp add -H` writes it). It was a fact of the file's TOML shape, so a second agent with a list in TOML would have been given Codex's key, and the
//! headers of its servers would have been ignored by it.

use super::*;
use crate::vendors::VendorId;

fn wiki() -> Server {
    let mut server = Server::remote("wiki", "https://w.example/mcp");
    server.headers.insert("Authorization".to_string(), "t".to_string());
    server
}

#[test]
fn a_toml_list_of_another_agent_than_codex_is_given_its_headers_under_headers() {
    // Grok's card: a list of servers in a TOML file, the shape that Codex's is in. Mended to the new fact (b3781): the card has the file and the shape itself now, and an entry that the Library gives Grok
    // carries `enabled = true`, as `grok mcp add` writes it (`grok_enabled_tests.rs`).
    let grok = VendorId::Grok.spec();
    assert_eq!(entry_of(grok, &wiki()), json!({ "url": "https://w.example/mcp", "headers": { "Authorization": "t" }, "enabled": true }));
    // Codex's own, in the same shape, keeps its key.
    assert_eq!(entry_of(VendorId::Codex.spec(), &wiki()), json!({ "url": "https://w.example/mcp", "http_headers": { "Authorization": "t" } }));
    assert_eq!(entry_for(Agent::Codex, &wiki()), entry_of(VendorId::Codex.spec(), &wiki()), "the agent's door and the card's give the same entry");
}

#[test]
fn every_card_but_codexs_says_headers() {
    for &id in crate::vendors::all() {
        let want = if id == VendorId::Codex { "http_headers" } else { "headers" };
        assert_eq!(id.spec().mcp_headers_key(), want, "{id:?}");
    }
}
