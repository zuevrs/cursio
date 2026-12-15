//! The list of the agents at the top of the Agents page. One line for each agent of the first screen: its mark with the ring of how it stands, its name, ONE word of how it stands and, only
//! where it is not ready, ONE button (Sign in, Install, Update, Set up, Check). A press on the line opens the page of that agent (`agent_page_pick`); the line is lit as one thing, its button included. The agents that are not installed are
//! folded behind one line while some agent is here, so the list is what the person has; a person who has none sees every one of them, and one who looks for an agent opens the line.
//!
//! The door to Customize (the skills, the servers and the rules that the agents have) is the last line of the card, since it is what holds for every agent in the list above it.

use super::*;
use crate::design::Lit;
use crate::vendors::tested_versions::Standing;

/// The one quiet line of the page of an agent that is here and runs a newer version than anything here was recorded or run on (`VendorSpec::tested_versions`): it is no fault, so the list of the
/// agents does not say it and the agent stands there as it stands (`Installed` or `Ready`); the page says it once, for a person who meets an odd behaviour and wants to know where to look first.
pub(in crate::settings_ui) const NEWER_THAN_TESTED: &str = tr_const!("Cursio has not seen this version yet");
/// How big the mark of an agent is in its line.
const LIST_MARK: f32 = 20.0;

impl SettingsView {
    /// Whether the version of this agent that its own place says is above the newest one that its card was seen to work on. An agent with no card range, or with no version read, says nothing.
    pub(super) fn agent_newer_than_tested(&self, row: &Listed<'_>) -> bool {
        let Some(range) = row.agent.spec().tested_versions else { return false };
        let Some(version) = self.catalogue.health.get(&row.agent.id()).and_then(|found| found.version.as_deref()) else { return false };
        range.standing(version) == Standing::Newer
    }

    /// The word that says how the agent stands in the head of its page: what it is doing now, or how it stands (`head_word`).
    pub(super) fn agent_page_word(&self, row: &Listed<'_>, stand: Stand, working: Option<&'static str>) -> SharedString {
        head_word(stand, working, self.agent_page_data(row.agent).map(|data| &data.status))
    }

    /// What the list says of an agent: `line` is its row as the list tells it (`agents_page::listed_line`). The word is the agent's own, and where the list asks a step of it (an agent that is used in
    /// a Terminal tab and whose hooks are not all in place) it says how much of that agent Cursio hears, or that the Set up of this line failed (`list_word`).
    fn agent_list_word(&self, row: &Listed<'_>, line: &Line, stand: Stand, working: Option<&'static str>) -> SharedString {
        list_word(stand, working, line.hears, self.agent_list_set_up_failed(row, stand, working))
    }

    /// Whether the Set up that this line offers was pressed and failed, and the line still offers it: the word then says so and the button asks again.
    fn agent_list_set_up_failed(&self, row: &Listed<'_>, stand: Stand, working: Option<&'static str>) -> bool {
        working.is_none() && stand == Stand::OneStep && self.setup_set_up_failed(row.agent)
    }

    /// The row of an agent as the list tells it, with its stand, what it is doing, and its one step.
    fn agent_list_facts(&self, row: &Listed<'_>) -> (Line, Stand, Option<&'static str>, Option<Step>) {
        let line = agents_page::listed_line(row.entry, &row.line);
        let stand = self.row_stand(row.entry, &row.state, &line);
        let working = self.row_working(row.entry, &line);
        let step = self.row_step(row.entry, &line, stand, working.is_some());
        (line, stand, working, step)
    }

    /// The word that each line of the list shows, by the key of its card: what `agent_list_line` draws, for the tests (the word is text in a box, which a window test cannot read).
    #[cfg(test)]
    pub(in crate::settings_ui) fn agent_list_words(&self) -> Vec<(&'static str, String)> {
        self.agent_page_lines()
            .iter()
            .map(|row| {
                let (line, stand, working, step) = self.agent_list_facts(row);
                let said = list_says_word(stand, working, line.hears, self.agent_list_set_up_failed(row, stand, working), step.is_some());
                (row.agent.spec().key, if said { self.agent_list_word(row, &line, stand, working).to_string() } else { String::new() })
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
    /// lines never share one). Every one does its work from here, `Set up` too (what it does is its tooltip); after a Set up that failed it asks again, and the page of the agent says why it failed.
    fn agent_list_action(&self, row: &Listed<'_>, step: Step, failed: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let agent = row.agent;
        let label = match step {
            Step::SetUp(_) if failed => Some(tr!("Try again")),
            Step::SetUp(_) => Stand::OneStep.action(),
            Step::SignIn | Step::OpenInTab => Stand::SignIn.action(),
            Step::Install => Stand::NotInstalled.action(),
            Step::Check => Stand::Failed.action(),
            Step::Update(_) => Stand::Update.action(),
        }?;
        let (id, name) = (row.entry.id.clone(), format!("agent-list-action-{}", agent.spec().key));
        let mut button = widgets::button(SharedString::from(name.clone()), label, Kind::Secondary, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| match step {
            Step::SetUp(_) => this.setup_change(agent, true, cx),
            Step::SignIn => this.catalogue_sign_in(&id, cx),
            Step::OpenInTab => this.catalogue_start(&id, cx),
            // The first line of how to get it is typed into a new tab and not run: Return is the person's.
            Step::Install => this.catalogue_run(&id, 0, cx),
            Step::Check => this.catalogue_check(&id, cx),
            Step::Update(line) => cx.emit(SettingsEvent::TypeInNewTab(line.to_string())),
        }));
        if matches!(step, Step::SetUp(_)) {
            button.interactivity().tooltip(widgets::tip(tr!("Set up"), Some(rows::set_up_tip(agents_page::can_of(agent))), None, self.theme));
        }
        Some(named(button, move || name).into_any_element())
    }

    /// One line of the list. The whole line is ONE thing under the pointer (`Lit::Row`): its fill lies under the button at its end too, and a press on the line opens the agent's page. It holds
    /// the part that says what the agent is (its mark, its name and the word of how it stands) and, where there is a step to take, the one button, which takes its own press and lights a
    /// tile of its own only while the pointer is on it.
    fn agent_list_line(&self, row: &Listed<'_>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let agent = row.agent;
        let key = agent.spec().key;
        let (listed, stand, working, step) = self.agent_list_facts(row);
        let failed = self.agent_list_set_up_failed(row, stand, working);
        let word = self.agent_list_word(row, &listed, stand, working);
        let tone = if failed {
            theme.danger
        } else if working.is_none() && stand == Stand::Ready {
            theme.text_dim
        } else {
            rows::tone_of(stand, working.is_some(), &theme)
        };
        let action = step.and_then(|step| self.agent_list_action(row, step, failed, cx));
        // How an agent stands is said once in its line, by the word or by the button (`list_says_word`).
        let word = list_says_word(stand, working, listed.hears, failed, action.is_some()).then_some(word);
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
            .children(word.map(|word| {
                named(
                    div().flex_none().text_size(px(calm::HINT_SIZE)).line_height(px(calm::HINT_LINE)).text_color(tone).child(word),
                    move || format!("agent-list-word-{key}"),
                )
            }));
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

    /// The card of the list: a line for each agent that is here, the line that folds the others away and opens them (where none is here it is the one line that says how many can be had), and the door
    /// to Customize.
    /// It is the one block of the page that a search for an agent or for how one stands lands on (`AGENT_LIST`).
    pub(super) fn agent_list(&self, lines: &[Listed<'_>], cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let missing = |row: &Listed<'_>| self.row_stand(row.entry, &row.state, &row.line) == Stand::NotInstalled;
        // What is folded away is an agent that is not here and that the person said nothing of: one that was asked for (a Thread or the Terminal, by the choice of its page or by their file) stays in the list, with
        // the word that it is not installed and the button that gets it. A Thread is what every agent opens as where nothing is said, so `row.line.opens` cannot tell the two: the word of the person can.
        let foldable = |row: &Listed<'_>| missing(row) && crate::agents::opens_in_said(&self.config, &row.entry.name).is_none();
        // A person who has no agent yet sees the one line that counts the agents that can be had and opens them, and not a line with an Install button for each of the thirteen.
        let folded = !self.catalogue.agent_page.missing_shown;
        let hidden = lines.iter().filter(|row| foldable(row)).count();
        let mut parts: Vec<AnyElement> = Vec::new();
        // The first line is the one for all the agents of the list: it sets them up in one step (`bring_in_sheet.rs`). It is a line of the list and not a row of the page, so a search for what it says
        // finds the list by the words of the list (`AGENT_LIST_WORDS`). A person with no agent here has no line: there is nothing for it to set up.
        if self.bring_in_has_agents() {
            if let Item::Row(row) = self.bring_in_row(cx) {
                parts.push(self.calm_line(row, false));
            }
        }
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
        Item::Block { label: tr!(AGENT_LIST), #[cfg(test)] words: AGENT_LIST_WORDS, body }
    }
}

/// What a line of the list says of an agent, as a function of facts so that a table can test it without a window: the word of how it stands (`rows::word_of`), except for an agent that the list asks
/// one step of (`agents_page::listed_setup`), which says in a person's words how much of it Cursio hears (the head of its page says the same, `head_word`), or that the Set up of this line failed.
/// While a press is at work its own word stands alone.
pub(in crate::settings_ui) fn list_word(stand: Stand, working: Option<&'static str>, hears: Hears, set_up_failed: bool) -> SharedString {
    if working.is_some() || stand != Stand::OneStep {
        return SharedString::from(rows::word_of(stand, working));
    }
    SharedString::from(match (set_up_failed, hears) {
        (true, _) => tr!("Set up failed"),
        (false, Hears::Not) => tr!("Cursio cannot hear it yet"),
        (false, Hears::Part) => tr!("Cursio hears only part of it"),
        (false, Hears::Other) => rows::word_of(stand, None),
    })
}

/// Whether the head of an agent's page says its word at all. It says how the agent stands once, as a line of the list does (`list_says_word`): by the button where the button says the very thing
/// the word would (`Sign in` for `Needs sign-in`, `Update`, `Install`). A word that says more than the button does (a reason, `Check failed`, how much of the agent is heard) stays, and so does
/// the word of a press that is at work.
pub(in crate::settings_ui) fn head_says_word(stand: Stand, working: Option<&'static str>, button: bool) -> bool {
    working.is_some() || !button || !matches!(stand, Stand::SignIn | Stand::Update | Stand::NotInstalled)
}

/// Whether a line of the list says its word at all. How an agent stands is said ONCE in its line: by the word where nothing can be pressed (a reason, `Ready`, `Check failed`), by the button
/// where the button says the very thing the word would (`Sign in` for `Needs sign-in`, `Update`, `Install`, `Set up`), and not at all for an agent that was only found, which the lead of the
/// page says of every line of the list (`The agents Cursio found, and what each one needs`): what is left of the words is what an agent needs. A press that is at work says its own word.
pub(in crate::settings_ui) fn list_says_word(stand: Stand, working: Option<&'static str>, hears: Hears, set_up_failed: bool, button: bool) -> bool {
    if working.is_some() {
        return true;
    }
    match stand {
        Stand::Found | Stand::Seen => false,
        Stand::SignIn | Stand::Update | Stand::NotInstalled => !button,
        // Its word is a reason where it says how much is heard, or that the Set up failed: the button does not say that.
        Stand::OneStep => !button || set_up_failed || hears != Hears::Other,
        Stand::Ready | Stand::Failed => true,
    }
}
