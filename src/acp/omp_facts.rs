//! What omp says about each of its models, kept (backlog b290).
//!
//! `get_available_models` returns the whole catalog entry of a model: its intelligence score, its speed, its window, its price, the
//! badges `new`, `beta` and `recommended`. The option list that the bridge builds for the model menu names a model by `value`, `name`
//! and `description` and nothing else, so for as long as the menu was the only reader every one of those figures was thrown away. They
//! are read here, as plain data, and travel in ONE event of their own (`chat::Event::ModelFacts`): the list of options is unchanged,
//! and an agent that never says a figure shows none.
//!
//! The figures are the catalog's own. omp measures the real speed of a model in a cache that RPC does not give, so `speed` is the
//! catalog's estimate and the window that shows it says so with a `~`.

use serde_json::Value;

use crate::chat::ModelFact;

/// The facts of every model in `models` (omp's `get_available_models`, one JSON object each), in the order omp gave them. A model with no
/// `id` is skipped, as it is in the option list, so that the two lists name the same models.
pub fn facts_of(models: &[Value]) -> Vec<ModelFact> {
    models.iter().filter_map(fact_of).collect()
}

/// How many bytes of JSON one event of facts holds at most: a window takes an event of at most `osc::REPORT_LIMIT` (64 KiB) and drops a longer one
/// whole, and a catalog of a router has hundreds of models.
const MOST_CHUNK: usize = 32 * 1024;

/// The longest name, id or provider that is kept, in letters: a model whose own name is longer is no model that a person chooses by it.
const MOST_NAME: usize = 200;

/// The longest blurb that is kept, in letters.
const MOST_BLURB: usize = 240;

/// The facts as a window is told them: in groups that each fit in one event, in the order omp gave them. A group holds at least one fact.
pub fn chunks(facts: Vec<ModelFact>) -> Vec<Vec<ModelFact>> {
    let mut groups: Vec<Vec<ModelFact>> = Vec::new();
    let mut size = 0usize;
    for fact in facts {
        let own = serde_json::to_string(&fact).map_or(0, |json| json.len()) + 1;
        match groups.last_mut() {
            Some(last) if size + own <= MOST_CHUNK => {
                size += own;
                last.push(fact);
            }
            _ => {
                size = own;
                groups.push(vec![fact]);
            }
        }
    }
    groups
}

/// The name that a model's option has: `provider/id`, or the id alone when it already has a slash (a router's `vendor/model`) or when
/// the provider is not said. The same rule as the option list's (`build_config_options_with_mode`), written once more here because that
/// list is built where the figures are not kept; a test holds the two to each other.
pub fn value_of(model: &Value) -> Option<String> {
    let provider = model.get("provider").and_then(Value::as_str).unwrap_or_default();
    let id = model.get("id").or_else(|| model.get("modelId")).and_then(Value::as_str)?;
    Some(if provider.is_empty() || id.contains('/') { id.to_string() } else { format!("{provider}/{id}") })
}

fn fact_of(model: &Value) -> Option<ModelFact> {
    let value = value_of(model).filter(|value| value.chars().count() <= MOST_NAME)?;
    let id = model.get("id").or_else(|| model.get("modelId")).and_then(Value::as_str)?.to_string();
    let provider = crate::graphemes::head(model.get("provider").and_then(Value::as_str).unwrap_or_default(), MOST_NAME).to_string();
    let name = crate::graphemes::head(model.get("name").or_else(|| model.get("label")).and_then(Value::as_str).unwrap_or(&id), MOST_NAME).to_string();
    let cost = model.get("cost");
    let price = |key: &str| cost.and_then(|cost| cost.get(key)).and_then(number);
    // `fixed` is the ordinary state of a model that has a price, so only the other states are kept as a word.
    let pricing = model
        .get("pricingStatus")
        .and_then(Value::as_str)
        .filter(|status| matches!(*status, "free" | "included" | "variable" | "unknown"))
        .unwrap_or_default()
        .to_string();
    Some(ModelFact {
        value,
        provider,
        id,
        name,
        intelligence: model.get("int").and_then(number),
        speed: model.get("tps").and_then(number).filter(|speed| *speed > 0.0),
        window: model.get("contextWindow").and_then(count),
        max_out: model.get("maxTokens").and_then(count),
        price_in: price("input"),
        price_out: price("output"),
        price_cache: price("cacheRead"),
        pricing,
        reasoning: model.get("reasoning").and_then(Value::as_bool).unwrap_or(false),
        vision: model.get("input").and_then(Value::as_array).is_some_and(|kinds| kinds.iter().any(|kind| kind.as_str() == Some("image"))),
        new: flag(model, "isNew"),
        beta: flag(model, "isBeta"),
        recommended: flag(model, "isRecommended"),
        blurb: model.get("description").and_then(Value::as_str).map(one_line).unwrap_or_default(),
    })
}

fn flag(model: &Value, key: &str) -> bool {
    model.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// A figure that is a finite number; `null`, a word and a number that is not one are none.
fn number(value: &Value) -> Option<f64> {
    value.as_f64().filter(|number| number.is_finite() && *number >= 0.0)
}

/// A count of tokens: a figure that is a whole number of at least one.
fn count(value: &Value) -> Option<u64> {
    number(value).filter(|number| *number >= 1.0).map(|number| number.round() as u64)
}

/// The provider's blurb as one line: its breaks and tabs are spaces, a run of spaces is one, and it is cut whole at `MOST_BLURB` letters.
fn one_line(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let head = crate::graphemes::head(&line, MOST_BLURB);
    if head.len() < line.len() { format!("{}\u{2026}", head.trim_end()) } else { line }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Five models as `get_available_models` gives them: a free one, a new one, one over a small window, one with no intelligence score,
    /// and a router's model whose id has a slash already.
    fn catalog() -> Vec<Value> {
        vec![
            json!({"provider": "nvidia", "id": "glm-5.2", "name": "GLM 5.2", "contextWindow": 1000000, "maxTokens": 131072, "int": 24.4, "tps": 48.2,
                   "cost": {"input": 0, "output": 0, "cacheRead": 0, "cacheWrite": 0}, "reasoning": true, "input": ["text"]}),
            json!({"provider": "anthropic", "id": "claude-x", "name": "Claude X", "contextWindow": 200000, "maxTokens": 64000, "int": 61, "tps": 85,
                   "cost": {"input": 3, "output": 15, "cacheRead": 0.3, "cacheWrite": 3.75}, "isNew": true, "isRecommended": true, "reasoning": true,
                   "input": ["text", "image"]}),
            json!({"provider": "local", "id": "small-8k", "name": "Small", "contextWindow": 8000, "cost": {"input": 0.15, "output": 0.5}, "isBeta": true}),
            json!({"provider": "openai", "id": "gpt-no-int", "name": "GPT", "contextWindow": null, "int": null, "tps": null, "cost": {"input": 1.25, "output": 10}}),
            json!({"provider": "openrouter", "id": "vendor/model:free", "name": "Routed", "pricingStatus": "free", "description": "A line\n\twith  breaks "}),
        ]
    }

    #[test]
    fn every_figure_of_a_model_is_kept() {
        let facts = facts_of(&catalog());
        assert_eq!(facts.len(), 5);
        let glm = &facts[0];
        assert_eq!((glm.value.as_str(), glm.provider.as_str(), glm.id.as_str(), glm.name.as_str()), ("nvidia/glm-5.2", "nvidia", "glm-5.2", "GLM 5.2"));
        assert_eq!((glm.intelligence, glm.speed, glm.window, glm.max_out), (Some(24.4), Some(48.2), Some(1_000_000), Some(131_072)));
        assert_eq!((glm.price_in, glm.price_out, glm.price_cache), (Some(0.0), Some(0.0), Some(0.0)));
        assert!(glm.reasoning && !glm.vision && !glm.new && !glm.beta && !glm.recommended);
        let claude = &facts[1];
        assert!(claude.new && claude.recommended && claude.vision && !claude.beta);
        assert_eq!((claude.price_in, claude.price_out, claude.price_cache), (Some(3.0), Some(15.0), Some(0.3)));
        assert!(facts[2].beta && !facts[2].reasoning, "a flag that is not said is off");
    }

    #[test]
    fn a_figure_that_is_not_said_is_none_and_never_a_zero() {
        let facts = facts_of(&catalog());
        let bare = &facts[3];
        assert_eq!((bare.intelligence, bare.speed, bare.window, bare.max_out), (None, None, None, None), "null and a missing key are none");
        let routed = &facts[4];
        assert_eq!((routed.price_in, routed.price_out, routed.intelligence), (None, None, None));
    }

    #[test]
    fn a_figure_that_makes_no_sense_is_dropped_and_a_word_is_not_a_number() {
        let odd = vec![json!({"provider": "p", "id": "a", "int": "high", "tps": -3, "contextWindow": 0, "maxTokens": -1, "cost": {"input": "free", "output": -1}})];
        let fact = &facts_of(&odd)[0];
        assert_eq!((fact.intelligence, fact.speed, fact.window, fact.max_out, fact.price_in, fact.price_out), (None, None, None, None, None, None));
    }

    #[test]
    fn a_speed_of_zero_is_no_speed() {
        let facts = facts_of(&[json!({"provider": "p", "id": "a", "tps": 0})]);
        assert_eq!(facts[0].speed, None, "the catalog's zero is `unknown`, and a column of zeros would read as `very slow`");
    }

    #[test]
    fn the_pricing_state_is_kept_only_when_it_is_not_the_ordinary_one() {
        let facts = facts_of(&[
            json!({"provider": "p", "id": "a", "pricingStatus": "fixed"}),
            json!({"provider": "p", "id": "b", "pricingStatus": "included"}),
            json!({"provider": "p", "id": "c", "pricingStatus": "variable"}),
            json!({"provider": "p", "id": "d", "pricingStatus": "something new"}),
        ]);
        assert_eq!(facts.iter().map(|fact| fact.pricing.as_str()).collect::<Vec<_>>(), vec!["", "included", "variable", ""]);
    }

    #[test]
    fn the_blurb_is_one_line() {
        assert_eq!(facts_of(&catalog())[4].blurb, "A line with breaks");
    }

    #[test]
    fn a_model_with_no_id_is_skipped_as_the_option_list_skips_it() {
        let models = vec![json!({"provider": "p", "name": "No id"}), json!({"provider": "p", "id": "a"}), json!("not an object"), json!(null)];
        assert_eq!(facts_of(&models).iter().map(|fact| fact.value.as_str()).collect::<Vec<_>>(), vec!["p/a"]);
    }

    #[test]
    fn a_model_is_named_as_its_option_names_it() {
        // The option list and the facts must give one name to one model, or a pick would name a model that has no row.
        let models = catalog();
        let options = super::super::omp_rpc::build_config_options("nvidia/glm-5.2", &models, super::super::omp_rpc::ThinkingLevel::Off, &[]);
        let values: Vec<String> = options
            .iter()
            .find(|option| option["id"] == "model")
            .and_then(|option| option["options"].as_array())
            .map(|rows| rows.iter().filter_map(|row| row["value"].as_str().map(String::from)).collect())
            .unwrap_or_default();
        assert_eq!(facts_of(&models).iter().map(|fact| fact.value.clone()).collect::<Vec<_>>(), values);
    }

    #[test]
    fn a_catalog_of_hundreds_of_models_is_told_in_groups_that_each_fit_in_one_event() {
        let models: Vec<Value> = (0..900)
            .map(|n| json!({"provider": "router", "id": format!("vendor/model-{n}"), "name": format!("Model number {n}"), "contextWindow": 128000, "maxTokens": 8192,
                            "int": 41.5, "tps": 62.0, "cost": {"input": 1.5, "output": 6, "cacheRead": 0.15}, "description": "x".repeat(300)}))
            .collect();
        let facts = facts_of(&models);
        let groups = chunks(facts.clone());
        assert!(groups.len() > 1, "{} groups", groups.len());
        for group in &groups {
            let bytes = serde_json::to_string(&crate::chat::Event::ModelFacts { models: group.clone(), append: true }).unwrap().len();
            assert!(bytes < crate::osc::REPORT_LIMIT / 2, "a group is {bytes} bytes");
        }
        assert_eq!(groups.concat(), facts, "nothing is lost and the order is omp's");
    }

    #[test]
    fn no_models_make_no_group_and_a_lone_fact_makes_one() {
        assert!(chunks(Vec::new()).is_empty());
        assert_eq!(chunks(vec![ModelFact::default()]).len(), 1);
    }

    #[test]
    fn a_blurb_is_cut_whole_and_a_name_that_is_no_name_is_no_model() {
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
        let facts = facts_of(&[
            json!({"provider": "p", "id": "a", "description": format!("{}{family} and the rest of the words", "a".repeat(238))}),
            json!({"provider": "p", "id": "b".repeat(5000)}),
            json!({"provider": "p", "id": "c", "name": "n".repeat(5000)}),
        ]);
        assert_eq!(facts.len(), 2, "a model whose own id is thousands of letters long is left out");
        assert!(facts[0].blurb.chars().count() <= 241 && facts[0].blurb.ends_with('\u{2026}'), "{}", facts[0].blurb.chars().count());
        assert!(!facts[0].blurb.contains('\u{200d}') && !facts[0].blurb.contains('\u{1f468}'), "a family of emoji is cut whole or not at all");
        assert_eq!(facts[1].name.chars().count(), 200);
    }

    #[test]
    fn a_hostile_catalog_does_not_panic() {
        let hostile = vec![json!({"id": "x", "cost": 7, "contextWindow": 1e300, "int": 1e308, "tps": f64::MAX, "input": "text"}), json!({"id": 5}), json!([])];
        let facts = facts_of(&hostile);
        assert_eq!(facts.len(), 1);
        assert_eq!(facts[0].value, "x", "no provider is the id alone");
    }
}
