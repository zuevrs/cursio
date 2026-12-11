//! What `grok usage --json` and `omp usage --json --redact` print, read as the limits of a plan (`usage_ask` starts the programs; this reads what they said, from plain text).
//!
//! WHAT HAS BEEN SEEN: one real answer of each, from an account that has no plan data. Grok printed `{"status":"noBillingData"}`. omp printed a document of its own (`generatedAt` and `fetchedAt` in epoch
//! MILLISECONDS) with `reports`, each `{"provider", "fetchedAt", "limits": [], "notes": [...]}`, then `accountsWithoutUsage`, `disabledCredentials` and `capacity`. Both are the state of no data, and both are read as
//! no limit, so nothing is shown for them.
//!
//! WHAT HAS NOT BEEN SEEN: either program's document where a plan has data. So a limit is read only where the document says BOTH how much of it is used and when it resets, under names that say so plainly, and a
//! thing that says less is left out, never guessed: the share comes from a fraction or a percentage that is named used (or remaining), or from `used` and `limit` (or `remaining` and `limit`); the reset is a
//! time (epoch seconds or milliseconds, or a date and time) or the time that is left; the window is the one that the quota's own length says (five hours, a week, a month), else the one that its name says, else,
//! where it says neither, the one that its reset falls in (the way `antigravity_ask` folds a quota that has no name). A quota whose length or name says another span (a day, an hour) is left out: the card has
//! three windows and a number put under the wrong one is worse than none. Of the quotas in one window the most used one is the window's. omp's document is read where its limits are (`reports[].limits[]`); a
//! document of Grok's, whose shape is not known, is looked through for objects that say both.
//!
//! A document that holds no limit is told for what it is (`Failure`), and what is not a document at all (a line of an error, a notice) is read as the text of any report (`antigravity_ask::answer_of`).

use super::antigravity_ask::{Failure, answer_of};
use super::{FIVE_HOURS, Limits, Slot, WEEK, Window, first, number, rfc3339, seconds};
use serde_json::Value;

/// How deep, and through how many values, a document is looked through for quotas: what a program prints is a few dozen values, and a document that is more than this is not one of its reports.
const DEEPEST: usize = 8;
const MOST_VALUES: usize = 4000;
/// The longest name of a provider that is told (the card puts it where a plan's name stands).
const LONGEST_PROVIDER: usize = 24;
/// How much later than five hours or a week a reset may be and still be of that window.
const SLACK: i64 = 600;
const DAY: i64 = 86_400;

/// Whose document it is: omp's is read where its limits are, Grok's, whose shape has not been seen, is looked through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Style {
    Grok,
    Omp,
}

/// One quota that a document says: how much of it is used (0 to 100), when it resets (Unix seconds), which window of the card it is and, where the document names one, the provider it is of.
#[derive(Clone, Debug, PartialEq)]
struct Quota {
    used: f32,
    resets_at: i64,
    slot: Slot,
    provider: Option<String>,
}

/// What the program printed, as an answer: the limits of the plan as of the time `now`, or why there are none. `success` is how the program ended, when that is known.
pub(super) fn read(style: Style, text: &str, success: Option<bool>, now: i64) -> Result<Limits, Failure> {
    let Some(root) = document_in(text) else { return answer_of(text, success, now) };
    let quotas = match style {
        Style::Omp => omp_quotas(&root, now),
        Style::Grok => looked_through(&root, now),
    };
    if let Some(told) = fold(quotas, now) {
        return Ok(told);
    }
    // A document that is read and holds no limit: the state of no data (a status that says `no ...`, or reports with no limits) is nothing to say, and a status that wants a sign-in says so.
    let status = root.get("status").and_then(Value::as_str).map(str::trim).unwrap_or_default().to_lowercase();
    if ["login", "logged", "auth", "signin", "sign_in", "signed"].iter().any(|word| status.contains(word)) {
        return Err(Failure::SignIn);
    }
    if status.starts_with("no") || root.get("reports").is_some() || root.get("limits").is_some() {
        return Err(Failure::NoQuotas(String::new()));
    }
    answer_of(text, success, now)
}

/// The JSON document that the text holds: all of it, or what lies between its first `{` and its last `}` where a program printed a notice before or after it. Only an object is a document of these programs.
fn document_in(text: &str) -> Option<Value> {
    let text = text.trim();
    let whole = serde_json::from_str::<Value>(text).ok().filter(Value::is_object);
    whole.or_else(|| {
        let (from, to) = (text.find('{')?, text.rfind('}')?);
        (from < to).then(|| serde_json::from_str::<Value>(&text[from..=to]).ok()).flatten().filter(Value::is_object)
    })
}

/// The quotas of omp's document: the `limits` of each of its `reports`, which name their provider.
fn omp_quotas(root: &Value, now: i64) -> Vec<Quota> {
    let mut found = Vec::new();
    for report in root.get("reports").and_then(Value::as_array).into_iter().flatten().take(MOST_VALUES) {
        let provider = provider_of(report);
        for limit in report.get("limits").and_then(Value::as_array).into_iter().flatten().take(MOST_VALUES) {
            let provider = provider_of(limit).or_else(|| provider.clone());
            found.extend(quota_of(limit, provider, now));
        }
    }
    found
}

/// The quotas that a document of unknown shape says: each object that says both how much is used and when it resets, wherever it stands (not inside one that already is a quota).
fn looked_through(root: &Value, now: i64) -> Vec<Quota> {
    let (mut found, mut seen) = (Vec::new(), 0);
    look(root, None, now, 0, &mut seen, &mut found);
    found
}

fn look(value: &Value, provider: Option<String>, now: i64, depth: usize, seen: &mut usize, found: &mut Vec<Quota>) {
    *seen += 1;
    if depth > DEEPEST || *seen > MOST_VALUES {
        return;
    }
    match value {
        Value::Array(items) => {
            for item in items {
                look(item, provider.clone(), now, depth + 1, seen, found);
            }
        }
        Value::Object(members) => {
            let provider = provider_of(value).or(provider);
            if let Some(quota) = quota_of(value, provider.clone(), now) {
                found.push(quota);
                return;
            }
            for member in members.values().filter(|member| member.is_object() || member.is_array()) {
                look(member, provider.clone(), now, depth + 1, seen, found);
            }
        }
        _ => {}
    }
}

/// The provider that an object names (`provider`, or `scope.provider` of a limit): a short word of letters, digits and dashes, else none.
fn provider_of(one: &Value) -> Option<String> {
    let named = one.get("provider").or_else(|| one.get("scope").and_then(|scope| scope.get("provider")))?.as_str()?.trim();
    let plain = !named.is_empty() && named.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'));
    (plain && named.chars().count() <= LONGEST_PROVIDER).then(|| named.to_string())
}

/// An object as one quota: how much is used, when it resets and which window it is. None where it does not say them all, or says a span that is none of the card's three.
fn quota_of(one: &Value, provider: Option<String>, now: i64) -> Option<Quota> {
    if !one.is_object() {
        return None;
    }
    let used = used_of(one)?;
    let resets_at = reset_of(one, now)?;
    let slot = slot_of_quota(one, resets_at - now)?;
    Some(Quota { used, resets_at, slot, provider })
}

/// The places in a quota that say what it holds: the object itself, and the objects it keeps its amount and its window in.
fn parts<'a>(one: &'a Value, names: &[&str]) -> Vec<&'a Value> {
    std::iter::once(one).chain(names.iter().filter_map(|name| one.get(*name).filter(|part| part.is_object()))).collect()
}

/// How much of a quota is used, from 0 to 100, as the document says it: a fraction or a percentage that is named used or remaining, or `used` or `remaining` against `limit`.
fn used_of(one: &Value) -> Option<f32> {
    parts(one, &["amount", "usage"]).into_iter().find_map(share_in)
}

fn share_in(at: &Value) -> Option<f32> {
    let fraction = |fraction: f64| (-0.01..=1.01).contains(&fraction).then(|| (fraction * 100.0).clamp(0.0, 100.0) as f32);
    let percent = |percent: f64| (-0.5..=100.5).contains(&percent).then(|| percent.clamp(0.0, 100.0) as f32);
    if let Some(used) = number(first(at, &["usedFraction", "used_fraction"])) {
        return fraction(used);
    }
    if let Some(used) = number(first(at, &["usedPercent", "used_percent", "percentUsed", "percent_used", "usedPercentage", "used_percentage"])) {
        return percent(used);
    }
    if let Some(left) = number(first(at, &["remainingFraction", "remaining_fraction"])) {
        return fraction(1.0 - left);
    }
    if let Some(left) = number(first(at, &["remainingPercent", "remaining_percent", "percentRemaining", "percent_remaining", "percentLeft", "percent_left", "remainingPercentage"])) {
        return percent(100.0 - left);
    }
    let limit = number(first(at, &["limit"])).filter(|limit| *limit > 0.0)?;
    // Counted against a limit, an account that is past it (used 250 of 200, or remaining -50 of 200) is all used: it is the account that most needs its row, so a share above a hundred is
    // read as a hundred and not refused. A figure below nothing is still no share, as it is for the fractions and percentages that name themselves.
    let against = |share: f64| (share >= -0.5).then(|| share.clamp(0.0, 100.0) as f32);
    if let Some(used) = number(first(at, &["used"])) {
        return against(used / limit * 100.0);
    }
    number(first(at, &["remaining"])).and_then(|left| against((limit - left) / limit * 100.0))
}

/// When a quota resets, in Unix seconds: a time (`resetsAt`, epoch seconds or milliseconds, or a date and time) or the time that is left (`resetInMs`, `resetsInSeconds`). A time that no calendar holds is none.
fn reset_of(one: &Value, now: i64) -> Option<i64> {
    parts(one, &["window"]).into_iter().find_map(|at| {
        if let Some(time) = first(at, &["resetsAt", "resets_at", "resetAt", "reset_at", "resetTime", "reset_time", "resetsAtMs", "resetAtMs"]) {
            return match time {
                Value::String(text) => rfc3339(text.trim()),
                other => seconds(Some(other)),
            };
        }
        if let Some(left) = number(first(at, &["resetInMs", "reset_in_ms", "resetsInMs", "resets_in_ms"])) {
            return (0.0..4e14).contains(&left).then(|| now + (left / 1000.0) as i64);
        }
        let left = number(first(at, &["resetInSeconds", "reset_in_seconds", "resetsInSeconds", "resets_in_seconds", "resetsIn", "resets_in"]))?;
        (0.0..4e11).contains(&left).then(|| now + left as i64)
    })
}

/// How long a quota's window is, in minutes, where the document gives it.
fn length_of(one: &Value) -> Option<f64> {
    parts(one, &["window"]).into_iter().find_map(|at| {
        number(first(at, &["durationMs", "duration_ms", "windowMs", "window_ms"]))
            .map(|ms| ms / 60_000.0)
            .or_else(|| number(first(at, &["windowMinutes", "window_minutes", "windowDurationMins", "durationMinutes", "duration_minutes"])))
            .or_else(|| number(first(at, &["windowSeconds", "window_seconds", "durationSeconds", "duration_seconds"])).map(|seconds| seconds / 60.0))
            .or_else(|| number(first(at, &["windowHours", "window_hours", "durationHours", "duration_hours"])).map(|hours| hours * 60.0))
    })
}

/// The words that a quota names its window with: the lower-case runs of letters and digits of its names (`5h`, `weekly`, `five_hour`).
fn words_of(one: &Value) -> Vec<String> {
    let mut named: Vec<&str> = Vec::new();
    for at in parts(one, &["window", "scope"]) {
        for key in ["windowId", "window_id", "id", "label", "name", "period", "type", "window"] {
            if let Some(word) = at.get(key).and_then(Value::as_str) {
                named.push(word);
            }
        }
    }
    named.iter().flat_map(|word| word.split(|ch: char| !ch.is_alphanumeric())).filter(|word| !word.is_empty()).map(str::to_lowercase).collect()
}

/// What a quota's names say of its window: one of the three, another span (a day, an hour: no window of the card), or nothing.
enum Named {
    Slot(Slot),
    Other,
    Nothing,
}

fn named(words: &[String]) -> Named {
    let has = |wanted: &[&str]| words.iter().any(|word| wanted.contains(&word.as_str()));
    let with_days = |count: &str| has(&[count]) && has(&["day", "days", "d"]);
    if has(&["5h", "5hr", "5hrs"]) || (has(&["five", "5"]) && has(&["hour", "hours", "hr", "hrs", "h"])) {
        Named::Slot(Slot::Five)
    } else if has(&["week", "weekly", "7d", "7day", "7days"]) || with_days("7") || (has(&["seven"]) && has(&["day", "days"])) {
        Named::Slot(Slot::Week)
    } else if has(&["month", "monthly", "30d", "30day", "30days"]) || with_days("30") {
        Named::Slot(Slot::Month)
    } else if has(&["daily", "day", "days", "1d", "24h", "hourly", "hour", "hours", "1h", "minute", "minutes", "rpm", "tpm"]) {
        Named::Other
    } else {
        Named::Nothing
    }
}

/// Which window of the card a quota is: by its length where the document gives one (and a length that is none of the three is no window), else by its name, else by when it resets.
fn slot_of_quota(one: &Value, resets_in: i64) -> Option<Slot> {
    if let Some(minutes) = length_of(one) {
        return match minutes {
            240.0..=360.0 => Some(Slot::Five),
            9000.0..=11_000.0 => Some(Slot::Week),
            38_000.0..=46_000.0 => Some(Slot::Month),
            _ => None,
        };
    }
    match named(&words_of(one)) {
        Named::Slot(slot) => Some(slot),
        Named::Other => None,
        Named::Nothing if resets_in <= FIVE_HOURS + SLACK => Some(Slot::Five),
        Named::Nothing if resets_in <= WEEK + DAY => Some(Slot::Week),
        Named::Nothing => Some(Slot::Month),
    }
}

/// The quotas as the windows of the card: of those that have not reset, the most used one of each window (of two as used, the one that resets sooner). None where none is left. The provider is told as the
/// plan where every quota that has not reset is of the same one, so that a card that stands for two providers is not named for either, whichever of their windows is the more used.
fn fold(quotas: Vec<Quota>, now: i64) -> Option<Limits> {
    let live: Vec<Quota> = quotas.into_iter().filter(|quota| quota.resets_at > now).collect();
    let providers: Vec<Option<&str>> = live.iter().map(|quota| quota.provider.as_deref()).collect();
    let plan = match providers.first() {
        Some(Some(one)) if providers.iter().all(|provider| provider == &Some(*one)) => Some(one.to_string()),
        _ => None,
    };
    let mut windows: [Option<Quota>; 3] = [None, None, None];
    for quota in live {
        let at = match quota.slot {
            Slot::Five => 0,
            Slot::Week => 1,
            Slot::Month => 2,
        };
        let better = |held: &Quota| quota.used > held.used || (quota.used == held.used && quota.resets_at < held.resets_at);
        if windows[at].as_ref().is_none_or(better) {
            windows[at] = Some(quota);
        }
    }
    let window = |quota: &Option<Quota>| quota.as_ref().map(|quota| Window { used: quota.used, resets_at: quota.resets_at });
    let told = Limits { five_hour: window(&windows[0]), week: window(&windows[1]), month: window(&windows[2]), seen_at: now, plan };
    told.live(now)
}

#[cfg(test)]
mod tests;
