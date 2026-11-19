//! The page of ONE agent in Settings, Agents (`agent_page`): behind a config key of that name, which is off, which no row of the window sets and which the
//! template does not show, so that `main` is never a half page. With the key on, the page is a list of the nine agents at the left that stays where it is while
//! the page scrolls (in a window narrower than 760 points, a strip of their nine marks over the page), the head of the agent that is picked (its mark, its name, its
//! version and where it was found, how it stands in one word and, only where the agent cannot be used as it is, the ONE button that mends that) and the frames of
//! its sections.
//!
//! Nothing here reads a file on the window's thread but the one that a press has just written (`starts`): what the frames say is `agent_page::Data`, put together out of the way of
//! the window when the page is opened and when an agent is picked. The page writes nothing of an agent's own files but the four keys of Codex's settings file that Cursio ever
//! writes, by the press of a person and through the one writer of the settings sheet (`starts`); every other value of the rows of how it starts is a word of Cursio's own table that a
//! start gives the agent. How an agent stands is said in the six words of `welcome::stand` alone, and each button does what the old list's
//! did (`catalogue_sign_in`, `catalogue_run`, `catalogue_check`, the card's own line typed into a new tab), so that the two pages cannot disagree.
//!
//! The frames are one function each (`frame_starts`, `frame_cursio`, `frame_has`): what one of them shows can change without touching the others.

use super::rows::Step;
use super::*;
use crate::agent_page::{Data, Hold, Known, MOST_SESSIONS, Source};
use crate::agent_sheet::FileState;
use crate::vendors::VendorId;
use crate::welcome::stand::Stand;

// The rows Model, Effort and Mode of the frame `How it starts`: what a Thread of the agent is started with, and where a pick of each is written.
#[path = "agent_page/starts.rs"]
mod starts;

// The frame `Cursio in <Agent>`: its status, hooks and skill, the level of Cursio's tools for the agent, what a helper may do, how it opens, the default, the model for small jobs and
// the accounts, with the menu of the account for the head.
#[path = "agent_page/cursio.rs"]
mod cursio;

/// How wide the list of agents is, in points.
pub(in crate::settings_ui) const LIST_WIDTH: f32 = 176.0;
/// How tall the head of the agent is.
pub(in crate::settings_ui) const HEAD_HEIGHT: f32 = 56.0;
/// How wide the column of the page is where there is room for it: the head and the frames stand in it, and under it where the window has less.
pub(in crate::settings_ui) const COLUMN_WIDTH: f32 = 360.0;
/// The mark of an agent in the list, in the strip and in the head.
const LIST_MARK: f32 = 24.0;
const STRIP_MARK: f32 = 28.0;
const HEAD_MARK: f32 = 36.0;

/// What the page of an agent remembers between frames.
#[derive(Default)]
pub(in crate::settings_ui) struct AgentPage {
    /// The agent whose page is shown: the first of the list until one is pressed.
    picked: Option<VendorId>,
    /// What was read for the page of this agent, out of the way of the window.
    read: Option<(VendorId, Data)>,
    /// What the last press on a key of the agent's own file did, for each key (by its id in the card), so that its row says it and Undo has what to put back.
    said: Vec<(&'static str, starts::Said)>,
    /// The Thread that Settings was opened from: its agent and the chips it holds, so that the rows of that agent say what the Thread uses. What a Thread that runs holds is what
    /// it began with, so this is taken once, when the window opens.
    thread: Option<(VendorId, Vec<crate::chat::Setting>)>,
    _task: Option<Task<()>>,
    /// A test's own home and project, so that the read is made at once, on the window's thread, from files that the test made.
    #[cfg(all(test, feature = "offscreen"))]
    source: Option<Source>,
}

/// One agent of the list, as the page has it now.
struct Listed<'a> {
    agent: welcome::Agent,
    entry: &'a Entry,
    state: State,
    line: Line,
}

impl SettingsView {
    /// Whether the page of one agent stands in place of the one list (the hidden key `agent_page`).
    pub(in crate::settings_ui) fn agent_page_on(&self) -> bool {
        self.config.agent_page
    }

    /// Whether the page is what the body of the window shows now: not in a search, and not on the sheet of Customize.
    fn agent_page_shown(&self, searching: bool) -> bool {
        self.agent_page_on() && self.page == Page::Agents && !self.sheet && !searching
    }

    /// The nine agents of the first screen, in its order, each with the entry of the catalogue that stands for it: the ones that are not installed are listed too,
    /// for each has a page of its own. An agent that the catalogue has no entry for has no row.
    fn agent_page_lines(&self) -> Vec<Listed<'_>> {
        let places = self.setup_places();
        welcome::Agent::all()
            .iter()
            .copied()
            .filter_map(|agent| {
                let entry = self.catalogue_entries().iter().find(|entry| !entry.own && agents_page::follows(entry) == Some(agent))?;
                let state = self.catalogue_state(&entry.id);
                let line = self.line_for(entry, &state, self.catalogue_busy(&entry.id), &places);
                Some(Listed { agent, entry, state, line })
            })
            .collect()
    }

    /// Where the agent whose page is drawn stands in the list: the one that was picked, and the first while none was or the picked one is not listed.
    fn agent_page_at(&self, lines: &[Listed<'_>]) -> Option<usize> {
        let picked = self.catalogue.agent_page.picked;
        lines.iter().position(|row| Some(row.agent.id()) == picked).or((!lines.is_empty()).then_some(0))
    }

    /// What the window knows of how this agent stands that no file says: what its row knows.
    fn agent_page_known(&self, row: &Listed<'_>) -> Known {
        Known {
            state: row.state.clone(),
            step_left: matches!(row.line.setup, agents_page::Setup::Off | agents_page::Setup::Part(_)),
            known_bad: self.catalogue.bad.contains_key(&row.entry.id),
        }
    }

    /// What the look at the computer found of this agent, with what the page knows laid over it, as the line under its old row has it: none until the first look is back.
    fn agent_page_found(&self, row: &Listed<'_>, stand: Stand) -> Option<crate::agents_health::Found> {
        let read = self.catalogue.health.get(&row.agent.id())?;
        let said = self.catalogue.checked.get(&row.entry.id).and_then(|checked| checked.reply.as_ref());
        Some(health::found_for(read, &row.state, said, self.agent_newer(row.entry, stand)))
    }

    /// What the read of the picked agent is given, taken before the read goes out of the way of the window.
    fn agent_page_inputs(&self) -> Option<(VendorId, Known, crate::agents_health::Found)> {
        let lines = self.agent_page_lines();
        let row = &lines[self.agent_page_at(&lines)?];
        let known = self.agent_page_known(row);
        let found = self.agent_page_found(row, known.stand())?;
        Some((row.agent.id(), known, found))
    }

    /// Where the files are read from: this person's own, for the project of the front tab (their home where no tab has one), or a test's own.
    fn agent_page_source(&self) -> Source {
        #[cfg(all(test, feature = "offscreen"))]
        if let Some(source) = &self.catalogue.agent_page.source {
            return source.clone();
        }
        Source::here(self.front.as_ref().map(|front| front.root.clone()).unwrap_or_else(crate::os_paths::home_dir))
    }

    /// Reads what the page of the picked agent says, out of the way of the window (files and folders only: no agent is run). The page opens, an agent is picked and
    /// the look at the computer comes back: each asks again, and what was asked before is let go. A test starts nothing out of the way: its read is made at once
    /// where it says (`agent_page_in`).
    pub(in crate::settings_ui) fn agent_page_ask(&mut self, cx: &mut Context<Self>) {
        if !self.agent_page_on() {
            return;
        }
        let Some((vendor, known, found)) = self.agent_page_inputs() else { return };
        let source = self.agent_page_source();
        #[cfg(all(test, feature = "offscreen"))]
        if self.catalogue.agent_page.source.is_some() {
            self.catalogue.agent_page.read = Some((vendor, Data::read(vendor, &known, &found, &source)));
            cx.notify();
            return;
        }
        if cfg!(test) {
            return;
        }
        self.catalogue.agent_page._task = Some(cx.spawn(async move |this, cx| {
            let data = cx.background_executor().spawn(async move { Data::read(vendor, &known, &found, &source) }).await;
            let _ = this.update(cx, |this, cx| {
                this.catalogue.agent_page.read = Some((vendor, data));
                cx.notify();
            });
        }));
    }

    /// A test's page, told where the files are and the project: the page of the picked agent is read from there at once.
    #[cfg(all(test, feature = "offscreen"))]
    pub(in crate::settings_ui) fn agent_page_in(&mut self, source: Source, cx: &mut Context<Self>) {
        self.catalogue.agent_page.source = Some(source);
        self.agent_page_ask(cx);
    }

    /// A press on a row of the list, or on a mark of the strip: the page is the agent's, from its top.
    fn agent_page_pick(&mut self, agent: welcome::Agent, cx: &mut Context<Self>) {
        if self.catalogue.agent_page.picked == Some(agent.id()) {
            return;
        }
        self.catalogue.agent_page.picked = Some(agent.id());
        self.catalogue.agent_page.said.clear();
        self.catalogue.copied = None;
        self.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
        self.agent_page_ask(cx);
        cx.notify();
    }

    // ---- what stands round the body ------------------------------------------------------------

    /// The list, or the strip, and the head, around the body that scrolls: they do not scroll with it. Where the page is not what the window shows the body is
    /// given back as it is.
    pub(in crate::settings_ui) fn agent_page_around(&self, scroller: impl IntoElement, narrow: bool, searching: bool, cx: &mut Context<Self>) -> AnyElement {
        let scroller = scroller.into_any_element();
        if !self.agent_page_shown(searching) {
            return scroller;
        }
        let lines = self.agent_page_lines();
        let Some(at) = self.agent_page_at(&lines) else { return scroller };
        let theme = self.theme;
        let row = &lines[at];
        let known = self.agent_page_known(row);
        let stand = known.stand();
        let data = self.agent_page_data(row.agent);
        let working = self.row_working(row.entry, &row.line);
        let step = self.row_step(row.entry, &row.line, stand, working.is_some());
        let head = self.agent_page_head(row, stand, working, step, data, cx);
        let rule = div().flex_none().h(px(1.0)).mx(px(controls::XL)).tone(&theme, Tone::Sunken);
        let column = div().flex_1().min_w_0().min_h_0().flex().flex_col().child(head).child(rule).child(scroller);
        if narrow {
            div().flex_1().min_h_0().flex().flex_col().child(self.agent_page_strip(&lines, at, cx)).child(column).into_any_element()
        } else {
            // A hairline between the list and the page: the list is a place of its own, and the page that scrolls is the other.
            let side = div().flex_none().w(px(1.0)).my(px(controls::MD)).tone(&theme, Tone::Sunken);
            div().flex_1().min_h_0().flex().flex_row().child(self.agent_page_list(&lines, at, cx)).child(side).child(column).into_any_element()
        }
    }

    /// What was read for the page of this agent: none until the read is back, and none of another agent's.
    fn agent_page_data(&self, agent: welcome::Agent) -> Option<&Data> {
        self.catalogue.agent_page.read.as_ref().filter(|(vendor, _)| *vendor == agent.id()).map(|(_, data)| data)
    }

    /// The list at the left: a row for each agent, its mark with the dot of how it stands and its name, and under the rows the one door to Customize.
    fn agent_page_list(&self, lines: &[Listed<'_>], at: usize, cx: &mut Context<Self>) -> AnyElement {
        let rows: Vec<AnyElement> = lines.iter().enumerate().map(|(ix, row)| self.agent_page_list_row(row, ix == at, cx)).collect();
        named(
            div()
                .w(px(LIST_WIDTH))
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(controls::XS))
                .px(px(controls::SM))
                .pt(px(controls::MD))
                .pb(px(controls::MD))
                .children(rows)
                .child(div().flex_none().mt(px(controls::SM)).child(self.agent_page_customize(cx))),
            || "agent-page-list".to_string(),
        )
        .into_any_element()
    }

    /// One row of the list.
    fn agent_page_list_row(&self, row: &Listed<'_>, picked: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let stand = self.row_stand(row.entry, &row.state, &row.line);
        let (agent, name) = (row.agent, format!("agent-page-row-{}", row.agent.spec().key));
        named(
            div()
                .id(SharedString::from(name.clone()))
                .relative()
                .w_full()
                .h(px(crate::scale::row_height(crate::scale::Row::Tab)))
                .flex_none()
                .px(px(controls::SM))
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .rounded(px(controls::RADIUS_CARD))
                .cursor_pointer()
                .text_size(px(13.0))
                .text_color(if picked { theme.text } else { theme.text_dim })
                .when(picked, |line| line.selected_tone(&theme, Tone::Raised))
                .when(!picked, |line| line.hover_tone(&theme, Tone::Raised).pressed_tone(&theme, Tone::Raised))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.agent_page_pick(agent, cx)))
                .child(crate::welcome_ui::agent_tile(theme, agent.title(), LIST_MARK, Some(stand)))
                .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(SharedString::from(agent.title()))),
            move || name,
        )
        .into_any_element()
    }

    /// The strip of the nine marks over the page, where the window is too narrow for the list: each mark has the dot of how its agent stands.
    fn agent_page_strip(&self, lines: &[Listed<'_>], at: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let marks: Vec<AnyElement> = lines
            .iter()
            .enumerate()
            .map(|(ix, row)| {
                let stand = self.row_stand(row.entry, &row.state, &row.line);
                let (agent, picked, name) = (row.agent, ix == at, format!("agent-page-mark-{}", row.agent.spec().key));
                named(
                    div()
                        .id(SharedString::from(name.clone()))
                        .size(px(STRIP_MARK + 2.0 * controls::XS))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(controls::RADIUS_CARD))
                        .cursor_pointer()
                        .when(picked, |mark| mark.selected_tone(&theme, Tone::Raised))
                        .when(!picked, |mark| mark.hover_tone(&theme, Tone::Raised).pressed_tone(&theme, Tone::Raised))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.agent_page_pick(agent, cx)))
                        .child(crate::welcome_ui::agent_tile(theme, agent.title(), STRIP_MARK, Some(stand))),
                    move || name,
                )
                .into_any_element()
            })
            .collect();
        named(
            div().w_full().flex_none().flex().flex_wrap().gap(px(controls::XS)).px(px(controls::XL)).py(px(controls::SM)).children(marks),
            || "agent-page-strip".to_string(),
        )
        .into_any_element()
    }

    /// The one door to Customize: under the list where there is a list, and at the foot of the page where there is a strip.
    fn agent_page_customize(&self, cx: &mut Context<Self>) -> AnyElement {
        named(
            widgets::button("agents-customize", tr!("Customize agents\u{2026}"), Kind::Quiet, self.theme)
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenCustomize))),
            || "agents-customize".to_string(),
        )
        .into_any_element()
    }

    // ---- the head -------------------------------------------------------------------------------

    /// The head of the agent: 56 points, over the page, with its mark, its name and how it stands in one word, under them where it is and what version, and at the
    /// right the ONE button, only where the agent cannot be used as it is.
    fn agent_page_head(&self, row: &Listed<'_>, stand: Stand, working: Option<&'static str>, step: Option<Step>, data: Option<&Data>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let agent = row.agent;
        let program = data.and_then(|data| data.program.as_ref());
        let found = program.and_then(|program| match (&program.version, &program.place) {
            (Some(version), Some(place)) => Some(format!("{version} \u{b7} {place}")),
            (Some(only), None) | (None, Some(only)) => Some(only.clone()),
            (None, None) => None,
        });
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .text_size(px(13.5))
                    .child(named(
                        div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(agent.title())),
                        || "agent-page-name".to_string(),
                    ))
                    .child(named(div().flex_none().text_color(rows::tone_of(stand, working.is_some(), &theme)).child(rows::word_of(stand, working)), || "agent-page-word".to_string())),
            )
            .when_some(found, |column, found| {
                column.child(named(
                    div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(found)),
                    || "agent-page-where".to_string(),
                ))
            });
        let action = step.and_then(|step| self.agent_page_action(&row.entry.id, step, cx));
        // The account in use, where the agent has accounts: a menu of them that ends in Add account.
        let account = self.agent_page_account(row, cx);
        named(
            div()
                .w_full()
                .h(px(HEAD_HEIGHT))
                .flex_none()
                .px(px(controls::XL))
                .flex()
                .child(named(
                    div()
                        .w(px(COLUMN_WIDTH))
                        .max_w_full()
                        .h_full()
                        .flex()
                        .items_center()
                        .gap(px(controls::MD))
                        .child(crate::welcome_ui::agent_tile(theme, agent.title(), HEAD_MARK, Some(stand)))
                        .child(words)
                        .children(account.map(|menu| div().flex_none().child(menu)))
                        .children(action.map(|button| div().flex_none().child(button))),
                    || "agent-page-column".to_string(),
                )),
            || "agent-page-head".to_string(),
        )
        .into_any_element()
    }

    /// The one button of the head, for the step that the row would have: Sign in and Install and Check and Update. Set up is not the head's: Cursio's own part of the
    /// page has it.
    fn agent_page_action(&self, id: &str, step: Step, cx: &mut Context<Self>) -> Option<AnyElement> {
        let label = match step {
            Step::SetUp(_) => return None,
            Step::SignIn | Step::OpenInTab => Stand::SignIn.action(),
            Step::Install => Stand::NotInstalled.action(),
            Step::Check => Stand::Failed.action(),
            Step::Update(_) => Stand::Update.action(),
        }?;
        let (id, name) = (id.to_string(), format!("agent-page-action-{}", probe::slug(label, || "step".to_string())));
        let button = widgets::button(SharedString::from(name.clone()), label, Kind::Secondary, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| match step {
            Step::SignIn => this.catalogue_sign_in(&id, cx),
            Step::OpenInTab => this.catalogue_start(&id, cx),
            // The first line of how to get it is typed into a new tab and not run: Return is the person's.
            Step::Install => this.catalogue_run(&id, 0, cx),
            Step::Check => this.catalogue_check(&id, cx),
            Step::Update(line) => cx.emit(SettingsEvent::TypeInNewTab(line.to_string())),
            Step::SetUp(_) => {}
        }));
        Some(named(button, move || name).into_any_element())
    }

    // ---- the body -------------------------------------------------------------------------------

    /// What the body of the page holds for the agent that is picked: what is said first of how it stands, the frames of its sections, and under them what the old page
    /// still has that no frame has taken over (`Profiles`, `Find an agent`).
    pub(in crate::settings_ui) fn agent_page_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items: Vec<Item> = Vec::new();
        for problem in &self.catalogue.merged.problems {
            items.push(Item::Trouble(SharedString::from(problem.clone())));
        }
        let lines = self.agent_page_lines();
        let Some(at) = self.agent_page_at(&lines) else {
            // No agent is listed at all: the old list says so, and how to get one.
            items.push(Item::Card { label: AGENT_LIST, words: AGENT_LIST_WORDS, body: self.agent_list(window, cx).into_any_element() });
            return items;
        };
        let row = &lines[at];
        let stand = self.agent_page_known(row).stand();
        let data = self.agent_page_data(row.agent);
        match stand {
            // Nothing of an agent that is not here is shown but how to get it.
            Stand::NotInstalled => items.push(self.agent_page_get(row, cx)),
            _ => {
                items.extend((stand == Stand::SignIn).then(|| self.agent_page_sign_in_says(row.agent)));
                if let Some(data) = data {
                    items.push(self.frame_starts(row, data, cx));
                    items.push(self.frame_cursio(row, data, window, cx));
                    items.push(self.frame_has(data));
                }
            }
        }
        items.push(Item::Card { label: profiles_card::PROFILES, words: profiles_card::PROFILES_WORDS, body: self.profiles_card(window, cx).into_any_element() });
        items.push(Item::Card { label: find::FIND_AGENT, words: find::FIND_AGENT_WORDS, body: self.find_card(window, cx).into_any_element() });
        // Where there is a strip and no list, the door to Customize is at the foot.
        if self.rows_wrap.get() {
            items.push(Item::Block { label: tr!("Customize agents"), words: "customize skills servers rules commands subagents plugins", body: self.agent_page_customize(cx) });
        }
        items
    }

    /// A frame of a section: its name over a card of lines. The card is known to a script as `agent-page-frame-NAME`.
    fn agent_page_frame(&self, label: &'static str, words: &'static str, name: &'static str, lines: Vec<AnyElement>) -> Item {
        self.agent_page_frame_as(label.to_string(), label, words, name, lines)
    }

    /// The same under a heading that is not the label that Search finds the frame by: the name of the agent stands in it (`Cursio in Claude Code`).
    fn agent_page_frame_as(&self, heading: String, label: &'static str, words: &'static str, name: &'static str, lines: Vec<AnyElement>) -> Item {
        let theme = self.theme;
        let body = div()
            .w(px(COLUMN_WIDTH))
            .max_w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(rhythm::group_label(heading, "", &theme))
            .child(named(controls::settings_card(&theme).children(lines), move || format!("agent-page-frame-{name}")));
        Item::Block { label, words, body: body.into_any_element() }
    }

    /// One line of a frame: what it is, its value at the right where it has one, and under it a quiet line of what to do or of what is wrong.
    fn agent_page_line(&self, name: String, title: &'static str, value: Option<String>, says: Option<(String, Hsla)>) -> AnyElement {
        let theme = self.theme;
        let (value_name, says_name) = (format!("{name}-value"), format!("{name}-says"));
        named(
            div()
                .flex_none()
                .min_h(px(crate::scale::row_height(crate::scale::Row::Listed)))
                .px(px(controls::MD))
                .py(px(crate::scale::row_pad(crate::scale::Row::Listed)))
                .flex()
                .items_center()
                .gap(px(controls::MD))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(div().text_size(px(13.0)).text_color(theme.text).child(title))
                        .when_some(says, |words, (text, ink)| {
                            words.child(named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(ink).child(SharedString::from(text)), move || says_name))
                        }),
                )
                .when_some(value, |line, value| {
                    line.child(named(div().flex_none().text_size(px(13.0)).text_color(theme.text_dim).child(SharedString::from(value)), move || value_name))
                }),
            move || name,
        )
        .into_any_element()
    }

    /// The frame of how it starts: its own settings file, the rows of what a Thread of it is started with, and the earlier sessions that the project has with it.
    fn frame_starts(&self, row: &Listed<'_>, data: &Data, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let mut lines: Vec<AnyElement> = Vec::new();
        if let Some(file) = &data.file {
            let (value, says, ink) = match &file.state {
                FileState::Found { .. } => (tr!("Found"), file.label.clone(), theme.text_dim),
                FileState::Missing => (tr!("Not there yet"), file.label.clone(), theme.text_faint),
                FileState::Unreadable(why) => (tr!("Unreadable"), format!("{} \u{b7} {why}", file.label), theme.warn),
            };
            lines.push(self.agent_page_line("agent-page-file".to_string(), tr!("Settings file"), Some(value.to_string()), Some((says, ink))));
        }
        lines.extend(self.agent_page_start_lines(row, data, cx));
        if data.earlier.count > 0 {
            let value = if data.earlier.count >= MOST_SESSIONS { format!("{MOST_SESSIONS}+") } else { data.earlier.count.to_string() };
            let says = data.earlier.newest.map(|secs| (tr_f!("The newest was {when}", when = crate::elapsed::ago(secs)), theme.text_dim));
            lines.push(self.agent_page_line("agent-page-earlier".to_string(), tr!("Earlier sessions"), Some(value), says));
        }
        self.agent_page_frame(tr!("How it starts"), "starts settings file earlier sessions project", "starts", lines)
    }

    /// The frame of what it has: the seven kinds that Customize lists, how many of each, and where one is put where there is none.
    fn frame_has(&self, data: &Data) -> Item {
        let lines: Vec<AnyElement> = data
            .has
            .iter()
            .map(|has| {
                let (value, says) = self.agent_page_has_words(&has.hold);
                self.agent_page_line(format!("agent-page-has-{}", has.kind.slug()), has.kind.title(), value, says)
            })
            .collect();
        self.agent_page_frame(tr!("What it has"), "has skills servers rules commands subagents plugins add", "has", lines)
    }

    /// What a line of what it has says: the count where there is one, and where there is none the thing to do (a place to put one), or why there can be none.
    /// A list that Cursio does not read says so, for a list that is not read and one that is empty look the same as numbers.
    fn agent_page_has_words(&self, hold: &Hold) -> (Option<String>, Option<(String, Hsla)>) {
        let theme = self.theme;
        match hold {
            Hold::Reads { count, .. } if *count > 0 => (Some(count.to_string()), None),
            Hold::Reads { add_in: Some(place), .. } => (None, Some((tr_f!("Add one in {place}", place = place), theme.text_dim))),
            Hold::Reads { .. } => (None, Some((tr!("Nothing here yet").to_string(), theme.text_faint))),
            Hold::HasNone(why) => (None, Some((with_a_capital(why), theme.text_dim))),
            Hold::NotRead => (None, Some((tr!("Not shown here yet").to_string(), theme.text_faint))),
        }
    }

    // ---- the states -----------------------------------------------------------------------------

    /// The sentence under the head of an agent that is not signed in: where Sign in goes, and the line that signs in there.
    fn agent_page_sign_in_says(&self, agent: welcome::Agent) -> Item {
        let theme = self.theme;
        let says = Self::agent_page_sign_in_text(agent);
        let body = div().w(px(COLUMN_WIDTH)).max_w_full().flex_none().px(px(controls::MD)).child(named(
            div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(says)),
            || "agent-page-says-sign-in".to_string(),
        ));
        Item::Block { label: tr!("Sign in"), words: "sign in login account", body: body.into_any_element() }
    }

    /// What the sentence says: the window that Sign in opens is the agent's own, and the line is the one its card signs in with.
    fn agent_page_sign_in_text(agent: welcome::Agent) -> String {
        let (name, command) = (agent.title(), agent.spec().sign_in);
        if command.is_empty() {
            tr_f!("Sign in opens {name}\u{2019}s own screen in a tab, where it signs you in.", name = name)
        } else {
            tr_f!("Sign in opens {name}\u{2019}s own screen in a tab, where it signs you in ({command}).", name = name, command = command)
        }
    }

    /// What the block of how to get an agent says Cursio does once the agent is here.
    fn agent_page_set_up_text(agent: welcome::Agent) -> String {
        tr_f!("Cursio sets itself up for {name} once it is here.", name = agent.title())
    }

    /// How to get an agent that is not here: each line that is known with Copy, what Cursio does once it is here, and its homepage. Cursio runs none of it.
    fn agent_page_get(&self, row: &Listed<'_>, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let (agent, entry) = (row.agent, row.entry);
        let mono = SharedString::from(self.config.font.family.clone());
        let lines: Vec<AnyElement> = entry
            .how_to_install
            .iter()
            .enumerate()
            .map(|(at, hint)| {
                let copied = self.catalogue.copied.as_ref().is_some_and(|(id, place)| *id == entry.id && *place == at);
                let (id, name) = (entry.id.clone(), format!("agent-page-copy-{}", at + 1));
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(hint.label.clone())))
                    .child(
                        div()
                            .min_w_0()
                            .px(px(controls::MD))
                            .py(px(controls::SM))
                            .rounded(px(controls::RADIUS_CARD))
                            .tone(&theme, Tone::Sunken)
                            .font_family(mono.clone())
                            .text_size(px(12.0))
                            .line_height(px(17.0))
                            .text_color(theme.text)
                            .child(SharedString::from(hint.command.clone())),
                    )
                    .child(div().flex().child(named(
                        widgets::button(SharedString::from(name.clone()), if copied { tr!("Copied") } else { tr!("Copy") }, Kind::Secondary, theme)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.catalogue_copy(&id, at, cx))),
                        move || name,
                    )))
                    .into_any_element()
            })
            .collect();
        let homepage = (!entry.homepage.is_empty()).then(|| {
            let url = entry.homepage.clone();
            let mut button = widgets::button("agent-page-homepage", tr!("Open homepage"), Kind::Quiet, theme).on_click({
                let url = url.clone();
                cx.listener(move |_, _: &ClickEvent, _, cx| cx.open_url(&url))
            });
            // The address is where the button goes, said where it is pressed and not in a line of the page.
            button.interactivity().tooltip(widgets::tip_of(url, None, theme));
            named(button, || "agent-page-homepage".to_string())
        });
        let says = Self::agent_page_set_up_text(agent);
        let body = div()
            .w(px(COLUMN_WIDTH))
            .max_w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(rhythm::group_label(tr_f!("Get {name}", name = agent.title()), "", &theme))
            .child(named(
                controls::settings_card(&theme).child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_col()
                        .gap(px(controls::MD))
                        .p(px(controls::MD))
                        .children(lines)
                        .child(named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(says)), || "agent-page-says-set-up".to_string()))
                        .children(homepage.map(|button| div().flex().child(button))),
                ),
                || "agent-page-frame-get".to_string(),
            ));
        Item::Block { label: tr!("Get the agent"), words: "get install npm curl homepage download", body: body.into_any_element() }
    }

    // ---- what a script and a test read ------------------------------------------------------------

    /// The lines of the dump of the page: the list as the rows say it, the head, and what was read for the picked agent.
    pub(in crate::settings_ui) fn agent_page_describe(&self) -> String {
        if !self.agent_page_on() {
            return String::new();
        }
        let lines = self.agent_page_lines();
        let listed: Vec<String> = lines.iter().map(|row| format!("{} {}", row.agent.spec().key, self.row_stand(row.entry, &row.state, &row.line).word())).collect();
        let mut out = format!("  agent page: {}\n", listed.join(", "));
        let Some(at) = self.agent_page_at(&lines) else { return out };
        let row = &lines[at];
        let stand = self.agent_page_known(row).stand();
        let working = self.row_working(row.entry, &row.line);
        let step = self.row_step(row.entry, &row.line, stand, working.is_some()).filter(|step| !matches!(step, Step::SetUp(_))).map_or("none", Step::label);
        out.push_str(&format!("    picked: {} | {} | {}\n", row.agent.spec().key, rows::word_of(stand, working), step));
        if stand == Stand::SignIn {
            out.push_str(&format!("    says: {}\n", Self::agent_page_sign_in_text(row.agent)));
        }
        if stand == Stand::NotInstalled {
            out.push_str(&format!("    get: {} | {} | {}\n", row.agent.title(), row.entry.how_to_install.len(), Self::agent_page_set_up_text(row.agent)));
        }
        let Some(data) = self.agent_page_data(row.agent) else {
            out.push_str("    data: not read\n");
            return out;
        };
        let program = data.program.as_ref().map(|program| format!("{} | {}", program.version.as_deref().unwrap_or("none"), program.place.as_deref().unwrap_or("none"))).unwrap_or_else(|| "absent".to_string());
        out.push_str(&format!("    data: {:?} {} | program {}\n", data.vendor, data.stand.word(), program));
        match &data.file {
            Some(file) => {
                let state = match &file.state {
                    FileState::Found { .. } => "found",
                    FileState::Missing => "missing",
                    FileState::Unreadable(_) => "unreadable",
                };
                out.push_str(&format!("    file: {} ({state})\n", file.label));
            }
            None => out.push_str("    file: none\n"),
        }
        out.push_str(&self.agent_page_start_describe(data));
        let fault = if data.status.fault { "fault" } else { "fine" };
        out.push_str(&format!("    status: {fault} | {}\n", data.status.words));
        out.push_str(&self.agent_page_cursio_describe(row));
        out.push_str(&format!("    earlier: {} (newest {:?} s ago)\n", data.earlier.count, data.earlier.newest));
        for has in &data.has {
            let (value, says) = self.agent_page_has_words(&has.hold);
            out.push_str(&format!("    has {}: {} | {}\n", has.kind.slug(), value.as_deref().unwrap_or("-"), says.map_or("-".to_string(), |(words, _)| words)));
        }
        out
    }
}

/// A reason that a card words to follow the name of its agent (`its skills are behind an experimental flag`) stands alone as a line of the page, and a line begins with a capital.
fn with_a_capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}
