//! The rows of the list of agents, as the calm Agents page draws them (`build6_settings_agents`, the owner's way A): one sentence, and one
//! card of one-line rows. A row is the mark of the agent with its dot, its name, how it stands in one of six words (`welcome::stand`),
//! the ONE button that goes with the word (only where a step is left) and a chevron. A press on the row opens its panel under it: the
//! rest of what a row used to carry (Start Thread, Check, the account, taking Cursio out again, how it opens, where it lives). Nothing
//! here knows more of an agent than the page already did: the catalogue's look, what Check learned, and how far Cursio is set up.
//!
//! Under the card are two quiet lines, each with its one button: the agents that are not installed here (hidden, and shown on request)
//! and, when the config names a computer, where the agents on it are set up.

use super::agents_page::Setup;
use super::*;
use crate::welcome::stand::Stand;

/// The one sentence over the list: the first screen's own words, without its promise of a way back (the panel of a row keeps that one).
pub(in crate::settings_ui) const SENTENCE: &str = "Cursio watches your agents to tell you when one needs you, and teaches them to use it.";

/// What the tooltips of Set up and Check say: the two halves of the paragraph that used to head the list, each where it is wanted.
pub(in crate::settings_ui) const SET_UP_TIP: &str =
    "Lets the agent tell Cursio when it works or waits, and teaches it about Cursio. Applies to new sessions";
pub(in crate::settings_ui) const CHECK_TIP: &str = "Runs the agent once, with nothing to do, to see what it needs";

/// The button that undoes Set up, and what it leaves alone.
pub(in crate::settings_ui) const TAKE_OUT: &str = "Take Cursio out of it";
pub(in crate::settings_ui) const TAKE_OUT_SAYS: &str = "Take-out removes only what Cursio added to this agent\u{2019}s own settings folder.";

/// The sentences under the card, and the words of their buttons.
pub(in crate::settings_ui) const HIDDEN_SAYS: &str = "Agents that are not installed here are hidden.";
pub(in crate::settings_ui) const SHOWN_SAYS: &str = "Showing the agents that are not installed too.";
pub(in crate::settings_ui) const COMPUTERS_SAY: &str = "Agents on another computer are set up from Computers.";

/// Whether there is anything of Cursio's in the agent to take out again: the button for it and the sentence that says what it removes go
/// together, and a row that has nothing of Cursio's in it shows neither.
pub(in crate::settings_ui) fn takes_out(setup: &Setup) -> bool {
    matches!(setup, Setup::On | Setup::Part(_))
}

/// The one button a row has at rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) enum Step {
    /// Put Cursio's hooks and skill into the agent.
    SetUp(welcome::Agent),
    /// Sign in at a terminal.
    SignIn,
    /// An agent with no Thread that needs to sign in is opened in a tab, where it asks.
    OpenInTab,
    /// How to get the program.
    Install,
    /// Ask the agent again.
    Check,
    /// Mend a version that the agent's card knows not to work: the line of the card's row, typed into a new tab for the person to send.
    Update(&'static str),
}

impl Step {
    /// What the button says: the word that goes with the stand, except for the one agent that has no Thread to sign in to.
    pub(in crate::settings_ui) fn label(self) -> &'static str {
        let word = match self {
            Step::SetUp(_) => Stand::OneStep.action(),
            Step::SignIn => Stand::SignIn.action(),
            Step::OpenInTab => Some("Open in a tab"),
            Step::Install => Stand::NotInstalled.action(),
            Step::Check => Stand::Failed.action(),
            Step::Update(_) => Stand::Update.action(),
        };
        word.unwrap_or_default()
    }
}

/// How a row stands: its program's state, and whether Cursio has a step left to take for it (Set up finishes what is not whole).
pub(in crate::settings_ui) fn stand_of(state: &State, line: &Line) -> Stand {
    Stand::of(state, matches!(line.setup, Setup::Off | Setup::Part(_)))
}

/// The one button a row has at rest, from how it stands: none where nothing is left to do, and none where there is no way to get the
/// agent (Grok and dsh have no line to install them by).
pub(in crate::settings_ui) fn step_of(entry: &Entry, line: &Line, stand: Stand) -> Option<Step> {
    let chat = entry.kind == catalogue::Kind::Acp;
    match stand {
        Stand::Ready => None,
        Stand::OneStep => line.follows.map(Step::SetUp),
        Stand::SignIn if chat => Some(Step::SignIn),
        Stand::SignIn => Some(Step::OpenInTab),
        Stand::NotInstalled => (!entry.how_to_install.is_empty()).then_some(Step::Install),
        Stand::Failed => chat.then_some(Step::Check),
        // The line that mends it is the card's, which this table has not got: `SettingsView::row_step` finds it.
        Stand::Update => None,
    }
}

/// What a row is doing now, in place of its word: it is being asked, or its files are being changed.
pub(in crate::settings_ui) fn working_of(checking: bool, changing: Option<bool>) -> Option<&'static str> {
    match (checking, changing) {
        (true, _) => Some("Checking\u{2026}"),
        (false, Some(true)) => Some("Setting up\u{2026}"),
        (false, Some(false)) => Some("Taking out\u{2026}"),
        (false, None) => None,
    }
}

/// The word of a row: what it is doing now, or how it stands.
pub(in crate::settings_ui) fn word_of(stand: Stand, working: Option<&'static str>) -> &'static str {
    working.unwrap_or_else(|| stand.word())
}

/// The tone of the word: the dot of the mark carries the colour, so a ready agent's word is quiet.
pub(in crate::settings_ui) fn tone_of(stand: Stand, working: bool, theme: &Theme) -> Hsla {
    match stand {
        _ if working => theme.text_dim,
        Stand::Ready => theme.text_dim,
        Stand::OneStep | Stand::SignIn | Stand::Update => theme.warn,
        Stand::NotInstalled => theme.text_faint,
        Stand::Failed => theme.danger,
    }
}

impl SettingsView {
    /// The agents that are listed, in the order they are drawn, each with how it stands and how far it is set up.
    pub(super) fn agent_lines(&self) -> Vec<(&Entry, State, Line)> {
        let places = self.setup_places();
        self.catalogue_shown()
            .into_iter()
            .map(|entry| {
                let state = self.catalogue_state(&entry.id);
                let line = self.line_for(entry, &state, self.catalogue_busy(&entry.id), &places);
                (entry, state, line)
            })
            .collect()
    }

    /// What the row is doing now: asking the agent (Check), or changing its files (Set up, Take out).
    pub(super) fn row_working(&self, entry: &Entry, line: &Line) -> Option<&'static str> {
        working_of(self.catalogue_busy(&entry.id), line.follows.and_then(|agent| self.setup_busy(agent)))
    }

    /// How the row stands: what `stand_of` says of its program, unless the look at the program found a version that its card knows not to work, and
    /// then it needs an update, in the headline and in the dot, and not the green word that the line under the row denies (`fix292_pi_card_honest`).
    pub(super) fn row_stand(&self, entry: &Entry, state: &State, line: &Line) -> Stand {
        let stand = stand_of(state, line);
        if self.catalogue.bad.contains_key(&entry.id) { stand.when_known_bad() } else { stand }
    }

    /// The line that mends the version that the look found not to work: the `fix_line` of the card's row that said the words, where it has one (the
    /// file of known bad versions has no lines, so a row of it is told and has no button).
    fn fix_line(&self, entry: &Entry) -> Option<&'static str> {
        let words = self.catalogue.bad.get(&entry.id)?;
        let card = crate::vendors::by_name(&entry.name)?.spec();
        card.known_bad.iter().find(|row| row.words == *words).map(|row| row.fix_line).filter(|line| !line.is_empty())
    }

    /// The one button the row has now, or none: nothing is left to do, or it is at work. A version that is known not to work has the card's own line
    /// to type, as its Update.
    pub(super) fn row_step(&self, entry: &Entry, line: &Line, stand: Stand, working: bool) -> Option<Step> {
        match (working, stand) {
            (true, _) => None,
            (false, Stand::Update) => self.fix_line(entry).map(Step::Update),
            (false, _) => step_of(entry, line, stand),
        }
    }

    /// The list: its card of rows, and the two lines under it.
    pub(super) fn agent_list(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let lines = self.agent_lines();
        let hidden = self.catalogue.merged.entries.len() - lines.len();
        let rows: Vec<Div> = lines.iter().map(|(entry, state, line)| self.agent_row(entry, state, line, window, cx)).collect();
        let card = if rows.is_empty() {
            self.list_card(vec![div().child(
                controls::state_block(
                    controls::Phase::Empty,
                    controls::Room::Panel,
                    controls::no_agent_found(controls::AgentKind::Thread, controls::Host::ThisMac),
                    &theme,
                )
                .icon(assets::BOT)
                .hint("Show the agents that are not installed to see how to get one")
                .named("state-catalogue-none"),
            )])
        } else {
            self.list_card(rows)
        };
        div().flex_none().flex().flex_col().gap(px(controls::MD)).child(named(card, || "agent-list".to_string())).child(self.agent_foot(hidden, cx))
    }

    /// One agent in one row.
    fn agent_row(&self, entry: &Entry, state: &State, line: &Line, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let id = entry.id.clone();
        let working = self.row_working(entry, line);
        let stand = self.row_stand(entry, state, line);
        let open = self.catalogue.open.as_deref() == Some(id.as_str());
        let default = self.catalogue_is_default(entry);
        // A newer version of the agent is out (the check found it): one quiet line after the name and how it stands, which goes to a second
        // line where there is no room for it beside them, and never takes the room of the name.
        let newer = self.agent_newer(entry, stand).cloned();
        // Whether Cursio has heard a pane of this agent tell how it stands (`Heard 2m ago`, `Not heard yet`: build195, h4): the last quiet piece of the
        // name's line, in the row's own quiet ink, which goes under the name where there is no room beside it (as the notice of an update does).
        let heard = self.agent_heard(entry, stand);
        // What the window says of this agent's update when it follows one (b918): the words of the notice's list, in place of the versions.
        let said = self.agent_said(entry).cloned();
        // The line is ONE size (b42, way A): a name at 13.5 and the words after it at 12 and 11.5 on `items_baseline()` stood half a point off
        // each other, because a text has no baseline for a flex row to align. The weight and the quiet inks tell the pieces apart, and the
        // boxes of one height are centred on one line.
        let name = div()
            .flex()
            .items_center()
            .text_size(px(13.5))
            .gap(px(controls::SM))
            .min_w_0()
            .when(newer.is_some() || said.is_some() || heard.is_some(), |line| line.flex_wrap().gap_y(px(2.0)))
            .child(named(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(if stand == Stand::NotInstalled { theme.text_dim } else { theme.text })
                    .child(SharedString::from(entry.name.clone())),
                {
                    let id = id.clone();
                    move || format!("catalogue-name-{id}")
                },
            ))
            .child(named(div().flex_none().text_color(tone_of(stand, working.is_some(), &theme)).child(word_of(stand, working)), {
                let id = id.clone();
                move || format!("catalogue-state-{id}")
            }))
            .when(default, |line| line.child(div().flex_none().text_color(theme.text_dim).child("default")))
            .when(entry.own, |line| line.child(div().flex_none().text_color(theme.text_faint).child("yours")))
            .when_some(said.as_ref().map(|said| said.words.clone()).or_else(|| newer.as_ref().map(|newer| newer.drawn())), |line, words| {
                line.child(named(div().min_w_0().text_color(theme.text_dim).child(SharedString::from(words)), {
                    let id = id.clone();
                    move || format!("catalogue-newer-{id}")
                }))
            })
            // Last, so that where the line has no room it is the heard word that goes under the name and the notice of an update keeps its place.
            .when_some(heard, |line, words| {
                line.child(named(div().flex_none().text_color(theme.text_dim).child(SharedString::from(words)), {
                    let id = id.clone();
                    move || format!("catalogue-heard-{id}")
                }))
            });
        let own = id.clone();
        let press = named(
            self.press_area()
                .id(SharedString::from(format!("catalogue-row-{id}")))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.catalogue_toggle_open(&own, cx)))
                .child(crate::welcome_ui::agent_tile(theme, &entry.name, MARK, Some(stand)))
                .child(div().flex_1().min_w_0().child(name)),
            {
                let id = id.clone();
                move || format!("catalogue-row-{id}")
            },
        );
        let step = self.row_step(entry, line, stand, working.is_some()).map(|step| self.step_button(&id, step, cx));
        // A row has ONE button at rest: the step that is left. The update is offered when none is (a row that stands Ready), and not for an
        // agent whose card has no line that was verified: that one is told and has no button.
        let update = newer
            .as_ref()
            .filter(|_| step.is_none() && working.is_none() && said.as_ref().is_none_or(|said| said.button))
            .and_then(|newer| newer.line.map(|_| newer.vendor.spec().key))
            .map(|key| self.update_button(&id, key, cx));
        let head = self
            .list_row_to_press()
            .child(press)
            .child(div().flex_none().flex().items_center().gap(px(controls::SM)).children(update).children(step).child(self.chevron(&id, open, cx)));
        // A version that the agent's card knows not to work: one dim line under the row, in the room that the name has, for the person to read and
        // act on (`known_bad`, A3). The headline says it too (`row_stand`: `Needs an update`), and the row's one button is the card's line to type.
        let bad = self.catalogue.bad.get(&id).copied();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .child(head)
            .when_some(bad, |row, words| {
                row.child(div().pl(px(controls::MD + MARK + controls::MD)).pr(px(controls::MD)).pb(px(controls::SM)).child(named(
                    div().min_w_0().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(words)),
                    {
                        let id = id.clone();
                        move || format!("catalogue-bad-{id}")
                    },
                )))
            })
            .when(open, |row| row.child(self.agent_panel(entry, state, line, window, cx)))
            .when(!open && self.catalogue.install.as_deref() == Some(id.as_str()), |row| {
                row.child(div().pl(px(controls::MD + MARK + controls::MD)).pr(px(controls::MD)).pb(px(controls::MD)).child(self.catalogue_install_card(entry, cx)))
            })
    }

    /// The chevron at the end of a row: it opens and shuts the panel, as a press on the row does, and it is a stop of the Tab key with
    /// the one ring (the row itself is not, so that a walk down the list is two stops for an agent and not three).
    fn chevron(&self, id: &str, open: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let name = format!("agent-more-{id}");
        let stop = self.stop(&name, cx);
        let ring = self.ringed(&stop);
        let own = id.to_string();
        named(
            controls::icon_button(SharedString::from(name.clone()), if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, theme)
                .on(Tone::Card)
                .selected(open)
                .track_focus(&stop.tab_stop(true))
                .when(ring, move |button| button.shadow(controls::focus_ring(&theme)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.catalogue_toggle_open(&own, cx))),
            move || name,
        )
        .into_any_element()
    }

    /// The button of a row's one step.
    fn step_button(&self, id: &str, step: Step, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        match step {
            Step::SetUp(agent) => {
                let name = format!("setup-{id}");
                let mut button = widgets::button(SharedString::from(name.clone()), step.label(), Kind::Secondary, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.setup_change(agent, true, cx)));
                button.interactivity().tooltip(widgets::tip(Stand::OneStep.action().unwrap_or_default(), Some(SET_UP_TIP), None, theme));
                named(button, move || name).into_any_element()
            }
            Step::SignIn => self.catalogue_button("catalogue-signin", id, step.label(), Kind::Secondary, cx, |this, id, _, cx| this.catalogue_sign_in(id, cx)),
            Step::OpenInTab => self.catalogue_button("catalogue-start", id, step.label(), Kind::Secondary, cx, |this, id, _, cx| this.catalogue_start(id, cx)),
            Step::Install => self.catalogue_button("catalogue-install", id, step.label(), Kind::Secondary, cx, |this, id, _, cx| this.catalogue_toggle_install(id, cx)),
            Step::Check => self.check_button(id, Kind::Secondary, cx),
            Step::Update(line) => {
                // The notice's own Update (`update_button`) is drawn only where a row has no step, so the two never stand together and share the name.
                // The line is TYPED into a new tab and not run, as an install's is (`SettingsEvent::TypeInNewTab`): the Return is the person's.
                let name = format!("catalogue-update-{id}");
                let button = widgets::button(SharedString::from(name.clone()), step.label(), Kind::Secondary, theme)
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::TypeInNewTab(line.to_string()))));
                named(button, move || name).into_any_element()
            }
        }
    }

    /// The Update of a row whose agent is newer: it asks the window to update the agent whose card has `key`, as the notice's Update does. The window
    /// TYPES the card's own update line into a new tab (Settings is put away to let it be seen) and follows the tab; Return is the person's unless
    /// they switched `agent_update_return` on.
    fn update_button(&self, id: &str, key: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let name = format!("catalogue-update-{id}");
        let button = widgets::button(SharedString::from(name.clone()), "Update", Kind::Secondary, theme)
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::UpdateAgent(key))));
        named(button, move || name).into_any_element()
    }

    /// Check, with what it does in its tooltip: the page has no paragraph about it.
    fn check_button(&self, id: &str, kind: Kind, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let (name, own) = (format!("catalogue-check-{id}"), id.to_string());
        let mut button = widgets::button(SharedString::from(name.clone()), Step::Check.label(), kind, theme)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.catalogue_check(&own, cx)));
        button.interactivity().tooltip(widgets::tip(Step::Check.label(), Some(CHECK_TIP), None, theme));
        named(button, move || name).into_any_element()
    }

    /// What a row says when it is opened: what can be done with the agent besides its one step, how it opens, its account, how to take
    /// Cursio out of it again, and what the row used to say under its name (the command, how it signs in, where it lives).
    fn agent_panel(&self, entry: &Entry, state: &State, line: &Line, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let stand = self.row_stand(entry, state, line);
        let working = self.row_working(entry, line).is_some();
        let id = entry.id.clone();
        let chat = entry.kind == catalogue::Kind::Acp;
        let step = self.row_step(entry, line, stand, working);
        let mut buttons: Vec<AnyElement> = Vec::new();
        if *state != State::NotFound {
            // What the row has as its button is not said twice: a name is one control.
            if step != Some(Step::OpenInTab) {
                buttons.push(self.catalogue_button(
                    "catalogue-start",
                    &id,
                    if chat { "Start Thread" } else { "Open in a tab" },
                    Kind::Secondary,
                    cx,
                    |this, id, _, cx| this.catalogue_start(id, cx),
                ));
            }
            if chat && step != Some(Step::Check) {
                buttons.push(self.check_button(&id, Kind::Quiet, cx));
            }
        }
        buttons.extend(self.agent_account(entry, cx));
        buttons.extend(self.agent_add_account(entry, state, cx));
        if let Some(agent) = line.follows.filter(|_| takes_out(&line.setup)) {
            let name = format!("setup-out-{id}");
            buttons.push(
                named(
                    widgets::button(SharedString::from(name.clone()), TAKE_OUT, Kind::Quiet, theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.setup_change(agent, false, cx))),
                    move || name,
                )
                .into_any_element(),
            );
        }
        let dim = |text: String, color: Hsla| div().text_size(px(12.0)).line_height(px(17.0)).text_color(color).child(SharedString::from(text)).into_any_element();
        let mut said: Vec<AnyElement> = Vec::new();
        match (state, self.catalogue.checked.get(&id).and_then(|checked| checked.who.as_ref())) {
            // A check that failed says so here, in the words the agent gave (the row's own word is the fifth, `Check failed`).
            (State::Failed(why), _) => {
                let name = format!("catalogue-why-{id}");
                said.push(named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.danger).child(SharedString::from(why.clone())), move || name).into_any_element());
            }
            (_, Some(who)) => said.push(dim(format!("It calls itself {who}"), theme.text_dim)),
            _ if !chat => said.push(dim("No Thread: it runs in a tab".to_string(), theme.text_dim)),
            _ => {}
        }
        if line.opens == Some(true) && *state == State::NotFound {
            said.push(dim(format!("Opens as a Thread, but it is not found on {}", controls::Host::ThisMac.in_a_sentence()), theme.warn));
        }
        if let Some(agent) = line.follows {
            // What Set up leaves alone is said where the person can read why a row that needs nothing still has a word to say.
            if let Some((words, true)) = agents_page::setup_words(agents_page::can_of(agent), &line.setup).filter(|_| matches!(line.setup, Setup::Left(_))) {
                said.push(dim(words, theme.warn));
            }
            // The sentence goes with its button: a row with nothing of Cursio's in it has nothing to take out.
            if takes_out(&line.setup) {
                said.push(dim(TAKE_OUT_SAYS.to_string(), theme.text_faint));
            }
            said.extend(self.setup_said(agent).iter().map(|text| dim(text.clone(), theme.danger)));
        }
        let opens = line.opens.map(|thread| self.opens_choice(&id, &entry.name, thread, cx));
        // Only an agent that is a Thread, and is found, writes words for the window (`Write it for me`): the model for them is chosen here.
        let small_job = if chat && *state != State::NotFound { self.small_job_choice(&entry.name, cx) } else { None };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .pl(px(controls::MD + MARK + controls::MD))
            .pr(px(controls::MD))
            .pb(px(controls::MD))
            .when(!buttons.is_empty(), |panel| {
                panel.child(div().flex().flex_wrap().items_center().gap_x(px(controls::MD)).gap_y(px(controls::SM)).children(buttons))
            })
            .when_some(opens, |panel, choice| panel.child(div().flex().child(choice)))
            .when_some(small_job, |panel, choice| panel.child(choice))
            .children(self.agent_accounts(entry, state, window, cx))
            .children(said)
            .child(self.catalogue_more(entry, state, cx))
            .when(self.catalogue.install.as_deref() == Some(id.as_str()), |panel| panel.child(self.catalogue_install_card(entry, cx)))
    }

    /// The account the agent is used with: a chip as tall as a button, which switches to the next one.
    fn agent_account(&self, entry: &Entry, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let product = crate::accounts::product_named(&entry.id).or_else(|| crate::accounts::product_named(&entry.name))?;
        let slug = crate::accounts::product_slug(product);
        let active = crate::accounts::active_profile(product);
        let label = active.as_ref().map(|info| format!("account: {}", info.profile)).unwrap_or_else(|| "account: default".to_string());
        let chip_tone = match active.as_ref().map(|info| info.status) {
            Some(crate::accounts::QuotaStatus::Exhausted { .. }) => theme.danger,
            Some(crate::accounts::QuotaStatus::Warning) => theme.warn,
            Some(crate::accounts::QuotaStatus::Ok) => theme.ok,
            None => theme.text_dim,
        };
        let probe_name = format!("account-switch-{slug}");
        Some(
            named(
                div()
                    .id(SharedString::from(probe_name.clone()))
                    .flex_none()
                    .h(px(controls::HIT))
                    .px(px(controls::SM))
                    .flex()
                    .items_center()
                    .rounded(px(crate::controls::RADIUS))
                    .tone(&theme, Tone::Sunken)
                    .cursor_pointer()
                    .hover_tone(&theme, Tone::Sunken)
                    .pressed_tone(&theme, Tone::Sunken)
                    .text_size(px(11.5))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(chip_tone)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.catalogue_switch_account(product, cx);
                    }))
                    .child(SharedString::from(label)),
                move || probe_name,
            )
            .into_any_element(),
        )
    }

    /// What is under the list: the agents that are not here (a plain sentence and one button), and, when the config names a computer,
    /// where the agents on it are set up.
    fn agent_foot(&self, hidden: usize, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let all = self.catalogue.all;
        // No count of what is hidden: the catalogue knows of forty agents that are not here, and a number of them is noise on a calm page.
        let toggle = (hidden > 0 || all).then(|| {
            self.foot_line(
                "agents-not-installed",
                if all { SHOWN_SAYS } else { HIDDEN_SAYS },
                named(
                    widgets::button("catalogue-all", if all { "Hide" } else { "Show" }, Kind::Secondary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.catalogue.all = !this.catalogue.all;
                        cx.notify();
                    })),
                    || "catalogue-all".to_string(),
                ),
            )
        });
        let computers = (!self.config.machines.is_empty()).then(|| {
            self.foot_line(
                "agents-other-computers",
                COMPUTERS_SAY,
                named(
                    widgets::button("agents-open-computers", "Computers", Kind::Secondary, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.go(Page::Computers, window, cx))),
                    || "agents-open-computers".to_string(),
                ),
            )
        });
        div().flex_none().flex().flex_col().gap(px(controls::SM)).children(toggle).children(computers)
    }

    /// One line at the foot of the list: a plain sentence and the one button that goes with it.
    fn foot_line(&self, probe_name: &'static str, sentence: &'static str, button: impl IntoElement) -> Div {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(controls::MD))
            .px(px(controls::MD))
            .child(named(
                div().flex_1().min_w_0().text_size(px(12.0)).line_height(px(17.0)).text_color(self.theme.text_dim).child(sentence),
                move || probe_name.to_string(),
            ))
            .child(button)
    }
}

/// How big the mark of an agent is in a row.
const MARK: f32 = 28.0;

impl SettingsView {
    /// What the rows say, for the scripts and for the tests: one line for each row that is listed, with the word it shows (one of six,
    /// `welcome::stand`, or what it is doing now), the one button it has at rest, and whether its panel is open.
    pub(super) fn agents_stands(&self) -> String {
        let mut out = String::new();
        for (entry, state, line) in self.agent_lines() {
            let working = self.row_working(entry, &line);
            let stand = self.row_stand(entry, &state, &line);
            let step = self.row_step(entry, &line, stand, working.is_some()).map_or("no button", Step::label);
            let open = if self.catalogue.open.as_deref() == Some(entry.id.as_str()) { ", open" } else { "" };
            out.push_str(&format!("  stand {}: {} [{step}]{open}\n", entry.id, word_of(stand, working)));
            // Whether Cursio has heard a pane of the agent tell how it stands, as the row says it (build195, h4).
            if let Some(words) = self.agent_heard(entry, stand) {
                out.push_str(&format!("  heard {}: {words}\n", entry.id));
            }
            // What the window says of the agent's update, when it follows one (b918): the words that stand in place of the versions and the button the
            // row has (none: the list has none for that stage, a step is left, or the card has no line). Else a newer version, when one is out: what the
            // line says and the button it has (none: no step is left and the card has a line).
            let newer = self.agent_newer(entry, stand);
            if let Some(said) = self.agent_said(entry) {
                let button = if said.button && step == "no button" && working.is_none() && newer.is_some_and(|newer| newer.line.is_some()) { "Update" } else { "no button" };
                out.push_str(&format!("  said {}: {} [{button}]\n", entry.id, said.words));
            } else if let Some(newer) = newer {
                let button = if step == "no button" && working.is_none() && newer.line.is_some() { "Update" } else { "no button" };
                out.push_str(&format!("  newer {}: {} [{button}]\n", entry.id, newer.sentence()));
            }
            // A version that the card knows not to work: the card's words, as the row draws them.
            if let Some(words) = self.catalogue.bad.get(&entry.id) {
                out.push_str(&format!("  bad {}: {words}\n", entry.id));
            }
        }
        out
    }
}
