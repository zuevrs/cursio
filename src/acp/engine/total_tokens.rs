//! The usage ring of an agent that says no `usage_update`. Grok Build (1.0.89) says the count of tokens that its context holds with every update, in the `_meta` that sits beside the update
//! (`params._meta.totalTokens`: 1331 at the first update of a session, 1368 after the first thought, 12040 when the first request is over), and the window of each model with the list of
//! them in its answer to `session/new` (`models.availableModels[]._meta.totalContextTokens`: 256000). Its own screen says the same two numbers in the corner of its header, `12k / 256k`.
//! The ring is drawn from them where both are known: the count of the update over the window of the model that the session holds. An agent that says a `usage_update` has said it in
//! the way that the ring is made for, and the ring reads that and none of this from then on: what such an agent puts in `_meta` besides is not read. A count of nothing is no count (a program
//! that has just compacted its context knows no size yet and says 0): the ring keeps its last true reading until an update says one.
//!
//! The count is how much the context holds now, not how much was used, so nothing of it goes to what the Subscriptions page counts (`thread_usage`).

use super::*;

/// The most models whose window is kept: as many as a setting offers (`MOST_CHOICES`), which is the first that the agent listed and the one that the session holds where it was listed later.
const MOST_WINDOWS: usize = MOST_CHOICES;

/// What the agent said of the windows of its models, and whether it has said its usage in its own words.
#[derive(Default)]
pub(super) struct Totals {
    /// The window of each model that the last list of models said one for, by the model's id.
    windows: Vec<(String, u64)>,
    /// Whether the agent said its usage (a `usage_update`, or a report that `learn_usage` read): the count of `_meta` is not read after that.
    said: bool,
}

impl Totals {
    /// The windows that an answer to `session/new` says for its models; those of the list before it are forgotten, and an answer that lists no models changes nothing.
    pub(super) fn learn(&mut self, answer: &Value) {
        if let Some(models) = answer.get("models") {
            self.windows = windows_of(models);
        }
    }

    /// The agent said its usage: the ring is that, and not the count of `_meta`.
    pub(super) fn said_usage(&mut self) {
        self.said = true;
    }

    fn window_of(&self, model: &str) -> Option<u64> {
        self.windows.iter().find(|(own, _)| own == model).map(|(_, window)| *window)
    }
}

/// A count of tokens as an agent says it: a whole number, or a number with a fraction (its whole part); none for a negative one or a value that is no number.
fn count_of(said: &Value) -> Option<u64> {
    said.as_u64().or_else(|| said.as_f64().filter(|count| count.is_finite() && *count >= 0.0).map(|count| count as u64))
}

/// The window that each model of a list says for itself (`availableModels[]._meta.totalContextTokens`), by the model's id: the models that say none, and a window of nothing, are left out.
/// No more than `MOST_WINDOWS` are kept, a list of forty thousand models being no reason for a table of them: the first listed, and the one that the session holds where it was listed
/// after them (it takes the place of the last).
fn windows_of(models: &Value) -> Vec<(String, u64)> {
    let held = text(models, "currentModelId").unwrap_or_default();
    let mut kept: Vec<(String, u64)> = Vec::new();
    let (mut held_kept, mut later) = (false, None);
    for model in models.get("availableModels").and_then(Value::as_array).into_iter().flatten() {
        let Some(id) = text(model, "modelId") else { continue };
        let Some(window) = model.get("_meta").and_then(|meta| meta.get("totalContextTokens")).and_then(count_of).filter(|window| *window > 0) else {
            continue;
        };
        if kept.len() < MOST_WINDOWS {
            held_kept |= id == held;
            kept.push((id.to_string(), window));
        } else if id == held && !held_kept && later.is_none() {
            later = Some((id.to_string(), window));
        }
    }
    if let Some(later) = later {
        kept.pop();
        kept.push(later);
    }
    kept
}

impl Engine {
    /// The ring of an agent that says the count of tokens with its updates and the windows of its models, and no `usage_update`: told when the count of this update, over the window of the
    /// model that the session holds, is not what the ring says. Nothing where either is not known, where the agent has said its usage in its own words, or for the update of a helper, which
    /// says the count of the helper's own context (the caller does not ask for it).
    pub(super) fn learn_total_tokens(&mut self, params: &Value, update: &Value, out: &mut Vec<Out>) {
        if self.totals.said || matches!(text(update, "sessionUpdate"), Some("usage_update" | "task_done")) {
            return;
        }
        // A count of nothing is none: a program that has just compacted its context knows no size yet and says 0, and the ring keeps the last true reading until an update says one.
        let Some(used) = params.get("_meta").and_then(|meta| meta.get("totalTokens")).and_then(count_of).filter(|used| *used > 0) else {
            return;
        };
        let Some(model) = self.settings.iter().find(|setting| setting.id == "model" || setting.category == "model").map(|setting| setting.current.as_str()) else {
            return;
        };
        let Some(size) = self.totals.window_of(model) else {
            return;
        };
        let usage = chat::Event::Usage { used, size, cost: None };
        if self.chat.usage.as_ref() != Some(&usage) {
            self.window(out, usage);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str, window: Value) -> Value {
        json!({"modelId": id, "name": id, "_meta": {"totalContextTokens": window}})
    }

    #[test]
    fn a_window_is_a_whole_number_of_tokens_or_a_number_that_has_a_whole_part() {
        assert_eq!(count_of(&json!(256_000)), Some(256_000));
        assert_eq!(count_of(&json!(256_000.0)), Some(256_000));
        assert_eq!(count_of(&json!(1368.9)), Some(1368));
        assert_eq!(count_of(&json!(0)), Some(0));
        assert_eq!(count_of(&json!(1e30)), Some(u64::MAX));
        for not in [json!(-1), json!(-0.5), json!("1368"), json!(null), json!(true), json!([1368]), json!({"n": 1368})] {
            assert_eq!(count_of(&not), None, "{not}");
        }
    }

    #[test]
    fn the_windows_of_a_list_are_those_of_the_models_that_say_one_and_a_window_of_nothing_is_none() {
        let models = json!({"currentModelId": "b", "availableModels": [
            model("a", json!(256_000)),
            {"modelId": "b", "name": "B"},
            model("c", json!(0)),
            model("d", json!("big")),
            {"name": "no id", "_meta": {"totalContextTokens": 5000}},
            model("e", json!(128_000.0)),
        ]});
        assert_eq!(windows_of(&models), [("a".to_string(), 256_000), ("e".to_string(), 128_000)]);
        for none in [json!({}), json!({"availableModels": "a"}), json!({"availableModels": []}), json!({"availableModels": [null, 7, "x"]}), json!(null)] {
            assert!(windows_of(&none).is_empty(), "{none}");
        }
    }

    #[test]
    fn a_list_of_forty_thousand_models_keeps_the_first_and_the_one_that_the_session_holds() {
        let list = |current: &str| {
            let models: Vec<Value> = (0..40_000).map(|n| model(&format!("m{n}"), json!(1000 + n))).collect();
            json!({"currentModelId": current, "availableModels": models})
        };
        let held_late = windows_of(&list("m39999"));
        assert_eq!(held_late.len(), MOST_WINDOWS);
        assert_eq!(held_late.first(), Some(&("m0".to_string(), 1000)));
        assert_eq!(held_late.last(), Some(&("m39999".to_string(), 40_999)), "the model that is held takes the place of the last");
        assert!(!held_late.iter().any(|(id, _)| id == &format!("m{}", MOST_WINDOWS - 1)), "the last of the first ones was given up for it");
        // Held among the first ones, or not listed at all: nothing is given up.
        for current in ["m7", "nobody", ""] {
            let kept = windows_of(&list(current));
            assert_eq!(kept.len(), MOST_WINDOWS, "{current}");
            assert_eq!(kept.last(), Some(&(format!("m{}", MOST_WINDOWS - 1), 1000 + MOST_WINDOWS as u64 - 1)), "{current}");
        }
    }

    #[test]
    fn what_a_new_answer_lists_replaces_the_windows_and_an_answer_with_no_models_changes_none() {
        let mut totals = Totals::default();
        totals.learn(&json!({"models": {"availableModels": [model("a", json!(256_000)), model("b", json!(128_000))]}}));
        assert_eq!((totals.window_of("a"), totals.window_of("b"), totals.window_of("c")), (Some(256_000), Some(128_000), None));
        totals.learn(&json!({"sessionId": "s2"}));
        assert_eq!(totals.window_of("a"), Some(256_000), "an answer with no list says nothing of the windows");
        totals.learn(&json!({"models": {"availableModels": [model("b", json!(64_000)), {"modelId": "c"}]}}));
        assert_eq!((totals.window_of("a"), totals.window_of("b"), totals.window_of("c")), (None, Some(64_000), None), "the list that came last is the list");
    }
}
