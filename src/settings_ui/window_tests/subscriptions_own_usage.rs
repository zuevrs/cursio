//! The agents that say what they used in their own screen (b4767): Cursor Agent, Devin, Gemini CLI, Grok and OpenCode keep it behind a command of that screen. Nothing here reads what it says or asks
//! the agent for it (the person's login is never used for a call of ours), so the card of each has the door to its screen in its part `Usage and limits` (`usage_door.rs`) and nothing is drawn of them on the
//! page of the agents but the lines of the dump below. The windows are GPUI's test platform: no program is started, and "on the computer" is what the test says (`limits::own_usage::present_in_test`).

use super::*;
use crate::vendors::VendorId;

#[gpui_kit::test]
fn the_dump_of_the_page_says_the_command_of_each_screen_as_it_is_typed_and_asks_nothing_of_the_agent(cx: &mut TestAppContext) {
    let _here = crate::testkit::limits::own_usage::present_in_test(&[VendorId::Devin, VendorId::Grok, VendorId::OpenCode]);
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    drawn(cx, handle);
    let said = said(cx, &view);
    let line = |agent: &str| said.lines().find(|line| line.trim_start().starts_with(&format!("own usage: {agent}:"))).map(|line| line.trim().to_string());
    assert_eq!(line("Devin").as_deref(), Some("own usage: Devin: /usage or /session-stats"), "{said}");
    // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
    assert_eq!(line("Grok Build").as_deref(), Some("own usage: Grok Build: /usage"), "{said}");
    assert_eq!(line("OpenCode").as_deref(), Some("own usage: OpenCode: /usage or /stats"), "{said}");
    assert_eq!(line("Cursor Agent"), None, "an agent that is not here has no line: {said}");
    assert!(!said.contains("subscription: Devin") && !said.contains("subscription: Grok") && !said.contains("subscription: OpenCode"), "they are no plan that was told or asked for: {said}");
}
