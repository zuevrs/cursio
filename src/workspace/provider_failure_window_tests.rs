//! The card of a turn that the agent's provider refused, as the agent's own log said it, in a window (`fix182_threads_real_runs`, t1, b721).
//! OpenCode's free model at its usage limit sent nothing on the wire; the engine read the error from the agent's own log and ended the turn with
//! the agent's sentence behind a lead-in (`vendors::own_log::told`). The line is that sentence as it stands, with its link; the buttons are the
//! two ways out there are, another model and another agent that is ready; and no account is offered, for the limit is the provider's. The words
//! are `chat_states::provider_said_tests`; the scene is `limit_continue_window_tests.rs`, and nothing here starts an agent.

use super::limit_continue_window_tests::*;
use super::popover_kit::click;
use crate::chat::{Event, Item};
use crate::vendors::own_log::told;
use gpui_kit::TestAppContext;

const WORDS: &str = "Free usage limit reached. Free models work in OpenCode (https://opencode.ai); subscribe to OpenCode Go to keep going: https://opencode.ai/go";

/// What the engine ends the turn with where the agent's log said it.
fn refusal() -> String {
    format!("it failed: {}", told("OpenCode", WORDS))
}

const AGENTS: [(&str, &str); 3] = [("OpenCode", crate::testkit::PROGRAM_HERE), ("Codex", crate::testkit::PROGRAM_HERE), ("Gemini CLI", NOT_HERE)];

/// The models that the agent lists, told to the Thread as its session tells them.
fn knows_models(cx: &mut TestAppContext, scene: &Scene) {
    let setting = crate::chat::Setting {
        id: "model".into(),
        name: "Model".into(),
        category: "model".into(),
        current: "free".into(),
        choices: [("free", "Big Pickle"), ("paid", "Claude Sonnet")]
            .into_iter()
            .map(|(value, name)| crate::chat::Choose { value: value.into(), name: name.into(), note: String::new(), group: String::new() })
            .collect(),
        note: String::new(),
    };
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: vec![setting] }], cx));
    });
    settle(cx, scene.handle);
}

#[gpui_kit::test]
fn the_card_says_the_agents_sentence_and_offers_another_model_and_the_agent_that_is_ready(cx: &mut TestAppContext) {
    let _store = no_accounts("provider-failure-card");
    let scene = at_its_failure_after(cx, "provider-failure-card", "OpenCode", &AGENTS, false, Some("say hello"), &refusal());
    knows_models(cx, &scene);
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-error-model:"), "the first way out is the menu of the models:\n{seen}");
    assert!(seen.contains("chat-limit-continue:"), "the second is the agent that is ready:\n{seen}");
    assert!(!seen.contains("chat-retry:") && !seen.contains("chat-error-switch-account:") && !seen.contains("chat-error-sign-in:"), "no other way is offered:\n{seen}");
    let said = errors(cx, &scene);
    let line = said.iter().find(|line| line.contains("provider refused it")).unwrap_or_else(|| panic!("the line is the agent's sentence: {said:?}"));
    assert!(line.contains(&format!("OpenCode's provider refused it: {WORDS} | Switch model, {}", continue_with("Codex"))), "{line}");
    assert!(!line.contains("Plan limit") && !line.ends_with("| more"), "the whole of it is the line: {line}");
    assert!(said.iter().all(|line| !line.contains("Plan limit")), "{said:?}");
}

#[gpui_kit::test]
fn the_press_on_the_agent_goes_on_in_the_same_pane_with_the_old_messages_above_the_note(cx: &mut TestAppContext) {
    let _store = no_accounts("provider-failure-press");
    let scene = at_its_failure_after(cx, "provider-failure-press", "OpenCode", &AGENTS, false, Some("say hello"), &refusal());
    knows_models(cx, &scene);
    controls(cx, &scene);
    click(cx, scene.handle, "chat-limit", "chat-limit-continue");
    settle(cx, scene.handle);
    settle(cx, scene.handle);
    let (_, rows) = thread_now(cx, &scene);
    let panes = cx.update(|cx| scene.ws.read(cx).panes.len());
    assert_eq!(panes, 1, "no tab and no pane is added");
    let first = rows.iter().position(|item| matches!(item, Item::User { text, .. } if text == "say hello"));
    let note = rows.iter().position(|item| matches!(item, Item::Note { text, bad: false } if text.starts_with("Continued with Codex")));
    assert!(first.is_some() && note.is_some() && first < note, "the old message above the note: {rows:?}");
}

#[gpui_kit::test]
fn where_no_other_agent_is_ready_only_the_model_is_offered(cx: &mut TestAppContext) {
    let _store = no_accounts("provider-failure-alone");
    let scene = at_its_failure_after(cx, "provider-failure-alone", "OpenCode", &[("OpenCode", crate::testkit::PROGRAM_HERE), ("Gemini CLI", NOT_HERE)], false, Some("say hello"), &refusal());
    knows_models(cx, &scene);
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-error-model:") && !seen.contains("chat-limit-continue:") && !seen.contains("chat-retry:"), "only the model:\n{seen}");
    assert!(errors(cx, &scene).iter().any(|line| line.contains("| Switch model") && !line.contains("Continue with")), "{:?}", errors(cx, &scene));
}

/// An agent that lists no model has nothing to pick from: the line offers what every line does, and the other agent besides.
#[gpui_kit::test]
fn where_no_model_is_listed_the_retry_stands_in_and_the_other_agent_is_offered_besides(cx: &mut TestAppContext) {
    let _store = no_accounts("provider-failure-no-models");
    let scene = at_its_failure_after(cx, "provider-failure-no-models", "OpenCode", &AGENTS, false, Some("say hello"), &refusal());
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-retry:") && seen.contains("chat-limit-continue:"), "{seen}");
}

#[gpui_kit::test]
fn a_thread_of_another_computer_is_offered_no_agent_to_go_on_with(cx: &mut TestAppContext) {
    let _store = no_accounts("provider-failure-far");
    let scene = at_its_failure_after(cx, "provider-failure-far", "OpenCode", &AGENTS, true, Some("say hello"), &refusal());
    knows_models(cx, &scene);
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-error-model:") && !seen.contains("chat-limit-continue:") && !seen.contains("chat-retry:"), "{seen}");
}
