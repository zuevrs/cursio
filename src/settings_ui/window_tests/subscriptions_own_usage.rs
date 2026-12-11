//! The agents that say what they used in their own screen (b4767): Cursor Agent, Devin, Gemini CLI, Grok and OpenCode keep it behind a command of that screen. Nothing here reads what it says or asks
//! the agent for it (the person's login is never used for a call of ours), so the page of the plans names them in ONE line that goes to the Agents page, where each has the door to its screen (a card for
//! each said the same thing four times). The windows are GPUI's test platform: no program is started, and "on the computer" is what the test says (`limits::own_usage::present_in_test`).

use super::*;
use crate::vendors::VendorId;

fn names_of(boxes: &Drawn) -> Vec<&String> {
    boxes.0.keys().filter(|key| key.starts_with("card-subscriptions")).collect()
}

#[gpui_kit::test]
fn the_agents_that_keep_their_use_in_their_own_screen_are_named_in_one_line_that_goes_to_the_agents_page_and_none_has_a_card(cx: &mut TestAppContext) {
    {
        let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
        let boxes = drawn(cx, handle);
        assert!(!boxes.has("settings-row-other-agents"), "none of them is here: no line names them: {:?}", names_of(&boxes));
        let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Subscriptions));
        assert!(rows.iter().all(|row| row.0 != "Gemini CLI"), "and the search lists none of them: {rows:?}");
    }
    let _here = crate::testkit::limits::own_usage::present_in_test(&[VendorId::Cursor, VendorId::Devin, VendorId::Gemini, VendorId::OpenCode]);
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    let boxes = drawn(cx, handle);
    // Mended to the new fact (the calm Accounts page): a card for each of them said the same thing four times; they are one line, and the door to each one's screen is on its page under Agents.
    assert!(boxes.has("settings-row-other-agents") && boxes.has("subscriptions-others-open"), "one line names them and has the way to the Agents page: {:?}", names_of(&boxes));
    for stem in ["card-subscriptions-cursor-agent", "card-subscriptions-devin", "card-subscriptions-gemini-cli", "card-subscriptions-opencode"] {
        assert!(!boxes.has(stem), "{stem}: no card of its own: {:?}", names_of(&boxes));
    }
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Subscriptions));
    assert!(rows.iter().all(|row| row.0 != "Gemini CLI" && row.0 != "Other agents"), "a line that points is not listed by the search: {rows:?}");
    click(cx, handle, "subscriptions-others-open");
    assert_eq!(cx.update(|cx| view.read(cx).page), Page::Agents, "the button goes to the Agents page");
}

#[gpui_kit::test]
fn the_dump_of_the_page_says_the_command_of_each_screen_as_it_is_typed_and_asks_nothing_of_the_agent(cx: &mut TestAppContext) {
    let _here = crate::testkit::limits::own_usage::present_in_test(&[VendorId::Devin, VendorId::Grok, VendorId::OpenCode]);
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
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
