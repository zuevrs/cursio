//! The head of the page of an agent that needs its one step says which step it is (b3985): `Needs one step: hooks are not installed`. The word alone left the step to be found two screens down,
//! in the frame of Cursio's own part, where the line of status says `Hooks are not installed` and the line of the hooks has the button that lays them.

use super::agent_page::{pick, the_page};
use super::agents_health::{fine, told};
use super::*;
use crate::agents_health::Found;
use crate::catalogue::State;
use crate::welcome::stand::Stand;
use crate::welcome::{Agent, Standing as Hooks};

/// The words of the head of the page that is open, as the dump reads them: the middle of its line `picked: <agent> | <words> | <button>`.
fn head_words(seen: &str, agent: &str) -> String {
    let start = format!("picked: {agent} | ");
    let line = seen.lines().map(str::trim).find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("the dump has no head for {agent}: {seen}"));
    line[start.len()..].split(" | ").next().unwrap_or_default().to_string()
}

/// What the page says of how Cursio stands in the agent: whether it is a fault, and the words, from the line `status: <fault or fine> | <words>` of the dump.
fn status_of(seen: &str) -> (bool, String) {
    let line = seen.lines().map(str::trim).find_map(|line| line.strip_prefix("status: ")).unwrap_or_else(|| panic!("the dump has no line of status: {seen}"));
    let (kind, words) = line.split_once(" | ").unwrap_or((line, ""));
    (kind == "fault", words.to_string())
}

#[gpui_kit::test]
fn the_head_of_a_page_that_needs_a_step_names_the_step_that_the_line_of_status_says_and_the_head_of_a_page_with_no_step_to_name_says_its_word_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-step-head", &[("codex", State::NotFound)]);
    // `the_page` tells the page that the look at the computer found every agent whole, and a page of an agent that is whole has no step to name. What the look found of Claude Code here is that
    // none of Cursio's hooks are in it (the agent is here and signed in): its one step is to lay them, and the line of status of the page says so.
    let found = Agent::all()
        .iter()
        .map(|agent| (agent.id(), if agent.spec().key == "claude" { Found { hooks: Some(Hooks::Open), ..fine("/stand-in") } } else { fine("/stand-in") }))
        .collect();
    told(cx, &view, found);
    pick(cx, handle, "claude");
    let seen = said(cx, &view);
    let (fault, step) = status_of(&seen);
    assert!(fault && !step.is_empty(), "the page has a step to name: {seen}");
    let head = head_words(&seen, "claude");
    assert!(head.starts_with(Stand::OneStep.word()), "the head still says how the agent stands: {head:?}");
    assert!(head.to_lowercase().contains(&step.to_lowercase()), "the head names the step that its page counts, `{step}`: {head:?}");
    // An agent that is not here has no step of Cursio's to name, and its head is the word that it was.
    pick(cx, handle, "codex");
    let head = head_words(&said(cx, &view), "codex");
    assert_eq!(head, Stand::NotInstalled.word(), "an agent that is not here is not asked for a step");
}
