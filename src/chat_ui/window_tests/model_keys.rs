//! The keys of the field of a Thread that switch what its footer shows (`key_steps`): Option-P asks the agent for the next model of its list, Option-T for the next level of how much it thinks,
//! each going round to the first after the last, and Option-O turns fast mode the other way. Each is asked of the agent as the menu of the model asks it (`Input::Set`), so the answer that comes
//! back is the one the chips already take. Where the agent lists nothing to switch, or only the one that is on, the key asks nothing and goes on to the field. No agent runs: its settings are told
//! by hand (or are the real payload of Codex that the fixtures keep) and what the window asks of it is read with `said_so`.

use super::key_steps::{agent_says, hello, in_the_field, key, set};
use super::menus_and_slash::{claude_settings, slash_setting};
use super::*;
use crate::testkit::chat_options::fixtures;

/// What a session of Claude says of its models and how much it thinks, with `model` and `effort` on.
pub(super) fn claude_with(model: &str, effort: &str) -> Event {
    Event::Settings {
        items: vec![
            slash_setting("model", "Model", "model", model, &[("sonnet", "Claude Sonnet 4.5"), ("opus", "Claude Opus 4.1"), ("haiku", "Claude Haiku 4.5")]),
            slash_setting("effort", "Thinking", "thought_level", effort, &[("low", "Low"), ("medium", "Medium"), ("high", "High")]),
        ],
    }
}

/// The real payload of Codex (its Fast mode is a boolean) with Fast mode `on` or not, as the agent says it.
pub(super) fn codex_with_fast(on: bool) -> Vec<Event> {
    let mut said = fixtures::codex_new();
    said["configOptions"][4]["currentValue"] = serde_json::json!(on);
    let hello = Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
    vec![hello, Event::Settings { items: fixtures::learned(&said) }]
}

#[gpui_kit::test]
fn option_p_asks_the_agent_for_the_next_model_of_its_list_and_goes_round_to_the_first(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = in_the_field(cx, vec![hello(), claude_with("sonnet", "high")]);
    for (now, next) in [("sonnet", "opus"), ("opus", "haiku"), ("haiku", "sonnet")] {
        agent_says(cx, &terminal, &view, claude_with(now, "high"));
        forget_told();
        key(cx, handle, "alt-p");
        assert_eq!(said_so(), vec![set("model", next)], "Option-P with `{now}` on asks for `{next}`");
    }
}

#[gpui_kit::test]
fn option_t_asks_the_agent_for_the_next_level_of_thinking_and_goes_round_to_the_first(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = in_the_field(cx, vec![hello(), claude_with("sonnet", "low")]);
    for (now, next) in [("low", "medium"), ("medium", "high"), ("high", "low")] {
        agent_says(cx, &terminal, &view, claude_with("sonnet", now));
        forget_told();
        key(cx, handle, "alt-t");
        assert_eq!(said_so(), vec![set("effort", next)], "Option-T with `{now}` on asks for `{next}`");
    }
}

#[gpui_kit::test]
fn option_o_asks_the_agent_to_turn_fast_mode_on_and_then_off_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = in_the_field(cx, codex_with_fast(false));
    key(cx, handle, "alt-o");
    assert_eq!(said_so(), vec![set("fast-mode", "true")], "Fast mode is off, so the key asks for it on");

    // The agent says it took it; the next press asks for it off.
    agent_says(cx, &terminal, &view, codex_with_fast(true).remove(1));
    forget_told();
    key(cx, handle, "alt-o");
    assert_eq!(said_so(), vec![set("fast-mode", "false")], "Fast mode is on, so the key asks for it off");
}

#[gpui_kit::test]
fn option_o_asks_nothing_of_an_agent_that_has_no_fast_mode(cx: &mut TestAppContext) {
    // Claude Code has models and levels of thinking and no fast mode.
    let (_guard, handle, _terminal, _view) = in_the_field(cx, vec![hello(), claude_settings("default")]);
    key(cx, handle, "alt-o");
    assert_eq!(said_so(), Vec::<chat::Input>::new(), "no fast mode in the list: Option-O asks nothing");
}

#[gpui_kit::test]
fn the_keys_ask_nothing_of_an_agent_that_has_not_said_what_it_can_change_yet(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = in_the_field(cx, vec![hello()]);
    for chord in ["alt-p", "alt-t", "alt-o"] {
        key(cx, handle, chord);
    }
    assert_eq!(said_so(), Vec::<chat::Input>::new(), "an agent with no settings is asked nothing");
}

#[gpui_kit::test]
fn option_p_and_option_t_ask_nothing_where_the_list_has_one_model_and_no_levels(cx: &mut TestAppContext) {
    let one = Event::Settings { items: vec![slash_setting("model", "Model", "model", "sonnet", &[("sonnet", "Claude Sonnet 4.5")])] };
    let (_guard, handle, _terminal, _view) = in_the_field(cx, vec![hello(), one]);
    for chord in ["alt-p", "alt-t"] {
        key(cx, handle, chord);
    }
    assert_eq!(said_so(), Vec::<chat::Input>::new(), "a list of one model has no next, and no levels has no next level");
}
