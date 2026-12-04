//! The cards of the agents that say what they used in their own screen (b4767): Cursor Agent, Devin, Gemini CLI, Grok and OpenCode keep it behind a command of that screen. Nothing here reads what it says or asks
//! the agent for it (the person's login is never used for a call of ours), so the Subscriptions page names the command and the way to the screen, for each of them that is on the computer. The windows are
//! GPUI's test platform: no program is started, and "on the computer" is what the test says (`limits::own_usage::present_in_test`).

use super::*;
use crate::vendors::VendorId;

fn names_of(boxes: &Drawn) -> Vec<&String> {
    boxes.0.keys().filter(|key| key.starts_with("card-subscriptions")).collect()
}

#[gpui_kit::test]
fn an_agent_that_is_here_and_keeps_its_use_in_its_own_screen_has_a_card_that_names_the_command_and_one_that_is_not_has_none(cx: &mut TestAppContext) {
    {
        let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
        let boxes = drawn(cx, handle);
        assert!(names_of(&boxes).iter().all(|name| !name.ends_with("-own")), "none of them is here: no card names a command: {:?}", names_of(&boxes));
        let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Subscriptions));
        assert!(rows.iter().all(|row| row.0 != "Gemini CLI"), "and the search lists none of them: {rows:?}");
    }
    let _here = crate::testkit::limits::own_usage::present_in_test(&[VendorId::Cursor, VendorId::Devin, VendorId::Gemini, VendorId::OpenCode]);
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    let boxes = drawn(cx, handle);
    for stem in ["card-subscriptions-cursor-agent", "card-subscriptions-devin", "card-subscriptions-gemini-cli", "card-subscriptions-opencode"] {
        assert!(boxes.has(stem) && boxes.has(&format!("{stem}-head-title")), "{stem}: the card and the title of its head are on the page: {:?}", names_of(&boxes));
        assert!(boxes.has(&format!("{stem}-own")), "{stem}: and the line that names the command of its screen: {:?}", names_of(&boxes));
        assert!(!boxes.has(&format!("{stem}-refresh")) && !boxes.has(&format!("{stem}-0")), "{stem}: nothing is asked of it and no window of a plan is drawn: {:?}", names_of(&boxes));
    }
    assert!(!boxes.has("card-subscriptions-grok-own"), "Grok is not here: {:?}", names_of(&boxes));
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Subscriptions));
    // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
    assert!(rows.iter().any(|row| row.0 == "Gemini CLI") && rows.iter().all(|row| row.0 != "Grok Build"), "a card on the page is found by the search, and one that is not there is not: {rows:?}");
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
