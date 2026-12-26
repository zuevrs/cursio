//! The fold `More` of the page of one agent (`agent_page`): a few calm groups, in the same order on every agent (`How Cursio uses it`, `What it has`, `Allowed`, `Files`, `Program and models`), and
//! the one shape of their rows. A row is ONE name with its control at the right and at most one short line of words under it, drawn by the kit's row (`row_line`), so that every control of
//! the fold ends at one edge; a thing that only informs (where the file is, how many sessions) is a quiet value or a line of the words, a rare thing (a model id that is typed, the models that the
//! lists leave out) stands folded in a row of its own, two rows of one decision are one row (the `+` menu: whether the agent is in it, and where), and a row that the agent has nothing for is
//! not drawn. The groups are made by the files that know their facts (`cursio`, `has`, `allowed`, `texts`) and put together here.

use super::*;
use crate::agent_page::{Data, MOST_SESSIONS};
use crate::agent_sheet::FileState;
use crate::vendors::own_screen::ScreenSetting;

/// What a thing that only the agent's own screen sets is called in the line that says where it is.
fn screen_setting_name(setting: ScreenSetting) -> &'static str {
    match setting {
        ScreenSetting::Themes => tr!("themes"),
        ScreenSetting::KeyBindings => tr!("key bindings"),
        ScreenSetting::StatusLine => tr!("status line"),
        ScreenSetting::Privacy => tr!("privacy"),
        ScreenSetting::Servers => tr!("servers"),
    }
}

/// What the fold of the models is called, and what it says under its title.
const MODELS_TITLE: &str = tr_const!("Models");
const MODELS_ABOUT: &str = tr_const!("A model id of your own, and models to leave out of the lists");

impl SettingsView {
    /// One row of a group, in the kit's one shape: the name, the one short line of words under it where it has one, and the control at the right. More is no setting that a project may say for
    /// itself, so where `This project` is chosen it is drawn as it is (`Differs::May`, as a pointer is).
    pub(super) fn more_row(&self, title: &'static str, hint: Option<(SharedString, Hsla)>, control: impl IntoElement + 'static) -> Row {
        let row = match self.row_told(title, hint, "", control) {
            Item::Row(row) => row,
            // `row_told` makes a row and nothing else; the table of `panic_rules` allows no call here that panics, so were it ever another item a quiet row of the title stands in.
            _ => Row {
                title,
                detail: None,
                #[cfg(test)]
                words: "",
                control: div().into_any_element(),
                fit: RowFit::Line,
                flip: None,
                differs: project_scope::Differs::May,
                pointed: None,
                detail_name: None,
                words_least: None,
                #[cfg(test)]
                searched: true,
                tipped: false,
                calm: false,
                room: 0.0,
            },
        };
        // The words under a row of this fold are mostly what the row holds (names, counts, a path, a state), so they are drawn; `more_row_tipped` is for the row whose words only explain.
        Row { differs: project_scope::Differs::May, tipped: false, ..row }
    }

    /// A row of the fold whose words only say what it is for: they stand on the tip of its title and are not drawn under it.
    pub(super) fn more_row_tipped(&self, title: &'static str, hint: Option<(SharedString, Hsla)>, control: impl IntoElement + 'static) -> Row {
        Row { tipped: true, ..self.more_row(title, hint, control) }
    }

    /// The row as the line of its group, known to a script by `name`: the kit's row in a box that has the row's own size.
    pub(super) fn more_line(&self, name: impl Into<String>, row: Row) -> AnyElement {
        let name = name.into();
        named(div().w_full().flex_none().child(self.row_line(row, false)), move || name).into_any_element()
    }

    /// The words of a hint in the colour of the page's quiet words.
    pub(super) fn more_hint(&self, words: impl Into<SharedString>) -> Option<(SharedString, Hsla)> {
        Some((words.into(), self.theme.text_dim))
    }

    /// A value that only informs, at the right of a row: quiet, as the words under it are.
    pub(super) fn more_value(&self, name: impl Into<String>, text: impl Into<SharedString>) -> AnyElement {
        let name = name.into();
        named(div().flex_none().text_size(px(13.0)).text_color(self.theme.text_dim).child(text.into()), move || name).into_any_element()
    }

    /// A line of words in a group that belongs to no one row (what is not read yet, how Cursio reaches the agent): quiet, 12 on 17, at the edge where the words of the rows begin.
    pub(super) fn more_note(&self, name: impl Into<String>, words: impl Into<SharedString>) -> AnyElement {
        let name = name.into();
        named(
            div().w_full().flex_none().px(px(controls::MD)).py(px(controls::SM)).text_size(px(12.0)).line_height(px(17.0)).text_color(self.theme.text_dim).child(words.into()),
            move || name,
        )
        .into_any_element()
    }

    /// A row whose control is wide: the name, then the control (a field with its buttons, the chips of the models) in the whole width of the group, then the one line of words. It has the sides, the
    /// height and the title of a row of the kit, and the control stands at the same edges the controls of the rows end at.
    pub(super) fn more_stacked(&self, name: impl Into<String>, title: &'static str, control: impl IntoElement, hint: Option<(SharedString, Hsla)>) -> AnyElement {
        let theme = self.theme;
        let name = name.into();
        let title_name = format!("settings-row-{}", probe::slug(crate::i18n::source(title), || "row".to_string()));
        named(
            div()
                .w_full()
                .flex_none()
                .px(px(controls::MD))
                .py(px(crate::scale::row_pad(crate::scale::Row::Setting)))
                .flex()
                .flex_col()
                .gap(px(controls::SM))
                .child(named(
                    div().text_size(px(controls::SETTING_TITLE)).line_height(px(TITLE_LINE)).font_weight(crate::theme::medium()).text_color(theme.text).child(title),
                    move || title_name,
                ))
                .child(control)
                .children(hint.map(|(words, ink)| div().text_size(px(12.0)).line_height(px(DETAIL_LINE)).text_color(ink).child(words))),
            move || name,
        )
        .into_any_element()
    }

    /// A group of the fold: its name as the small label that every group of the settings has, and its rows under it, one under the other; a script knows it as `agent-page-frame-KEY`. A group
    /// that has no row is not drawn: it is listed by its name and its words and takes no room (`Item::Within`), so that a search finds the frame by the table that the page for every agent gives
    /// it and goes to the page of the agent that has it.
    pub(super) fn more_group(&self, key: &'static str, (label, _words): (&'static str, &'static str), lines: Vec<AnyElement>) -> Item {
        let label = tr!(label);
        if lines.is_empty() {
            return Item::Within { title: label, #[cfg(test)] detail: String::new(), #[cfg(test)] words: _words };
        }
        let name = format!("agent-page-frame-{key}");
        let body = div().w_full().flex().flex_col().child(rhythm::group_label(label, "", &self.theme)).child(div().w_full().flex().flex_col().children(lines));
        Item::Block { label, #[cfg(test)] words: _words, body: named(body, move || name).into_any_element() }
    }

    /// The groups of the fold of an agent whose files were read, in the order that is the same on every agent. `has_model` says that the agent has a Model row (omp has not), so that the typed
    /// id and the models of its lists are behind the fold of the models.
    pub(super) fn agent_more_items(&self, row: &Listed<'_>, data: &Data, has_model: bool, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        vec![
            self.more_group("tools", FRAME_TOOLS, self.more_cursio_rows(row, data, cx)),
            self.more_group("has", FRAME_HAS, self.more_has_rows(data, cx)),
            self.more_group("allowed", FRAME_ALLOWED, self.more_allowed_rows(data, cx)),
            self.more_group("files", FRAME_FILES, self.more_files_rows(data, cx)),
            self.more_group("program", FRAME_PROGRAM, self.more_program_rows(row, Some((data, has_model)), window, cx)),
        ]
    }

    /// The groups of the fold before the agent's files were read: nothing is drawn, and a search is told the frames as it is when they are.
    pub(super) fn agent_more_unread() -> Vec<Item> {
        [FRAME_TOOLS, FRAME_HAS, FRAME_ALLOWED, FRAME_FILES, FRAME_PROGRAM].into_iter().map(|(label, _words)| Item::Within { title: tr!(label), #[cfg(test)] detail: String::new(), #[cfg(test)] words: _words }).collect()
    }

    /// The group `Files`: the agent's own settings file, with the button that opens it, the keys of it that a press changes (`key_rows`: Cursor Agent's and pi's own), and the sessions that the project
    /// has with the agent. None of it for an agent that has neither a file that Cursio knows nor sessions that it can read.
    fn more_files_rows(&self, data: &Data, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let mut lines: Vec<AnyElement> = Vec::new();
        if let Some(file) = &data.file {
            let (words, ink) = match &file.state {
                FileState::Found { .. } => (file.label.clone(), theme.text_dim),
                FileState::Missing => (tr_f!("{place} is not there yet", place = file.label), theme.text_faint),
                FileState::Unreadable(why) => (format!("{} \u{b7} {why}", file.label), theme.warn),
            };
            // The file is opened as text, in the editor the Mac has for it, where it is there to be opened: for the keys that no row writes, and to mend one that cannot be read.
            let open = data.facts.as_ref().is_some_and(|facts| facts.can_open_file()).then(|| {
                let path = file.path.clone();
                named(
                    widgets::button("agent-page-open-file", tr!("Open file"), Kind::Secondary, theme)
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, _| crate::files::open(&path, crate::files::Open::Text))),
                    || "agent-page-open-file".to_string(),
                )
            });
            let row = self.more_row(tr!("Settings file"), Some((SharedString::from(words), ink)), div().flex_none().children(open));
            lines.push(self.more_line("agent-page-file", Row { detail_name: Some("agent-page-file-says"), ..row }));
        }
        // The keys of that file that a press changes (Cursor Agent's and pi's own), each with the switch or the select of the page.
        lines.extend(self.agent_page_key_lines(data, cx));
        lines.extend(self.more_sessions_row(data));
        lines
    }

    /// What the project has of the agent's sessions: how many and how long ago the newest was written to, and where the agent keeps them. None for an agent whose sessions Cursio can only ask it
    /// for: it keeps none in files that are read, and a count here would be a guess. It only reads: nothing here takes a session away.
    fn more_sessions_row(&self, data: &Data) -> Option<AnyElement> {
        let earlier = &data.earlier;
        let place = earlier.lives_in.as_deref()?;
        let value = (earlier.count > 0).then(|| crate::diff::at_least(earlier.count.min(MOST_SESSIONS), earlier.count >= MOST_SESSIONS));
        let newest = match earlier.newest {
            Some(secs) if earlier.count > 0 => tr_f!("The newest was {when}", when = crate::elapsed::ago(secs)),
            _ => tr!("None yet").to_string(),
        };
        let words = format!("{place} \u{b7} {newest}");
        let control = value.map_or_else(|| div().into_any_element(), |value| self.more_value("agent-page-sessions-value", value));
        let row = self.more_row(tr!("Sessions in this project"), self.more_hint(words), control);
        Some(self.more_line("agent-page-sessions", Row { detail_name: Some("agent-page-sessions-says"), ..row }))
    }

    /// The group `Program and models`: the program that starts the agent and its flags, its homepage and the command that runs it, and, folded, the model id that is typed and the models that the
    /// lists leave out. For an agent that is not here (`agent_page_foot`) it is the program and the homepage and command alone: the models are what the agent listed, and it listed none.
    pub(super) fn more_program_rows(&self, row: &Listed<'_>, read: Option<(&Data, bool)>, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut lines: Vec<AnyElement> = Vec::new();
        match read {
            // An agent that is here: the line that starts it is what few people touch, so it stands behind a fold of its own, open where a line is saved.
            Some(_) => {
                let stock = self.default_program(row.agent);
                let stand = self.run_stand(row.entry, self.agent_page_known(row).stand());
                if !setup::setup(stand, row.entry.kind == crate::catalogue::Kind::Acp, !stock,
                    stock && self.catalogue_incompatible(&row.entry.id), false).program {
                    lines.extend(self.more_program_fold(row, window, cx));
                }
            }
            // An agent that is not here: the field is how a person tells a program that is off the PATH, so it stays in sight.
            None => lines.push(self.agent_page_program_line(row, window, cx)),
        }
        // An agent that is here has this row in the part `Usage and limits` of its card (`plan_part`); one that is not here has no plan part, and keeps it here.
        if read.is_none() {
            lines.extend(self.more_usage_row(row, cx));
        }
        lines.push(self.more_command_row(row, cx));
        if self.catalogue.command {
            lines.extend(self.more_command_block(row));
        }
        if let Some((data, true)) = read {
            lines.extend(self.more_models_fold(data, window, cx));
        }
        // The last line of the page: what the window has no row for, and where it is. An agent that is not here has no screen to open.
        if read.is_some() {
            lines.extend(self.more_screen_line(row));
        }
        lines
    }

    /// The line that says, once, which things of the agent are set on its own screen and in no row of Settings (its themes, key bindings, status line, privacy, and its servers where only the
    /// screen has the word that manages them), and that `Show Terminal` opens that screen. The things are the card's (`OwnScreen::settings`): an agent whose card names none has no line.
    fn more_screen_line(&self, row: &Listed<'_>) -> Option<AnyElement> {
        let card = row.agent.spec();
        let set = card.own_screen.settings(card.screen_only);
        if set.is_empty() {
            return None;
        }
        let things = set.into_iter().map(screen_setting_name).collect::<Vec<_>>().join(", ");
        let words = tr_f!("Set on {name}\u{2019}s own screen ({show} opens it): {things}", name = row.agent.title(), show = tr!("Show Terminal"), things = things);
        Some(self.more_note("agent-page-own-screen", words))
    }

    /// The row `Usage` of an agent that is here and whose plan nothing here reads: its own screen says what it used (`limits::own_usage`), so the row names the word and has the door that starts the agent where that
    /// screen is. None for an agent that has no such word, one that is asked for its plan (its card is on the page of usage and limits) and one that is not here.
    pub(super) fn more_usage_row(&self, row: &Listed<'_>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let own = crate::limits::own_usage::of(row.agent.id())?;
        let typed = format!("/{}", own.first());
        let door = self.own_screen_door(own.vendor.spec(), &typed, "agent-page-usage-look".to_string(), tr_f!("Look with {word}", word = typed), Kind::Secondary, cx);
        let hint = self.more_hint(tr_f!("Not read here: its own screen says it ({commands})", commands = own.typed()));
        let row = Row { detail_name: Some("agent-page-usage-says"), ..self.more_row(tr!("Usage"), hint, door) };
        Some(self.more_line("agent-page-usage", row))
    }

    /// The row `Program and flags` of an agent that is here, a fold of its own: it says what starts the agent and opens the field for a line of the person's own. It is open where a line is saved
    /// (`agent_more_shows_what_is_set`). Named `settings-advanced-agent-program` as every fold is.
    fn more_program_fold(&self, row: &Listed<'_>, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let open = self.expanded_advanced.contains(ADVANCED_AGENT_PROGRAM);
        let toggle: Flip = Rc::new(cx.listener(move |this, _: &ClickEvent, window, cx| this.toggle_advanced(ADVANCED_AGENT_PROGRAM, window, cx)));
        let chevron = glyph(if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON, theme.text_dim);
        let fold = Row { flip: Some(toggle), detail_name: Some("agent-page-program-says"), ..self.more_row(tr!("Program and flags"), self.agent_page_program_hint(row), chevron) };
        let mut lines = vec![self.more_line("settings-advanced-agent-program", fold)];
        if open {
            lines.push(self.agent_page_program_open(row, window, cx));
        }
        lines
    }

    /// The row of the homepage and the command: two quiet buttons at its right. The homepage's address is the tip of its button; `Show the command` opens what runs the agent in a quiet block under
    /// the row, with where it is from and what it needs. The line about the agents on other computers is the same for each of them and is behind the fold of the Connections tab, once (`agent_page_computers_line`).
    fn more_command_row(&self, row: &Listed<'_>, cx: &mut Context<Self>) -> AnyElement {
        let (theme, entry) = (self.theme, row.entry);
        let mut buttons: Vec<AnyElement> = Vec::new();
        if !entry.homepage.is_empty() {
            let url = entry.homepage.clone();
            let mut button = widgets::button("agent-page-homepage", tr!("Open homepage"), Kind::Secondary, theme).on_click({
                let url = url.clone();
                cx.listener(move |_, _: &ClickEvent, _, cx| cx.open_url(&url))
            });
            // The address is where the button goes, said where it is pressed and not in a line of the page.
            button.interactivity().tooltip(widgets::tip_of(url, None, theme));
            buttons.push(named(button, || "agent-page-homepage".to_string()).into_any_element());
        }
        let open = self.catalogue.command;
        buttons.push(
            named(
                widgets::button("agent-page-command", if open { tr!("Hide the command") } else { tr!("Show the command") }, Kind::Secondary, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.catalogue_toggle_command(cx))),
                || "agent-page-command".to_string(),
            )
            .into_any_element(),
        );
        let control = div().flex().items_center().gap(px(controls::SM)).children(buttons);
        self.more_line("agent-page-foot", self.more_row(tr!("Homepage and command"), None, control))
    }

    /// What runs the agent, in a quiet block under the row of the command: the command itself, what the card says of it, what it needs to be installed and what the program calls itself.
    fn more_command_block(&self, row: &Listed<'_>) -> Option<AnyElement> {
        let (theme, entry) = (self.theme, row.entry);
        let who = self.catalogue.checked.get(&entry.id).and_then(|checked| checked.who.clone());
        let mut lines: Vec<AnyElement> = vec![self.catalogue_command(entry).into_any_element()];
        if !entry.notes.is_empty() {
            lines.push(self.card_line("agent-page-command-notes".to_string(), entry.notes.clone(), theme.text_dim, card::Fit::Wraps));
        }
        if entry.needs != entry.command.first().cloned().unwrap_or_default() {
            lines.push(self.card_line("agent-page-command-needs".to_string(), tr_f!("It needs {what} to be installed", what = entry.needs), theme.text_dim, card::Fit::Wraps));
        }
        if let Some(who) = who {
            lines.push(self.card_line("agent-page-command-who".to_string(), tr_f!("It calls itself {who}", who = who), theme.text_dim, card::Fit::Wraps));
        }
        Some(div().w_full().flex_none().px(px(controls::MD)).pb(px(controls::SM)).child(self.card_block("agent-page-command-body".to_string(), lines)).into_any_element())
    }

    /// The row `Models`, a fold of its own inside More: it opens the field for a model id that the agent's list does not have and the models that the lists show, which are what few people touch. It
    /// is open where a model is left out of the lists (`agent_more_shows_what_is_set`). Named `settings-advanced-agent-models` as every fold is.
    fn more_models_fold(&self, data: &Data, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let open = self.expanded_advanced.contains(ADVANCED_AGENT_MODELS);
        let toggle: Flip = Rc::new(cx.listener(move |this, _: &ClickEvent, window, cx| this.toggle_advanced(ADVANCED_AGENT_MODELS, window, cx)));
        let chevron = glyph(if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON, theme.text_dim);
        let row = self.more_row_tipped(tr!(MODELS_TITLE), self.more_hint(tr!(MODELS_ABOUT)), chevron);
        let mut lines = vec![self.more_line("settings-advanced-agent-models", Row { flip: Some(toggle), ..row })];
        if open {
            lines.extend(self.agent_page_model_rows(data, window, cx));
        }
        lines
    }
}
