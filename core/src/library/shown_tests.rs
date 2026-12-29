//! What a server of the library says of itself where a person reads it (the line of `library list`, its JSON, the dry run of a change to an agent's file): the values of its
//! environment and headers were never shown, and the arguments of its program and its address are not either where a secret stands in them. Real servers are given a key by a
//! flag (`--api-key VALUE`), in an argument (`--token=VALUE`), or in the address (`https://me:VALUE@host/sse`, `?api_key=VALUE`).

use super::*;
use crate::library_mcp::{entry_for, masked_entry};

/// What each of these says is a secret, and the words that are around it and are not.
fn hostile() -> Vec<(Server, &'static [&'static str], &'static [&'static str])> {
    let stdio = |args: &[&str]| Server::stdio("docs", "npx", args);
    vec![
        (stdio(&["-y", "@acme/mcp", "--api-key", "PLANTEDFLAGVALUE"]), &["PLANTEDFLAGVALUE"], &["@acme/mcp", "--api-key"]),
        (stdio(&["-y", "@acme/mcp", "--token=PLANTEDGLUEDVALUE", "--port", "8080"]), &["PLANTEDGLUEDVALUE"], &["--port", "8080"]),
        (stdio(&["acme-mcp", "--password", "short", "--port", "8080"]), &["short"], &["--port", "8080", "acme-mcp"]),
        (stdio(&["server.js", "--header", "Authorization: Bearer PLANTEDBEARERVALUE"]), &["PLANTEDBEARERVALUE"], &["server.js"]),
        (stdio(&["mcp-remote", "https://me:PLANTEDADDRESSPASS@mcp.example.com/sse"]), &["PLANTEDADDRESSPASS"], &["mcp.example.com"]),
        (Server::remote("web", "https://me:PLANTEDADDRESSPASS@mcp.example.com/sse"), &["PLANTEDADDRESSPASS"], &["mcp.example.com"]),
        (Server::remote("web", "https://mcp.example.com/sse?api_key=PLANTEDQUERYVALUE&v=2"), &["PLANTEDQUERYVALUE"], &["mcp.example.com/sse", "v=2"]),
        (Server::stdio("sh", "sh -c 'API_TOKEN=PLANTEDINLINEVALUE node s.js'", &[]), &["PLANTEDINLINEVALUE"], &["node s.js"]),
    ]
}

#[test]
fn a_server_is_shown_without_the_secrets_that_stand_in_its_arguments_command_and_address() {
    let mut told = Vec::new();
    for (server, gone, kept) in hostile() {
        let masked = server.masked();
        let shown = [server.summary(), format!("{} {:?} {}", masked.command, masked.args, masked.url), format!("{server:?}")];
        for text in &shown {
            for word in gone {
                if text.contains(word) {
                    told.push(format!("{word} is shown in {text:?}"));
                }
            }
        }
        // What the words around it say is still there: the mask takes the secret and not the line.
        for word in kept {
            if !shown[0].contains(word) {
                told.push(format!("{word} is gone from the line of {server:?}: {:?}", shown[0]));
            }
        }
    }
    assert!(told.is_empty(), "{}", told.join("\n"));
}

#[test]
fn the_entry_that_an_agent_is_given_is_shown_without_the_secrets_in_the_shape_of_each_agent() {
    let mut told = Vec::new();
    for (server, gone, _) in hostile() {
        for agent in Agent::all() {
            let shown = masked_entry(&entry_for(*agent, &server)).to_string();
            for word in gone {
                if shown.contains(word) {
                    told.push(format!("{word} is shown for {}: {shown}", agent.title()));
                }
            }
        }
    }
    assert!(told.is_empty(), "{}", told.join("\n"));
}

#[test]
fn a_word_that_is_no_secret_is_shown_as_it_is() {
    let server = Server::stdio("docs", "npx", &["-y", "@acme/mcp", "--port", "8080", "--config", "./docs.json"]);
    let line = server.summary();
    assert!(server.args.iter().all(|arg| line.contains(arg.as_str())), "{line}");
    assert_eq!(server.masked().args, server.args);
    let remote = Server::remote("web", "https://mcp.example.com/sse?v=2");
    assert_eq!(remote.masked().url, remote.url);
}
