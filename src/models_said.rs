//! The models that an agent said it has in a Thread of THIS Computer, kept for the one question that has no other answer: whether work that names a model fits here (`dispatch::real::fit_here`).
//! A Computer that is asked that starts nothing and reads nothing from the agent (a read of its models starts it), so the only models it can name are the ones that a Thread of its own heard from the
//! agent, and only while they are recent, and only for what they were heard for.
//!
//! What a list is kept for is the agent and the account that its process runs on (the name of the profile; none where it runs on the person's own login). A plan or a login can offer fewer models than
//! another, so a list is never given for an account that did not say it. It is no other list either: what a window keeps by the agent alone (`small_jobs`) says nothing of whose it was, what a read that no
//! Thread made gives (`models_probe`) is not what a Thread hears, and a Computer never lends what another one said.
//!
//! One small file for each agent and account, in the state folder, made again whenever a Thread says its list: the last word replaces the one before it, so a model that the agent stopped listing goes with it.
//! A list is given for `GOOD_FOR` after it was said, since a plan or a login can change under it and nothing here can see that; the files that are older than that are taken away by the next that is written.
//! Where no Thread has run lately there is no list, and no list is never a yes: `AgentFacts::models` is none, and `judge` holds back a start that names a model.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// How long after a Thread said its models they are still given, in seconds. A Thread that runs says them again with each session it makes, so a combination that is in use stays inside this.
pub(crate) const GOOD_FOR: i64 = 24 * 60 * 60;

/// The folder of the state folder that the lists are in.
const FOLDER: &str = "models_said";

/// What a Thread said, with what it was said for and when.
#[derive(Debug, Serialize, Deserialize)]
struct Said {
    /// The key of the agent's card.
    agent: String,
    /// The name of the account that the agent's process ran on; none: the person's own login.
    account: Option<String>,
    /// When it was said, in seconds since 1970.
    at: i64,
    /// The value of each model, as the agent lists them.
    models: Vec<String>,
}

/// The key of the card of the agent that `agent` names, whether it is the name of its program (`claude`, as a start names it) or the key of its card (as a Thread knows it). None for a program that
/// has no card: what it says of itself is kept for nobody.
fn key_of(agent: &str) -> Option<&'static str> {
    let card = crate::vendors::by_key(agent).or_else(|| crate::vendors::by_binary(agent))?;
    Some(card.spec().key)
}

/// A file's name is its own when it is made by `file_in`: sixteen digits of the checksum, and the ending.
fn is_a_list(name: &str) -> bool {
    name.strip_suffix(".json").is_some_and(|stem| stem.len() == 16 && stem.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

/// Where the list of `agent` (a card key) for `account` is kept under `home`.
fn file_in(home: &Path, agent: &str, account: Option<&str>) -> PathBuf {
    let word = format!("models-said:{agent}:{}", account.unwrap_or_default());
    home.join(FOLDER).join(format!("{:016x}.json", crate::scrollsave::checksum(word.as_bytes())))
}

/// Keeps `models` as what `agent` said of itself, on `account`, at `now`: the one before it is replaced. No models (the agent said none, or what it said could not be taken whole) takes the list away, for
/// a list that is not the agent's last word is not one to give. A list that cannot be written is the Thread's loss alone: the Computer then has none to say.
pub(crate) fn keep_in(home: &Path, agent: &str, account: Option<&str>, models: &[String], now: i64) {
    let Some(key) = key_of(agent) else { return };
    let file = file_in(home, key, account);
    if models.is_empty() {
        let _ = std::fs::remove_file(&file);
        return;
    }
    let said = Said { agent: key.to_string(), account: account.map(str::to_string), at: now, models: models.to_vec() };
    let Ok(bytes) = serde_json::to_vec(&said) else { return };
    if crate::atomic_file::write_quick(&file, &bytes, crate::atomic_file::PRIVATE).is_ok() {
        sweep(&file, now);
    }
}

/// Takes away the lists that are no longer given, except `kept`: those that are older than `GOOD_FOR`, and those that cannot be read.
fn sweep(kept: &Path, now: i64) {
    let Some(folder) = kept.parent() else { return };
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path == kept || !is_a_list(&entry.file_name().to_string_lossy()) {
            continue;
        }
        let given = std::fs::read(&path).ok().and_then(|bytes| serde_json::from_slice::<Said>(&bytes).ok()).is_some_and(|said| is_recent(said.at, now));
        if !given {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Whether a list that was said at `at` is still given at `now`. A list that was said after now is from a clock that was set back: it is not known to be recent.
fn is_recent(at: i64, now: i64) -> bool {
    now.checked_sub(at).is_some_and(|age| (0..=GOOD_FOR).contains(&age))
}

/// The models that a Thread of this Computer said `agent` offers on `account`, when that was lately; none for any other agent or account, for a list that is old, that cannot be read or that says no
/// model. `agent` is the name of its program or the key of its card.
pub(crate) fn offered_in(home: &Path, agent: &str, account: Option<&str>, now: i64) -> Option<Vec<String>> {
    let key = key_of(agent)?;
    let bytes = std::fs::read(file_in(home, key, account)).ok()?;
    let said: Said = serde_json::from_slice(&bytes).ok()?;
    (said.agent == key && said.account.as_deref() == account && is_recent(said.at, now) && !said.models.is_empty()).then_some(said.models)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn models(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    fn home(name: &str) -> PathBuf {
        crate::testkit::scratch::fresh(&format!("models-said-{name}"))
    }

    #[test]
    fn a_list_is_given_for_the_agent_and_the_account_that_said_it_and_for_no_other() {
        let home = home("keys");
        keep_in(&home, "claude", Some("work"), &models(&["opus", "sonnet"]), NOW);
        assert_eq!(offered_in(&home, "claude", Some("work"), NOW), Some(models(&["opus", "sonnet"])));
        assert_eq!(offered_in(&home, "claude", Some("home"), NOW), None, "another account is another sign-in");
        assert_eq!(offered_in(&home, "claude", None, NOW), None, "and the person's own login is not an account of the store");
        assert_eq!(offered_in(&home, "codex", Some("work"), NOW), None, "another agent never says it");
        keep_in(&home, "claude", None, &models(&["haiku"]), NOW);
        assert_eq!(offered_in(&home, "claude", None, NOW), Some(models(&["haiku"])), "the own login keeps a list of its own");
        assert_eq!(offered_in(&home, "claude", Some("work"), NOW), Some(models(&["opus", "sonnet"])), "and does not take the account's");
    }

    #[test]
    fn the_agent_is_the_same_by_the_name_of_its_program_and_by_the_key_of_its_card() {
        let home = home("names");
        keep_in(&home, "claude", None, &models(&["opus"]), NOW);
        for name in ["claude", "claude.exe", "/usr/local/bin/claude"] {
            assert_eq!(offered_in(&home, name, None, NOW), Some(models(&["opus"])), "{name}");
        }
        keep_in(&home, "no-such-agent", None, &models(&["x"]), NOW);
        assert_eq!(offered_in(&home, "no-such-agent", None, NOW), None, "an agent with no card is kept for nobody");
        assert_eq!(std::fs::read_dir(home.join(FOLDER)).unwrap().count(), 1, "and nothing is written for it");
    }

    #[test]
    fn the_last_word_replaces_the_one_before_and_no_models_take_the_list_away() {
        let home = home("replace");
        keep_in(&home, "claude", Some("work"), &models(&["opus", "sonnet"]), NOW);
        keep_in(&home, "claude", Some("work"), &models(&["sonnet"]), NOW + 60);
        assert_eq!(offered_in(&home, "claude", Some("work"), NOW + 60), Some(models(&["sonnet"])), "a model that the agent stopped listing is gone");
        keep_in(&home, "claude", Some("work"), &[], NOW + 120);
        assert_eq!(offered_in(&home, "claude", Some("work"), NOW + 120), None, "an agent that lists none says none");
    }

    #[test]
    fn a_list_that_is_old_or_from_a_clock_set_back_is_not_given_and_the_next_write_takes_it_away() {
        let home = home("old");
        keep_in(&home, "claude", Some("work"), &models(&["opus"]), NOW);
        assert_eq!(offered_in(&home, "claude", Some("work"), NOW + GOOD_FOR), Some(models(&["opus"])), "up to the last second of its time");
        assert_eq!(offered_in(&home, "claude", Some("work"), NOW + GOOD_FOR + 1), None);
        assert_eq!(offered_in(&home, "claude", Some("work"), NOW - 1), None, "a list from after now is from a clock that was set back");
        let folder = home.join(FOLDER);
        let count = || std::fs::read_dir(&folder).unwrap().count();
        keep_in(&home, "codex", None, &models(&["gpt"]), NOW + GOOD_FOR + 1);
        assert_eq!(count(), 1, "the list that is older than its time went with the next write");
        assert_eq!(offered_in(&home, "codex", None, NOW + GOOD_FOR + 1), Some(models(&["gpt"])));
    }

    #[test]
    fn a_file_that_cannot_be_read_gives_nothing_and_is_taken_away_by_the_next_write() {
        let home = home("broken");
        keep_in(&home, "claude", Some("work"), &models(&["opus"]), NOW);
        let folder = home.join(FOLDER);
        let file = std::fs::read_dir(&folder).unwrap().flatten().next().unwrap().path();
        std::fs::write(&file, b"{ not a list").unwrap();
        assert_eq!(offered_in(&home, "claude", Some("work"), NOW), None);
        std::fs::write(folder.join("notes.txt"), b"not ours").unwrap();
        keep_in(&home, "codex", None, &models(&["gpt"]), NOW);
        assert!(!file.exists(), "the broken list is gone");
        assert!(folder.join("notes.txt").exists(), "what is not a list is left alone");
    }

    #[test]
    fn a_list_that_names_another_agent_or_account_than_its_file_is_not_given() {
        let home = home("mismatch");
        keep_in(&home, "claude", Some("work"), &models(&["opus"]), NOW);
        // A file of the account `work` that says it is of the account `home`: the same checksum is not enough.
        let file = file_in(&home, "claude", Some("work"));
        let said = Said { agent: "claude".to_string(), account: Some("home".to_string()), at: NOW, models: models(&["opus"]) };
        std::fs::write(&file, serde_json::to_vec(&said).unwrap()).unwrap();
        assert_eq!(offered_in(&home, "claude", Some("work"), NOW), None);
    }
}
