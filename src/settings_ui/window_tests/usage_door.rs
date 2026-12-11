//! The door from what an agent says it used in its own screen: the card of the page of usage and limits (`subscriptions_page.rs`) and the row `Usage` in the group `Program and models` of the
//! agent's own page (`agent_page/more.rs`) start the agent in a new tab, typed and not run, for a person to ask there. Nothing is read from the agent and nothing is asked of it. The windows are GPUI's
//! test platform: no program is started, and "on the computer" is what the test says (`limits::own_usage::present_in_test`).

use super::accounts_page::listen_for_tabs;
use super::agent_list::scrolled_to;
use super::agent_page::{pick_open, the_page_at};
use super::welcome_settings::narrow;
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::vendors::VendorId;

fn program_of(vendor: VendorId) -> String {
    vendor.spec().tui_binary.to_string()
}

#[gpui_kit::test]
fn the_usage_page_has_one_line_for_the_agents_with_only_a_screen_and_its_button_goes_to_the_agents_page_where_each_has_its_door(cx: &mut TestAppContext) {
    // Mended to the new fact: the plans are one Accounts page and the agents that say what they used on their own screen are ONE line there, not a card with a door for each; the door of each is on its own page.
    let _here = crate::testkit::limits::own_usage::present_in_test(&[VendorId::Droid, VendorId::Gemini]);
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    let boxes = drawn(cx, handle);
    let cards = || boxes.0.keys().filter(|name| name.starts_with("card-subscriptions") || name.starts_with("subscriptions-")).collect::<Vec<_>>();
    assert!(boxes.has("subscriptions-others-open"), "one line with its button: {:?}", cards());
    assert!(!boxes.has("card-subscriptions-droid-look") && !boxes.has("card-subscriptions-gemini-cli-look"), "no card with a door for each agent: {:?}", cards());
    click(cx, handle, "subscriptions-others-open");
    assert!(said(cx, &view).contains("page: agents\n"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn the_page_of_an_agent_with_only_a_screen_has_the_row_usage_with_that_door_and_one_with_a_plan_card_has_none(cx: &mut TestAppContext) {
    let _here = crate::testkit::limits::own_usage::present_in_test(&[VendorId::Gemini, VendorId::Claude]);
    let home = TestHome::of_all_seven("usage-door");
    let before = home.snapshot();
    let (_guard, handle, view) = the_page_at(cx, home.home(), &[], Config::default());
    narrow(cx, handle, 1000.0, 900.0);
    let boxes = pick_open(cx, handle, &view, "gemini");
    assert!(boxes.has("agent-page-usage") && boxes.has("agent-page-usage-look"), "{:?}", boxes.0.keys().filter(|name| name.contains("usage")).collect::<Vec<_>>());
    let (tabs, _listening) = listen_for_tabs(cx, &view);
    scrolled_to(cx, handle, &view, "agent-page-usage-look");
    click(cx, handle, "agent-page-usage-look");
    assert_eq!(*tabs.borrow(), [(program_of(VendorId::Gemini), false)]);
    // Claude Code's plan is read by the window and shown on the page of usage and limits: the row of a door is not on its page.
    let boxes = pick_open(cx, handle, &view, "claude");
    assert!(!boxes.has("agent-page-usage"), "{:?}", boxes.0.keys().filter(|name| name.contains("usage")).collect::<Vec<_>>());
    assert_eq!(home.snapshot(), before, "nothing of the agents' files was written, made or taken away");
}
