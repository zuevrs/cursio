//! The list of Customize: a thing to a row, with its name, where it is kept and what it says of itself, and at its end the agents that read it as marks (or, with one agent picked, how that agent
//! has it, in words). A row that is wrong says so before anything else on its line. The press on a row opens the thing beside the list (`detail.rs`); the rows are stops of the Tab key and of the
//! arrows, and what a reader is told of a row is its name, where it is kept, what it says and which agents have it.

use super::facts::{self, Fault, Line};
use super::*;

/// How tall a row is at least: a name and a line under it, with the room of a list row over and under them.
const ROW_H: f32 = 52.0;
/// The most marks that a row draws; the agents past them are a number.
const MARKS_MOST: usize = 6;
/// The mark of an agent on a row.
const ROW_MARK: f32 = 18.0;

impl SettingsView {
    /// How an agent stands with a skill or a server of the library, by the last time they were read: none where the thing is not the library's or the agent is not one that it gives to.
    pub(super) fn customize_library_has(&self, row: &Thing<'_>, agent: VendorId) -> Option<Has> {
        // The library says what it has of a name for every row that carries it: its own copy, and what an agent made itself with the name (the only row of it in a list narrowed to that agent).
        if !matches!(row.source, Source::Library | Source::Own) {
            return None;
        }
        let kind = match row.kind {
            Sort::Skills => store::Kind::Skill,
            Sort::Servers => store::Kind::Server,
            _ => return None,
        };
        Who::try_from(agent).ok().and_then(|who| self.library_state_of(kind, &row.name, who))
    }

    /// The rows with what is wrong first: the conflicts that the library's own check found, then the files that could not be read, then the rest in the order they came. A name that is in two places is one row
    /// (`customize::Customize::rows_where`) and is not wrong for that, so it stays where it was.
    pub(super) fn customize_faults_first<'a>(&self, mut rows: Vec<Thing<'a>>, here: &[VendorId]) -> Vec<Thing<'a>> {
        let rank = |row: &Thing<'a>| match facts::fault_of(&self.customize_lines(row, here), row) {
            Some(Fault::Conflict) => 0u8,
            Some(Fault::Broken) => 1,
            None => 2,
        };
        rows.sort_by_cached_key(rank);
        rows
    }

    /// What the library found at an agent's where the agent has a thing of the name of a row that is not the library's, in the library's words: none where it found nothing wrong.
    pub(super) fn customize_conflict_why(&self, row: &Thing<'_>, agent: VendorId) -> Option<String> {
        match self.customize_library_has(row, agent)? {
            Has::Different(why) => Some(why),
            _ => None,
        }
    }

    /// The line of every agent that is here with one thing.
    pub(super) fn customize_lines(&self, row: &Thing<'_>, here: &[VendorId]) -> Vec<(VendorId, Line)> {
        here.iter().map(|&agent| (agent, facts::line_of(row, agent, self.customize_library_has(row, agent).as_ref()))).collect()
    }

    /// What a row is called to a reader: its name, where it is kept and what it says of itself, and with more than one agent here, which of them have it (the marks at the end of the sighted row).
    fn customize_spoken(&self, row: &Thing<'_>, here: &[VendorId], fault: Option<Fault>) -> String {
        let mut parts = vec![row.name.clone(), self.customize_from(row), row.about.clone()];
        parts.extend(fault.map(|fault| fault_words(fault).to_string()));
        if here.len() > 1 && self.customize.filter.is_none() && !row.agents.is_empty() {
            let names: Vec<&str> = row.agents.iter().map(|agent| agent.spec().display_name).collect();
            parts.push(tr_f!("for {agents}", agents = join_names(&names)));
        }
        parts.retain(|part| !part.trim().is_empty());
        parts.join(", ")
    }

    /// Where a thing is kept, as a person says it.
    pub(super) fn customize_from(&self, row: &Thing<'_>) -> String {
        match row.source {
            Source::Cursio => return "Cursio".to_string(),
            Source::Plugin => return tr!("Plugin").to_string(),
            Source::Library | Source::Own => {}
        }
        let words: Vec<String> = row
            .scopes
            .iter()
            .map(|scope| match scope {
                Scope::Project => self.customize_project_words(),
                other => scope_word(*other).to_string(),
            })
            .collect();
        words.join(", ")
    }

    /// The words of a row: its name, and under it where it is kept and what it says of itself. A thing that is wrong has the word for it first, in the colour of a warning.
    fn customize_words(&self, row: &Thing<'_>, fault: Option<Fault>) -> Div {
        let theme = self.theme;
        let from = self.customize_from(row);
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(controls::SETTING_TITLE))
                    .font_weight(crate::theme::medium())
                    .text_color(theme.text)
                    .child(SharedString::from(row.name.clone())),
            )
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .children(fault.map(|fault| div().flex_none().text_color(theme.warn).child(fault_words(fault))))
                    .child(div().flex_none().text_color(theme.text_faint).child(SharedString::from(from)))
                    .when(!row.about.is_empty(), |line| line.child(div().min_w_0().truncate().text_color(theme.text_dim).child(SharedString::from(row.about.clone())))),
            )
    }

    /// The one word that a row says of how the agent that is picked has it (or the only agent here): the fault of its own file first, then how it stands.
    fn customize_stand_word(&self, row: &Thing<'_>, agent: VendorId, line: &Line) -> String {
        let who = |from: &Option<VendorId>| match from {
            Some(owner) => tr_f!("reads {agent}'s folder", agent = owner.spec().display_name),
            None => tr!("reads a shared folder").to_string(),
        };
        let words = match line {
            Line::Linked | Line::Cursios { has: true, .. } => tr!("linked by Cursio").to_string(),
            Line::ReadsLibrary(from) | Line::Reads(from) => who(from),
            Line::Own => tr!("its own file").to_string(),
            Line::NotGiven => tr!("not given").to_string(),
            Line::Conflict => tr!("has its own").to_string(),
            Line::HasNoKind | Line::NotRead | Line::Cursios { has: false, .. } | Line::Lacks => String::new(),
        };
        match facts::broken_of(row, agent) {
            Some(_) => tr!("broken").to_string(),
            None => words,
        }
    }

    /// The agents that read a row, as marks: the first few of them, and how many more. A mark says whose it is where the pointer rests on it. `id` is the name of the row's stop.
    fn customize_marks(&self, row: &Thing<'_>, id: &str) -> Div {
        let theme = self.theme;
        let more = row.agents.len().saturating_sub(MARKS_MOST);
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(4.0))
            .children(row.agents.iter().take(MARKS_MOST).map(|agent| {
                let card = agent.spec();
                div().id(SharedString::from(format!("{id}-mark-{}", card.key))).tooltip(widgets::tip(card.display_name, None, None, theme)).child(mark(card, ROW_MARK, theme))
            }))
            .children((more > 0).then(|| div().ml(px(2.0)).text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(format!("+{more}")))))
    }

    /// One row: the words, and at the right the agents that have it (with one agent picked, how that agent has it, and the link to that agent's own screen where it manages the kind).
    /// A press on it opens the thing beside the list, and a second press puts it away. `id` is the name of its stop, one that no other row of the list has (`customize_row_ids`).
    #[allow(clippy::too_many_arguments)]
    fn customize_row(
        &self,
        row: &Thing<'_>,
        id: &str,
        here: &[VendorId],
        list: Option<(Rc<Vec<String>>, bool)>,
        reading: bool,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let sort = row.kind;
        let open = self.customize.open.as_ref().is_some_and(|(open_sort, name)| *open_sort == sort && *name == row.name);
        let name = row.name.clone();
        let lines = self.customize_lines(row, here);
        let fault = facts::fault_of(&lines, row);
        // The marks say which agents have it: with ONE agent, or with the list already narrowed to one, they would say nothing, and the row says how that agent has it instead.
        let cross = here.len() > 1 && self.customize.filter.is_none() && !row.agents.is_empty();
        let ours = matches!(row.source, Source::Cursio | Source::Library);
        let only = self.customize.filter.or_else(|| (here.len() == 1).then(|| here[0]));
        let quiet: Option<String> = if row.agents.is_empty() {
            Some((if ours { tr!("not given yet") } else { tr!("no agent reads it") }).to_string())
        } else if cross {
            None
        } else {
            only.and_then(|agent| lines.iter().find(|(each, _)| *each == agent).map(|(_, line)| self.customize_stand_word(row, agent, line))).filter(|word| !word.is_empty())
        };
        // With ONE agent picked (or one on the computer) the room goes to the link that the agent's own screen is for: `Manage with /mcp` starts the agent where it manages this kind,
        // so that a person who wants to turn one of its servers off does not open the row first.
        let manage = only.filter(|_| !open).and_then(|agent| manage_word(agent, sort, &row.source, row.agents.contains(&agent)).map(|word| self.customize_manage(agent.spec(), word, id, cx)));
        // A server that one agent alone has, and that the agent's file can switch, ends in its switch.
        let flip = (!open).then(|| self.customize_row_switch(row, id, cx)).flatten();
        let muted = flip.is_some() && row.entries.iter().all(|entry| entry.switch.state() == Some(false));
        let marks = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .children(manage)
            .children(cross.then(|| self.customize_marks(row, id)))
            .children(quiet.filter(|_| !cross).map(|word| div().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(word))))
            .children(flip)
            .children(narrow.then(|| glyph(assets::CHEVRON_RIGHT, controls::ICON_SMALL, theme.text_faint)));
        let press = div()
            .id(SharedString::from(id.to_string()))
            .w_full()
            .min_h(px(ROW_H))
            .px(px(controls::MD))
            .py(px(8.0))
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .cursor_pointer()
            .lit(&theme, Lit::Row)
            .when(muted, |line| line.opacity(0.62))
            // The row that is open is filled as far in as the pointer's own fill goes (`Lit::Row`'s room), under its words.
            .when(open, |line| {
                line.child(div().absolute().top(px(controls::XS)).bottom(px(controls::XS)).left(px(controls::XS)).right(px(controls::XS)).shaped(Form::Control).bg(crate::design::selected(&theme, Tone::Card)))
            })
            .child(self.customize_words(row, fault))
            .child(marks)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                let now = (sort, name.clone());
                this.customize.open = if this.customize.open.as_ref() == Some(&now) { None } else { Some(now) };
                this.library_let_go(cx);
                this.customize.menu = false;
                this.customize.agent_menu = None;
                this.customize.detail_scroll.set_offset(point(px(0.0), px(0.0)));
                cx.notify();
            }));
        // The press is a stop of the Tab key and of the arrows (`row_stop_in`), so that a hand that stays on the keyboard can open a row; to a reader it is a button that says what the row is.
        let press = self.row_stop_in(press, id, list, cx);
        let press = named(press, {
            let id = id.to_string();
            move || id
        });
        if reading { reader::pressed(press, self.customize_spoken(row, here, fault), open) } else { press.into_any_element() }
    }

    /// The rows of the kind, and under them the quiet words of what Cursio does not read, and where the kind is explained: one list that scrolls by itself.
    pub(super) fn customize_list(&self, list: &Customize, rows: &[Thing<'_>], here: &[VendorId], narrow: bool, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let sort = self.customize.sort;
        let reading = self.stops.reading.get();
        // A list that has rows has nothing to say of being empty: what a reader was waiting to be told is let go.
        self.customize.quiet.settle(None, crate::widgets::now());
        let shown: Vec<&Thing<'_>> = rows.iter().take(MOST_ROWS).collect();
        // The rows are stops of the Tab key and the arrows, Home and End walk them; the one that the keyboard was last on is where the Tab key stops.
        let ids: Rc<Vec<String>> = Rc::new(customize_row_ids(shown.iter().map(|row| (row.kind, row.name.as_str()))));
        if let Some(on) = ids.iter().position(|id| self.stop(id, cx).is_focused(window)) {
            self.customize.cursor.set(on);
        }
        let current = self.customize.cursor.get().min(shown.len().saturating_sub(1));
        let mut drawn: Vec<AnyElement> = Vec::new();
        for (ix, row) in shown.iter().enumerate() {
            let line = self.customize_row(row, &ids[ix], here, Some((ids.clone(), ix == current)), reading, narrow, cx);
            drawn.push(if reading { reader::item(line, ("customize-item", ix), ix, shown.len()) } else { line });
        }
        let cut = (rows.len() > MOST_ROWS).then(|| tr_f!("Showing the first {MOST_ROWS} of {}. Search to narrow them.", rows.len(), MOST_ROWS = MOST_ROWS));
        let notes: Vec<String> = list
            .notes
            .iter()
            .filter(|note| note.kind == sort && self.customize.filter.is_none_or(|agent| note.agent == Some(agent)))
            .map(|note| note.text.clone())
            .collect();
        let quiet = |text: String| div().px(px(controls::MD)).pt(px(controls::XS)).pb(px(controls::SM)).text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(text));
        let words = div()
            .w_full()
            .flex()
            .flex_col()
            .children(drawn)
            .children(cut.map(quiet))
            .children(notes.into_iter().map(quiet))
            .children(self.customize_unread(list, sort).map(quiet));
        // To a reader the rows, and the words under them, are one list that the kind names.
        if reading { div().w_full().child(reader::list(words.into_any_element(), "customize-list", things(sort))) } else { words }
    }

    /// The words about agents whose files of this kind Cursio does not read yet: said under the list, so that a list that is short for want of
    /// reading is not taken for the whole.
    pub(super) fn customize_unread(&self, list: &Customize, sort: Sort) -> Option<String> {
        let names: Vec<&str> = list
            .here
            .iter()
            .filter(|agent| self.customize.filter.is_none_or(|only| only == **agent))
            .map(|agent| agent.spec())
            .filter(|card| card.customize.cell(sort).standing() == Standing::DoesNotRead)
            .map(|card| card.display_name)
            .collect();
        (!names.is_empty()).then(|| tr_f!("Cursio does not read the {} of {} yet.", things(sort), join_names(&names)))
    }

    /// The words under the list: what the kind is, the one rule of what Cursio writes, and where these files are when the tab is on another computer.
    pub(super) fn customize_foot(&self, sort: Sort, has_rows: bool, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        // Cursio's own plugins are not an agent's: they have a page of their own in the settings, and the Plugins tab says where.
        let plugins = (sort == Sort::Plugins)
            .then(|| self.customize_action("customize-plugins-link", tr!("Cursio's own plugins are in Settings"), cx, |this, window, cx| this.customize_go(Go::Plugins, window, cx)));
        let computer = self.customize.computer.as_ref().map(|name| tr_f!("These are {}'s files, not {name}'s.", crate::this_computer::in_a_sentence(), name = name));
        div()
            .w_full()
            .px(px(controls::MD))
            .py(px(controls::SM))
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .children(plugins)
            // What the kind is, where it lives and who made it: said once for a list that has rows (an empty list says it in its own block).
            .children(kind_line(sort).filter(|_| has_rows).map(|line| named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_faint).child(line), || "customize-kind-line".to_string())))
            .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_faint).child(tr!(FOOT)))
            .children(computer.map(|line| named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_faint).child(SharedString::from(line)), || "customize-computer".to_string())))
    }
}

/// What a thing that is wrong is called, in the one word that a row has room for.
pub(super) fn fault_words(fault: Fault) -> &'static str {
    match fault {
        Fault::Broken => tr!("broken"),
        Fault::Conflict => tr!("conflict"),
    }
}

/// Which agents a fault is in, as much as a row has room for: the first by name and how many more there are, so that a thing that two agents
/// each keep apart from the library is not told as one agent's.
pub(super) fn fault_who(agents: &[VendorId]) -> Option<SharedString> {
    let (first, rest) = agents.split_first()?;
    Some(if rest.is_empty() { SharedString::from(first.spec().chip_label) } else { format!("{} +{}", first.spec().chip_label, rest.len()).into() })
}
