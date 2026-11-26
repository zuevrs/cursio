//! The budget of a Task (b1721): what the agents that work in its folder may cost before they are stopped, what the person added when it ran out, and what it has cost. The rules and
//! the file are here and need no window; `chat_ui/budget_guard.rs` is the part that stops the agent and asks.
//!
//! The budget is one number of the settings, in dollars, for every Task (`task_budget`; off when there is none). What a Task has cost is read from what the Threads recorded in its folder
//! (`thread_usage::cost_nanos_in`) and from the Thread's own figure: only an agent that says what its turns cost is counted, and the record keeps what the last 35 days cost.
//! When the person adds to the budget of ONE Task the amount is kept here, by the folder of the Task, and is counted on top of the number of the settings.

use crate::thread_usage;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const FILE_NAME: &str = "task-budgets.json";
/// The Tasks whose additions are kept; the ones added to longest ago go first.
const MOST_TASKS: usize = 64;
const NANOS_A_DOLLAR: u64 = 1_000_000_000;
const NANOS_A_CENT: u64 = 10_000_000;

/// The dollars that the stepper of the setting goes through, from the least.
pub const STEPS: [u32; 8] = [2, 5, 10, 20, 50, 100, 200, 500];

/// The step under `now`: none is off, and what is off stays off. A number that the file was given by hand and that is no step goes to the step under it.
pub fn lower(now: Option<u32>) -> Option<u32> {
    let now = now?;
    STEPS.iter().rev().copied().find(|step| *step < now)
}

/// The step over `now`: off goes to the least step, and the last step stays.
pub fn higher(now: Option<u32>) -> Option<u32> {
    match now {
        None => Some(STEPS[0]),
        Some(now) => Some(STEPS.iter().copied().find(|step| *step > now).unwrap_or(now)),
    }
}

/// What a Task may cost, in nanodollars: the budget and what the person added.
pub fn allowed(budget: u32, added: u32) -> u64 {
    u64::from(budget).saturating_add(u64::from(added)).saturating_mul(NANOS_A_DOLLAR)
}

/// Whether the Task has cost all that it may. A Task that has cost nothing is never over, whatever the budget: an agent that does not say what it costs is not stopped.
pub fn spent_up(budget: Option<u32>, added: u32, spent: u64) -> bool {
    budget.is_some_and(|budget| spent > 0 && spent >= allowed(budget, added))
}

/// The dollars that `Add` gives a Task that is over: whole budgets, as many as it takes for the Task to have room again, and never fewer than one.
pub fn to_add(budget: u32, added: u32, spent: u64) -> u32 {
    let budget = budget.max(1);
    let step = u64::from(budget) * NANOS_A_DOLLAR;
    let beyond = spent.saturating_sub(allowed(budget, added));
    u32::try_from(u64::from(budget).saturating_mul(beyond / step + 1)).unwrap_or(u32::MAX)
}

/// Whole dollars said short: `$10`, `$1,200`.
pub fn dollars_said(dollars: u32) -> String {
    let said = crate::pricing::cost_said(u64::from(dollars) * 100);
    said.strip_suffix(".00").map(str::to_string).unwrap_or(said)
}

/// What was spent, said as money: `$10.37`.
pub fn spent_said(nanos: u64) -> String {
    crate::pricing::cost_said(nanos / NANOS_A_CENT)
}

/// What a figure that a Thread says of its cost is in nanodollars. Only dollars are counted: a figure in another money is nothing, and so is one that is no number.
pub fn nanos_of(amount: f64, currency: &str) -> u64 {
    let money = currency.trim();
    if !(money.is_empty() || money.eq_ignore_ascii_case("usd")) || !amount.is_finite() || amount <= 0.0 {
        return 0;
    }
    (amount * NANOS_A_DOLLAR as f64).round() as u64
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Store {
    #[serde(default, deserialize_with = "thread_usage::rows_that_read")]
    tasks: Vec<Entry>,
}

/// What the person added to the budget of one Task, by the folder of the Task.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    #[serde(serialize_with = "crate::config::folder_as_text")]
    folder: PathBuf,
    added: u32,
    at: u64,
}

fn store_path(dir: &Path) -> PathBuf {
    dir.join(FILE_NAME)
}

fn load_in(dir: &Path) -> Store {
    std::fs::read_to_string(store_path(dir)).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

fn save_in(dir: &Path, store: &Store) {
    let Ok(bytes) = serde_json::to_vec(store) else { return };
    let _ = std::fs::create_dir_all(dir);
    let path = store_path(dir);
    crate::atomic_file::keep_what_cannot_be_read::<Store>(&path);
    // Written from the window's own thread, once for each press of `Add`.
    let _ = crate::atomic_file::write_quick(&path, &bytes, crate::atomic_file::PRIVATE);
}

/// What the person added to the budget of the Task at `folder`, in dollars, from the file in `dir`.
pub fn added_in(dir: &Path, folder: &Path) -> u32 {
    load_in(dir).tasks.iter().find(|entry| entry.folder == folder).map_or(0, |entry| entry.added)
}

/// `added_in` from where Thread usage is kept; none where no place is set.
pub fn added_for(folder: &Path) -> u32 {
    thread_usage::state_dir().map_or(0, |dir| added_in(&dir, folder))
}

/// Adds `by` dollars to the Task at `folder` in the file in `dir`, and says how much has been added to it in all.
pub fn add_in(dir: &Path, folder: &Path, by: u32, now: SystemTime) -> u32 {
    let mut store = load_in(dir);
    let at = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let total = match store.tasks.iter_mut().find(|entry| entry.folder == folder) {
        Some(entry) => {
            entry.added = entry.added.saturating_add(by);
            entry.at = at;
            entry.added
        }
        None => {
            store.tasks.push(Entry { folder: folder.to_path_buf(), added: by, at });
            by
        }
    };
    if store.tasks.len() > MOST_TASKS {
        store.tasks.sort_by_key(|entry| std::cmp::Reverse(entry.at));
        store.tasks.truncate(MOST_TASKS);
    }
    save_in(dir, &store);
    total
}

/// `add_in` into where Thread usage is kept; where no place is set the total is what was added before and `by`, in memory only.
pub fn add_for(folder: &Path, by: u32, before: u32, now: SystemTime) -> u32 {
    match thread_usage::state_dir() {
        Some(dir) => add_in(&dir, folder, by, now),
        None => before.saturating_add(by),
    }
}

#[cfg(test)]
mod tests;
