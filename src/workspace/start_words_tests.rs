//! A level chosen in the foot of another agent's tab (`start_words.rs`, the owner's A1196): the config that this window holds says it at once, so the line that starts the next Thread of that agent carries
//! it and no other agent's does, a word taken back leaves the table as it was, and every Thread that is open is told. No file is written here (`start_word_told`), and nothing is asked of an agent.

use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::catalogue::{self, Entry, Kind};
use crate::config::StartWord;
use gpui_kit::TestAppContext;

fn key_of(name: &str) -> &'static str {
    crate::vendors::by_name(name).unwrap_or_else(|| panic!("{name} is a card")).spec().key
}

/// The entry of the agent in the catalogue: what the `+` menu and a row of another agent's tab start.
fn entry_of(config: &Config, name: &str) -> Entry {
    let card = crate::vendors::by_name(name).expect("a card");
    catalogue::merged(config).entries.into_iter().find(|entry| !entry.own && entry.kind == Kind::Acp && crate::vendors::by_name(&entry.name) == Some(card)).unwrap_or_else(|| panic!("the catalogue has a Thread of {name}"))
}

#[gpui_kit::test]
fn a_level_told_is_on_the_line_that_starts_the_next_thread_of_that_agent_and_of_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let (codex, claude) = (key_of("Codex"), key_of("Claude Code"));
    handle
        .update(cx, |_, _, cx| {
            workspace.update(cx, |ws, cx| {
                let (plain_codex, plain_claude) = (entry_of(&ws.config, "Codex").start_line_with_starts(&ws.config), entry_of(&ws.config, "Claude Code").start_line_with_starts(&ws.config));
                ws.start_word_told(codex, StartWord::Effort, Some("high".to_string()), cx);
                assert_eq!(ws.config.agent_start.get(codex).and_then(|table| table.effort.as_deref()), Some("high"));
                let line = entry_of(&ws.config, "Codex").start_line_with_starts(&ws.config);
                assert!(line.contains("--effort high"), "the next Thread of Codex starts with the level: {line}");
                assert_eq!(entry_of(&ws.config, "Claude Code").start_line_with_starts(&ws.config), plain_claude, "no other agent's line changes");
                assert_ne!(line, plain_codex);
                assert!(!ws.config.agent_start.contains_key(claude));
                // The word taken back leaves the table as it was: a table with nothing in it is no table.
                ws.start_word_told(codex, StartWord::Effort, None, cx);
                assert!(!ws.config.agent_start.contains_key(codex));
                assert_eq!(entry_of(&ws.config, "Codex").start_line_with_starts(&ws.config), plain_codex);
            })
        })
        .expect("the window is open");
}

#[gpui_kit::test]
fn the_other_words_of_the_table_are_kept_when_the_level_changes_and_the_tools_level_is_no_word_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let codex = key_of("Codex");
    handle
        .update(cx, |_, _, cx| {
            workspace.update(cx, |ws, cx| {
                ws.config.agent_start.insert(codex.to_string(), crate::config::AgentStart { model: Some("gpt-6.1".to_string()), ..Default::default() });
                ws.start_word_told(codex, StartWord::Effort, Some("low".to_string()), cx);
                ws.start_word_told(codex, StartWord::Tools, Some("read".to_string()), cx);
                let table = ws.config.agent_start.get(codex).expect("the table");
                assert_eq!((table.model.as_deref(), table.effort.as_deref(), table.tools), (Some("gpt-6.1"), Some("low"), None), "the model stays, the level is told and the tools are not this foot's");
                ws.start_word_told(codex, StartWord::Effort, None, cx);
                assert_eq!(ws.config.agent_start.get(codex).and_then(|table| table.model.as_deref()), Some("gpt-6.1"), "a table with a word left is kept");
            })
        })
        .expect("the window is open");
}
