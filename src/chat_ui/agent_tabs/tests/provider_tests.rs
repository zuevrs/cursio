//! The tab of another agent whose ids are `provider/model` lists its models under the provider, as the Thread's own agent's list has them (`chat_options::providers`): one run of rows for each
//! provider in the order it first appeared, the starred rows first in their provider, and a search that finds a provider by its name or by the route. The words of a title never make a group.

use super::*;

/// The lines that the tab of `agent` lists for `query`, as words (`words`), with Claude Code the Thread's own agent and OpenCode and Codex ready beside it.
fn tab_lines(agent_name: &str, models: &[(&str, &str)], stars: &[&str], query: &str) -> Vec<String> {
    let own = model_of("Claude Code", &fixtures::claude_code());
    let rows = vec![agent("claude-code", "Claude Code", "", true), agent("opencode", "OpenCode", "", false), agent("codex", "Codex", "", false)];
    let tabs = tabs(&list(rows, "Claude Code")).expect("three agents are ready");
    let world = World::default().lists(agent_name, models).stars(agent_name, stars);
    let at = tabs.items.iter().position(|tab| matches!(tab, Tab::Agent(who) if who.name == agent_name)).expect("the agent has a tab");
    words(&world.entries(&tabs, at, query, &own), false)
}

const CATALOGUE: [(&str, &str); 5] = [
    ("anthropic/claude-sonnet-4", "Claude Sonnet 4"),
    ("openai/gpt-5", "GPT-5"),
    ("anthropic/claude-opus-4", "Claude Opus 4"),
    ("deepseek/deepseek-v4", "DeepSeek V4"),
    ("openrouter/deepseek/deepseek-v4", "DeepSeek V4"),
];

#[test]
fn the_models_of_another_agent_whose_ids_name_a_provider_stand_under_the_providers_in_the_order_they_first_appeared() {
    let lines = tab_lines("OpenCode", &CATALOGUE, &[], "");
    assert_eq!(
        lines,
        ["[anthropic]", "Claude Sonnet 4", "Claude Opus 4", "[openai]", "GPT-5", "[deepseek]", "DeepSeek V4", "[openrouter]", "DeepSeek V4"],
        "the two rows that have one title stand under two providers, each under its own"
    );
}

#[test]
fn the_starred_rows_of_a_provider_stand_first_in_it_and_do_not_leave_it() {
    let lines = tab_lines("OpenCode", &CATALOGUE, &["anthropic/claude-opus-4", "openrouter/deepseek/deepseek-v4"], "");
    assert_eq!(lines, ["[anthropic]", "Claude Opus 4", "Claude Sonnet 4", "[openai]", "GPT-5", "[deepseek]", "DeepSeek V4", "[openrouter]", "DeepSeek V4"]);
}

#[test]
fn what_is_typed_finds_a_provider_by_its_name_and_a_route_by_its_words_and_the_header_stays_over_what_is_left() {
    assert_eq!(tab_lines("OpenCode", &CATALOGUE, &[], "openrouter"), ["[openrouter]", "DeepSeek V4"]);
    assert_eq!(tab_lines("OpenCode", &CATALOGUE, &[], "deepseek"), ["[deepseek]", "DeepSeek V4", "[openrouter]", "DeepSeek V4"], "both routes have the word, and each stands under its own provider");
    assert_eq!(tab_lines("OpenCode", &CATALOGUE, &[], "gpt"), ["[openai]", "GPT-5"], "a result of one row still says whose it is");
    assert_eq!(tab_lines("OpenCode", &CATALOGUE, &[], "zzz"), ["<none>"]);
}

#[test]
fn one_provider_alone_is_told_once_over_its_rows() {
    let lines = tab_lines("OpenCode", &[("opencode/big-pickle", "Big Pickle"), ("opencode/grok-code", "Grok Code")], &[], "");
    assert_eq!(lines, ["[opencode]", "Big Pickle", "Grok Code"]);
}

#[test]
fn an_agent_whose_ids_are_not_provider_slash_model_has_no_provider_made_of_them() {
    // Codex names a model and how much it thinks with a slash (`gpt-5/high`): that is no provider.
    let lines = tab_lines("Codex", &[("gpt-5/high", "GPT-5 High"), ("gpt-5/low", "GPT-5 Low")], &[], "");
    assert_eq!(lines, ["GPT-5 High", "GPT-5 Low"]);
}
