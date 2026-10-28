//! The cards as data (`cursio doctor --agents`) and the count of a preview (`cursio doctor --session`): what the canary reads out of the binary has
//! to be what the cards say, each key set the same for every agent, and nothing of the person's in it.

use super::cards::{self, SCHEMA};
use crate::sessions::{Product, tail};
use crate::testkit::scratch::Scratch;
use crate::vendors::wake::Wake;
use crate::vendors::{ToolsDoor, VendorId};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn agents() -> Vec<Value> {
    cards::document()["agents"].as_array().cloned().unwrap_or_default()
}

fn keys_of(value: &Value) -> BTreeSet<String> {
    value.as_object().map(|object| object.keys().cloned().collect()).unwrap_or_default()
}

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn the_document_has_one_card_for_each_agent_in_the_order_of_the_settings_page() {
    let document = cards::document();
    assert_eq!(document["schema"], SCHEMA);
    assert_eq!(document["acp_protocol"], crate::acp::PROTOCOL);
    assert_eq!(document["cursio"]["version"], env!("CARGO_PKG_VERSION"));
    let found: Vec<String> = agents().iter().map(|agent| agent["key"].as_str().unwrap_or_default().to_string()).collect();
    let wanted: Vec<&str> = VendorId::ALL.iter().map(|id| id.spec().key).collect();
    assert_eq!(found, wanted);
    assert_eq!(found.len(), 9);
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
        assert_eq!(said("tools_door"), if spec.tools_door == ToolsDoor::Http { "http" } else { "stdio" }, "{}", spec.key);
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
        assert_eq!(said("effort")["top_word"], json!(spec.effort_look.word), "{}", spec.key);
    }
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

/// The source of each card, to read the methods it overrides: a file that moves or is split is told here, and the table in `cards.rs` follows it.
const SOURCES: [(VendorId, &str); 9] = [
    (VendorId::Claude, include_str!("../vendors/claude.rs")),
    (VendorId::Codex, include_str!("../vendors/codex.rs")),
    (VendorId::Omp, include_str!("../vendors/omp.rs")),
    (VendorId::Pi, include_str!("../vendors/pi.rs")),
    (VendorId::Cursor, include_str!("../vendors/cursor.rs")),
    (VendorId::OpenCode, include_str!("../vendors/opencode.rs")),
    (VendorId::Gemini, include_str!("../vendors/gemini.rs")),
    (VendorId::Grok, include_str!("../vendors/grok.rs")),
    (VendorId::Dsh, include_str!("../vendors/dsh.rs")),
];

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
    for ((agent, (id, source)), want) in agents().iter().zip(SOURCES).zip(VendorId::ALL) {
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
    assert_eq!(text.lines().count(), 18, "{text}");
    assert!(text.contains("claude") && text.contains("npx -y @agentclientprotocol/claude-agent-acp"), "{text}");
    let dsh = text.lines().skip(16).collect::<Vec<_>>().join("\n");
    assert!(dsh.contains("tools: http") && dsh.contains("wake: resume") && dsh.contains("quirks: 1"), "{dsh}");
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
