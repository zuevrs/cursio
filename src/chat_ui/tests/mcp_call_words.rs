//! A call of a tool of an MCP server says WHICH server and which tool, for every agent that has such a call in the recorded runs (`vendors/traces/*/*.expected`): the row of the call and the card
//! that asks before it say the two names, as Cursor's line says them (`Ran pane_list in cursio`), and not the one name of the wire (`mcp__cursio__pane_list`). Each agent words the call its own way
//! on the wire (`vendors::reword` reads them into one shape); what the Thread is told is read here from the replays, so a recording with another such call is looked at without more work.

use crate::chat::ToolState;
use crate::chat_tools::{is_own_question_tool, server_of};
use crate::chat_ui::ask_card::permission_question;
use crate::chat_ui::rich::{ServerRow, server_row};
use std::collections::BTreeSet;

/// The text between the quotes of `title="..."` on a line of an `.expected` file.
fn title_of(line: &str) -> Option<&str> {
    let rest = line.split_once("title=\"")?.1;
    Some(rest.split_once('"')?.0)
}

/// The titles of the calls of a tool of a server that the replays told the Thread (`ToolBegan`) and of the permissions that were asked for one, each with the agent's folder it was told in.
fn told() -> Vec<(String, bool, String)> {
    let folder = crate::testkit::tree::root().join("core/src/vendors/traces");
    let mut found = Vec::new();
    for agent in std::fs::read_dir(&folder).expect("the folder of the recorded runs").flatten() {
        let Ok(files) = std::fs::read_dir(agent.path()) else { continue };
        for file in files.flatten().filter(|file| file.path().extension().is_some_and(|ext| ext == "expected")) {
            let said = std::fs::read_to_string(file.path()).unwrap_or_default();
            for line in said.lines() {
                let asked = line.starts_with("Ask what=permission ");
                if !(asked || line.starts_with("ToolBegan ")) {
                    continue;
                }
                if let Some(title) = title_of(line).filter(|title| title.starts_with("mcp__")) {
                    found.push((agent.file_name().to_string_lossy().to_string(), asked, title.to_string()));
                }
            }
        }
    }
    found
}

#[test]
fn the_row_and_the_card_of_a_tool_of_a_server_name_the_server_and_the_tool_for_every_agent_that_has_one_in_its_recorded_run() {
    let calls = told();
    let agents: BTreeSet<&str> = calls.iter().map(|(agent, ..)| agent.as_str()).collect();
    // The runs of Claude Code, Droid, Hermes Agent, Gemini CLI, Grok and Antigravity have one; a run that is dropped from the corpus is not a reason to pass.
    assert!(agents.len() >= 6, "the agents with a call of a tool of a server in their recorded runs: {agents:?}");
    assert!(calls.iter().any(|(_, asked, _)| *asked), "at least one recorded run has the card that asks before such a call");
    for (agent, asked, title) in calls {
        let (server, tool) = server_of(&title).unwrap_or_else(|| panic!("{agent}: {title:?} is read as a server and a tool"));
        match server_row(&title, None, ToolState::Done) {
            ServerRow::Tool { server: said_server, name, .. } => assert!(said_server == server && name == tool, "{agent}: the row of {title:?} says {name:?} in {said_server:?}"),
            ServerRow::Title { .. } => panic!("{agent}: the row of {title:?} names no server"),
            // Cursio's own tools that have words of their own say what the call IS: a question put to the person, the computer, a deed of a worker.
            _ => {}
        }
        // Cursio's own question tool is asked in plain words of its own (`own_question_tool_words`); every other tool is asked by its two names.
        if asked && !is_own_question_tool(&title) {
            let question = permission_question("other", &title, None);
            assert!(question.ends_with('?') && question.contains(&tool) && question.contains(&server) && !question.contains("mcp__"), "{agent}: {title:?} is asked as {question:?}");
        }
    }
}
