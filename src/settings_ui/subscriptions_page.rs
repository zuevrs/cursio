//! The Subscriptions page (`build280_subscriptions_place`, the owner's A812): the one place for what the agents' plans say, the card of the line under the field of a Thread
//! (`chat_ui/limits_strip.rs`) as a page. It has a card for each agent that has told its plan (the agent, the plan as the agent's own file words it, each window of 5 hours, of the
//! week or of the month as `N% used` over a bar, when it resets, when it was read, and Codex's refresh sign), then what the Usage foot of the Sessions panel used to hold under
//! them: `Used` (a switch of 7 and 30 days, today and all the days in tokens, what that would cost if paid per use, the days as a chart, the models and the folders).
//!
//! The cards are `controls::limits_card::body`, the very block that the popover of the line draws, so what a person reads in the Thread is what the page says (one of them is
//! asked for by one function). The numbers are read from `limits::said_for` at each frame, never kept here: the numbers that Codex says when it is asked again (the sign) are on
//! the page as soon as they come. What was used is read out of the way of the window (`spend_read`), from the projects that the window in front was worked in last, once when
//! the page is entered and again when what was read is a minute old.

use super::*;
use crate::controls::{card_kit, limits_card};
use crate::{limits, sessions, spend_read};
use std::time::Instant;

mod models;
mod used;

/// The page's one sentence: what the page is, in the words of a person who has never met a limit.
pub(super) const WHAT_IT_IS: &str = tr_const!("What each agent says of its plan: how much of each window is used and when it resets. Read from the agents\u{2019} own files and programs on this computer.");
/// What the page says while no agent has told: how an agent comes to tell.
pub(super) const NOTHING_TOLD: &str = tr_const!("Codex tells in a session; Claude Code with limits on in Tools.");
/// What a search lists the Used card as, and the words that find it.
pub(super) const USED_LABEL: &str = tr_const!("Used");
pub(super) const USED_WORDS: &str = "used tokens cost days week month chart models folders paid per use usage spend";
/// The words that find the cards of the agents.
pub(super) const PLAN_WORDS: &str = "subscription plan limits window five hour week month resets usage percent used remaining refresh";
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
/// The one line for the agents that say what they used on their own screens and whose plans nothing here reads (a card for each said the same thing again): who they are, and the door to the page that has each one's own.
pub(super) const OTHERS: &str = tr_const!("Other agents");
pub(super) const OTHERS_OPEN: &str = tr_const!("Open Agents");
pub(super) const OTHERS_WORDS: &str = "other agents own screen usage command stats";
/// Said under the cards where the window in front is a Computer that is not this one: the plans are read from this computer's agents only.
pub(super) const HERE_ONLY: &str = tr_const!("Plan limits are only read on this computer.");

/// Said in the Used card where the window in front is a Computer that cannot be reached just now.
pub(super) const AWAY: &str = tr_const!("That computer is not reached just now, so what its agents used is not told.");

/// The agents whose plans Cursio reads, in the order of their cards (`limits::Shown` holds these two, which a test pins).
pub(super) const PLAN_AGENTS: [&str; 2] = ["Claude Code", "Codex"];

/// The agents that tell nothing of themselves and are asked when a person presses the sign of their card (`limits::can_ask`, `antigravity_ask`, `cursor_ask`). Their card stands after the others': with what they said
/// once they were asked, and before that as a card of its own that says it has not been asked (`unasked_card`).
pub(super) const ASKED_AGENTS: [&str; 2] = [tr_const!("Antigravity"), tr_const!("Cursor Agent")];

/// What the agents used lately, and when that was read.
pub(super) struct Spent {
    /// The last 7 days, and the last 30: one read of the files gives both.
    pub(super) week: sessions::Spend,
    pub(super) month: sessions::Spend,
    pub(super) at: Instant,
    /// Why what another computer's agents used is not told, when it is not: that Cursio over there is older than this one, and does not know the question.
    pub(super) trouble: Option<String>,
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

/// The agents whose own programs print the limits of their plan and that the Thread asks by itself when it is at rest (`limits::ask_if_due`): Grok and omp. Their card stands only once they have said numbers, after
/// the others': a program that is not signed in or has no plan data shows nothing, and no card that says it has not been asked.
fn asked_by_the_thread() -> [&'static str; 2] {
    [crate::vendors::VendorId::Grok.spec().display_name, crate::vendors::VendorId::Omp.spec().display_name]
}

/// An agent that has told: its name and what it said, with the windows that are over already left out (`limits::said_for`).
fn told_agents() -> Vec<(&'static str, limits::Said)> {
    let by_the_thread = asked_by_the_thread();
    PLAN_AGENTS.iter().chain(ASKED_AGENTS.iter()).chain(by_the_thread.iter()).filter_map(|name| Some((*name, limits::said_for(name)?))).collect()
}

/// The agents that are asked, have said nothing (or what they said has reset) and are on this computer: each has a card with the sign that asks it. An agent that is not installed has nothing to ask.
fn unasked_agents(told: &[&str]) -> Vec<&'static str> {
    ASKED_AGENTS
        .iter()
        .copied()
        .filter(|name| !told.contains(name) && limits::can_ask_here(name))
        .collect()
}

/// What an agent used in the days that are told of, alone: none when it used nothing, or is not one whose use is counted by name.
pub(super) fn kinds_of(name: &str, all: &sessions::Kinds) -> Option<sessions::Kinds> {
    let mut only = sessions::Kinds::default();
    match sessions::Product::named(name)? {
        sessions::Product::Claude => only.claude = all.claude,
        sessions::Product::Codex => only.codex = all.codex,
        _ => return None,
    }
    (only.total() > 0).then_some(only)
}

impl SettingsView {
    /// The window in front says where the Used block reads from, and what its switch was left at (`Shell::make_settings`).
    pub(crate) fn set_subscriptions(&mut self, source: spend_read::Source, month: bool, cx: &mut Context<Self>) {
        self.subs.source = source;
        self.subs.month = month;
        if matches!(self.page, Page::Subscriptions | Page::Accounts) {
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
            self.subs.spent = Some(Spent { week, month, at: Instant::now(), trouble: None });
            return;
        }
        let (far, roots) = (self.subs.source.far.clone(), self.subs.source.roots.clone());
        self.subs.reading = Some(cx.spawn(async move |this, cx| {
            let read = cx.background_executor().spawn(async move { spend_read::spend_in(far.as_ref(), &roots) }).await;
            let _ = this.update(cx, |this, cx| {
                this.subs.reading = None;
                let (spend, trouble) = match read {
                    Ok(spend) => (spend, None),
                    // A Cursio over there that is older does not know the question, and that is said. Any other trouble (it is not reached) is told by the
                    // sessions, which ask it as well; what was known stays.
                    Err(why) if why.contains("older than this one") => ((sessions::Spend::default(), sessions::Spend::default()), Some(why)),
                    Err(_) => match this.subs.spent.take() {
                        Some(known) => ((known.week, known.month), known.trouble),
                        None => ((sessions::Spend::default(), sessions::Spend::default()), None),
                    },
                };
                let changed = this.subs.spent.as_ref().map(|spent| (&spent.week, &spent.month, &spent.trouble)) != Some((&spend.0, &spend.1, &trouble));
                this.subs.spent = Some(Spent { week: spend.0, month: spend.1, at: Instant::now(), trouble });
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

    /// The items of the Subscriptions page: its sentence, a card for each agent that has told, and the Used card. The page has no row in the list since the plans moved
    /// to the Accounts page, which draws the same cards beside each agent's accounts (`accounts_items`); this is what the plans are when they are asked for by themselves.
    pub(super) fn subscription_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items = vec![Item::About(tr!(WHAT_IT_IS))];
        if told_agents().is_empty() {
            items.push(Item::About(tr!(NOTHING_TOLD)));
        }
        items.extend(self.plan_cards().into_iter().map(|(_, card)| card));
        items.extend(self.plan_foot(cx));
        items
    }

    /// The agents that have a card of their plan, in the order the cards are drawn: the ones that told it, then the ones that are asked and have said nothing.
    pub(super) fn plan_names() -> Vec<&'static str> {
        let told = told_agents();
        let said_names: Vec<&str> = told.iter().map(|(name, _)| *name).collect();
        told.iter().map(|(name, _)| *name).chain(unasked_agents(&said_names)).collect()
    }

    /// The card of each agent that told its plan, then of each that waits to be asked, each with the agent's name.
    pub(super) fn plan_cards(&self) -> Vec<(&'static str, Item)> {
        let told = told_agents();
        let said_names: Vec<&str> = told.iter().map(|(name, _)| *name).collect();
        let mut cards: Vec<(&'static str, Item)> = Vec::new();
        for (name, said) in told {
            cards.push((name, Item::Card { label: name, #[cfg(test)] words: PLAN_WORDS, body: self.plan_card(name, said).into_any_element() }));
        }
        for name in unasked_agents(&said_names) {
            cards.push((name, Item::Card { label: name, #[cfg(test)] words: PLAN_WORDS, body: self.unasked_card(name).into_any_element() }));
        }
        cards
    }

    /// What follows the cards of the plans: where the figures are read from, the line for the agents that say it on their own screens, the three settings and the Used card.
    pub(super) fn plan_foot(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items = Vec::new();
        if self.subs.source.place.is_some() {
            items.push(Item::About(tr!(HERE_ONLY)));
        }
        items.extend(self.others_row(cx));
        items.extend(self.plan_settings(cx));
        items.push(Item::Card { label: tr!(USED_LABEL), #[cfg(test)] words: USED_WORDS, body: self.used_card(cx).into_any_element() });
        items
    }

    /// What a search looks through in `plan_foot`: the three settings and the Used card (the line for the other agents is a pointer, and a pointer is not listed).
    pub(super) fn plan_foot_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        vec![
            (tr!(SHOW_LEFT), tr!(SHOW_LEFT_ABOUT).to_string(), SHOW_LEFT_WORDS, None),
            (tr!(IN_LIST), tr!(IN_LIST_ABOUT).to_string(), IN_LIST_WORDS, None),
            (tr!(TASK_BUDGET), tr!(TASK_BUDGET_ABOUT).to_string(), TASK_BUDGET_WORDS, None),
            (tr!(USED_LABEL), String::new(), USED_WORDS, None),
        ]
    }

    /// The agents that say what they used on their own screen and whose plans nothing here reads (b4767): ONE line that names them and takes you to the Agents page, where each has the door to its screen
    /// (a card for each said the same thing four times). Nothing is read from them or asked of them.
    fn others_row(&self, cx: &mut Context<Self>) -> Option<Item> {
        let own = limits::own_usage::installed();
        if own.is_empty() {
            return None;
        }
        let names: Vec<&str> = own.iter().map(|one| one.name).collect();
        let open = named(
            widgets::button("subscriptions-others-open", tr!(OTHERS_OPEN), Kind::Quiet, self.theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.go(Page::Agents, window, cx))),
            || "subscriptions-others-open".to_string(),
        );
        let hint = SharedString::from(tr_f!("{names} say it on their own screens", names = names.join(", ")));
        // A calm row is a row; if it were ever anything else the line is left out of the page, and the page is not lost for it.
        let Item::Row(row) = self.calm_says(tr!(OTHERS), Some(hint), OTHERS_WORDS, open) else { return None };
        Some(Item::Pointer(row))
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

    /// What the page says, for scripts and tests (`describe`): each plan that was told, then what the Used block says for the days of the switch, in the lines that the Usage foot's card said
    /// them in (`usage cost: ...`, `usage model: ...`), so that what a script checked of the foot is checked of the page.
    pub(super) fn subscriptions_describe(&self) -> String {
        use std::fmt::Write as _;
        if !matches!(self.page, Page::Subscriptions | Page::Accounts) {
            return String::new();
        }
        let mut out = String::new();
        // The figures as the bars say them; where they say what is left the line says so once at its end.
        let percent = |part: &Option<limits::Part>| part.as_ref().map_or_else(|| "-".to_string(), |part| format!("{}%", part.shown_percent()));
        let left = if limits::showing_left() { " shown-as-left" } else { "" };
        let told = told_agents();
        let said_names: Vec<&str> = told.iter().map(|(name, _)| *name).collect();
        let unasked = unasked_agents(&said_names);
        // An agent that has not been asked has no figure to give: it has the line of a told one, with a dash for each window.
        let nothing: Option<limits::Part> = None;
        let told_figures = told.iter().map(|(name, said)| (*name, [&said.five, &said.week, &said.month]));
        for (name, [five, week, month]) in told_figures.chain(unasked.iter().map(|name| (*name, [&nothing; 3]))) {
            let _ = writeln!(out, "  subscription: {name}: 5h {}, week {}, month {}{left}", percent(five), percent(week), percent(month));
        }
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
            let _ = writeln!(out, "  usage: {} today, {} in {span} ({} sessions)", sessions::tokens_said(spend.today().total()), used::spent_said(&self.config, &all), spend.sessions);
            let _ = writeln!(out, "  usage period: {}", if self.subs.month { "30 days" } else { "7 days" });
            let rows = models::model_rows_for_spend(spend);
            if let Some((said, _)) = models::cost_per_use(spend, &rows, sessions::wall_now()) {
                let _ = writeln!(out, "  usage cost: {said}");
            }
            for row in &rows {
                let cost = row.cents.map_or_else(|| "no price".to_string(), crate::pricing::cost_said);
                let _ = writeln!(out, "  usage model: {} {} {cost}", row.name, sessions::tokens_said(row.tokens));
            }
            let days: Vec<String> = spend.days.iter().map(|kinds| sessions::tokens_said(kinds.total())).collect();
            let _ = writeln!(out, "  usage days: {}", days.join(" "));
            for (root, kinds) in &spend.projects {
                let _ = writeln!(out, "  usage project: {} {}", self.config.project_label(root), used::spent_said(&self.config, kinds));
            }
        }
        out
    }

    /// What a search looks through on this page: the cards' words, the three settings and the Used card.
    pub(super) fn subscriptions_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let mut found: Vec<(&'static str, String, &'static str, Option<&'static str>)> = Self::plan_names().into_iter().map(|name| (name, String::new(), PLAN_WORDS, None)).collect();
        found.extend(self.plan_foot_searchable());
        found
    }

    /// The card of one agent: the block of `limits_card::body` that the popover of the line draws, on the page's own card, with what the agent used in the days of the switch as
    /// its last line.
    fn plan_card(&self, name: &'static str, said: limits::Said) -> gpui_kit::Div {
        let theme = self.theme;
        let shown = limits::shown();
        let told = shown.of(name);
        let updated = told.and_then(|told| limits_card::updated_words(told.seen_at, limits::now()));
        let plan = told.and_then(|told| told.plan.clone());
        let ask = limits::can_ask(name).then(|| limits::ask_state_for(name));
        let stem = format!("card-subscriptions-{}", probe::slug(name, || "agent".to_string()));
        let tail: Vec<AnyElement> = ask.iter().map(|ask| limits_card::sign(&stem, name, *ask == limits::Ask::Asking, Tone::Card, theme)).collect();
        let used = self.subs.spent.as_ref().and_then(|spent| {
            let spend = spent.of(self.subs.month);
            let kinds = kinds_of(name, &spend.all())?;
            Some(used::agent_line(&self.config, &kinds, spend.days.len()))
        });
        let mark = crate::welcome_ui::agent_tile(theme, name, card_kit::TILE, None).into_any_element();
        let body = limits_card::body(limits_card::Facts { name, said: &said, updated, ask, plan, used }, mark, tail, &stem, Tone::Card, &theme);
        controls::settings_card(&theme).p(px(controls::MD)).child(named(body, move || stem))
    }

    /// The card of an agent that is asked and has said nothing: its head with the sign that asks it, and one line that says what the sign does. While it is asked, and when asking went wrong, the head says
    /// so as the head of any card does; once it has said something the card is `plan_card` as the others are.
    fn unasked_card(&self, name: &'static str) -> gpui_kit::Div {
        let theme = self.theme;
        let ask = limits::ask_state_for(name);
        let stem = format!("card-subscriptions-{}", probe::slug(name, || "agent".to_string()));
        let sign = limits_card::sign(&stem, name, ask == limits::Ask::Asking, Tone::Card, theme);
        let mark = crate::welcome_ui::agent_tile(theme, name, card_kit::TILE, None).into_any_element();
        let body = limits_card::unasked(name, &ask, mark, vec![sign], &stem, &theme);
        controls::settings_card(&theme).p(px(controls::MD)).child(named(body, move || stem))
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
