//! The open card of an agent on the Agents page, in four groups. The panel under a row used to be one stack of some fifteen things in three paragraphs,
//! in the order in which the code had grown them; it is four groups now, each with a small label in the faint ink:
//!
//! - `Use`: how the agent opens (`Opens as`), the model for small jobs, and whether it is the default;
//! - `Account`: the account in use and a new one, how to sign in in ONE line, and the names of the variables that hold a key behind `Details`;
//! - `Setup`: start it, check it, install it, and `Take Cursio out of it`, a quiet text button that stands last, with what went wrong under them;
//! - `About`: its homepage, and what runs it (the command, how its Thread is run, what it calls itself) behind `Show the command`.
//!
//! Nothing is added and no fact of the card is lost: every control and every line that the panel had is in one of the groups, on a tooltip, or behind
//! one of the two buttons that open a quiet block (both are shut each time a card is opened). A help text is ONE line at 12.5 pt in the dim ink, cut with
//! an ellipsis where it has no room, and its whole sentence is its tooltip; what is a reason or a fault (why a check failed, what Set up could not do)
//! wraps, for it must be read to the end. The card has ONE filled button at most: the row's own step when it has one (`Set up`, `Sign in`, `Update`...),
//! and else `Start Thread`; every other button of it is a text button.

use super::agents_page::Setup;
use super::rows::{takes_out, Step, MARK, TAKE_OUT, TAKE_OUT_SAYS};
use super::*;
use crate::catalogue::AuthHint;

/// The four groups of an open card, in the order in which they are drawn and in which the Tab key walks them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) enum Group {
    Use,
    Account,
    Setup,
    About,
}

impl Group {
    /// The small label of the group.
    pub(in crate::settings_ui) fn label(self) -> &'static str {
        match self {
            Group::Use => "Use",
            Group::Account => "Account",
            Group::Setup => "Setup",
            Group::About => "About",
        }
    }

    /// The word that a probe name has for it: `agent-group-ID-WORD`.
    pub(in crate::settings_ui) fn slug(self) -> &'static str {
        match self {
            Group::Use => "use",
            Group::Account => "account",
            Group::Setup => "setup",
            Group::About => "about",
        }
    }
}

/// How wide the label of a group is where it stands beside the group's rows.
const LABEL_W: f32 = 64.0;
/// From which width of the page's body the labels stand beside the rows; under it the card has not the room for the rows beside a label (at 340 points of
/// window a row of the card is some 210 wide), and the label stands over the group.
pub(in crate::settings_ui) const LABELS_BESIDE: f32 = 400.0;
/// The height of a line of controls: a row of the card is at least this high, and a label that stands beside it is centred on it.
const LINE: f32 = 28.0;
/// A help text: its size and the height of its line.
const HELP: f32 = 12.5;
const HELP_LINE: f32 = 17.0;

/// How wide the page's body is in a window `window` points wide: the card is 0.94 of it up to `WIDTH`, the list of pages stands beside the page from
/// `NARROW` on, and the body has `XL` of room at each side. A window of 700 points has a wider body than one of 760, for the list of pages is a
/// strip over the page in the first and a column beside it in the second.
pub(in crate::settings_ui) fn body_width(window: f32) -> f32 {
    let card = (window * 0.94).min(WIDTH);
    let side = if window < NARROW { 0.0 } else { SIDEBAR };
    card - side - 2.0 * controls::XL
}

/// What is behind the two buttons that open a quiet block of a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) enum Disclosure {
    /// `Details`, in the Account group: the names of the variables that hold a key.
    Details,
    /// `Show the command`, in the About group: what runs the agent and how.
    Command,
}

/// How a line of words in the card is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) enum Fit {
    /// A reason or a fault: it wraps, for it must be read to the end.
    Wraps,
    /// A help text: ONE line, cut with an ellipsis where it has no room, and its own words are its tooltip.
    One,
    /// A help text of one line whose tooltip is a longer sentence than the line.
    OneWith(&'static str),
}

/// The sign-in of an agent as the card says it: ONE line, and the names of the variables that hold a key, which go behind `Details`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) struct SignIn {
    /// The line: how to sign in at a terminal, or that a key is how it signs in. None where nothing is known.
    pub line: Option<String>,
    /// The variables (their names, never their values) that the agent reads a key from.
    pub keys: Vec<String>,
}

/// The sign-in of an agent from what the catalogue knows (`catalogue::Entry::auth`): the line `Sign in at a terminal: codex login` where a terminal does
/// it, else the line that a key does; and the names of the variables. The panel used to say each of them as a line of its own (`Signing in: a key in
/// CODEX_API_KEY`).
pub(in crate::settings_ui) fn sign_in_of(auth: &[AuthHint]) -> SignIn {
    let terminal = auth.iter().find_map(|hint| match hint {
        AuthHint::Terminal(command) => Some(command.as_str()),
        _ => None,
    });
    let keys: Vec<String> = auth
        .iter()
        .filter_map(|hint| match hint {
            AuthHint::EnvVar(name) => Some(name.clone()),
            _ => None,
        })
        .collect();
    let line = match terminal {
        Some(command) => Some(format!("Sign in at a terminal: {command}")),
        None if !keys.is_empty() => Some("Signs in with a key".to_string()),
        None => None,
    };
    SignIn { line, keys }
}

/// What `Details` says of the keys: that the agent reads one from these variables, besides the sign-in line or in place of it.
pub(in crate::settings_ui) fn keys_words(keys: &[String], besides: bool) -> String {
    let names = keys.join(" or ");
    if besides { format!("A key works too: the agent reads it from {names}") } else { format!("The agent reads its key from {names}") }
}

/// The kind of the card's `Start` button: the card has one filled button at most, so it is the row's own step where the row has one, and the `Copy` of the
/// card that says how to install the agent while that card is open, and else this one.
pub(in crate::settings_ui) fn start_kind(step: Option<Step>, installing: bool) -> Kind {
    if step.is_none() && !installing { Kind::Secondary } else { Kind::Quiet }
}

/// The words that a disclosure's button says: what it does now.
pub(in crate::settings_ui) fn disclosure_words(which: Disclosure, open: bool) -> &'static str {
    match (which, open) {
        (Disclosure::Details, false) => "Details",
        (Disclosure::Details, true) => "Hide details",
        (Disclosure::Command, false) => "Show the command",
        (Disclosure::Command, true) => "Hide the command",
    }
}

#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    /// What a test reads of the card's lines of words: the name each was given and its words, in the order they were drawn.
    pub(in crate::settings_ui) static SAID: std::cell::RefCell<Vec<(String, String)>> = const { std::cell::RefCell::new(Vec::new()) };
}

impl SettingsView {
    /// The open card of an agent: its groups under the row (a group that has nothing to hold is not drawn), and then the card that says how to get the
    /// agent, when that is asked for.
    pub(super) fn agent_panel(&self, entry: &Entry, state: &State, line: &Line, window: &Window, cx: &mut Context<Self>) -> Div {
        let id = entry.id.clone();
        let stand = self.row_stand(entry, state, line);
        let working = self.row_working(entry, line).is_some();
        let step = self.row_step(entry, line, stand, working);
        let beside = body_width(f32::from(crate::scale::viewport(window).width)) >= LABELS_BESIDE;
        let groups = [
            (Group::Use, self.use_rows(entry, state, line, cx)),
            (Group::Account, self.account_rows(entry, state, window, cx)),
            (Group::Setup, self.setup_rows(entry, state, line, step, cx)),
            (Group::About, self.about_rows(entry, cx)),
        ];
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::MD))
            .pl(px(controls::MD + MARK + controls::MD))
            .pr(px(controls::MD))
            .pb(px(controls::MD))
            .children(groups.into_iter().filter(|(_, rows)| !rows.is_empty()).map(|(group, rows)| self.group(group, &id, beside, rows)))
            .when(self.catalogue.install.as_deref() == Some(id.as_str()), |panel| panel.child(self.catalogue_install_card(entry, cx)))
    }

    /// One group: its small label in the faint ink, beside its rows or over them, and the rows one under the other. Every row is at least as high as a
    /// button, so that a label beside the first of them is centred on it whatever the row holds.
    fn group(&self, group: Group, id: &str, beside: bool, rows: Vec<AnyElement>) -> Div {
        let theme = self.theme;
        let (label_name, group_name) = (format!("agent-group-label-{id}-{}", group.slug()), format!("agent-group-{id}-{}", group.slug()));
        let label = named(
            div()
                .flex_none()
                .when(beside, |label| label.w(px(LABEL_W)).h(px(LINE)).flex().items_center())
                .text_size(px(11.5))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(theme.text_faint)
                .child(group.label()),
            move || label_name,
        );
        let rows = rows.into_iter().map(|row| div().min_h(px(LINE)).flex().items_center().child(div().flex_1().min_w_0().child(row)));
        let body = div().flex_1().min_w_0().flex().flex_col().gap(px(4.0)).children(rows);
        named(
            div()
                .flex_none()
                .flex()
                .when(beside, |group| group.flex_row().gap(px(controls::SM)))
                .when(!beside, |group| group.flex_col())
                .child(label)
                .child(body),
            move || group_name,
        )
    }

    /// A line of words in the card, drawn as `fit` says.
    pub(in crate::settings_ui) fn card_line(&self, probe: String, words: impl Into<SharedString>, tone: Hsla, fit: Fit) -> AnyElement {
        let (theme, words) = (self.theme, words.into());
        #[cfg(all(test, feature = "offscreen"))]
        SAID.with(|said| said.borrow_mut().push((probe.clone(), words.to_string())));
        let line = div().id(SharedString::from(probe.clone())).min_w_0().text_size(px(HELP)).line_height(px(HELP_LINE)).text_color(tone);
        match fit {
            Fit::Wraps => named(line.child(words), move || probe).into_any_element(),
            Fit::One | Fit::OneWith(_) => {
                let whole = match fit {
                    Fit::OneWith(whole) => whole.to_string(),
                    _ => words.to_string(),
                };
                named(line.overflow_hidden().whitespace_nowrap().text_ellipsis().tooltip(widgets::tip_of(whole, None, theme)).child(words), move || probe)
                    .into_any_element()
            }
        }
    }

    /// A row of controls that wrap under one another where there is no room for them side by side.
    fn card_buttons(&self, buttons: Vec<AnyElement>) -> AnyElement {
        div().flex().flex_wrap().items_center().gap_x(px(controls::MD)).gap_y(px(controls::SM)).children(buttons).into_any_element()
    }

    /// The button that opens or shuts one of the two quiet blocks of a card.
    fn disclosure_button(&self, which: Disclosure, id: &str, open: bool, cx: &mut Context<Self>) -> AnyElement {
        let stem = match which {
            Disclosure::Details => "agent-details",
            Disclosure::Command => "agent-command",
        };
        self.catalogue_button(stem, id, disclosure_words(which, open), Kind::Quiet, cx, move |this, _, _, cx| this.catalogue_disclose(which, cx))
    }

    /// A quiet block under a group's rows, which a disclosure shows: a sunken box with its lines in the dim ink.
    pub(super) fn card_block(&self, probe: String, lines: Vec<AnyElement>) -> AnyElement {
        let theme = self.theme;
        named(
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .px(px(controls::MD))
                .py(px(controls::SM))
                .rounded(px(controls::RADIUS_CARD))
                .tone(&theme, Tone::Sunken)
                .children(lines),
            move || probe,
        )
        .into_any_element()
    }

    /// `Use`: how the agent opens, the model for small jobs and the default.
    fn use_rows(&self, entry: &Entry, state: &State, line: &Line, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (theme, id) = (self.theme, entry.id.clone());
        let chat = entry.kind == catalogue::Kind::Acp;
        let found = *state != State::NotFound;
        let mut rows: Vec<AnyElement> = Vec::new();
        if let Some(thread) = line.opens {
            rows.push(self.opens_choice(&id, &entry.name, thread, cx));
            if thread && !found {
                let words = format!("Opens as a Thread, but it is not found on {}", controls::Host::ThisMac.in_a_sentence());
                rows.push(self.card_line(format!("agent-help-{id}-not-found"), words, theme.warn, Fit::Wraps));
            }
        }
        // Only an agent that is a Thread, and is found, writes words for the window (`Write it for me`): the model for them is chosen here.
        if chat && found {
            rows.extend(self.small_job_choice(&entry.name, cx));
            let default = self.catalogue_is_default(entry);
            let name = format!("catalogue-default-{id}");
            let mut button = widgets::button(SharedString::from(name.clone()), if default { "Not the default" } else { "Make default" }, Kind::Quiet, theme)
                .on_click(cx.listener({
                    let own = id.clone();
                    move |this, _: &ClickEvent, _, cx| this.catalogue_default(&own, !default, cx)
                }));
            button.interactivity().tooltip(widgets::tip("Make default", Some("New Threads start with it. Without one, the first that is ready starts"), None, theme));
            rows.push(div().flex().child(named(button, move || name)).into_any_element());
        }
        if !chat && !matches!(state, State::Failed(_)) {
            rows.push(self.card_line(format!("agent-help-{id}-no-thread"), "No Thread: it runs in a tab", theme.text_dim, Fit::One));
        }
        rows
    }

    /// `Account`: the account in use and a new one, how to sign in, and behind `Details` the variables of a key.
    fn account_rows(&self, entry: &Entry, state: &State, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (theme, id) = (self.theme, entry.id.clone());
        let mut rows: Vec<AnyElement> = Vec::new();
        let accounts: Vec<AnyElement> = [self.agent_account(entry, cx), self.agent_add_account(entry, state, cx)].into_iter().flatten().collect();
        if !accounts.is_empty() {
            rows.push(self.card_buttons(accounts));
        }
        rows.extend(self.agent_accounts(entry, state, window, cx).map(IntoElement::into_any_element));
        let sign = sign_in_of(&entry.auth);
        if let Some(words) = sign.line.clone() {
            let besides = words.starts_with("Sign in at");
            let open = self.catalogue.details && !sign.keys.is_empty();
            let mut row: Vec<AnyElement> = vec![self.card_line(format!("agent-help-{id}-sign-in"), words, theme.text_dim, Fit::One)];
            if !sign.keys.is_empty() {
                row.push(self.disclosure_button(Disclosure::Details, &id, open, cx));
            }
            rows.push(self.card_buttons(row));
            if open {
                let keys = self.card_line(format!("agent-help-{id}-keys"), keys_words(&sign.keys, besides), theme.text_dim, Fit::Wraps);
                rows.push(self.card_block(format!("agent-details-body-{id}"), vec![keys]));
            }
        }
        rows
    }

    /// `Setup`: start it, check it, install it, and take Cursio out of it (which stands last), and what went wrong under them.
    fn setup_rows(&self, entry: &Entry, state: &State, line: &Line, step: Option<Step>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (theme, id) = (self.theme, entry.id.clone());
        let chat = entry.kind == catalogue::Kind::Acp;
        let found = *state != State::NotFound;
        let mut buttons: Vec<AnyElement> = Vec::new();
        if found {
            // What the row has as its button is not said twice: a name is one control.
            if step != Some(Step::OpenInTab) {
                let label = if chat { "Start Thread" } else { "Open in a tab" };
                let installing = self.catalogue.install.as_deref() == Some(id.as_str());
                buttons.push(self.catalogue_button("catalogue-start", &id, label, start_kind(step, installing), cx, |this, id, _, cx| this.catalogue_start(id, cx)));
            }
            if chat && step != Some(Step::Check) {
                buttons.push(self.check_button(&id, Kind::Quiet, cx));
            }
            if !entry.how_to_install.is_empty() {
                buttons.push(self.catalogue_button("catalogue-install", &id, "Install\u{2026}", Kind::Quiet, cx, |this, id, _, cx| this.catalogue_toggle_install(id, cx)));
            }
        }
        if entry.own {
            let sure = self.catalogue.sure.as_deref() == Some(id.as_str());
            let (name, own) = (format!("catalogue-remove-{id}"), id.clone());
            buttons.push(
                named(
                    controls::destructive_button(SharedString::from(name.clone()), if sure { "Sure? It leaves the list" } else { "Remove" }, sure, theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.catalogue_remove(&own, cx))),
                    move || name,
                )
                .into_any_element(),
            );
        }
        if let Some(agent) = line.follows.filter(|_| takes_out(&line.setup)) {
            let name = format!("setup-out-{id}");
            let mut button = widgets::button(SharedString::from(name.clone()), TAKE_OUT, Kind::Quiet, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.setup_change(agent, false, cx)));
            // What it removes is said where it is pressed, and not in a line under the buttons.
            button.interactivity().tooltip(widgets::tip(TAKE_OUT, Some(TAKE_OUT_SAYS), None, theme));
            buttons.push(named(button, move || name).into_any_element());
        }
        let mut rows: Vec<AnyElement> = Vec::new();
        if !buttons.is_empty() {
            rows.push(self.card_buttons(buttons));
        }
        // A check that failed says so in the words the agent gave (the row's own word is the fifth, `Check failed`).
        if let State::Failed(why) = state {
            rows.push(self.card_line(format!("catalogue-why-{id}"), why.clone(), theme.danger, Fit::Wraps));
        }
        if let Some(agent) = line.follows {
            // What Set up leaves alone is said where the person can read why a row that needs nothing still has a word to say.
            if let Some((words, true)) = agents_page::setup_words(agents_page::can_of(agent), &line.setup).filter(|_| matches!(line.setup, Setup::Left(_))) {
                rows.push(self.card_line(format!("agent-help-{id}-left-alone"), words, theme.warn, Fit::Wraps));
            }
            rows.extend(self.setup_said(agent).iter().enumerate().map(|(at, text)| self.card_line(format!("agent-help-{id}-setup-said-{at}"), text.clone(), theme.danger, Fit::Wraps)));
        }
        rows
    }

    /// `About`: the homepage, and behind `Show the command` what runs the agent.
    fn about_rows(&self, entry: &Entry, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (theme, id) = (self.theme, entry.id.clone());
        let mut buttons: Vec<AnyElement> = Vec::new();
        if !entry.homepage.is_empty() {
            let (name, url) = (format!("catalogue-homepage-{id}"), entry.homepage.clone());
            let mut button = widgets::button(SharedString::from(name.clone()), "Open homepage", Kind::Quiet, theme).on_click({
                let url = url.clone();
                cx.listener(move |_, _: &ClickEvent, _, cx| cx.open_url(&url))
            });
            // The address is where the button goes, said where it is pressed and not in a line of the card.
            button.interactivity().tooltip(widgets::tip_of(url, None, theme));
            buttons.push(named(button, move || name).into_any_element());
        }
        let who = self.catalogue.checked.get(&id).and_then(|checked| checked.who.clone());
        let behind = !entry.own || !entry.notes.is_empty() || who.is_some();
        let open = self.catalogue.command && behind;
        if behind {
            buttons.push(self.disclosure_button(Disclosure::Command, &id, open, cx));
        }
        let mut rows: Vec<AnyElement> = Vec::new();
        if !buttons.is_empty() {
            rows.push(self.card_buttons(buttons));
        }
        if open {
            let mut lines: Vec<AnyElement> = Vec::new();
            if !entry.own {
                lines.push(self.catalogue_command(entry).into_any_element());
            }
            if !entry.notes.is_empty() {
                lines.push(self.card_line(format!("agent-help-{id}-notes"), entry.notes.clone(), theme.text_dim, Fit::Wraps));
            }
            if entry.needs != entry.command.first().cloned().unwrap_or_default() {
                lines.push(self.card_line(format!("agent-help-{id}-needs"), format!("It needs {} to be installed", entry.needs), theme.text_dim, Fit::Wraps));
            }
            if let Some(who) = who {
                lines.push(self.card_line(format!("agent-help-{id}-who"), format!("It calls itself {who}"), theme.text_dim, Fit::Wraps));
            }
            rows.push(self.card_block(format!("agent-command-body-{id}"), lines));
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn auth() -> Vec<AuthHint> {
        vec![AuthHint::EnvVar("OPENAI_API_KEY".to_string()), AuthHint::EnvVar("CODEX_API_KEY".to_string()), AuthHint::Terminal("codex login".to_string())]
    }

    #[test]
    fn the_four_groups_come_in_one_order_with_a_label_and_a_word_for_a_probe_name_each() {
        let groups = [Group::Use, Group::Account, Group::Setup, Group::About];
        assert_eq!(groups.map(Group::label), ["Use", "Account", "Setup", "About"]);
        assert_eq!(groups.map(Group::slug), ["use", "account", "setup", "about"]);
    }

    #[test]
    fn a_terminal_that_signs_in_is_one_line_and_the_names_of_the_variables_are_kept_for_details() {
        let sign = sign_in_of(&auth());
        assert_eq!(sign.line.as_deref(), Some("Sign in at a terminal: codex login"));
        assert_eq!(sign.keys, ["OPENAI_API_KEY", "CODEX_API_KEY"]);
        assert!(!sign.line.unwrap().contains("KEY"), "no name of a variable stands in the line");
    }

    #[test]
    fn an_agent_that_signs_in_by_a_key_alone_says_so_in_one_line_and_names_the_variable_behind_details() {
        let sign = sign_in_of(&[AuthHint::EnvVar("GEMINI_API_KEY".to_string())]);
        assert_eq!(sign.line.as_deref(), Some("Signs in with a key"));
        assert_eq!(sign.keys, ["GEMINI_API_KEY"]);
        let nothing = sign_in_of(&[AuthHint::None]);
        assert!(nothing.line.is_none() && nothing.keys.is_empty());
        assert!(sign_in_of(&[]).line.is_none());
    }

    #[test]
    fn details_says_which_variables_hold_a_key_and_whether_the_sign_in_line_is_the_way_besides() {
        let keys = ["OPENAI_API_KEY".to_string(), "CODEX_API_KEY".to_string()];
        assert_eq!(keys_words(&keys, true), "A key works too: the agent reads it from OPENAI_API_KEY or CODEX_API_KEY");
        assert_eq!(keys_words(&keys, false), "The agent reads its key from OPENAI_API_KEY or CODEX_API_KEY");
    }

    #[test]
    fn the_card_fills_one_button_at_most_the_rows_step_or_else_start_and_never_beside_the_install_card() {
        assert_eq!(start_kind(None, false), Kind::Secondary, "no step is left on the row: Start is the card's one filled button");
        assert_eq!(start_kind(None, true), Kind::Quiet, "the Copy of the install card is the one filled button while that card is open");
        for step in [Step::SignIn, Step::Install, Step::Check, Step::OpenInTab, Step::Update("a line")] {
            assert_eq!(start_kind(Some(step), false), Kind::Quiet, "{step:?} is filled on the row, so Start is a text button");
        }
    }

    #[test]
    fn a_disclosure_says_what_a_press_does_now() {
        assert_eq!(
            [(Disclosure::Details, false), (Disclosure::Details, true), (Disclosure::Command, false), (Disclosure::Command, true)].map(|(which, open)| disclosure_words(which, open)),
            ["Details", "Hide details", "Show the command", "Hide the command"]
        );
    }

    #[test]
    fn the_body_is_as_wide_as_the_card_leaves_it_and_a_window_of_700_has_a_wider_one_than_760() {
        let near = |a: f32, b: f32| (a - b).abs() < 0.6;
        assert!(near(body_width(760.0), 470.4), "{}", body_width(760.0));
        assert!(near(body_width(520.0), 440.8), "{}", body_width(520.0));
        assert!(near(body_width(340.0), 271.6), "{}", body_width(340.0));
        assert!(near(body_width(1000.0), 576.0), "{}", body_width(1000.0));
        assert!(body_width(700.0) > body_width(760.0), "the pages are a strip over the page under 760 points, and a column beside it from there");
    }

    #[test]
    fn the_labels_stand_beside_their_rows_from_a_window_of_about_480_points_and_over_them_under_it() {
        assert!(body_width(300.0) < LABELS_BESIDE && body_width(340.0) < LABELS_BESIDE && body_width(420.0) < LABELS_BESIDE && body_width(470.0) < LABELS_BESIDE);
        assert!(body_width(480.0) >= LABELS_BESIDE && body_width(520.0) >= LABELS_BESIDE && body_width(760.0) >= LABELS_BESIDE);
    }
}
