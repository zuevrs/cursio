//! The rows Model, Effort and Mode in the frame `How it starts` of the page of one agent (`agent_page`). What each row offers, which entry stands and where its value comes from is
//! `crate::agent_page::starts`, with no window in it; this file draws the rows and writes a press. A row whose word is GIVEN to the agent when a Thread starts goes into the
//! person's own table (`Pick::AgentStart`, `config::AgentStart`) and no file of the agent is touched; a row that is one of the four keys of Codex's own file that Cursio ever writes
//! goes through the one writer of the settings sheet (`agent_sheet::write`), with the same Undo, and says what it did. The press that writes the file is the one place where the page
//! touches a file on the window's thread, as the sheet of a Thread does: one small file, once, by the person's hand.
//!
//! omp has no start rows: its settings are its own sheet, which opens over a Thread of omp, and the page has a door to it in their place.

use super::*;
use crate::agent_page::starts as model;
use crate::agent_sheet::Held;
use crate::agent_sheet::rules::RuleList;
use crate::agent_sheet::write::{self, Put, Was};
use crate::config_edit::Pick;
use std::path::PathBuf;

/// What the last press on a key of the agent's own file did, which the row says under itself.
#[derive(Clone, Debug)]
pub(super) enum Said {
    /// The file says it now. The value is what the file held before, which Undo writes back.
    Wrote(Was),
    /// Rules that presses of `Remove` took out of the lists of the file and that no `Undo` put back yet, the last one last (never none). A press of `Undo` puts back the last, where it stood,
    /// so that a second `Remove` does not take the way back of the first.
    Took(Vec<write::Gone>),
    /// The rule was not in the list any more (the agent or the person took it out since the page read the file): nothing was written.
    Absent,
    /// Undo put it back.
    PutBack,
    /// Nothing was written, and the sentence says why.
    Refused(String),
}

/// The name under which what the last press on a rule did is held: the rules of an agent have one line for it, as a key has, and a press on `Undo` finds it by this.
pub(super) const RULES_SAID: &str = "rules";

/// What a press writes at a key of the agent's own file: one word of a menu, or the side of a switch. A press on the entry `Default` writes nothing and takes the key out (`None`, not a value).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Written {
    Word(String),
    Flag(bool),
}

impl SettingsView {
    /// The lines of the frame `How it starts` that are the rows of what a start is given, with the one sentence of where a pick goes; for omp, the door to its own sheet. The second is whether the agent
    /// has a Model row, which the fold of the models in More is for (a typed id, and which models the lists show: not rows that start a Thread, `more_models_fold`).
    pub(super) fn agent_page_start_lines(&self, row: &Listed<'_>, data: &Data, cx: &mut Context<Self>) -> (Vec<AnyElement>, bool) {
        if data.vendor == VendorId::Omp {
            #[cfg(test)]
            self.catalogue.agent_page.rows_own.set(self.catalogue.agent_page.rows_own.get() + 1);
            return (vec![self.agent_page_omp_door(row, cx)], false);
        }
        let theme = self.theme;
        let rows = model::rows(&self.agent_page_start_inputs(data));
        #[cfg(test)]
        self.catalogue.agent_page.rows_own.set(self.catalogue.agent_page.rows_own.get() + rows.len());
        let mut lines: Vec<AnyElement> = Vec::new();
        let mut has_model = false;
        // A file that cannot be read is one fault: the first row that reads it tells it, and the rows below keep their menus, where the same words under each of them said it again.
        let mut fault_told = false;
        for shown in &rows {
            lines.push(self.agent_page_start_row(data, shown, !fault_told, cx));
            fault_told |= shown.controls.iter().any(|control| matches!(control.source, model::Source::Unreadable(..)));
            has_model |= matches!(shown.part, model::Part::Model);
        }
        let mut notes: Vec<(&'static str, String)> = model::note(data.vendor, &rows).map(|words| ("agent-page-starts-note", words)).into_iter().collect();
        // Opened from a Thread of this agent, the page says what a Thread does with a change: the one that runs keeps what it began with (the `This Thread uses` lines are what that is). The
        // note above has the same sentence for a model that is given at the start, and the page does not say it twice; an agent with no row has no change to say it of.
        let kept = tr!("A Thread that runs keeps what it began with.");
        if !rows.is_empty() && self.agent_page_from_thread_of(data.vendor) && !notes.iter().any(|(_, words)| words.contains(kept)) {
            notes.push(("agent-page-starts-kept", kept.to_string()));
        }
        for (probe, words) in notes {
            lines.push(
                named(
                    div().flex_none().px(px(controls::MD)).py(px(controls::SM)).text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_faint).child(SharedString::from(words)),
                    move || probe.to_string(),
                )
                .into_any_element(),
            );
        }
        (lines, has_model)
    }

    /// What the rows are made of: what the agent's file says at the keys of its card, what it listed of its models and what the person's table says.
    fn agent_page_start_inputs<'a>(&'a self, data: &'a Data) -> model::Inputs<'a> {
        let facts = data.facts.as_ref();
        model::Inputs {
            card: data.vendor,
            file: facts.map_or(&[][..], |facts| facts.settings.as_slice()),
            label: data.file.as_ref().map(|file| file.label.as_str()),
            can_write: facts.is_some_and(|facts| facts.can_change()),
            unreadable: data.file.as_ref().and_then(|file| match &file.state {
                FileState::Unreadable(why) => Some(why.as_str()),
                _ => None,
            }),
            table: self.config.agent_start_of(data.vendor),
            models: &data.models,
        }
    }

    /// One row: its title at the left and its menu (two where Codex's Mode is its approval and its sandbox) at the right, and under them, in the width of the row, where the value
    /// comes from, what an open Thread uses, and what the last press did. `tell_fault` is whether this row is the one that tells a file that cannot be read: no row above it has.
    fn agent_page_start_row(&self, data: &Data, row: &model::Row, tell_fault: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let (vendor, title) = (data.vendor, data.vendor.spec().display_name);
        let two = row.controls.len() > 1;
        let menus: Vec<AnyElement> = row.controls.iter().map(|control| self.agent_page_menu(vendor, control, two, cx)).collect();
        let mut says: Vec<AnyElement> = Vec::new();
        let mut fault_here = tell_fault;
        // Where a value comes from is told for a value that is not the agent's own default (the menu says `Default` and the line would say the same again), and a fault of the file is told once on the page.
        let mut told: Vec<(&model::Control, String, bool)> = Vec::new();
        for control in &row.controls {
            let unreadable = matches!(control.source, model::Source::Unreadable(..));
            let tell = if unreadable { std::mem::take(&mut fault_here) } else { !matches!(control.source, model::Source::OwnDefault) };
            if tell {
                told.push((control, control.source.words(title), unreadable));
            }
        }
        // Two menus of one row that have the same to say (both keys are in the one file) say it once; with different words each line says which menu it is for.
        let once = told.len() > 1 && told.iter().all(|(_, words, unreadable)| !*unreadable && *words == told[0].1);
        for (at, (control, words, unreadable)) in told.iter().enumerate() {
            if once && at > 0 {
                break;
            }
            let words = if two && !once && !*unreadable { format!("{}: {words}", control.part.caption()) } else { words.clone() };
            let ink = if *unreadable { theme.warn } else { theme.text_dim };
            says.push(self.agent_page_start_says(format!("agent-page-{}-says", control.part.slug()), words, ink));
        }
        for control in &row.controls {
            if let Some(hint) = &control.hint {
                says.push(self.agent_page_start_says(format!("agent-page-{}-hint", control.part.slug()), hint.clone(), theme.text_faint));
            }
        }
        if let Some(uses) = self.agent_page_thread_says(data, row) {
            says.push(self.agent_page_start_says(format!("agent-page-{}-thread", row.part.slug()), uses, theme.text_dim));
        }
        for control in &row.controls {
            let model::Writes::File(id) = control.writes else { continue };
            let Some((_, said)) = self.catalogue.agent_page.said.iter().find(|(held, _)| *held == id) else { continue };
            match said {
                Said::Wrote(_) => says.push(self.agent_page_start_done(vendor, id, tr!("Applies to the next Thread"), true, cx)),
                Said::PutBack => says.push(self.agent_page_start_done(vendor, id, tr!("Put back. Applies to the next Thread"), false, cx)),
                Said::Refused(words) => says.push(self.agent_page_start_says(format!("agent-page-{id}-refused"), words.clone(), theme.warn)),
                // A rule is not a key of a row: what a press on one did is said under the rules (`agent_page_rules_said`).
                Said::Took(_) | Said::Absent => {}
            }
        }
        named(
            div()
                .flex_none()
                .px(px(controls::MD))
                .py(px(crate::scale::row_pad(crate::scale::Row::Listed)))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(controls::MD))
                        .child(div().flex_1().min_w_0().pt(px(5.0)).text_size(px(13.0)).text_color(theme.text).child(row.part.caption()))
                        .child(div().flex_none().flex().flex_col().items_end().gap(px(controls::XS)).children(menus)),
                )
                .children(says),
            {
                let name = format!("agent-page-{}-row", row.part.slug());
                move || name
            },
        )
        .into_any_element()
    }

    /// A quiet line of words under a row.
    pub(super) fn agent_page_start_says(&self, name: String, words: String, ink: Hsla) -> AnyElement {
        named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(ink).child(SharedString::from(words)), move || name).into_any_element()
    }

    /// What was done to a key of the agent's own file, with the Undo of it where there is one to be had.
    pub(super) fn agent_page_start_done(&self, vendor: VendorId, id: &'static str, words: impl Into<SharedString>, undo: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let words: SharedString = words.into();
        // The names are made of words and hyphens, as every name of the page is (`hide_thinking` is `hide-thinking`).
        let id_name = id.replace('_', "-");
        let button = undo.then(|| {
            let name = format!("agent-page-{id_name}-undo");
            named(
                widgets::button(SharedString::from(name.clone()), tr!("Undo"), Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.agent_page_undo(vendor, id, cx))),
                move || name,
            )
        });
        let name = format!("agent-page-{id_name}-done");
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(controls::MD))
            .child(named(div().min_w_0().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(words), move || name))
            .children(button)
            .into_any_element()
    }

    /// The menu of one control: a chip with the value that stands and a list that opens under it. A key of the agent's own file that cannot be written now (its file is unreadable,
    /// or its folder is not there) is the value, said, and no menu.
    fn agent_page_menu(&self, vendor: VendorId, control: &model::Control, two: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let name: &'static str = match control.part {
            model::Part::Model => "agent-page-model",
            model::Part::Effort => "agent-page-effort",
            model::Part::Mode => "agent-page-mode",
            model::Part::Approval => "agent-page-approval",
            model::Part::Sandbox => "agent-page-sandbox",
        };
        let chip = if control.editable {
            let labels: Vec<SharedString> = control.choices.iter().map(|choice| SharedString::from(choice.shown.clone())).collect();
            let values: Vec<Option<String>> = control.choices.iter().map(|choice| choice.value.clone()).collect();
            let (writes, lit) = (control.writes, control.lit);
            let this = cx.entity();
            // A press on the entry that is lit changes nothing.
            let on_pick = move |at: usize, _: &mut Window, cx: &mut gpui_kit::App| {
                if Some(at) == lit {
                    return;
                }
                if let Some(value) = values.get(at).cloned() {
                    this.update(cx, |this, cx| this.agent_page_start_pick(vendor, writes, value, cx));
                }
            };
            controls::select(name, labels, control.lit, theme, on_pick).empty(SharedString::from(control.stands.clone())).within(self.scroll.bounds()).stop(self.stop(name, cx)).into_any_element()
        } else {
            named(div().flex_none().text_size(px(13.0)).text_color(theme.text_dim).child(SharedString::from(control.chip().to_string())), move || format!("{name}-value")).into_any_element()
        };
        if !two {
            return div().flex_none().child(chip).into_any_element();
        }
        div().flex_none().flex().items_center().gap(px(controls::SM)).child(div().text_size(px(12.0)).text_color(theme.text_faint).child(control.part.caption())).child(chip).into_any_element()
    }

    /// Whether the settings were opened from a Thread of this agent: the Thread's chips are told to the page (`agent_page_thread`) and they are of this agent's.
    pub(super) fn agent_page_from_thread_of(&self, vendor: VendorId) -> bool {
        self.catalogue.agent_page.thread.as_ref().is_some_and(|(held, _)| *held == vendor)
    }

    /// What an open Thread uses for the keys of this row, in the agent's own words, where the settings were opened from a Thread of this agent (`Facts::thread_uses`): said once,
    /// whether the row has one menu or two, and only where it is other than what the menu shows.
    fn agent_page_thread_says(&self, data: &Data, row: &model::Row) -> Option<String> {
        let (vendor, options) = self.catalogue.agent_page.thread.as_ref()?;
        if *vendor != data.vendor {
            return None;
        }
        let uses = data.facts.as_ref()?.thread_uses(options);
        let mut names: Vec<String> = Vec::new();
        // The line is for a Thread that keeps something other than the menu shows: where the menu already says the same word, the line is left out.
        let mut other = false;
        for control in &row.controls {
            let model::Writes::File(id) = control.writes else { continue };
            if let Some((_, name)) = uses.iter().find(|(held, _)| *held == id) {
                other |= !name.eq_ignore_ascii_case(control.chip());
                if !names.contains(name) {
                    names.push(name.clone());
                }
            }
        }
        (other && !names.is_empty()).then(|| tr_f!("This Thread uses {name}", name = names.join(" \u{b7} ")))
    }

    /// A press on an entry of a menu. Where the row writes decides what happens: a word for the start goes into the person's table (the window writes the file of Cursio's own
    /// settings), a key of the agent's own file is written here, by the one writer of the sheet.
    pub(super) fn agent_page_start_pick(&mut self, vendor: VendorId, writes: model::Writes, value: Option<String>, cx: &mut Context<Self>) {
        match writes {
            model::Writes::Table(word) => {
                let held = self.config.agent_start_of(vendor).and_then(|start| start.word(word));
                if held == value {
                    return;
                }
                self.pick(Pick::AgentStart(vendor.spec().key, word, value), cx);
            }
            model::Writes::File(id) => self.agent_page_write(vendor, id, value.map(Written::Word), cx),
        }
    }

    /// A press on the switch of a key of the agent's own file: the side that the switch was put on is written.
    pub(super) fn agent_page_flip_key(&mut self, vendor: VendorId, id: &'static str, on: bool, cx: &mut Context<Self>) {
        self.agent_page_write(vendor, id, Some(Written::Flag(on)), cx);
    }

    /// The file of the agent, the path of its key `id` and what the file holds there, as read for the page: none where the page may not write now.
    fn agent_page_target(&self, vendor: VendorId, id: &str) -> Option<(PathBuf, &'static [&'static str], Held)> {
        let facts = self.catalogue.agent_page.read.as_ref().filter(|(read, _)| *read == vendor).and_then(|(_, data)| data.facts.as_ref())?;
        if !facts.can_change() {
            return None;
        }
        let file = facts.file.as_ref()?.path.clone();
        let setting = facts.settings.iter().find(|setting| setting.key.id == id)?;
        let path = *setting.key.paths.first()?;
        Some((file, path, setting.held))
    }

    /// Writes one key of the agent's own file: the word or the side of the switch, or (none) the key taken out so that the agent is on its own default again.
    fn agent_page_write(&mut self, vendor: VendorId, id: &'static str, value: Option<Written>, cx: &mut Context<Self>) {
        let Some((file, path, held)) = self.agent_page_target(vendor, id) else { return };
        let same = match (&value, held) {
            (None, Held::Unset) => true,
            (Some(Written::Word(word)), Held::Word(held)) => word == held,
            (Some(Written::Flag(on)), Held::Flag(held)) => *on == held,
            _ => false,
        };
        if same {
            return;
        }
        let put = value.as_ref().map(|value| match value {
            Written::Word(word) => Put::Word(word),
            Written::Flag(on) => Put::Flag(*on),
        });
        let done = match put {
            Some(put) => write::set(vendor, &file, path, put),
            None => write::unset(vendor, &file, path),
        };
        self.agent_page_done(vendor, id, done.map(|done| done.changed.then_some(Said::Wrote(done.was))), cx);
    }

    /// A press on Undo: the key is put back as it was spelled before the press, or the rule that a press took out is put back in its list, where it stood.
    fn agent_page_undo(&mut self, vendor: VendorId, id: &'static str, cx: &mut Context<Self>) {
        match self.catalogue.agent_page.said.iter().find(|(held, _)| *held == id).cloned() {
            Some((_, Said::Wrote(was))) => {
                let Some((file, path, _)) = self.agent_page_target(vendor, id) else { return };
                let done = write::put_back(vendor, &file, path, &was);
                self.agent_page_done(vendor, id, done.map(|_| Some(Said::PutBack)), cx);
            }
            Some((_, Said::Took(mut taken))) => {
                let (Some(gone), Some(file)) = (taken.pop(), self.agent_page_file_found(vendor)) else { return };
                let done = write::put_back_rule(vendor, &file, &gone);
                // What is still out stays to be put back, one press for each, the last first: the line says `Undo` until none is left.
                let said = if taken.is_empty() { Said::PutBack } else { Said::Took(taken) };
                self.agent_page_done(vendor, id, done.map(|_| Some(said)), cx);
            }
            _ => {}
        }
    }

    /// The settings file of the agent as the page read it, where it was there and read: none where there is none to take a rule out of or to put one back in.
    fn agent_page_file_found(&self, vendor: VendorId) -> Option<PathBuf> {
        let (_, data) = self.catalogue.agent_page.read.as_ref().filter(|(read, _)| *read == vendor)?;
        data.file.as_ref().filter(|file| matches!(file.state, FileState::Found { .. })).map(|file| file.path.clone())
    }

    /// A press on `Remove` at a rule: THAT rule leaves THAT list of the agent's own file, found by what it says and not by the place it had when the page read the file (the agent writes the
    /// file too), by the one writer of the sheet; the file is read again and the page says what it holds now. Nothing else of the file is touched.
    pub(super) fn agent_page_forget_rule(&mut self, vendor: VendorId, list: RuleList, text: String, cx: &mut Context<Self>) {
        let Some(file) = self.agent_page_file_found(vendor) else { return };
        // What earlier presses took out stays to be put back: this one adds to it.
        let mut taken = match self.catalogue.agent_page.said.iter().find(|(held, _)| *held == RULES_SAID) {
            Some((_, Said::Took(taken))) => taken.clone(),
            _ => Vec::new(),
        };
        let done = write::forget_rule(vendor, &file, list, &text);
        let said = done.map(|gone| {
            Some(if gone.changed {
                taken.push(gone);
                Said::Took(taken)
            } else {
                Said::Absent
            })
        });
        self.agent_page_done(vendor, RULES_SAID, said, cx);
    }

    /// What the last press on a rule did, under the rules: the sentence, with `Undo` where a rule can be put back.
    pub(super) fn agent_page_rules_said(&self, vendor: VendorId, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let (_, said) = self.catalogue.agent_page.said.iter().find(|(held, _)| *held == RULES_SAID)?;
        Some(match said {
            Said::Took(taken) if taken.len() > 1 => {
                self.agent_page_start_done(vendor, RULES_SAID, tr_f!("Removed: {count}. Undo puts the last one back", count = taken.len()), true, cx)
            }
            Said::Took(_) => self.agent_page_start_done(vendor, RULES_SAID, tr!("Removed. Applies to the next Thread"), true, cx),
            Said::PutBack => self.agent_page_start_done(vendor, RULES_SAID, tr!("Put back. Applies to the next Thread"), false, cx),
            Said::Absent => self.agent_page_start_says("agent-page-rules-absent".to_string(), tr!("That rule was not in the file any more. Nothing was changed.").to_string(), theme.text_dim),
            Said::Refused(words) => self.agent_page_start_says("agent-page-rules-refused".to_string(), words.clone(), theme.warn),
            Said::Wrote(_) => return None,
        })
    }

    /// What a write came to: the file is read again, so that the rows say what it holds now and never what was asked for, and the row says what happened.
    fn agent_page_done(&mut self, vendor: VendorId, id: &'static str, outcome: Result<Option<Said>, write::Refusal>, cx: &mut Context<Self>) {
        let said = match outcome {
            Ok(said) => said,
            Err(refusal) => Some(Said::Refused(refusal.words(vendor.spec().display_name))),
        };
        let source = self.agent_page_source();
        if let Some((_, data)) = self.catalogue.agent_page.read.as_mut().filter(|read| read.0 == vendor) {
            data.read_file_again(&source);
        }
        let held = &mut self.catalogue.agent_page.said;
        held.retain(|(held, _)| *held != id);
        held.extend(said.map(|said| (id, said)));
        cx.notify();
    }

    /// The Thread that Settings was opened from, where there is one: its agent and the chips it holds, so that the rows of that agent say what the Thread uses. The page that opens with Agents is
    /// the one for every agent whichever Thread is in front: the agent's own page is what a door of a Thread asks for (`show_agent`). What a Thread that runs holds is what it began with, so this is
    /// taken when the window opens and when a door of a Thread asks for the page of its agent (`Shell::open_agent_settings`), and a door that is pressed over a screen of an agent (no Thread)
    /// takes it away.
    pub fn agent_page_thread(&mut self, thread: Option<(VendorId, Vec<crate::chat::Setting>)>, cx: &mut Context<Self>) {
        self.catalogue.agent_page.thread = thread;
        cx.notify();
    }

    /// The line of omp: where its settings are, and the door to them. The door asks the window for omp's own sheet over the Thread of omp in front, and gives the line that a new Thread of
    /// omp starts with for where none is.
    fn agent_page_omp_door(&self, row: &Listed<'_>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let line = row.entry.start_line_with_starts(&self.config);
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
                        .child(div().text_size(px(13.0)).text_color(theme.text).child(tr!("Settings")))
                        .child(named(
                            div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(tr!("omp keeps its settings in its own sheet, over a Thread of omp.")),
                            || "agent-page-omp-says".to_string(),
                        )),
                )
                .child(div().flex_none().child(named(
                    widgets::button("agent-page-omp-settings", tr!("Open omp\u{2019}s settings"), Kind::Secondary, theme)
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenAgentSheet(VendorId::Omp, line.clone())))),
                    || "agent-page-omp-settings".to_string(),
                ))),
            || "agent-page-omp".to_string(),
        )
        .into_any_element()
    }

    /// The rows of the frame for a script and a test: for each menu its words, where its value comes from, which entries it has and where a press writes.
    pub(super) fn agent_page_start_describe(&self, data: &Data) -> String {
        if data.vendor == VendorId::Omp {
            return "    start: none (omp has its own sheet)\n".to_string();
        }
        let title = data.vendor.spec().display_name;
        let rows = model::rows(&self.agent_page_start_inputs(data));
        let mut out = String::new();
        for row in &rows {
            for control in &row.controls {
                // Where a press writes, as two plain words (`table model`, `file approval`): the Cursio table of the agent or a key of its own file.
                let (kind, names) = match control.writes {
                    model::Writes::Table(word) => ("table", word.key()),
                    model::Writes::File(id) => ("file", id),
                };
                let choices: Vec<&str> = control.choices.iter().map(|choice| choice.shown.as_str()).collect();
                let editable = if control.editable { "menu" } else { "said" };
                out.push_str(&format!("    start {}: {} | {} | {kind} {names} | {} | {}\n", control.part.slug(), control.chip(), control.source.words(title), editable, choices.join(", ")));
            }
        }
        if rows.iter().any(|row| matches!(row.part, model::Part::Model)) {
            out.push_str(&self.agent_page_texts_describe(data));
        }
        if let Some(words) = model::note(data.vendor, &rows) {
            out.push_str(&format!("    start note: {words}\n"));
        }
        out
    }
}
