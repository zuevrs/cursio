//! The models of the Used block of the Subscriptions page, and the words of its money line (they were the Usage card's of the Sessions panel until `build280_subscriptions_place`): one row for
//! each model that the days used, the one that used most first, with what that comes to at the vendors' list prices where there is a price for it, and the line that says what the
//! tokens would cost if every one were paid per use, and how sure that is.

use crate::{pricing, sessions};
use std::collections::HashMap;
use std::time::SystemTime;

/// The most models that the Used block names, one to a row; the others are one line, "and N more".
pub(super) const MODELS_SHOWN: usize = 4;
pub(super) const PAID_PER_USE: &str = tr_const!("if paid per use");
pub(super) const PAID_PER_USE_TITLE: &str = tr_const!("If paid per use");

/// A model of the Models rows: what it is called, what it used, and what that comes to at list prices where there is a price for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ModelRow {
    /// The name said short (`sonnet 5.5`), or `other` for the turns that said no model.
    pub(super) name: String,
    /// Every id that this row is of: one model is one row whatever date or route its id ends in. None for the row of `other`.
    pub(super) ids: Vec<String>,
    pub(super) tokens: u64,
    /// The price at the list, in cents; none when any of what the row is of has no price.
    pub(super) cents: Option<u64>,
}

impl ModelRow {
    /// What a tooltip says under the name: the ids that the agents wrote, or what `other` is.
    pub(super) fn said_of(&self) -> String {
        if self.ids.is_empty() {
            tr!("Turns that did not say which model they ran on.").to_string()
        } else {
            self.ids.join(", ")
        }
    }
}

/// What the models of the days used and what was reported for each in nanodollars.
pub(super) fn model_rows_for_spend(spend: &sessions::Spend) -> Vec<ModelRow> {
    let mut reported_nanos: HashMap<Option<String>, u64> = HashMap::new();
    let all = spend.all();
    for (product, nanos) in [
        (sessions::Product::Cursor, all.cursor_cost_nanos),
        (sessions::Product::OpenCode, all.opencode_cost_nanos),
        (sessions::Product::Gemini, all.gemini_cost_nanos),
        (sessions::Product::Dsh, all.dsh_cost_nanos),
    ] {
        if nanos > 0 {
            let key = Some(product.name().to_string());
            let entry = reported_nanos.entry(key).or_insert(0);
            *entry = entry.saturating_add(nanos);
        }
    }
    let mut rows = model_rows(&spend.models);
    for row in &mut rows {
        if row.cents.is_none()
            && let Some(id) = row.ids.first()
            && let Some(&nanos) = reported_nanos.get(&Some(id.clone()))
            && nanos > 0
        {
            row.cents = Some((nanos + 5_000_000) / 10_000_000);
        }
    }
    rows
}

/// The models of the days as rows, the one that used most first. Ids that are said the same short are one row; the turns that said no
/// model are the row `other`, which never gets the name of a model, and is last where it ties.
pub(super) fn model_rows(models: &[sessions::ByModel]) -> Vec<ModelRow> {
    let mut rows: Vec<ModelRow> = Vec::new();
    for part in models {
        let (name, id) = match &part.model {
            Some(id) => {
                let short = match id.as_str() {
                    "Cursor Agent" | "OpenCode" | "Gemini CLI" | "dsh" => id.clone(),
                    _ => pricing::short_name(id),
                };
                (short, Some(id.clone()))
            }
            None => ("other".to_string(), None),
        };
        let cents = id.as_deref().and_then(|id| pricing::cost_cents(id, &part.usage));
        match rows.iter_mut().find(|row| row.name == name && row.ids.is_empty() == id.is_none()) {
            Some(row) => {
                row.tokens = row.tokens.saturating_add(part.usage.total());
                row.cents = row.cents.zip(cents).map(|(sum, more)| sum.saturating_add(more));
                row.ids.extend(id);
            }
            None => rows.push(ModelRow { name, ids: id.into_iter().collect(), tokens: part.usage.total(), cents }),
        }
    }
    rows.sort_by(|a, b| {
        b.tokens.cmp(&a.tokens).then_with(|| a.ids.is_empty().cmp(&b.ids.is_empty())).then_with(|| a.name.cmp(&b.name))
    });
    rows
}


/// The money line: the amount that `pricing::headline` says (`about $7.82`, `at least $7.82`, `under $0.01`) as the start of a sentence.
fn paid_per_use(headline: &str) -> String {
    let mut letters = headline.chars();
    let first = letters.next().map(|letter| letter.to_uppercase().collect::<String>()).unwrap_or_default();
    format!("{first}{} {}", letters.as_str(), tr!(PAID_PER_USE))
}

/// What the tokens come to, as the money line says it, and what its tooltip says: about what it would cost if every token were paid per
/// use, at the prices that the vendors list (`pricing`), as sure as it is, and which models are not in it. None where no model has a price.
pub(super) fn cost_per_use(spend: &sessions::Spend, rows: &[ModelRow], now: SystemTime) -> Option<(String, String)> {
    let mut worth = pricing::worth(spend.models.iter().map(|part| (part.model.as_deref(), &part.usage)));
    for row in rows {
        if let Some(cents) = row.cents
            && row
                .ids
                .first()
                .is_some_and(|id| pricing::cost_cents(id, &sessions::Usage { fresh: 1_000, out: 1_000, cached: 0, ..Default::default() }).is_none())
        {
            worth.cents = worth.cents.saturating_add(cents);
            worth.priced = true;
            worth.left_out = worth.left_out.saturating_sub(row.tokens);
        }
    }
    let amount = pricing::headline(&worth)?;
    let unpriced: Vec<String> = rows.iter().filter(|row| row.cents.is_none()).map(|row| row.name.clone()).collect();
    Some((paid_per_use(&amount), pricing::tip(now, &unpriced)))
}

/// What a token is, for someone who has not met the word: the tooltip of every figure that counts them. `place` is the computer the
/// agents are on when it is not this one.
pub(super) fn tokens_tip(place: Option<&str>) -> (String, String) {
    (
        tr!("Tokens").to_string(),
        tr_f!(
            "Agents read and write in small pieces of text, about three quarters of a word each. This counts those pieces, for the agents in your projects on {}.",
            place.unwrap_or(tr!("this computer"))
        ),
    )
}

/// What the page says under the figures when the days are not whole from their first (`Spend::from`): the agents whose use only Cursio keeps are counted from the day, `Nov 12`.
pub(super) fn counted_from(day: i64) -> String {
    let (_, month, date) = crate::zone::civil_from_days(day);
    let day = tr_f!("{month} {date}", month = crate::schedule_words::short_month(month), date = date);
    tr_f!("Agents that keep no record of their own are counted from {day}", day = day)
}

/// The caption over the figure of all the days: `Last 7 days`.
pub(super) fn last_days(days: usize) -> String {
    // words-allow: the length of the usage window (7 or 30 days), not how long ago anything was
    tr_f!("Last {days} days", days = days)
}


#[cfg(test)]
mod tests {
    use super::*;

    /// The day that the note names is the calendar day of the number that `Spend::from` holds (day 20,000 was the fourth of October 2024), and the note is written in each language of the window.
    #[test]
    fn the_note_of_a_cut_names_the_calendar_day_of_the_day_number() {
        assert!(counted_from(20_000).ends_with("Oct 4"), "{}", counted_from(20_000));
        assert!(counted_from(20_030).ends_with("Nov 3"), "{}", counted_from(20_030));
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        assert!(counted_from(20_030).ends_with("3 ноября"), "{}", counted_from(20_030));
    }

    #[test]
    fn the_money_line_begins_with_a_capital_and_ends_with_how_it_would_be_paid() {
        assert_eq!(paid_per_use("at least $7.82"), "At least $7.82 if paid per use");
        assert_eq!(paid_per_use("about $4.60"), "About $4.60 if paid per use");
        assert_eq!(paid_per_use("under $0.01"), "Under $0.01 if paid per use");
        assert_eq!(paid_per_use(""), " if paid per use");
        assert_eq!(PAID_PER_USE_TITLE.to_lowercase(), PAID_PER_USE);
    }

    #[test]
    fn the_tokens_tip_names_the_computer_it_is_of_and_says_this_one_when_it_is_this_one() {
        let (title, here) = tokens_tip(None);
        assert_eq!(title, "Tokens");
        assert!(here.ends_with("in your projects on this computer."), "{here}");
        let (_, there) = tokens_tip(Some("devbox"));
        assert!(there.ends_with("in your projects on devbox."), "{there}");
        assert!(!there.contains("this computer"));
        assert_eq!(last_days(7), "Last 7 days");
        assert_eq!(last_days(30), "Last 30 days");
    }


    #[test]
    fn new_agents_with_tokens_show_by_display_name_with_no_dollar_and_agents_with_nothing_are_not_listed() {
        use std::path::PathBuf;
        use std::time::Duration;
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(20_000 * 86_400 + 12 * 3600);
        let root: PathBuf = "/work/app".into();
        let rows = [
            sessions::Used {
                product: sessions::Product::Cursor,
                root: root.clone(),
                at: now - Duration::from_secs(60),
                usage: sessions::Usage { fresh: 8_000, out: 2_000, cached: 0, ..Default::default() },
                models: Vec::new(),
                cost_nanos: 0,
            },
            sessions::Used {
                product: sessions::Product::Gemini,
                root: root.clone(),
                at: now - Duration::from_secs(120),
                usage: sessions::Usage { fresh: 4_000, out: 1_000, cached: 0, ..Default::default() },
                models: Vec::new(),
                cost_nanos: 0,
            },
            // OpenCode and dsh with zero tokens are not listed.
            sessions::Used {
                product: sessions::Product::OpenCode,
                root: root.clone(),
                at: now - Duration::from_secs(180),
                usage: sessions::Usage::default(),
                models: Vec::new(),
                cost_nanos: 0,
            },
            sessions::Used {
                product: sessions::Product::Dsh,
                root,
                at: now - Duration::from_secs(240),
                usage: sessions::Usage::default(),
                models: Vec::new(),
                cost_nanos: 0,
            },
        ];
        let spend = sessions::spend(&rows, now, 0, 7);
        let mrows = model_rows(&spend.models);
        assert_eq!(mrows.len(), 2);
        assert_eq!(mrows[0].name, "Cursor Agent");
        assert_eq!(mrows[0].tokens, 10_000);
        assert_eq!(mrows[0].cents, None, "tokens-only row has no dollar amount (never $0.00)");
        assert_eq!(mrows[1].name, "Gemini CLI");
        assert_eq!(mrows[1].tokens, 5_000);
        assert_eq!(mrows[1].cents, None, "tokens-only row has no dollar amount (never $0.00)");
        assert!(cost_per_use(&spend, &mrows, now).is_none(), "no dollar line when only unpriced tokens are known");
    }

    #[test]
    fn reported_cost_appears_on_the_row_and_in_today_7_days_and_30_days_sums_while_zero_cost_shows_no_dollar() {
        use std::path::PathBuf;
        use std::time::Duration;
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(20_000 * 86_400 + 12 * 3600);
        let root: PathBuf = "/work/app".into();
        let rows = [
            // Today: OpenCode reports $0.42 (420_000_000 nanos).
            sessions::Used {
                product: sessions::Product::OpenCode,
                root: root.clone(),
                at: now - Duration::from_secs(60),
                usage: sessions::Usage { fresh: 9_000, out: 3_000, cached: 0, ..Default::default() },
                models: Vec::new(),
                cost_nanos: 420_000_000,
            },
            // 3 days ago (in 7-day window): dsh reports $0.18 (180_000_000 nanos).
            sessions::Used {
                product: sessions::Product::Dsh,
                root: root.clone(),
                at: now - Duration::from_secs(3 * 86_400 + 60),
                usage: sessions::Usage { fresh: 5_000, out: 1_000, cached: 0, ..Default::default() },
                models: Vec::new(),
                cost_nanos: 180_000_000,
            },
            // 15 days ago (in 30-day window): Cursor Agent reports $0.30 (300_000_000 nanos).
            sessions::Used {
                product: sessions::Product::Cursor,
                root: root.clone(),
                at: now - Duration::from_secs(15 * 86_400 + 60),
                usage: sessions::Usage { fresh: 10_000, out: 2_000, cached: 0, ..Default::default() },
                models: Vec::new(),
                cost_nanos: 300_000_000,
            },
            // Gemini CLI reports tokens only (0 cost) -> no dollar on its row, never $0.00.
            sessions::Used {
                product: sessions::Product::Gemini,
                root,
                at: now - Duration::from_secs(120),
                usage: sessions::Usage { fresh: 4_000, out: 1_000, cached: 0, ..Default::default() },
                models: Vec::new(),
                cost_nanos: 0,
            },
        ];

        let week = sessions::spend(&rows, now, 0, 7);
        let month = sessions::spend(&rows, now, 0, 30);

        // Today, 7 days, and 30 days sums include reported costs.
        let prices = [None, None, None];
        let today_cost = week.today().cost(prices).expect("today has reported cost");
        assert!((today_cost - 0.42).abs() < 1e-6, "today cost: {today_cost}");
        let week_cost = week.all().cost(prices).expect("7 days has reported cost");
        assert!((week_cost - 0.60).abs() < 1e-6, "7d cost: {week_cost}");
        let month_cost = month.all().cost(prices).expect("30 days has reported cost");
        assert!((month_cost - 0.90).abs() < 1e-6, "30d cost: {month_cost}");

        // Row cents and cost_per_use headline for 7 days and 30 days.
        let week_rows = model_rows_for_spend(&week);
        let opencode_row = week_rows.iter().find(|r| r.name == "OpenCode").expect("OpenCode row");
        assert_eq!(opencode_row.cents, Some(42));
        assert_eq!(pricing::cost_said(opencode_row.cents.unwrap()), "$0.42");
        let dsh_row = week_rows.iter().find(|r| r.name == "dsh").expect("dsh row");
        assert_eq!(dsh_row.cents, Some(18));
        let gemini_row = week_rows.iter().find(|r| r.name == "Gemini CLI").expect("Gemini CLI row");
        assert_eq!(gemini_row.cents, None, "zero/absent cost never shows $0.00");

        let (week_headline, _) = cost_per_use(&week, &week_rows, now).expect("7d headline");
        assert_eq!(week_headline, "At least $0.60 if paid per use");

        let month_rows = model_rows_for_spend(&month);
        let (month_headline, _) = cost_per_use(&month, &month_rows, now).expect("30d headline");
        assert_eq!(month_headline, "At least $0.90 if paid per use");

        // The edge of a window: a session of 6 days ago is the last day of the 7 and one of 7 days ago is the first that is left out; the same at 29 and 30 for the month.
        let edge = |days_ago: u64, cost_nanos: u64| sessions::Used {
            product: sessions::Product::OpenCode,
            root: "/work/app".into(),
            at: now - Duration::from_secs(days_ago * 86_400 + 60),
            usage: sessions::Usage { fresh: 1_000, out: 100, cached: 0, ..Default::default() },
            models: Vec::new(),
            cost_nanos,
        };
        let edges = [edge(6, 60_000_000), edge(7, 50_000_000), edge(29, 7_000_000), edge(30, 3_000_000)];
        let cost_in = |days: usize| sessions::spend(&edges, now, 0, days).all().cost(prices).expect("the sessions report a cost");
        assert!((cost_in(7) - 0.06).abs() < 1e-6, "7 days: {}", cost_in(7));
        assert!((cost_in(30) - 0.117).abs() < 1e-6, "30 days: {}", cost_in(30));
    }
}
