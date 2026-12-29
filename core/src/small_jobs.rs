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
//!
//! The last list of each agent is also kept on disk (`KEPT_FILE`, written whole through `atomic_file`) for the one place that wants it in the run after: the first menu's
//! tab of ANOTHER agent (`agent_tabs`), which lists what that agent listed when a Thread of it last said, with when (`kept_ago`), where this run has seen none. The Settings
//! row's claim ("the agent does not list it now") still reads only what THIS run saw (`is_listed`), so a list from an earlier run never says a model is gone.
//!
//! What an agent last said of how much it thinks (the levels of effort, for the foot of that agent's tab: `foot`) is kept in the same file, in the same record as its models.
//!
//! A list can also come from a READ with no Thread (`models_probe`, build322: the first menu's tab of an agent that no Thread of this window ran). `read` keeps it in memory for the
//! run and on disk in the same file as a Thread's list, with the time of the read; `listed` gives a Thread's list first, a read's second and the disk's last, and `age_of` says how
//! old the list that the tab would show is, so that a list that is a week old is shown at once and asked again. A read says that a model IS listed (`is_listed` is `Some(true)`, which
//! is what lets the model go along with a switch of the agent) and never that one is not: a command's list and a Thread's list are not always one list.
//!
//! A read that makes a session in the agent's own history (`ModelList::OneShotOnce`, dsh) leaves one more thing: a NOTE, in a file beside the lists (`PROBED_FILE`, `probe_noted`), that it was made
//! for this agent in this home. It is why the read is not made a second time where the first gave no list: each one costs the person a session in the agent's own history.

use crate::acp::ModelUsed;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

mod foot;
pub use foot::{heard, levels_in, levels_of};
// The level that a person picked last for each agent, which its next Thread starts at: only a window picks and asks for it.
mod picked;
#[allow(unused_imports)]
pub use picked::{asked_of_a_new_thread, level_picked};

/// The longest a model's name is shown on a chip of the row, in characters (`graphemes::head` cuts it whole).
pub const CHIP_CHARS: usize = 28;

/// The value and the name of each model that an agent listed the last time a Thread of it said, by the agent's card key.
static LISTED: Mutex<BTreeMap<&'static str, Vec<(String, String)>>> = Mutex::new(BTreeMap::new());

/// The value and the name of each model that a READ of the agent gave in this run (`models_probe`), by the agent's card key: the second place a list comes from, after what a Thread
/// said. It is for the first menu's tab of an agent that no Thread ran, and it never says that a model is gone (`is_listed`).
static READ: Mutex<BTreeMap<&'static str, Vec<(String, String)>>> = Mutex::new(BTreeMap::new());

/// The model that was asked for and was not used, the last time that happened to an agent (by its card key); an agent whose last try used the
/// model it was asked for has none.
static LEFT_OUT: Mutex<BTreeMap<&'static str, String>> = Mutex::new(BTreeMap::new());

/// The file in Cursio's folder that keeps the last list of each agent between runs. It holds only what a Thread of the agent said and is made again by the next one, so a file that
/// cannot be read is replaced without a copy of it (`atomic_file::set_aside` is for what a person could not get again).
const KEPT_FILE: &str = "agent_models_seen.json";

/// The file beside `KEPT_FILE` that says for which agents the read that makes a session was made in this home (`models_probe`, `ModelList::OneShotOnce`): the key of each card and the time of
/// the read, in seconds since 1970. It is a note and not a list, and it is kept apart from the lists because a list is made again by the next Thread of the agent and this is not: it is the one
/// thing that stops a second read, which would leave a second session in the person's own history with the agent, where the first read gave no list or the list was lost.
const PROBED_FILE: &str = "agent_models_probed.json";

/// The list of one agent on disk, and when it was seen (seconds since 1970).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct OnDisk {
    at: u64,
    models: Vec<(String, String)>,
    /// What the agent last said of its levels of effort (`foot`), kept with its models: left out of the file where nothing was said, as a file of an earlier version has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    foot: Option<foot::Foot>,
}

/// The agents' lists on disk, by the key of each card, as they were read from `path` last (a test points `path` at a folder of its own, so the lists are read again then).
static DISK: Mutex<Option<(PathBuf, BTreeMap<String, OnDisk>)>> = Mutex::new(None);

#[cfg(any(test, test_support))]
thread_local! {
    /// The folder that a test keeps the lists in: none, which is where a test starts, keeps none (the window tests tell the store a stand-in's list, and none of them may leave one
    /// for the next test to read).
    static KEEP_IN: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Where the file `name` of the lists is kept: Cursio's folder. A test build keeps none unless the test named a folder (`keep_in`).
fn kept_beside(name: &str) -> Option<PathBuf> {
    #[cfg(any(test, test_support))]
    {
        KEEP_IN.with(|dir| dir.borrow().as_ref().map(|dir| dir.join(name)))
    }
    #[cfg(not(any(test, test_support)))]
    {
        Some(crate::config::data_dir().join(name))
    }
}

/// Where the lists are kept.
fn kept_file() -> Option<PathBuf> {
    kept_beside(KEPT_FILE)
}

/// What the file at `path` holds, as it was read last or read now; nothing where there is no file or it says nothing that can be read.
fn on_disk(path: &Path) -> BTreeMap<String, OnDisk> {
    on_disk_with(path, BTreeMap::clone)
}

/// What the file at `path` holds, looked at where it is kept and not copied: the first menu asks for the levels of every other agent at each draw of a Thread, which is a look at one entry.
fn on_disk_with<T>(path: &Path, look: impl FnOnce(&BTreeMap<String, OnDisk>) -> T) -> T {
    let mut held = held(&DISK);
    if !held.as_ref().is_some_and(|(was, _)| was == path) {
        let lists: BTreeMap<String, OnDisk> = std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        *held = Some((path.to_path_buf(), lists));
    }
    match held.as_ref() {
        Some((_, lists)) => look(lists),
        None => look(&BTreeMap::new()),
    }
}

/// The seconds since 1970 now; none where the clock is before it.
fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// Puts the list of `agent` on disk with the time `at`, unless the disk has this very list already (a Thread says its list at every draw: only a change is written).
fn keep(agent: &str, models: &[(String, String)], at: u64) {
    let Some(path) = kept_file() else { return };
    let lists = on_disk(&path);
    if lists.get(agent).is_some_and(|kept| kept.models == models) {
        return;
    }
    write_list(&path, lists, agent, models, at);
}

/// Puts the list of `agent` into `lists` with the time `at` and the whole of them on disk at `path`, whether or not the disk had this very list.
fn write_list(path: &Path, mut lists: BTreeMap<String, OnDisk>, agent: &str, models: &[(String, String)], at: u64) {
    // What the agent said of its levels stays with it: a list that is made again is no reason to forget them.
    let foot = lists.get(agent).and_then(|kept| kept.foot.clone());
    lists.insert(agent.to_string(), OnDisk { at, models: models.to_vec(), foot });
    write_all(path, lists);
}

/// Puts the whole of `lists` on disk at `path`, and takes it for what the disk holds now.
fn write_all(path: &Path, lists: BTreeMap<String, OnDisk>) {
    let Ok(bytes) = serde_json::to_vec(&lists) else { return };
    // The window's own thread asks, so the write does not wait for the disk: what is lost to a power cut is a list that the next Thread of the agent says again.
    if crate::atomic_file::write_quick(path, &bytes, crate::atomic_file::PRIVATE).is_ok() {
        *held(&DISK) = Some((path.to_path_buf(), lists));
    }
}

/// A lock that a panic in another test does not make unusable: what is kept here is only words.
fn held<T>(slot: &Mutex<T>) -> MutexGuard<'_, T> {
    slot.lock().unwrap_or_else(|gone| gone.into_inner())
}

/// A Thread of the agent with this key listed `models` (each as its value and its name). A list with nothing in it says nothing: an agent that
/// lists no model has not taken any off, so no claim is made from it. The same list again is not written again.
pub fn seen(agent: &'static str, models: Vec<(String, String)>) {
    if models.is_empty() {
        return;
    }
    let mut listed = held(&LISTED);
    if listed.get(agent) != Some(&models) {
        keep(agent, &models, now_secs());
        listed.insert(agent, models);
    }
}

/// A read of the agent with this key, with no Thread of it (`models_probe`), listed `models`. A list with nothing in it says nothing. The list is kept for this run's tab and on disk
/// for the next, as a Thread's is, with the time of THIS read even where the disk had the very same list: the tab asks again for a list that is a week old, and a read that found the
/// same models must move that date, which `seen` (it writes only a change) does not.
pub fn read(agent: &'static str, models: Vec<(String, String)>) {
    if models.is_empty() {
        return;
    }
    if let Some(path) = kept_file() {
        let lists = on_disk(&path);
        write_list(&path, lists, agent, &models, now_secs());
    }
    held(&READ).insert(agent, models);
}

/// What was seen of the agent with this key is let go, so that a test starts from an agent no Thread of which has said what it lists (the lists are
/// the process's, and another test's Thread may have told one).
#[cfg(any(test, test_support))]
pub fn forget(agent: &str) {
    held(&LISTED).remove(agent);
    held(&READ).remove(agent);
    held(&LEFT_OUT).remove(agent);
    foot::forget(agent);
}

/// The words of one model list, as `seen` is given them: `(value, label)`.
#[cfg(any(test, test_support))]
type List = Vec<(String, String)>;

/// What the store held for the agents of the product at one moment, given back when this is dropped.
///
/// The lists are the process's, and about seventy window tests of the Thread tell the store one: opening the model chip or its menu is all it takes (`ChatView::model_list_seen`), and the
/// list is a stand-in's (`model-a, model-b`, `opus, sonnet, haiku`, `a, b, c`). So the window test that ran next, whatever its file, found the list of Claude's models that the last of them left
/// and, with a small-job model set, a Settings row that said "not used now" about a model that list lacks. No one test is the one that leaves it, so none is made to fail: the window lock
/// (`probe::lock_window`) holds one of these for each window test and gives the store back as the test found it, also when the test fails. Only the keys of the agents' own cards are put back; the
/// tests of this file keep their own (`small-jobs-test-*`) while a window test runs.
#[cfg(any(test, test_support))]
pub struct Kept {
    listed: Vec<(&'static str, Option<List>)>,
    read: Vec<(&'static str, Option<List>)>,
    left_out: Vec<(&'static str, Option<String>)>,
    heard: Vec<(&'static str, Option<Option<crate::chat::Setting>>)>,
}

#[cfg(any(test, test_support))]
impl Kept {
    /// What the store holds now for each agent of the product.
    pub fn take() -> Kept {
        let keys: Vec<&'static str> = crate::vendors::all().iter().map(|vendor| vendor.spec().key).collect();
        let listed = {
            let lists = held(&LISTED);
            keys.iter().map(|&key| (key, lists.get(key).cloned())).collect()
        };
        let read = {
            let lists = held(&READ);
            keys.iter().map(|&key| (key, lists.get(key).cloned())).collect()
        };
        let left_out = {
            let tries = held(&LEFT_OUT);
            keys.iter().map(|&key| (key, tries.get(key).cloned())).collect()
        };
        let heard = {
            let said = held(&foot::HEARD);
            keys.iter().map(|&key| (key, said.get(key).cloned())).collect()
        };
        Kept { listed, read, left_out, heard }
    }
}

#[cfg(any(test, test_support))]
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
        let mut reads = held(&READ);
        for (key, was) in self.read.drain(..) {
            match was {
                Some(models) => {
                    reads.insert(key, models);
                }
                None => {
                    reads.remove(key);
                }
            }
        }
        drop(reads);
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
        drop(tries);
        let mut said = held(&foot::HEARD);
        for (key, was) in self.heard.drain(..) {
            match was {
                Some(levels) => {
                    said.insert(key, levels);
                }
                None => {
                    said.remove(key);
                }
            }
        }
    }
}

/// Whether the agent lists `value` among its models now, where a Thread of it said what it lists; None where none did. A READ of this run (`read`) gives only the one answer that it
/// can: Some(true) for a model it listed, and None for any other (a command's list is not always a Thread's), so that a model a read listed goes along with a switch of the agent
/// (`agent_tabs::carries`) and Settings never says "does not list it now" of a list that no Thread said.
pub fn is_listed(agent: &str, value: &str) -> Option<bool> {
    if let Some(models) = held(&LISTED).get(agent) {
        return Some(models.iter().any(|(own, _)| own == value));
    }
    held(&READ).get(agent).filter(|models| models.iter().any(|(own, _)| own == value)).map(|_| true)
}

/// Every model that the agent with this key listed the last time a Thread of it said (the value and the name, in the agent's order): in this run, else what a read of this run gave,
/// else what a Thread or a read left from an earlier run (kept on disk); none where nothing ever said. The first menu's tab for another agent reads it (`agent_tabs`): it is all the
/// window knows of that agent's models.
pub fn listed(agent: &str) -> Vec<(String, String)> {
    if let Some(models) = held(&LISTED).get(agent) {
        return models.clone();
    }
    if let Some(models) = held(&READ).get(agent) {
        return models.clone();
    }
    kept_file().and_then(|path| on_disk(&path).remove(agent)).map(|kept| kept.models).unwrap_or_default()
}

/// How long before `now` the list that `listed` gives for this agent was seen, in words (`3d ago`), where it is a list of an earlier run; none where a Thread of this run said it
/// or a read of this run gave it (it is as fresh as the run) and where none ever did.
pub fn kept_ago(agent: &str, now: SystemTime) -> Option<String> {
    if held(&LISTED).contains_key(agent) || held(&READ).contains_key(agent) {
        return None;
    }
    // A record that holds only what the agent said of its levels (`foot`) is no list.
    let kept = on_disk(&kept_file()?).remove(agent).filter(|kept| !kept.models.is_empty())?;
    // `at` is a number of a file that a person may have edited: one that no clock holds is 1970 here, and no panic (`asked::time_of`).
    Some(crate::elapsed::ago_at(now, crate::asked::time_of(kept.at)))
}

/// How old the list that `listed` gives for this agent is at `now`: none where there is none, no time at all where a Thread of this run said it or a read of this run gave it, and
/// the time since it was seen where it is one of an earlier run (`age_since`). A list that is a week old is shown by the tab at once and asked again (`models_probe::STALE_AFTER`).
pub fn age_of(agent: &str, now: SystemTime) -> Option<Duration> {
    if held(&LISTED).contains_key(agent) || held(&READ).contains_key(agent) {
        return Some(Duration::ZERO);
    }
    let kept = on_disk(&kept_file()?).remove(agent).filter(|kept| !kept.models.is_empty())?;
    Some(age_since(now, crate::asked::time_of(kept.at)))
}

/// How old a list that was seen at `seen` is at `now`. A time that is ahead of `now` by more than two clocks differ (`sessions::SKEW`: a clock that was put back, a file that came from a
/// computer that runs ahead) says nothing of how old the list is, and a list that stood as new for that reason would not be asked again until the clock passed it: it is as old as a week,
/// so that it is asked once more, and that read gives it the time of now.
fn age_since(now: SystemTime, seen: SystemTime) -> Duration {
    match now.duration_since(seen) {
        Ok(age) => age,
        Err(ahead) if ahead.duration() <= crate::sessions::SKEW => Duration::ZERO,
        Err(_) => crate::models_probe::STALE_AFTER,
    }
}

/// The agents whose read that makes a session was made, as the note at `path` holds them (the key of each card, and when); none where there is no note or it says nothing that can be read.
fn probes(path: &Path) -> BTreeMap<String, u64> {
    std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// Whether the read that makes a session (`ModelList::OneShotOnce`) was made for the agent with this key in this home, in this run or in an earlier one. The note is read from the disk at each
/// question, which is put once for a tab that is lit; a test that names a folder (`keep_in`) finds it there as an earlier run left it.
pub fn probe_made(agent: &str) -> bool {
    kept_beside(PROBED_FILE).is_some_and(|path| probes(&path).contains_key(agent))
}

/// Notes that the read that makes a session was made for the agent with this key, now, so that no later run makes another: each one leaves a session in the person's own history with the
/// agent, and the person took that cost once (`models_probe::ask`). It is written whole and on the disk (`atomic_file::write`: a power cut must not take the note away and let the next run make
/// a second session) from the read's own thread, so the wait is nobody's frame. A note that cannot be written (a full or read-only disk) is lost, and the next run asks again.
pub fn probe_noted(agent: &str) {
    let Some(path) = kept_beside(PROBED_FILE) else { return };
    let mut made = probes(&path);
    made.insert(agent.to_string(), now_secs());
    let Ok(bytes) = serde_json::to_vec(&made) else { return };
    let _ = crate::atomic_file::write(&path, &bytes, crate::atomic_file::PRIVATE);
}

/// A test keeps the lists in `dir` until the returned guard is dropped, and finds them there as an earlier run would have left them.
#[cfg(any(test, test_support))]
pub struct KeepIn {
    was: Option<PathBuf>,
}

#[cfg(any(test, test_support))]
pub fn keep_in(dir: &Path) -> KeepIn {
    *held(&DISK) = None;
    KeepIn { was: KEEP_IN.with(|keep| keep.replace(Some(dir.to_path_buf()))) }
}

#[cfg(any(test, test_support))]
impl Drop for KeepIn {
    fn drop(&mut self) {
        *held(&DISK) = None;
        KEEP_IN.with(|keep| *keep.borrow_mut() = self.was.take());
    }
}

/// What the disk keeps for the agent with this key, for a test: the models and when they were seen.
#[cfg(any(test, test_support))]
pub fn kept_on_disk(agent: &str) -> Option<(Vec<(String, String)>, u64)> {
    let kept = on_disk(&kept_file()?).remove(agent)?;
    Some((kept.models, kept.at))
}

/// A list of an earlier run, as the disk holds it, written for a test: the models and the seconds since 1970 when they were seen.
#[cfg(any(test, test_support))]
pub fn keep_for_test(agent: &str, models: &[(String, String)], at: u64) {
    keep(agent, models, at);
}

/// The name that the agent gave to the model `value` the last time it listed it: what a chip of the row says in place of an id.
pub fn title_of(agent: &str, value: &str) -> Option<String> {
    held(&LISTED).get(agent)?.iter().find(|(own, _)| own == value).map(|(_, name)| name.clone())
}

/// What a hidden question that was asked to be answered by `asked` came to: where the agent took the model, nothing is left out; where it did not
/// list it or would not switch to it, the model is the one that was left out, until a try that uses it.
pub fn outcome(agent: &'static str, asked: &str, used: &ModelUsed) {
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
pub fn not_used_words(agent: &str, name: &str, set: &str) -> Option<String> {
    (is_listed(agent, set) == Some(false) || left_out(agent, set)).then(|| tr_f!("{name} does not list {set} now, so the model it starts with writes them.", name = name, set = set))
}

/// What a chip says for the model `value` of the agent with this key: the name that the agent gave it where a Thread of it said, else the value,
/// cut at `CHIP_CHARS` in its middle between whole clusters, as the chip over a Thread's field cuts a name (`chat_options::chip_name`): the models of one provider share the start of
/// their ids (`llm-platform/tensorzero::function_name::`) and the end is what tells one from another, so a cut at the end would give every one of them the same chip.
pub fn chip_words(agent: &str, value: &str) -> String {
    let words = title_of(agent, value).unwrap_or_else(|| value.to_string());
    crate::graphemes::middle(&words, CHIP_CHARS)
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod foot_tests;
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

    /// A list that a Thread says is kept on disk for the run after (the owner's A870: the tab of another agent in the first menu shows what that agent listed when a Thread of it
    /// last said, dated), only a changed list is written, and a list of this run is as new as the run and carries no date.
    #[test]
    fn a_list_is_kept_on_disk_for_the_next_run_and_a_list_of_this_run_wins_and_has_no_date() {
        let dir = crate::testkit::scratch::dir("small-jobs-kept");
        let _disk = keep_in(&dir);
        assert!(listed("small-jobs-kept-run").is_empty(), "nothing seen and nothing on disk is nothing");
        assert_eq!(kept_ago("small-jobs-kept-run", SystemTime::now()), None);
        seen("small-jobs-kept-run", listing(&["x", "y"]));
        let (models, at) = kept_on_disk("small-jobs-kept-run").expect("the list a Thread said is on disk");
        assert_eq!(models, listing(&["x", "y"]));
        keep("small-jobs-kept-run", &listing(&["x", "y"]), at + 100);
        assert_eq!(kept_on_disk("small-jobs-kept-run").map(|(_, at)| at), Some(at), "the same list is not written again, so its time is the first one");
        keep("small-jobs-kept-run", &listing(&["z"]), at + 200);
        assert_eq!(kept_on_disk("small-jobs-kept-run"), Some((listing(&["z"]), at + 200)), "a changed list is");
        assert_eq!(kept_ago("small-jobs-kept-run", SystemTime::now()), None, "a list of this run carries no date");
        // A list that an earlier run left: the models, and how long before now they were seen.
        let then = 1_700_000_000;
        keep_for_test("small-jobs-kept-before", &listing(&["a", "b"]), then);
        assert_eq!(listed("small-jobs-kept-before"), listing(&["a", "b"]));
        let three_days_on = UNIX_EPOCH + std::time::Duration::from_secs(then + 3 * 86_400 + 30);
        assert_eq!(kept_ago("small-jobs-kept-before", three_days_on).as_deref(), Some("3d ago"));
        // The file is read again by the next run: it holds both agents, whole.
        *held(&DISK) = None;
        assert_eq!(listed("small-jobs-kept-before"), listing(&["a", "b"]), "read back from the file");
        assert_eq!(kept_on_disk("small-jobs-kept-run").map(|(models, _)| models), Some(listing(&["z"])));
    }

    /// build322: the tab of an agent that no Thread ran lists what a read gave (`models_probe`). The read's list is the run's (no date), it is kept on disk with the time of the read,
    /// it says that a model IS listed and never that one is not, and a Thread's own list, once it comes, wins and may say a model is gone.
    #[test]
    fn a_list_that_a_read_gave_is_the_tabs_list_with_no_date_and_never_says_a_model_is_gone() {
        let dir = crate::testkit::scratch::dir("small-jobs-read");
        let _disk = keep_in(&dir);
        assert!(listed("small-jobs-read-a").is_empty());
        assert_eq!(age_of("small-jobs-read-a", SystemTime::now()), None, "nothing read and nothing on disk is no age");
        read("small-jobs-read-a", Vec::new());
        assert!(listed("small-jobs-read-a").is_empty(), "a read that found nothing leaves nothing");
        assert_eq!(kept_on_disk("small-jobs-read-a"), None);
        read("small-jobs-read-a", listing(&["a", "b"]));
        assert_eq!(listed("small-jobs-read-a"), listing(&["a", "b"]));
        assert_eq!(is_listed("small-jobs-read-a", "a"), Some(true), "a model that a read listed goes along with a switch of the agent");
        assert_eq!(is_listed("small-jobs-read-a", "z"), None, "a read never says that a model is gone");
        assert_eq!(not_used_words("small-jobs-read-a", "Codex", "z"), None, "so Settings does not say it either");
        assert_eq!(kept_ago("small-jobs-read-a", SystemTime::now()), None, "a list of this run carries no date");
        assert_eq!(age_of("small-jobs-read-a", SystemTime::now()), Some(Duration::ZERO));
        let (models, at) = kept_on_disk("small-jobs-read-a").expect("the read is kept for the next run");
        assert_eq!(models, listing(&["a", "b"]));
        assert!(at + 10 >= now_secs() && at <= now_secs(), "with the time of the read: {at}");
        // A Thread's list is the first place once it is said, and it may say that a model is gone.
        seen("small-jobs-read-a", listing(&["b", "c"]));
        assert_eq!(listed("small-jobs-read-a"), listing(&["b", "c"]));
        assert_eq!(is_listed("small-jobs-read-a", "a"), Some(false));
        assert_eq!(is_listed("small-jobs-read-a", "c"), Some(true));
    }

    #[test]
    fn a_read_that_found_the_same_models_moves_the_date_that_a_thread_that_said_them_again_does_not() {
        let dir = crate::testkit::scratch::dir("small-jobs-read-date");
        let _disk = keep_in(&dir);
        let then = 1_700_000_000;
        keep_for_test("small-jobs-read-date", &listing(&["a"]), then);
        let week = Duration::from_secs(7 * 86_400);
        assert!(age_of("small-jobs-read-date", SystemTime::now()).is_some_and(|age| age > week), "a list of an earlier run is as old as it was seen");
        keep("small-jobs-read-date", &listing(&["a"]), then + 500);
        assert_eq!(kept_on_disk("small-jobs-read-date").map(|(_, at)| at), Some(then), "a Thread that says the same list again writes nothing");
        read("small-jobs-read-date", listing(&["a"]));
        assert!(kept_on_disk("small-jobs-read-date").is_some_and(|(models, at)| models == listing(&["a"]) && at > then + 1_000), "a read of the same models is dated now");
    }

    #[test]
    fn the_age_of_a_list_of_an_earlier_run_is_the_time_since_it_was_seen() {
        let dir = crate::testkit::scratch::dir("small-jobs-age");
        let _disk = keep_in(&dir);
        let then = 1_700_000_000;
        keep_for_test("small-jobs-age-kept", &listing(&["a"]), then);
        let on = UNIX_EPOCH + Duration::from_secs(then + 3 * 86_400 + 30);
        assert_eq!(age_of("small-jobs-age-kept", on), Some(Duration::from_secs(3 * 86_400 + 30)));
        assert_eq!(age_of("small-jobs-age-none", on), None);
        // A clock that is before the time it was seen has no age to go by. This said `Duration::ZERO` (a list that stood as new for ever) and now says a week, so that it is asked again.
        assert_eq!(age_of("small-jobs-age-kept", UNIX_EPOCH), Some(crate::models_probe::STALE_AFTER));
    }

    /// The time that a file kept is a number that nobody checked (a file that was edited by hand or damaged): `UNIX_EPOCH` plus that many seconds panics on Windows from about 9e11 (the
    /// clock there ends in the year 30828) and on every system for `u64::MAX`, and the tab of another agent in the first menu is drawn by it. Such a time is no time: the list is as old
    /// as 1970 (`asked::time_of`), which is asked again, and says so in words.
    #[test]
    fn a_time_that_no_clock_holds_in_the_file_of_the_lists_is_an_old_list_and_not_a_panic() {
        let dir = crate::testkit::scratch::dir("small-jobs-huge-time");
        let _disk = keep_in(&dir);
        let week = Duration::from_secs(7 * 86_400);
        for (agent, at) in [("small-jobs-huge-a", 1_000_000_000_000), ("small-jobs-huge-b", 900_000_000_000_000), ("small-jobs-huge-c", u64::MAX)] {
            keep_for_test(agent, &listing(&["a"]), at);
            assert!(kept_ago(agent, SystemTime::now()).is_some(), "{at}: a list of an earlier run is told how long ago it was seen");
            assert!(age_of(agent, SystemTime::now()).is_some_and(|age| age > week), "{at}: a list with no time that any clock holds is old, so it is asked again");
        }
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

    // Mended to the new fact: a long value was cut at its end (`a-model-with-a-very-long-ident...`), which gave the models of one provider the same chip; it is cut in its middle now.
    #[test]
    fn a_chip_says_the_name_that_the_agent_gave_and_cuts_a_long_one_whole() {
        seen("small-jobs-test-chip", vec![("claude-haiku-4-5-20251001".to_string(), "Haiku 4.5".to_string())]);
        assert_eq!(chip_words("small-jobs-test-chip", "claude-haiku-4-5-20251001"), "Haiku 4.5");
        assert_eq!(chip_words("small-jobs-test-chip", "gone"), "gone", "an id that no list has is said as it is");
        let long = "a-model-with-a-very-long-identifier-that-goes-on";
        let said = chip_words("small-jobs-test-chip", long);
        assert_eq!(said.chars().count(), CHIP_CHARS);
        assert!(said.starts_with("a-model-with") && said.ends_with("that-goes-on") && said.contains('\u{2026}'), "the start and the end stay: {said}");
        // A cluster is never cut in the middle.
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}".repeat(CHIP_CHARS);
        let said = chip_words("small-jobs-test-chip", &family);
        let (start, end) = said.split_once('\u{2026}').expect("a cut in the middle");
        assert!(said.chars().count() <= CHIP_CHARS);
        assert!(!start.is_empty() && !end.is_empty() && start.chars().count().is_multiple_of(5) && end.chars().count().is_multiple_of(5), "whole families only: {said}");
    }

    #[test]
    fn the_models_of_one_provider_that_share_a_long_start_have_chips_that_tell_them_apart() {
        let start = "llm-platform/tensorzero::function_name::";
        let lasts = ["frontier", "fast", "cheap"];
        let chips: Vec<String> = lasts.iter().map(|last| chip_words("small-jobs-test-share", &format!("{start}{last}"))).collect();
        for (chip, last) in chips.iter().zip(lasts) {
            assert!(chip.chars().count() <= CHIP_CHARS && chip.ends_with(last), "{chip}");
        }
        assert_eq!(chips.iter().collect::<std::collections::BTreeSet<_>>().len(), chips.len(), "no two of them are the same words: {chips:?}");
    }
}

#[cfg(test)]
mod age_since_tests;
#[cfg(test)]
mod far_time_tests;
