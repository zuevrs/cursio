//! The window side of the settings sheet of the agents other than omp (Claude Code, Codex, Cursor Agent, OpenCode, pi, Gemini CLI, dsh). It
//! is a layer over the Thread as omp's sheet is (`omp_settings::sheet`: the same scrim, card and foot) with no tabs and no search: an
//! agent's files are small, so it is one calm page: the file, what a new Thread starts with, the servers, the rules that are read. It
//! says what the agent's own files say and has two buttons, one for the file and one for its folder. It changes nothing, in any file.
//! What it says is read by `crate::agent_sheet`; what each agent has to say is on its card (`vendors::settings_sheet`).

use crate::agent_sheet::{Facts, FileState, RuleFact, RuleState, ServerFact, Setting};
use crate::assets;
use crate::chat_ui::ChatView;
use crate::controls;
use crate::design::{Surface as _, Tone};
use crate::probe::{forget_named, named};
use crate::scale::{self, px};
use crate::theme::Theme;
use crate::vendors::VendorId;
use crate::widgets;
use gpui_kit::component::Disableable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Div, Entity, EventEmitter, FocusHandle, FontWeight, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, ParentElement, Render, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, canvas, div,
};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

/// How wide and how high the sheet is at most, in design points; in a smaller pane it keeps `MARGIN` clear all round.
const WIDTH: f32 = 600.0;
const HEIGHT: f32 = 660.0;
const MARGIN: f32 = controls::LG;
/// Under this width of the card the value of a row goes under its words.
const STACK_BELOW: f32 = 520.0;
const TITLE_LINE: f32 = 22.0;

pub(in crate::chat_ui) enum SheetEvent {
    Close,
}

pub(in crate::chat_ui) struct AgentSheet {
    theme: Theme,
    mono: SharedString,
    /// Over the agent's own screen and not over a Thread: what is edited in a file reaches the next start, and not the next Thread.
    screen: bool,
    facts: Facts,
    pub(in crate::chat_ui) focus: FocusHandle,
    scroll: ScrollHandle,
    room: Rc<Cell<(f32, f32)>>,
}

impl EventEmitter<SheetEvent> for AgentSheet {}

pub(in crate::chat_ui) struct Open {
    pub(in crate::chat_ui) sheet: Entity<AgentSheet>,
    _events: Subscription,
}

impl AgentSheet {
    fn new(theme: Theme, mono: SharedString, facts: Facts, screen: bool, cx: &mut Context<Self>) -> Self {
        AgentSheet { theme, mono, screen, facts, focus: cx.focus_handle(), scroll: ScrollHandle::new(), room: Rc::new(Cell::new((0.0, 0.0))) }
    }

    pub(in crate::chat_ui) fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        if keys.key == "escape" && !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt {
            cx.emit(SheetEvent::Close);
            cx.stop_propagation();
        }
    }

    /// What stands at the foot: that nothing is written here, and when a file that is edited by hand takes effect.
    fn foot(&self) -> String {
        let next = if self.screen { "the next start" } else { "the next Thread" };
        format!("Read from the files. Cursio changes nothing here: edit a file, and {next} has it.")
    }

    /// What the sheet says, for a scripted run and for a test: the file, what it sets, the servers and the rules, and the foot.
    pub(in crate::chat_ui) fn report(&self) -> String {
        let facts = &self.facts;
        let file = match &facts.file {
            None => "none".to_string(),
            Some(file) => match &file.state {
                FileState::Found { bytes, lines } => format!("{} found {} {}", file.label, counted(*bytes, "byte", "bytes"), counted(*lines as u64, "line", "lines")),
                FileState::Missing => format!("{} missing", file.label),
                FileState::Unreadable(why) => format!("{} unreadable: {why}", file.label),
            },
        };
        let settings: Vec<String> = facts.settings.iter().map(|setting| format!("{}={}", setting.key.id, setting.shown.as_deref().unwrap_or("Not set"))).collect();
        let servers: Vec<String> = facts.servers.iter().map(|server| format!("{}:{}", server.name, server.how)).collect();
        let rules: Vec<String> = facts
            .rules
            .iter()
            .map(|rule| match &rule.state {
                RuleState::Read => format!("{} ({})", rule.label, counted(rule.lines as u64, "line", "lines")),
                RuleState::Skipped(why) => format!("{} ({}, {why})", rule.label, counted(rule.lines as u64, "line", "lines")),
            })
            .collect();
        format!(
            "agent sheet {}: file {file} | settings [{}] | servers [{}] | rules [{}] | foot: {}",
            facts.title,
            settings.join(", "),
            servers.join(", "),
            rules.join(", "),
            self.foot()
        )
    }
}

/// A count with its word: `1 line`, `2 lines`. A rule file of one line or a settings file of one is the small file that shows the slip.
fn counted(count: u64, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

/// What the card of the file says of what is there, and in which ink: the quiet one, and the red of a mistake for a file that cannot be read.
pub(in crate::chat_ui) fn state_words(state: &FileState, title: &str, theme: &Theme) -> (String, Hsla) {
    match state {
        FileState::Found { bytes, lines } => (format!("{} \u{b7} {}", counted(*bytes, "byte", "bytes"), counted(*lines as u64, "line", "lines")), theme.text_dim),
        FileState::Missing => (format!("No file yet. {title} is on its own defaults."), theme.text_dim),
        FileState::Unreadable(why) => (why.clone(), theme.danger),
    }
}

// ---- drawing ------------------------------------------------------------------------------------------------------------------------

/// The beginnings of the names that the sheet gives its controls (`agent-row-approval`, `agent-server-files` ...): what it forgets of the
/// last frame before it draws the next.
pub(in crate::chat_ui) const OWN_NAMES: [&str; 16] = [
    "agent-sheet",
    "agent-title",
    "agent-close",
    "agent-head-",
    "agent-file",
    "agent-foot",
    "agent-no-",
    "agent-note",
    "agent-open-",
    "agent-page",
    "agent-row-",
    "agent-rule-",
    "agent-server",
    "agent-unreadable",
    "agent-unset",
    "agent-value-",
];

impl Render for AgentSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The names of this sheet only: the Agents page of Settings has controls that begin with `agent-` too (`agent-name`, `agent-list`).
        for prefix in OWN_NAMES {
            forget_named(prefix);
        }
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
        let page = self.page(stacked, cx);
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
            // A click inside is not a click on the scrim; it takes the keyboard back to the sheet.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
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
    fn header(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let title = format!("{} settings", self.facts.title);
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
                    .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child("What it starts with, read from its own files.")),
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

    fn page(&mut self, stacked: bool, cx: &mut Context<Self>) -> AnyElement {
        let mut lines: Vec<AnyElement> = Vec::new();
        lines.push(self.head("Config file", "agent-head-file"));
        lines.push(self.file_block(cx));
        let state = self.facts.file.as_ref().map(|file| &file.state);
        let unreadable = matches!(state, Some(FileState::Unreadable(_)));
        let no_file = matches!(state, Some(FileState::Missing));
        if !self.facts.settings.is_empty() && !no_file {
            lines.push(self.head("A new Thread starts with", "agent-head-settings"));
            let (shown, left): (Vec<Setting>, Vec<Setting>) = self.facts.settings.clone().into_iter().partition(|setting| setting.shown.is_some());
            for (at, setting) in shown.iter().enumerate() {
                lines.push(self.row(at, setting, stacked));
            }
            if !left.is_empty() {
                let names: Vec<&str> = left.iter().map(|setting| setting.key.label).collect();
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
        if self.facts.has_servers {
            let count = self.facts.servers.len();
            lines.push(self.head(if count == 0 { "MCP servers".to_string() } else { format!("MCP servers ({count})") }, "agent-head-servers"));
            if count == 0 {
                let words = match self.facts.servers_from.first() {
                    Some(file) => format!("None in {file}."),
                    None => "None listed.".to_string(),
                };
                lines.push(self.quiet_line(words, "agent-no-servers"));
            }
            for (at, server) in self.facts.servers.iter().enumerate() {
                lines.push(self.server_row(at, server));
            }
            for note in self.facts.servers_notes.clone() {
                lines.push(self.quiet_line(format!("Not read: {note}"), "agent-servers-note"));
            }
        }
        lines.push(self.head("Rules it reads", "agent-head-rules"));
        if self.facts.rules.is_empty() {
            lines.push(self.quiet_line(self.facts.rules_hint, "agent-no-rules"));
        }
        for (at, rule) in self.facts.rules.iter().enumerate() {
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
        named(widgets::scrolling(list, &self.scroll), || "agent-page".to_string()).into_any_element()
    }

    /// The file: where it is, what is there, and the two doors.
    fn file_block(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mono = self.mono.clone();
        let title = self.facts.title;
        let (path_line, state_line, state_ink, format, file_path) = match &self.facts.file {
            Some(file) => {
                let (words, ink) = state_words(&file.state, title, &theme);
                (file.label.clone(), words, ink, Some(file.format.name()), Some(file.path.clone()))
            }
            None => (self.facts.folder_label.clone(), format!("{title} has no settings file that Cursio knows of."), theme.text_dim, None, None),
        };
        let can_open_file = self.facts.can_open_file();
        let can_open_folder = self.facts.folder_exists;
        // An agent with no settings file has no button for one.
        let open_file = file_path.map(|path| {
            named(
                widgets::button("agent-open-file", "Open config file", widgets::Kind::Secondary, theme)
                    .bg(crate::design::fill(&theme, Tone::Raised))
                    .disabled(!can_open_file)
                    // The file is the person's to edit in the editor they have for text (as the settings' own link does), and the sheet goes:
                    // what it says is read when it is opened, so it is opened again to read the file as it is after the edit.
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        crate::files::open(&path, crate::files::Open::Text);
                        cx.emit(SheetEvent::Close);
                    })),
                || "agent-open-file".to_string(),
            )
        });
        let open_folder = {
            let path = self.facts.folder.clone();
            named(
                widgets::button("agent-open-folder", "Open folder", widgets::Kind::Secondary, theme)
                    .bg(crate::design::fill(&theme, Tone::Raised))
                    .disabled(!can_open_folder)
                    .on_click(move |_: &ClickEvent, _, _| crate::files::open(&path, crate::files::Open::Show)),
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
                    .children(self.facts.file_notes.iter().map(|note| {
                        named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(note.clone())), || "agent-file-note".to_string())
                    }))
                    .child(div().flex().items_center().gap(px(controls::SM)).children(open_file).child(open_folder)),
            ),
            || "agent-file".to_string(),
        )
        .into_any_element()
    }

    /// One setting that the file sets: its words at the left, and at the right what the file says; under the words in a narrow sheet.
    fn row(&self, at: usize, setting: &Setting, stacked: bool) -> AnyElement {
        let theme = self.theme;
        let key = setting.key;
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(div().min_w_0().truncate().text_size(px(13.5)).line_height(px(TITLE_LINE)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(key.label))
            .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(key.about));
        let value = named(
            div()
                .flex_none()
                .max_w(px(260.0))
                .truncate()
                .text_size(px(13.0))
                .text_color(theme.text)
                .child(SharedString::from(setting.shown.clone().unwrap_or_default())),
            move || format!("agent-value-{}", key.id),
        );
        named(
            div()
                .id(("agent-row", at))
                .w_full()
                .flex_none()
                .min_h(px(scale::row_height(scale::Row::Setting)))
                .px(px(controls::MD))
                .py(px(scale::row_pad(scale::Row::Setting)))
                .rounded(px(controls::RADIUS_CARD))
                .flex()
                .when(stacked, |line| line.flex_col().gap(px(controls::XS)))
                .when(!stacked, |line| line.items_start().gap(px(controls::XL)))
                .child(words)
                .child(div().flex_none().min_h(px(TITLE_LINE)).flex().items_center().child(value)),
            move || format!("agent-row-{}", key.id),
        )
        .into_any_element()
    }

    fn server_row(&self, at: usize, server: &ServerFact) -> AnyElement {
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

    fn rule_row(&self, at: usize, rule: &RuleFact) -> AnyElement {
        let theme = self.theme;
        let right = match &rule.state {
            RuleState::Read => counted(rule.lines as u64, "line", "lines"),
            RuleState::Skipped(why) => why.to_string(),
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
                .child(div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(right))),
            move || format!("agent-rule-{at}"),
        )
        .into_any_element()
    }
}

// ---- the thread's side ---------------------------------------------------------------------------------------------------------------

impl ChatView {
    /// The agent of this Thread, when it has this sheet (`vendors::settings_door`) and the Thread runs on this computer: the sheet reads
    /// this computer's files, and a Thread on another one has other files.
    pub(in crate::chat_ui) fn sheet_vendor(&self, cx: &App) -> Option<VendorId> {
        if !self.local {
            return None;
        }
        let vendor = crate::vendors::by_key(&self.terminal.read(cx).chat()?.who)?;
        vendor.spec().settings_sheet.map(|_| vendor)
    }

    /// Opens the sheet over this Thread: the files that are read are the agent's, under this home, and the rules are those of the
    /// Thread's folder. Nothing is written.
    pub(in crate::chat_ui) fn open_agent_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vendor) = self.sheet_vendor(cx) else { return };
        let project = self.agent_root(cx).or_else(|| std::env::current_dir().ok()).unwrap_or_default();
        let Some(facts) = Facts::read(vendor, &project) else { return };
        let (theme, mono) = (self.theme, self.mono.clone());
        let sheet = cx.new(|cx| AgentSheet::new(theme, mono, facts, false, cx));
        let events = cx.subscribe_in(&sheet, window, |this, _, event: &SheetEvent, window, cx| match event {
            SheetEvent::Close => this.close_agent_sheet(window, cx),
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
    /// The sheet over the pane's screen, for `vendor` in `project`; none for an agent that has no sheet. `put_away` is what the pane does
    /// when the sheet is closed (by its cross, Esc, or the person going to the file to edit it).
    pub(crate) fn open<T: 'static>(
        theme: Theme,
        vendor: VendorId,
        project: PathBuf,
        config: &crate::config::Config,
        window: &mut Window,
        cx: &mut Context<T>,
        put_away: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
    ) -> Option<Self> {
        let facts = Facts::read(vendor, &project)?;
        let mono = SharedString::from(config.font.family.clone());
        let sheet = cx.new(|cx| AgentSheet::new(theme, mono, facts, true, cx));
        let events = cx.subscribe_in(&sheet, window, move |this, _, event: &SheetEvent, window, cx| match event {
            SheetEvent::Close => put_away(this, window, cx),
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

    pub(crate) fn report(&self, cx: &App) -> String {
        self.sheet.read(cx).report()
    }
}
