//! `Manage with WORD` in Customize (`customize_manage`): where an agent's own screen does what the page only reads (Cursor Agent's `/mcp` turns a server on and off, and Cursio does not), the
//! agent's line of an open row has a link that starts the agent in a new tab, typed and not run, and the link says which word of its screen to type. The empty list of one picked agent ends in the
//! same link where Cursio has no door of its own to put there. An agent that answers the word as words in a Thread (Claude Code's `/mcp`), one whose screen was not read, and a row that is not the
//! agent's own (Cursio's, or a link from the library) have none. The home is a folder that the test made.

use super::*;
use crate::settings_ui::customize::tests::Stand;
use crate::settings_ui::window_tests::{click, drawn, said, settings_window};
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

/// The lines that the window was asked to type in a new tab.
fn typed_lines(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let lines: Rc<RefCell<Vec<String>>> = Rc::default();
    let heard = lines.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::TypeInNewTab(line) = event {
                heard.borrow_mut().push(line.clone());
            }
        })
    });
    (lines, listening)
}

#[test]
fn the_word_of_an_agents_screen_is_for_a_row_that_is_the_agents_own_and_for_a_kind_that_its_screen_manages() {
    use crate::vendors::VendorId;
    // Mended to the new fact (a real run of 2026-12-12: Devin's `/mcp` and Gemini CLI's `/extensions` answered in a Thread as words): Devin left the agents whose `/mcp` is a door, and Gemini
    // CLI left the ones whose plugins are managed on a screen.
    // The five agents whose `/mcp` is a door, and the word they have for it.
    for (agent, word) in [(VendorId::Cursor, "/mcp"), (VendorId::OpenCode, "/mcps"), (VendorId::Antigravity, "/mcp"), (VendorId::Gemini, "/mcp"), (VendorId::Grok, "/mcps")] {
        assert_eq!(screen_word_for(agent, Sort::Servers, true), Some(word), "{agent:?}");
        assert_eq!(screen_word_for(agent, Sort::Servers, false), None, "{agent:?}: a row that is not its own has no link on that agent's line");
    }
    // Claude Code, Codex, omp and Devin answer `/mcp` as words in a Thread: nothing to leave for.
    for agent in [VendorId::Claude, VendorId::Codex, VendorId::Omp, VendorId::Devin] {
        assert_eq!(screen_word_for(agent, Sort::Servers, true), None, "{agent:?}");
    }
    // Plugins: Claude Code answers `/plugin` itself, omp answers `/plugins` and Gemini CLI `/extensions`; the others install and remove on their screens.
    assert_eq!(screen_word_for(VendorId::Claude, Sort::Plugins, true), None);
    assert_eq!(screen_word_for(VendorId::Omp, Sort::Plugins, true), None);
    assert_eq!(screen_word_for(VendorId::Gemini, Sort::Plugins, true), None);
    for (agent, word) in [(VendorId::Cursor, "/plugin"), (VendorId::Codex, "/plugins"), (VendorId::Antigravity, "/plugin"), (VendorId::Grok, "/plugins")] {
        assert_eq!(screen_word_for(agent, Sort::Plugins, true), Some(word), "{agent:?}");
    }
    // Rules and hooks: Claude Code's `/memory` and `/hooks` are screens.
    assert_eq!(screen_word_for(VendorId::Claude, Sort::Rules, true), Some("/memory"));
    assert_eq!(screen_word_for(VendorId::Claude, Sort::Hooks, true), Some("/hooks"));
    // Kinds that no agent's screen manages are none for every agent.
    for agent in VendorId::ALL {
        for sort in [Sort::Skills, Sort::Commands, Sort::Subagents] {
            assert_eq!(screen_word_for(agent, sort, true), None, "{agent:?} {sort:?}");
        }
    }
}

#[test]
fn where_cursio_does_not_read_a_kind_of_an_agent_its_line_ends_in_the_link_to_its_screen_whatever_the_row_is() {
    use crate::vendors::VendorId;
    // Codex and Grok keep their plugins where Cursio does not look, and their own screens list them (Gemini CLI's `/extensions` is answered in a Thread as words, so its line has no link).
    for (agent, word) in [(VendorId::Codex, "/plugins"), (VendorId::Grok, "/plugins")] {
        assert!(matches!(agent.spec().customize.cell(Sort::Plugins), Cell::Unknown), "{agent:?}: the premise of this test");
        for (source, has) in [(Source::Plugin, false), (Source::Own, false), (Source::Cursio, false), (Source::Plugin, true)] {
            assert_eq!(manage_word(agent, Sort::Plugins, &source, has), Some(word), "{agent:?} {source:?} {has}");
        }
    }
    // Where Cursio does read it, the line has the link only for what is the agent's own.
    assert_eq!(manage_word(VendorId::Cursor, Sort::Servers, &Source::Own, true), Some("/mcp"));
    assert_eq!(manage_word(VendorId::Cursor, Sort::Servers, &Source::Own, false), None);
    assert_eq!(manage_word(VendorId::Cursor, Sort::Servers, &Source::Cursio, true), None);
    // An agent whose own screen has no word for the kind has no link where Cursio does not read it either.
    assert_eq!(manage_word(VendorId::Devin, Sort::Plugins, &Source::Plugin, false), None);
}

#[test]
fn a_row_is_the_agents_own_when_it_has_it_and_the_row_is_neither_cursios_nor_a_link_from_the_library() {
    assert!(is_the_agents_own(&Source::Own, true) && is_the_agents_own(&Source::Plugin, true));
    assert!(!is_the_agents_own(&Source::Own, false) && !is_the_agents_own(&Source::Plugin, false));
    // Cursio gives these and takes them back itself (`Take`, `Set up agents`): an agent's screen is not the place for them.
    assert!(!is_the_agents_own(&Source::Cursio, true) && !is_the_agents_own(&Source::Library, true));
}

#[gpui_kit::test]
fn the_open_row_of_a_server_has_the_link_on_the_line_of_an_agent_whose_screen_manages_servers_and_none_on_the_line_of_one_whose_thread_does(cx: &mut TestAppContext) {
    let stand = Stand::new("manage-servers");
    stand.file(".claude.json", r#"{"mcpServers":{"docs":{"url":"https://docs.example.com/mcp"}}}"#);
    stand.file(".cursor/mcp.json", r#"{"mcpServers":{"docs":{"url":"https://docs.example.com/mcp"}}}"#);
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "customize-pill-servers");
    drawn(cx, handle);
    click(cx, handle, "customize-row-servers-docs");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-line-servers-docs-claude") && boxes.has("customize-line-servers-docs-cursor"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("customize-line")).collect::<Vec<_>>());
    assert!(boxes.has("customize-line-servers-docs-cursor-manage"), "Cursor Agent's own screen manages servers");
    assert!(!boxes.has("customize-line-servers-docs-claude-manage"), "Claude Code answers /mcp as words in a Thread");
    assert!(said(cx, &view).contains("customize manage: cursor /mcp\n"), "{}", said(cx, &view));

    // A press types the agent's program in a new tab, and runs nothing.
    let (typed, _listening) = typed_lines(cx, &view);
    click(cx, handle, "customize-line-servers-docs-cursor-manage");
    assert_eq!(*typed.borrow(), ["cursor-agent"]);
}

#[gpui_kit::test]
fn a_row_that_one_agent_has_does_not_give_a_link_to_an_agent_that_does_not(cx: &mut TestAppContext) {
    let stand = Stand::new("manage-not-its-own");
    stand.file(".claude.json", r#"{"mcpServers":{"docs":{"url":"https://docs.example.com/mcp"}}}"#);
    stand.file(".cursor/mcp.json", r#"{"mcpServers":{"other":{"url":"https://other.example.com/mcp"}}}"#);
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "customize-pill-servers");
    drawn(cx, handle);
    click(cx, handle, "customize-row-servers-docs");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-line-servers-docs-cursor"), "Cursor Agent is listed on the line");
    assert!(!boxes.has("customize-line-servers-docs-cursor-manage"), "the server `docs` is Claude Code's, not Cursor Agent's: its screen has nothing of it to manage");
    assert!(said(cx, &view).contains("customize manage: none\n"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn the_open_rows_of_plugins_rules_and_hooks_have_the_link_on_the_line_of_an_agent_whose_screen_manages_them(cx: &mut TestAppContext) {
    let stand = Stand::new("manage-kinds");
    stand.file(".claude/plugins/installed_plugins.json", r#"{"version":2,"plugins":{"frontend-design@official":[{"scope":"user","version":"1.2.0"}]}}"#);
    stand.file(".cursor/plugins/cache/market/cursor-only/plugin.json", "{}");
    stand.file(".claude/CLAUDE.md", "Be brief.\n");
    stand.file(".claude/settings.json", r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"/usr/local/bin/lint"}]}]}}"#);
    // Mended to the new fact: the agents are chips of their own and a row opens beside the list in the sheet; the page of the settings window has one pane at a time, with the agents in one chip.
    let (_guard, handle, view) = crate::settings_ui::customize::tests::the_sheet(cx);
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    let (typed, _listening) = typed_lines(cx, &view);

    // Plugins: Cursor Agent's screen installs and removes them, and a press types its program; Claude Code answers `/plugin` itself in a Thread, so its plugin has no link.
    click(cx, handle, "customize-pill-plugins");
    drawn(cx, handle);
    click(cx, handle, "customize-row-plugins-cursor-only");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-line-plugins-cursor-only-cursor-manage"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("customize")).collect::<Vec<_>>());
    assert!(said(cx, &view).contains("customize manage: cursor /plugin\n"), "{}", said(cx, &view));
    click(cx, handle, "customize-line-plugins-cursor-only-cursor-manage");
    assert_eq!(*typed.borrow(), ["cursor-agent"]);
    click(cx, handle, "customize-row-plugins-frontend-design");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-line-plugins-frontend-design-claude"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("customize")).collect::<Vec<_>>());
    assert!(!boxes.has("customize-line-plugins-frontend-design-claude-manage"), "Claude Code answers /plugin as words in a Thread");
    assert!(said(cx, &view).contains("customize manage: none\n"), "{}", said(cx, &view));

    // Rules: Claude Code's `/memory` is a screen.
    click(cx, handle, "customize-pill-rules");
    let boxes = drawn(cx, handle);
    let row = boxes.0.keys().find(|name| name.starts_with("customize-row-rules-")).cloned().expect("a row of rules");
    click(cx, handle, &row);
    let boxes = drawn(cx, handle);
    let link = format!("{}-claude-manage", row.replacen("customize-row-", "customize-line-", 1));
    assert!(boxes.has(&link), "{link}: {:?}", boxes.0.keys().filter(|name| name.starts_with("customize")).collect::<Vec<_>>());
    assert!(said(cx, &view).contains("customize manage: claude /memory\n"), "{}", said(cx, &view));

    // Hooks: Claude Code's `/hooks` is a screen.
    click(cx, handle, "customize-pill-hooks");
    drawn(cx, handle);
    click(cx, handle, "customize-row-hooks-pretooluse");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-line-hooks-pretooluse-claude-manage"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("customize")).collect::<Vec<_>>());
    assert!(said(cx, &view).contains("customize manage: claude /hooks\n"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn an_empty_list_of_one_agent_ends_in_the_link_to_its_own_screen_where_cursio_has_no_door_to_put_there(cx: &mut TestAppContext) {
    let stand = Stand::new("manage-empty");
    stand.skill(".claude", "review", "Reads a change");
    stand.skill(".codex", "other", "Something else");
    stand.skill(".cursor", "third", "A third thing");
    // Mended to the new fact: the agents are chips of their own and a row opens beside the list in the sheet; the page of the settings window has one pane at a time, with the agents in one chip.
    let (_guard, handle, view) = crate::settings_ui::customize::tests::the_sheet(cx);
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    let (typed, _listening) = typed_lines(cx, &view);
    click(cx, handle, "customize-pill-plugins");

    // Codex: Cursio does not read its plugins and its own screen manages them, so the card says how to reach it and does not end there.
    click(cx, handle, "customize-agent-codex");
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(boxes.has("customize-empty-manage") && !boxes.has("customize-empty-door"), "{seen}");
    assert!(seen.contains("customize empty: Cursio does not read the plugins of Codex yet"), "{seen}");
    click(cx, handle, "customize-empty-manage");
    assert_eq!(*typed.borrow(), [crate::vendors::VendorId::Codex.spec().tui_binary]);

    // Cursor Agent reads its plugins and has none: its own screen installs them, so the one button is the link, and the example is no longer Claude Code's command.
    click(cx, handle, "customize-agent-cursor");
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(boxes.has("customize-empty-manage") && !boxes.has("customize-empty-door"), "{seen}");
    assert!(seen.contains("customize empty: Add-ons an agent installs for itself"), "{seen}");

    // Claude Code answers `/plugin` in a Thread: nothing to leave for, and the card is as it was, with its example and the documentation.
    click(cx, handle, "customize-agent-claude");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-empty-door") && !boxes.has("customize-empty-manage"), "{}", said(cx, &view));

    // A kind that Cursio has a door for keeps it: the library's form is the one button of an empty Servers list, whichever agent is picked.
    click(cx, handle, "customize-pill-servers");
    click(cx, handle, "customize-agent-cursor");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-empty-door") && !boxes.has("customize-empty-manage"), "{}", said(cx, &view));
}
