//! The head of the page of an agent that needs its one step says which step it is (b3985) and carries the door of it (b5340): the word alone left the step to be found two screens down, in the frame
//! of Cursio's own part, where the line of status says `Hooks are not installed` and the line of the hooks had the button that lays them. The head's words said the step in the label of that line
//! (`Needs setup: hooks are not installed`), and its button stood in the frame, so that on a window of 756 points `Set up` was under the fold of a page whose headline asked for it.

use super::agent_page::{pick, the_page_with};
use super::agents_health::{fine, told};
use super::*;
use crate::agents_health::Found;
use crate::catalogue::State;
use crate::welcome::stand::Stand;
use crate::welcome::{Agent, Standing as Hooks};

/// The part of the line `picked: <agent> | <words> | <button>` of the dump that is at `place`: 0 is the words of the head, 1 is its button.
fn head_part(seen: &str, agent: &str, place: usize) -> String {
    let start = format!("picked: {agent} | ");
    let line = seen.lines().map(str::trim).find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("the dump has no head for {agent}: {seen}"));
    line[start.len()..].split(" | ").nth(place).unwrap_or_default().to_string()
}

/// The words of the head of the page that is open, as the dump reads them.
fn head_words(seen: &str, agent: &str) -> String {
    head_part(seen, agent, 0)
}

/// What the page says of how Cursio stands in the agent: whether it is a fault, and the words, from the line `status: <fault or fine> | <words>` of the dump.
fn status_of(seen: &str) -> (bool, String) {
    let line = seen.lines().map(str::trim).find_map(|line| line.strip_prefix("status: ")).unwrap_or_else(|| panic!("the dump has no line of status: {seen}"));
    let (kind, words) = line.split_once(" | ").unwrap_or((line, ""));
    (kind == "fault", words.to_string())
}

/// What the look at the computer found: Claude Code has `hooks`, every other agent is whole.
fn found_with(hooks: Hooks) -> Vec<(crate::vendors::VendorId, Found)> {
    Agent::all()
        .iter()
        .map(|agent| (agent.id(), if agent.spec().key == "claude" { Found { hooks: Some(hooks.clone()), ..fine("/stand-in") } } else { fine("/stand-in") }))
        .collect()
}

#[gpui_kit::test]
fn the_head_of_a_page_that_needs_a_step_says_which_in_words_of_its_own_and_carries_its_door_and_the_head_of_a_page_with_no_step_says_its_word_alone(cx: &mut TestAppContext) {
    // Mended to the NEW fact: the head asks for the step of the hooks only of an agent that is used in a Terminal tab (a Thread has the agent's own events), so Claude Code opens there.
    let (_guard, handle, view, _home) = the_page_with(cx, "agent-page-step-head", &[("codex", State::NotFound)], Config::parse("own_screen_agents = [\"Claude Code\"]\n").unwrap());
    // `the_page` tells the page that the look at the computer found every agent whole, and a page of an agent that is whole has no step to name. What the look found of Claude Code here is that
    // none of Cursio's hooks are in it (the agent is here and signed in): its one step is to lay them, and the line of status of the page says so.
    told(cx, &view, found_with(Hooks::Open));
    pick(cx, handle, "claude");
    let seen = said(cx, &view);
    let (fault, step) = status_of(&seen);
    assert!(fault && !step.is_empty(), "the page has a step to name: {seen}");
    let head = head_words(&seen, "claude");
    assert_ne!(head, Stand::OneStep.word(), "the head says WHICH step, and not only that there is one: {head:?}");
    assert!(!head.to_lowercase().contains("hook"), "and not in the label of the line further down (`hooks` is that line's word, b5340): {head:?}");
    assert_eq!(head_part(&seen, "claude", 1), Stand::OneStep.action().unwrap_or_default(), "the head carries the door of the step that it names: {seen}");
    // Some of them in place is another sentence, and it is still the head's own door that lays the rest.
    told(cx, &view, found_with(Hooks::Some(1, 3)));
    let seen = said(cx, &view);
    let part = head_words(&seen, "claude");
    assert!(part != head && part != Stand::OneStep.word(), "part of the hooks in place is not said as none of them: {part:?} and {head:?}");
    assert_eq!(head_part(&seen, "claude", 1), Stand::OneStep.action().unwrap_or_default(), "{seen}");
    // An agent that is not here has no step of Cursio's to name, and its head is the word that it was.
    pick(cx, handle, "codex");
    let head = head_words(&said(cx, &view), "codex");
    assert_eq!(head, Stand::NotInstalled.word(), "an agent that is not here is not asked for a step");
}
