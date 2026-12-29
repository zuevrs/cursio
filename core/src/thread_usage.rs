//! What Threads used (`usage_update`), kept on disk under Cursio's data folder so the Used block of the Subscriptions page can read
//! agents whose session files are not on disk (Cursor Agent, OpenCode, Gemini CLI) or do not record token usage.

use crate::sessions::{ByModel, Product, Usage, Used, UsedTold};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const FILE_NAME: &str = "thread-usage.json";
const MAX_RECORDS: usize = 512;
const MAX_BASELINES: usize = 512;
const KEEP_WINDOW_SECS: u64 = 35 * 86_400;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Store {
    #[serde(default, deserialize_with = "rows_that_read")]
    records: Vec<Record>,
    #[serde(default, deserialize_with = "rows_that_read")]
    baselines: Vec<Baseline>,
}

/// A list read one row at a time. A row that this build cannot read (it names an agent that this build has no card for, as the file of a newer
/// build does, or a count that is no number) is left out and the rows around it are kept; one bad row used to empty the whole store, and the next
/// record then replaced the file. A value that is no list at all is still an error, so a file of another shape is set aside whole (`.bad`).
pub fn rows_that_read<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let rows = Vec::<Value>::deserialize(deserializer)?;
    Ok(rows.into_iter().filter_map(|row| serde_json::from_value(row).ok()).collect())
}

/// One session's accumulated Thread usage on one local calendar day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub product: Product,
    pub session: String,
    /// The folder of the Thread; a name that is no text is kept in its lossy form, for `serde` writes no path that is not UTF-8 and a store
    /// that cannot be written keeps nothing.
    #[serde(serialize_with = "crate::config::folder_as_text")]
    pub cwd: PathBuf,
    pub day: i64,
    pub at: u64,
    pub usage: Usage,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<ByModel>,
    #[serde(default)]
    pub cost_nanos: u64,
}

/// The last cumulative `(usage, cost_nanos)` reported by `usage_update` for a `(product, session)` pair, so a further
/// update in the same or a resumed session records only the positive delta.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Baseline {
    product: Product,
    session: String,
    at: u64,
    usage: Usage,
    #[serde(default)]
    cost_nanos: u64,
}

std::thread_local! {
    static TEST_USAGE_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Where Thread usage is stored: `config::data_dir()` in the app, and in `#[cfg(test)]` only the thread-local folder
/// that a test explicitly set (`None` by default so concurrent unit tests never touch a shared file).
pub fn state_dir() -> Option<PathBuf> {
    #[cfg(not(any(test, test_support)))]
    {
        Some(crate::config::data_dir())
    }
    #[cfg(any(test, test_support))]
    {
        TEST_USAGE_DIR.with(|slot| slot.borrow().clone())
    }
}

#[cfg(any(test, test_support))]
pub struct TestUsageDirGuard {
    prev: Option<PathBuf>,
    dir: PathBuf,
}

#[cfg(any(test, test_support))]
impl Drop for TestUsageDirGuard {
    fn drop(&mut self) {
        let prev = self.prev.take();
        TEST_USAGE_DIR.with(|slot| *slot.borrow_mut() = prev);
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[cfg(any(test, test_support))]
pub fn use_test_dir(label: &str) -> TestUsageDirGuard {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("cursio-test-thread-usage-{}-{label}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create isolated test thread usage dir");
    let prev = TEST_USAGE_DIR.with(|slot| slot.replace(Some(dir.clone())));
    TestUsageDirGuard { prev, dir }
}

fn store_path(dir: &Path) -> PathBuf {
    dir.join(FILE_NAME)
}

fn load_in(dir: &Path) -> Store {
    fs::read_to_string(store_path(dir))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_in(dir: &Path, store: &Store) {
    let Ok(bytes) = serde_json::to_vec(store) else {
        return;
    };
    let _ = fs::create_dir_all(dir);
    let path = store_path(dir);
    // A file that is not what a save writes (a crash cut it, or it is of another shape) would be replaced by a store that has only
    // what is recorded now: it is kept as `thread-usage.json.bad` first.
    crate::atomic_file::keep_what_cannot_be_read::<Store>(&path);
    // Whole or not at all, where a link at the path points, and on the disk before it takes its place (`atomic_file`, b38): what a power
    // cut would leave empty is the whole of what was used, and this is written in the process of a Thread's engine (`cursio acp`), never
    // a window's, at most once for each `usage_update` that changed what was used (an agent says it about once for each reply).
    let _ = crate::atomic_file::write(&path, &bytes, crate::atomic_file::PRIVATE);
}

/// Extracts cumulative token `Usage` and cost in nanodollars from a raw ACP `usage_update` (or TSP usage) value.
pub fn parse_usage_update(update: &Value) -> Option<(Usage, u64)> {
    let tsp = crate::tsp::UsageReport::of_value(update);
    let usage = if let Some(report) = &tsp
        && report.used_tokens() > 0
    {
        let input = report.input_tokens;
        let write = report.cache_write_tokens;
        let out = report.output_tokens;
        let cached = report.cache_read_tokens;
        // A count that fills the counter stops at the most it holds: a report that says more is no report that adds up, and a sum that does not
        // fit is a panic in a test build and a small number in a release one.
        let fresh = input.saturating_add(write);
        if fresh.saturating_add(out).saturating_add(cached) > 0 {
            // One count of what was written to the cache and no word of how long it is kept: priced as a write of five minutes, as omp's own is.
            Usage { fresh, out, cached, wrote_5m: write, ..Default::default() }
        } else {
            Usage { fresh: report.used_tokens(), out: 0, cached: 0, ..Default::default() }
        }
    } else {
        let used = update.get("used").and_then(Value::as_u64)?;
        Usage { fresh: used, out: 0, cached: 0, ..Default::default() }
    };
    let cost_usd = update
        .get("cost")
        .and_then(|cost| cost.get("amount").and_then(Value::as_f64).or_else(|| cost.as_f64()))
        .or_else(|| tsp.as_ref().and_then(|u| u.cost_usd))
        .filter(|amount| amount.is_finite() && *amount > 0.0);
    let cost_nanos = cost_usd.map(|amount| (amount * 1_000_000_000.0).round() as u64).unwrap_or(0);
    Some((usage, cost_nanos))
}

/// Records the positive delta of a cumulative `usage_update` in `state_dir()` when one is configured.
pub fn record_update(
    product: Product,
    session: &str,
    cwd: &Path,
    model: Option<&str>,
    update: &Value,
    prev: &mut Option<(Usage, u64)>,
    now: SystemTime,
) {
    let Some((cur_usage, cur_cost)) = parse_usage_update(update) else {
        return;
    };
    let Some(dir) = state_dir() else {
        *prev = Some((cur_usage, cur_cost));
        return;
    };
    record_in(&dir, product, session, cwd, model, cur_usage, cur_cost, prev, now);
}

/// Records the positive delta between `cur_usage`/`cur_cost` and the session's previous cumulative baseline in `dir`.
#[allow(clippy::too_many_arguments)]
pub fn record_in(
    dir: &Path,
    product: Product,
    session: &str,
    cwd: &Path,
    model: Option<&str>,
    cur_usage: Usage,
    cur_cost: u64,
    prev: &mut Option<(Usage, u64)>,
    now: SystemTime,
) {
    if session.trim().is_empty() {
        return;
    }
    // The Threads of one Cursio and the Cursios of one person all add to this file: each reads it whole and writes it whole, so the
    // one that wrote second would erase what the first added. The folder is the turn (`install::hold`).
    let _held = crate::install::hold(&store_path(dir));
    let mut store = load_in(dir);
    let (prev_usage, prev_cost) = prev.unwrap_or_else(|| {
        store
            .baselines
            .iter()
            .find(|b| b.product == product && b.session == session)
            .map(|b| (b.usage, b.cost_nanos))
            .unwrap_or_default()
    });
    *prev = Some((cur_usage, cur_cost));

    let delta_usage = if cur_usage.total() >= prev_usage.total() {
        Usage {
            fresh: cur_usage.fresh.saturating_sub(prev_usage.fresh),
            out: cur_usage.out.saturating_sub(prev_usage.out),
            cached: cur_usage.cached.saturating_sub(prev_usage.cached),
            wrote_5m: cur_usage.wrote_5m.saturating_sub(prev_usage.wrote_5m),
            wrote_1h: cur_usage.wrote_1h.saturating_sub(prev_usage.wrote_1h),
        }
    } else {
        Usage::default()
    };
    let delta_cost = cur_cost.saturating_sub(prev_cost);

    let at = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let baseline_changed = match store.baselines.iter_mut().find(|b| b.product == product && b.session == session) {
        Some(base) => {
            let changed = base.usage != cur_usage || base.cost_nanos != cur_cost;
            base.usage = cur_usage;
            base.cost_nanos = cur_cost;
            base.at = at;
            changed
        }
        None => {
            store.baselines.push(Baseline {
                product,
                session: session.to_string(),
                at,
                usage: cur_usage,
                cost_nanos: cur_cost,
            });
            true
        }
    };

    let has_delta = delta_usage.total() > 0 || delta_usage.cached > 0 || delta_cost > 0;
    if !has_delta && !baseline_changed {
        return;
    }

    if has_delta {
        let offset = crate::sessions::utc_offset(now);
        let day = (at as i64 + offset).div_euclid(86_400);
        let model_clean = model.map(str::trim).filter(|m| !m.is_empty()).map(str::to_string);
        match store.records.iter_mut().find(|r| r.product == product && r.session == session && r.day == day) {
            Some(rec) => {
                rec.at = rec.at.max(at);
                rec.cwd = cwd.to_path_buf();
                rec.usage.add(delta_usage);
                rec.cost_nanos = rec.cost_nanos.saturating_add(delta_cost);
                if let Some(m) = model_clean {
                    add_model(&mut rec.models, Some(m), delta_usage);
                }
            }
            None => {
                let mut models = Vec::new();
                if let Some(m) = model_clean {
                    add_model(&mut models, Some(m), delta_usage);
                }
                store.records.push(Record {
                    product,
                    session: session.to_string(),
                    cwd: cwd.to_path_buf(),
                    day,
                    at,
                    usage: delta_usage,
                    models,
                    cost_nanos: delta_cost,
                });
            }
        }
    }

    prune(&mut store, at);
    save_in(dir, &store);
}

fn add_model(parts: &mut Vec<ByModel>, model: Option<String>, usage: Usage) {
    if usage.total() == 0 && usage.cached == 0 {
        return;
    }
    match parts.iter_mut().find(|p| p.model == model) {
        Some(existing) => existing.usage.add(usage),
        None => parts.push(ByModel { model, usage }),
    }
}

fn prune(store: &mut Store, now_secs: u64) {
    let cutoff = now_secs.saturating_sub(KEEP_WINDOW_SECS);
    store.records.retain(|r| r.at >= cutoff);
    store.baselines.retain(|b| b.at >= cutoff);
    if store.records.len() > MAX_RECORDS {
        store.records.sort_by_key(|r| r.at);
        let drop_count = store.records.len() - MAX_RECORDS;
        store.records.drain(0..drop_count);
    }
    if store.baselines.len() > MAX_BASELINES {
        store.baselines.sort_by_key(|b| b.at);
        let drop_count = store.baselines.len() - MAX_BASELINES;
        store.baselines.drain(0..drop_count);
    }
}

/// Reads recorded Thread usage from `state_dir()` for `roots`, skipping any `(product, session)` already digested from disk.
pub fn used_for(roots: &[PathBuf], disk_ids: &HashSet<(Product, String)>, now: SystemTime) -> Vec<Used> {
    let Some(dir) = state_dir() else {
        return Vec::new();
    };
    used_in_dir(&dir, roots, disk_ids, now)
}

/// Reads recorded Thread usage from `dir` for `roots`, skipping any `(product, session)` in `disk_ids`.
pub fn used_in_dir(dir: &Path, roots: &[PathBuf], disk_ids: &HashSet<(Product, String)>, now: SystemTime) -> Vec<Used> {
    if roots.is_empty() {
        return Vec::new();
    }
    let store = load_in(dir);
    let now_secs = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let cutoff = now_secs.saturating_sub(KEEP_WINDOW_SECS);
    let mut out = Vec::new();
    for rec in store.records {
        if rec.at < cutoff {
            continue;
        }
        if disk_ids.contains(&(rec.product, rec.session)) {
            continue;
        }
        if rec.usage.total() == 0 && rec.usage.cached == 0 && rec.cost_nanos == 0 {
            continue;
        }
        let Some(matched_root) = roots.iter().find(|root| crate::projects::same_folder(root, &rec.cwd)) else {
            continue;
        };
        out.push(Used {
            product: rec.product,
            root: matched_root.clone(),
            at: crate::asked::time_of(rec.at),
            usage: rec.usage,
            models: rec.models,
            cost_nanos: rec.cost_nanos,
        });
    }
    out
}

/// Reads recorded Thread usage from `state_dir()` as `UsedTold` rows for a remote computer's `used_in` answer.
pub fn used_told_for(
    roots: &[PathBuf],
    disk_ids: &HashSet<(Product, String)>,
    within: Option<Duration>,
    now: SystemTime,
) -> Vec<UsedTold> {
    let Some(dir) = state_dir() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for row in used_in_dir(&dir, roots, disk_ids, now) {
        let ago = now.duration_since(row.at).unwrap_or_default();
        if within.is_some_and(|limit| ago > limit) {
            continue;
        }
        out.push(UsedTold {
            root: row.root.to_string_lossy().into_owned(),
            product: row.product,
            id: String::new(),
            secs_ago: ago.as_secs(),
            usage: Some(row.usage),
            models: row.models,
            recap: None,
            cost_nanos: row.cost_nanos,
        });
    }
    out
}

/// A session that a Thread recorded: the agent and its id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorded {
    pub product: Product,
    pub session: String,
}

/// The sessions that Threads recorded in `roots` within the window the file keeps, each once, the newest record first (`fix174`, t6). A Thread says,
/// with each update of what its session used, the folder it was BEGUN in; the agent's own file may be in another folder (omp moves itself out of the
/// home folder to `/tmp` and files the session under `--private-tmp--`), so this record is what ties such a file to the folder of the person's
/// work. Nothing where no folder is kept (`state_dir`).
pub fn sessions_in(roots: &[PathBuf], now: SystemTime) -> Vec<Recorded> {
    let Some(dir) = state_dir() else {
        return Vec::new();
    };
    sessions_in_dir(&dir, roots, now)
}

/// The same from the store in `dir`.
pub fn sessions_in_dir(dir: &Path, roots: &[PathBuf], now: SystemTime) -> Vec<Recorded> {
    if roots.is_empty() {
        return Vec::new();
    }
    let mut records = load_in(dir).records;
    let cutoff = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs().saturating_sub(KEEP_WINDOW_SECS);
    records.retain(|rec| rec.at >= cutoff && !rec.session.trim().is_empty());
    records.sort_by_key(|rec| std::cmp::Reverse(rec.at));
    let mut seen: HashSet<(Product, String)> = HashSet::new();
    let mut out = Vec::new();
    for rec in records {
        if !roots.iter().any(|root| crate::projects::same_folder(root, &rec.cwd)) || !seen.insert((rec.product, rec.session.clone())) {
            continue;
        }
        out.push(Recorded { product: rec.product, session: rec.session });
    }
    out
}

/// What the Threads that were recorded in `dir` cost in the folder `root` and the folders inside it, in nanodollars, over the days that the file keeps. A record whose folder is spelled another
/// way through a link than `root` is spelled is found by the real path of `root` as well. Whether a folder is inside another is the rule of `os_fs::is_within`, the one that every place that
/// asks it has: a system that does not tell letters by their case, or a slash from a backslash, finds the record of a folder that was written the other way. A session that said nothing of its
/// cost adds nothing.
pub fn cost_nanos_in_dir(dir: &Path, root: &Path, now: SystemTime) -> u64 {
    let cutoff = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs().saturating_sub(KEEP_WINDOW_SECS);
    let real = crate::os_fs::canonical(root).ok();
    load_in(dir)
        .records
        .iter()
        .filter(|rec| rec.at >= cutoff)
        .filter(|rec| crate::os_fs::is_within(&rec.cwd, root) || real.as_deref().is_some_and(|real| crate::os_fs::is_within(&rec.cwd, real)))
        .fold(0u64, |sum, rec| sum.saturating_add(rec.cost_nanos))
}

/// `cost_nanos_in_dir` from where Thread usage is kept: nothing where no place is set.
pub fn cost_nanos_in(root: &Path, now: SystemTime) -> u64 {
    state_dir().map_or(0, |dir| cost_nanos_in_dir(&dir, root, now))
}

/// The first day, counted as `Spend::today` is, that what the file in `dir` holds is whole from, when it holds the most that it keeps (`MAX_RECORDS`): the cap leaves out the oldest records first, so every
/// day before the oldest one that is kept is short of what was used, and so may be the day of it (some of its records may be among those left out), which is why it is the day after. A record is dropped
/// for its age before it is dropped for the count, so a file with fewer than the most has left out nothing that is in the days it is read for: None. A file that holds exactly the most is told as cut, for
/// nothing in it says whether one more was.
pub fn counted_from_in_dir(dir: &Path, now: SystemTime) -> Option<i64> {
    let cutoff = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs().saturating_sub(KEEP_WINDOW_SECS);
    let kept: Vec<i64> = load_in(dir).records.iter().filter(|rec| rec.at >= cutoff).map(|rec| rec.day).collect();
    if kept.len() < MAX_RECORDS {
        return None;
    }
    kept.into_iter().min().map(|day| day.saturating_add(1))
}

/// `counted_from_in_dir` from where Thread usage is kept: None where no place is set.
pub fn counted_from(now: SystemTime) -> Option<i64> {
    state_dir().and_then(|dir| counted_from_in_dir(&dir, now))
}

#[cfg(test)]
mod cut_tests;
#[cfg(test)]
mod epoch_tests;
#[cfg(test)]
mod files_tests;
#[cfg(test)]
mod hostile_leftovers_tests;
#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod mode_tests;
#[cfg(test)]
mod odd_folder_tests;
#[cfg(test)]
mod sync_tests;
#[cfg(test)]
mod rows_tests;
#[cfg(test)]
mod task_cost_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acp::{Approve, Engine, Ev, Options, parse};
    use serde_json::json;

    fn drive_thread_usage(command: &[&str], name: &str, session_id: &str, cwd: &Path, updates: &[Value]) {
        let mut engine = Engine::new(Options {
            command: command.iter().map(|s| (*s).to_string()).collect(),
            cwd: cwd.to_path_buf(),
            approve: Approve::Ask,
            prompt: Some("hello".to_string()),
            once: false,
            auth: None,
            name: Some(name.to_string()),
            thoughts: false,
            interactive: false,
            color: false,
            width: 80,
            chat: true,
            resume: None,
            fork: None,
            fork_at: None,
            side: None,
            list: false,
            tools: crate::config::ChatTools::None,
            mcp_servers: Vec::new(),
            checkpoints: None,
            omp_rpc: false,
            client_terminal: false,
            start_factor: 1,
            unspoken: false,
        });
        let mut now = Duration::from_millis(50);
        let _ = engine.on(Ev::Start, now);
        now += Duration::from_millis(50);
        let init_reply = parse(&json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1}}).to_string()).unwrap();
        let _ = engine.on(Ev::Agent(init_reply), now);
        now += Duration::from_millis(50);
        let sess_reply = parse(&json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": session_id}}).to_string()).unwrap();
        let _ = engine.on(Ev::Agent(sess_reply), now);
        for update in updates {
            now += Duration::from_millis(50);
            let msg = parse(
                &json!({
                    "jsonrpc": "2.0",
                    "method": "session/update",
                    "params": {"sessionId": session_id, "update": update}
                })
                .to_string(),
            )
            .unwrap();
            let _ = engine.on(Ev::Agent(msg), now);
        }
    }

    #[test]
    fn usage_update_on_cursor_opencode_gemini_and_dsh_threads_is_recorded_as_deltas_and_read_by_spend() {
        let _guard = use_test_dir("four-agents");
        let root = PathBuf::from("/work/project");

        // Cursor Agent emits two cumulative usage_update events (4,000 then 11,000); delta sum is 11,000.
        drive_thread_usage(
            &["cursor-agent", "acp"],
            "Cursor Agent",
            "sess-cursor-1",
            &root,
            &[
                json!({"sessionUpdate": "usage_update", "used": 4_000, "size": 200_000}),
                json!({"sessionUpdate": "usage_update", "used": 11_000, "size": 200_000}),
            ],
        );

        // OpenCode emits usage_update with tokens and a dollar cost.
        drive_thread_usage(
            &["opencode", "acp"],
            "OpenCode",
            "sess-opencode-1",
            &root,
            &[json!({"sessionUpdate": "usage_update", "used": 7_500, "size": 128_000, "cost": {"amount": 0.15, "currency": "USD"}})],
        );

        // Gemini CLI emits usage_update with tokens.
        drive_thread_usage(
            &["gemini", "--experimental-acp"],
            "Gemini CLI",
            "sess-gemini-1",
            &root,
            &[json!({"sessionUpdate": "usage_update", "used": 6_200, "size": 1_000_000})],
        );

        // dsh emits usage_update with tokens and a dollar cost across two turns.
        drive_thread_usage(
            &["dsh", "acp"],
            "dsh",
            "sess-dsh-1",
            &root,
            &[
                json!({"sessionUpdate": "usage_update", "used": 3_000, "size": 64_000, "cost": {"amount": 0.04, "currency": "USD"}}),
                json!({"sessionUpdate": "usage_update", "used": 9_000, "size": 64_000, "cost": {"amount": 0.12, "currency": "USD"}}),
            ],
        );

        let now = crate::sessions::wall_now();
        let rows = used_for(std::slice::from_ref(&root), &HashSet::new(), now);
        assert_eq!(rows.len(), 4);
        let spend = crate::sessions::spend(&rows, now, crate::sessions::utc_offset(now), 7);
        let all = spend.all();
        assert_eq!(all.cursor.total(), 11_000);
        assert_eq!(all.opencode.total(), 7_500);
        assert_eq!(all.opencode_cost_nanos, 150_000_000);
        assert_eq!(all.gemini.total(), 6_200);
        assert_eq!(all.dsh.total(), 9_000);
        assert_eq!(all.dsh_cost_nanos, 120_000_000);
        assert_eq!(all.total(), 11_000 + 7_500 + 6_200 + 9_000);
    }
}
