//! The provider that a model stands under in the menu of the model: told by the agent, never read off a name (`providers`).

use super::ModelRow;
use super::providers::grouped;

fn row(value: &str, title: &str, group: &str) -> ModelRow {
    ModelRow { value: value.into(), title: title.into(), tip: None, thinks: false, group: group.into(), current: false }
}

fn values(rows: &[ModelRow]) -> Vec<&str> {
    rows.iter().map(|row| row.value.as_str()).collect()
}

fn groups(rows: &[ModelRow]) -> Vec<&str> {
    rows.iter().map(|row| row.group.as_str()).collect()
}

#[test]
fn the_rows_of_a_group_that_the_agent_listed_apart_stand_together_in_the_order_they_were_listed() {
    let listed = vec![row("a1", "A one", "Alpha"), row("b1", "B one", "Beta"), row("a2", "A two", "Alpha"), row("auto", "Auto", ""), row("b2", "B two", "Beta"), row("a3", "A three", "Alpha")];
    let put = grouped(listed, "Codex");
    assert_eq!(values(&put), ["auto", "a1", "a2", "a3", "b1", "b2"], "the row that has no group is nobody's and comes first; each group is one run, in the order it first appeared");
    assert_eq!(groups(&put), ["", "Alpha", "Alpha", "Alpha", "Beta", "Beta"]);
}

#[test]
fn a_list_that_stands_together_already_is_given_back_as_it_is() {
    let listed = vec![row("auto", "Auto", ""), row("a1", "A one", "Alpha"), row("a2", "A two", "Alpha"), row("b1", "B one", "Beta")];
    assert_eq!(grouped(listed.clone(), "Claude Code"), listed);
    let none: Vec<ModelRow> = Vec::new();
    assert_eq!(grouped(none.clone(), "OpenCode"), none);
}

#[test]
fn an_agent_whose_card_says_its_ids_are_provider_slash_model_has_the_provider_of_each_id_as_its_group() {
    let listed = vec![
        row("anthropic/claude-sonnet-4", "Claude Sonnet 4", ""),
        row("openai/gpt-5", "GPT-5", ""),
        row("anthropic/claude-opus-4", "Claude Opus 4", ""),
        row("opencode/big-pickle", "Big Pickle", ""),
        row("openrouter/anthropic/claude-3.5-sonnet", "Claude 3.5 Sonnet", ""),
        row("default", "Default", ""),
    ];
    for who in ["OpenCode", "opencode 1.19.0", "pi", "omp 18.13.3"] {
        let put = grouped(listed.clone(), who);
        assert_eq!(
            values(&put),
            ["default", "anthropic/claude-sonnet-4", "anthropic/claude-opus-4", "openai/gpt-5", "opencode/big-pickle", "openrouter/anthropic/claude-3.5-sonnet"],
            "{who}: the provider's rows stand together, in the order the providers first appeared, and an id that names none comes first"
        );
        assert_eq!(groups(&put), ["", "anthropic", "anthropic", "openai", "opencode", "openrouter"], "{who}: the provider is what stands before the first slash");
    }
}

#[test]
fn one_provider_alone_is_told_once_over_its_rows() {
    let listed = vec![row("opencode/big-pickle", "Big Pickle", ""), row("opencode/grok-code", "Grok Code", "")];
    let put = grouped(listed.clone(), "OpenCode");
    assert_eq!(values(&put), values(&listed), "no row moves");
    assert_eq!(groups(&put), ["opencode", "opencode"], "whose models they are is seen in a short list, and in what a search leaves");
}

#[test]
fn an_agent_whose_card_does_not_say_so_is_never_read_off_its_ids() {
    // Codex names a model and how much it thinks with a slash (`gpt-5/high`): that is no provider.
    let listed = vec![row("gpt-5/high", "GPT-5 High", ""), row("gpt-5/low", "GPT-5 Low", ""), row("o3/high", "o3 High", "")];
    for who in ["Codex", "Claude Code", "Gemini CLI", "An agent that is no card"] {
        assert_eq!(grouped(listed.clone(), who), listed, "{who}: no group is made of an id");
    }
}

#[test]
fn a_name_is_never_a_provider() {
    let listed = vec![row("sonnet", "Claude Sonnet 4 (Bedrock)", ""), row("gpt-5", "GPT-5 (OpenAI)", ""), row("flash", "GLM-5.3-Flash (z.ai)", ""), row("json", "[\"acme\",\"fast\"] / x", "")];
    assert_eq!(grouped(listed.clone(), "OpenCode"), listed, "the words of a title never make a group");
    let pairs = vec![row("[\"acme/eu\",\"fast\"]", "Fast", ""), row("[\"beta/us\",\"slow\"]", "Slow", "")];
    assert_eq!(grouped(pairs.clone(), "OpenCode"), pairs, "text that is JSON names no provider by a slash in it");
}

#[test]
fn the_groups_an_agent_told_are_kept_and_no_provider_is_made_beside_them() {
    let listed = vec![row("anthropic/claude-sonnet-4", "Claude Sonnet 4", "Anthropic"), row("openai/gpt-5", "GPT-5", ""), row("anthropic/claude-opus-4", "Claude Opus 4", "Anthropic")];
    let put = grouped(listed, "OpenCode");
    assert_eq!(values(&put), ["openai/gpt-5", "anthropic/claude-sonnet-4", "anthropic/claude-opus-4"], "a row that is in no group does not read as one of the group before it");
    assert_eq!(groups(&put), ["", "Anthropic", "Anthropic"]);
}

#[test]
fn a_row_keeps_everything_it_was_listed_with_when_it_stands_in_another_place() {
    let mut in_use = row("openai/gpt-5", "GPT-5", "");
    in_use.current = true;
    in_use.thinks = true;
    in_use.tip = Some("Recommended".into());
    let listed = vec![row("anthropic/claude-sonnet-4", "Claude Sonnet 4", ""), in_use.clone(), row("anthropic/claude-opus-4", "Claude Opus 4", "")];
    let put = grouped(listed, "OpenCode");
    let mut moved = put.iter().find(|row| row.value == "openai/gpt-5").cloned().expect("the row stays in the list");
    assert_eq!(moved.group, "openai");
    moved.group.clear();
    assert_eq!(moved, in_use, "the model in use, its tip and its thinking are the row's own");
    assert_eq!(put.len(), 3, "no row is lost or made twice");
}
