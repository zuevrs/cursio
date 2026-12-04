//! `Profiles`: named ways to start an agent (`[[profile]]`, build150 t2, research31d R10), a card of Settings, Agents under the list of agents. A profile is
//! a name, one of the agents, a model, an effort, a mode and ONE line that says when to use it. The `+` menu of the tab strip lists them (a press starts
//! that agent with that model, effort and mode), and a Manager reads them in `agent_list` and starts a helper by the name.
//!
//! The card only keeps the file: Add writes one `[[profile]]` (only the words that were given), Remove takes it out, and nothing is started, asked of an
//! agent or installed here. The cards of `vendors/` are the only list of agents: a profile names one of them in a row of buttons and never adds an agent.
//! A profile whose agent is not here is listed GREYED with the first way to install it that the list above has; one that names no agent (a file written by
//! hand) says so and cannot be started from. How much power a mode gives is the agent's card's and is not said here: a helper that a Manager starts by a profile
//! is held to the Manager's power by the server (`server_power`), whatever the card shows.

use super::*;
use crate::agent_page::starts as menus;
use crate::config::{MOST_PROFILE_NAME, MOST_PROFILE_WHEN, MOST_PROFILE_WORD, MOST_PROFILES, ProfileConfig};
use crate::vendors::{self, VendorId};

/// What the card is called: its title for a search, and what it says of itself.
pub(in crate::settings_ui) const PROFILES: &str = tr_const!("Profiles");
/// One line, as the other cards say theirs (build170 p2), in the 394 points that the card leaves beside its button: what a profile is and where it
/// is listed. The form says its parts, and the search finds the card by `PROFILES_WORDS` (helper, manager, effort, mode ...).
pub(in crate::settings_ui) const PROFILES_ABOUT: &str = tr_const!("A named way to start an agent; the + menu lists them");
pub(in crate::settings_ui) const PROFILES_WORDS: &str = "profiles profile named preset presets way start agent model effort mode when to use worker helper manager plus menu new thread add remove review plan edit \
     default starts with last used permission";

/// The row that ends the card while there is a profile to choose: which of them a new Thread starts with. Its sentence says what is chosen between, and the first word is
/// the agent that was used last, as a new Thread always was.
const STARTS_WITH: &str = tr_const!("New Thread starts with");
const STARTS_WITH_ABOUT: &str = tr_const!("A profile, or the agent used last");
const LAST_USED: &str = tr_const!("Last used");

/// How a profile stands: it can be started from, or why it cannot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) enum Standing {
    Ready,
    /// The agent that it names is no card of Cursio's.
    NoSuchAgent,
    /// The agent is one of the cards and its program is not on this computer.
    NotHere,
}

/// What the card remembers between frames: the form of a new profile. The model, the effort and the mode are the words picked from the menus that the page of the agent has
/// (`agent_page::starts::profile_menus`), none where the agent's own default stands.
pub(in crate::settings_ui) struct Profiles {
    adding: bool,
    /// The agent chosen in the form, one of the cards.
    agent: Option<VendorId>,
    name: Entity<Field>,
    model: Option<String>,
    effort: Option<String>,
    mode: Option<String>,
    /// The models that the chosen agent listed (value and name), read when it is chosen: the menu of the model is made of them.
    models: Vec<(String, String)>,
    when: Entity<Field>,
    /// What the last try to add said was wrong.
    note: Option<String>,
}

impl Profiles {
    pub(in crate::settings_ui) fn new(theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Profiles {
        let name = field(tr!("A name, like Review"), theme, window, cx);
        // The Add button is lit when the form is right, so the page is drawn again as the name is typed.
        cx.subscribe(&name, |_, _, _: &FieldEvent, cx| cx.notify()).detach();
        Profiles {
            adding: false,
            agent: None,
            name,
            model: None,
            effort: None,
            mode: None,
            models: Vec::new(),
            when: field(tr!("When to use it, in one line"), theme, window, cx),
            note: None,
        }
    }

    /// The fields of the form, in the order that Tab goes through them.
    pub(in crate::settings_ui) fn fields(&self) -> [&Entity<Field>; 2] {
        [&self.name, &self.when]
    }

    /// The menus of the form for the agent that is chosen: its page's rows Model, Effort and Mode, with the words that stand.
    fn menus(&self) -> Vec<menus::ProfileMenu> {
        menus::profile_menus(self.agent, &self.models, [self.model.as_deref(), self.effort.as_deref(), self.mode.as_deref()])
    }
}

/// What a script calls the menu of a part of the form: its box, and `select-` and this name for its chip.
fn profile_menu_name(part: menus::Part) -> &'static str {
    match part {
        menus::Part::Model => "agents-profile-model",
        menus::Part::Effort => "agents-profile-effort",
        _ => "agents-profile-mode",
    }
}

/// A word of the form as it is kept: trimmed and on one line, none when nothing is left.
fn said(text: &str) -> Option<String> {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!one_line.is_empty()).then_some(one_line)
}

/// A word of a profile that may be too long, and the sentence that says so with the most it may be.
type WordCheck<'a> = (&'a Option<String>, fn(usize) -> String);

impl SettingsView {
    /// The profile as the file has it, how it stands on this computer: the page's own look at what is here (`seen`), the one that the list above
    /// is drawn from, and never a second look at the disk.
    pub(in crate::settings_ui) fn profile_standing(&self, profile: &ProfileConfig) -> Standing {
        let Some(card) = profile.card() else { return Standing::NoSuchAgent };
        let here = self
            .catalogue
            .merged
            .entries
            .iter()
            .find(|entry| vendors::by_name(&entry.name) == Some(card))
            .is_some_and(|entry| self.catalogue.seen.get(&entry.id).is_some_and(|state| *state != State::NotFound));
        if here { Standing::Ready } else { Standing::NotHere }
    }

    /// What is wrong with the form as it stands, in a line, or nothing when it can be added.
    fn profile_problem(&self, cx: &App) -> Option<String> {
        let page = &self.catalogue.profiles;
        let text = |field: &Entity<Field>| field.read(cx).text().to_string();
        let name = said(&text(&page.name)).unwrap_or_default();
        if name.is_empty() {
            return Some(tr!("Give it a name").to_string());
        }
        if name.chars().count() > MOST_PROFILE_NAME {
            return Some(tr_f!("A name is at most {most} letters", most = MOST_PROFILE_NAME));
        }
        if ProfileConfig::find(&self.config.profiles, &name).is_some() {
            return Some(tr_f!("A profile called {name} is there already", name = name));
        }
        if page.agent.is_none() {
            return Some(tr!("Choose the agent it starts").to_string());
        }
        if self.config.profiles.len() >= MOST_PROFILES {
            return Some(tr_f!("There are {most} profiles: take one away first", most = MOST_PROFILES));
        }
        // Each part says its own sentence whole.
        let parts: [WordCheck<'_>; 3] = [
            (&page.model, |most| tr_f!("A model is at most {most} letters", most = most)),
            (&page.effort, |most| tr_f!("An effort is at most {most} letters", most = most)),
            (&page.mode, |most| tr_f!("A mode is at most {most} letters", most = most)),
        ];
        for (word, said) in parts {
            if word.as_deref().is_some_and(|word| word.chars().count() > MOST_PROFILE_WORD) {
                return Some(said(MOST_PROFILE_WORD));
            }
        }
        if said(&text(&page.when)).is_some_and(|word| word.chars().count() > MOST_PROFILE_WHEN) {
            return Some(tr_f!("The line that says when to use it is at most {most} letters", most = MOST_PROFILE_WHEN));
        }
        None
    }

    /// The problem that the form shows: what the last try said, and nothing while a person is still typing.
    fn profile_shown_problem(&self) -> Option<String> {
        self.catalogue.profiles.note.clone()
    }

    fn profile_open_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.catalogue.profiles.adding = true;
        self.catalogue.profiles.note = None;
        let focus = self.catalogue.profiles.name.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    fn profile_close_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let page = &mut self.catalogue.profiles;
        page.adding = false;
        page.agent = None;
        (page.model, page.effort, page.mode, page.models) = (None, None, None, Vec::new());
        page.note = None;
        for field in self.catalogue.profiles.fields() {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// A button of the row of agents in the form: the agent that the profile starts. Another agent offers other models, levels and modes, so what was picked for the one before
    /// is not carried over, and the models that the new one listed are read for its menu.
    pub(in crate::settings_ui) fn profile_choose_agent(&mut self, key: &str, cx: &mut Context<Self>) {
        let card = vendors::by_key(key);
        let page = &mut self.catalogue.profiles;
        if page.agent != card {
            (page.model, page.effort, page.mode) = (None, None, None);
            page.models = card.map(|card| crate::small_jobs::listed(card.spec().key)).unwrap_or_default();
        }
        page.agent = card;
        page.note = None;
        cx.notify();
    }

    /// A press on an entry of a menu of the form: the word is kept for Add, and none (the agent's own default) takes it out.
    fn profile_pick(&mut self, part: menus::Part, value: Option<String>, cx: &mut Context<Self>) {
        let page = &mut self.catalogue.profiles;
        match part {
            menus::Part::Model => page.model = value,
            menus::Part::Effort => page.effort = value,
            _ => page.mode = value,
        }
        page.note = None;
        cx.notify();
    }

    /// Add: what was typed is checked, and a profile that is right is written to the config as a `[[profile]]` with the words that were given.
    pub(in crate::settings_ui) fn profile_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(why) = self.profile_problem(cx) {
            self.catalogue.profiles.note = Some(why);
            cx.notify();
            return;
        }
        let page = &self.catalogue.profiles;
        let text = |field: &Entity<Field>| said(field.read(cx).text());
        let Some(card) = page.agent else { return };
        let profile = ProfileConfig {
            name: text(&page.name).unwrap_or_default(),
            agent: card.spec().key.to_string(),
            model: page.model.clone(),
            effort: page.effort.clone(),
            mode: page.mode.clone(),
            when_to_use: text(&page.when),
        };
        self.profile_close_form(window, cx);
        self.config.profiles.push(profile.clone());
        self.pick(
            Pick::AddProfile {
                name: profile.name,
                agent: profile.agent,
                model: profile.model,
                effort: profile.effort,
                mode: profile.mode,
                when_to_use: profile.when_to_use,
            },
            cx,
        );
    }

    /// Remove takes the profile out of the file, and out of the `+` menu at once.
    /// Where it was the profile that a new Thread starts with, the file's name for it goes too, so that the line does not stay behind to name a profile that someone adds again
    /// later under the same name.
    pub(in crate::settings_ui) fn profile_remove(&mut self, name: &str, cx: &mut Context<Self>) {
        let was_default = self.default_profile_named().is_some_and(|profile| profile.name == name);
        self.config.profiles.retain(|profile| profile.name != name);
        self.pick(Pick::ForgetProfile(name.to_string()), cx);
        if was_default {
            self.config.default_profile = None;
            self.pick(Pick::DefaultProfile(String::new()), cx);
        }
        cx.notify();
    }

    /// Whether the keyboard is in a field of the form.
    pub(super) fn profile_has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.catalogue.profiles.adding && self.catalogue.profiles.fields().into_iter().any(|field| field.read(cx).focus.is_focused(window))
    }

    /// Escape in a field of the form empties it; with nothing in it, it is for the settings.
    pub(super) fn profile_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let typed = self.catalogue.profiles.fields().into_iter().find(|field| field.read(cx).focus.is_focused(window) && !field.read(cx).text().is_empty()).cloned();
        let Some(field) = typed else { return false };
        field.update(cx, |field, cx| field.clear(window, cx));
        self.catalogue.profiles.note = None;
        true
    }

    /// Tab goes to the next stop of the form, and Shift-Tab to the one before it: the name, the menus that the agent has (a menu's own Tab goes on from it as it does on every page),
    /// and the line that says when to use it.
    pub(in crate::settings_ui) fn profile_tab(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let page = &self.catalogue.profiles;
        let mut stops = vec![page.name.read(cx).focus.clone()];
        stops.extend(page.menus().iter().map(|menu| self.stop(profile_menu_name(menu.part), cx)));
        stops.push(page.when.read(cx).focus.clone());
        let at = stops.iter().position(|stop| stop.is_focused(window)).unwrap_or(0);
        let to = &stops[if back { (at + stops.len() - 1) % stops.len() } else { (at + 1) % stops.len() }];
        window.focus(to, cx);
    }

    /// Types into a field of the form: `name` or `when`; or says the word of a menu: `model`, `effort` or `mode` (the script step `settingscatalogue profile-name TEXT`). A word of a menu
    /// that its agent does not offer stays in the menu, lit, as on the page; an empty one is the agent's own default again.
    pub fn type_profile(&mut self, which: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let page = &mut self.catalogue.profiles;
        match which {
            "model" => page.model = said(text),
            "effort" => page.effort = said(text),
            "mode" => page.mode = said(text),
            _ => {
                let field = if which == "when" { &page.when } else { &page.name };
                field.update(cx, |field, cx| field.type_text(text, window, cx));
            }
        }
        page.note = None;
        cx.notify();
    }

    // ---- what is drawn ---------------------------------------------------------------------------

    /// The whole card: a head row with the one button that opens the form, a row for each profile (greyed where it cannot be started from), and the
    /// form while it is open.
    pub(super) fn profiles_card(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let page = &self.catalogue.profiles;
        let stacked = f32::from(crate::scale::viewport(window).width) < 480.0;
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(div().text_size(px(13.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(tr!(PROFILES)))
            .child(named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(tr!(PROFILES_ABOUT)), || "agents-profiles-about".to_string()));
        let add = named(
            widgets::button("agents-profile-add", tr!("Add a profile\u{2026}"), Kind::Secondary, theme)
                .disabled(page.adding)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.profile_open_form(window, cx))),
            || "agents-profile-add".to_string(),
        );
        let head = self.list_row().when(stacked, |row| row.flex_col().items_start()).child(words).child(add);
        let mut rows = vec![head];
        for profile in &self.config.profiles {
            rows.push(self.profile_row(profile, stacked, cx));
        }
        if !self.config.profiles.is_empty() {
            rows.push(self.default_profile_row(stacked, cx));
        }
        if page.adding {
            rows.push(self.profile_form(window, cx));
        }
        div().flex_none().child(named(self.list_card(rows), || "agents-profiles".to_string()))
    }

    /// One profile in one row: its name, what it starts, when to use it, and why it cannot be started from, where that is so.
    fn profile_row(&self, profile: &ProfileConfig, stacked: bool, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let slug = catalogue::slug(&profile.name);
        let standing = self.profile_standing(profile);
        let ink = if standing == Standing::Ready { theme.text } else { theme.text_dim };
        let one_line = || div().overflow_hidden().whitespace_nowrap().text_ellipsis();
        let mut words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(named(
                one_line().text_size(px(13.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(ink).child(SharedString::from(profile.name.clone())),
                {
                    let slug = slug.clone();
                    move || format!("agents-profile-name-{slug}")
                },
            ))
            .child(named(one_line().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(profile.summary())), {
                let slug = slug.clone();
                move || format!("agents-profile-agent-{slug}")
            }));
        if let Some(when) = &profile.when_to_use {
            words = words.child(named(one_line().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(when.clone())), {
                let slug = slug.clone();
                move || format!("agents-profile-when-{slug}")
            }));
        }
        if let Some(why) = self.profile_grey_words(profile, &standing) {
            words = words.child(named(one_line().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(why)), {
                let slug = slug.clone();
                move || format!("agents-profile-grey-{slug}")
            }));
        }
        let name = profile.name.clone();
        let remove = self.catalogue_button("agents-profile-remove", &slug, tr!("Remove"), Kind::Quiet, cx, move |this, _, _, cx| this.profile_remove(&name, cx));
        let row = self.list_row().when(stacked, |row| row.flex_col().items_start()).child(words).child(div().flex_none().child(remove));
        div().flex_none().child(named(row, move || format!("agents-profile-row-{slug}")))
    }

    /// The profile that the file names for a new Thread, as the card keeps it: none where the file names none, and none where no profile has the name (a new Thread
    /// is the agent used last then, and the row says so).
    pub(in crate::settings_ui) fn default_profile_named(&self) -> Option<&ProfileConfig> {
        self.config.default_profile.as_deref().and_then(|name| ProfileConfig::find(&self.config.profiles, name))
    }

    /// The last row of the card: which profile a new Thread starts with, in a word for each of them, the agent used last first. A press picks the profile by its name, and the
    /// first word picks none (an empty name takes the key out of the file).
    fn default_profile_row(&self, stacked: bool, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mut options: Vec<(SharedString, String)> = vec![(SharedString::from(tr!(LAST_USED)), String::new())];
        options.extend(self.config.profiles.iter().map(|profile| (SharedString::from(profile.name.clone()), profile.name.clone())));
        let current = self.default_profile_named().map(|profile| profile.name.clone()).unwrap_or_default();
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(div().text_size(px(13.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(tr!(STARTS_WITH)))
            .child(named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(tr!(STARTS_WITH_ABOUT)), || "agents-default-profile-about".to_string()));
        let control = self.choices("agents-default-profile", options, current, Pick::DefaultProfile, cx);
        let row = self.list_row().when(stacked, |row| row.flex_col().items_start()).child(words).child(control);
        div().flex_none().child(named(row, || "agents-default-profile-row".to_string()))
    }

    /// Why a profile is grey, in a line: no agent of that name, or the agent is not here and how to put it here.
    pub(in crate::settings_ui) fn profile_grey_words(&self, profile: &ProfileConfig, standing: &Standing) -> Option<String> {
        match standing {
            Standing::Ready => None,
            Standing::NoSuchAgent => Some(tr_f!("No agent is called {}: the agents are in the list above", profile.agent)),
            Standing::NotHere => {
                let card = profile.card()?;
                let command = self
                    .catalogue
                    .merged
                    .entries
                    .iter()
                    .find(|entry| vendors::by_name(&entry.name) == Some(card))
                    .and_then(|entry| entry.how_to_install.first())
                    .map(|hint| hint.command.clone());
                let name = card.spec().display_name;
                Some(match command {
                    Some(command) => tr_f!("{name} is not installed here. To install it: {command}", name = name, command = command),
                    None => tr_f!("{name} is not installed here. To install it", name = name),
                })
            }
        }
    }

    /// One menu of the form: its part's name and the menu that the page of the agent has for it, in a box that a script calls `agents-profile-model`, `agents-profile-effort` or
    /// `agents-profile-mode` (the chip is `select-` and that name, and each entry that name and its word). A press on the entry that is lit changes nothing.
    fn profile_menu(&self, menu: &menus::ProfileMenu, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let name = profile_menu_name(menu.part);
        let labels: Vec<SharedString> = menu.choices.iter().map(|choice| SharedString::from(choice.shown.clone())).collect();
        let values: Vec<Option<String>> = menu.choices.iter().map(|choice| choice.value.clone()).collect();
        let (part, lit) = (menu.part, menu.lit);
        let this = cx.entity();
        let on_pick = move |at: usize, _: &mut Window, cx: &mut gpui_kit::App| {
            if at == lit {
                return;
            }
            if let Some(value) = values.get(at).cloned() {
                this.update(cx, |this, cx| this.profile_pick(part, value, cx));
            }
        };
        let select = controls::select(name, labels, Some(lit), theme, on_pick).within(self.scroll.bounds()).stop(self.stop(name, cx));
        named(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .child(div().flex_none().text_size(px(12.0)).text_color(theme.text_faint).child(menu.part.caption()))
                .child(div().flex_none().child(select)),
            move || name.to_string(),
        )
        .into_any_element()
    }

    /// The form of a new profile: the row of the agents, the words, and Add and Cancel.
    fn profile_form(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let page = &self.catalogue.profiles;
        let ready = self.profile_problem(cx).is_none();
        let shown = self.profile_shown_problem();
        let chips = vendors::all().iter().map(|vendor| {
            let spec = vendor.spec();
            let key = spec.key;
            let chosen = page.agent == Some(*vendor);
            named(
                widgets::button(SharedString::from(format!("agents-profile-choose-{key}")), spec.display_name, if chosen { Kind::Primary } else { Kind::Secondary }, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.profile_choose_agent(key, cx))),
                move || format!("agents-profile-choose-{key}"),
            )
        }).collect::<Vec<_>>();
        let name = self.text_box("agents-profile-name", &page.name, false, window, cx).flex_none().w(px(FORM_NAME));
        let when = self.text_box("agents-profile-when", &page.when, false, window, cx).flex_1();
        // The model, the effort and the mode are the menus of the page of the agent (b2925): the ones that the agent has, in the places that the three boxes had.
        let (mut model, mut effort, mut mode) = (None, None, None);
        for menu in page.menus() {
            let shown = self.profile_menu(&menu, cx);
            match menu.part {
                menus::Part::Model => model = Some(shown),
                menus::Part::Effort => effort = Some(shown),
                _ => mode = Some(shown),
            }
        }
        div()
            .flex_none()
            .px(px(controls::MD))
            .py(px(controls::SM))
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(div().flex().flex_wrap().items_center().gap(px(6.0)).children(chips))
            .child(div().flex().flex_wrap().items_center().gap(px(8.0)).child(name).children(model))
            .child(div().flex().flex_wrap().items_center().gap(px(8.0)).children(effort).children(mode))
            .child(div().flex().items_center().gap(px(8.0)).child(when).child(named(
                widgets::button("agents-profile-save", tr!("Add"), if ready { Kind::Primary } else { Kind::Secondary }, theme)
                    .disabled(!ready)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.profile_submit(window, cx))),
                || "agents-profile-save".to_string(),
            )))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        named(
                            div().flex_1().min_w_0().min_h(px(NOTE_HEIGHT)).px(px(2.0)).text_size(px(12.0)).text_color(theme.danger).when_some(shown, |row, note| row.child(SharedString::from(note))),
                            || "agents-profile-note".to_string(),
                        ),
                    )
                    .child(named(
                        widgets::button("agents-profile-cancel", tr!("Cancel"), Kind::Quiet, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.profile_close_form(window, cx))),
                        || "agents-profile-cancel".to_string(),
                    )),
            )
    }

    /// What the card says, for the scripts and for the tests: the profiles in order, how each stands, and the form.
    pub(super) fn profiles_describe(&self, cx: &App) -> String {
        let page = &self.catalogue.profiles;
        let mut out = format!("  profiles: {}\n", self.config.profiles.len());
        for profile in &self.config.profiles {
            let stands = match self.profile_standing(profile) {
                Standing::Ready => "ready",
                Standing::NoSuchAgent => "no such agent",
                Standing::NotHere => "not here",
            };
            out.push_str(&format!(
                "  profile {}: {} [{stands}] when: {}\n",
                profile.name,
                profile.summary(),
                profile.when_to_use.as_deref().unwrap_or("-")
            ));
        }
        if !self.config.profiles.is_empty() {
            match self.default_profile_named() {
                Some(profile) => out.push_str(&format!("  default profile: {}\n", profile.name)),
                None => out.push_str("  default profile: none (the agent used last)\n"),
            }
        }
        if page.adding {
            let typed = |field: &Entity<Field>| field.read(cx).text().to_string();
            out.push_str(&format!(
                "  profile form: agent {}, name {:?}, model {:?}, effort {:?}, mode {:?}, when {:?}, {}\n",
                page.agent.map_or("none", |card| card.spec().key),
                typed(&page.name),
                page.model.as_deref().unwrap_or_default(),
                page.effort.as_deref().unwrap_or_default(),
                page.mode.as_deref().unwrap_or_default(),
                typed(&page.when),
                match self.profile_problem(cx) {
                    Some(why) => format!("not ready ({why})"),
                    None => "ready".to_string(),
                }
            ));
            if let Some(told) = &page.note {
                out.push_str(&format!("  profile form told: {told}\n"));
            }
        }
        out
    }
}
