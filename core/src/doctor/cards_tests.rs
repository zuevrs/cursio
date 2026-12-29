//! The cards as data (`cursio doctor --agents`) and the count of a preview (`cursio doctor --session`): what the canary reads out of the binary has
//! to be what the cards say, each key set the same for every agent, and nothing of the person's in it.

use super::cards::{self, SCHEMA};
use crate::sessions::{Product, tail};
use crate::testkit::scratch::Scratch;
use crate::vendors::wake::Wake;
use crate::vendors::{ToolsDoor, VendorId};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use crate::testkit::small::{strings as args};

fn agents() -> Vec<Value> {
    cards::document()["agents"].as_array().cloned().unwrap_or_default()
}

fn keys_of(value: &Value) -> BTreeSet<String> {
    value.as_object().map(|object| object.keys().cloned().collect()).unwrap_or_default()
}

#[test]
fn the_document_has_one_card_for_each_agent_in_the_order_of_the_settings_page() {
    let document = cards::document();
    assert_eq!(document["schema"], SCHEMA);
    assert_eq!(document["acp_protocol"], crate::acp::PROTOCOL);
    assert_eq!(document["cursio"]["version"], env!("CURSIO_VERSION"));
    let found: Vec<String> = agents().iter().map(|agent| agent["key"].as_str().unwrap_or_default().to_string()).collect();
    let wanted: Vec<&str> = VendorId::ALL.iter().map(|id| id.spec().key).collect();
    assert_eq!(found, wanted);
    // Mended to the new fact (the card of Droid): ten cards, and the document has one for each.
    // Mended to the new fact: Hermes Agent is the eleventh card.
    // Mended to the new fact: Antigravity is the twelfth card.
    // Mended to the new fact: Devin is the thirteenth card.
    assert_eq!(found.len(), 13);
    // The same keys for every agent: a card that had a key of its own would be a fact that the canary reads for one agent and not for the others.
    let first = keys_of(&agents()[0]);
    for agent in agents() {
        assert_eq!(keys_of(&agent), first, "{}", agent["key"]);
    }
}

#[test]
fn each_card_of_the_document_says_what_the_card_in_the_code_says() {
    for (agent, id) in agents().iter().zip(VendorId::ALL) {
        let spec = id.spec();
        let said = |key: &str| agent[key].clone();
        assert_eq!(said("display_name"), spec.display_name, "{}", spec.key);
        assert_eq!(said("tui_binary"), spec.tui_binary, "{}", spec.key);
        assert_eq!(said("binaries"), json!(spec.binaries), "{}", spec.key);
        assert_eq!(said("default_acp_command"), json!(spec.default_acp_command), "{}", spec.key);
        assert_eq!(said("starts_as_thread"), spec.starts_as_thread, "{}", spec.key);
        assert_eq!(said("keeps_local_session_files"), spec.keeps_local_session_files, "{}", spec.key);
        assert_eq!(said("asked_sessions"), spec.asked_sessions.is_some(), "{}", spec.key);
        assert_eq!(said("lacks_question_tool"), spec.lacks_question_tool, "{}", spec.key);
        assert_eq!(said("refuses_programs"), spec.refuses_programs, "{}", spec.key);
        assert_eq!(said("client_terminal"), spec.client_terminal, "{}", spec.key);
        // Mended to the new fact (b5379): a card whose agent starts only the servers of its own list says `file`, the third word.
        let door = match spec.tools_door {
            ToolsDoor::Stdio => "stdio",
            ToolsDoor::Http => "http",
            ToolsDoor::File => "file",
        };
        assert_eq!(said("tools_door"), door, "{}", spec.key);
        let way = match spec.wake {
            Wake::Load => "load",
            Wake::Resume => "resume",
            Wake::Never(_) => "never",
        };
        assert_eq!(said("wake")["way"], way, "{}", spec.key);
        assert_eq!(said("side").is_null(), spec.side.is_none(), "{}", spec.key);
        assert_eq!(said("power")["known"], spec.power.is_known(), "{}", spec.key);
        assert_eq!(said("power")["words"].as_array().map_or(0, Vec::len), spec.power.words.len(), "{}", spec.key);
        assert_eq!(said("power")["modes"].as_array().map_or(0, Vec::len), spec.power.mode_power.len(), "{}", spec.key);
        assert_eq!(said("power")["bare"]["mode"].as_str(), spec.power.bare.map(|bare| bare.mode), "{}", spec.key);
        assert_eq!(said("effort")["top_word"], json!(spec.effort_look.word), "{}", spec.key);
    }
}

/// What each card says Send now does, written by hand from what the engine does with a waiting message (`Engine::steer_in_agent`): Codex and omp
/// take it into the turn, Claude Code, OpenCode, Droid and Devin do when the agent says it can (OpenCode 2's `_session/steering`, which 1.19.0 does not say, so it is asked to
/// stop; Droid's and Devin's own flag in `initialize` for a second prompt while the turn runs), and the other seven (Hermes Agent and Antigravity among them: nothing says that
/// their turn takes a message in) stop the turn and send the message as a turn of its own.
// Mended to the new fact (the card of Droid): a tenth row, and Droid has no request for a message into the turn: it stops the turn and sends the message.
// Mended to the new fact: Droid and Devin say in `initialize` that they take a second prompt into the turn that runs (their card names where), so their rows say what Claude Code's card says.
const SEND_NOW: [(&str, &str, &str); 13] = [
    ("claude", "into_turn_when_agent_says", "takes the message into the turn, only when the agent says it can"),
    ("codex", "into_turn", "takes the message into the turn"),
    ("omp", "into_turn", "takes the message into the turn"),
    ("pi", "stops_and_sends", "stops the turn and sends the message"),
    ("cursor", "stops_and_sends", "stops the turn and sends the message"),
    // Mended to the new fact: the card of OpenCode has the request for a message into the turn, so it says what Claude Code's card says.
    ("opencode", "into_turn_when_agent_says", "takes the message into the turn, only when the agent says it can"),
    ("gemini", "stops_and_sends", "stops the turn and sends the message"),
    ("grok", "stops_and_sends", "stops the turn and sends the message"),
    ("dsh", "stops_and_sends", "stops the turn and sends the message"),
    ("droid", "into_turn_when_agent_says", "takes the message into the turn, only when the agent says it can"),
    // Mended to the new fact: Hermes Agent is the eleventh card; its card has no request for a message into the turn, so the turn is stopped and the message sent.
    ("hermes", "stops_and_sends", "stops the turn and sends the message"),
    ("antigravity", "stops_and_sends", "stops the turn and sends the message"),
    ("devin", "into_turn_when_agent_says", "takes the message into the turn, only when the agent says it can"),
];

#[test]
fn each_card_says_in_words_what_send_now_does_with_a_message_that_waits() {
    assert_eq!(SCHEMA, 1, "a key was added to each card and none went: the shape of the document is the same number");
    let found = agents();
    assert_eq!(found.len(), SEND_NOW.len());
    for ((agent, id), (key, way, words)) in found.iter().zip(VendorId::ALL).zip(SEND_NOW) {
        assert_eq!(agent["key"], key, "the table is in the order of the cards");
        assert_eq!(id.spec().key, key);
        // Mended to the new fact (b3884): the object has a third key, `press`, what a press does whichever the card, and `words` is what the card's own way does (what `Steer` does).
        assert_eq!(agent["send_now"], json!({"way": way, "words": words, "press": PRESS}), "{key}");
    }
    // The same words for Codex and omp, and the ones that every other card has: only the cards of Claude Code, OpenCode, Droid and Devin carry the condition.
    let by = |key: &str| found.iter().find(|agent| agent["key"] == key).map(|agent| agent["send_now"]["words"].clone()).unwrap();
    assert_eq!(by("codex"), by("omp"));
    assert_ne!(by("claude"), by("codex"));
    assert!(by("claude").as_str().unwrap().contains("only when the agent says it can"));
    assert_eq!(by("opencode"), by("claude"));
    assert_eq!(by("droid"), by("claude"));
    assert_eq!(by("devin"), by("claude"));
    for other in ["pi", "cursor", "gemini", "grok", "dsh", "hermes", "antigravity"] {
        assert_eq!(by(other), "stops the turn and sends the message", "{other}");
    }
}

/// What a press of Send now does for every card while `queue_send_now` says nothing (b3884: the line said only what the card's own way is, which is what `Steer` does).
const PRESS: &str = "stops the turn and sends the message";

#[test]
fn the_text_of_the_doctor_says_what_a_press_of_send_now_does_for_each_agent_and_what_steer_does() {
    let text = cards::text(&cards::document());
    let lines: Vec<&str> = text.lines().collect();
    // The second line of each agent's two.
    for (at, (key, way, words)) in SEND_NOW.iter().enumerate() {
        assert!(lines[at * 2].starts_with(key), "{key}: {}", lines[at * 2]);
        // Mended to the new fact: the line of pi is said by the road that a Thread of it begins on, its own protocol, which steers the message into the run where pi says it can; it was its card's own line,
        // which is the adapter's and stops the turn (the card's line in the document is still that one: `each_card_says_in_words_what_send_now_does_with_a_message_that_waits`).
        let (way, words) = if *key == "pi" { ("into_turn_when_agent_says", "takes the message into the turn, only when the agent says it can") } else { (*way, *words) };
        let steer = if way == "stops_and_sends" { "Steer does the same".to_string() } else { format!("Steer: {words}") };
        assert!(lines[at * 2 + 1].ends_with(&format!("| send now: {PRESS} ({steer})")), "{key}: {}", lines[at * 2 + 1]);
    }
}

#[test]
fn the_text_says_what_steer_does_on_the_road_that_pi_begins_on_where_its_card_keeps_the_adapters_line() {
    use crate::vendors::{SendNow, pi::DEFAULT_ROUTE};
    let document = cards::document();
    let text = cards::text(&document);
    let line = text.lines().skip_while(|line| !line.starts_with("pi ")).nth(1).expect("pi has a second line");
    assert!(line.ends_with(&format!("(Steer: {})", DEFAULT_ROUTE.words().send_now.words())), "{line}");
    assert!(!line.contains("Steer does the same"), "{line}");
    assert_eq!(DEFAULT_ROUTE.spec().send_now(), SendNow::IntoTurnWhenAgentSays, "the road that is begun on takes the message into the run where pi says it can");
    // The document's own key is the card's, which the check against the real agent reads; the road that is begun on is in `roads`.
    let pi = document["agents"].as_array().and_then(|agents| agents.iter().find(|agent| agent["key"] == "pi")).expect("pi is a card");
    assert_eq!(pi["send_now"]["way"], "stops_and_sends");
    assert_eq!(pi["roads"]["ways"][1]["send_now"]["way"], DEFAULT_ROUTE.words().send_now.key());
    // An agent with one road says its card's own line.
    let opencode = text.lines().skip_while(|line| !line.starts_with("opencode ")).nth(1).expect("opencode has a second line");
    assert!(opencode.ends_with(&format!("(Steer: {})", SendNow::IntoTurnWhenAgentSays.words())), "{opencode}");
}

#[test]
fn the_press_that_the_card_says_is_what_the_setting_does_when_nothing_was_chosen() {
    use crate::config::QueueSendNow;
    // The press is the same for every card because it is `Interrupt`, which stops the turn and asks no card (`send_now_stopping` of the engine, pinned by
    // `chat_ui::window_tests::queue_send_now` and the tests of `Input::SendNowStopping`); that it is what an empty file says is what makes it the press of a person who chose nothing.
    assert_eq!(QueueSendNow::default(), QueueSendNow::Interrupt, "the document says what the press is with no choice made: it is the setting as it begins");
    for agent in agents() {
        assert_eq!(agent["send_now"]["press"], PRESS, "{}", agent["key"]);
    }
}

#[test]
fn a_card_that_has_the_request_for_it_is_the_way_the_doctor_says_and_one_that_does_not_is_not() {
    use crate::vendors::SendNow;
    // The words come out of the card's own methods and not out of a list kept beside them.
    assert_eq!(VendorId::Claude.spec().send_now(), SendNow::IntoTurnWhenAgentSays);
    assert_eq!(VendorId::Codex.spec().send_now(), SendNow::IntoTurn);
    assert_eq!(VendorId::Omp.spec().send_now(), SendNow::IntoTurn);
    // Mended to the new fact: OpenCode has the request now, and is asked of the agent first, as Claude Code is.
    assert_eq!(VendorId::OpenCode.spec().send_now(), SendNow::IntoTurnWhenAgentSays);
    // Mended to the new fact: Droid and Devin name where their `initialize` says that a second prompt is taken into the turn that runs, which is the same condition.
    assert_eq!(VendorId::Droid.spec().send_now(), SendNow::IntoTurnWhenAgentSays);
    assert_eq!(VendorId::Devin.spec().send_now(), SendNow::IntoTurnWhenAgentSays);
    for id in [VendorId::Pi, VendorId::Cursor, VendorId::Gemini, VendorId::Grok, VendorId::Dsh, VendorId::Hermes] {
        assert_eq!(id.spec().send_now(), SendNow::StopsAndSends, "{}", id.spec().key);
    }
    // The three that `Thread`s of Cursio tell a person of Send now by name: the tip is quiet where the agent takes the message into the turn.
    assert!(crate::vendors::steers_in_turn("Codex 0.43.0") && crate::vendors::steers_in_turn("omp 18.13.3"));
    assert!(!crate::vendors::steers_in_turn("Claude Agent 0.99.0"), "Claude Code is asked of the agent first (`Event::TakesInTurn`), not told by its name");
    assert!(!crate::vendors::steers_in_turn("OpenCode 2.2.7"), "OpenCode is asked of the agent first too: 1.19.0 does not take a message into the turn");
    assert!(!crate::vendors::steers_in_turn("Cursor Agent") && !crate::vendors::steers_in_turn(""));
}

/// How a build reaches each agent: by ACP, and for dsh also by its own SDK, a second way that ships off (`AgentRoute::default`). What a person chose for this computer is of this computer and is not in the document.
#[test]
fn the_route_that_a_build_begins_on_is_acp_for_every_card_and_only_dsh_says_that_it_has_a_second_way() {
    use crate::vendors::{AgentRoute, SendNow};
    assert_eq!(AgentRoute::default(), AgentRoute::Acp, "the second way ships off: no Thread begins on it until a person says so or the default is flipped");
    for (agent, id) in agents().iter().zip(VendorId::ALL) {
        let spec = id.spec();
        assert_eq!(agent["route"]["on"], "acp", "{}", spec.key);
        let ways = if id == VendorId::Dsh { json!(["acp", "sdk"]) } else { json!(["acp"]) };
        assert_eq!(agent["route"]["ways"], ways, "{}", spec.key);
        assert_eq!(spec.acp_quirks.sdk_route().is_some(), id == VendorId::Dsh, "{}: the card says the second way, and no name does", spec.key);
        // What a card does on the route that the build begins on is the card's `send_now`; the other cards have the one route, and nothing of it moves with a second.
        assert_eq!(agent["send_now"]["way"], json!(spec.send_now_on(AgentRoute::default()).key()), "{}", spec.key);
        assert_eq!(spec.send_now_on(AgentRoute::Sdk), if id == VendorId::Dsh { SendNow::IntoTurn } else { spec.send_now() }, "{}", spec.key);
    }
    let dsh = agents().into_iter().find(|agent| agent["key"] == "dsh").expect("dsh has a card");
    assert_eq!(
        dsh["route"],
        json!({
            "on": "acp",
            "ways": ["acp", "sdk"],
            "flag": "--profile",
            "values": {"acp": "acp", "sdk": "sdk"},
            "setting": "agent_route",
            "env": "CURSIO_ROUTE_DSH",
            "send_now": {
                "acp": {"way": "stops_and_sends", "words": "stops the turn and sends the message"},
                "sdk": {"way": "into_turn", "words": "takes the message into the turn"},
            },
        })
    );
    // The line that the card starts a Thread with is the first route's: the flag says `acp`, and the build moves it to the other value only where the route says it.
    let line: Vec<String> = VendorId::Dsh.spec().default_acp_command.expect("dsh has a line").split_whitespace().map(str::to_string).collect();
    let route = VendorId::Dsh.spec().acp_quirks.sdk_route().expect("dsh has a second way");
    assert!(!route.is_on(&line), "{line:?}");
    assert!(route.is_on(&route.put_on(&line, AgentRoute::Sdk)), "{line:?}");
}

#[test]
fn the_argv_of_an_agent_is_its_line_cut_at_the_spaces_and_an_adapter_is_named_where_one_is_kept() {
    for agent in agents() {
        let line = agent["default_acp_command"].as_str().unwrap_or_default();
        let argv: Vec<&str> = agent["acp_argv"].as_array().unwrap().iter().map(|word| word.as_str().unwrap()).collect();
        assert_eq!(argv, line.split_whitespace().collect::<Vec<_>>(), "{}", agent["key"]);
    }
    // The three that start through `npx` have an adapter, and no other does: the canary asks `cursio adapters path NAME` for these names.
    let named: Vec<String> = agents().iter().filter(|agent| !agent["adapter"].is_null()).map(|agent| agent["adapter"]["name"].as_str().unwrap().to_string()).collect();
    assert_eq!(named, ["claude", "codex", "pi"]);
}

#[test]
fn doctor_says_the_version_each_adapter_is_pinned_at_in_the_line_that_starts_its_thread() {
    let document = cards::document();
    let text = cards::text(&document);
    let mut said = Vec::new();
    for agent in agents() {
        if agent["adapter"].is_null() {
            continue;
        }
        let key = agent["key"].as_str().unwrap();
        let version = agent["adapter"]["version"].as_str().unwrap_or_else(|| panic!("{key}: the adapter has no pinned version"));
        // The version is the one that stands after the package's name in the line, and that line is what the text prints for the agent.
        let package = agent["adapter"]["package"].as_str().unwrap();
        let line = agent["default_acp_command"].as_str().unwrap();
        assert!(line.ends_with(&format!("{package}@{version}")), "{key}: {line}");
        assert!(text.lines().any(|row| row.starts_with(key) && row.contains(&format!("acp: {line}"))), "{key}: {text}");
        said.push((key.to_string(), version.to_string()));
    }
    let expected = [("claude", "0.115.1"), ("codex", "2.13.0"), ("pi", "0.0.35")];
    assert_eq!(
        said,
        expected.map(|(key, version)| (key.to_string(), version.to_string())),
        "the three versions that the cards pin: the three frames were read on 2026-12-08"
    );
}

/// The source of each card, to read the methods it overrides: a file that moves or is split is told here, and the table in `cards.rs` follows it.
fn sources_text() -> [(VendorId, &'static str); 13] {
    [
        (VendorId::Claude, crate::testkit::tree::read("core/src/vendors/claude.rs")),
        (VendorId::Codex, crate::testkit::tree::read("core/src/vendors/codex.rs")),
        (VendorId::Omp, crate::testkit::tree::read("core/src/vendors/omp.rs")),
        (VendorId::Pi, crate::testkit::tree::read("core/src/vendors/pi.rs")),
        (VendorId::Cursor, crate::testkit::tree::read("core/src/vendors/cursor.rs")),
        (VendorId::OpenCode, crate::testkit::tree::read("core/src/vendors/opencode.rs")),
        (VendorId::Gemini, crate::testkit::tree::read("core/src/vendors/gemini.rs")),
        (VendorId::Grok, crate::testkit::tree::read("core/src/vendors/grok.rs")),
        (VendorId::Dsh, crate::testkit::tree::read("core/src/vendors/dsh.rs")),
        (VendorId::Droid, crate::testkit::tree::read("core/src/vendors/droid.rs")),
        (VendorId::Hermes, crate::testkit::tree::read("core/src/vendors/hermes.rs")),
        (VendorId::Antigravity, crate::testkit::tree::read("core/src/vendors/antigravity.rs")),
        (VendorId::Devin, crate::testkit::tree::read("core/src/vendors/devin.rs")),
    ]
}

/// The names of the methods inside the `impl VendorAcpQuirks for ...` block of a card's source: the lines that open with four spaces and `fn`,
/// from the line that opens the block to the first line that is only a closing brace (the cards write their impls so).
fn overridden(source: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut inside = false;
    for line in source.lines() {
        if line.starts_with("impl VendorAcpQuirks for ") {
            inside = true;
            continue;
        }
        if inside && line == "}" {
            inside = false;
        }
        if inside && let Some(rest) = line.strip_prefix("    fn ") {
            names.insert(rest.split('(').next().unwrap_or_default().to_string());
        }
    }
    names
}

#[test]
fn the_quirks_that_the_document_names_are_the_methods_that_each_card_overrides() {
    for ((agent, (id, source)), want) in agents().iter().zip(sources_text()).zip(VendorId::ALL) {
        assert_eq!(id, want, "the sources are in the order of the cards");
        let said: BTreeSet<String> = agent["acp_quirks"]["on"].as_array().unwrap().iter().map(|name| name.as_str().unwrap().to_string()).collect();
        assert_eq!(
            said,
            overridden(source),
            "{}: the card overrides other methods of VendorAcpQuirks than `QUIRKS` in src/doctor/cards.rs names (mend the table to the card)",
            id.spec().key
        );
        assert_eq!(agent["acp_quirks"]["own"], !said.is_empty(), "{}", id.spec().key);
        // A card that names no impl has the default one, and says so with the table's empty row.
        assert_eq!(source.contains("acp_quirks: &super::NO_QUIRKS"), said.is_empty(), "{}", id.spec().key);
    }
}

// Mended to the new fact: the default road is pi's own protocol now (it was the adapter), and the test is renamed with it.
#[test]
fn pi_has_two_roads_to_a_thread_and_the_one_that_cursio_drives_itself_is_the_default_and_no_other_agent_has_two() {
    let found = agents();
    let roads = |key: &str| found.iter().find(|agent| agent["key"] == key).map(|agent| agent["roads"].clone()).unwrap();
    let pi = roads("pi");
    assert_eq!(pi["default"], "rpc", "a person who says nothing is on pi's own protocol, and the adapter is a word away");
    assert_eq!(pi["setting"], "route in [agent_start.pi]");
    assert_eq!(pi["env"], crate::vendors::pi::ROUTE_ENV);
    let ways = pi["ways"].as_array().expect("the roads are listed");
    assert_eq!(ways.iter().map(|way| way["key"].as_str().unwrap_or_default()).collect::<Vec<_>>(), ["acp", "rpc"]);
    for way in ways {
        for part in ["stop", "queued"] {
            assert!(way[part].as_str().is_some_and(|words| !words.is_empty()), "{way}");
        }
    }
    // What Send now does is told from each road's own card: the adapter stops the turn and sends, the bridge steers the message into the run where pi says it can.
    assert_eq!(ways[0]["send_now"]["way"], "stops_and_sends");
    assert_eq!(ways[1]["send_now"]["way"], "into_turn_when_agent_says");
    assert!(ways[1]["stop"].as_str().unwrap_or_default().contains("abort"), "{}", ways[1]);
    // The card's own line of the document is the adapter's card, as it was (the start line it carries is the adapter's, and the road is chosen when the Thread starts): what each road does is in `roads`.
    let card = found.iter().find(|agent| agent["key"] == "pi").unwrap();
    assert_eq!(card["send_now"]["way"], "stops_and_sends");
    for agent in &found {
        if agent["key"] != "pi" {
            assert!(agent["roads"].is_null(), "{}", agent["key"]);
        }
    }
}

#[test]
fn nothing_of_the_person_is_in_the_document() {
    fn strings(value: &Value, into: &mut Vec<String>) {
        match value {
            Value::String(text) => into.push(text.clone()),
            Value::Array(items) => items.iter().for_each(|item| strings(item, into)),
            Value::Object(fields) => fields.values().for_each(|item| strings(item, into)),
            _ => {}
        }
    }
    let document = cards::document();
    let mut found = Vec::new();
    strings(&document, &mut found);
    assert!(found.len() > 100, "the walk reads the strings of the document: {}", found.len());
    let home = crate::procinfo::home().map(|home| home.to_string_lossy().into_owned()).filter(|home| home.len() > 1);
    for text in &found {
        assert!(!text.starts_with('/') && !text.starts_with('~'), "a path in the document: {text}");
        if let Some(home) = &home {
            assert!(!text.contains(home.as_str()), "the home folder in the document: {text}");
        }
    }
    // And no key of it is an environment variable's or a path's.
    for agent in agents() {
        assert!(agent.get("config_env_var").is_none() && agent.get("default_home_rel").is_none(), "{}", agent["key"]);
    }
}

#[test]
fn the_text_has_two_lines_for_each_agent_and_says_what_the_json_says() {
    let document = cards::document();
    let text = cards::text(&document);
    // Mended to the new fact (the cards of Droid, Hermes Agent, Antigravity and Devin): two lines for each card, and dsh's two are still lines 16 and 17.
    assert_eq!(text.lines().count(), 2 * VendorId::ALL.len(), "{text}");
    assert!(text.contains("claude") && text.contains("npx -y @agentclientprotocol/claude-agent-acp"), "{text}");
    // The second line of each agent stands under its name, also with the longest key (`antigravity`, eleven signs): the key column is as wide as it, and no key is wider.
    for pair in text.lines().collect::<Vec<_>>().chunks(2) {
        assert!(pair[0].find(' ').is_some_and(|end| end <= 11), "the key fits its column: {pair:?}");
        assert!(pair[1].starts_with("            tools:"), "the second line of an agent stands under its name: {pair:?}");
    }
    let dsh = text.lines().skip(16).take(2).collect::<Vec<_>>().join("\n");
    // dsh's card has five quirks since a Stop was seen to leave a background job that an earlier turn began (`local_history`, `stop_leaves_commands`, `stop_left_jobs`,
    // `jobs_kept` and `stop_ends_commands`; it had four with the Stop that left a job of its own turn, and two since fix192 t4), and six since a model that is only another
    // spelling of a route is told by `is_spelling_of_another` (r259): the pin goes to the new fact, it is not loosened.
    // Mended to the new fact again (dsh over its SDK): two more, `prompt_in_turn_flag` and `sdk_route`, the flag where the bridge's `initialize` says that a message goes into the turn and the card's second way in; the pin said `quirks: 6`.
    // Mended to the new fact once more (the plan mode, goal line and compact of a dsh Thread over its SDK): a ninth, `starts_own_turns`, where the bridge's `initialize` says that the agent begins turns of its own; the pin said `quirks: 8`.
    // Mended to the new fact once more (the asks in words about a helper): a tenth, `helper_asks`, which says that the model has a tool of its own to end a helper and to send it a word; the pin said `quirks: 9`.
    // Mended to the new fact once more (its two calls about helpers): an eleventh and a twelfth, `reword_call` (`wait_agent` and `list_agents`) and `result_without_marks` (what the wait gave back); the pin said `quirks: 10`.
    // Mended to the new fact once more (a helper that runs apart): a thirteenth and a fourteenth, `helper_frame` (the call that starts one, a list of the agents and a wait) and `holds_helpers_by_turn` (a helper that no answer ended is closed at the end of the turn after the one that started it); the pin said `quirks: 12`.
    // Mended to the new fact once more (a first message from a home that has no key): a fifteenth, `says_signed_out`, which reads dsh's own sentence about a missing key as a sign-in that was never made; the pin said `quirks: 14`.
    // Mended to the new fact once more (a Stop that leaves a helper at work): a sixteenth and a seventeenth, `stop_leaves_helpers` and the note under such a Stop (`stop_leaves_helpers_note`); the pin said `quirks: 15`.
    // Mended to the new fact once more (the preview that stands until the replay): an eighteenth, `replays_local_history`, which says that the Thread tells the session from dsh's own log; the pin said `quirks: 17`.
    // Mended to the new fact once more (the read of a file that dsh wraps in tags and numbers): a nineteenth, `read_result_without_numbers`, which says the lines of the file and none of the tags; the pin said `quirks: 18`.
    assert!(dsh.contains("tools: http") && dsh.contains("wake: resume") && dsh.contains("quirks: 19"), "{dsh}");
    // And its second line says which route a build begins its Threads on, and what the other one does that this one does not: the only card that says one.
    assert!(dsh.contains("| route: acp (sdk: takes the message into the turn) | send now:"), "{dsh}");
    assert_eq!(text.matches("| route: ").count(), 1, "no other card has a second way in: {text}");
    // Mended to the new fact (the places of the four cards after dsh): they stand in the order of the registry, two lines each, Droid at 18, Hermes Agent at 20, Antigravity at 22 and
    // Devin at 24. Each of the packs wrote its own card as the one after dsh or as the end of the text, and the merge kept all three, so each card takes ITS two lines now.
    // Droid: the program line of its Thread, no session files read, and the floor of its power (a plain start only reads). Mended to the new fact (the real Droid 1.17.0, 2026-11-21, `droid_hooks_tests`):
    // its card has hooks now, so its line says `hooks: hooks`; the pin said `hooks: none`. Mended to the new fact again (2026-11-22): its card has three quirks, the ones about a Stop that
    // leaves a command (`stop_leaves_commands_note`, `stop_leaves_commands`, `stop_ends_commands`); the pin said `quirks: 0`. And a fourth (b5380): `reword_call`, the call of a tool of a server named in its `_meta`.
    // Mended to the new fact again (a message into the turn that runs): a fifth, `prompt_in_turn_flag`, where its handshake says that it takes a second prompt in the turn; the pin said `quirks: 4`.
    // Mended to the new fact once more (the real Droid 1.25.0 of 2026-12-06): a sixth, `starts_own_turns`, for the words it says between prompts; the pin said `quirks: 5`.
    // Mended to the new fact once more (a command that it put in the background): a sixth, `background_command`, which reads `Background process started (PID: N)` as a command that goes on after its call; the pin said `quirks: 5`.
    // Mended to the new fact once more (the two sixths above were each made on their own and the merge kept both): seven, with `starts_own_turns` and `background_command` together; the pin said `quirks: 6`.
    // Mended to the new fact once more (a helper that runs on after the turn): two more, `helper_frame` (the answer `Running in background` of a `Task` call and the end of the call) and `holds_helpers_by_turn` (a helper whose report never came is closed by the turns); the pin said `quirks: 7`.
    // Mended to the new fact once more (the way back of Droid, Gemini CLI, Grok and Antigravity, real runs of 2026-12-09): the card's wake is `load` now, for the program says `loadSession: true` in its `initialize` and
    // answers `session/load` with the old rows; the pin said `wake: never`.
    // Mended to the new fact once more (what a command printed, without the line that says its code): a tenth, `command_result`; the pin said `quirks: 9`.
    // Mended to the new fact once more (a loaded read without its path as the words it printed): an eleventh, `result_without_marks`; the pin said `quirks: 10`.
    let droid = text.lines().skip(18).take(2).collect::<Vec<_>>().join("\n");
    assert!(droid.starts_with("droid ") && droid.contains("acp: droid exec --output-format acp-daemon"), "{droid}");
    assert!(
        droid.contains("tools: stdio") && droid.contains("session files read: no") && droid.contains("wake: load") && droid.contains("quirks: 11")
            && droid.contains("power floor: safe") && droid.contains("hooks: hooks"),
        "{droid}"
    );
    // Antigravity, the twelfth card, after Hermes Agent's: its Thread is `agy acp`, it takes tools over stdio, and no quirk of its tool results is known.
    let agy = text.lines().skip(22).take(2).collect::<Vec<_>>().join("\n");
    assert!(agy.starts_with("antigravity Antigravity   acp: agy acp\n"), "{agy}");
    // Mended to the new fact (a real `agy` 1.5.11, 2026-11-21, `antigravity_hooks_tests`): its card has hooks now, so its second line says `hooks: hooks`.
    // Mended to the new fact (b5380): its card names one quirk, the words of a call of a tool of Cursio's own server (`reword_call`); the pin said `quirks: 0`.
    // Mended to the new fact again (the call that hands work to a helper): a second, `helper_frame`, which words that call as a card named by the helper's role; the pin said `quirks: 1`.
    // Mended to the new fact once more (the plan that its `plan` mode saves as a file): a third quirk, `plan_in_file`, which reads that file's words as the plan; the pin said `quirks: 2`.
    // Mended to the new fact once more (the real Antigravity 1.5.14 of 2026-12-06): a fourth, `starts_own_turns`, for the words it says between prompts; the pin said `quirks: 3`.
    // Mended to the new fact once more (a helper that goes on after its call): a fifth, `holds_helpers_by_turn`, which closes a helper that nothing ended at the end of the turn after the one that launched it; the pin said `quirks: 4`.
    // Mended to the new fact once more (the compaction that it runs and says nothing of, the real Antigravity of 2026-12-09): a sixth, `compaction_without_frames`, which names its command `/compact` so that the Thread says the compaction itself; the pin said `quirks: 5`.
    // Mended to the new fact once more (the header that it writes for its model above what a command printed): a seventh, `normalize_shell_output`, which leaves that header out of the row and keeps the code; the pin said `quirks: 6`.
    // Mended to the new fact once more (the refusal that the service gives as the whole answer to a message, read as a failed turn): an eighth, `failure_in_answer`; the pin said `quirks: 7`.
    assert!(agy.contains("tools: stdio") && agy.contains("quirks: 8") && agy.contains("hooks: hooks"), "{agy}");
    // Devin's card comes last, after Antigravity's: it goes through no adapter. Mended to the new fact (the real go-back of Devin by `session/load`, 2026-12-11, `wake_traces_tests`): its card's wake is `load` now; the pin said
    // `wake: never`. Mended to the new fact (b5379): it
    // starts only the tools of its own list and ignores those of `session/new`, so its card says the third door, `file`; the pin said `tools: stdio`. Mended to the new fact again (b5377): its card names one
    // quirk, the words of a read whose title names no file (`reword_call`); the pin said `has no quirk of its own` and `quirks: 0`.
    // Mended to the new fact again (a message into the turn that runs): a second, `prompt_in_turn_flag`, where its handshake says that it takes mid-turn prompts; the pin said `quirks: 1`.
    // Mended to the new fact once more (a helper's life): a third, `helper_frame`, which words that a helper began and that it is over; the pin said `quirks: 2`.
    // Mended to the new fact once more (a command that it put in the background): a fourth, `background_command`, which reads `cognition.ai/background` in the `_meta` of an open call; the pin said `quirks: 3`.
    // Mended to the new fact once more (the end of a quiet command of the background): a fifth, `command_result`, which leaves Devin's own words for that end out of the row; the pin said `quirks: 4`.
    let devin = text.lines().skip(24).take(2).collect::<Vec<_>>().join("\n");
    assert!(devin.starts_with("devin ") && devin.contains("acp: devin acp") && devin.contains("tools: file") && devin.contains("wake: load") && devin.contains("quirks: 5"), "{devin}");
}

#[test]
fn the_flags_are_taken_where_they_make_sense_and_refused_where_they_do_not() {
    assert_eq!(super::command(&args(&["--agents"])), 0);
    assert_eq!(super::command(&args(&["--agents", "--json"])), 0);
    assert_eq!(super::command(&args(&["--json"])), 2, "--json is for --agents");
    assert_eq!(super::command(&args(&["--agents", "--machines"])), 2, "the cards reach no machine");
    assert_eq!(super::command(&args(&["--agent"])), 2, "a flag that is not one of its own is still refused");
    assert_eq!(super::command(&args(&["--help"])), 0);
}

fn claude_user(text: &str) -> String {
    json!({"type": "user", "cwd": "/w/app", "message": {"role": "user", "content": text}}).to_string()
}

fn claude_said(text: &str) -> String {
    json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": text}]}}).to_string()
}

#[test]
fn a_session_file_is_counted_by_who_said_it_and_no_word_of_it_is_told() {
    let scratch = Scratch::new("doctor-session");
    let path = scratch.create().join("s.jsonl");
    let lines = [claude_user("q0 secret"), claude_said("a0 secret"), claude_said("a0 more"), claude_user("q1"), claude_said("a1")];
    std::fs::write(&path, lines.join("\n") + "\n").unwrap();
    let rows = tail::last_exchanges(Product::Claude, &path, tail::EXCHANGES);
    let counts = cards::preview_counts(Product::Claude, &rows);
    // Two answers in a row are two rows and one run: a replay cannot tell them apart, so the runs are what it is counted against.
    assert_eq!(
        counts,
        json!({"schema": SCHEMA, "product": "claude", "reader": true, "exchanges": 8, "rows": 5, "user": 2, "agent": 3, "runs": {"user": 2, "agent": 2}})
    );
    assert!(!counts.to_string().contains("secret"), "counts, not words: {counts}");
    // Through the flag, as a script asks it.
    assert_eq!(super::command(&args(&["--session", "claude", "--file", path.to_str().unwrap(), "--json"])), 0);
}

#[test]
fn an_agent_whose_files_are_not_read_says_so_and_has_no_rows() {
    let counts = cards::preview_counts(Product::Cursor, &[]);
    assert_eq!(counts["reader"], false);
    assert_eq!((counts["rows"].as_u64(), counts["user"].as_u64(), counts["agent"].as_u64()), (Some(0), Some(0), Some(0)));
    // A file that is not there is no rows, and no error.
    assert_eq!(super::command(&args(&["--session", "claude", "--file", "/nonexistent/cursio-canary/s.jsonl"])), 0);
}

#[test]
fn the_session_flag_wants_an_agent_and_either_an_id_or_a_file() {
    for bad in [
        &["--session"][..],
        &["--session", "nonesuch", "abc"],
        &["--session", "claude"],
        &["--session", "claude", "abc", "--file", "/x"],
        &["--session", "claude", "--file"],
        &["--session", "claude", "abc", "--cwd"],
        &["--session", "claude", "abc", "--bogus"],
    ] {
        assert_eq!(super::command(&args(bad)), 2, "{bad:?}");
    }
}
