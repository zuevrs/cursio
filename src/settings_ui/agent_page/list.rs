//! The list of the agents at the top of the Agents page. One line for each agent of the first screen: its mark with the ring of how it stands, its name, ONE word of how it stands and, only
//! where it is not ready, ONE button (Sign in, Install, Update, Set up, Check). A press on the line opens the page of that agent (`agent_page_pick`); the line is lit as one thing, its button included. The agents that are not installed are
//! folded behind one line while some agent is here, so the list is what the person has; a person who has none sees every one of them, and one who looks for an agent opens the line.
//!
//! The door to Customize (the skills, the servers and the rules that the agents have) is the last line of the card, since it is what holds for every agent in the list above it.

use super::*;
use crate::design::Lit;
use crate::vendors::tested_versions::Standing;

/// The one word of an agent that is ready and runs a newer version than anything here was recorded or run on (`VendorSpec::tested_versions`): it is no fault, and it is said so that a person who meets
/// an odd behaviour knows where to look first.
pub(in crate::settings_ui) const NEWER_THAN_TESTED: &str = tr_const!("Newer than we tested");
/// How big the mark of an agent is in its line.
const LIST_MARK: f32 = 20.0;

impl SettingsView {
    /// Whether the version of this agent that its own place says is above the newest one that its card was seen to work on. An agent with no card range, or with no version read, says nothing.
    pub(super) fn agent_newer_than_tested(&self, row: &Listed<'_>) -> bool {
        let Some(range) = row.agent.spec().tested_versions else { return false };
        let Some(version) = self.catalogue.health.get(&row.agent.id()).and_then(|found| found.version.as_deref()) else { return false };
        range.standing(version) == Standing::Newer
    }

    /// The word that says how the agent stands, in the list and in its head: what it is doing now, or how it stands, and for a ready agent that runs a newer version than was tested, that.
    pub(super) fn agent_page_word(&self, row: &Listed<'_>, stand: Stand, working: Option<&'static str>) -> SharedString {
        if working.is_none() && stand == Stand::Ready && self.agent_newer_than_tested(row) {
            return SharedString::from(tr!(NEWER_THAN_TESTED));
        }
        head_word(stand, working, self.agent_page_data(row.agent).map(|data| &data.status))
    }

    /// The word that each line of the list shows, by the key of its card: what `agent_list_line` draws, for the tests (the word is text in a box, which a window test cannot read).
    #[cfg(test)]
    pub(in crate::settings_ui) fn agent_list_words(&self) -> Vec<(&'static str, String)> {
        self.agent_page_lines()
            .iter()
            .map(|row| {
                let stand = self.row_stand(row.entry, &row.state, &row.line);
                let working = self.row_working(row.entry, &row.line);
                (row.agent.spec().key, self.agent_page_word(row, stand, working).to_string())
            })
            .collect()
    }

    /// The door to Customize: the quiet button at the end of the card of the list.
    fn agent_page_customize(&self, cx: &mut Context<Self>) -> AnyElement {
        named(
            widgets::button("agents-customize", tr!("Customize agents\u{2026}"), Kind::Quiet, self.theme)
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenCustomize))),
            || "agents-customize".to_string(),
        )
        .into_any_element()
    }

    /// The one button of a line of the list, for the step that the agent would have: the same ones as the head of its page, each made for this line (its name carries the agent's, so that two
    /// lines never share one). A `Set up` opens the page of the agent, which has the door and says what it does; the others do their work from here.
    fn agent_list_action(&self, row: &Listed<'_>, step: Step, cx: &mut Context<Self>) -> Option<AnyElement> {
        let agent = row.agent;
        let label = match step {
            Step::SetUp(_) => Stand::OneStep.action(),
            Step::SignIn | Step::OpenInTab => Stand::SignIn.action(),
            Step::Install => Stand::NotInstalled.action(),
            Step::Check => Stand::Failed.action(),
            Step::Update(_) => Stand::Update.action(),
        }?;
        let (id, name) = (row.entry.id.clone(), format!("agent-list-action-{}", agent.spec().key));
        let button = widgets::button(SharedString::from(name.clone()), label, Kind::Secondary, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| match step {
            Step::SetUp(_) => this.agent_page_pick(agent, window, cx),
            Step::SignIn => this.catalogue_sign_in(&id, cx),
            Step::OpenInTab => this.catalogue_start(&id, cx),
            // The first line of how to get it is typed into a new tab and not run: Return is the person's.
            Step::Install => this.catalogue_run(&id, 0, cx),
            Step::Check => this.catalogue_check(&id, cx),
            Step::Update(line) => cx.emit(SettingsEvent::TypeInNewTab(line.to_string())),
        }));
        Some(named(button, move || name).into_any_element())
    }

    /// One line of the list. The whole line is ONE thing under the pointer (`Lit::Row`): its fill lies under the button at its end too, and a press on the line opens the agent's page. It holds
    /// the part that says what the agent is (its mark, its name and the word of how it stands) and, where there is a step to take, the one button, which takes its own press and lights a
    /// tile of its own only while the pointer is on it.
    fn agent_list_line(&self, row: &Listed<'_>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let agent = row.agent;
        let key = agent.spec().key;
        let stand = self.row_stand(row.entry, &row.state, &row.line);
        let working = self.row_working(row.entry, &row.line);
        let step = self.row_step(row.entry, &row.line, stand, working.is_some());
        let word = self.agent_page_word(row, stand, working);
        let tone = if working.is_none() && stand == Stand::Ready { theme.text_dim } else { rows::tone_of(stand, working.is_some(), &theme) };
        let action = step.and_then(|step| self.agent_list_action(row, step, cx));
        // The line stands `room` in from the edge of the card, and its own padding is that much less, so the mark and the button stay where the card's padding put them.
        let room = Lit::Row.room();
        let about = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .pr(px(controls::MD))
            .child(crate::welcome_ui::agent_tile(theme, agent.title(), LIST_MARK, Some(stand)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(calm::NAME_SIZE))
                    .line_height(px(calm::NAME_LINE))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(SharedString::from(agent.title())),
            )
            .child(named(
                div().flex_none().text_size(px(calm::HINT_SIZE)).line_height(px(calm::HINT_LINE)).text_color(tone).child(word),
                move || format!("agent-list-word-{key}"),
            ));
        let line = named(
            div()
                .id(SharedString::from(format!("agent-page-row-{key}")))
                .w_full()
                .h_full()
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .px(px(controls::MD - room))
                .cursor_pointer()
                .lit(&theme, Lit::Row)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.agent_page_pick(agent, window, cx)))
                .child(about)
                .children(action.map(|button| controls::own_press(div().flex_none().child(button)))),
            move || format!("agent-page-row-{key}"),
        );
        div().w_full().flex_none().h(px(calm::row_height(false))).px(px(room)).child(line).into_any_element()
    }

    /// The card of the list: a line for each agent that is here (and, where none is, for each one that can be had), the line that folds the others away and opens them, and the door to Customize.
    /// It is the one block of the page that a search for an agent or for how one stands lands on (`AGENT_LIST`).
    pub(super) fn agent_list(&self, lines: &[Listed<'_>], cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let missing = |row: &Listed<'_>| self.row_stand(row.entry, &row.state, &row.line) == Stand::NotInstalled;
        // What is folded away is an agent that is not here and that the person did not ask for as a Thread: one that was asked for stays in the list, with the word that it is not installed and the button that gets it.
        let foldable = |row: &Listed<'_>| missing(row) && row.line.opens != Some(true);
        let here = lines.iter().filter(|row| !missing(row)).count();
        let folded = here > 0 && !self.catalogue.agent_page.missing_shown;
        let hidden = if here > 0 { lines.iter().filter(|row| foldable(row)).count() } else { 0 };
        let mut parts: Vec<AnyElement> = Vec::new();
        for row in lines.iter().filter(|row| !(folded && foldable(row))) {
            parts.push(self.agent_list_line(row, cx));
        }
        if hidden > 0 {
            // The line that counts them and lists them is the one that the Tools page ends its list in (`calm_missing_line`).
            let line = self.calm_missing_line(hidden, self.catalogue.agent_page.missing_shown, "agent-list-not-installed", "agents-missing-toggle", |this, cx| {
                this.catalogue.agent_page.missing_shown = !this.catalogue.agent_page.missing_shown;
                cx.notify();
            }, cx);
            parts.push(line.into_any_element());
        }
        parts.push(
            div()
                .w_full()
                .flex_none()
                .h(px(calm::row_height(false)))
                .px(px(controls::MD))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(controls::MD))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(calm::HINT_SIZE))
                        .line_height(px(calm::HINT_LINE))
                        .text_color(theme.text_dim)
                        .child(tr!("Skills, servers and rules")),
                )
                .child(self.agent_page_customize(cx))
                .into_any_element(),
        );
        // A line between two lines of the card, as the rows of every page have.
        let mut card = controls::settings_card(&theme);
        for (at, part) in parts.into_iter().enumerate() {
            card = card.child(if at == 0 { part } else { div().w_full().flex_none().relative().child(calm::rule(&theme)).child(part).into_any_element() });
        }
        let body = div().w_full().flex_none().child(named(card, || "agent-page-list".to_string())).into_any_element();
        Item::Block { label: AGENT_LIST, #[cfg(test)] words: AGENT_LIST_WORDS, body }
    }
}
