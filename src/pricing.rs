//! What a model's tokens would cost at its vendor's public API prices, and what a model is called when it is said short.
//!
//! This is an estimate and is always said as one: a plan (a subscription) can cost far less than the API does, and the table
//! below is a copy of two web pages as they were on one day. A model that is not in the table has no price, and no price is
//! made up for it: it is shown with its tokens and no dollars. The table is the only place a price lives.

use crate::sessions::Usage;
use std::time::{SystemTime, UNIX_EPOCH};

/// What a million tokens of one model cost, in US dollars, for an ordinary call (not a batch, not Fast mode, not a long prompt).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rate {
    /// The model's id, without the date a dated version of it ends in: `claude-opus-4-6` is also `claude-opus-4-6-20260101`.
    pub id: &'static str,
    /// What the model is given that it has not read before. A Claude session says what it wrote to the model's cache in the same
    /// count (`Usage::fresh`), and the page charges 1.25 times this for a write that lasts five minutes and twice this for one that
    /// lasts an hour (`WRITE_5M_QUARTERS`, `WRITE_1H_QUARTERS`): a session that says which of the two a write was is priced so, and a
    /// write that a file says nothing of is priced as this, as it was before the two were counted apart.
    pub input: f64,
    /// What the model wrote.
    pub output: f64,
    /// What it read again from its cache.
    pub cached: f64,
}

impl Rate {
    const fn new(id: &'static str, input: f64, output: f64, cached: f64) -> Rate {
        Rate { id, input, output, cached }
    }
}

/// The day the prices below were read, as (year, month, day): the tooltip says so when it is long ago.
const READ_ON: (i64, u32, u32) = (2026, 10, 17);

/// A table that was read more days ago than this says that it may be out of date.
pub const OLD_AFTER_DAYS: i64 = 180;

/// The prices, per million tokens in US dollars, as they were read on 2026-10-17 (`READ_ON`) from the vendors' own pages:
///
/// - Anthropic, `https://platform.claude.com/docs/en/about-claude/pricing`, "Model pricing": the columns Input, Output and
///   "Hits and refreshes" (a cache read). The ids are those of `https://platform.claude.com/docs/en/about-claude/model-deprecations`.
///   Claude Haiku 5.5 is priced by the length of a prompt on that page: the figures here are those for a prompt of up to 100,000
///   tokens (a prompt over that costs $0.50 input, $2.50 output and $0.05 for a cache read), as a session's totals do not say
///   how long each prompt was. Claude Fable 5, Mythos 5 and Haiku 3.5 are on the page; Mythos Preview is not, and has no price.
///   Claude Fable 5.2 and Mythos 5.2 were added on 2026-11-10 from the same page and columns, and both are on it (input $8, output $40, a
///   cache read $0.20, which is 0.025 times the input, as the page's note says); the rest of the table was not read again that day, so
///   `READ_ON` stays.
/// - OpenAI, `https://developers.openai.com/api/docs/pricing`, the Standard tables of "All models" (Input, Cached input, Output),
///   and the page of each model, `https://developers.openai.com/api/docs/models/MODEL` ("Text tokens", "Per 1M tokens"), which
///   say the same. The figures are for a short prompt: gpt-5.5 and gpt-5.4 say "under 272K context length", and the gpt-6
///   family has a dearer long-context price that a session's totals cannot tell apart. GPT-5.6 Sol's price is the promotional
///   one that the page says holds at least to 2026-11-21. gpt-5.3-codex-spark, gpt-5.5-pro and the like are not on a page with a
///   price that a session's tokens fit (or are retired), and have none here.
///
/// Add a model by reading its price off one of these pages, and move `READ_ON` only when the whole table was read again.
const RATES: &[Rate] = &[
    Rate::new("claude-fable-5-2", 8.0, 40.0, 0.20),
    Rate::new("claude-fable-5-1", 10.0, 50.0, 0.25),
    Rate::new("claude-fable-5", 10.0, 50.0, 1.0),
    Rate::new("claude-mythos-5-2", 8.0, 40.0, 0.20),
    Rate::new("claude-mythos-5-1", 10.0, 50.0, 0.25),
    Rate::new("claude-mythos-5", 10.0, 50.0, 1.0),
    Rate::new("claude-opus-5-5", 4.0, 20.0, 0.20),
    Rate::new("claude-opus-5", 5.0, 25.0, 0.50),
    Rate::new("claude-opus-4-8", 5.0, 25.0, 0.50),
    Rate::new("claude-opus-4-7", 5.0, 25.0, 0.50),
    Rate::new("claude-opus-4-6", 5.0, 25.0, 0.50),
    Rate::new("claude-opus-4-5", 5.0, 25.0, 0.50),
    Rate::new("claude-opus-4-1", 15.0, 75.0, 1.50),
    Rate::new("claude-opus-4", 15.0, 75.0, 1.50),
    Rate::new("claude-sonnet-5-5", 2.0, 10.0, 0.10),
    Rate::new("claude-sonnet-5", 2.0, 10.0, 0.20),
    Rate::new("claude-sonnet-4-6", 3.0, 15.0, 0.30),
    Rate::new("claude-sonnet-4-5", 3.0, 15.0, 0.30),
    Rate::new("claude-sonnet-4", 3.0, 15.0, 0.30),
    Rate::new("claude-haiku-5-5", 0.10, 0.50, 0.01),
    Rate::new("claude-haiku-4-5", 1.0, 5.0, 0.10),
    Rate::new("claude-3-5-haiku", 0.80, 4.0, 0.08),
    Rate::new("gpt-6-astra", 10.0, 50.0, 1.0),
    Rate::new("gpt-6.1-sol", 2.0, 10.0, 0.10),
    Rate::new("gpt-6-sol", 2.0, 10.0, 0.20),
    Rate::new("gpt-6-luna", 0.10, 0.50, 0.01),
    Rate::new("gpt-5.6-sol", 4.0, 20.0, 0.40),
    Rate::new("gpt-5.6-terra", 2.0, 12.0, 0.20),
    Rate::new("gpt-5.6-luna", 0.20, 1.20, 0.02),
    Rate::new("gpt-5.5", 5.0, 30.0, 0.50),
    Rate::new("gpt-5.4", 2.50, 15.0, 0.25),
    Rate::new("gpt-5.4-mini", 0.75, 4.50, 0.075),
    Rate::new("gpt-5.4-nano", 0.20, 1.25, 0.02),
    Rate::new("gpt-5.3-codex", 1.75, 14.0, 0.175),
    Rate::new("gpt-5.2-codex", 1.75, 14.0, 0.175),
    Rate::new("gpt-5.2", 1.75, 14.0, 0.175),
    Rate::new("gpt-5.1-codex-max", 1.25, 10.0, 0.125),
    Rate::new("gpt-5.1-codex-mini", 0.25, 2.0, 0.025),
    Rate::new("gpt-5.1-codex", 1.25, 10.0, 0.125),
    Rate::new("gpt-5.1", 1.25, 10.0, 0.125),
    Rate::new("gpt-5-codex", 1.25, 10.0, 0.125),
    Rate::new("gpt-5-mini", 0.25, 2.0, 0.025),
    Rate::new("gpt-5-nano", 0.05, 0.40, 0.005),
    Rate::new("gpt-5", 1.25, 10.0, 0.125),
];

/// The price of a model by the id that its session file says, when the table has one. A dated version of a model (an id that ends
/// in a date) is the model; a model that merely begins with the same letters (`gpt-5-mini` for `gpt-5`) is another one.
pub fn rate_of(model: &str) -> Option<&'static Rate> {
    let id = base_id(model);
    RATES.iter().find(|rate| id == rate.id || id.strip_prefix(rate.id).is_some_and(is_date_stamp))
}

/// A model's id the way the table writes it: in lower case, without the window that Claude Code writes after it (`[1m]`), without
/// where it was reached by (`openai/` before it, `us.anthropic.` before a Claude on Bedrock, `@20250929` after one on Vertex, and
/// `-v1:0` after one on Bedrock).
fn base_id(model: &str) -> String {
    let lower = model.trim().to_ascii_lowercase();
    let id = lower.split('[').next().unwrap_or_default();
    let id = id.rsplit('/').next().unwrap_or_default();
    let id = match id.find("claude-") {
        Some(at) if at > 0 && id[..at].ends_with('.') => &id[at..],
        _ => id,
    };
    let id = id.split('@').next().unwrap_or_default();
    // `-v1:0`: a version of a Bedrock model's id, which is no other model.
    let id = match id.rfind("-v") {
        Some(at) if id[at + 2..].split_once(':').is_some_and(|(a, b)| is_number(a) && is_number(b)) => &id[..at],
        _ => id,
    };
    id.to_string()
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// Whether this is the date that a dated version of a model ends in, with its dash: `-20250929`, or `-2025-08-07` as OpenAI writes it.
fn is_date_stamp(rest: &str) -> bool {
    let Some(date) = rest.strip_prefix('-') else { return false };
    match date.len() {
        8 => is_number(date),
        10 => date.split('-').map(str::len).eq([4, 2, 2]) && date.split('-').all(is_number),
        _ => false,
    }
}

/// An id without the date it ends in, if it ends in one.
fn without_date(id: &str) -> &str {
    [9, 11].into_iter().find_map(|len| id.len().checked_sub(len).filter(|&at| id.is_char_boundary(at) && is_date_stamp(&id[at..])).map(|at| &id[..at])).unwrap_or(id)
}

/// What the tokens of a model would cost at the table's price for it, in whole cents (half a cent and over is a cent), or none for
/// a model that has no price.
pub fn cost_cents(model: &str, usage: &Usage) -> Option<u64> {
    let rate = rate_of(model)?;
    // Thousandths of a dollar for a million tokens: whole numbers, so that half a cent is half a cent and not what a float makes of it.
    let mills = |dollars: f64| (dollars * 1000.0).round() as u128;
    // The writes are parts of `fresh`: the parts are never taken for more than it, and what is left of it is plain input.
    let wrote_5m = usage.wrote_5m.min(usage.fresh);
    let wrote_1h = usage.wrote_1h.min(usage.fresh - wrote_5m);
    let plain = usage.fresh - wrote_5m - wrote_1h;
    // In quarters of a thousandth, for a write of five minutes costs five quarters of the input and one of an hour eight: whole numbers
    // whatever the price.
    let quarters = plain as u128 * 4 * mills(rate.input)
        + wrote_5m as u128 * WRITE_5M_QUARTERS * mills(rate.input)
        + wrote_1h as u128 * WRITE_1H_QUARTERS * mills(rate.input)
        + usage.out as u128 * 4 * mills(rate.output)
        + usage.cached as u128 * 4 * mills(rate.cached);
    // A cent is 10 thousandths of a dollar, and the tokens are counted by the million.
    u64::try_from((quarters + 20_000_000) / 40_000_000).ok()
}

/// What a write to a Claude model's cache costs, in quarters of the input price: 1.25 times it for a write that is kept five minutes
/// and twice it for one that is kept an hour (Anthropic's pricing page, "Prompt caching").
const WRITE_5M_QUARTERS: u128 = 5;
const WRITE_1H_QUARTERS: u128 = 8;

/// An amount of money in a few characters: `$0.42`, `$14.20`, and from a hundred dollars on whole dollars, with a comma for the
/// thousands: `$128`, `$1,284`.
pub fn cost_said(cents: u64) -> String {
    if cents < 10_000 {
        return format!("${}.{:02}", cents / 100, cents % 100);
    }
    let dollars = (cents / 100 + u64::from(cents % 100 >= 50)).to_string();
    let mut said = String::with_capacity(dollars.len() + dollars.len() / 3 + 1);
    for (at, digit) in dollars.chars().enumerate() {
        if at > 0 && (dollars.len() - at).is_multiple_of(3) {
            said.push(',');
        }
        said.push(digit);
    }
    format!("${said}")
}

/// A model's id said short, for a row of a list: `sonnet 5.5`, `opus 4.6`, `haiku 3.5`, `gpt-5-codex`. The date a version ends in
/// is left out, and so is where it was reached by (`us.anthropic.`, `openai/`).
pub fn short_name(model: &str) -> String {
    let id = base_id(model);
    let id = without_date(&id);
    let Some(rest) = id.strip_prefix("claude-") else { return id.to_string() };
    // The family is the first word that is not a number and the version is the numbers, wherever they stand (`3-5-haiku` is haiku 3.5):
    // what follows the family (`preview`) is said after the version.
    let (mut family, mut version, mut words) = ("", Vec::new(), Vec::new());
    for part in rest.split('-') {
        if is_number(part) {
            version.push(part);
        } else if family.is_empty() {
            family = part;
        } else {
            words.push(part);
        }
    }
    let version = version.join(".");
    [family, version.as_str()].into_iter().chain(words).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Whole days from the first of January 1970 to a day of the calendar (the proleptic Gregorian one).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    // Years run from March, so that the day that is added to a leap year is the last of one.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_from_march = (i64::from(month) + 9) % 12;
    let day_of_year = (153 * month_from_march + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// How many days before `now` the table was read; none before it was.
pub fn age_days(now: SystemTime) -> i64 {
    let today = match now.duration_since(UNIX_EPOCH) {
        Ok(after) => (after.as_secs() / 86_400) as i64,
        Err(_) => return 0,
    };
    (today - days_from_civil(READ_ON.0, READ_ON.1, READ_ON.2)).max(0)
}

/// Whether the table is old enough to say so (`OLD_AFTER_DAYS`).
pub fn is_old(now: SystemTime) -> bool {
    age_days(now) > OLD_AFTER_DAYS
}

/// What the tokens of some models would cost, as far as the table knows their prices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Worth {
    /// What the models that have a price came to, in cents.
    pub cents: u64,
    /// Whether any model had a price.
    pub priced: bool,
    /// How many tokens (new and written, as the card counts) were of models that have none.
    pub left_out: u64,
}

/// What these models' tokens come to: a model that is not said (`None`) has no price.
pub fn worth<'a>(models: impl IntoIterator<Item = (Option<&'a str>, &'a Usage)>) -> Worth {
    let mut worth = Worth::default();
    for (model, usage) in models {
        match model.and_then(|model| cost_cents(model, usage)) {
            Some(cents) => {
                worth.cents = worth.cents.saturating_add(cents);
                worth.priced = true;
            }
            None => worth.left_out = worth.left_out.saturating_add(usage.total()),
        }
    }
    worth
}

/// The amount and how sure it is, to stand before "at API list prices": `about $14.20`, or `at least $14.20` where some models
/// had no price and their tokens are not in it, or `under $0.01`; none where nothing could be priced, or where all that was is
/// less than a cent and some tokens are not in it.
pub fn headline(worth: &Worth) -> Option<String> {
    if !worth.priced {
        return None;
    }
    match (worth.cents, worth.left_out) {
        (0, 0) => Some(tr!("under $0.01").to_string()),
        (0, _) => None,
        (cents, 0) => Some(tr_f!("about {amount}", amount = cost_said(cents))),
        (cents, _) => Some(tr_f!("at least {amount}", amount = cost_said(cents))),
    }
}

/// What the amount is, said in a tooltip: what it would cost at the vendors' public prices and that it is not a bill, that the
/// table may be out of date when it is old, and which models were left out.
pub fn tip(now: SystemTime, left_out: &[String]) -> String {
    // Each sentence is one text of its own (the table has no row that begins with a blank), joined by a blank.
    let mut said = vec![tr!("What these tokens would cost at the vendors' public API prices. A plan can cost you less. This is not your bill.").to_string()];
    if is_old(now) {
        let (year, month, day) = READ_ON;
        let read_on = format!("{year:04}-{month:02}-{day:02}");
        said.push(tr_f!("The prices were read on {read_on}, more than {days} days ago, and may have changed.", read_on = read_on, days = OLD_AFTER_DAYS));
    }
    if !left_out.is_empty() {
        said.push(tr_f!("Not in the amount, for it has no price: {models}.", models = left_out.join(", ")));
    }
    said.join(" ")
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn usage(fresh: u64, out: u64, cached: u64) -> Usage {
        Usage { fresh, out, cached, ..Default::default() }
    }

    /// A moment in the day with this number of days from 1970, at noon.
    fn noon(day: i64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(day as u64 * 86_400 + 12 * 3600)
    }

    #[test]
    fn a_session_is_priced_by_the_numbers_of_its_models_row() {
        // sonnet 5.5 is $2 in, $10 out, $0.10 read from the cache, per million: 1M new is 200 cents, 0.1M written 100, 2M read 20.
        assert_eq!(cost_cents("claude-sonnet-5-5", &usage(1_000_000, 100_000, 2_000_000)), Some(320));
        // opus 4.6 is $5, $25, $0.50: 0.2M is 100 cents, 0.04M is 100, 3M is 150.
        assert_eq!(cost_cents("claude-opus-4-6", &usage(200_000, 40_000, 3_000_000)), Some(350));
        // gpt-5-codex is $1.25, $10, $0.125: 0.8M is 100 cents, 0.06M is 60, 4M is 50.
        assert_eq!(cost_cents("gpt-5-codex", &usage(800_000, 60_000, 4_000_000)), Some(210));
        // haiku 5.5 is $0.10, $0.50, $0.01: 3M is 30 cents, 1M is 50, 10M is 10.
        assert_eq!(cost_cents("claude-haiku-5-5", &usage(3_000_000, 1_000_000, 10_000_000)), Some(90));
        // Nothing used costs nothing, and that is a price.
        assert_eq!(cost_cents("claude-opus-4-6", &usage(0, 0, 0)), Some(0));
    }

    #[test]
    fn a_cache_write_is_priced_by_how_long_it_lasts_and_one_that_is_not_said_is_input() {
        // Sonnet 4.6 is $3 in a million: 1M written for five minutes is 1.25 times that ($3.75, 375 cents), and for an hour twice that
        // ($6, 600 cents). Both are parts of `fresh`, so `fresh` is what it was.
        let written = |five: u64, hour: u64| Usage { fresh: five + hour, wrote_5m: five, wrote_1h: hour, ..Default::default() };
        assert_eq!(cost_cents("claude-sonnet-4-6", &written(1_000_000, 0)), Some(375));
        assert_eq!(cost_cents("claude-sonnet-4-6", &written(0, 1_000_000)), Some(600));
        assert_eq!(cost_cents("claude-sonnet-4-6", &written(1_000_000, 1_000_000)), Some(975));
        // What is given besides them is plain input, and what is said and read is priced as it was: 2M given is 600 cents, 0.5M written
        // for five minutes 187.5, 0.1M for an hour 60, 0.1M said at $15 is 150, 3M read at $0.30 is 90: 1087.5, which is a cent more.
        let all = Usage { fresh: 2_600_000, out: 100_000, cached: 3_000_000, wrote_5m: 500_000, wrote_1h: 100_000 };
        assert_eq!(cost_cents("claude-sonnet-4-6", &all), Some(1088));
        // Haiku 3.5 is $0.80: a million written for five minutes is $1.00 and for an hour $1.60.
        assert_eq!(cost_cents("claude-3-5-haiku", &written(1_000_000, 0)), Some(100));
        assert_eq!(cost_cents("claude-3-5-haiku", &written(0, 1_000_000)), Some(160));
        // A session that says nothing of how long its writes last (an older file, another agent) is priced on `fresh` alone, as it was.
        assert_eq!(cost_cents("claude-sonnet-4-6", &usage(1_000_000, 0, 0)), Some(300));
        // The parts are never taken for more than the whole they are parts of, whatever a file says: here 0.4M of the hour's writes is
        // all that is left of the 1M after the five minutes' 0.6M.
        let over = Usage { fresh: 1_000_000, wrote_5m: 600_000, wrote_1h: 900_000, ..Default::default() };
        assert_eq!(cost_cents("claude-sonnet-4-6", &over), Some(465));
        let more = Usage { fresh: 1_000_000, wrote_5m: u64::MAX, wrote_1h: u64::MAX, ..Default::default() };
        assert_eq!(cost_cents("claude-sonnet-4-6", &more), Some(375));
        // A model that has no price has none, with writes or without.
        assert_eq!(cost_cents("acme-1", &written(1_000_000, 1_000_000)), None);
    }

    #[test]
    fn half_a_cent_is_a_cent_and_less_is_none() {
        // gpt-5 is $1.25 a million new: 2,000 is a quarter of a cent, 4,000 is half of one.
        assert_eq!(cost_cents("gpt-5", &usage(2_000, 0, 0)), Some(0));
        assert_eq!(cost_cents("gpt-5", &usage(4_000, 0, 0)), Some(1));
    }

    #[test]
    fn a_dated_version_is_its_model_and_a_model_that_only_begins_alike_is_another() {
        let input = |model: &str| rate_of(model).map(|rate| rate.input);
        assert_eq!(input("claude-opus-4-6"), Some(5.0));
        assert_eq!(input("claude-opus-4-6-20260101"), Some(5.0));
        // 5.5 and 5 are two models, and so are 4.1 and 4, with the dates they ended in.
        assert_eq!(input("claude-opus-5-5"), Some(4.0));
        assert_eq!(input("claude-opus-5"), Some(5.0));
        assert_eq!(input("claude-opus-4-1-20250805"), Some(15.0));
        assert_eq!(input("claude-opus-4-20250514"), Some(15.0));
        assert_eq!(input("claude-3-5-haiku-20241022"), Some(0.80));
        // Reached through a cloud (Bedrock, Vertex), in capitals, or with the length of its window said after it.
        assert_eq!(input("us.anthropic.claude-sonnet-4-5-20250929-v1:0"), Some(3.0));
        assert_eq!(input("claude-sonnet-4-5@20250929"), Some(3.0));
        assert_eq!(input("CLAUDE-OPUS-4-6"), Some(5.0));
        assert_eq!(input("claude-opus-4-6[1m]"), Some(5.0));
        // OpenAI's: a date in two forms, a provider before it.
        assert_eq!(input("gpt-5-2025-08-07"), Some(1.25));
        assert_eq!(input("openai/gpt-5-codex"), Some(1.25));
        assert_eq!(input("gpt-5-mini"), Some(0.25));
        // Not in the table, though they begin with what is: no price is made up.
        for other in ["gpt-5-turbo", "gpt-5-mini-high", "gpt-5-codex-spark", "gpt-5.3-codex-spark", "claude-opus-4-6-fast", "claude-mythos-preview", "claude-opus", "acme-1", "", "<synthetic>"] {
            assert_eq!(rate_of(other), None, "{other:?}");
            assert_eq!(cost_cents(other, &usage(1_000_000, 1, 1)), None, "{other:?}");
        }
    }

    #[test]
    fn fable_and_mythos_5_2_have_a_price_of_their_own_and_the_models_before_them_keep_theirs() {
        let prices = |model: &str| rate_of(model).map(|rate| (rate.id, rate.input, rate.output, rate.cached));
        for family in ["fable", "mythos"] {
            // 5.2 is $8 in, $40 out and $0.20 read from the cache; a date or a window after its id does not make it another model.
            let id = format!("claude-{family}-5-2");
            let own = Some((id.as_str(), 8.0, 40.0, 0.20));
            assert_eq!(prices(&id), own, "{family}");
            assert_eq!(prices(&format!("{id}-20261109")), own, "{family}");
            assert_eq!(prices(&format!("{id}[1m]")), own, "{family}");
            assert_eq!(prices(&id.to_uppercase()), own, "{family}");
            // 5.1 and 5 are other models with their own prices, which the 5.2 row in front of them does not take.
            let before = |id: String| prices(&id).map(|(_, input, output, cached)| (input, output, cached));
            assert_eq!(before(format!("claude-{family}-5-1")), Some((10.0, 50.0, 0.25)), "{family}");
            assert_eq!(before(format!("claude-{family}-5")), Some((10.0, 50.0, 1.0)), "{family}");
        }
        // 1M new is $8 (800 cents), 0.1M written is $4 (400), 2M read is $0.40 (40).
        assert_eq!(cost_cents("claude-fable-5-2", &usage(1_000_000, 100_000, 2_000_000)), Some(1240));
        assert_eq!(cost_cents("claude-mythos-5-2", &usage(1_000_000, 100_000, 2_000_000)), Some(1240));
        // A 5.2 that is not one of the two is not priced by them.
        assert_eq!(rate_of("claude-fable-5-3"), None);
        assert_eq!(rate_of("claude-fable-5-2-fast"), None);
    }

    #[test]
    fn what_is_said_of_an_amount_is_a_few_characters() {
        for (cents, said) in [
            (0, "$0.00"),
            (1, "$0.01"),
            (42, "$0.42"),
            (1_420, "$14.20"),
            (9_999, "$99.99"),
            (10_000, "$100"),
            (12_849, "$128"),
            (12_850, "$129"),
            (128_400, "$1,284"),
            (1_234_500, "$12,345"),
            (123_456_700, "$1,234,567"),
        ] {
            assert_eq!(cost_said(cents), said, "{cents} cents");
        }
    }

    #[test]
    fn a_model_is_said_short_by_its_family_and_version() {
        for (model, said) in [
            ("claude-sonnet-5-5", "sonnet 5.5"),
            ("claude-opus-4-6", "opus 4.6"),
            ("claude-opus-4-1-20250805", "opus 4.1"),
            ("claude-opus-4-20250514", "opus 4"),
            ("claude-3-5-haiku-20241022", "haiku 3.5"),
            ("claude-haiku-4-5-20251001", "haiku 4.5"),
            ("claude-fable-5-1", "fable 5.1"),
            ("claude-mythos-preview", "mythos preview"),
            ("us.anthropic.claude-sonnet-4-5-20250929-v1:0", "sonnet 4.5"),
            ("claude-sonnet-4-5@20250929", "sonnet 4.5"),
            ("anthropic/claude-opus-4-6", "opus 4.6"),
            ("gpt-5-codex", "gpt-5-codex"),
            ("gpt-5.1-codex-max", "gpt-5.1-codex-max"),
            ("openai/gpt-5", "gpt-5"),
            ("gpt-5-2025-08-07", "gpt-5"),
            ("gpt-4o-20240806", "gpt-4o"),
            ("gemini-2.5-pro", "gemini-2.5-pro"),
            ("acme-1", "acme-1"),
        ] {
            assert_eq!(short_name(model), said, "{model}");
        }
    }

    #[test]
    fn a_day_of_the_calendar_is_counted_from_1970() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        // 56 years from 1970 to 2026, 14 of them with a 29th of February (1972 to 2024): 56 * 365 + 14 days to 2026-01-01, then the
        // 273 days of January to September and 16 more.
        assert_eq!(days_from_civil(2026, 1, 1), 20_454);
        assert_eq!(days_from_civil(2026, 10, 17), 20_743);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert_eq!(days_from_civil(1969, 12, 31), -1);
    }

    #[test]
    fn a_table_is_old_after_180_days_and_not_before() {
        let read = days_from_civil(READ_ON.0, READ_ON.1, READ_ON.2);
        assert_eq!(age_days(noon(read)), 0);
        assert_eq!(age_days(noon(read + 180)), 180);
        // Before it was read is no age at all.
        assert_eq!(age_days(noon(read - 3)), 0);
        assert!(!is_old(noon(read + 180)));
        assert!(is_old(noon(read + 181)));
    }

    #[test]
    fn what_some_models_came_to_says_how_sure_it_is() {
        let (sonnet, codex, odd) = (usage(1_000_000, 100_000, 2_000_000), usage(800_000, 60_000, 4_000_000), usage(1_000, 500, 9));
        let all = worth([(Some("claude-sonnet-5-5"), &sonnet), (Some("gpt-5-codex"), &codex)]);
        assert_eq!(all, Worth { cents: 530, priced: true, left_out: 0 });
        assert_eq!(headline(&all).as_deref(), Some("about $5.30"));
        // A model with no price and a turn that did not say its model are left out, counted in tokens, and the amount says so.
        let some = worth([(Some("claude-sonnet-5-5"), &sonnet), (Some("acme-1"), &odd), (None, &odd)]);
        assert_eq!(some, Worth { cents: 320, priced: true, left_out: 3_000 });
        assert_eq!(headline(&some).as_deref(), Some("at least $3.20"));
        // Nothing that could be priced: no amount. Nothing used: none either.
        let none = worth([(Some("acme-1"), &odd)]);
        assert_eq!(none, Worth { cents: 0, priced: false, left_out: 1_500 });
        assert_eq!(headline(&none), None);
        assert_eq!(headline(&worth([])), None);
        // Priced, and less than a cent.
        let little = worth([(Some("claude-haiku-5-5"), &usage(1_000, 0, 0))]);
        assert_eq!(little, Worth { cents: 0, priced: true, left_out: 0 });
        assert_eq!(headline(&little).as_deref(), Some("under $0.01"));
    }

    #[test]
    fn the_tooltip_says_it_is_not_a_bill_and_what_is_left_out_and_that_the_prices_are_old() {
        let read = days_from_civil(READ_ON.0, READ_ON.1, READ_ON.2);
        let plain = "What these tokens would cost at the vendors' public API prices. A plan can cost you less. This is not your bill.";
        assert_eq!(tip(noon(read + 3), &[]), plain);
        assert_eq!(tip(noon(read + 180), &[]), plain);
        assert_eq!(
            tip(noon(read + 181), &[]),
            format!("{plain} The prices were read on 2026-10-17, more than 180 days ago, and may have changed.")
        );
        assert_eq!(
            tip(noon(read + 3), &["acme-1".to_string(), "other".to_string()]),
            format!("{plain} Not in the amount, for it has no price: acme-1, other.")
        );
    }
}
