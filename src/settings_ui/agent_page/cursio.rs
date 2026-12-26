//! The parts of the page of one agent that are about how Cursio stands in it (`agent_page`). The frame `Cursio in <Agent>` that the page always shows holds how far Cursio is set up in the
//! agent (its hooks and skill, with the one button that sets them up or takes them out), what is wrong with how it stands, and how it opens; for omp one line more, `Context breakdown`, the
//! optional extension that has a Thread show what omp's context is made of, which only a press puts in and the first press only reads (`agents_page::context`). The group `How Cursio uses it`, the first behind
//! the fold of the page, holds the rest, as rows of the kit (`more`): the status, the level of Cursio's tools that Threads of this agent are given, what a helper it starts may do, whether and
//! where it stands in the `+` menu (one row: a switch and two arrows), the model for small jobs and how it comes back after a restart. Its accounts are a part of the card of their own (`accounts_part`);
//! the menu of the account is in the head of the page.
//!
//! The level of the tools is a word of the person's own table for the agent (`Pick::AgentStart`, `StartWord::Tools`): nothing of the agent's files is written for it, and the hooks
//! and the skill are what `setup_change` always wrote. Which agent a new Thread starts with is not here: it is one choice for all of them (`everyone`).

use super::*;
use crate::accounts;
use crate::agent_page::cursio as model;
use crate::agent_page::hearing::Hearing;
use crate::config::{ChatTools, StartWord};
use crate::config_edit::Pick;
use crate::settings_ui::agents_page::context;
use crate::vendors::restart_words::Rule;

/// The head of the frame: a row of the table with the hole `{name}`, kept in a constant so that its English can be filled in by hand (`diagnostics_page::kept_told`).
const CURSIO_IN: &str = tr_const!("Cursio in {name}");

/// What the line of hooks and skill says and offers: one fact, drawn by the line and said by the dump.
struct HooksLine {
    /// How far Cursio is set up in the agent, in a word, or what is being done now.
    word: &'static str,
    /// Quiet lines under the title: what is missing, why it was left alone, what the agent has no need of, and what the last press came to.
    says: Vec<(String, Hsla)>,
    /// The button that finishes the setting up is offered: nothing is set up, or part of it is.
    set_up: bool,
    /// The button that takes Cursio's part out is offered.
    take_out: bool,
}

impl SettingsView {
    /// The frame `Cursio in <Agent>` that the page always shows: how far Cursio is set up in the agent, with the one button that sets it up or takes it out, what is wrong with how it stands
    /// that the head does not say, and, for Claude Code, whether a Thread asks it for a summary of each thought. How the agent opens is the first line of the frame before it, `How it starts`. None for
    /// an agent that has none of these.
    pub(super) fn frame_cursio(&self, row: &Listed<'_>, cx: &mut Context<Self>) -> Option<Item> {
        // Whether Cursio has heard a pane of the agent tell how it stands (`Heard 2m ago`, `Not heard yet`) is about the hooks, which are what tells it: it is the first of the quiet words under the title
        // of the line `Hooks and skill`.
        let heard = self.agent_heard(row.entry, self.row_stand(row.entry, &row.state, &row.line));
        let mut lines: Vec<AnyElement> = Vec::new();
        lines.extend(self.cursio_hooks_line(row, heard, cx));
        lines.extend(self.cursio_context_line(row, cx));
        lines.extend(self.cursio_health_line(row, cx));
        lines.extend(self.cursio_thinking_line(row, cx));
        if lines.is_empty() {
            return None;
        }
        #[cfg(test)]
        self.catalogue.agent_page.rows_own.set(self.catalogue.agent_page.rows_own.get() + lines.len());
        let heading = crate::settings_ui::diagnostics_page::kept_told(CURSIO_IN, "name", row.agent.title()).to_string();
        Some(self.agent_page_frame_as(heading, tr!(FRAME_CURSIO.0), FRAME_CURSIO.1, "cursio", lines))
    }

    /// The group `In Cursio` of the fold of the page: how Cursio uses the agent. The status (only for an agent that has no line of hooks and skill: the head says how the agent stands, and said it
    /// again here, a fault was written three times on one page), the level of Cursio's tools that its Threads are given, what a helper it starts may do, whether and where it stands in the `+` menu
    /// (one row), the model for small jobs and its accounts (the menu of the account is in the head of the page). A row that the agent has nothing for is not drawn.
    pub(super) fn more_cursio_rows(&self, row: &Listed<'_>, data: &Data, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let mut lines: Vec<AnyElement> = Vec::new();
        // An agent that has no line of hooks and skill (it has nothing of Cursio's to put in) keeps `Heard 2m ago` at the right of `Status`: there is no row that it describes better.
        if self.cursio_hooks_facts(row).is_none() {
            let ink = if data.status.fault { theme.warn } else { theme.text_dim };
            let heard = self.agent_heard(row.entry, self.row_stand(row.entry, &row.state, &row.line));
            let value = heard.map_or_else(|| div().into_any_element(), |heard| self.more_value("agent-page-status-value", heard));
            let status = Row { detail_name: Some("agent-page-status-says"), ..self.more_row(tr!("Status"), Some((SharedString::from(data.status.words.clone()), ink)), value) };
            lines.push(self.more_line("agent-page-status", status));
        }
        lines.push(self.cursio_tools_row(data.vendor, cx));
        lines.extend(self.cursio_helper_row(row));
        lines.extend(self.cursio_menu_row(row, cx));
        lines.extend(self.cursio_small_jobs_row(row, cx));
        lines.extend(self.cursio_restart_row(data.vendor, cx));
        lines
    }

    /// What a card says of the person's account at its vendor, as a quiet line with no control: Antigravity's, which says how Cursio reaches the program and that it reads no sign-in
    /// (`vendors::antigravity::ACCOUNT_WORDS`). It informs and is not a setting, so it is a line of words under the rows and not a row. The other cards have no such words and so no line.
    pub(super) fn cursio_account_note(&self, vendor: VendorId) -> Option<AnyElement> {
        let words = (vendor == VendorId::Antigravity).then_some(crate::vendors::antigravity::ACCOUNT_WORDS)?;
        Some(self.more_note("agent-page-account-words", tr!(words)))
    }

    /// One line of the frame with a control at its right and quiet lines of words under its title.
    pub(super) fn cursio_line(&self, name: &str, title: &'static str, says: Vec<(String, Hsla)>, control: Option<AnyElement>) -> AnyElement {
        let theme = self.theme;
        let lines: Vec<AnyElement> = says
            .into_iter()
            .enumerate()
            .map(|(at, (text, ink))| {
                let probe = if at == 0 { format!("{name}-says") } else { format!("{name}-says-{}", at + 1) };
                named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(ink).child(SharedString::from(text)), move || probe).into_any_element()
            })
            .collect();
        let own = name.to_string();
        let row = div()
            .flex_none()
            .min_h(px(crate::scale::row_height(crate::scale::Row::Listed)))
            .px(px(controls::MD))
            .py(px(crate::scale::row_pad(crate::scale::Row::Listed)))
            .flex()
            .items_center()
            .gap(px(controls::MD));
        named(
            row.child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0)).child(div().text_size(px(13.0)).text_color(theme.text).child(title)).children(lines))
                .children(control.map(|control| div().flex_none().child(control))),
            move || own,
        )
        .into_any_element()
    }

    /// The file of the project that Cursio hears the agent through, said in a few words, where its hooks stand there and not in the person's own settings (`agent_page::hearing`): the person's
    /// own settings are the usual and are not said. None too where the row is not set up, for what the row says then is not that the agent is heard.
    fn hears_through(&self, row: &Listed<'_>) -> Option<&'static str> {
        if matches!(row.line.setup, agents_page::Setup::Off | agents_page::Setup::Left(_) | agents_page::Setup::Nothing) {
            return None;
        }
        match self.agent_page_data(row.agent)?.hearing {
            Hearing::Project => Some(tr!("In the settings of this project")),
            Hearing::Local => Some(tr!("In the local settings of this project")),
            Hearing::User | Hearing::Not => None,
        }
    }

    /// How far Cursio is set up in the agent and what the buttons offer, from the same facts as the old card's row: none where the agent has nothing of Cursio's that could be put in.
    fn cursio_hooks_facts(&self, row: &Listed<'_>) -> Option<HooksLine> {
        let theme = self.theme;
        let agent = row.agent;
        let can = agents_page::can_of(agent);
        agents_page::setup_words(can, &row.line.setup)?;
        let (word, mut says) = match &row.line.setup {
            agents_page::Setup::On | agents_page::Setup::Nothing => (tr!("Is set up"), Vec::new()),
            agents_page::Setup::Off => (tr!("Not set up"), Vec::new()),
            agents_page::Setup::Part(missing) => (tr!("Partly set up"), vec![(tr_f!("Missing: {what}", what = missing.join(", ")), theme.warn)]),
            agents_page::Setup::Left(why) => (tr!("Left alone"), vec![(with_a_capital(why), theme.warn)]),
        };
        match (can.hooks, can.skill) {
            (true, false) => says.push((tr!("No skill to teach").to_string(), theme.text_dim)),
            (false, true) => says.push((tr!("It tells Cursio its status by itself").to_string(), theme.text_dim)),
            _ => {}
        }
        // Where the hooks are not in the person's own settings and Cursio hears the agent through a file of the project, the line says which: the word beside it is then the same as the head's.
        if let Some(words) = self.hears_through(row) {
            says.insert(0, (words.to_string(), theme.text_dim));
        }
        says.extend(self.setup_said(agent).iter().map(|text| (text.clone(), theme.danger)));
        // The one thing to do after a Set up that failed: its cause is above, and the press that follows it is the same button.
        if self.setup_set_up_failed(agent) {
            says.push((tr!("Fix that, then press Set up again").to_string(), theme.text_dim));
        }
        // What `Take out` would change, once it was pressed and before the press that does it: the paths, as lines of their own.
        if let Some(lines) = self.setup_looking(agent) {
            says.push((tr!("What Take out changes:").to_string(), theme.text_dim));
            says.extend(lines.iter().map(|text| (text.clone(), theme.text)));
        }
        let busy = self.setup_busy(agent);
        let word = match busy {
            Some(true) => tr!("Setting up\u{2026}"),
            Some(false) => tr!("Taking out\u{2026}"),
            None => word,
        };
        let set_up = busy.is_none() && matches!(row.line.setup, agents_page::Setup::Off | agents_page::Setup::Part(_));
        let take_out = busy.is_none() && rows::takes_out(&row.line.setup);
        Some(HooksLine { word, says, set_up, take_out })
    }

    /// The button `Set up` of Cursio's part in an agent: what it does is what the old card's did (`setup_change`), and what it does is said where it is pressed (the old row's tip of the same button).
    /// It stands in the head of the page where the head's own words are that step, and in the line `Hooks and skill` of the frame where they are not (`head_carries_set_up`): never in both.
    pub(super) fn cursio_set_up_button(&self, agent: welcome::Agent, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mut button = widgets::button("agent-page-hooks-set-up", tr!("Set up"), Kind::Secondary, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.setup_change(agent, true, cx)));
        button.interactivity().tooltip(widgets::tip(tr!("Set up"), Some(rows::set_up_tip(agents_page::can_of(agent))), None, theme));
        named(button, || "agent-page-hooks-set-up".to_string()).into_any_element()
    }

    /// Whether the head of the page draws `Set up`: it is the head's one step, which is so while the agent stands at one step and no press is at work.
    pub(super) fn head_carries_set_up(&self, row: &Listed<'_>) -> bool {
        let stand = self.agent_page_known(row).stand();
        let working = self.row_working(row.entry, &row.line);
        matches!(self.row_step(row.entry, &row.line, stand, working.is_some()), Some(Step::SetUp(_)))
    }

    /// Hooks and skill: how far Cursio is set up in the agent, in a word, with the buttons that finish it or take it out. What the buttons do is what the old card's do (`setup_change`). `heard` is
    /// whether a pane of the agent was heard to tell how it stands, which these are about: the first of the quiet words under the title.
    fn cursio_hooks_line(&self, row: &Listed<'_>, heard: Option<String>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let agent = row.agent;
        let hooks = self.cursio_hooks_facts(row)?;
        let says: Vec<(String, Hsla)> = heard.into_iter().map(|words| (words, theme.text_dim)).chain(hooks.says).collect();
        let mut buttons: Vec<AnyElement> = Vec::new();
        // Where the head of the page says that Cursio cannot hear the agent yet its door is there (`agent_page_action`), and the line does not draw a second one.
        let set_up_here = hooks.set_up && !self.head_carries_set_up(row);
        if set_up_here {
            buttons.push(self.cursio_set_up_button(agent, cx));
        }
        // `Not set up` beside `Set up` is one thing said twice: where the button of the line is that step, the button says it (what is not in place yet is under the title).
        let word_says = !(set_up_here && matches!(row.line.setup, agents_page::Setup::Off));
        if hooks.take_out && self.setup_looking(agent).is_some() {
            // The paths are under the title: the press of this button does what they say, and the other one lets them go.
            let cancel = widgets::button("agent-page-hooks-take-out-cancel", tr!("Cancel"), Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.setup_take_out_let_go(cx)));
            buttons.push(named(cancel, || "agent-page-hooks-take-out-cancel".to_string()).into_any_element());
            let sure = controls::destructive_button("agent-page-hooks-take-out-sure", tr!("Take out"), true, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.setup_take_out_sure(agent, cx)));
            buttons.push(named(sure, || "agent-page-hooks-take-out-sure".to_string()).into_any_element());
        } else if hooks.take_out {
            let mut button = widgets::button("agent-page-hooks-take-out", tr!("Take out"), Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.setup_take_out_look(agent, cx)));
            // What it removes is said where it is pressed, and not in a line under the buttons.
            button.interactivity().tooltip(widgets::tip(
                tr!(rows::TAKE_OUT),
                Some(tr!(rows::TAKE_OUT_SAYS)),
                None,
                theme,
            ));
            buttons.push(named(button, || "agent-page-hooks-take-out".to_string()).into_any_element());
        }
        let control = div()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .children(word_says.then(|| named(div().flex_none().text_size(px(13.0)).text_color(theme.text_dim).child(hooks.word), || "agent-page-hooks-value".to_string())))
            .children(buttons)
            .into_any_element();
        // words-allow: the owner's own label of the row in his design of the page (`Hooks and skill`): `hooks` is the name of the kind, as the agents' own documents say it
        Some(self.cursio_line("agent-page-hooks", tr!("Hooks and skill"), says, Some(control)))
    }

    /// What the line `Context breakdown` says and offers, for omp alone: the optional extension that has a Thread show what omp's context is made of (`agents_page::context`). None for every other
    /// agent, and for omp where it is not on this computer: there is no folder of omp's to put a file in, and the head says that omp is not here.
    fn cursio_context_facts(&self, row: &Listed<'_>) -> Option<context::Facts> {
        let breakdown = row.breakdown.as_ref()?;
        if self.row_stand(row.entry, &row.state, &row.line) == Stand::NotInstalled {
            return None;
        }
        Some(context::facts(breakdown, self.cursio_context_version(row).as_deref(), self.setup_context_record(row.agent), self.setup_context_looking()))
    }

    /// The version of the omp that is here, as the page knows it from the look at the program that it makes when it opens: none until that is back, and then no word about the version is said.
    fn cursio_context_version(&self, row: &Listed<'_>) -> Option<String> {
        self.agent_page_data(row.agent).and_then(|data| data.program.as_ref()).and_then(|program| program.version.clone())
    }

    /// What the buttons of the line are called: the one that reads what a press would change, or, once that is read, the one that does it.
    fn cursio_context_label(offer: context::Offer, confirming: bool) -> &'static str {
        match (offer, confirming) {
            (context::Offer::Install, false) => tr!("Install extension"),
            (context::Offer::Install, true) => tr!("Install"),
            (context::Offer::Update, _) => tr!("Update"),
            (context::Offer::TakeOut, _) => tr!("Take out"),
            (context::Offer::Nothing, _) => "",
        }
    }

    /// Context breakdown: how omp's optional extension stands, in a word, with the buttons that put it in or take it out. It is put in only by a press, and the first press writes nothing: it reads what the
    /// second would write and puts that under the line, with `Cancel` beside the button that does it (`setup_context_look`, `setup_context_sure`), as `Take out` of the line above does. Where
    /// the environment selects a named profile of omp, or a file at its place is somebody else's, the line says why and has no button.
    fn cursio_context_line(&self, row: &Listed<'_>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let agent = row.agent;
        let facts = self.cursio_context_facts(row)?;
        let breakdown = row.breakdown.as_ref()?;
        let around = crate::plugins::omp_context::Around { profile: breakdown.profile.clone(), version: self.cursio_context_version(row) };
        let remove = facts.offer.removes();
        let says: Vec<(String, Hsla)> = facts
            .says
            .iter()
            .map(|(text, tone)| {
                let ink = match tone {
                    context::Tone::Quiet => theme.text_dim,
                    context::Tone::Plain => theme.text,
                    context::Tone::Warn => theme.warn,
                    context::Tone::Danger => theme.danger,
                };
                (text.clone(), ink)
            })
            .collect();
        let mut buttons: Vec<AnyElement> = Vec::new();
        if facts.confirming {
            // The lines are under the title: the press of this button does what they say, and the other one lets them go.
            let cancel = widgets::button("agent-page-context-cancel", tr!("Cancel"), Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.setup_context_let_go(cx)));
            buttons.push(named(cancel, || "agent-page-context-cancel".to_string()).into_any_element());
            let label = Self::cursio_context_label(facts.offer, true);
            let act = {
                let around = around.clone();
                cx.listener(move |this, _: &ClickEvent, _, cx| this.setup_context_sure(agent, remove, around.clone(), cx))
            };
            let sure = if remove { controls::destructive_button("agent-page-context-sure", label, true, theme).on_click(act) } else { widgets::button("agent-page-context-sure", label, Kind::Secondary, theme).on_click(act) };
            buttons.push(named(sure, || "agent-page-context-sure".to_string()).into_any_element());
        } else if facts.offer != context::Offer::Nothing {
            let (probe, kind) = match facts.offer {
                context::Offer::Install => ("agent-page-context-install", Kind::Secondary),
                context::Offer::Update => ("agent-page-context-update", Kind::Secondary),
                _ => ("agent-page-context-take-out", Kind::Quiet),
            };
            let label = Self::cursio_context_label(facts.offer, false);
            let mut button = widgets::button(probe, label, kind, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.setup_context_look(remove, around.clone(), cx)));
            // What a first press does is said where it is pressed: it writes nothing.
            button.interactivity().tooltip(widgets::tip(label, Some(tr!("Shows what it would change first; nothing is written until you press again")), None, theme));
            buttons.push(named(button, move || probe.to_string()).into_any_element());
        }
        let control = div()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .child(named(div().flex_none().text_size(px(13.0)).text_color(theme.text_dim).child(facts.word), || "agent-page-context-value".to_string()))
            .children(buttons)
            .into_any_element();
        Some(self.cursio_line("agent-page-context", tr!("Context breakdown"), says, Some(control)))
    }

    /// What the page says of an agent whose own screen refused the account (`sign_in_refused`): what the agent said, as the agent's (in the warm ink, it is what stops the sign-in), and what is left to
    /// do (the quiet one). None where it refused nothing, where a check has found it ready since, and for an agent of the person's own.
    pub(in crate::settings_ui) fn refused_says(&self, entry: &catalogue::Entry, state: &State) -> Option<Vec<(String, Hsla)>> {
        let card = crate::vendors::by_name(&entry.name)?.spec();
        if entry.own || *state == State::Ready || !crate::sign_in_refused::is_refused(card.id) {
            return None;
        }
        let theme = self.theme;
        let says: Vec<(String, Hsla)> = crate::firstrun::refused_words(card).into_iter().enumerate().map(|(at, words)| (words, if at == 0 { theme.warn } else { theme.text_dim })).collect();
        (!says.is_empty()).then_some(says)
    }

    /// What is wrong with how the agent stands that the head and the hooks line do not say, in one line with the one button of its fix (`The adapter is 2.3.0, this Cursio uses 2.6.0` and
    /// `Move now`): the worst fact that the look at the computer found, as the line under the agent's old row had it. None where nothing is wrong.
    fn cursio_health_line(&self, row: &Listed<'_>, cx: &mut Context<Self>) -> Option<AnyElement> {
        // The agent's own screen refused the account and nobody has signed in with it since (`sign_in_refused`): Google's sentence as Google's, and what is left to do, in place of a line that the head would only repeat.
        if let Some(says) = self.refused_says(row.entry, &row.state) {
            return Some(self.cursio_line("agent-page-health", tr!("Sign-in"), says, None));
        }
        let stand = self.row_stand(row.entry, &row.state, &row.line);
        let (said, fix) = self.page_health(row.entry, &row.state, &row.line, stand, cx)?;
        let ink = if said.missing { self.theme.warn } else { self.theme.text_dim };
        Some(self.cursio_line("agent-page-health", crate::i18n::text(said.kind.label()), vec![(said.words, ink)], fix))
    }

    /// The settings that hold for the project of the front tab, and the general ones where no tab has a project: what the rule of the project says of the tools.
    fn cursio_view(&self) -> crate::config::project::View {
        match &self.front {
            Some(front) => self.config.for_folder(&front.root),
            None => self.config.general_view(),
        }
    }

    /// Its tools from Cursio: the level that Threads of THIS agent are given, a menu of the four levels and the entry that follows the Tools page. The words under it say where the
    /// level comes from and what lowers it (the rule of the project, the master switch).
    fn cursio_tools_row(&self, vendor: VendorId, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let tools = model::tools(vendor, &self.config, &self.cursio_view());
        let labels: Vec<SharedString> = tools.entries.iter().map(|entry| SharedString::from(entry.shown.clone())).collect();
        let levels: Vec<Option<ChatTools>> = tools.entries.iter().map(|entry| entry.level).collect();
        let (lit, this) = (tools.lit, cx.entity());
        let on_pick = move |at: usize, _: &mut Window, cx: &mut gpui_kit::App| {
            if at == lit {
                return;
            }
            if let Some(level) = levels.get(at).copied() {
                this.update(cx, |this, cx| this.pick(Pick::AgentStart(vendor.spec().key, StartWord::Tools, level.map(|level| level.word().to_string())), cx));
            }
        };
        let select = controls::select("agent-page-tools", labels, Some(lit), theme, on_pick).within(self.scroll.bounds()).stop(self.stop("agent-page-tools", cx));
        let says = (!tools.says.is_empty()).then(|| SharedString::from(tools.says.join(" ")));
        let row = Row { detail_name: Some("agent-page-tools-says"), ..self.more_row(tr!("Its tools from Cursio"), says.and_then(|says| self.more_hint(says)), select) };
        self.more_line("agent-page-tools", row)
    }

    /// `After a restart`: how the agent that ran in a pane comes back after Cursio is started again (`[agent_start.NAME] resume`, `Pick::AgentResume`): with every flag it was started with, with
    /// the flags that do not widen it, or with its session alone. The line under the row says what the rule that stands does. None for an agent that has no words for the rules to decide
    /// about (`agent_page::cursio::restart`).
    fn cursio_restart_row(&self, vendor: VendorId, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let restart = model::restart(vendor, &self.config)?;
        let labels: Vec<SharedString> = restart.entries.iter().map(|entry| SharedString::from(entry.shown.clone())).collect();
        let rules: Vec<Rule> = restart.entries.iter().map(|entry| entry.rule).collect();
        let (lit, this) = (restart.lit, cx.entity());
        let on_pick = move |at: usize, _: &mut Window, cx: &mut gpui_kit::App| {
            if at == lit {
                return;
            }
            if let Some(rule) = rules.get(at).copied() {
                this.update(cx, |this, cx| this.pick(Pick::AgentResume(vendor.spec().key, rule), cx));
            }
        };
        let select = controls::select("agent-page-restart", labels, Some(lit), theme, on_pick).within(self.scroll.bounds()).stop(self.stop("agent-page-restart", cx));
        let row = Row { detail_name: Some("agent-page-restart-says"), ..self.more_row(tr!("After a restart"), self.more_hint(restart.says), select) };
        Some(self.more_line("agent-page-restart", row))
    }

    /// What a helper that a Thread of this agent starts may do at most, by the line the agent starts with (the person's words for it included): none where the card says nothing of its
    /// power.
    fn cursio_helper_facts(&self, row: &Listed<'_>) -> Option<(&'static str, &'static str)> {
        model::helper_words(model::helper_level(&row.entry.start_line_with_starts(&self.config)))
    }

    /// A worker it starts may: the most that a helper of a Thread of this agent can do, as a quiet value, and in one line what that is.
    fn cursio_helper_row(&self, row: &Listed<'_>) -> Option<AnyElement> {
        let (short, long) = self.cursio_helper_facts(row)?;
        let says = tr_f!("{what}, at most", what = with_a_capital(long));
        let row = Row { detail_name: Some("agent-page-helper-says"), ..self.more_row(tr!("A worker it starts may"), self.more_hint(says), self.more_value("agent-page-helper-value", short)) };
        Some(self.more_line("agent-page-helper", row))
    }

    /// Opens as: a Thread or the Terminal, for an agent that can be both, with one quiet line under it of where the choice is used. The row of the old card, drawn by its own function.
    pub(super) fn cursio_opens_line(&self, row: &Listed<'_>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let thread = row.line.opens?;
        let hint = named(
            div().text_size(px(12.0)).line_height(px(17.0)).text_color(self.theme.text_dim).child(tr!("Used by its tile, the palette and its sessions; a tile can open the other way once")),
            || "agent-page-opens-says".to_string(),
        );
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .px(px(controls::MD))
                .py(px(controls::SM))
                .child(self.opens_choice(&row.entry.id, &row.entry.name, thread, cx))
                .child(hint)
                .into_any_element(),
        )
    }

    /// `Thinking summaries`, on the page of Claude Code alone: whether a new Thread asks Claude for a summary of each thought, so that its Thought rows have text (`thinking_summaries`, `acp::thinking_summaries`).
    /// Recent Claude models send a thought with no text unless they are asked, and the Thread shows a thought only where it has some. The switch writes the key at once (`Pick::ThinkingSummaries`), nothing of
    /// Claude's own files is touched, and a Thread that runs keeps what it began with. The line stands where the agent can be started as a Thread; the other agents send the text of a thought as it is.
    fn cursio_thinking_line(&self, row: &Listed<'_>, cx: &mut Context<Self>) -> Option<AnyElement> {
        if VendorId::from(row.agent) != VendorId::Claude || row.entry.kind != catalogue::Kind::Acp || row.state == State::NotFound {
            return None;
        }
        let switch = self.switch("agent-page-thinking-switch", self.config.thinking_summaries, Pick::ThinkingSummaries, cx).into_any_element();
        let says = vec![(tr!("Claude sends a summary of each thought for the Thread to show.").to_string(), self.theme.text_dim)];
        Some(self.cursio_line("agent-page-thinking-line", tr!("Thinking summaries"), says, Some(switch)))
    }

    /// The ids of the agents that the `+` menu lists here when the person has hidden none (`workspace::agent_switch::is_a_row`: the ones that can be started and that Cursio has a card for,
    /// or that the person added), in the order of the catalogue: the agents that `Place in the + menu` counts.
    fn menu_agent_ids(&self) -> Vec<String> {
        let here = |entry: &catalogue::Entry| entry.kind == catalogue::Kind::Acp && self.catalogue_state(&entry.id).can_start() && (entry.own || crate::vendors::by_name(&entry.name).is_some());
        self.catalogue_entries().iter().filter(|entry| here(entry)).map(|entry| entry.id.clone()).collect()
    }

    /// `In the + menu`: whether the `+` menu, the page of a new tab and the list of agents of a Thread list this agent, and where it stands among the agents that are here in the list that the
    /// `+` menu makes: ONE row, for the two are one decision. The switch hides the agent or shows it again; `Move up` and `Move down` put it one place before or after; `Usual order` takes the
    /// person's order off for every agent, and is there only while there is an order. The agent stays in this list of Settings, and the agent in use and the default lead the menu whatever the
    /// order says. None for an agent that is not here: nothing can be hidden or moved in a list that it is not in.
    fn cursio_menu_row(&self, row: &Listed<'_>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let entry = row.entry;
        if entry.kind != catalogue::Kind::Acp || row.state == State::NotFound {
            return None;
        }
        let menu = &self.config.agent_menu;
        let hidden = menu.is_hidden(&entry.id);
        let next = menu.with_hidden(&entry.id, !hidden);
        let shown = self.switched(
            SharedString::from("agent-page-menu-shown").into(),
            "agent-page-menu-shown".to_string(),
            !hidden,
            move |this, _, cx| this.pick(Pick::AgentMenuHidden(next.clone()), cx),
            cx,
        );
        let ids = self.menu_agent_ids();
        let place = menu.arranged(&ids).iter().position(|id| *id == entry.id);
        let mut controls_at_right: Vec<AnyElement> = Vec::new();
        if let Some(place) = place {
            if !menu.order.is_empty() {
                controls_at_right.push(
                    named(
                        widgets::button("agent-page-place-reset", tr!("Usual order"), Kind::Quiet, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                // The row is pressed anywhere to flip its switch: a press on this button is the button's alone.
                                cx.stop_propagation();
                                this.pick(Pick::AgentMenuOrder(Vec::new()), cx)
                            })),
                        || "agent-page-place-reset".to_string(),
                    )
                    .into_any_element(),
                );
            }
            // Arrows with a stem, not the chevrons of a fold: a chevron beside a switch reads as "open this". `SEND` is the kit's own `arrow-up` (`assets.rs`, the table of aliases).
            let mut arrows: Vec<(&'static str, &'static str, &'static str, Vec<String>)> = Vec::new();
            if place > 0 {
                arrows.push(("agent-page-place-up", assets::SEND, tr!("Move up"), menu.moved(&ids, &entry.id, place - 1)));
            }
            if place + 1 < ids.len() {
                arrows.push(("agent-page-place-down", assets::ARROW_DOWN, tr!("Move down"), menu.moved(&ids, &entry.id, place + 1)));
            }
            controls_at_right.extend(arrows.into_iter().map(|(name, icon, tip, order)| {
                named(
                    controls::icon_button(name, icon, theme)
                        .on(Tone::Card)
                        .tooltip(widgets::tip(tip, None, None, theme))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.pick(Pick::AgentMenuOrder(order.clone()), cx)
                        })),
                    move || name.to_string(),
                )
                .into_any_element()
            }));
        }
        let says = place.map(|place| tr_f!("Place {place} of {count}", place = place + 1, count = ids.len()));
        let control = div().flex().items_center().gap(px(controls::SM)).children(controls_at_right).child(shown.el);
        let row = Row {
            flip: Some(shown.flip),
            detail_name: Some("agent-page-menu-line-says"),
            ..self.more_row(tr!("In the + menu"), says.and_then(|says| self.more_hint(says)), control)
        };
        Some(self.more_line("agent-page-menu-line", row))
    }

    /// Model for small jobs: the model that writes the words for the window when this agent is the one, as a choice (`small_job_model`). None for an agent that is not here.
    fn cursio_small_jobs_row(&self, row: &Listed<'_>, cx: &mut Context<Self>) -> Option<AnyElement> {
        if row.entry.kind != catalogue::Kind::Acp || row.state == State::NotFound {
            return None;
        }
        let choice = self.small_job_choice(&row.entry.name, cx)?;
        let detail_name = choice.stated.then_some("settings-small-job-note");
        let line = Row { detail_name, ..self.more_row(tr!(small_job_model::TITLE), Some(choice.hint), choice.control) };
        Some(self.more_line(format!("settings-small-job-{}", choice.key), line))
    }

    /// The account menu beside the title of the part `Accounts`: a chip with the account in use, a list of the accounts with `Add account` after them. A pick of an account asks first (the line under the
    /// accounts says whom it changes); `Add account` opens the form of the part. None for an agent with no accounts and for one that is not here.
    pub(super) fn agent_page_account(&self, row: &Listed<'_>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let product = account_row::product_of(row.entry).filter(|_| row.state != State::NotFound)?;
        let base = self.catalogue.accounts.base.clone();
        let now = crate::limits::now();
        let infos = accounts::list_in(&base, Some(product), now);
        let lit = infos.iter().position(|info| info.active);
        let active = lit.map(|at| infos[at].profile.clone());
        let names: Vec<String> = infos.into_iter().map(|info| info.profile).collect();
        let mut labels: Vec<SharedString> = names.iter().map(|name| SharedString::from(name.clone())).collect();
        labels.push(SharedString::from(tr!("Add account\u{2026}")));
        let (adds, this) = (names.len(), cx.entity());
        let on_pick = move |at: usize, window: &mut Window, cx: &mut gpui_kit::App| {
            if at == adds {
                this.update(cx, |this, cx| this.account_open_form(product, true, window, cx));
            } else if let Some(name) = names.get(at).filter(|_| Some(at) != lit).cloned() {
                this.update(cx, |this, cx| this.account_switch_ask(product, &name, cx));
            }
        };
        let chip = tr_f!("Account: {name}", name = active.as_deref().unwrap_or("default"));
        let chip = controls::select("agent-page-account", labels, lit, theme, on_pick).empty(SharedString::from(chip)).stop(self.stop("agent-page-account", cx));
        // What the choice is for stands before it: the account in use is the one a new Thread of this agent starts with, and a Thread that runs keeps the one it began on.
        let for_new = named(div().flex_none().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(tr!("For new Threads"))), || "agent-page-account-for".to_string());
        Some(div().flex().items_center().gap(px(controls::SM)).child(for_new).child(chip).into_any_element())
    }

    /// The press that confirms a pick of an account in the menu of the head (`account_switch_ask`): the agent is used with that one from the next start; a refusal is said under the accounts of the part
    /// `Accounts`.
    pub(in crate::settings_ui) fn agent_page_use_account(&mut self, product: crate::sessions::Product, name: &str, cx: &mut Context<Self>) {
        let moved = accounts::use_profile_in(&self.catalogue.accounts.base, product, name, crate::limits::now());
        let outcome = match moved {
            Ok(_) => account_row::Said::Nothing(tr!("Default account changed. Project assignments and running Threads keep their accounts.").to_string()),
            Err(_) => account_row::Said::Refused(tr!("The default account stayed the same. Check folder access and try again.").to_string()),
        };
        self.catalogue.accounts.said = Some((product, outcome));
        self.catalogue_ask_status(true, cx);
        // The accounts are read again at once: the one in use is another, and so is the order of the rotation. A read that is under way began before the switch and is not shown.
        self.accounts_read_again(cx);
        cx.notify();
    }

    /// The lines of the frame `Cursio in <Agent>` for a script and a test: the heading, the hooks and skill (the word and the buttons), the chip of tools with the words under it, and
    /// what a helper may do.
    pub(super) fn agent_page_cursio_describe(&self, row: &Listed<'_>) -> String {
        let mut out = format!("    cursio: {}\n", tr_f!("Cursio in {name}", name = row.agent.title()));
        if let Some(hooks) = self.cursio_hooks_facts(row) {
            let buttons: Vec<&str> = [(hooks.set_up, tr!("Set up")), (hooks.take_out, tr!("Take out"))].into_iter().filter(|(offered, _)| *offered).map(|(_, label)| label).collect();
            out.push_str(&format!("    cursio hooks: {} | {}\n", hooks.word, if buttons.is_empty() { "none".to_string() } else { buttons.join(", ") }));
            for line in self.setup_looking(row.agent).unwrap_or_default() {
                out.push_str(&format!("    cursio take out would: {line}\n"));
            }
            if let Some(words) = self.hears_through(row) {
                out.push_str(&format!("    cursio hears: {words}\n"));
            }
        }
        if let Some(facts) = self.cursio_context_facts(row) {
            let buttons = match (facts.offer, facts.confirming) {
                (context::Offer::Nothing, _) => "none".to_string(),
                (offer, true) => format!("{}, {}", tr!("Cancel"), Self::cursio_context_label(offer, true)),
                (offer, false) => Self::cursio_context_label(offer, false).to_string(),
            };
            out.push_str(&format!("    cursio context: {} | {buttons}\n", facts.word));
            for (text, _) in &facts.says {
                out.push_str(&format!("    cursio context says: {text}\n"));
            }
        }
        let tools = model::tools(VendorId::from(row.agent), &self.config, &self.cursio_view());
        out.push_str(&format!("    cursio tools: {} | {}\n", tools.entries[tools.lit].shown, tools.says.join(" | ")));
        if let Some((short, _)) = self.cursio_helper_facts(row) {
            out.push_str(&format!("    cursio helper: {short}\n"));
        }
        if VendorId::from(row.agent) == VendorId::Claude && row.entry.kind == catalogue::Kind::Acp && row.state != State::NotFound {
            out.push_str(&format!("    cursio thinking summaries: {}\n", if self.config.thinking_summaries { "on" } else { "off" }));
        }
        if row.entry.kind == catalogue::Kind::Acp && row.state != State::NotFound {
            let menu = &self.config.agent_menu;
            out.push_str(&format!("    cursio menu: {}\n", if menu.is_hidden(&row.entry.id) { "hidden" } else { "shown" }));
            let ids = self.menu_agent_ids();
            if let Some(place) = menu.arranged(&ids).iter().position(|id| *id == row.entry.id) {
                out.push_str(&format!("    cursio place: {} of {}{}\n", place + 1, ids.len(), if menu.order.is_empty() { " (usual)" } else { "" }));
            }
        }
        out
    }
}
