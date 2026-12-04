//! The row of the fold of the page of an agent that is about the `+` menu (`agent_page::cursio`, the key `[agent_menu]`): `In the + menu`, whose switch hides the agent from the menu, the page of a
//! new tab and the list of agents of a Thread or shows it again, and whose arrows move it up or down among the agents that are here or give the usual order back. It is ONE row (there was a second,
//! `Place in the + menu`, for what is one decision), in the first group of the fold. What a press picks is the list that the key says (`Pick::AgentMenuHidden`, `Pick::AgentMenuOrder`); the effect on
//! the menu is the one of `workspace::agent_menu_tests`. Each window has the files of the agents in a home of the test's own.

use super::agent_list::scrolled_to;
use super::agent_page::{pick_open, set_config, the_page, the_page_with};
use super::*;
use crate::catalogue::State;

fn ids(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

/// What the dump says of the place of the agent: its place, how many agents are in the list, and whether the order is the usual one.
fn place_of(seen: &str) -> (usize, usize, bool) {
    let line = seen.lines().map(str::trim).find_map(|line| line.strip_prefix("cursio place: ")).unwrap_or_else(|| panic!("the dump has the line of the place: {seen}"));
    let (place, rest) = line.split_once(" of ").expect("`N of M`");
    let (count, usual) = match rest.strip_suffix(" (usual)") {
        Some(count) => (count, true),
        None => (rest, false),
    };
    (place.parse().expect("a place"), count.parse().expect("a count"), usual)
}

#[gpui_kit::test]
fn the_row_stands_in_the_fold_and_says_what_the_file_says_and_a_press_picks_the_list_that_it_changes(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-menu", &[]);
    let (picked, _listening) = listen(cx, &view);
    pick_open(cx, handle, &view, "claude");
    let boxes = scrolled_to(cx, handle, &view, "agent-page-menu-line");
    // The file says nothing of the menu: the agent is in it, and the order is the usual one, so there is nothing to put back.
    let seen = said(cx, &view);
    assert!(seen.contains("    cursio menu: shown\n"), "{seen}");
    let (_, count, usual) = place_of(&seen);
    assert!(usual && count >= 2, "{seen}");
    // Mended to the new fact: the place is no row of its own, it is the arrows of the row of the switch; the line that says which agent is the default is no line of an agent's page either (it is
    // one choice for all agents, on the page for every agent).
    assert!(boxes.has("agent-page-menu-shown") && !boxes.has("agent-page-place-line") && !boxes.has("agent-page-place-reset"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("agent-page-default-line"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // The button of the first line hides the agent: the list that the file would have.
    click(cx, handle, "agent-page-menu-shown");
    assert_eq!(*picked.borrow(), [Pick::AgentMenuHidden(ids(&["claude-code"]))]);

    // Put first by the file, the agent has nothing above it and one place to go down: every agent of the list is named, and Claude Code is the second.
    set_config(cx, handle, &view, Config::parse("[agent_menu]\norder = [\"claude-code\"]\n").unwrap());
    let boxes = scrolled_to(cx, handle, &view, "agent-page-menu-line");
    assert_eq!(place_of(&said(cx, &view)), (1, count, false));
    assert!(!boxes.has("agent-page-place-up") && boxes.has("agent-page-place-down") && boxes.has("agent-page-place-reset"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // The arrows and `Usual order` are in the row of the switch, not under it.
    let line = boxes.at("agent-page-menu-line");
    assert!(["agent-page-menu-shown", "agent-page-place-down", "agent-page-place-reset"].iter().all(|name| boxes.at(name).y >= line.y && boxes.at(name).bottom() <= line.bottom()), "{line:?}");
    // A press on an arrow is the arrow's alone: the row is pressed anywhere to flip its switch, and that press must not be heard as well (the agent would be moved AND hidden).
    let heard = picked.borrow().len();
    click(cx, handle, "agent-page-place-down");
    assert_eq!(picked.borrow().len(), heard + 1, "one pick for one press: {:?}", picked.borrow());
    let moved = match picked.borrow().last() {
        Some(Pick::AgentMenuOrder(order)) => order.clone(),
        other => panic!("a list of the order was picked: {other:?}"),
    };
    assert_eq!((moved.len(), moved[1].as_str()), (count, "claude-code"), "{moved:?}");

    // The file says it hidden, second of the order: the lines say so, and the buttons offer what is left to do.
    set_config(cx, handle, &view, Config::parse("[agent_menu]\norder = [\"codex\", \"claude-code\"]\nhidden = [\"claude-code\"]\n").unwrap());
    let boxes = scrolled_to(cx, handle, &view, "agent-page-menu-line");
    let seen = said(cx, &view);
    assert!(seen.contains("    cursio menu: hidden\n"), "{seen}");
    assert_eq!(place_of(&seen), (2, count, false), "{seen}");
    assert!(boxes.has("agent-page-place-up") && boxes.has("agent-page-place-down") && boxes.has("agent-page-place-reset"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // Show takes it out of the hidden ones; the usual order takes the whole order off; up puts it first.
    click(cx, handle, "agent-page-menu-shown");
    assert_eq!(picked.borrow().last(), Some(&Pick::AgentMenuHidden(Vec::new())));
    // A press draws the page again from its top: the line is scrolled to before the next press, as it was before the first.
    scrolled_to(cx, handle, &view, "agent-page-menu-line");
    let heard = picked.borrow().len();
    click(cx, handle, "agent-page-place-reset");
    assert_eq!(picked.borrow().last(), Some(&Pick::AgentMenuOrder(Vec::new())));
    assert_eq!(picked.borrow().len(), heard + 1, "`Usual order` is pressed alone too: {:?}", picked.borrow());
    scrolled_to(cx, handle, &view, "agent-page-menu-line");
    click(cx, handle, "agent-page-place-up");
    match picked.borrow().last() {
        Some(Pick::AgentMenuOrder(order)) => assert_eq!(order.first().map(String::as_str), Some("claude-code"), "{order:?}"),
        other => panic!("a list of the order was picked: {other:?}"),
    }
}

#[gpui_kit::test]
fn an_agent_that_is_not_here_has_no_menu_row(cx: &mut TestAppContext) {
    // Nothing can be hidden or moved in a list that an agent is not in: no row, no switch, no arrows.
    let config = Config::parse("[agent_menu]\nhidden = [\"claude-code\"]\n").unwrap();
    let (_guard, handle, view, _home) = the_page_with(cx, "agent-page-menu-not-here", &[("claude", State::NotFound)], config);
    let boxes = pick_open(cx, handle, &view, "claude");
    assert!(!boxes.has("agent-page-menu-line") && !boxes.has("agent-page-place-line") && !boxes.has("agent-page-default-line"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!said(cx, &view).contains("cursio menu:"), "{}", said(cx, &view));
    // The agent after it is here: it has both lines, and its own hidden state is the file's word for it, which is none.
    let boxes = pick_open(cx, handle, &view, "codex");
    assert!(boxes.has("agent-page-menu-line") && boxes.has("agent-page-menu-shown"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(said(cx, &view).contains("    cursio menu: shown\n"), "{}", said(cx, &view));
}
