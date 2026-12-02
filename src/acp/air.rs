//! The AIR extensions of the two ACP bridges that Cursio starts (`claude-agent-acp`, `codex-acp`): keys, and the readers of what they say.
//!
//! A bridge that is told in `initialize` (`clientCapabilities._meta.jetbrains.air = {version, capabilities}`) that the client takes its extensions puts
//! more in what it sends: the session's goal, the prediction of what the person writes next, a typed record of a failure, the value it recommends for
//! the model and for how hard it thinks, the numbers of a compaction, and the exact patch of a change (`diffPatch`, read by `transcript::patch`, which is how the card of a change
//! knows where in its file it is). Nothing here is a guess from words: each reader takes a key by its exact
//! name and reads a malformed value as none (never a panic, never a half of a record), so an agent that says something else, or something new, is
//! heard as it was before. The card of an agent says which capabilities Cursio names to it (`VendorSpec::air`, empty for an agent with no such
//! bridge, which is then told nothing new); a capability is named only where something in the Thread reads what it brings (`asyncTasks`: the roster, `engine/updates.rs`, which keeps a Thread awake while a background command runs).

use super::*;

/// The version of the extensions that Cursio speaks (`_meta.jetbrains.air.version`).
pub(super) const VERSION: u64 = 1;

/// The method that a goal is acted on by, as the agent advertises it in its `initialize` answer (`goal.controlMethod`). Cursio speaks no other.
pub(super) const GOAL_METHOD: &str = "_session/goal";

/// The request that ends a background task (`asyncTasks`): `sessionId` and `asyncTaskId`, answered by `stopped`. The frame of each task says whether the agent takes it (`canStop`).
pub(super) const ASYNC_STOP_METHOD: &str = "_session/async_task/stop";

/// The statuses that a goal snapshot has.
const GOAL_STATUSES: [&str; 5] = ["active", "paused", "blocked", "limited", "complete"];

/// The actions of `_session/goal`; an agent advertises the subset it takes.
const GOAL_ACTIONS: [&str; 4] = ["set", "pause", "resume", "clear"];

/// The most letters that the agent's own words of a record are kept at: a title is a sentence and `details` is the long text that did not fit in it.
const MOST_TITLE: usize = 2_000;
const MOST_DETAILS: usize = 20_000;
/// The most letters of the id of an incident, and of a prediction of the next message.
const MOST_ID: usize = 256;
const MOST_SUGGESTION: usize = 2_000;

/// What a client says in `initialize`: `_meta.jetbrains`, with the capabilities by their exact names.
pub(super) fn client_meta(names: &[&str]) -> Value {
    json!({"air": {"version": VERSION, "capabilities": names}})
}

/// `_meta.jetbrains.air` of a message, or none where it has none or it is not an object.
fn air_in(meta: Option<&Value>) -> Option<&Value> {
    meta?.get("jetbrains")?.get("air").filter(|air| air.is_object())
}

/// What an agent says of itself in the answer to `initialize` (`_meta.jetbrains.air`), kept for the session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Said {
    /// The capabilities that the agent says it has, by their names.
    pub(super) capabilities: Vec<String>,
    /// The actions of the goal that the agent says it takes (of `set`, `pause`, `resume`, `clear`, in its order); none where it advertises no goal, or one that is acted
    /// on by a method that Cursio does not speak.
    pub(super) goal_actions: Option<Vec<String>>,
}

impl Said {
    /// What the answer to `initialize` says.
    pub(super) fn of(result: &Value) -> Said {
        let Some(air) = air_in(result.get("_meta")) else {
            return Said::default();
        };
        let capabilities = air
            .get("capabilities")
            .and_then(Value::as_array)
            .map(|list| list.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default();
        let goal_actions = air.get("goal").filter(|goal| goal.is_object()).and_then(|goal| {
            if goal.get("controlMethod").and_then(Value::as_str).is_some_and(|method| method != GOAL_METHOD) {
                return None;
            }
            let mut listed: Vec<String> = Vec::new();
            for action in goal.get("actions").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                if GOAL_ACTIONS.contains(&action) && !listed.iter().any(|said| said == action) {
                    listed.push(action.to_string());
                }
            }
            Some(listed)
        });
        Said { capabilities, goal_actions }
    }

    /// Whether the agent takes `action` of its goal: it advertised it, and it is one that Cursio sends.
    pub(super) fn takes_goal(&self, action: &str) -> bool {
        self.goal_actions.as_ref().is_some_and(|listed| listed.iter().any(|said| said == action))
    }
}

/// What a `session_info_update` says of the session's goal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum GoalNews {
    /// `goal: null`: the goal is gone.
    Cleared,
    /// The snapshot, as the window keeps a goal (`actions` is the engine's to fill in: it is what the agent advertised, not what the snapshot says).
    Is(chat::Goal),
}

/// The goal that a `session_info_update` carries (`_meta.jetbrains.air.goal`): a snapshot, `null` for no goal any more, and none where the update says nothing of it or says
/// it in a way that is not read (no objective, a status that is none of the five, not an object): what the window holds is then left as it is.
pub(super) fn goal_of(update: &Value) -> Option<GoalNews> {
    let goal = air_in(update.get("_meta"))?.get("goal")?;
    if goal.is_null() {
        return Some(GoalNews::Cleared);
    }
    let objective = goal.get("objective")?.as_str()?.trim();
    let status = goal.get("status")?.as_str()?.trim();
    if objective.is_empty() || !GOAL_STATUSES.contains(&status) {
        return None;
    }
    let number = |key: &str| goal.get(key).and_then(whole);
    Some(GoalNews::Is(chat::Goal {
        id: "goal".to_string(),
        objective: objective.to_string(),
        status: status.to_string(),
        tokens_used: number("tokensUsed"),
        token_budget: number("tokenBudget").filter(|budget| *budget > 0),
        time_used_seconds: number("timeUsedSeconds"),
        time_budget_seconds: None,
        actions: None,
    }))
}

/// A count that the agent said as a whole number that is not negative.
fn whole(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_f64().filter(|number| number.is_finite() && *number >= 0.0 && number.fract() == 0.0 && *number < 9.0e15).map(|number| number as u64))
}

/// What the agent says that the person writes next (`_meta.promptSuggestions.suggestions[]`, outside the AIR namespace: it names no vendor): `Some(Some(words))` for the
/// first of them that is not blank, `Some(None)` for a list with none (the agent takes its prediction back), and none where the update says nothing of it. The words are
/// one line: the prediction is a message to be put in the field, and a line that the agent broke is one the person can break again.
pub(super) fn suggestion_of(update: &Value) -> Option<Option<String>> {
    let list = update.get("_meta")?.get("promptSuggestions")?.get("suggestions")?.as_array()?;
    Some(list.iter().find_map(|one| {
        let words = one.get("text")?.as_str()?.split_whitespace().collect::<Vec<_>>().join(" ");
        (!words.is_empty()).then(|| crate::graphemes::head(&words, MOST_SUGGESTION).to_string())
    }))
}

/// The record of a failure that a message carries (`_meta.jetbrains.air.sessionFailure`, in a `session_info_update` or in the answer to a prompt). It is read when it has
/// what makes it a record: a stable id, a revision that is a positive whole number, a severity that is `warning` or `error`, and the words of a title. A category that is none of
/// the five is `unknown`; the ways out are the ones that the window can run, in the agent's order, each once (a word that is not one of them is let go of, and none is made
/// up from the category); the details are the agent's own and may be absent.
pub(super) fn failure_of(meta: Option<&Value>) -> Option<chat::Failure> {
    let record = air_in(meta)?.get("sessionFailure").filter(|record| record.is_object())?;
    let id = record.get("id")?.as_str()?.trim();
    let revision = record.get("revision").and_then(whole).filter(|revision| *revision >= 1)?;
    let error = match record.get("severity")?.as_str()? {
        "error" => true,
        "warning" => false,
        _ => return None,
    };
    let title = record.get("title")?.as_str()?.trim();
    if id.is_empty() || title.is_empty() {
        return None;
    }
    let kind = match record.get("category").and_then(Value::as_str) {
        Some("connection") => chat::FailureKind::Connection,
        Some("limit") => chat::FailureKind::Limit,
        Some("request") => chat::FailureKind::Request,
        Some("service") => chat::FailureKind::Service,
        _ => chat::FailureKind::Unknown,
    };
    let mut actions: Vec<chat::FailureAction> = Vec::new();
    for word in record.get("actions").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
        let action = match word {
            "retry" => chat::FailureAction::Retry,
            "login" => chat::FailureAction::Login,
            "new_session" => chat::FailureAction::NewSession,
            _ => continue,
        };
        if !actions.contains(&action) {
            actions.push(action);
        }
    }
    let details = record.get("details").and_then(Value::as_str).map(str::trim).unwrap_or_default();
    Some(chat::Failure {
        id: crate::graphemes::head(id, MOST_ID).to_string(),
        revision,
        kind,
        error,
        title: crate::graphemes::head(title, MOST_TITLE).to_string(),
        details: crate::graphemes::head(details, MOST_DETAILS).to_string(),
        actions,
    })
}

/// The value that an agent recommends for a setting that it lists by options (`_meta.jetbrains.air.recommendedValue` of the config option), where it names one of the
/// option's own values. An option that says none, or one that is not among its values, has none: nothing is guessed in its place.
pub(super) fn recommended_of(option: &Value) -> Option<String> {
    let value = air_in(option.get("_meta"))?.get("recommendedValue")?.as_str()?.trim();
    if value.is_empty() {
        return None;
    }
    let listed = |list: &Vec<Value>| {
        list.iter().any(|one| match one.get("options").and_then(Value::as_array) {
            Some(inner) => inner.iter().any(|one| one.get("value").and_then(Value::as_str) == Some(value)),
            None => one.get("value").and_then(Value::as_str) == Some(value),
        })
    };
    option.get("options").and_then(Value::as_array).filter(|list| listed(list)).map(|_| value.to_string())
}

/// The most models of a model option whose levels are kept, the most levels that one model has, and the most bytes of the id of a model and of a level. The table is ONE event that a window takes
/// whole (`osc::REPORT_LIMIT`) and no model has more than a handful of levels, so a table that these bounds hold is far under what a window takes. A model past the first 64 is left out; a
/// model with more levels than that, or with an id that long, says no key at all: a level that was cut to fit would be none of the agent's.
const MOST_EFFORT_MODELS: usize = 64;
const MOST_EFFORT_LEVELS: usize = 10;
const MOST_MODEL_ID: usize = 128;
const MOST_LEVEL_ID: usize = 48;

/// The levels of effort that one entry of a model option says its model has (`_meta.jetbrains.air.reasoningEfforts` of the entry: `{"values": [ids, the lowest first], "recommended": one of them}`),
/// or none. Nothing is read of the key unless all of it is well made: the entry names its model by a `value`, the key is an object, `values` is a list of strings that are none blank, have no
/// control character and are not many nor long (`MOST_EFFORT_LEVELS`, `MOST_LEVEL_ID`) and is not empty (a level that is named twice is kept once, where it first stood), and `recommended` is one
/// of them. Anything else is no key at all: that model has no levels of its own to say, and the agent's option of how much it thinks says what it says of the model in use, as it did.
pub(super) fn reasoning_efforts_of(entry: &Value) -> Option<chat::ModelEfforts> {
    let model = entry.get("value")?.as_str().filter(|model| !model.is_empty() && model.len() <= MOST_MODEL_ID)?;
    let said = air_in(entry.get("_meta"))?.get("reasoningEfforts").filter(|said| said.is_object())?;
    let mut values: Vec<String> = Vec::new();
    for level in said.get("values")?.as_array()? {
        let level = level.as_str().filter(|level| !level.trim().is_empty() && level.len() <= MOST_LEVEL_ID && !level.chars().any(char::is_control))?;
        if !values.iter().any(|known| known == level) {
            values.push(level.to_string());
            if values.len() > MOST_EFFORT_LEVELS {
                return None;
            }
        }
    }
    let recommended = said.get("recommended")?.as_str()?.trim();
    (!values.is_empty() && values.iter().any(|level| level == recommended)).then(|| chat::ModelEfforts { model: model.to_string(), values, recommended: recommended.to_string() })
}

/// The levels that each model of a model option says it has: `reasoning_efforts_of` for each entry of its list (the entries of a group are among them), in the order of the list, for the models that
/// say any, the first `MOST_EFFORT_MODELS` of them. A model that the list has twice is read once, where it first stands.
pub(super) fn efforts_in(option: &Value) -> Vec<chat::ModelEfforts> {
    let mut table: Vec<chat::ModelEfforts> = Vec::new();
    for one in option.get("options").and_then(Value::as_array).into_iter().flatten() {
        let entries = match one.get("options").and_then(Value::as_array) {
            Some(group) => group.as_slice(),
            None => std::slice::from_ref(one),
        };
        for entry in entries {
            if table.len() >= MOST_EFFORT_MODELS {
                return table;
            }
            if let Some(efforts) = reasoning_efforts_of(entry)
                && !table.iter().any(|known| known.model == efforts.model)
            {
                table.push(efforts);
            }
        }
    }
    table
}

/// The numbers of a compaction that its report carries (`_meta.jetbrains.air.contextCompaction`, version 1): how big the context was before and after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Compaction {
    pub(super) before: Option<u64>,
    pub(super) after: Option<u64>,
}

/// The numbers that a compaction report carries, or none where it carries no such key (Codex says only `version`), says another version, or says no number that reads.
pub(super) fn compaction_of(update: &Value) -> Option<Compaction> {
    let said = air_in(update.get("_meta"))?.get("contextCompaction").filter(|said| said.is_object())?;
    if said.get("version").and_then(Value::as_u64) != Some(VERSION) {
        return None;
    }
    let number = |key: &str| said.get(key).and_then(whole);
    let numbers = Compaction { before: number("preTokens"), after: number("postTokens") };
    (numbers.before.is_some() || numbers.after.is_some()).then_some(numbers)
}

/// The text of the one Git patch that a diff block carries instead of the text of a snippet (`_meta.jetbrains.air.diffPatch`), where the block says version 1 of the extensions, version 1
/// of the patch and the format `git_patch`, as the bridges say it and as they ask a receiver to check it. None for a block that has no patch and for one whose patch is not read: the
/// block is then read from its text fields (`transcript::block_lines`).
pub(super) fn diff_patch_of(block: &Value) -> Option<&str> {
    let air = air_in(block.get("_meta"))?;
    if air.get("version").and_then(Value::as_u64) != Some(VERSION) {
        return None;
    }
    let said = air.get("diffPatch").filter(|said| said.is_object())?;
    if said.get("version").and_then(Value::as_u64) != Some(VERSION) || said.get("format").and_then(Value::as_str) != Some("git_patch") {
        return None;
    }
    said.get("text").and_then(Value::as_str)
}

/// The reason that a failed compaction's report gives in its own record (`contextCompaction.error`), where it says one: the agent's words, as they are.
pub(super) fn compaction_error(update: &Value) -> Option<String> {
    let said = air_in(update.get("_meta"))?.get("contextCompaction").filter(|said| said.is_object())?;
    said.get("error").and_then(Value::as_str).map(str::trim).filter(|why| !why.is_empty()).map(str::to_string)
}

impl Compaction {
    /// What the Thread's row of a compaction says of it: `compacted: 84k → 22k tokens`, or how big the context was where the agent says only that.
    pub(super) fn words(&self) -> String {
        match (self.before, self.after) {
            (Some(before), Some(after)) => format!("compacted: {} \u{2192} {} tokens", omp_rpc::compact_tokens(before), omp_rpc::compact_tokens(after)),
            (Some(before), None) => format!("compacted: {} tokens", omp_rpc::compact_tokens(before)),
            (None, Some(after)) => format!("compacted to {} tokens", omp_rpc::compact_tokens(after)),
            (None, None) => "compacted".to_string(),
        }
    }
}
