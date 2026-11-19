//! The level of Cursio's tools that a Thread of one agent is given when a door of the window starts it or takes it again (`Workspace::tools_for_line`): the level that the person set on the page of
//! THAT agent wins over the general one, the rule of the folder still caps it, and a line that starts no Thread has the level of the folder as it always had. No agent runs: the lines
//! are the catalogue's own and only the words that the doors add are read.

use super::super::door_tests::quiet_workspace;
use super::super::popover_kit::window;
use super::*;
use crate::catalogue::{self, Entry, Kind};
use crate::config::{ChatTools, Config};
use crate::vendors;
use gpui_kit::TestAppContext;

/// The Thread of the agent of the card with that key, as the catalogue lists it.
fn entry_of(config: &Config, key: &str) -> Entry {
    let card = vendors::by_key(key).expect("a card of that key");
    catalogue::merged(config)
        .entries
        .into_iter()
        .find(|entry| !entry.own && entry.kind == Kind::Acp && vendors::by_name(&entry.name) == Some(card))
        .unwrap_or_else(|| panic!("the catalogue has a Thread of {key}"))
}

/// What builds a window of the workspace whose config is the text.
fn built(text: &'static str) -> impl FnOnce(&mut Window, &mut Context<Workspace>) -> Workspace {
    move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config = Config::parse(text).unwrap();
        ws
    }
}

#[gpui_kit::test]
fn a_thread_of_an_agent_is_given_the_level_set_for_that_agent_and_another_is_given_the_general_level(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, built("chat_tools = \"panes\"\n\n[agent_start.claude]\ntools = \"read\"\n"));
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let claude = entry_of(&ws.config, "claude").start_line();
        let codex = entry_of(&ws.config, "codex").start_line();
        assert_eq!(ws.tools_for_line(None, &claude), ChatTools::Read, "the level of Claude Code is its own");
        assert_eq!(ws.tools_for_line(None, &codex), ChatTools::Panes, "an agent with none of its own is given the general level");
        assert_eq!(ws.tools_for_line(None, "ls -la"), ChatTools::Panes, "a line that starts no Thread has the level of the folder, as it always had");
    });
}

#[gpui_kit::test]
fn the_line_of_a_new_thread_carries_the_words_of_the_level_of_its_agent(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, built("chat_tools = \"panes\"\n\n[agent_start.claude]\ntools = \"read\"\n\n[agent_start.opencode]\ntools = \"none\"\n"));
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            for (key, level) in [("claude", Some("read")), ("codex", Some("panes")), ("opencode", None)] {
                let plain = entry_of(&ws.config, key).start_line();
                let line = ws.line_for_new_pane(plain, None);
                match level {
                    Some(level) => assert!(line.contains(&format!(" --tools {level} ")), "a new Thread of {key} is given `{level}`: {line}"),
                    // A level of none is no word on the line (`agents::with_chat_tools`): a Thread begins with no tools unless it is given them, so the general level of panes does not reach it.
                    None => {
                        assert!(!line.contains(" --tools "), "a Thread of {key}, whose own level is none, is given no tools although the general level is panes: {line}");
                        assert_eq!(ws.tools_for_line(None, &entry_of(&ws.config, key).start_line()), ChatTools::None, "the level of {key} is its own, and it is none");
                    }
                }
            }
        });
    });
}

#[gpui_kit::test]
fn the_master_switch_gives_every_thread_no_tools_whatever_the_agent_was_set_to(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, built("remote_control = false\n\n[agent_start.claude]\ntools = \"all\"\n"));
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let claude = entry_of(&ws.config, "claude").start_line();
        assert_eq!(ws.tools_for_line(None, &claude), ChatTools::None);
    });
}
