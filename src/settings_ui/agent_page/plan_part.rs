//! The part of the card of one agent that says what its plan has left (`agent_page`, `agent_card::Part::Plan`): the windows it told, each as the block with its bar that the foot of the tab list and the line
//! under the field of a Thread open (`controls::limits_card::windows`, the one drawing of a plan), with when they were told and the sign that asks again where the agent can be asked. An agent whose plan is read
//! and that has told nothing yet says what stands in the way, in the words of those places; an agent that says what it used on its own screen has the word that names it and the door that starts that screen
//! (`more::more_usage_row`); an agent that has no plan to speak of has no part.
//!
//! Nothing is read or asked here that the window did not ask for already: the numbers are what `limits::said_for` holds now, and the sign is the one the other places have (`limits::ask_now`).

use super::*;
use crate::controls::limits_card;
use crate::limits::{self, at_hand, Ask};
use crate::settings_ui::agent_card::{self, Plan};
use crate::settings_ui::subscriptions_page::{HERE_ONLY, USED_LABEL};

/// The words that find the part: its name, and the words that the page of the plans was found by.
pub(in crate::settings_ui) const FRAME_PLAN: (&str, &str) = (
    tr_const!("Usage and limits"),
    "usage limits limit plan plans subscription subscriptions bars bar five hour week month used left remaining resets reset quota refresh read stats own screen",
);

impl SettingsView {
    /// What the part holds for an agent: the windows it told, what stands in the way of them, its own screen, or nothing (`agent_card::plan_of`).
    fn plan_for(&self, row: &Listed<'_>, stand: Stand) -> Plan {
        if stand == Stand::NotInstalled {
            return Plan::Nothing;
        }
        let who = row.agent.spec().display_name;
        agent_card::plan_of(limits::said_for(who).is_some(), at_hand::kind_of(who, stand == Stand::SignIn).is_some(), limits::own_usage::of(row.agent.id()).is_some())
    }

    /// The line of the dump of the card that says what its plan part holds, for a script and a test.
    pub(super) fn plan_describe(&self, row: &Listed<'_>, stand: Stand) -> String {
        format!("    plan: {}\n", self.plan_for(row, stand).word())
    }

    /// Whether the card of this agent has a plan part at all: it is here and something is known of its plan.
    pub(super) fn card_tells_plan(&self, row: &Listed<'_>) -> bool {
        let stand = self.run_stand(row.entry, self.agent_page_known(row).stand());
        self.plan_for(row, stand) != Plan::Nothing
    }

    /// Whether the card of the agent `vendor` has a plan part, where the three settings of the plans stand.
    pub(in crate::settings_ui) fn agent_tells_plan(&self, vendor: VendorId) -> bool {
        self.agent_page_lines().iter().any(|row| row.agent.id() == vendor && self.card_tells_plan(row))
    }

    /// Whether the three settings of the plans (`Show what's left`, `Limits under tabs`, `Task budget`) stand in the plan part of the cards: some agent has a plan part to hold them. Where none
    /// has, they stand in the fold More of the list of the agents, as they did, so that a person who uses only agents that tell no plan can still reach them.
    pub(in crate::settings_ui) fn plan_settings_on_cards(&self) -> bool {
        self.agent_page_lines().iter().any(|row| self.card_tells_plan(row))
    }

    /// The three settings of the plans as the last lines of the part, each in the box of its row: they hold for every agent, and stand with the plan of the one that is open.
    fn plan_setting_lines(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        self.plan_settings(cx)
            .into_iter()
            .filter_map(|item| match item {
                Item::Row(row) => {
                    let (name, lit) = (format!("agent-page-plan-setting-{}", probe::slug(crate::i18n::source(row.title), || "row".to_string())), self.agent_page_gone_to(row.title));
                    Some(named(div().w_full().flex_none().child(self.row_line(row, lit)), move || name).into_any_element())
                }
                _ => None,
            })
            .collect()
    }

    /// The three settings of the plans as the page is told of them: each stands inside the part (`plan_setting_lines`), so a search that went to one takes the page to the part, where the
    /// line is lit (`Item::Within`).
    pub(super) fn plan_setting_marks(&self) -> Vec<Item> {
        self.plan_foot_searchable()
            .into_iter()
            .filter(|(title, ..)| *title != tr!(USED_LABEL))
            .map(|(title, _detail, _words, _)| Item::Within { title, #[cfg(test)] detail: _detail, #[cfg(test)] words: _words })
            .collect()
    }

    /// The part `Usage and limits` of the card of an agent that is here, or none where nothing is known of a plan of the agent.
    pub(super) fn frame_plan(&self, row: &Listed<'_>, stand: Stand, cx: &mut Context<Self>) -> Option<Item> {
        if stand == Stand::NotInstalled {
            return None;
        }
        let theme = self.theme;
        let who = row.agent.spec().display_name;
        let said = limits::said_for(who);
        let kind = at_hand::kind_of(who, stand == Stand::SignIn);
        let mut lines: Vec<AnyElement> = Vec::new();
        let stem = format!("card-plan-{}", row.agent.spec().key);
        // The sign that asks again stands at the right of the first line, where the agent can be asked (Codex, Antigravity, Cursor Agent); Claude Code tells its limits on its own and has none.
        let sign = limits::can_ask(who).then(|| limits_card::sign(&stem, who, limits::ask_state_for(who) == Ask::Asking, crate::design::Tone::Card, theme));
        let head = limits_card::head_line_for(who);
        match self.plan_for(row, stand) {
            Plan::Windows => {
                let says: Vec<(String, Hsla)> = head.into_iter().map(|words| (words, theme.text_dim)).collect();
                let mut summary = div().flex().flex_wrap().items_center().gap(px(controls::SM));
                if let Some(said) = &said {
                    let left = limits::showing_left();
                    let tips = limits_card::window_lines(said, left);
                    for (at, share) in said.ranked().into_iter().enumerate() {
                        let head = limits_card::Headline {
                            period: share.period, percent: share.part.percent, level: crate::rail::Level::of(share.part),
                        };
                        let ink = limits_card::ring_tone(head.level, said.age().is_some(), &theme);
                        let id = format!("{stem}-summary-{at}");
                        let ring = limits_card::headline_figure(&head, left, calm::HINT_SIZE, ink, theme.text_dim, &id);
                        summary = summary.child(ring.id(SharedString::from(id))
                            .tooltip(widgets::tip_of(tips[at].clone(), None, theme)));
                    }
                }
                lines.push(self.cursio_line("agent-page-plan", tr!("Usage"), says, Some(summary.children(sign).into_any_element())));
                if let Some(said) = &said {
                    lines.push(
                        div()
                            .w_full()
                            .flex_none()
                            .px(px(controls::MD))
                            .pb(px(controls::SM))
                            .flex()
                            .flex_col()
                            .gap(px(controls::SM))
                            .children(limits_card::windows(said, &stem, crate::design::Tone::Card, &theme))
                            .into_any_element(),
                    );
                }
            }
            Plan::Words => {
                let hint = kind.map(|kind| limits_card::state_hint(who, kind)).unwrap_or_default();
                // An agent that told windows which have all reset since is not one that was never read, and its numbers are not shown as used: the part says which it is.
                let ever = limits::shown().of(who).is_some_and(|told| told.five_hour.is_some() || told.week.is_some() || told.month.is_some());
                let over = (agent_card::told_of(said.is_some(), ever) == agent_card::Told::Over).then(|| tr!(limits_card::RESET_SINCE).to_string());
                // What the head says while the agent is asked, or why it could not be, is not said twice beside the line of what stands in the way.
                let says: Vec<(String, Hsla)> =
                    head.into_iter().filter(|words| *words != hint).chain(over).chain([hint.clone()]).filter(|words| !words.is_empty()).map(|words| (words, theme.text_dim)).collect();
                lines.push(self.cursio_line("agent-page-plan", tr!("Usage"), says, sign));
            }
            Plan::OwnScreen => lines.extend(self.more_usage_row(row, cx)),
            Plan::Nothing => return None,
        }
        // The plans are read from this computer's agents only: where the window in front is another computer the part says it, once.
        if self.subs.source.place.is_some() {
            lines.push(self.more_note("agent-page-plan-here-only", tr!(HERE_ONLY)));
        }
        // What the plans leave to Settings, for every agent, ends the part: how the bars say what is left, whether the tab list has a line for each plan, and what a Task may cost.
        lines.extend(self.plan_setting_lines(cx));
        Some(self.agent_page_frame(tr!(FRAME_PLAN.0), FRAME_PLAN.1, "plan", lines))
    }
}
