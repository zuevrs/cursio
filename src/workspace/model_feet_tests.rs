//! The plan of the first menu in a window whose list of agents is the window's own (the owner's A1196: the tab of another agent has a foot, and the menu is planned for the tallest tab). The plan is
//! made by the Thread's own draw, which cannot ask the window's list of agents: that list reads every Thread of the window, and this one is being drawn (a second read of it is a double lease,
//! and the Thread is then drawn as the card that says it could not be). So the button of the chip asks the list and keeps the agents of the other tabs for the draw that comes after it.
//! The agents are the stand-in program of the tests: none runs.

use super::agent_door_tests::{begins_a_thread, window_of};
use super::popover_kit::spots;
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::chat::{Choose, Event, Setting};
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

const THREAD: PaneId = 83;

/// Two ready agents that are cards of the vendors (Claude Code and Codex), so that the first menu has its row of tabs and a tab with a foot of its own.
fn two_cards(ws: &mut Workspace) {
    ws.config.builtin_agents = Some(false);
    ws.config.default_chat_agent = Some("Claude Code".to_string());
    let own = |name: &str| crate::config::AcpAgentConfig { name: name.to_string(), command: crate::testkit::PROGRAM_HERE.to_string(), ..Default::default() };
    ws.config.own_acp = vec![own("Claude Code"), own("Codex")];
}

/// A setting of the agent's, with the values it offers and the one that is on.
fn option(id: &str, category: &str, current: &str, values: &[&str]) -> Setting {
    let choices = values.iter().map(|value| Choose { value: (*value).to_string(), name: (*value).to_string(), note: String::new(), group: String::new() }).collect();
    Setting { id: id.to_string(), name: id.to_string(), category: category.to_string(), current: current.to_string(), choices, note: String::new() }
}

fn codex() -> &'static str {
    crate::vendors::by_name("Codex").expect("Codex is a card").spec().key
}

#[gpui_kit::test]
fn the_thread_is_drawn_while_the_plan_of_its_menu_counts_the_foot_of_the_other_tab(cx: &mut TestAppContext) {
    let home = TestHome::new("model-feet");
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "claude")], false);
    cx.update(|cx| ws.update(cx, |ws, _| two_cards(ws)));
    begins_a_thread(&ws, THREAD, "Claude Code", &home, cx);
    // The Thread has models to choose from and levels, so its chip is the first menu; Codex told its levels the last time, so its tab has a foot of its own, which the plan counts.
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&THREAD].terminal.clone();
        let items = vec![option("model", "model", "sonnet", &["sonnet", "opus"]), option("effort", "thought_level", "high", &["low", "medium", "high"])];
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items }], cx));
    });
    crate::testkit::small_jobs::forget(codex());
    crate::small_jobs::heard(codex(), Some(option("reasoning_effort", "thought_level", "medium", &["low", "medium", "high", "xhigh"])));
    // The first draw has the button ask the list of agents; the draw after it plans for the tabs that the list named.
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
    let drawn = spots(cx, handle, "");
    let names: Vec<&String> = drawn.keys().filter(|name| name.starts_with("chat-")).collect();
    assert!(drawn.contains_key("chat-field"), "the Thread is drawn: {names:?}");
    assert!(!drawn.keys().any(|name| name.starts_with("chat-undrawn")), "and it is not the card that says that it could not be drawn: {names:?}");
    assert!(drawn.contains_key("chat-model-picker"), "its chip of the model is drawn, the one that opens the first menu: {names:?}");
}
