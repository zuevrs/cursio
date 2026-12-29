//! Scope provider failures to the login used by the run, even if a different
//! profile is in use by the time the receipt is read again.
use super::{book::Book, record::{Stand, Stage}};
use crate::accounts::{self, QuotaStatus};

fn profile(stand: &Stand) -> String {
    if !stand.account.is_empty() || !stand.host.is_empty() { return stand.account.clone() }
    #[cfg(not(any(test, test_support)))]
    if let Some(product) = accounts::product_named(&stand.agent) {
        let base = accounts::accounts_dir();
        if let Some((_, folder)) = accounts::active_env_kept(&base, product, Some(std::path::Path::new(&stand.folder)))
            && let Some(name) = folder.file_name().and_then(|s| s.to_str()) {
            return name.to_owned()
        }
    }
    String::new()
}

pub(super) fn account_key(stand: &Stand) -> String {
    key(stand, &profile(stand))
}

fn key(stand: &Stand, profile: &str) -> String {
    crate::sha256::hex(serde_json::json!([stand.host, stand.agent, profile]).to_string().as_bytes())
}

fn reset(status: QuotaStatus, at: i64) -> Option<i64> {
    match status {
        QuotaStatus::Exhausted { reset_at } => Some(reset_at.unwrap_or_else(|| at.saturating_add(3600))),
        _ => None,
    }
}

pub fn until(stand: &Stand, book: &Book, now: i64) -> Option<i64> {
    let name = profile(stand);
    let account = key(stand, &name);
    let mut until = book.receipts().iter().filter(|line| line.stage == Stage::Failed
        && line.other.get("provider_account").and_then(|v| v.as_str()) == Some(account.as_str()))
        .filter_map(|line| {
            let at = line.settled.unwrap_or(line.at);
            reset(QuotaStatus::from_error_message(&line.why, at)?, at)
        }).max();
    if stand.host.is_empty() && let Some(product) = accounts::product_named(&stand.agent) {
        if let Some(limits) = crate::limits::shown_on(product.name(), Some(&name)) {
            until = until.max(QuotaStatus::from_limits(&limits, now).reset_at());
        }
        #[cfg(not(any(test, test_support)))]
        if !name.is_empty() && let Some(info) = accounts::list_in(&accounts::accounts_dir(), Some(product), now)
            .into_iter().find(|info| info.profile == name) {
            until = until.max(reset(info.status, info.exhausted_at.unwrap_or(now)));
        }
    }
    until.filter(|at| *at > now && *at <= 253_402_300_799)
}

/// Session totals are attributable only to a fresh, single-round child.
/// Do not infer use from context size, prices or a whole Project's spend.
pub struct Reported;

impl super::driver::Meter for Reported {
    fn spent(&self, task: &crate::assistant_tasks::record::Operation) -> Option<super::record::Spent> {
        #[derive(serde::Deserialize)]
        struct Usage {
            records: Vec<crate::thread_usage::Record>,
        }
        let child = task.child.as_ref()?;
        if task.round != 0 || !task.follows.is_empty() || !task.host.is_empty() || child.native.is_empty()
            || task.phase != crate::assistant_tasks::phase::Phase::Ended || child.started < task.made {
            return None
        }
        let product = accounts::product_named(&task.executor.agent)?;
        let file = crate::thread_usage::state_dir()?.join("thread-usage.json");
        let usage: Usage = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
        let mut tokens = 0u64;
        let mut nanos = 0u64;
        for row in usage.records.into_iter().filter(|row| row.session == child.native && row.product == product) {
            if row.at < child.started || row.at > task.changed || row.cwd != std::path::Path::new(&task.folder) {
                return None
            }
            tokens = tokens.checked_add(row.usage.total())?;
            nanos = nanos.checked_add(row.cost_nanos)?;
        }
        let spent = super::record::Spent {
            tokens: (tokens > 0).then_some(tokens),
            micro_usd: (nanos >= 1000).then_some(nanos / 1000),
        };
        spent.is_reported().then_some(spent)
    }
}
