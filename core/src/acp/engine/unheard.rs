//! The kinds of `session/update` that nothing in this program has a name for. An agent that invents a new kind of update (a shape of a helper, a notice of its own loop) was
//! dropped by the last arm of the engine's match and of the transcript's with no sign: the Thread showed nothing, and nobody learned that it should (a helper of dsh was missed
//! that way for a day). Each update is looked at once as it comes in, before anything is done with it: its kind is one that this program reads (`STANDARD`, `EXTRA`) or one that
//! real agents send and nothing draws (`LEFT_UNREAD`), or it is counted by name, and the window's own log (`window_log.rs`) says it the first time and again at the 10th, the 100th ...
//! update of that name, so that the next shape of an agent is seen the day it arrives. What is drawn is not changed.

use super::*;
use std::collections::BTreeMap;

/// The kinds that ACP itself names for `session/update`.
const STANDARD: &[&str] = &[
    "agent_message_chunk",
    "agent_thought_chunk",
    "available_commands_update",
    "config_option_update",
    "current_mode_update",
    "plan",
    "session_info_update",
    "tool_call",
    "tool_call_update",
    "usage_update",
    "user_message_chunk",
];

/// The kinds that agents, and the bridges of this program for those that speak another protocol (omp's, pi's, dsh's), add to them, and that the engine or the transcript reads.
const EXTRA: &[&str] = &[
    "async_task_progress",
    "async_task_spawned",
    "async_task_state_update",
    "btw_delta",
    "btw_record",
    "compaction_summary_chunk",
    "compaction_update",
    "goal_updated",
    "notice",
    "omp_btw_history",
    "omp_btw_refused",
    "omp_context_status",
    "omp_jobs",
    "omp_login_done",
    "omp_login_link",
    "omp_login_providers",
    "omp_logout_accounts",
    "omp_logout_done",
    "omp_model_facts",
    "omp_replay_failed",
    "omp_settle",
    "omp_stats_facts",
    "omp_tree",
    "open_url",
    "plan_removed",
    "plan_update",
    "queue_update",
    "set_editor_text",
    "subagent_progress",
    "subagent_spawned",
    "subagent_state_update",
    "subagent_update",
    "task_done",
    "todo_auto_clear",
    "todo_reminder",
    "todo_state",
];

/// The kinds that real agents send and that no row of the Thread is made of: Grok's and the unified Cursor Agent's bookkeeping of a turn, of a schedule and of a question, and the messages that one
/// session sends another, which ACP names (`session_message`). They are known, so that they are not counted as new. A card reads some of them for its own ends (`vendors/grok.rs`, `vendors/cursor.rs`).
const LEFT_UNREAD: &[&str] = &[
    "hook_execution",
    "interaction_resolved",
    "last_turn_summary",
    "pending_interaction",
    "response_completed",
    "scheduled_task_created",
    "scheduled_task_fired",
    "session_message",
    "session_message_chunk",
    "session_summary_generated",
    "subagent_finished",
    "tool_call_delta_chunk",
    "turn_completed",
];

/// The most names that are counted apart; a kind after them is counted under `OTHERS`, so that an agent that makes up a name for each update cannot grow the count without end.
const MOST_NAMES: usize = 24;

/// The most letters of a name that the log says: a name is the agent's own word, and a log line is no place for a long one.
const MOST_LETTERS: usize = 40;

/// What the kinds past `MOST_NAMES` are counted under.
const OTHERS: &str = "(more kinds)";

/// What a name that is none of a name's letters is said as.
const ODD: &str = "(an odd name)";

/// Whether something in this program has a name for `kind`.
fn is_known(kind: &str) -> bool {
    STANDARD.contains(&kind) || EXTRA.contains(&kind) || LEFT_UNREAD.contains(&kind)
}

/// The name of a kind as the log may say it: letters, digits and `_ - . :` only (a name is a word of the agent's, and the log never holds a path, an address or a quotation of
/// what an agent printed), cut to `MOST_LETTERS`; a name that has any other letter in it is `ODD`.
fn name_of(kind: &str) -> String {
    let kind = kind.trim();
    if kind.is_empty() || !kind.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.' | ':')) {
        return ODD.to_string();
    }
    kind.chars().take(MOST_LETTERS).collect()
}

/// Whether a count is one that the log is told at: the first hearing of a name, and then the 10th, the 100th, the 1,000th ...
fn is_told_at(mut count: u32) -> bool {
    while count >= 10 && count.is_multiple_of(10) {
        count /= 10;
    }
    count == 1
}

/// The words for the log: which agent (by the key of its card, which is the program's own word, or none where the card is not known) sent an update of which kind, and how often.
fn words(name: &str, agent: Option<&str>, count: u32) -> String {
    let from = agent.map_or_else(|| "an agent".to_string(), |key| format!("the agent {key}"));
    if count <= 1 {
        format!("an update of a kind that Cursio does not read came from {from}: {name}")
    } else {
        format!("{count} updates of a kind that Cursio does not read have come from {from}: {name}")
    }
}

/// What was heard of the kinds that nothing reads: each name with how many updates were of it.
#[derive(Default)]
pub(super) struct Unheard {
    counts: BTreeMap<String, u32>,
}

impl Unheard {
    /// One more update of `kind`; the name and the count to tell the log when it is one of the times that it is told (`is_told_at`).
    fn hear(&mut self, kind: &str) -> Option<(String, u32)> {
        let name = name_of(kind);
        let name = if self.counts.contains_key(&name) || self.counts.len() < MOST_NAMES { name } else { OTHERS.to_string() };
        let count = self.counts.entry(name.clone()).or_insert(0);
        *count = count.saturating_add(1);
        is_told_at(*count).then_some((name, *count))
    }
}

impl Engine {
    /// Looks at the kind of an update as it comes in: one that nothing here has a name for is counted by name and, the first time and at each power of ten, said in the window's log.
    pub(super) fn kind_heard(&mut self, update: &Value) {
        let Some(kind) = text(update, "sessionUpdate").map(str::trim).filter(|kind| !kind.is_empty()) else {
            return;
        };
        if is_known(kind) {
            return;
        }
        if let Some((name, count)) = self.unheard.hear(kind) {
            // The window's own log (`window_log.rs`); a program that has no window has none (`host::window_log`).
            crate::host::window_log(&words(&name, self.vendor().map(|card| card.key), count));
        }
    }

    /// The kinds that nothing reads and how many updates each had in this session, by name, for a test.
    #[cfg(any(test, test_support))]
    pub(in crate::acp) fn unheard_kinds(&self) -> Vec<(String, u32)> {
        self.unheard.counts.iter().map(|(name, count)| (name.clone(), *count)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_of_known_kinds_are_sorted_and_share_none() {
        for (list, name) in [(STANDARD, "STANDARD"), (EXTRA, "EXTRA"), (LEFT_UNREAD, "LEFT_UNREAD")] {
            assert!(list.windows(2).all(|pair| pair[0] < pair[1]), "{name} is not sorted with every kind once");
        }
        for kind in STANDARD {
            assert!(!EXTRA.contains(kind) && !LEFT_UNREAD.contains(kind), "{kind} is in two lists");
        }
        for kind in EXTRA {
            assert!(!LEFT_UNREAD.contains(kind), "{kind} is in two lists");
        }
    }

    #[test]
    fn a_kind_that_the_engine_reads_is_known_and_a_new_one_is_not() {
        for kind in ["agent_message_chunk", "tool_call_update", "subagent_update", "omp_settle", "turn_completed"] {
            assert!(is_known(kind), "{kind}");
        }
        for kind in ["helper_settled", "Agent_Message_Chunk", "", "agent_message_chunk "] {
            assert!(!is_known(kind), "{kind:?}");
        }
    }

    /// Every kind of `session/update` that a JSON schema of ACP names: the objects whose `properties.sessionUpdate` is a constant.
    fn kinds_in(schema: &Value, kinds: &mut Vec<String>) {
        match schema {
            Value::Object(fields) => {
                let named = fields.get("properties").and_then(|properties| properties.get("sessionUpdate")).and_then(|field| field.get("const")).and_then(Value::as_str);
                kinds.extend(named.map(str::to_string));
                fields.values().for_each(|inner| kinds_in(inner, kinds));
            }
            Value::Array(items) => items.iter().for_each(|inner| kinds_in(inner, kinds)),
            _ => {}
        }
    }

    #[test]
    fn every_kind_that_the_kept_schema_of_the_protocol_names_for_an_update_is_known() {
        let schema: Value = serde_json::from_str(include_str!("../schema/v1.schema.sdk-2.12.0.json")).expect("the schema is JSON");
        let mut kinds = Vec::new();
        kinds_in(&schema, &mut kinds);
        assert!(kinds.len() >= 14, "the schema names the kinds of an update: {kinds:?}");
        let unknown: Vec<&String> = kinds.iter().filter(|kind| !is_known(kind)).collect();
        assert!(unknown.is_empty(), "an agent that follows the schema would be counted as one that sends kinds nobody here has a name for: {unknown:?}");
    }

    #[test]
    fn every_update_in_the_recorded_wires_of_the_agents_cards_is_of_a_kind_that_is_known() {
        let folder = crate::testkit::tree::root().join("core/src/vendors/traces");
        let (mut wires, mut new) = (0, std::collections::BTreeSet::new());
        for card in std::fs::read_dir(&folder).expect("the folder of the recorded wires is there").flatten() {
            let Ok(files) = std::fs::read_dir(card.path()) else { continue };
            for file in files.flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|extension| extension == "jsonl")) {
                wires += 1;
                for line in std::fs::read_to_string(&file).unwrap_or_default().lines() {
                    let Ok(message) = serde_json::from_str::<Value>(line) else { continue };
                    if message["method"] != "session/update" {
                        continue;
                    }
                    let kind = message["params"]["update"]["sessionUpdate"].as_str().map_or("", str::trim);
                    if !kind.is_empty() && !is_known(kind) {
                        new.insert(format!("{}: {kind}", file.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned())));
                    }
                }
            }
        }
        assert!(wires >= 30, "only {wires} recorded wires were found under {}", folder.display());
        assert!(new.is_empty(), "recorded wires hold updates of a kind that nothing here has a name for (put it in a list above): {new:?}");
    }

    #[test]
    fn a_name_is_told_as_the_agent_said_it_when_it_is_made_of_a_name_s_letters() {
        assert_eq!(name_of("helper_settled"), "helper_settled");
        assert_eq!(name_of(" x.ai/loop "), ODD, "a slash is no letter of a name");
        assert_eq!(name_of("_x.ai:fired-2"), "_x.ai:fired-2");
        assert_eq!(name_of("two words"), ODD);
        assert_eq!(name_of("/Users/someone/secret"), ODD, "a path is never said");
        assert_eq!(name_of("вид"), ODD);
        assert_eq!(name_of(""), ODD);
        let long = "k".repeat(MOST_LETTERS + 25);
        assert_eq!(name_of(&long).chars().count(), MOST_LETTERS);
    }

    #[test]
    fn the_log_is_told_at_the_first_hearing_and_at_each_power_of_ten_and_between_never() {
        let told: Vec<u32> = (0..=1_000_000).filter(|count| is_told_at(*count)).collect();
        assert_eq!(told, [1, 10, 100, 1_000, 10_000, 100_000, 1_000_000]);
        let mut heard = Unheard::default();
        let mut said = Vec::new();
        for _ in 0..205 {
            if let Some((name, count)) = heard.hear("helper_settled") {
                said.push((name, count));
            }
        }
        assert_eq!(said, [("helper_settled".to_string(), 1), ("helper_settled".to_string(), 10), ("helper_settled".to_string(), 100)]);
        assert_eq!(heard.counts["helper_settled"], 205);
    }

    #[test]
    fn an_agent_that_makes_up_a_name_for_each_update_grows_no_more_than_the_bound() {
        let mut heard = Unheard::default();
        for number in 0..(MOST_NAMES + 40) {
            heard.hear(&format!("made_up_{number}"));
        }
        assert_eq!(heard.counts.len(), MOST_NAMES + 1, "the names up to the bound and one more for the rest");
        assert_eq!(heard.counts[OTHERS], 40);
        // A name that was counted before the bound still counts under its own name, after it.
        let again = heard.hear("made_up_0");
        assert_eq!(heard.counts["made_up_0"], 2);
        assert!(again.is_none(), "the second hearing is not one that the log is told at");
    }

    #[test]
    fn the_words_for_the_log_say_the_agent_the_name_and_how_often() {
        assert_eq!(words("helper_settled", Some("dsh"), 1), "an update of a kind that Cursio does not read came from the agent dsh: helper_settled");
        assert_eq!(words("helper_settled", None, 1), "an update of a kind that Cursio does not read came from an agent: helper_settled");
        assert_eq!(words("helper_settled", Some("dsh"), 100), "100 updates of a kind that Cursio does not read have come from the agent dsh: helper_settled");
        for count in [1, 10, 1000] {
            let line = words("helper_settled", Some("dsh"), count);
            assert_eq!(crate::window_log::tidy(&line, 480), line, "the log would change it");
        }
    }
}
