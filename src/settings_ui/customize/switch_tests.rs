//! The switch of a server of an agent's own list in Customize (`switch.rs`): a press writes the flag that the agent's own file has for it and the row reads it back; the closed row of a server that
//! one agent alone has ends in it, the open row has one on the line of each agent that has a flag, and where an agent has a flag and a server cannot be switched the line says so in its place.
//! The home is a folder that the test made; no real agent is asked.

use super::tests::Stand;
use super::*;
use crate::settings_ui::window_tests::{click, drawn, said, settings_window, Drawn};
use gpui_kit::TestAppContext;

fn names(boxes: &Drawn) -> Vec<&String> {
    boxes.0.keys().filter(|name| name.starts_with("customize-")).collect()
}

/// What the list that was read last says of the switch of the server `name` under `agent`.
fn switch_of(cx: &mut TestAppContext, view: &Entity<SettingsView>, agent: VendorId, name: &str) -> Option<ServerSwitch> {
    cx.update(|cx| {
        view.read(cx).customize.shelf.list()?.entries[Sort::Servers.index()].iter().find(|entry| entry.agent == Some(agent) && entry.name == name).map(|entry| entry.switch)
    })
}

/// The press is written off the window's thread and the list is read again at the next frame: both are let finish, twice, as a person's two frames would.
fn settle(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle) -> Drawn {
    for _ in 0..2 {
        cx.background_executor.run_until_parked();
        drawn(cx, handle);
    }
    cx.background_executor.run_until_parked();
    drawn(cx, handle)
}

#[gpui_kit::test]
fn a_server_that_one_agent_alone_has_ends_its_closed_row_in_a_switch_and_a_press_writes_that_agents_own_flag_and_a_second_press_writes_it_back(cx: &mut TestAppContext) {
    let stand = Stand::new("switch-closed-row");
    stand.file(".codex/config.toml", "# mine\n[mcp_servers.docs]\ncommand = \"docs-server\"\n");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "customize-pill-servers");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-row-servers-docs-switch"), "{:?}", names(&boxes));
    assert_eq!(switch_of(cx, &view, VendorId::Codex, "docs"), Some(ServerSwitch::On));

    click(cx, handle, "customize-row-servers-docs-switch");
    let boxes = settle(cx, handle);
    let file = stand.home().join(".codex/config.toml");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "# mine\n[mcp_servers.docs]\ncommand = \"docs-server\"\nenabled = false\n", "only the flag was written");
    assert_eq!(switch_of(cx, &view, VendorId::Codex, "docs"), Some(ServerSwitch::Off), "the list was read again and says it is off");
    assert!(!boxes.has("customize-detail"), "a press on the switch does not open the row: {:?}", names(&boxes));
    assert_eq!(std::fs::read_to_string(crate::install::backup_path(&file)).unwrap(), "# mine\n[mcp_servers.docs]\ncommand = \"docs-server\"\n", "the file as it was is kept beside it");

    click(cx, handle, "customize-row-servers-docs-switch");
    settle(cx, handle);
    assert!(std::fs::read_to_string(&file).unwrap().ends_with("command = \"docs-server\"\nenabled = true\n"));
    assert_eq!(switch_of(cx, &view, VendorId::Codex, "docs"), Some(ServerSwitch::On));
}

#[gpui_kit::test]
fn the_open_row_has_a_switch_on_the_line_of_each_agent_that_has_a_flag_and_a_press_changes_that_agents_file_alone(cx: &mut TestAppContext) {
    let stand = Stand::new("switch-lines");
    stand.file(".codex/config.toml", "[mcp_servers.docs]\ncommand = \"docs-server\"\n");
    let opencode = store::Folders::under(stand.home()).mcp_file(Who::try_from(VendorId::OpenCode).expect("the library lists OpenCode"));
    std::fs::create_dir_all(opencode.parent().unwrap()).unwrap();
    std::fs::write(&opencode, r#"{"mcp":{"docs":{"type":"local","command":["docs-server"],"enabled":true}}}"#).unwrap();
    stand.file(".claude/settings.json", "{}");
    stand.file(".claude.json", r#"{"mcpServers":{"docs":{"command":"docs-server"}}}"#);
    stand.file(".hermes/config.yaml", "mcp_servers:\n  docs:\n    command: \"npx\"\n");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "customize-pill-servers");
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("customize-row-servers-docs-switch"), "four agents have this server: the switch is on the line of each, not at the end of the row: {:?}", names(&boxes));

    click(cx, handle, "customize-row-servers-docs");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-line-servers-docs-codex-switch") && boxes.has("customize-line-servers-docs-opencode-switch"), "{:?}", names(&boxes));
    assert!(!boxes.has("customize-line-servers-docs-claude-switch"), "Claude Code keeps whether a server is on elsewhere, and has its own screen for it: {:?}", names(&boxes));
    assert!(boxes.has("customize-line-servers-docs-hermes-no-switch"), "a list in YAML says why it has none: {:?}", names(&boxes));

    click(cx, handle, "customize-line-servers-docs-opencode-switch");
    settle(cx, handle);
    let after: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&opencode).unwrap()).unwrap();
    assert_eq!(after["mcp"]["docs"]["enabled"], serde_json::json!(false));
    assert_eq!(std::fs::read_to_string(stand.home().join(".codex/config.toml")).unwrap(), "[mcp_servers.docs]\ncommand = \"docs-server\"\n", "the other agent's file is as it was");
    assert_eq!((switch_of(cx, &view, VendorId::OpenCode, "docs"), switch_of(cx, &view, VendorId::Codex, "docs")), (Some(ServerSwitch::Off), Some(ServerSwitch::On)));
}

#[gpui_kit::test]
fn a_switch_that_cannot_be_written_says_so_at_the_top_of_the_page_and_changes_nothing(cx: &mut TestAppContext) {
    let stand = Stand::new("switch-refused");
    let file = stand.home().join(".codex/config.toml");
    stand.file(".codex/config.toml", "[mcp_servers.docs]\ncommand = \"docs-server\"\n");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "customize-pill-servers");
    drawn(cx, handle);
    // The file is made unreadable as a TOML after the list was read: the write finds it so and refuses, as it does for a file that changed under the window.
    std::fs::write(&file, "[mcp_servers.docs\ncommand = ").unwrap();
    click(cx, handle, "customize-row-servers-docs-switch");
    cx.background_executor.run_until_parked();
    let after = drawn(cx, handle);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "[mcp_servers.docs\ncommand = ", "nothing was written");
    assert!(!crate::install::backup_path(&file).exists(), "and no copy was kept of a change that was not made");
    let told = said(cx, &view);
    assert!(told.contains("library said: ! Codex:") && told.contains("is not valid TOML"), "{told}\n{:?}", names(&after));
}
