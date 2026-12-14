//! `Manage with WORD` on the CLOSED row of Customize with one agent picked (`customize_row`): where the agent's own screen manages the kind, the row ends in the link in place of the quiet words
//! that say whose the file is, so that a person who wants to turn one of its servers off does not open the row first. The open row has the link on the line of the agent and the row above it has
//! none, so that it is not drawn twice; with every agent shown the marks say whose the row is and the rows have no link. The home is a folder that the test made.

use super::*;
use crate::settings_ui::customize::tests::Stand;
use crate::settings_ui::window_tests::{click, drawn};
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

#[gpui_kit::test]
fn with_one_agent_picked_the_closed_row_of_its_own_server_ends_in_the_link_to_its_screen_and_the_open_row_has_it_on_the_agents_line_only(cx: &mut TestAppContext) {
    let stand = Stand::new("manage-closed-row");
    stand.file(".cursor/mcp.json", r#"{"mcpServers":{"docs":{"url":"https://docs.example.com/mcp"}}}"#);
    stand.file(".claude.json", r#"{"mcpServers":{"other":{"url":"https://other.example.com/mcp"}}}"#);
    // Mended to the new fact: the agents are chips of their own and a row opens beside the list in the sheet; the page of the settings window has one pane at a time, with the agents in one chip.
    let (_guard, handle, view) = crate::settings_ui::customize::tests::the_sheet(cx);
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "customize-pill-servers");
    let boxes = drawn(cx, handle);
    let rows = |boxes: &crate::settings_ui::window_tests::Drawn| boxes.0.keys().filter(|name| name.starts_with("customize-row-")).cloned().collect::<Vec<_>>();
    assert!(boxes.has("customize-row-servers-docs") && boxes.has("customize-row-servers-other"), "{:?}", rows(&boxes));
    assert!(!boxes.has("customize-row-servers-docs-manage"), "with every agent shown the marks say whose the row is, and it has no link: {:?}", rows(&boxes));

    // Cursor Agent picked: its own screen manages servers, so the row of its server ends in the link.
    click(cx, handle, "customize-agent-cursor");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-row-servers-docs-manage"), "{:?}", rows(&boxes));
    let (row, link) = (boxes.at("customize-row-servers-docs"), boxes.at("customize-row-servers-docs-manage"));
    assert!(link.x > row.x && link.bottom() > row.y, "the link stands at the right of the words of the row: {link:?} beside {row:?}");

    // Claude Code answers `/mcp` as words in a Thread: its rows have none.
    click(cx, handle, "customize-agent-claude");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-row-servers-other") && !boxes.has("customize-row-servers-other-manage"), "{:?}", rows(&boxes));

    // A press on the link types the agent's program in a new tab, and does not open the row.
    click(cx, handle, "customize-agent-cursor");
    drawn(cx, handle);
    let (typed, _listening) = typed_lines(cx, &view);
    click(cx, handle, "customize-row-servers-docs-manage");
    assert_eq!(*typed.borrow(), ["cursor-agent"]);
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("customize-line-servers-docs-cursor"), "the press on the link left the row closed");

    // The press on the words opens the row: the link is on the line of the agent now, and the row above it has none.
    click(cx, handle, "customize-row-servers-docs");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-line-servers-docs-cursor-manage") && !boxes.has("customize-row-servers-docs-manage"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("customize")).collect::<Vec<_>>());
}
