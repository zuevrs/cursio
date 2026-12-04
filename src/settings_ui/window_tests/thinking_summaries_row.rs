//! The line `Thinking summaries` of the frame `Cursio in <Agent>` on the page of Claude Code (`agent_page::cursio`, the key `thinking_summaries`): a switch that is off until the file says it is on, and a press
//! that picks the other end of it (`Pick::ThinkingSummaries`). It is Claude Code's alone: the page of another agent has none, and neither has the page of a Claude Code that is not here. What the key does to
//! a request is in `acp/tests/thinking_summaries.rs`. Each window has the files of the agents in a home of the test's own.

use super::agent_list::scrolled_to;
use super::agent_page::{pick_open, set_config, the_page, the_page_with};
use super::*;
use crate::catalogue::State;

#[gpui_kit::test]
fn the_page_of_claude_code_has_the_switch_off_until_the_file_says_it_is_on_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-thinking", &[]);
    let (picked, _listening) = listen(cx, &view);
    pick_open(cx, handle, &view, "claude");
    let boxes = scrolled_to(cx, handle, &view, "agent-page-thinking-line");
    let named: Vec<&String> = boxes.0.keys().collect();
    assert!(boxes.has("agent-page-thinking-switch") && boxes.has("agent-page-thinking-line-says"), "{named:?}");
    assert!(said(cx, &view).contains("    cursio thinking summaries: off\n"), "{}", said(cx, &view));
    // The file says nothing: the switch is off, so a press turns it on.
    click(cx, handle, "agent-page-thinking-switch");
    assert_eq!(*picked.borrow(), [Pick::ThinkingSummaries(true)]);
    // The file says it is on: the page says so, and a press turns it off.
    set_config(cx, handle, &view, Config::parse("thinking_summaries = true\n").unwrap());
    scrolled_to(cx, handle, &view, "agent-page-thinking-line");
    assert!(said(cx, &view).contains("    cursio thinking summaries: on\n"), "{}", said(cx, &view));
    click(cx, handle, "agent-page-thinking-switch");
    assert_eq!(*picked.borrow(), [Pick::ThinkingSummaries(true), Pick::ThinkingSummaries(false)]);
}

#[gpui_kit::test]
fn no_other_agent_and_no_claude_code_that_is_not_here_has_the_line(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page_with(cx, "agent-page-thinking-others", &[("claude", State::NotFound)], Config::default());
    let boxes = pick_open(cx, handle, &view, "claude");
    assert!(!boxes.has("agent-page-thinking-line"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!said(cx, &view).contains("cursio thinking summaries:"), "{}", said(cx, &view));
    // The agent after it is here, and it is not Claude Code's.
    let boxes = pick_open(cx, handle, &view, "codex");
    assert!(boxes.has("agent-page-menu-line"), "the page of Codex is the one that is open: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("agent-page-thinking-line") && !said(cx, &view).contains("cursio thinking summaries:"), "{}", said(cx, &view));
}
