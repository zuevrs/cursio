//! mock (design10_agent_settings_sheet; never merged): the window side of the settings sheet of the agents other than omp. It is a layer
//! over the Thread as omp's sheet is (`omp_settings::sheet`), but it has no tabs and no search: an agent's files are small, so the sheet
//! is one calm page: the file, what a new Thread starts with, the MCP servers, the rules that are read. `CURSIO_MOCK_SHEET=a` draws it
//! as words and two buttons; `=b` draws the settings that the agent's file takes as controls that write it back (`agent_sheet`).

use crate::agent_sheet::{self as facts, Choice, Facts, FileState, Kind, RuleState, Setting, Way};
use crate::assets;
use crate::chat_ui::ChatView;
use crate::controls::{self, FieldState};
use crate::design::{Surface as _, Tone};
use crate::field::{Field, FieldEvent};
use crate::probe::{forget_named, named};
use crate::scale::{self, px};
use crate::theme::Theme;
use crate::vendors::VendorId;
use crate::widgets;
use crate::workspace::glyph;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::Disableable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Div, Entity, EventEmitter, FocusHandle, FontWeight, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, Render, ScrollHandle, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, canvas, div,
};
use serde_json::Value;
use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

/// How wide and how high the sheet is at most, in design points; in a smaller pane it keeps `MARGIN` clear all round.
const WIDTH: f32 = 600.0;
const HEIGHT: f32 = 660.0;
const MARGIN: f32 = controls::LG;
/// Under this width of the card the control of a row goes under its words.
const STACK_BELOW: f32 = 520.0;
const FIELD_WIDTH: f32 = 200.0;
const TITLE_LINE: f32 = 22.0;
/// The column at the end of a row of B that holds the word Reset.
const RESET_WIDTH: f32 = 52.0;

pub(in crate::chat_ui) enum SheetEvent {
    Close,
    /// The person wants the file, or the folder, in the editor of the window.
    Open(PathBuf),
}

struct Edit {
    id: &'static str,
    field: Entity<Field>,
    _changes: Subscription,
}

pub(in crate::chat_ui) struct AgentSheet {
    theme: Theme,
    mono: SharedString,
    way: Way,
    vendor: VendorId,
    project: PathBuf,
    /// Over the agent's own screen and not over a Thread: what is changed reaches the next start, and not the next Thread.
    screen: bool,
    facts: Facts,
    pub(in crate::chat_ui) focus: FocusHandle,
    scroll: ScrollHandle,
    room: Rc<Cell<(f32, f32)>>,
    /// B: a choice that asks for a second press: the setting and the value that waits.
    confirming: Option<(&'static str, &'static str)>,
    /// B: how the last write of each setting went.
    results: HashMap<&'static str, Result<(), String>>,
    edit: Option<Edit>,
}

impl EventEmitter<SheetEvent> for AgentSheet {}

pub(in crate::chat_ui) struct Open {
    pub(in crate::chat_ui) sheet: Entity<AgentSheet>,
    _events: Subscription,
}

impl AgentSheet {
    fn new(theme: Theme, mono: SharedString, vendor: VendorId, project: PathBuf, way: Way, screen: bool, cx: &mut Context<Self>) -> Self {
        let facts = Facts::read(vendor, &project);
        AgentSheet {
            theme,
            mono,
            way,
            vendor,
            project,
            screen,
            facts,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            room: Rc::new(Cell::new((0.0, 0.0))),
            confirming: None,
            results: HashMap::new(),
            edit: None,
        }
    }

    pub(in crate::chat_ui) fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        if let Some(edit) = &self.edit {
            edit.field.update(cx, |field, cx| field.set_theme(theme, cx));
        }
        cx.notify();
    }

    fn reload(&mut self) {
        self.facts = Facts::read(self.vendor, &self.project);
    }

    /// B: a value is written to the file, or taken out of it, and what the file says is read again.
    fn write(&mut self, id: &'static str, value: Option<Value>, cx: &mut Context<Self>) {
        let Some(setting) = self.facts.settings.iter().find(|setting| setting.def.id == id).cloned() else { return };
        let Some(file) = self.facts.file.clone() else { return };
        let outcome = facts::write_setting(&file, setting.def.path, value.as_ref());
        self.results.insert(id, outcome);
        self.confirming = None;
        self.edit = None;
        self.reload();
        cx.notify();
    }

    fn choose(&mut self, id: &'static str, choice: Choice, cx: &mut Context<Self>) {
        if choice.risk.is_some() && self.confirming != Some((id, choice.value)) {
            self.confirming = Some((id, choice.value));
            self.results.remove(id);
            cx.notify();
            return;
        }
        self.write(id, Some(Value::String(choice.value.to_string())), cx);
    }

    fn begin_edit(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(setting) = self.facts.settings.iter().find(|setting| setting.def.id == id) else { return };
        let text = setting.value.clone().unwrap_or_default();
        let theme = self.theme;
        let field = cx.new(|cx| Field::new("Not set", theme, 12.5, window, cx));
        field.update(cx, |field, cx| {
            field.preset(&text, window, cx);
            field.select_all(window, cx);
        });
        let changes = cx.subscribe_in(&field, window, |this, _, _: &FieldEvent, _, cx| {
            this.results.clear();
            cx.notify();
        });
        window.focus(&field.read(cx).focus.clone(), cx);
        self.edit = Some(Edit { id, field, _changes: changes });
        cx.notify();
    }

    fn commit_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = &self.edit else { return };
        let (id, text) = (edit.id, edit.field.read(cx).text().trim().to_string());
        let value = if text.is_empty() { None } else { Some(Value::String(text)) };
        window.focus(&self.focus, cx);
        self.write(id, value, cx);
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let plain = !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt;
        match keys.key.as_str() {
            "escape" if plain => {
                if self.edit.take().is_some() || self.confirming.take().is_some() {
                    window.focus(&self.focus, cx);
                    cx.notify();
                } else {
                    cx.emit(SheetEvent::Close);
                }
                cx.stop_propagation();
            }
            "enter" if plain && self.edit.is_some() => {
                self.commit_edit(window, cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    /// Words typed as an input method delivers them (or a script types them): they go to the field that is open.
    pub(in crate::chat_ui) fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(edit) = &self.edit {
            edit.field.update(cx, |field, cx| field.type_text(text, window, cx));
        }
    }

    /// What the sheet says, for a scripted run.
    pub(in crate::chat_ui) fn report(&self) -> String {
        let facts = &self.facts;
        let file = facts.file.as_ref().map_or_else(|| "no file".to_string(), |file| format!("{} {:?}", facts::tilde(&file.path), file.state));
        let settings: Vec<String> = facts.settings.iter().map(|setting| format!("{}={}", setting.def.id, setting.shown())).collect();
        let servers: Vec<String> = facts.servers.iter().map(|server| format!("{}:{}", server.name, server.how)).collect();
        let rules: Vec<String> = facts.rules.iter().map(|rule| format!("{} ({} lines, {:?})", rule.label, rule.lines, rule.state)).collect();
        format!(
            "agent sheet {:?} {}: file {file} | {} | servers [{}] | rules [{}]",
            self.way,
            facts.title,
            settings.join(", "),
            servers.join(", "),
            rules.join(", ")
        )
    }
}

// ---- drawing ------------------------------------------------------------------------------------------------------------------------

impl Render for AgentSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        forget_named("agent-");
        let theme = self.theme;
        let (room_width, room_height) = match self.room.get() {
            (width, height) if width > 0.0 && height > 0.0 => (width, height),
            _ => {
                let seen = scale::viewport(window);
                (f32::from(seen.width), f32::from(seen.height))
            }
        };
        let width = (room_width - 2.0 * MARGIN).clamp(280.0, WIDTH);
        let height = (room_height - 2.0 * MARGIN).clamp(240.0, HEIGHT);
        let stacked = width < STACK_BELOW;
        let measure = {
            let room = self.room.clone();
            canvas(
                move |bounds, _, _| room.set((scale::design(f32::from(bounds.size.width)), scale::design(f32::from(bounds.size.height)))),
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        };
        let header = self.header(cx);
        let page = self.page(stacked, window, cx);
        let foot = div()
            .flex_none()
            .px(px(controls::LG))
            .pt(px(controls::SM))
            .pb(px(controls::MD))
            .text_size(px(11.5))
            .line_height(px(16.0))
            .text_color(theme.text_faint)
            .child(SharedString::from(self.foot()));
        let card = div()
            .w(px(width))
            .h(px(height))
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(controls::RADIUS_SHEET))
            .tone(&theme, Tone::Floating)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    if this.edit.is_some() {
                        this.edit = None;
                    }
                    window.focus(&this.focus, cx);
                    cx.stop_propagation();
                }),
            )
            .child(header)
            .child(page)
            .child(named(foot, || "agent-foot".to_string()));
        named(
            div()
                .id("agent-sheet")
                .key_context("AgentSheet")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(theme.scrim)
                .track_focus(&self.focus)
                .on_key_down(cx.listener(Self::key_down))
                .on_mouse_down(MouseButton::Left, cx.listener(|_, _: &MouseDownEvent, _, cx| cx.emit(SheetEvent::Close)))
                .child(measure)
                .child(controls::arrive(card, "agent-sheet-arrive")),
            || "agent-sheet".to_string(),
        )
    }
}

impl AgentSheet {
    /// What stands at the foot: where a change is written, or that nothing is.
    fn foot(&self) -> String {
        let facts = &self.facts;
        let next = if self.screen { "the next start" } else { "the next Thread" };
        match self.way {
            Way::Read => format!("Read from the files. Cursio changes nothing here: edit a file, and {next} has it."),
            Way::Write => match (facts.file.as_ref(), facts.why_not_written()) {
                (_, Some(_)) => format!("Read from the files. Cursio changes nothing here: edit a file, and {next} has it."),
                (Some(file), None) => format!(
                    "A change writes only its own key in {}. {} {} has it.",
                    facts::tilde(&file.path),
                    match file.format {
                        facts::Format::Toml => "Its comments and its order stay.",
                        _ => "Its order and its indent stay.",
                    },
                    if self.screen { "The next start" } else { "The next Thread" }
                ),
                (None, None) => format!("{} has no settings file that Cursio knows of: nothing is written.", facts.title),
            },
        }
    }

    fn header(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let title = format!("{} settings", self.facts.title);
        let writes = self.way == Way::Write && self.facts.file.is_some() && self.facts.why_not_written().is_none();
        let about = if writes { "What it starts with. A change goes into its own file." } else { "What it starts with, read from its own files." };
        let close = named(
            controls::icon_button("agent-close", assets::CLOSE, theme)
                .on(Tone::Floating)
                .tip("Close", Some("Esc"))
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SheetEvent::Close))),
            || "agent-close".to_string(),
        );
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .px(px(controls::LG))
            .pt(px(controls::LG))
            .pb(px(controls::SM))
            .child(crate::welcome_ui::agent_tile(theme, self.facts.title, 32.0, None))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(named(
                        div().text_size(px(controls::SECTION_TITLE)).line_height(px(controls::SECTION_LINE)).font_weight(FontWeight::SEMIBOLD).text_color(theme.text).child(SharedString::from(title)),
                        || "agent-title".to_string(),
                    ))
                    .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(about)),
            )
            .child(close)
    }

    /// The small word that heads a part of the page.
    fn head(&self, words: impl Into<SharedString>, name: &'static str) -> AnyElement {
        let theme = self.theme;
        let words = words.into();
        named(
            div()
                .w_full()
                .flex_none()
                .px(px(controls::MD))
                .pt(px(controls::MD))
                .pb(px(controls::XS))
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_faint)
                .child(words),
            move || name.to_string(),
        )
        .into_any_element()
    }

    fn quiet_line(&self, words: impl Into<SharedString>, name: &'static str) -> AnyElement {
        let theme = self.theme;
        named(
            div().w_full().flex_none().px(px(controls::MD)).py(px(controls::XS)).text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(words.into()),
            move || name.to_string(),
        )
        .into_any_element()
    }

    fn page(&mut self, stacked: bool, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mut lines: Vec<AnyElement> = Vec::new();
        lines.push(self.head("Config file", "agent-head-file"));
        lines.push(self.file_block(cx));
        let unreadable = matches!(self.facts.file.as_ref().map(|file| &file.state), Some(FileState::Unreadable(_)));
        let no_file = matches!(self.facts.file.as_ref().map(|file| &file.state), Some(FileState::Missing));
        if !self.facts.settings.is_empty() && !(no_file && self.way == Way::Read) {
            lines.push(self.head("A new Thread starts with", "agent-head-settings"));
            let why_not = if self.way == Way::Write { self.facts.why_not_written() } else { None };
            let (shown, left): (Vec<Setting>, Vec<Setting>) = if self.way == Way::Write {
                (self.facts.settings.clone(), Vec::new())
            } else {
                self.facts.settings.clone().into_iter().partition(|setting| setting.value.is_some() || setting.said.as_deref().is_some_and(|said| said != "None"))
            };
            for (at, setting) in shown.iter().enumerate() {
                lines.push(self.row(at, setting, why_not.is_some(), stacked, cx));
            }
            if !left.is_empty() {
                let names: Vec<&str> = left.iter().map(|setting| setting.def.label).collect();
                let title = self.facts.title;
                let words = if shown.is_empty() {
                    format!("None of these is in the file: {}. {title} uses its own default for each.", names.join(", "))
                } else {
                    format!("Not in the file: {}. {title} uses its own default for each.", names.join(", "))
                };
                lines.push(self.quiet_line(words, "agent-unset"));
            }
        } else if unreadable {
            lines.push(self.head("A new Thread starts with", "agent-head-settings"));
            lines.push(self.quiet_line("Not shown: the file cannot be read.", "agent-unreadable"));
        }
        for note in self.facts.notes.clone() {
            lines.push(self.quiet_line(note, "agent-note"));
        }
        if self.facts.vendor != VendorId::Dsh {
            let count = self.facts.servers.len();
            lines.push(self.head(if count == 0 { "MCP servers".to_string() } else { format!("MCP servers ({count})") }, "agent-head-servers"));
            if count == 0 {
                let words = match self.facts.servers_from.first() {
                    Some(file) => format!("None in {file}."),
                    None => "None listed.".to_string(),
                };
                lines.push(self.quiet_line(words, "agent-no-servers"));
            }
            for (at, server) in self.facts.servers.clone().iter().enumerate() {
                lines.push(self.server_row(at, server));
            }
            if let Some(note) = self.facts.servers_note.clone() {
                lines.push(self.quiet_line(format!("Not read: {note}"), "agent-servers-note"));
            }
        }
        lines.push(self.head("Rules it reads", "agent-head-rules"));
        if self.facts.rules.is_empty() {
            lines.push(self.quiet_line(self.facts.rules_hint, "agent-no-rules"));
        }
        for (at, rule) in self.facts.rules.clone().iter().enumerate() {
            lines.push(self.rule_row(at, rule));
        }
        let list = div()
            .id("agent-page")
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(controls::SM))
            .pb(px(controls::MD))
            .flex()
            .flex_col()
            .children(lines);
        let _ = theme;
        named(widgets::scrolling(list, &self.scroll), || "agent-page".to_string()).into_any_element()
    }

    /// The file: where it is, what is there, and the two doors.
    fn file_block(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mono = self.mono.clone();
        let folder = self.facts.folder.clone();
        let mut file_notes = self.facts.file_notes.clone();
        if self.way == Way::Write {
            file_notes.extend(self.facts.why_not_written());
        }
        let (path_line, state_line, state_ink, format, file_path, can_open_file, can_open_folder) = match &self.facts.file {
            Some(file) => {
                let (words, ink): (String, _) = match &file.state {
                    FileState::Found { bytes, lines, .. } => (format!("{bytes} bytes \u{b7} {lines} lines"), theme.text_dim),
                    FileState::Missing if self.way == Way::Write && self.facts.why_not_written().is_none() && file.folder_exists => {
                        (format!("No file yet. The first change you make here creates it; until then {} is on its own defaults.", self.facts.title), theme.text_dim)
                    }
                    FileState::Missing => (format!("No file yet. {} is on its own defaults.", self.facts.title), theme.text_dim),
                    FileState::Unreadable(why) => (why.clone(), theme.danger),
                };
                (
                    facts::tilde(&file.path),
                    words,
                    ink,
                    Some(file.format.name()),
                    Some(file.path.clone()),
                    matches!(file.state, FileState::Found { .. } | FileState::Unreadable(_)),
                    file.folder_exists,
                )
            }
            None => (
                facts::tilde(&folder),
                format!("{} has no settings file that Cursio knows of.", self.facts.title),
                theme.text_dim,
                None,
                None,
                false,
                folder.is_dir(),
            ),
        };
        let open_file = file_path.clone().map(|path| {
            named(
                widgets::button("agent-open-file", "Open config file", widgets::Kind::Secondary, theme)
                    .bg(crate::design::fill(&theme, Tone::Raised))
                    .disabled(!can_open_file)
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SheetEvent::Open(path.clone())))),
                || "agent-open-file".to_string(),
            )
        });
        let open_folder = {
            let path = folder.clone();
            named(
                widgets::button("agent-open-folder", "Open folder", widgets::Kind::Secondary, theme)
                    .bg(crate::design::fill(&theme, Tone::Raised))
                    .disabled(!can_open_folder)
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SheetEvent::Open(path.clone())))),
                || "agent-open-folder".to_string(),
            )
        };
        let top = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(controls::SM))
            .child(div().flex_1().min_w_0().truncate().font_family(mono).text_size(px(12.5)).text_color(theme.text).child(SharedString::from(path_line)))
            .children(format.map(|name| div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(name)));
        named(
            div().w_full().flex_none().px(px(controls::SM)).child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(controls::SM))
                    .px(px(controls::MD))
                    .py(px(controls::MD))
                    .rounded(px(controls::RADIUS_CARD))
                    .tone(&theme, Tone::Sunken)
                    .child(top)
                    .child(named(
                        div().text_size(px(12.0)).line_height(px(17.0)).text_color(state_ink).child(SharedString::from(state_line)),
                        || "agent-file-state".to_string(),
                    ))
                    .children(file_notes.into_iter().map(|note| {
                        named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(note)), || "agent-file-note".to_string())
                    }))
                    .child(div().flex().items_center().gap(px(controls::SM)).children(open_file).child(open_folder)),
            ),
            || "agent-file".to_string(),
        )
        .into_any_element()
    }

    /// One setting: its words at the left, and at the right what the file says (A) or the control that writes it (B).
    fn row(&mut self, at: usize, setting: &Setting, read_only: bool, stacked: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let def = setting.def;
        let live = self.way == Way::Write && !read_only && def.kind != Kind::Fact;
        let wide = matches!(def.kind, Kind::Choice(choices) if choices.iter().map(|choice| choice.label.chars().count()).sum::<usize>() > 22) || matches!(def.kind, Kind::Text);
        let stack = live && (stacked || wide);
        let failure = match self.results.get(def.id) {
            Some(Err(why)) => Some(why.clone()),
            _ => None,
        };
        let saved = matches!(self.results.get(def.id), Some(Ok(())));
        let waiting = self.confirming.filter(|(id, _)| *id == def.id).and_then(|(_, value)| match def.kind {
            Kind::Choice(choices) => choices.iter().find(|choice| choice.value == value).copied(),
            _ => None,
        });
        // After a write the sheet says so beside the name of the setting, once, and the file it read again is what the value shows.
        let saved_mark = saved.then(|| {
            named(
                div().flex_none().flex().items_center().gap(px(4.0)).text_size(px(11.5)).text_color(theme.text_faint).child(glyph(assets::CHECK, 12.0, theme.text_faint)).child("Saved"),
                move || format!("agent-saved-{}", def.id),
            )
        });
        let title = div()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .child(div().min_w_0().truncate().text_size(px(13.5)).line_height(px(TITLE_LINE)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(def.label))
            .children(saved_mark);
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(title)
            .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(def.about))
            .children(failure.map(|why| named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.danger).child(SharedString::from(why)), move || format!("agent-failure-{}", def.id))))
            .children(waiting.map(|choice| {
                let risk = choice.risk.unwrap_or_default();
                named(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(controls::XS))
                        .pt(px(controls::XS))
                        .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.warn).child(SharedString::from(risk)))
                        .child(
                            div()
                                .flex()
                                .gap(px(controls::SM))
                                .child(named(
                                    widgets::button(("agent-confirm", at), format!("Use {}", choice.label), widgets::Kind::Secondary, theme)
                                        .danger()
                                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.choose(def.id, choice, cx))),
                                    move || format!("agent-confirm-{}", def.id),
                                ))
                                .child(named(
                                    widgets::button(("agent-cancel", at), "Cancel", widgets::Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.confirming = None;
                                        cx.notify();
                                    })),
                                    move || format!("agent-cancel-{}", def.id),
                                )),
                        ),
                    move || format!("agent-risk-{}", def.id),
                )
            }));
        let value_el: AnyElement = if live { self.control(at, setting, cx) } else { self.said(setting) };
        // The way back to the agent's own default: a faint word at the end of a row. Where the key is not in the file the agent is on its own
        // default, and a faint `Not set` stands in its place (a field says it itself).
        let way_back: Option<AnyElement> = live.then(|| {
            if setting.value.is_some() {
                named(
                    widgets::button(("agent-reset", at), "Reset", widgets::Kind::Quiet, theme)
                        .h(px(24.0))
                        .px(px(6.0))
                        .text_size(px(12.0))
                        .text_color(theme.text_faint)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.write(def.id, None, cx))),
                    move || format!("agent-reset-{}", def.id),
                )
                .into_any_element()
            } else if def.kind == Kind::Text {
                div().into_any_element()
            } else {
                named(div().text_size(px(12.0)).text_color(theme.text_faint).child("Not set"), move || format!("agent-unset-{}", def.id)).into_any_element()
            }
        });
        // Beside the control when the row has it at its right, in a column of its own so that the controls above one another end at the same
        // place; at the right end of the name's line when the control stands under its words, so that a long track never runs past the card.
        let (column, corner) = if stack {
            (None, way_back)
        } else {
            (way_back.map(|word| div().flex_none().w(px(RESET_WIDTH)).flex().justify_end().child(word)), None)
        };
        named(
            div()
                .id(("agent-row", at))
                .relative()
                .w_full()
                .flex_none()
                .min_h(px(scale::row_height(scale::Row::Setting)))
                .px(px(controls::MD))
                .py(px(scale::row_pad(scale::Row::Setting)))
                .rounded(px(controls::RADIUS_CARD))
                .flex()
                .when(stack, |line| line.flex_col().gap(px(controls::XS)))
                .when(!stack, |line| line.items_start().gap(px(controls::XL)))
                .child(words)
                .child({
                    let line = div().flex_none().min_h(px(TITLE_LINE)).flex().items_center().gap(px(controls::SM));
                    line.child(value_el).children(column)
                })
                .children(corner.map(|word| {
                    div().absolute().top(px(scale::row_pad(scale::Row::Setting))).right(px(controls::MD)).h(px(TITLE_LINE)).flex().items_center().child(word)
                })),
            move || format!("agent-row-{}", def.id),
        )
        .into_any_element()
    }

    /// A: what the file says, as words.
    fn said(&self, setting: &Setting) -> AnyElement {
        let theme = self.theme;
        let shown = setting.shown();
        let unset = setting.value.is_none() && setting.said.is_none();
        let id = setting.def.id;
        named(
            div()
                .flex_none()
                .max_w(px(260.0))
                .truncate()
                .text_size(px(13.0))
                .text_color(if unset { theme.text_faint } else { theme.text })
                .child(SharedString::from(shown)),
            move || format!("agent-value-{id}"),
        )
        .into_any_element()
    }

    /// B: the control that writes the setting: a switch, a row of segments, or a thin field.
    fn control(&mut self, at: usize, setting: &Setting, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let def = setting.def;
        match def.kind {
            Kind::Switch => {
                let on = setting.value.as_deref() == Some("true");
                named(
                    div().id(("agent-switch-box", at)).flex().flex_none().child(Switch::new(("agent-switch", at)).checked(on).tab_stop(false).on_click(cx.listener(
                        move |this, flipped: &bool, _, cx| this.write(def.id, Some(Value::Bool(*flipped)), cx),
                    ))),
                    move || format!("agent-set-{}", def.id),
                )
                .into_any_element()
            }
            Kind::Choice(choices) => {
                let current = setting.value.clone().unwrap_or_default();
                let track = controls::segmented(theme).children(choices.iter().enumerate().map(|(ix, choice)| {
                    let choice = *choice;
                    let name = format!("agent-set-{}-{}", def.id, choice.value);
                    // The segment that is lit is what the file says. The choice that waits for its second press is in the card above.
                    let lit = choice.value == current;
                    named(
                        controls::segment(("agent-segment", at * 10 + ix), choice.label, lit, theme)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.choose(def.id, choice, cx))),
                        move || name,
                    )
                }));
                named(track, move || format!("agent-set-{}", def.id)).into_any_element()
            }
            Kind::Text => {
                if let Some(edit) = self.edit.as_ref().filter(|edit| edit.id == def.id) {
                    return named(
                        controls::field_well(&theme, FieldState::Focused)
                            .id(("agent-field", at))
                            .w(px(FIELD_WIDTH))
                            .cursor_text()
                            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                            .child(div().flex_1().min_w_0().child(edit.field.clone())),
                        move || format!("agent-set-{}", def.id),
                    )
                    .into_any_element();
                }
                let shown = setting.value.clone().unwrap_or_else(|| "Not set".to_string());
                named(
                    controls::field_well(&theme, FieldState::Rest)
                        .id(("agent-field", at))
                        .w(px(FIELD_WIDTH))
                        .cursor_text()
                        .hover_tone(&theme, Tone::Sunken)
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.begin_edit(def.id, window, cx)))
                        .child(div().min_w_0().truncate().text_color(if setting.value.is_none() { theme.text_faint } else { theme.text }).child(SharedString::from(shown))),
                    move || format!("agent-set-{}", def.id),
                )
                .into_any_element()
            }
            Kind::Fact => self.said(setting),
        }
    }

    fn server_row(&self, at: usize, server: &facts::ServerFact) -> AnyElement {
        let theme = self.theme;
        let name = server.name.clone();
        let key = crate::probe::slug(&name, || at.to_string());
        let right = if server.ours {
            "Cursio's tools".to_string()
        } else if server.on == Some(false) {
            format!("off \u{b7} {}", server.scope)
        } else {
            server.scope.to_string()
        };
        named(
            div()
                .w_full()
                .flex_none()
                .px(px(controls::MD))
                .py(px(controls::XS + 1.0))
                .min_h(px(controls::CONTROL))
                .flex()
                .items_baseline()
                .gap(px(controls::MD))
                .child(div().flex_none().text_size(px(13.5)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(name)))
                .child(div().flex_1().min_w_0().truncate().font_family(self.mono.clone()).text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(server.how.clone())))
                .child(div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(right))),
            move || format!("agent-server-{key}"),
        )
        .into_any_element()
    }

    fn rule_row(&self, at: usize, rule: &facts::RuleFact) -> AnyElement {
        let theme = self.theme;
        let (right, ink) = match &rule.state {
            RuleState::Read => (format!("{} lines", rule.lines), theme.text_faint),
            RuleState::Skipped(why) => (why.to_string(), theme.text_faint),
        };
        let skipped = matches!(rule.state, RuleState::Skipped(_));
        named(
            div()
                .w_full()
                .flex_none()
                .px(px(controls::MD))
                .py(px(controls::XS + 1.0))
                .min_h(px(controls::CONTROL))
                .flex()
                .items_baseline()
                .justify_between()
                .gap(px(controls::MD))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(self.mono.clone())
                        .text_size(px(12.5))
                        .text_color(if skipped { theme.text_dim } else { theme.text })
                        .child(SharedString::from(rule.label.clone())),
                )
                .child(div().flex_none().text_size(px(11.5)).text_color(ink).child(SharedString::from(right))),
            move || format!("agent-rule-{at}"),
        )
        .into_any_element()
    }
}

// ---- the thread's side ---------------------------------------------------------------------------------------------------------------

impl ChatView {
    /// The vendor of this Thread's agent, when it has a sheet of the mock.
    pub(in crate::chat_ui) fn mock_sheet_vendor(&self, cx: &App) -> Option<VendorId> {
        let log = self.terminal.read(cx).chat()?;
        let vendor = crate::vendors::by_key(&log.who)?;
        facts::door_label(vendor).map(|_| vendor)
    }

    /// Opens the sheet of the mock over this Thread: the files that are read are the agent's, under this home, and the rules are those of
    /// the Thread's folder.
    pub(in crate::chat_ui) fn open_agent_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(vendor), Some(way)) = (self.mock_sheet_vendor(cx), facts::mock_way()) else { return };
        let project = self.agent_root(cx).or_else(|| std::env::current_dir().ok()).unwrap_or_default();
        let (theme, mono) = (self.theme, self.mono.clone());
        let sheet = cx.new(|cx| AgentSheet::new(theme, mono, vendor, project, way, false, cx));
        let events = cx.subscribe_in(&sheet, window, |this, _, event: &SheetEvent, window, cx| match event {
            SheetEvent::Close => this.close_agent_sheet(window, cx),
            SheetEvent::Open(path) => cx.emit(crate::chat_ui::ChatEvent::OpenFile(path.clone())),
        });
        let focus = sheet.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.agent_sheet = Some(Open { sheet, _events: events });
        self.offering = None;
        cx.notify();
    }

    pub(in crate::chat_ui) fn close_agent_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.agent_sheet.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// What the sheet says, for a scripted run: nothing while it is shut.
    pub fn agent_sheet_report(&self, cx: &App) -> Option<String> {
        self.agent_sheet.as_ref().map(|open| open.sheet.read(cx).report())
    }
}

/// A pane of the Terminal form that has the sheet over its screen (the pane's menu opens it).
pub(crate) struct Door {
    sheet: Entity<AgentSheet>,
    _events: Subscription,
}

impl Door {
    pub(crate) fn open<T: 'static>(
        theme: Theme,
        vendor: VendorId,
        project: PathBuf,
        config: &crate::config::Config,
        window: &mut Window,
        cx: &mut Context<T>,
        put_away: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
    ) -> Option<Self> {
        let way = facts::mock_way()?;
        let mono = SharedString::from(config.font.family.clone());
        let sheet = cx.new(|cx| AgentSheet::new(theme, mono, vendor, project, way, true, cx));
        let events = cx.subscribe_in(&sheet, window, move |this, _, event: &SheetEvent, window, cx| {
            if matches!(event, SheetEvent::Close) {
                put_away(this, window, cx);
            }
        });
        let focus = sheet.read(cx).focus.clone();
        window.focus(&focus, cx);
        Some(Door { sheet, _events: events })
    }

    pub(crate) fn element(&self) -> AnyElement {
        self.sheet.clone().into_any_element()
    }

    pub(crate) fn set_theme(&self, theme: Theme, cx: &mut App) {
        self.sheet.update(cx, |sheet, cx| sheet.set_theme(theme, cx));
    }

    pub(crate) fn focus(&self, cx: &App) -> FocusHandle {
        self.sheet.read(cx).focus.clone()
    }

    pub(crate) fn type_text(&self, text: &str, window: &mut Window, cx: &mut App) {
        self.sheet.update(cx, |sheet, cx| sheet.type_text(text, window, cx));
    }

    pub(crate) fn report(&self, cx: &App) -> String {
        self.sheet.read(cx).report()
    }
}
