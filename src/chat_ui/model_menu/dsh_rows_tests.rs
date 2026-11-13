//! The model list of dsh as its router worded it (fix370): six models of ONE group whose values are JSON text, `[provider, model]`, and three of them under one name.
//! The owner's picture showed the second text of those rows as the raw value, which took the room of the name (`DeepSe…`, `De…`, `…`). These tests read the very
//! options, copied here word for word (no wire is read), through the way the window reads them: what each row says after its name, how the room is shared
//! between the name and that text, and what the row's tooltip holds. Pure: no window and no agent.

use super::repeats::{id_note, repeating};
use crate::chat_options::{self, ModelRow, fixtures};
use serde_json::{Value, json};

/// What dsh answered to `session/new` (deepseek-harness-acp 0.0.1): the `model` option with its six values, and the levels of effort.
fn dsh_said() -> Value {
    json!({
        "sessionId": "dsh-s1",
        "configOptions": [
            {
                "id": "model", "name": "Model", "category": "model", "type": "select",
                "currentValue": "[\"deepseek-official\",\"deepseek-v4-flash\"]",
                "options": [{
                    "group": "deepseek-official", "name": "DeepSeek",
                    "options": [
                        {"value": "[\"deepseek-official\",\"deepseek-v4-flash\"]", "name": "deepseek-v4-flash"},
                        {"value": "[\"deepseek-official\",\"deepseek\"]", "name": "DeepSeek-V4.1-Flash (official API)",
                         "description": "The official DeepSeek API through llm-router. Ollama, the second route the router used to pick between, was removed on 2026-10-20."},
                        {"value": "[\"deepseek-official\",\"deepseek-flash\"]", "name": "DeepSeek-V4.1-Flash (official API)",
                         "description": "Same route as `deepseek`; spelling kept for existing configs."},
                        {"value": "[\"deepseek-official\",\"deepseek-official\"]", "name": "DeepSeek-V4.1-Flash (official API)",
                         "description": "Pinned to the official DeepSeek API through llm-router."},
                        {"value": "[\"deepseek-official\",\"glm-5.3\"]", "name": "GLM-5.3 (z.ai)",
                         "description": "The larger GLM through llm-router. z.ai limits concurrency per model, so this and Flash have separate budgets."},
                        {"value": "[\"deepseek-official\",\"glm-5.3-flash\"]", "name": "GLM-5.3-Flash (z.ai)",
                         "description": "Pinned to the z.ai Coding Plan through llm-router. Native multimodal."}
                    ]
                }]
            },
            {
                "id": "reasoning_effort", "name": "Reasoning effort", "category": "thought_level", "type": "select", "currentValue": "high",
                "options": [
                    {"value": "off", "name": "Off", "description": "Use for simple tasks that do not need reasoning."},
                    {"value": "low", "name": "Low", "description": "Prefer for routine or latency-sensitive tasks."},
                    {"value": "high", "name": "High", "description": "The default balance for most tasks."},
                    {"value": "max", "name": "Max", "description": "Reserve for the hardest quality-first tasks."}
                ]
            }
        ]
    })
}

/// The rows of the model list that the window makes of what dsh said.
fn dsh_rows() -> Vec<ModelRow> {
    let footer = chat_options::footer("dsh", &fixtures::learned(&dsh_said()));
    footer.model.expect("dsh has a model to choose").rows
}

fn row(value: &str, title: &str) -> ModelRow {
    ModelRow { value: value.into(), title: title.into(), tip: None, thinks: false, group: String::new(), current: false }
}

/// What each row says after its name, read over all the rows as the menu reads them.
fn said(rows: &[ModelRow]) -> Vec<Option<String>> {
    let repeats = repeating(rows);
    rows.iter().map(|row| id_note(&repeats, row).map(|words| words.to_string())).collect()
}

fn some(words: &str) -> Option<String> {
    Some(words.to_string())
}

#[test]
fn the_list_of_dsh_is_six_rows_and_three_of_them_have_one_name() {
    let rows = dsh_rows();
    let titles: Vec<&str> = rows.iter().map(|row| row.title.as_str()).collect();
    assert_eq!(
        titles,
        ["deepseek-v4-flash", "DeepSeek-V4.1-Flash (official API)", "DeepSeek-V4.1-Flash (official API)", "DeepSeek-V4.1-Flash (official API)", "GLM-5.3 (z.ai)", "GLM-5.3-Flash (z.ai)"]
    );
    assert!(rows[1].value.starts_with("[\"deepseek-official\","), "the value of a row is JSON text: {:?}", rows[1].value);
}

#[test]
fn the_three_rows_of_one_name_say_the_part_of_their_value_that_tells_them_apart_and_never_the_json() {
    let said = said(&dsh_rows());
    assert_eq!(said, [None, some("deepseek"), some("deepseek-flash"), some("deepseek-official"), None, None]);
    for words in said.iter().flatten() {
        assert!(!words.contains(['[', ']', '"', ',']), "a raw value is never the second text: {words:?}");
    }
}

#[test]
fn the_provider_is_said_only_where_the_rows_do_not_all_have_the_same_one() {
    // Two providers of one name, and a third model that is there once: the provider is what tells the first two apart, and it stays in front of the model.
    let mixed = [row("[\"openai\",\"gpt-5\"]", "GPT-5"), row("[\"azure\",\"gpt-5\"]", "GPT-5"), row("[\"openai\",\"o3\"]", "o3")];
    assert_eq!(said(&mixed), [some("openai / gpt-5"), some("azure / gpt-5"), None]);
    // The same two names of ONE provider: the provider tells nothing, so it is not said.
    let one = [row("[\"openai\",\"gpt-5\"]", "GPT-5"), row("[\"openai\",\"gpt-5-high\"]", "GPT-5"), row("[\"openai\",\"o3\"]", "o3")];
    assert_eq!(said(&one), [some("gpt-5"), some("gpt-5-high"), None]);
}

#[test]
fn a_value_that_is_json_but_not_a_pair_is_still_never_shown_as_it_is() {
    // An array of three words is read as its words; an object, numbers or an array with more than words say nothing; text that only looks like JSON is a plain value.
    let rows = [
        row("[\"a\",\"b\",\"c\"]", "Same"),
        row("{\"model\":\"x\"}", "Same"),
        row("[1,2]", "Same"),
        row("[unclosed", "Same"),
    ];
    assert_eq!(said(&rows), [some("a / b / c"), None, None, some("[unclosed")]);
}

#[test]
fn a_model_part_that_is_the_name_says_nothing_and_a_value_that_is_not_json_is_said_as_it_always_was() {
    // One provider, and the model of the first row is its name: the same words twice tell nothing.
    let rows = [row("[\"p\",\"GPT-5\"]", "GPT-5"), row("[\"p\",\"gpt-5-high\"]", "GPT-5")];
    assert_eq!(said(&rows), [None, some("gpt-5-high")]);
    // A value that is not JSON text is said as it is, provider and all (omp's `provider/id`).
    let plain = [row("openai/gpt-5", "Other"), row("azure/gpt-5", "Other")];
    assert_eq!(said(&plain), [some("openai/gpt-5"), some("azure/gpt-5")]);
}
