//! What a row and the chip say of the route of a model where two models have one name (`repeats`): the provider once, the route that tells the two apart, and never an address or a key.

use super::repeats::{chip_route_of, id_note, repeating, told};
use crate::chat_options::ModelRow;

fn row(value: &str, title: &str, group: &str, current: bool) -> ModelRow {
    ModelRow { value: value.into(), title: title.into(), tip: None, thinks: false, group: group.into(), current }
}

fn said(rows: &[ModelRow]) -> Vec<Option<String>> {
    let repeats = repeating(rows);
    rows.iter().map(|row| id_note(&repeats, row)).collect()
}

#[test]
fn two_routes_to_one_name_are_told_apart_by_the_provider_the_agent_listed_them_under() {
    let mut rows = vec![
        row("deepseek/deepseek-v4-flash", "DeepSeek V4 Flash", "deepseek", true),
        row("openrouter/deepseek/deepseek-v4-flash", "DeepSeek V4 Flash", "openrouter", false),
        row("anthropic/claude-sonnet-4", "Claude Sonnet 4", "anthropic", false),
    ];
    let route = chip_route_of(&rows).expect("the name is in the list twice");
    assert_eq!((route.short.as_str(), route.whole.as_str()), ("deepseek", "deepseek/deepseek-v4-flash"));
    rows[0].current = false;
    rows[1].current = true;
    let route = chip_route_of(&rows).expect("and the other route is told as well");
    assert_eq!((route.short.as_str(), route.whole.as_str()), ("openrouter", "openrouter/deepseek/deepseek-v4-flash"));
}

#[test]
fn with_no_provider_listed_the_end_of_the_id_tells_two_routes_apart() {
    let rows = vec![row("openai/gpt-5-fast", "GPT-5", "", true), row("openai/gpt-5-slow", "GPT-5", "", false)];
    let route = chip_route_of(&rows).expect("two models of one name");
    assert_eq!((route.short.as_str(), route.whole.as_str()), ("gpt-5-fast", "openai/gpt-5-fast"), "the shortest words that no other row of the name has, and the whole route for the tip");
    let plain = vec![row("gpt-5-fast", "GPT-5", "", false), row("gpt-5-slow", "GPT-5", "", true)];
    assert_eq!(chip_route_of(&plain).map(|route| route.short), Some("gpt-5-slow".to_string()));
}

#[test]
fn a_pair_names_its_provider_and_the_provider_tells_the_rows_apart_unless_it_is_the_same() {
    let rows = vec![row("[\"acme\",\"fast\"]", "Fast", "", true), row("[\"beta\",\"fast\"]", "Fast", "", false)];
    let route = chip_route_of(&rows).expect("one name twice");
    assert_eq!((route.short.as_str(), route.whole.as_str()), ("acme", "acme / fast"));
    let one_provider = vec![row("[\"acme\",\"fast\"]", "Fast", "", true), row("[\"acme\",\"slow\"]", "Fast", "", false)];
    assert_eq!(chip_route_of(&one_provider).map(|route| route.short), Some("fast".to_string()), "the provider tells nothing where both have it: the model does");
}

#[test]
fn nothing_is_said_where_no_other_row_has_the_name_or_none_is_in_use_or_nothing_tells_them_apart() {
    let alone = vec![row("a/one", "One", "", true), row("a/two", "Two", "", false)];
    assert_eq!(chip_route_of(&alone), None, "a name that is the list's only one says nothing more");
    let none_in_use = vec![row("a/one", "One", "", false), row("b/one", "One", "", false)];
    assert_eq!(chip_route_of(&none_in_use), None, "no row is the model in use");
    let same = vec![row("a/b", "One", "", true), row("A/B", "One", "", false)];
    assert_eq!(chip_route_of(&same), None, "words that are the same to a person tell nothing, and none is made up");
    assert_eq!(chip_route_of(&[]), None);
}

#[test]
fn an_address_or_a_key_is_never_said_of_a_route() {
    let key = "sk-ant-abcdefghijklmnopqrstuvwxyz0123456789";
    let addresses = vec![row("https://api.example.com/v1/model-a", "Model", "", true), row("https://api.example.com/v1/model-b", "Model", "", false)];
    assert_eq!(chip_route_of(&addresses), None, "the route is an address: no word of it is said");
    assert_eq!(said(&addresses), [None, None], "nor is it a second line");
    let keyed = vec![row(&format!("acme/{key}"), "Model", "acme", true), row(&format!("beta/{key}"), "Model", "beta", false)];
    let route = chip_route_of(&keyed).expect("the provider the agent listed them under still tells them apart");
    assert_eq!(route.short, "acme");
    assert!(!route.whole.contains("sk-") && !route.short.contains("sk-"), "{route:?}");
    assert_eq!(said(&keyed), [None, None]);
}

#[test]
fn the_second_line_says_a_provider_once_and_not_again_under_its_label() {
    let rows = vec![
        row("anthropic/claude-sonnet-4", "Claude Sonnet 4", "anthropic", false),
        row("openrouter/anthropic/claude-sonnet-4", "Claude Sonnet 4", "openrouter", false),
        row("openai/gpt-5", "GPT-5", "openai", false),
    ];
    assert_eq!(said(&rows), [Some("claude-sonnet-4".to_string()), Some("anthropic/claude-sonnet-4".to_string()), None]);
    let apart = vec![row("anthropic/claude-sonnet-4", "Claude Sonnet 4", "", false), row("openrouter/anthropic/claude-sonnet-4", "Claude Sonnet 4", "", false)];
    assert_eq!(said(&apart), [Some("anthropic/claude-sonnet-4".to_string()), Some("openrouter/anthropic/claude-sonnet-4".to_string())], "with no label the route is said whole, as it was");
    let pair = vec![row("[\"acme\",\"fast\"]", "Fast", "Acme", false), row("[\"beta\",\"fast\"]", "Fast", "Beta", false)];
    assert_eq!(said(&pair), [Some("fast".to_string()), Some("fast".to_string())], "a pair under the label of its provider says the model alone");
}

#[test]
fn a_row_says_what_it_says_whatever_a_search_leaves_of_the_list() {
    // The list reads the repeats over every row of the agent, so a search that is down to one of two rows leaves the second line where it was.
    let rows = vec![row("deepseek/deepseek-v4-flash", "DeepSeek V4 Flash", "deepseek", false), row("openrouter/deepseek/deepseek-v4-flash", "DeepSeek V4 Flash", "openrouter", false)];
    let all = repeating(&rows);
    assert_eq!(id_note(&all, &rows[1]), Some("deepseek/deepseek-v4-flash".to_string()));
    let alone = repeating(&rows[1..]);
    assert_eq!(id_note(&alone, &rows[1]), None, "the repeats of the one row that is left would say nothing, which is why the list never asks it");
}

#[test]
fn a_tooltip_does_not_repeat_an_address_or_a_key_the_row_holds() {
    let wide = |text: &str| text.chars().count() as f32 * 6.0;
    let with_key = told("Model", None, "https://user:secret@host.example/v1/model", Some("host"), 300.0, &wide, &wide);
    let tip = with_key.tip.expect("a row with a second line has a tooltip");
    assert!(!tip.contains("secret") && !tip.contains("://"), "{tip:?}");
    let plain = told("Model", None, "acme/model", Some("acme/model"), 300.0, &wide, &wide);
    assert_eq!(plain.tip.as_deref(), Some("Model\nacme/model"), "a plain value is still said, as the tooltip always said it");
}
