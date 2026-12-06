//! What each agent's card is given of Cursio's tools, card by card (build88 h7): every agent but dsh, Codex, Cursor Agent, OpenCode, Gemini CLI and Hermes Agent is given what it always was, byte
//! for byte (the program, its name and its words), and the tools it lists are the ones that `cursio mcp` lists at the level the person set. Cursio's own
//! question tool is in the list of dsh, of Codex (fix188 t2: Codex's card was flipped), of Cursor Agent (2026-11-19: its card was flipped), of OpenCode (b4733: its card was
//! flipped), of Gemini CLI (2026-12-06: its card was flipped) and of Hermes Agent (its card was flipped, and says the address that its `initialize` does not) and in no other's.

use super::tools_door::{dsh, key_of, knock, servers_of, takes_an_address, url_of};
use super::*;
use crate::vendors::VendorId;
use std::sync::mpsc;

/// The names of the tools that the agent of a card is given, by the way its card says: from the door's address for an agent that takes one, and
/// from `cursio mcp` for one that is given the program, which is what the program lists when its agent starts it.
pub(super) fn listed_for(key: &str) -> (Vec<String>, Value) {
    let (tx, _events) = mpsc::channel();
    let mut talk = Talk::new(Options { name: Some(key.into()), ..dsh() });
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, takes_an_address());
    // Mended to the new fact (b5379): an agent that starts only the servers of its own list is given none (`ToolsDoor::File`), so there is no server to list and no name.
    let Some(server) = servers_of(&talk).into_iter().next() else { return (Vec::new(), Value::Null) };
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let answer = if server["type"] == "http" {
        let (status, body) = knock(&url_of(&server), Some(&key_of(&server)), &list);
        assert_eq!(status, 200, "{key}: {body}");
        serde_json::from_str::<Value>(&body).expect("JSON")
    } else {
        let flags: Vec<String> = server["args"].as_array().expect("args").iter().skip(1).filter_map(|word| word.as_str().map(str::to_string)).collect();
        let options = crate::mcp::Options::parse(&flags).expect("what the engine was given");
        let runner = crate::mcp::Spawner::of(std::path::Path::new("/nonexistent/cursio"));
        crate::mcp::Server::new(&options, Box::new(runner)).answer(&list, &crate::mcp::Cancel::default()).expect("an answer")
    };
    let names = answer["result"]["tools"].as_array().expect("tools").iter().filter_map(|tool| tool["name"].as_str().map(str::to_string)).collect();
    (names, server)
}

#[test]
fn the_question_tool_and_the_secret_tool_are_in_the_list_of_dsh_codex_cursor_opencode_gemini_and_hermes_and_in_no_other_and_the_rest_of_each_list_is_the_same() {
    let mut base: Option<Vec<String>> = None;
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let (names, _) = listed_for(card.key);
        // Mended to the new fact (b5379): Devin starts only the servers of its own list (`File`), so a Thread of it is given none and lists none; the pin holds for every other card.
        if card.tools_door == crate::vendors::ToolsDoor::File {
            assert!(names.is_empty(), "{}: a card that says `File` is given no tool server: {names:?}", card.key);
            continue;
        }
        assert!(names.iter().any(|name| name == "pane_list"), "{}: the tools of the level `panes`: {names:?}", card.key);
        // Mended to the new fact (2026-11-19): Cursor Agent is given the question tool too, since its real turns found none of its own in any mode.
        // Mended to the new fact again (b4733): so is OpenCode, whose own question tool is switched off for `opencode acp`.
        // Mended to the new fact (2026-12-06): so is Gemini CLI, which said in a real run that it has none (the cell X3 C08) and says in its `initialize` that it takes an address.
        // Mended to the new fact (its question tool): so is Hermes Agent, which has none either (the same cell). Its `initialize` has no `mcpCapabilities`, but its card says the address (`takes_an_address_unsaid`),
        // and `hermes_question_tool` has the tests with its recorded handshake; this one gives every card the handshake that says `http`, so what it holds is the card's door.
        let is_given = matches!(vendor, VendorId::Dsh | VendorId::Codex | VendorId::Cursor | VendorId::OpenCode | VendorId::Gemini | VendorId::Hermes);
        assert_eq!(names.iter().any(|name| name == "ask_user_question"), is_given, "{}: {names:?}", card.key);
        // The tool that asks for a secret (b2752) comes by the same door and is listed where the question tool is, and nowhere else.
        assert_eq!(names.iter().any(|name| name == "request_secret"), is_given, "{}: {names:?}", card.key);
        let without: Vec<String> = names.into_iter().filter(|name| name != "ask_user_question" && name != "request_secret").collect();
        assert_eq!(*base.get_or_insert_with(|| without.clone()), without, "{}: a card's list is the same tools as every other's", card.key);
    }
}

#[test]
fn cursor_reaches_every_tool_of_its_level_through_the_address_and_the_two_that_ask_the_person_come_last() {
    // 2026-11-19: Cursor Agent's card says `Http`, so its tools no longer come from the program. What it had from the program (the pane tools and
    // the rest of the level `panes`, as Claude Code's card, which stays on the program, still lists them) must be the same tools in the same order
    // from the door, and the tool that asks and the tool that asks for a secret come after them and nothing else is added.
    let (from_the_program, program) = listed_for("claude");
    assert_eq!(program.to_string(), cursio_server(&["mcp"]).to_json().to_string(), "Claude Code's entry is the program: it is what Cursor was given");
    assert!(from_the_program.iter().any(|name| name == "pane_list"), "the level `panes` has the pane tools: {from_the_program:?}");
    let (from_the_door, door) = listed_for("cursor");
    assert_eq!((&door["type"], &door["name"]), (&json!("http"), &json!("cursio")), "the entry is the Thread's address: {door}");
    let expected: Vec<String> = from_the_program.into_iter().chain(["ask_user_question".to_string(), "request_secret".to_string()]).collect();
    assert_eq!(from_the_door, expected, "Cursor's list from the door");
}

#[test]
fn every_card_but_dsh_codex_cursor_opencode_gemini_and_hermes_is_given_the_program_byte_for_byte_as_it_always_was() {
    let always = cursio_server(&["mcp"]).to_json();
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let (_, server) = listed_for(card.key);
        // Mended to the new fact (2026-11-19): Cursor Agent takes an address now, as dsh and Codex do. And (b4733) OpenCode. And (b5379) Devin starts only the tools of its own list, so a Thread of it is sent no
        // entry at all (`devin_tools_door.rs`); the pin held for it, to the byte, while the card said `Stdio`.
        if card.tools_door == crate::vendors::ToolsDoor::File {
            assert!(server.is_null(), "{}: it starts only the tools of its own list, so the Thread sends it no entry: {server}", card.key);
        // And (2026-12-06) Gemini CLI, whose real `initialize` says that it takes an address. And Hermes Agent, whose card says the address that its `initialize` does not.
        } else if matches!(vendor, VendorId::Dsh | VendorId::Codex | VendorId::Cursor | VendorId::OpenCode | VendorId::Gemini | VendorId::Hermes) {
            assert_eq!(server["type"], "http", "{} takes an address", card.key);
        } else {
            assert_eq!(server.to_string(), always.to_string(), "{}: the entry is the program's, to the byte", card.key);
        }
    }
}
