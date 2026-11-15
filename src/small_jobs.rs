//! The model for small jobs (`[small_job_model]`, `build138_thread_send_models` t2): the words of a commit and of a pull request that `Write it for
//! me` asks an agent for are written by the model that the person chose for that agent, where the agent lists it, and by the agent's own where it
//! does not (`acp::write_within_as`). What the Settings row of the choice may say about that is kept here, in memory and for this run only, and
//! only what was SEEN:
//!
//! - the models that each agent listed the last time a Thread of it said so (`seen`), so that a row says "the agent does not list it now" only
//!   about a list that was read, never about one that was not;
//! - the model that was asked for the last time the agent's own answered in its place (`outcome`), which is what the row says after a try that
//!   the list could not have told.
//!
//! The stars are the config's (`model_stars`) and the choice is the config's (`small_job_model`); nothing of either is kept here.

use crate::acp::ModelUsed;
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

/// The longest a model's name is shown on a chip of the row, in characters (`graphemes::head` cuts it whole).
pub(crate) const CHIP_CHARS: usize = 28;

/// The value and the name of each model that an agent listed the last time a Thread of it said, by the agent's card key.
static LISTED: Mutex<BTreeMap<&'static str, Vec<(String, String)>>> = Mutex::new(BTreeMap::new());

/// The model that was asked for and was not used, the last time that happened to an agent (by its card key); an agent whose last try used the
/// model it was asked for has none.
static LEFT_OUT: Mutex<BTreeMap<&'static str, String>> = Mutex::new(BTreeMap::new());

/// A lock that a panic in another test does not make unusable: what is kept here is only words.
fn held<T>(slot: &Mutex<T>) -> MutexGuard<'_, T> {
    slot.lock().unwrap_or_else(|gone| gone.into_inner())
}

/// A Thread of the agent with this key listed `models` (each as its value and its name). A list with nothing in it says nothing: an agent that
/// lists no model has not taken any off, so no claim is made from it. The same list again is not written again.
pub(crate) fn seen(agent: &'static str, models: Vec<(String, String)>) {
    if models.is_empty() {
        return;
    }
    let mut listed = held(&LISTED);
    if listed.get(agent) != Some(&models) {
        listed.insert(agent, models);
    }
}

/// What was seen of the agent with this key is let go, so that a test starts from an agent no Thread of which has said what it lists (the lists are
/// the process's, and another test's Thread may have told one).
#[cfg(test)]
pub(crate) fn forget(agent: &str) {
    held(&LISTED).remove(agent);
    held(&LEFT_OUT).remove(agent);
}

/// The words of one model list, as `seen` is given them: `(value, label)`.
#[cfg(test)]
type List = Vec<(String, String)>;

/// What the store held for the agents of the product at one moment, given back when this is dropped.
///
/// The lists are the process's, and about seventy window tests of the Thread tell the store one: opening the model chip or its menu is all it takes (`ChatView::model_list_seen`), and the
/// list is a stand-in's (`model-a, model-b`, `opus, sonnet, haiku`, `a, b, c`). So the window test that ran next, whatever its file, found the list of Claude's models that the last of them left
/// and, with a small-job model set, a Settings row that said "not used now" about a model that list lacks. No one test is the one that leaves it, so none is made to fail: the window lock
/// (`probe::lock_window`) holds one of these for each window test and gives the store back as the test found it, also when the test fails. Only the keys of the agents' own cards are put back; the
/// tests of this file keep their own (`small-jobs-test-*`) while a window test runs.
#[cfg(test)]
pub(crate) struct Kept {
    listed: Vec<(&'static str, Option<List>)>,
    left_out: Vec<(&'static str, Option<String>)>,
}

#[cfg(test)]
impl Kept {
    /// What the store holds now for each agent of the product.
    pub(crate) fn take() -> Kept {
        let keys: Vec<&'static str> = crate::vendors::all().iter().map(|vendor| vendor.spec().key).collect();
        let listed = {
            let lists = held(&LISTED);
            keys.iter().map(|&key| (key, lists.get(key).cloned())).collect()
        };
        let left_out = {
            let tries = held(&LEFT_OUT);
            keys.iter().map(|&key| (key, tries.get(key).cloned())).collect()
        };
        Kept { listed, left_out }
    }
}

#[cfg(test)]
impl Drop for Kept {
    fn drop(&mut self) {
        // One store at a time: no code of this file holds both, so no order of the two locks is owed.
        let mut lists = held(&LISTED);
        for (key, was) in self.listed.drain(..) {
            match was {
                Some(models) => {
                    lists.insert(key, models);
                }
                None => {
                    lists.remove(key);
                }
            }
        }
        drop(lists);
        let mut tries = held(&LEFT_OUT);
        for (key, was) in self.left_out.drain(..) {
            match was {
                Some(asked) => {
                    tries.insert(key, asked);
                }
                None => {
                    tries.remove(key);
                }
            }
        }
    }
}

/// Whether the agent lists `value` among its models now, where a Thread of it said what it lists; None where none did.
pub(crate) fn is_listed(agent: &str, value: &str) -> Option<bool> {
    held(&LISTED).get(agent).map(|models| models.iter().any(|(own, _)| own == value))
}

/// Every model that the agent with this key listed the last time a Thread of it said (the value and the name, in the agent's order); none where no
/// Thread of it has said in this run. The first menu's tab for another agent reads it (`agent_tabs`): it is all the window knows of that agent's models.
pub(crate) fn listed(agent: &str) -> Vec<(String, String)> {
    held(&LISTED).get(agent).cloned().unwrap_or_default()
}

/// The name that the agent gave to the model `value` the last time it listed it: what a chip of the row says in place of an id.
pub(crate) fn title_of(agent: &str, value: &str) -> Option<String> {
    held(&LISTED).get(agent)?.iter().find(|(own, _)| own == value).map(|(_, name)| name.clone())
}

/// What a hidden question that was asked to be answered by `asked` came to: where the agent took the model, nothing is left out; where it did not
/// list it or would not switch to it, the model is the one that was left out, until a try that uses it.
pub(crate) fn outcome(agent: &'static str, asked: &str, used: &ModelUsed) {
    let mut left = held(&LEFT_OUT);
    match used {
        ModelUsed::NotListed | ModelUsed::Refused(_) => {
            left.insert(agent, asked.to_string());
        }
        ModelUsed::Asked | ModelUsed::Own => {
            left.remove(agent);
        }
    }
}

/// Whether the last try of the agent with this key was answered by its own model instead of `asked`.
fn left_out(agent: &str, asked: &str) -> bool {
    held(&LEFT_OUT).get(agent).is_some_and(|left| left == asked)
}

/// What the row says under its choices when the model that is set for the agent `name` is not used: it is not among what the agent lists now,
/// or the last try could not use it. None where nothing is known against it, which is also where nothing was seen.
pub(crate) fn not_used_words(agent: &str, name: &str, set: &str) -> Option<String> {
    (is_listed(agent, set) == Some(false) || left_out(agent, set)).then(|| format!("{name} does not list {set} now, so the model it starts with writes them."))
}

/// What a chip says for the model `value` of the agent with this key: the name that the agent gave it where a Thread of it said, else the value,
/// cut whole at `CHIP_CHARS`.
pub(crate) fn chip_words(agent: &str, value: &str) -> String {
    let words = title_of(agent, value).unwrap_or_else(|| value.to_string());
    if words.chars().count() <= CHIP_CHARS {
        return words;
    }
    format!("{}\u{2026}", crate::graphemes::head(&words, CHIP_CHARS - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(values: &[&str]) -> Vec<(String, String)> {
        values.iter().map(|value| (value.to_string(), value.to_uppercase())).collect()
    }

    #[test]
    fn nothing_is_claimed_about_a_list_that_was_not_seen_or_that_said_nothing() {
        assert_eq!(is_listed("small-jobs-test-none", "haiku"), None);
        seen("small-jobs-test-none", Vec::new());
        assert_eq!(is_listed("small-jobs-test-none", "haiku"), None, "an empty list is no list");
        assert_eq!(not_used_words("small-jobs-test-none", "Claude Code", "haiku"), None);
    }

    #[test]
    fn a_model_the_seen_list_lacks_is_said_to_be_unused_and_one_it_has_is_not() {
        seen("small-jobs-test-list", listing(&["sonnet", "haiku"]));
        assert_eq!(is_listed("small-jobs-test-list", "haiku"), Some(true));
        assert_eq!(is_listed("small-jobs-test-list", "opus"), Some(false));
        assert_eq!(not_used_words("small-jobs-test-list", "Claude Code", "haiku"), None);
        let words = not_used_words("small-jobs-test-list", "Claude Code", "opus").expect("opus is not listed");
        assert_eq!(words, "Claude Code does not list opus now, so the model it starts with writes them.");
    }

    #[test]
    fn a_later_list_replaces_an_earlier_one() {
        seen("small-jobs-test-replace", listing(&["a", "b"]));
        seen("small-jobs-test-replace", listing(&["b", "c"]));
        assert_eq!(is_listed("small-jobs-test-replace", "a"), Some(false));
        assert_eq!(is_listed("small-jobs-test-replace", "c"), Some(true));
    }

    #[test]
    fn a_try_that_left_the_model_out_is_remembered_until_one_that_used_it() {
        assert_eq!(not_used_words("small-jobs-test-try", "Codex", "mini"), None);
        outcome("small-jobs-test-try", "mini", &ModelUsed::NotListed);
        assert!(not_used_words("small-jobs-test-try", "Codex", "mini").is_some());
        // The word is about the model that was left out: another one is not told against.
        assert_eq!(not_used_words("small-jobs-test-try", "Codex", "nano"), None);
        outcome("small-jobs-test-try", "mini", &ModelUsed::Refused("no".to_string()));
        assert!(not_used_words("small-jobs-test-try", "Codex", "mini").is_some());
        outcome("small-jobs-test-try", "mini", &ModelUsed::Asked);
        assert_eq!(not_used_words("small-jobs-test-try", "Codex", "mini"), None);
    }

    /// b886: the name that Claude Code gives its default model fits a chip, so the chip says it as the agent does, not as `Default`; before a Thread of the agent
    /// has said its names, the chip says the id as it is.
    #[test]
    fn a_chip_keeps_the_agents_own_name_for_its_default_model_where_it_fits() {
        seen("small-jobs-test-default", vec![("default".to_string(), "Default (recommended)".to_string())]);
        assert_eq!(chip_words("small-jobs-test-default", "default"), "Default (recommended)");
        assert_eq!(chip_words("small-jobs-test-default-unseen", "default"), "default");
    }

    #[test]
    fn a_chip_says_the_name_that_the_agent_gave_and_cuts_a_long_one_whole() {
        seen("small-jobs-test-chip", vec![("claude-haiku-4-5-20251001".to_string(), "Haiku 4.5".to_string())]);
        assert_eq!(chip_words("small-jobs-test-chip", "claude-haiku-4-5-20251001"), "Haiku 4.5");
        assert_eq!(chip_words("small-jobs-test-chip", "gone"), "gone", "an id that no list has is said as it is");
        let long = "a-model-with-a-very-long-identifier-that-goes-on";
        let said = chip_words("small-jobs-test-chip", long);
        assert_eq!(said.chars().count(), CHIP_CHARS);
        assert!(said.ends_with('\u{2026}'));
        // A cluster is never cut in the middle.
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}".repeat(CHIP_CHARS);
        let said = chip_words("small-jobs-test-chip", &family);
        assert!(said.trim_end_matches('\u{2026}').chars().count() < CHIP_CHARS);
        assert!(said.ends_with('\u{2026}'));
        assert!(said.trim_end_matches('\u{2026}').chars().count().is_multiple_of(5), "whole families only: {said}");
    }
}
