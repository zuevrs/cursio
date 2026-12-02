//! The words that the page of one agent takes from the keyboard, and the lines of the models that go with them. Under the Model row of the frame `How it starts` stand two lines: `Model id`, a
//! field for a model that the agent's list does not have (what is typed is written as the `model` of the person's own table for the agent, `[agent_start.KEY]`, which a Thread of the agent
//! starts with; a Thread says so, and ends, where the agent does not offer it), and `Models in the list`, a chip for each model that the agent listed, which leaves the model out of the lists
//! of models or puts it back (`[model_hidden]`, `Pick::ModelHidden`). One field stands on the page for the agent that is picked, and is emptied when another is picked and by what it writes.

use super::*;
use crate::config::StartWord;
use crate::config_edit::Pick;

/// The most models whose chip the line `Models in the list` draws: an agent that lists hundreds is not put in a row, and what the file leaves out of the rest stays as it is.
const MOST_CHIPS: usize = 60;

/// The fields of the page of an agent.
pub(in crate::settings_ui) struct AgentTexts {
    /// The id of a model that the list of the agent does not have.
    pub(in crate::settings_ui) model: Entity<Field>,
    /// The program of the agent and its flags, as they are typed (`[agent_program]`).
    pub(in crate::settings_ui) program: Entity<Field>,
    /// What the two placeholders say now, as what they were made of: the agent, the model that it listed and the line of its card (`agent_page::examples`). They are made again only when one of them changes.
    shown: Option<(VendorId, Option<String>, Option<&'static str>)>,
}

impl AgentTexts {
    pub(in crate::settings_ui) fn new(theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> AgentTexts {
        // Until an agent is picked and read, the fields say what they want and give no example: an example is the picked agent's own (`agent_examples_prepare`).
        let model = cx.new(|cx| Field::new(tr!("A model id, as the agent spells it"), theme, 13.0, window, cx));
        let program = cx.new(|cx| Field::new(tr!("A program and its flags"), theme, 13.0, window, cx));
        AgentTexts { model, program, shown: None }
    }

    pub(in crate::settings_ui) fn fields(&self) -> [&Entity<Field>; 2] {
        [&self.model, &self.program]
    }
}

impl SettingsView {
    /// The agent whose page is drawn: the one that was picked, and the first of the list while none was.
    fn agent_page_vendor(&self) -> Option<VendorId> {
        let lines = self.agent_page_lines();
        let at = self.agent_page_at(&lines)?;
        Some(lines[at].agent.id())
    }

    /// The two placeholders are the picked agent's own examples, the way the page of an agent says nothing of another's: a model that the agent itself listed and the line that its card starts it with
    /// (`agent_page::examples`); where there is none the field says what it wants and gives no `like`. Asked before the window is drawn, as the other pages' `prepare`s are, for a placeholder
    /// is set with the window and the models come with the read of the agent's files, which is made out of the way.
    pub(in crate::settings_ui) fn agent_examples_prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.agent_page_shown(false) {
            return;
        }
        let Some(vendor) = self.agent_page_vendor() else { return };
        let model = self.agent_page_data(welcome::Agent::from(vendor)).and_then(|data| crate::agent_page::examples::model_example(&data.models)).map(str::to_string);
        let program = crate::agent_page::examples::program_example(vendor.spec());
        let wanted = (vendor, model, program);
        if self.catalogue.texts.shown.as_ref() == Some(&wanted) {
            return;
        }
        let model_words = match &wanted.1 {
            Some(id) => tr_f!("A model id, like {id}", id = id),
            None => tr!("A model id, as the agent spells it").to_string(),
        };
        let program_words = match wanted.2 {
            Some(line) => tr_f!("A program and its flags, like {line}", line = line),
            None => tr!("A program and its flags").to_string(),
        };
        self.catalogue.texts.model.update(cx, |field, cx| field.set_placeholder(model_words, window, cx));
        self.catalogue.texts.program.update(cx, |field, cx| field.set_placeholder(program_words, window, cx));
        self.catalogue.texts.shown = Some(wanted);
    }

    /// The fields of the page are emptied: what was typed for one agent is no word for the next.
    pub(super) fn clear_agent_texts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for field in self.catalogue.texts.fields() {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
    }

    /// Whether the keyboard is in a field of the page of an agent.
    pub(in crate::settings_ui) fn agent_texts_has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.catalogue.texts.fields().into_iter().any(|field| field.read(cx).focus.is_focused(window))
    }

    /// Return in a field of the page of an agent writes it.
    pub(in crate::settings_ui) fn agent_texts_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.catalogue.texts.model.read(cx).focus.is_focused(window) {
            self.use_agent_model_id(window, cx);
        } else if self.catalogue.texts.program.read(cx).focus.is_focused(window) {
            self.use_agent_program(window, cx);
        }
    }

    /// Escape in a field of the page of an agent empties it, and in an empty one it takes the keyboard out of the field: the settings stay.
    pub(in crate::settings_ui) fn agent_texts_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(field) = self.catalogue.texts.fields().into_iter().find(|field| field.read(cx).focus.is_focused(window)).cloned() else { return false };
        if field.read(cx).text().is_empty() {
            window.focus(&self.focus, cx);
        } else {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
        true
    }

    /// Types into a field of the page of an agent, in place of what was there: `model` or `program`.
    pub(in crate::settings_ui) fn type_agent_text(&mut self, which: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let field = match which {
            "model" => self.catalogue.texts.model.clone(),
            "program" => self.catalogue.texts.program.clone(),
            _ => return,
        };
        field.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(text, window, cx);
        });
    }

    /// What was typed is the model that a new Thread of the agent starts with: it is written as the `model` of its table, the field is emptied, and nothing typed takes the word out, so that
    /// the agent chooses its model again.
    pub(super) fn use_agent_model_id(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vendor) = self.agent_page_vendor() else { return };
        let typed = self.catalogue.texts.model.read(cx).text().trim().to_string();
        self.catalogue.texts.model.update(cx, |field, cx| field.clear(window, cx));
        window.focus(&self.focus, cx);
        if typed.is_empty() {
            return;
        }
        self.pick(Pick::AgentStart(vendor.spec().key, StartWord::Model, Some(typed)), cx);
    }

    /// The lines that stand under the Model row: the id typed for a model that the list does not have, and the models that the lists show.
    pub(super) fn agent_page_model_lines(&self, data: &Data, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut lines = vec![self.agent_page_model_id_line(data, window, cx)];
        lines.extend(self.agent_page_model_shown_line(data, cx));
        lines
    }

    /// What a line that has a field is made of: its title over the field with its buttons, and one quiet line under them.
    pub(in crate::settings_ui) fn agent_page_field_column(&self, title: &'static str, field: Stateful<Div>, buttons: Vec<AnyElement>, says: String) -> Div {
        let theme = self.theme;
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(div().text_size(px(13.0)).text_color(theme.text).child(title))
            .child(div().flex().items_center().gap(px(controls::SM)).child(field.flex_1().min_w(px(120.0))).child(div().flex_none().flex().items_center().gap(px(controls::SM)).children(buttons)))
            .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(says)))
    }

    /// A line of the frame that has a field: the same, with the sides and the height that a line of a frame has.
    fn agent_page_field_line(&self, name: &'static str, title: &'static str, field: Stateful<Div>, buttons: Vec<AnyElement>, says: String) -> AnyElement {
        named(
            div().flex_none().px(px(controls::MD)).py(px(crate::scale::row_pad(crate::scale::Row::Listed))).child(self.agent_page_field_column(title, field, buttons, says)),
            move || name.to_string(),
        )
        .into_any_element()
    }

    /// The line `Model id`: a field, `Use`, and what a Thread of the agent starts with now.
    fn agent_page_model_id_line(&self, data: &Data, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let saved = self.config.agent_start_of(data.vendor).and_then(|start| start.model.clone());
        let field = self.text_box("agent-page-model-id-field", &self.catalogue.texts.model, false, window, cx);
        let button = named(
            widgets::button("agent-page-model-id-use", tr!("Use"), Kind::Secondary, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.use_agent_model_id(window, cx))),
            || "agent-page-model-id-use".to_string(),
        )
        .into_any_element();
        let says = match saved {
            Some(id) => tr_f!("A new Thread starts with {id}. A Thread says so, and ends, if the agent does not offer it.", id = id),
            None => tr!("For a model that the list does not have: its id as the agent spells it.").to_string(),
        };
        self.agent_page_field_line("agent-page-model-id", tr!("Model id"), field, vec![button], says)
    }

    /// The line `Models in the list`: a chip for each model that the agent listed, lit while the model is in the lists of models; a press leaves it out or puts it back. `Show all` puts them all back.
    /// None where the agent listed none and nothing is left out.
    fn agent_page_model_shown_line(&self, data: &Data, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let key = data.vendor.spec().key;
        let hidden = self.config.hidden_of(key);
        if data.models.is_empty() && hidden.is_empty() {
            return None;
        }
        let chips: Vec<AnyElement> = data
            .models
            .iter()
            .take(MOST_CHIPS)
            .map(|(value, _)| {
                let shown = !hidden.contains(value);
                let id = format!("agent-page-model-shown-{}", probe::slug(value, || "model".to_string()));
                let next: Vec<String> = if shown { hidden.iter().cloned().chain(std::iter::once(value.clone())).collect() } else { hidden.iter().filter(|held| *held != value).cloned().collect() };
                let pick = Pick::ModelHidden(key, next);
                // As high as a hit is (the chip of the library is 26), so that a press on it is as easy as on any button of the page.
                let chip = widgets::chip(SharedString::from(id.clone()), crate::small_jobs::chip_words(key, value), shown, theme)
                    .h(px(controls::HIT))
                    .min_w(px(controls::HIT))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick.clone(), cx)));
                named(chip, move || id).into_any_element()
            })
            .collect();
        let all = (!hidden.is_empty()).then(|| {
            named(
                widgets::button("agent-page-model-shown-all", tr!("Show all"), Kind::Quiet, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(Pick::ModelHidden(key, Vec::new()), cx))),
                || "agent-page-model-shown-all".to_string(),
            )
            .into_any_element()
        });
        let left_out = data.models.iter().filter(|(value, _)| hidden.contains(value)).count();
        let says = tr_f!("{shown} of {count} models are in the lists. The model in use always is.", shown = data.models.len() - left_out, count = data.models.len());
        Some(
            named(
                div()
                    .flex_none()
                    .px(px(controls::MD))
                    .py(px(crate::scale::row_pad(crate::scale::Row::Listed)))
                    .flex()
                    .flex_col()
                    .gap(px(controls::SM))
                    .child(div().text_size(px(13.0)).text_color(theme.text).child(tr!("Models in the list")))
                    .child(div().flex().flex_wrap().gap(px(6.0)).children(chips))
                    .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(says)))
                    .children(all),
                || "agent-page-model-shown-line".to_string(),
            )
            .into_any_element(),
        )
    }

    /// What was typed is the line that starts the agent: it is written to `[agent_program]`, the field is emptied, and nothing typed writes nothing (`Reset` takes the line out).
    pub(super) fn use_agent_program(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vendor) = self.agent_page_vendor() else { return };
        let typed = self.catalogue.texts.program.read(cx).text().trim().to_string();
        self.catalogue.texts.program.update(cx, |field, cx| field.clear(window, cx));
        window.focus(&self.focus, cx);
        if typed.is_empty() {
            return;
        }
        self.pick(Pick::AgentProgram(vendor.spec().key, Some(typed)), cx);
    }

    /// The line `Program and flags` at the foot of the page of an agent: a field, `Use`, `Reset` where a line is saved, and what starts the agent. It stands on the page of an agent that is not
    /// here too, which is the agent that it is for: a program that is off the `PATH` is told here, and the agent is here when the program is.
    pub(super) fn agent_page_program_line(&self, row: &Listed<'_>, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let key = row.agent.spec().key;
        let saved = self.config.program_of(key).map(str::to_string);
        let field = self.text_box("agent-page-program-field", &self.catalogue.texts.program, false, window, cx);
        let mut buttons = vec![
            named(
                widgets::button("agent-page-program-use", tr!("Use"), Kind::Secondary, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.use_agent_program(window, cx))),
                || "agent-page-program-use".to_string(),
            )
            .into_any_element(),
        ];
        if saved.is_some() {
            buttons.push(
                named(
                    widgets::button("agent-page-program-reset", tr!("Reset"), Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(Pick::AgentProgram(key, None), cx))),
                    || "agent-page-program-reset".to_string(),
                )
                .into_any_element(),
            );
        }
        let says = Self::agent_page_program_says(row.entry, saved.as_deref());
        named(self.agent_page_field_column(tr!("Program and flags"), field, buttons, says), || "agent-page-program".to_string()).into_any_element()
    }

    /// What starts the agent, said under the field: the line that is saved, why a line that is saved is not used, or the line that the agent starts with while none is.
    fn agent_page_program_says(entry: &crate::catalogue::Entry, saved: Option<&str>) -> String {
        match saved.map(|line| crate::catalogue::program_words(line).map(|_| line)) {
            Some(Ok(line)) => tr_f!("Cursio starts {line} for it, in place of its own program.", line = line),
            Some(Err(why)) => tr_f!("Not used: {why}. Cursio starts its own program.", why = why),
            None => tr_f!("Without a line here Cursio starts {line}.", line = crate::catalogue::shown_line(&entry.command)),
        }
    }

    /// What the line says, for a script and a test: none, used with the line, or refused with why.
    pub(super) fn agent_page_program_describe(&self, row: &Listed<'_>) -> String {
        match self.config.program_of(row.agent.spec().key) {
            None => "    program line: none\n".to_string(),
            Some(line) => match crate::catalogue::program_words(line) {
                Ok(words) => format!("    program line: used | {} | {}\n", words[0], line),
                Err(why) => format!("    program line: refused | {why}\n"),
            },
        }
    }

    /// What the two lines say, for a script and a test: the models that the lists show of those that the agent listed, and the id that a Thread starts with.
    pub(super) fn agent_page_texts_describe(&self, data: &Data) -> String {
        let hidden = self.config.hidden_of(data.vendor.spec().key);
        let left_out = data.models.iter().filter(|(value, _)| hidden.contains(value)).count();
        let saved = self.config.agent_start_of(data.vendor).and_then(|start| start.model.as_deref()).unwrap_or("none");
        // The examples of the two fields as they were made (`agent_examples_prepare`): data and not words, for a test of whose they are.
        let (model, program) = self.catalogue.texts.shown.as_ref().filter(|(vendor, ..)| *vendor == data.vendor).map_or(("none", "none"), |(_, model, program)| (model.as_deref().unwrap_or("none"), program.unwrap_or("none")));
        format!("    start models shown: {} of {}\n    start model id: {saved}\n    examples: model {model} | program {program}\n", data.models.len() - left_out, data.models.len())
    }
}
