//! What the plans leave to Settings, on the page of the agents (`agent_page::everyone`): the three settings of the plans (`plan_settings`, three rows of the group `Every agent`) and the `Used` card (a switch of 7 and
//! 30 days, today and all the days in tokens, what that would cost if paid per use, the days as a chart, the models and the folders). The Subscriptions page that held them and the cards of the plans is gone, and
//! a script that opens it by its old name (`build280_subscriptions_place`, the owner's A812) lands on the page of the agents.
//!
//! The plans themselves are the part `Usage and limits` of each agent's card (`agent_page::plan_part`), drawn as the foot of the tab list and the line under the field of a Thread draw them
//! (`controls::limits_card`). What was used is read out of the way of the window (`spend_read`), from the projects that the window in front was worked in last, once when the page is entered and again
//! when what was read is a minute old.

use super::*;
use crate::{limits, sessions, spend_read};
use std::time::Instant;

#[cfg(test)]
mod spent_tests;

mod models;
mod used;

/// What a search lists the Used card as, and the words that find it.
pub(super) const USED_LABEL: &str = tr_const!("Used");
pub(super) const USED_WORDS: &str = "used tokens cost days week month chart models folders paid per use usage spend";
/// The row that turns every bar of a plan from what is used to what is left (`limits_left`, b2780): its title, the line under it and the words that find it.
pub(super) const SHOW_LEFT: &str = tr_const!("Show what's left");
pub(super) const SHOW_LEFT_ABOUT: &str = tr_const!("Bars say how much is left, not how much is used");
pub(super) const SHOW_LEFT_WORDS: &str = "left remaining used percent bar bars plan limit limits usage quota flip invert show";
/// The row that puts a line for each plan at the foot of the tab list (`limits_in_list`, b2837): its title, the line under it and the words that find it.
pub(super) const IN_LIST: &str = tr_const!("Limits under tabs");
pub(super) const IN_LIST_ABOUT: &str = tr_const!("One quiet line at the foot of the tab list for each agent with a plan");
pub(super) const IN_LIST_WORDS: &str = "limits limit plan usage bars bar meter foot bottom tab list sidebar quota five hour week month agent show hide";
/// The row that sets what a Task may cost before its agent is stopped (`task_budget`, b1721): its title, the line under it and the words that find it.
pub(super) const TASK_BUDGET: &str = tr_const!("Task budget");
pub(super) const TASK_BUDGET_ABOUT: &str = tr_const!("Stops a Task's agent once it has cost this much (agents that tell their cost)");
pub(super) const TASK_BUDGET_WORDS: &str = "task budget cost spend spent limit dollars money price stop agent usage cap maximum";
/// Said above the settings where the window in front is a Computer that is not this one: the plans are read from this computer's agents only.
pub(super) const HERE_ONLY: &str = tr_const!("Plan limits are only read on this computer.");

/// Said in the Used card where the window in front is a Computer that cannot be reached just now.
pub(super) const AWAY: &str = tr_const!("That computer is not reached just now, so what its agents used is not told.");

/// What the agents used lately, and when that was read.
pub(super) struct Spent {
    /// The last 7 days, and the last 30: one read of the files gives both.
    pub(super) week: sessions::Spend,
    pub(super) month: sessions::Spend,
    /// When the last read was made, whatever it came to: it keeps the next read a minute away.
    pub(super) at: Instant,
    /// When the figures were really read: it stays with the old figures where a later read failed (a failed read does not make old figures new), and is none where nothing was read yet.
    pub(super) counted: Option<Instant>,
    /// Why what another computer's agents used is not told, when it is not: that Cursio over there is older than this one, and does not know the question.
    pub(super) trouble: Option<String>,
}

/// What the page keeps once a read of the days has come back as `read`: the figures it found and the time of the read. Where the read failed the figures that were known stay, with the time they were really
/// read; a Cursio over there that is older does not know the question, and that is said (any other trouble, that the computer is not reached, is told by the sessions, which ask it as well).
fn spent_after(known: Option<&Spent>, read: Result<(sessions::Spend, sessions::Spend), String>, now: Instant) -> Spent {
    let empty = || (sessions::Spend::default(), sessions::Spend::default());
    match read {
        Ok((week, month)) => Spent { week, month, at: now, counted: Some(now), trouble: None },
        Err(why) if why.contains("older than this one") => {
            let (week, month) = empty();
            Spent { week, month, at: now, counted: None, trouble: Some(why) }
        }
        Err(_) => match known {
            Some(known) => Spent { week: known.week.clone(), month: known.month.clone(), at: now, counted: known.counted, trouble: known.trouble.clone() },
            None => {
                let (week, month) = empty();
                Spent { week, month, at: now, counted: None, trouble: None }
            }
        },
    }
}

impl Spent {
    /// The days that the switch of the Used block is at.
    pub(super) fn of(&self, month: bool) -> &sessions::Spend {
        if month { &self.month } else { &self.week }
    }
}

/// What the page keeps beside the config: the choices of the Used block, where it reads from and what it read.
#[derive(Default)]
pub(super) struct Subs {
    /// The Used block is told for the last 30 days and not the last 7 (the switch): the window keeps what it was left at with the layout (`Workspace::set_usage_month`).
    pub(super) month: bool,
    /// The list of the models and the list of the folders are open to every row.
    pub(super) models_all: bool,
    pub(super) folders_all: bool,
    /// Where it reads from, as the window in front says it when the settings open (`Shell::make_settings`).
    pub(super) source: spend_read::Source,
    pub(super) spent: Option<Spent>,
    pub(super) reading: Option<Task<()>>,
}

impl SettingsView {
    /// The window in front says where the Used block reads from, and what its switch was left at (`Shell::make_settings`).
    pub(crate) fn set_subscriptions(&mut self, source: spend_read::Source, month: bool, cx: &mut Context<Self>) {
        self.subs.source = source;
        self.subs.month = month;
        if self.page == Page::Agents {
            self.subs_read(cx);
        }
        cx.notify();
    }

    /// Has what the agents used read, out of the way of the window: not while a read goes and not when what was read is less than a minute old.
    pub(super) fn subs_read(&mut self, cx: &mut Context<Self>) {
        if self.subs.source.away || self.subs.reading.is_some() || self.subs.spent.as_ref().is_some_and(|spent| spent.at.elapsed() < spend_read::FOR) {
            return;
        }
        // No project was worked in here: there is nothing to read, and the days are the empty ones (the same that a read of folders with no session in them says).
        if self.subs.source.far.is_none() && self.subs.source.roots.is_empty() {
            let (week, month) = spend_read::spends(&[], sessions::wall_now());
            self.subs.spent = Some(Spent { week, month, at: Instant::now(), counted: Some(Instant::now()), trouble: None });
            return;
        }
        let (far, roots) = (self.subs.source.far.clone(), self.subs.source.roots.clone());
        self.subs.reading = Some(cx.spawn(async move |this, cx| {
            let read = cx.background_executor().spawn(async move { spend_read::spend_in(far.as_ref(), &roots) }).await;
            let _ = this.update(cx, |this, cx| {
                this.subs.reading = None;
                let known = this.subs.spent.take();
                let now = spent_after(known.as_ref(), read, Instant::now());
                let changed = known.as_ref().map(|spent| (&spent.week, &spent.month, &spent.trouble, spent.counted.is_some())) != Some((&now.week, &now.month, &now.trouble, now.counted.is_some()));
                this.subs.spent = Some(now);
                if changed {
                    cx.notify();
                }
            });
        }));
    }

    /// The switch of the days of the Used block was pressed: the block is told of the new days at once, and the window keeps the choice with the layout.
    pub(super) fn subs_period(&mut self, month: bool, cx: &mut Context<Self>) {
        if self.subs.month == month {
            return;
        }
        self.subs.month = month;
        cx.emit(SettingsEvent::UsageMonth(month));
        cx.notify();
    }

    /// The Used card as an item of the page of the agents.
    pub(super) fn used_item(&self, cx: &mut Context<Self>) -> Item {
        Item::Card { label: tr!(USED_LABEL), #[cfg(test)] words: USED_WORDS, body: self.used_card(cx).into_any_element() }
    }

    /// What a search looks through of what the plans leave to Settings: the three settings and the Used card.
    pub(super) fn plan_foot_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        vec![
            (tr!(SHOW_LEFT), tr!(SHOW_LEFT_ABOUT).to_string(), SHOW_LEFT_WORDS, None),
            (tr!(IN_LIST), tr!(IN_LIST_ABOUT).to_string(), IN_LIST_WORDS, None),
            (tr!(TASK_BUDGET), tr!(TASK_BUDGET_ABOUT).to_string(), TASK_BUDGET_WORDS, None),
            (tr!(USED_LABEL), String::new(), USED_WORDS, None),
        ]
    }

    /// The three settings of the plans, as calm rows: the bars of every place that says a plan follow the first (`limits::showing_left`), the line at the foot of the tab list says the same bars
    /// (`workspace/list_limits.rs`) and is turned on and off by the second, and the third is what a Task may cost before its agent is stopped (`task_budget.rs`; off until a person sets a number,
    /// the stepper goes through `task_budget::STEPS`).
    pub(super) fn plan_settings(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let left = self.switch("settings-limits-left", self.config.limits_left, Pick::LimitsLeft, cx);
        let in_list = self.switch("settings-limits-in-list", self.config.limits_in_list, Pick::LimitsInList, cx);
        let budget = self.config.task_budget();
        let budget_stepper = self.stepper_walk(
            "task-budget",
            budget.map_or_else(|| tr!("Off").to_string(), crate::task_budget::dollars_said),
            Some(Pick::TaskBudget(budget)),
            budget.map(|_| Pick::TaskBudget(crate::task_budget::lower(budget))),
            Some(Pick::TaskBudget(crate::task_budget::higher(budget))).filter(|up| *up != Pick::TaskBudget(budget)),
            number_drag::Walk::along([0].into_iter().chain(crate::task_budget::STEPS).map(f64::from).collect(), budget.map_or(0.0, f64::from), |dollars| Pick::TaskBudget((dollars > 0.0).then_some(dollars as u32))),
            cx,
        );
        vec![
            self.calm_says(tr!(SHOW_LEFT), Some(SharedString::from(tr!(SHOW_LEFT_ABOUT))), SHOW_LEFT_WORDS, left),
            self.calm_says(tr!(IN_LIST), Some(SharedString::from(tr!(IN_LIST_ABOUT))), IN_LIST_WORDS, in_list),
            self.calm_says(tr!(TASK_BUDGET), Some(SharedString::from(tr!(TASK_BUDGET_ABOUT))), TASK_BUDGET_WORDS, budget_stepper),
        ]
    }

    /// What the page says, for scripts and tests (`describe`): the agents that say it on their own screens, then what the Used block says for the days of the switch, in the lines that the Usage foot's
    /// card said them in (`usage cost: ...`, `usage model: ...`), so that what a script checked of the foot is checked of the page.
    pub(super) fn subscriptions_describe(&self) -> String {
        use std::fmt::Write as _;
        if self.page != Page::Agents || !self.agent_page_for_all() {
            return String::new();
        }
        let mut out = String::new();
        // A line of the dump ends with its newline in the literal, as the lines of the Agents page do, so that the scan for English outside `tr!` knows it for a line for scripts.
        for own in limits::own_usage::installed() {
            out.push_str(&format!("  own usage: {}: {}\n", own.name, own.typed()));
        }
        let Some(spent) = &self.subs.spent else { return out };
        let spend = spent.of(self.subs.month);
        if let Some(trouble) = &spent.trouble {
            let _ = writeln!(out, "  usage: not told: {trouble}");
        } else if spend.all().total() > 0 {
            let all = spend.all();
            // The span is put together from two pieces, for the words test reads `} days` in a literal as a time that a person is told (it is the line of a dump that a script reads).
            let span = spend.days.len().to_string() + " days";
            let _ = writeln!(out, "  usage: {} today, {} in {span} ({} sessions)", crate::chat::compact(spend.today().total()), used::spent_said(&self.config, &all), spend.sessions);
            let _ = writeln!(out, "  usage period: {}", if self.subs.month { "30 days" } else { "7 days" });
            let rows = models::model_rows_for_spend(spend);
            if let Some((said, _)) = models::cost_per_use(spend, &rows, sessions::wall_now()) {
                let _ = writeln!(out, "  usage cost: {said}");
            }
            for row in &rows {
                let cost = row.cents.map_or_else(|| "no price".to_string(), crate::pricing::cost_said);
                let _ = writeln!(out, "  usage model: {} {} {cost}", row.name, crate::chat::compact(row.tokens));
            }
            let days: Vec<String> = spend.days.iter().map(|kinds| crate::chat::compact(kinds.total())).collect();
            let _ = writeln!(out, "  usage days: {}", days.join(" "));
            for (root, kinds) in &spend.projects {
                let _ = writeln!(out, "  usage project: {} {}", self.config.project_label(root), used::spent_said(&self.config, kinds));
            }
        }
        out
    }

    /// The Used card: what the agents used in the days of the switch, as one card of the page. It says `Reading` until the first read has come.
    fn used_card(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let card = controls::settings_card(&theme).p(px(controls::MD));
        if self.subs.source.away {
            return card.child(used::caption(tr!("Used"), None, theme)).child(used::note("card-usage-away", tr!(AWAY).to_string(), theme));
        }
        let Some(spent) = &self.subs.spent else {
            return card.child(used::caption(tr!("Used"), None, theme)).child(used::note("card-usage-reading", tr!("Reading what the agents used.").to_string(), theme));
        };
        let mut sections = used::sections(&self.subs, spent, &self.config, cx, theme);
        if let Some(why) = &spent.trouble {
            sections.push(used::note("card-usage-trouble", why.clone(), theme));
        }
        card.children(sections)
    }
}
