//! What the Usage foot and its card say, in words and in numbers, with no window in them (`usage_foot`, `usage_card`): which limit is the
//! nearest, what the foot says beside it, how a reset and the money are worded. Each is a plain function with a test; what is drawn is
//! thin and lives in the two files that name these.
//!
//! Three small choices of the design (`design6_usage_block`, taken as its report recommends) are ONE value each, so that a change of
//! mind is one line: where the foot gives its words to the reset (`NEAR_LIMIT`), the ink of the days (`usage_card::day_ink`), and what
//! the money line says (`PAID_PER_USE`).

use super::ModelRow;
use crate::{limits, pricing, sessions};
use std::time::SystemTime;

/// From this share of a limit used, the foot stops saying `Usage` and what was used today, and says when the limit resets instead: a
/// person this near the end wants the time and no longer the total. The scale turns warm from here too (`WARM`'s share in `tint`).
pub(super) const NEAR_LIMIT: u32 = 80;
/// From this share the scale and the percent are red and not warm.
pub(super) const AT_LIMIT: u32 = 95;
/// What follows the amount in the money line of the card (`At least $7.82 if paid per use`), and the title of its tooltip.
pub(super) const PAID_PER_USE: &str = "if paid per use";
pub(super) const PAID_PER_USE_TITLE: &str = "If paid per use";

/// What an agent told of its limits, with its name.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Told {
    pub(super) name: &'static str,
    pub(super) said: limits::Said,
}

/// The windows of a plan that an agent tells of: the 5 hours, the week and, where a plan has one in the week's place (Codex on Free and Go), the month.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Window {
    Five,
    Week,
    Month,
}

impl Window {
    /// What a row of the card calls it.
    pub(super) fn label(self) -> &'static str {
        match self {
            Window::Five => "5 hours",
            Window::Week => "Week",
            Window::Month => "Month",
        }
    }

    /// What the name of its control for the scripts ends in (`card-limits-claude-5h`).
    pub(super) fn key(self) -> &'static str {
        match self {
            Window::Five => "5h",
            Window::Week => "week",
            Window::Month => "month",
        }
    }

    /// The part of `said` that is this window, when it is told.
    pub(super) fn of(self, said: &limits::Said) -> Option<&limits::Part> {
        match self {
            Window::Five => said.five.as_ref(),
            Window::Week => said.week.as_ref(),
            Window::Month => said.month.as_ref(),
        }
    }
}

/// The window of one agent that is nearer to being used up, and the earlier of them in the order of the card (5 hours, week, month) when they say the same: the rule of
/// `limits::tightest`, which does not say which window it found.
pub(super) fn tightest(said: &limits::Said) -> Option<(Window, &limits::Part)> {
    [Window::Five, Window::Week, Window::Month]
        .into_iter()
        .filter_map(|window| Some((window, window.of(said)?)))
        .reduce(|nearest, next| if next.1.percent > nearest.1.percent { next } else { nearest })
}

/// The limit of all the agents that is nearest to being used up: the one that stops the work first, which is what the foot shows. The
/// first agent when two are as far, as the list of the card has them in that order.
pub(super) struct Nearest<'a> {
    pub(super) told: &'a Told,
    pub(super) window: Window,
    pub(super) part: &'a limits::Part,
}

pub(super) fn nearest(told: &[Told]) -> Option<Nearest<'_>> {
    told.iter()
        .filter_map(|told| {
            let (window, part) = tightest(&told.said)?;
            Some(Nearest { told, window, part })
        })
        .reduce(|best, next| if next.part.percent > best.part.percent { next } else { best })
}

/// How a window says when it resets: the 5 hours by what is left of them (`resets in 1h 12m`, in the ladder of `elapsed`), the week by
/// the clock of a day (`resets Sun 21:32`), because a week is not counted in what is left.
pub(super) fn resets(window: Window, part: &limits::Part) -> String {
    match window {
        Window::Five if part.resets_in == "now" => "resets now".to_string(),
        Window::Five => format!("resets in {}", part.resets_in),
        Window::Week | Window::Month => format!("resets {}", part.at),
    }
}

/// Whether the foot still says `Usage`: it does not once the nearest limit is `NEAR_LIMIT` used, for the reset needs the room.
pub(super) fn says_usage(near: Option<&Nearest>) -> bool {
    near.is_none_or(|near| near.part.percent < NEAR_LIMIT)
}

/// What of the foot there is room for in a narrow panel: the word `Usage` goes first, and then the words after the meter; the meter, which
/// is what matters, and the chevron stay. It is a matter of counting, not of measuring (a foot that is a few points off shows its words
/// cut by `truncate`, never over the chevron): the widths are those of the text at 11 points, in design points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Fit {
    pub(super) label: bool,
    pub(super) words: bool,
}

/// The room between the foot's parts, and what the parts that are not drawn text take.
const FOOT_GAP: f32 = 8.0;
const FOOT_CHEVRON: f32 = 12.0;
const FOOT_LABEL: f32 = 33.0;
/// What a letter, a digit and the sign of a percent take, on the average.
const LETTER_W: f32 = 5.6;
const DIGIT_W: f32 = 6.4;
const PERCENT_W: f32 = 9.0;

/// How wide the meter is: its mark and scale (`fixed`), the two small gaps, and the percent counted by its digits.
pub(super) fn meter_width(fixed: f32, percent: u32) -> f32 {
    fixed + 2.0 * 5.0 + PERCENT_W + DIGIT_W * percent.to_string().len() as f32
}

/// The letters of a sentence of trouble that the foot shows before it cuts it with an ellipsis (its tip says it whole).
const TROUBLE_LEAST: f32 = 48.0;

/// Which of `Usage` (when it is wanted at all) and the words there is room for in `room` design points (what the row has inside its
/// padding; none until a frame has measured it: then all of it). `meter` is the width of the meter when there is one.
pub(super) fn fit(room: Option<f32>, label: bool, meter: Option<f32>, aside: Option<&Aside>) -> Fit {
    let wanted = Fit { label, words: aside.is_some() };
    let Some(room) = room else { return wanted };
    // A number or a time is whole or it is not there; a sentence of trouble is cut by an ellipsis once a few of its letters are left.
    let words_w = aside.map_or(0.0, |aside| match aside {
        Aside::Trouble(_) => TROUBLE_LEAST,
        Aside::Today(words) | Aside::Resets(words) => words.chars().count() as f32 * LETTER_W,
    });
    // The parts of the row, each after a gap: the word, the meter, the cell of the words (which is there, empty, when there are none), the chevron.
    let width = |fit: Fit| {
        let parts = [fit.label.then_some(FOOT_LABEL), meter, Some(if fit.words { words_w } else { 0.0 }), Some(FOOT_CHEVRON)];
        let parts: Vec<f32> = parts.into_iter().flatten().collect();
        parts.iter().sum::<f32>() + FOOT_GAP * parts.len().saturating_sub(1) as f32
    };
    [wanted, Fit { label: false, ..wanted }, Fit { label: false, words: false }]
        .into_iter()
        .find(|fit| width(*fit) <= room)
        .unwrap_or(Fit { label: false, words: false })
}

/// What the foot says after its meter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Aside {
    /// What was used today: `211k today`, or that nothing was.
    Today(String),
    /// When the nearest limit resets, once it is near.
    Resets(String),
    /// Why what another computer's agents used is not told.
    Trouble(String),
}

impl Aside {
    pub(super) fn text(&self) -> &str {
        match self {
            Aside::Today(words) | Aside::Resets(words) | Aside::Trouble(words) => words,
        }
    }
}

/// What the foot says after its meter: when the nearest limit resets once it is near (`NEAR_LIMIT`), else what was used today
/// (`today` is none when nothing was used in any of the days: the foot says nothing then), else why another computer cannot tell.
pub(super) fn aside(near: Option<&Nearest>, today: Option<u64>, trouble: Option<&str>) -> Option<Aside> {
    match (near, today, trouble) {
        (Some(near), _, _) if near.part.percent >= NEAR_LIMIT => Some(Aside::Resets(resets(near.window, near.part))),
        (_, Some(0), _) => Some(Aside::Today("nothing today".to_string())),
        (_, Some(today), _) => Some(Aside::Today(format!("{} today", sessions::tokens_said(today)))),
        (_, None, Some(trouble)) => Some(Aside::Trouble(trouble.to_string())),
        _ => None,
    }
}

/// The money line: the amount that `pricing::headline` says (`about $7.82`, `at least $7.82`, `under $0.01`) as the start of a sentence.
pub(super) fn paid_per_use(headline: &str) -> String {
    let mut letters = headline.chars();
    let first = letters.next().map(|letter| letter.to_uppercase().collect::<String>()).unwrap_or_default();
    format!("{first}{} {PAID_PER_USE}", letters.as_str())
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
        "Tokens".to_string(),
        format!(
            "Agents read and write in small pieces of text, about three quarters of a word each. This counts those pieces, for the agents in your projects on {}.",
            place.unwrap_or("this computer")
        ),
    )
}

/// What resting the pointer on the words of the foot says, as a title and a text: the tokens are said for what was used (`place` is the
/// computer they are of when it is not this one), the reset for the limit it is of, and the trouble in full.
pub(super) fn aside_tip(aside: &Aside, near: Option<&Nearest>, place: Option<&str>) -> (String, String) {
    match aside {
        Aside::Today(_) => {
            let (title, text) = tokens_tip(place);
            match place {
                Some(_) => (title, format!("{text} {}", limits_here_only())),
                None => (title, text),
            }
        }
        Aside::Resets(_) => near.map(|near| (near.told.name.to_string(), limits::left_tip(&near.told.said).unwrap_or_default())).unwrap_or_default(),
        Aside::Trouble(why) => ("Usage".to_string(), why.clone()),
    }
}

/// The caption over the figure of all the days: `Last 7 days`.
pub(super) fn last_days(days: usize) -> String {
    // words-allow: the length of the usage window (7 or 30 days), not how long ago anything was
    format!("Last {days} days")
}

/// What is said of the plan limits where a computer that is not this one is shown: they are read from the files of THIS computer's agents,
/// so no number of them is shown for another, and the foot's tip and the card say why.
pub(super) fn limits_here_only() -> &'static str {
    "Plan limits are only read on this computer."
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(percent: u32, resets_in: &str, at: &str) -> limits::Part {
        limits::Part { percent, fill: percent as f32 / 100.0, pace: limits::Pace::On, resets_in: resets_in.into(), at: at.into() }
    }

    fn said(five: Option<u32>, week: Option<u32>) -> limits::Said {
        limits::Said {
            five: five.map(|percent| part(percent, "1h 12m", "14:00")),
            week: week.map(|percent| part(percent, "3d 4h", "Sun 21:32")),
            month: None,
            resets: Some("14:00".into()),
            old: None,
        }
    }

    fn told(name: &'static str, five: Option<u32>, week: Option<u32>) -> Told {
        Told { name, said: said(five, week) }
    }

    #[test]
    fn the_nearest_limit_is_the_one_of_all_that_stops_the_work_first_and_the_first_agent_and_the_five_hours_win_a_tie() {
        let all = [told("Claude", Some(46), Some(71)), told("Codex", Some(19), Some(38))];
        let near = nearest(&all).unwrap();
        assert_eq!((near.told.name, near.window, near.part.percent), ("Claude", Window::Week, 71));
        // Another agent that is nearer takes it, whichever window it is.
        let all = [told("Claude", Some(46), Some(30)), told("Codex", Some(19), Some(88))];
        let near = nearest(&all).unwrap();
        assert_eq!((near.told.name, near.window, near.part.percent), ("Codex", Window::Week, 88));
        // Two that are as far: the first agent, as the card lists them; and within one agent the 5 hours.
        let all = [told("Claude", Some(50), Some(50)), told("Codex", Some(50), None)];
        let near = nearest(&all).unwrap();
        assert_eq!((near.told.name, near.window), ("Claude", Window::Five));
        let all = [told("Claude", None, Some(40)), told("Codex", Some(40), None)];
        assert_eq!(nearest(&all).unwrap().told.name, "Claude");
        // An agent that told no window is none, and no agent is no limit.
        assert!(nearest(&[told("Claude", None, None)]).is_none());
        assert!(nearest(&[]).is_none());
    }

    #[test]
    fn the_window_that_is_found_is_the_one_that_limits_tightest_would_give() {
        for (five, week) in [(Some(10), Some(70)), (Some(70), Some(10)), (Some(50), Some(50)), (Some(0), None), (None, Some(5)), (None, None)] {
            let said = said(five, week);
            let ours = tightest(&said).map(|(_, part)| part.percent);
            assert_eq!(ours, limits::tightest(&said).map(|part| part.percent), "{five:?} {week:?}");
        }
        // With a month told as well (Codex on Free and Go) the two still agree, and the window that is found is the month's where it is the most used.
        for (five, week, month) in [(None, None, Some(8)), (Some(10), None, Some(60)), (Some(40), Some(40), Some(40)), (None, Some(30), Some(31))] {
            let mut said = said(five, week);
            said.month = month.map(|percent| part(percent, "29d 1h", "Dec 14"));
            assert_eq!(tightest(&said).map(|(_, part)| part.percent), limits::tightest(&said).map(|part| part.percent), "{five:?} {week:?} {month:?}");
        }
        let mut month_only = said(None, None);
        month_only.month = Some(part(8, "29d 1h", "Dec 14"));
        assert_eq!(tightest(&month_only).map(|(window, _)| window), Some(Window::Month));
    }

    #[test]
    fn the_foot_gives_its_words_to_the_reset_from_eighty_percent_and_keeps_them_below() {
        let at = |percent| told("Claude", Some(percent), None);
        for (percent, usage) in [(0, true), (71, true), (79, true), (80, false), (94, false), (100, false)] {
            let told = [at(percent)];
            let near = nearest(&told);
            assert_eq!(says_usage(near.as_ref()), usage, "{percent}");
            let said = aside(near.as_ref(), Some(211_000), None).unwrap();
            if usage {
                assert_eq!(said, Aside::Today("211k today".to_string()), "{percent}");
            } else {
                assert_eq!(said, Aside::Resets("resets in 1h 12m".to_string()), "{percent}");
            }
        }
        // With no limit told the word stays and so do the tokens.
        assert!(says_usage(None));
        assert_eq!(aside(None, Some(211_000), None), Some(Aside::Today("211k today".to_string())));
    }

    #[test]
    fn the_week_is_told_by_the_clock_and_the_five_hours_by_what_is_left() {
        let all = [told("Claude", Some(40), Some(91))];
        let near = nearest(&all).unwrap();
        assert_eq!(aside(Some(&near), Some(1), None), Some(Aside::Resets("resets Sun 21:32".to_string())));
        assert_eq!(resets(Window::Five, &part(90, "35m", "14:00")), "resets in 35m");
        assert_eq!(resets(Window::Five, &part(90, "now", "14:00")), "resets now", "a countdown that is over is not 'in now'");
        assert_eq!(resets(Window::Week, &part(90, "3d 4h", "Thu 09:00")), "resets Thu 09:00");
    }

    #[test]
    fn nothing_used_yet_says_so_where_there_were_days_and_nothing_where_there_were_none() {
        assert_eq!(aside(None, Some(0), None), Some(Aside::Today("nothing today".to_string())));
        assert_eq!(aside(None, Some(999), None).unwrap().text(), "999 today");
        assert_eq!(aside(None, Some(1_234_567), None).unwrap().text(), "1.2M today");
        // No days at all, no limit, no trouble: the foot has nothing to say, and with a limit it has only the meter.
        assert_eq!(aside(None, None, None), None);
        let all = [told("Claude", Some(40), None)];
        assert_eq!(aside(nearest(&all).as_ref(), None, None), None);
        // Another computer that cannot tell says why, and a computer that can tell says what it used.
        assert_eq!(aside(None, None, Some("Cursio on me@older is older than this one")).unwrap().text(), "Cursio on me@older is older than this one");
        assert_eq!(aside(None, Some(5_000), Some("late")).unwrap().text(), "5.0k today");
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
        assert!(limits_here_only().starts_with("Plan limits") && limits_here_only().ends_with("on this computer."));
    }

    #[test]
    fn the_words_of_the_foot_have_a_tip_of_their_own_for_what_they_are() {
        let all = [told("Claude", Some(40), Some(91))];
        let near = nearest(&all).unwrap();
        // What was used is tokens, and says so, of this computer or of the one it was told for.
        let (title, text) = aside_tip(&Aside::Today("211k today".into()), Some(&near), None);
        assert_eq!(title, "Tokens");
        assert!(text.ends_with("on this computer."), "{text}");
        // Of another computer it names the computer, and says that the limits are not told for it: the foot has no meter there.
        let (_, far) = aside_tip(&Aside::Today("1k today".into()), None, Some("devbox"));
        assert!(far.contains("on devbox. Plan limits are only read on this computer."), "{far}");
        // A reset is the limit's own: the agent and each window with what is left of it.
        let (title, text) = aside_tip(&Aside::Resets("resets Sun 21:32".into()), Some(&near), None);
        assert_eq!(title, "Claude");
        assert!(text.contains("5-hour: 60% left") && text.contains("Weekly: 9% left"), "{text}");
        // Trouble is said whole where the words had to be cut.
        assert_eq!(aside_tip(&Aside::Trouble("Cursio on me@older is older than this one".into()), None, None).1, "Cursio on me@older is older than this one");
    }

    #[test]
    fn the_foot_gives_up_the_word_usage_and_then_its_words_as_the_panel_narrows_and_never_cuts_a_number() {
        // The row's room is the panel's width less the block's two insets (6) and the row's two paddings (8): 244 is the width the app
        // starts with, 180 the least of a panel. The meter is a mark of 14, a scale of 36 and a percent.
        let room = |panel: f32| Some(panel - 2.0 * 6.0 - 2.0 * 8.0);
        let meter = Some(meter_width(14.0 + 36.0, 71));
        let today_said = Aside::Today("211k today".into());
        let today = Some(&today_said);
        let all = Fit { label: true, words: true };
        assert_eq!(fit(room(244.0), true, meter, today), all);
        assert_eq!(fit(room(244.0), true, Some(meter_width(50.0, 100)), today), all, "three digits still fit the default panel");
        assert_eq!(fit(room(200.0), true, meter, today), Fit { label: false, words: true }, "the word goes before the number");
        assert_eq!(fit(room(180.0), true, meter, today), Fit { label: false, words: false }, "and then the words: never `2...`");
        // From NEAR_LIMIT there is no `Usage` and the reset needs the room: it fits the default panel, not a panel of 200.
        let resets_said = Aside::Resets("resets Sun 21:32".into());
        let resets = Some(&resets_said);
        assert_eq!(fit(room(244.0), false, meter, resets), Fit { label: false, words: true });
        assert_eq!(fit(room(200.0), false, meter, resets), Fit { label: false, words: false });
        // A foot of spend alone (no limits, so no meter) has the room for all of it down to the least panel.
        assert_eq!(fit(room(180.0), true, None, today), all);
        // A foot that has not been measured yet is drawn whole, and with nothing to say it stays without.
        assert_eq!(fit(None, true, meter, today), all);
        assert_eq!(fit(room(200.0), true, meter, None), Fit { label: true, words: false });
        // A sentence of trouble is not a number: it is cut by an ellipsis and told whole by its tip, so it keeps its place in the panels that
        // have the room for a few of its letters (a computer that is not this one has no meter).
        let trouble_said = Aside::Trouble("Cursio on me@older is older than this one".into());
        let trouble = Some(&trouble_said);
        assert_eq!(fit(room(244.0), true, None, trouble), all);
        assert_eq!(fit(room(180.0), true, None, trouble), all);
    }

    #[test]
    fn the_one_value_of_each_open_point_is_what_the_design_chose() {
        assert_eq!((NEAR_LIMIT, AT_LIMIT), (80, 95));
        const { assert!(NEAR_LIMIT < AT_LIMIT) };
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
        let mrows = super::super::model_rows(&spend.models);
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
        let week_rows = super::super::model_rows_for_spend(&week);
        let opencode_row = week_rows.iter().find(|r| r.name == "OpenCode").expect("OpenCode row");
        assert_eq!(opencode_row.cents, Some(42));
        assert_eq!(pricing::cost_said(opencode_row.cents.unwrap()), "$0.42");
        let dsh_row = week_rows.iter().find(|r| r.name == "dsh").expect("dsh row");
        assert_eq!(dsh_row.cents, Some(18));
        let gemini_row = week_rows.iter().find(|r| r.name == "Gemini CLI").expect("Gemini CLI row");
        assert_eq!(gemini_row.cents, None, "zero/absent cost never shows $0.00");

        let (week_headline, _) = cost_per_use(&week, &week_rows, now).expect("7d headline");
        assert_eq!(week_headline, "At least $0.60 if paid per use");

        let month_rows = super::super::model_rows_for_spend(&month);
        let (month_headline, _) = cost_per_use(&month, &month_rows, now).expect("30d headline");
        assert_eq!(month_headline, "At least $0.90 if paid per use");
    }
}
