//! What a Thread of Hermes Agent is told about starting another agent. It keeps the tools of a tool server out of its own list, behind `tool_search`, and it reads neither the `instructions` of a server (where Cursio says
//! that `agent_start` is how an agent is started, and what to do after it) nor a `systemPrompt` of `session/new`: the note of its first turn is the one place that can tell it. SEEN on 2026-12-09 in a Thread of a real
//! Hermes Agent 0.23.2 that was told only that it could "run agents in Cursio's panes": asked for OpenCode, it typed `opencode run` into its own terminal, and told to go through Cursio it typed the same line into a shell
//! pane, so Cursio showed no helper. The recorded frames of 0.23.2 (`vendors/traces/hermes/hermes_tools.jsonl`, `hermes_question.jsonl`) say what its handshake takes and how it names its search. No Hermes is started here.
//! NOT seen: a real Hermes that was given the new words (owed: a real check on the flash route).

use super::dialect_helpers::thread_of;
use super::*;
use crate::acp::system_paragraph::{advertised, takes_field};
use crate::briefing::{Fact, thread_briefing};
use crate::config::ChatTools;
use crate::hint::Kept;
use crate::mcp::{Group, Options as ToolOptions, all_tools};
use crate::vendors::VendorId;
use std::sync::mpsc;

/// The frames of a recording, one JSON-RPC line each.
fn frames_of(recording: &str) -> Vec<Value> {
    recording.lines().filter(|line| !line.trim().is_empty()).map(|line| serde_json::from_str(line).expect("a recorded line is JSON")).collect()
}

/// The two recordings of the real Hermes Agent 0.23.2 that name its own tools: the call of Cursio's `pane_list`, and the turn in which it searched for a question tool.
fn recorded() -> [Vec<Value>; 2] {
    [frames_of(include_str!("../../vendors/traces/hermes/hermes_tools.jsonl")), frames_of(crate::testkit::tree::read("core/src/vendors/traces/hermes/hermes_question.jsonl"))]
}

/// What the agent is sent as the first turn of a Thread of Hermes Agent whose tools are at the level `tools`, as the window starts it, after the handshake that the real one gave: one text.
fn first_turn_at(tools: ChatTools) -> String {
    let says = recorded()[0][0]["result"]["agentCapabilities"].clone();
    let mut talk = Talk::new(Options { tools, mcp_servers: vec![cursio_server(&["mcp"])], ..thread_of(VendorId::Hermes) });
    talk.engine.tells_where_by(|| true);
    talk.engine.custom_instructions_by(String::new);
    let (tx, _events) = mpsc::channel();
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, says);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "local-1"}}));
    talk.says(chat::Input::Say { text: "start another agent".into(), files: vec![] });
    talk.sent.iter().rev().find(|line| line["method"] == "session/prompt").expect("the first turn was sent").to_string()
}

#[test]
fn the_recorded_hermes_takes_no_system_prompt_and_names_its_search_as_its_card_does() {
    let search = VendorId::Hermes.spec().acp_quirks.tool_search().expect("the card of Hermes Agent names the tool that looks the tools of a server up");
    let mut searches = 0;
    for frames in recorded() {
        // Its handshake has no system prompt, so the note of the first turn is the one way to tell it; the card says the same.
        assert!(!advertised(&frames[0]["result"]["agentCapabilities"]), "{}", frames[0]);
        for frame in &frames {
            let update = &frame["params"]["update"];
            let Some(title) = update["title"].as_str().filter(|_| update["sessionUpdate"] == "tool_call") else { continue };
            if title.starts_with("tool_search") {
                assert_eq!(title.split(':').next(), Some(search), "{title}");
                searches += 1;
            }
        }
    }
    assert!(!takes_field(VendorId::Hermes), "its Thread is told in a note");
    assert!(searches > 0, "the recorded Hermes searched for tools");
    // No other card names a search: every other agent has the tools of a server in front of it, or reads what the server says of itself.
    for vendor in VendorId::ALL {
        assert_eq!(vendor.spec().acp_quirks.tool_search().is_some(), vendor == VendorId::Hermes, "{}", vendor.spec().key);
    }
}

#[test]
fn the_first_turn_of_a_hermes_that_can_start_agents_says_how_to_find_the_tool_that_does_and_what_goes_after_it() {
    for tools in [ChatTools::Panes, ChatTools::All] {
        let prompt = first_turn_at(tools);
        for word in ["`tool_search`", "`agent_start`", "`pane_wait`", "`pane_read`", "`agent_prompt`", "`pane_spawn`", "in a terminal of your own"] {
            assert!(prompt.contains(word), "{tools:?}: {word} is in the note of the first turn: {prompt}");
        }
    }
    // Where its tools only read there is no tool that starts an agent to name, and where it has none there is nothing to find: a note is sent, and says nothing of either.
    for tools in [ChatTools::Read, ChatTools::None] {
        let prompt = first_turn_at(tools);
        assert!(prompt.contains("End of Cursio's note"), "{tools:?}: {prompt}");
        assert!(!prompt.contains("agent_start") && !prompt.contains("tool_search"), "{tools:?}: {prompt}");
    }
}

#[test]
fn no_other_agent_is_told_it_and_the_words_stay_a_sentence_or_two_with_no_number() {
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        for tools in [ChatTools::None, ChatTools::Read, ChatTools::Panes, ChatTools::All] {
            let said = thread_briefing(Some(card), tools, true, false, Kept::TODAY);
            let words = said.words_of(Fact::Tools).expect("a Thread always says what tools it has");
            let told = words.contains("`agent_start`");
            assert_eq!(told, vendor == VendorId::Hermes && matches!(tools, ChatTools::Panes | ChatTools::All), "{}, {tools:?}: {words}", card.key);
            assert!(!words.contains('\n') && words.chars().count() <= 700 && !words.chars().any(|letter| letter.is_ascii_digit()), "{}, {tools:?}: {words}", card.key);
        }
    }
}

#[test]
fn every_tool_the_words_name_is_a_tool_of_the_panes_that_the_level_serves() {
    for tools in [ChatTools::Panes, ChatTools::All] {
        let args: Vec<String> = tools.serve().expect("a level that gives tools").iter().map(|word| word.to_string()).collect();
        let served = all_tools(&ToolOptions::parse(&args).expect("the words of the level"));
        let words = thread_briefing(Some(VendorId::Hermes.spec()), tools, true, false, Kept::TODAY).words_of(Fact::Tools).expect("the tools are said").to_string();
        // The words between backticks are names of tools, but for `tool_search` (the agent's own) and the field `prompt`.
        let mut named = 0;
        for name in words.split('`').skip(1).step_by(2).filter(|name| name.starts_with("agent_") || name.starts_with("pane_")) {
            let tool = served.iter().find(|tool| tool.name == name).unwrap_or_else(|| panic!("{tools:?}: `{name}` is not a tool that this level serves: {words}"));
            assert!(tool.group == Group::Panes, "{tools:?}: `{name}` is a tool of the panes");
            named += 1;
        }
        assert_eq!(named, 5, "{tools:?}: agent_start, pane_wait, pane_read, agent_prompt and pane_spawn: {words}");
    }
}

#[test]
fn only_a_server_that_serves_the_panes_and_does_more_than_read_can_start_an_agent() {
    let starts = |words: &[&str]| {
        let args: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        ToolOptions::parse(&args).expect("options of `cursio mcp`").starts_agents()
    };
    let can: [&[&str]; 4] = [&[], &["--panes"], &["--all"], &["--browser", "--panes"]];
    let cannot: [&[&str]; 4] = [&["--read-only"], &["--panes", "--read-only"], &["--browser"], &["--project", "--publish"]];
    for words in can {
        assert!(starts(words), "{words:?}");
    }
    for words in cannot {
        assert!(!starts(words), "{words:?}");
    }
}
