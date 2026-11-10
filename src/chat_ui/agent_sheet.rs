//! The window side of the settings sheet of the agents other than omp (Claude Code, Codex, Cursor Agent, OpenCode, pi, Gemini CLI, dsh). It
//! is a layer over the Thread as omp's sheet is (`omp_settings::sheet`: the same scrim, card and foot) with no tabs and no search: an
//! agent's files are small, so it is one calm page: the file, what a new Thread starts with, the servers, the rules that are read. It
//! says what the agent's own files say and has two buttons, one for the file and one for its folder. For six agents that is all: it
//! changes nothing, in any file. Codex is the one whose card marks keys as written (`KeyKind::Pick` and `Toggle`), and its page has a
//! control for each of them: a press writes the key into Codex's own file at once (`agent_sheet::write`, the one writer, called from a
//! press and from nowhere else), the line under the control says that the change applies to the next Thread, and `Undo` puts the last
//! value back for as long as the sheet is open. Nothing is told to an agent that runs: it keeps what it began with.
//! What it says is read by `crate::agent_sheet`; what each agent has to say is on its card (`vendors::settings_sheet`).

use crate::agent_sheet::write::{self, Put, Refusal, Was};
use crate::agent_sheet::{Facts, FileState, Held, RuleFact, RuleState, ServerFact, Setting};
use crate::assets;
use crate::chat_ui::ChatView;
use crate::controls;
use crate::design::card as anatomy;
use crate::design::{Surface as _, Tone};
use crate::probe::{forget_named, named};
use crate::scale::{self, px};
use crate::theme::Theme;
use crate::vendors::settings_sheet::KeyKind;
use crate::vendors::VendorId;
use crate::widgets;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::Disableable as _;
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
/// The card's width from which its head has the button `Customize...` beside the name: the line under the name (`What it starts with, read from its own
/// files.`) needs about 300 points, and the head of a card that is narrower would wrap it into a second line (it did, at 488 with the agent's name in the
/// button, and at 600 for Claude Code: `agent_sheet_customize.rs` looks at all seven at the narrowest card that has it).
const CUSTOMIZE_FROM: f32 = 560.0;

pub(in crate::chat_ui) enum SheetEvent {
    Close,
    /// The button in the head: Customize, narrowed to this agent. Whoever hears it puts the sheet away.
    Customize(VendorId),
}

/// What a press on a control of a row of Codex's page asks of the file: the key is taken out (the agent is on its default), set to one of the
/// card's words, or a switch is put on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Default,
    Word(&'static str),
    Flag(bool),
}

/// What a row says of the last thing that was done to it, under its control.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Said {
    /// The key was written; the file held `Was` before, and Undo puts that back.
    Wrote(Was),
    /// Undo put the last value back.
    PutBack,
    /// Nothing was written, and this is why (`Refusal::words`).
    Refused(String),
}

pub(in crate::chat_ui) struct AgentSheet {
    theme: Theme,
    mono: SharedString,
    /// Over the agent's own screen and not over a Thread: what is edited in a file reaches the next start, and not the next Thread.
    screen: bool,
    facts: Facts,
    /// The folder the Thread or the pane works in, where the rules are read: the page is read again from it after a write.
    project: PathBuf,
    /// The last thing done to each row that has controls, by the key's id: what its line says, and what Undo puts back.
    said: Vec<(&'static str, Said)>,
    /// What the Thread under the sheet holds for the keys that its own chips stand against, by the key's id (`Facts::thread_uses`), as it was when the sheet
    /// opened: a control beside which it stands says `This Thread uses X`. Empty over an agent's own screen, which has no Thread.
    uses: Vec<(&'static str, String)>,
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
    fn new(theme: Theme, mono: SharedString, facts: Facts, project: PathBuf, screen: bool, uses: Vec<(&'static str, String)>, cx: &mut Context<Self>) -> Self {
        AgentSheet { theme, mono, screen, facts, project, said: Vec::new(), uses, focus: cx.focus_handle(), scroll: ScrollHandle::new(), room: Rc::new(Cell::new((0.0, 0.0))) }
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

    /// What stands at the foot: that nothing is written here, and when a file that is edited by hand takes effect; for a page that has controls,
    /// that a change is saved in the file and that what already runs keeps what it began with.
    fn foot(&self) -> String {
        let next = if self.screen { "the next start" } else { "the next Thread" };
        if self.facts.can_change() {
            let running = if self.screen { format!("{} keeps what it began with while it runs", self.facts.title) } else { "A Thread that is running keeps what it began with".to_string() };
            return format!("Changes here are saved in the file. {running}; {next} has them.");
        }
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
        // What the rows with controls say under them, when they say anything: `approval: Applies to the next Thread`.
        let says: Vec<String> = facts
            .settings
            .iter()
            .filter_map(|setting| {
                let mut words: Vec<String> = self.uses_line(setting.key.id).into_iter().collect();
                words.extend(self.lines_of(setting).into_iter().map(|(words, _)| words));
                (!words.is_empty()).then(|| format!("{}: {}", setting.key.id, words.join(" \u{b7} ")))
            })
            .collect();
        let says = if says.is_empty() { String::new() } else { format!(" | says [{}]", says.join("; ")) };
        let keys = self.keys_line().map(|words| format!(" | keys line: {words}")).unwrap_or_default();
        format!(
            "agent sheet {}: file {file} | settings [{}] | servers [{}] | rules [{}]{says}{keys} | foot: {}",
            facts.title,
            settings.join(", "),
            servers.join(", "),
            rules.join(", "),
            self.foot()
        )
    }
}

/// How the foot's doors look, as the folder's and the file's: the last door of a foot is its main one, a tone (`Secondary`), and the
/// folder's is a word (`Quiet`) only while the file's door stands after it. An agent with no file has the folder for its one door.
pub(super) fn door_kinds(has_file: bool) -> (widgets::Kind, widgets::Kind) {
    (if has_file { widgets::Kind::Quiet } else { widgets::Kind::Secondary }, widgets::Kind::Secondary)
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
pub(in crate::chat_ui) const OWN_NAMES: [&str; 17] = [
    "agent-sheet",
    "agent-title",
    "agent-close",
    "agent-customize",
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
        // The button of the head needs the room of its words beside the title and its line: a card that is narrower has no button, and the pane has the
        // palette's row instead.
        let header = self.header(width >= CUSTOMIZE_FROM, cx);
        let page = self.page(cx);
        let foot = self.foot_part(cx);
        // The frame of the anatomy has no padding of its own, and the three parts carry the sheet's: the head and the foot run the card's
        // width, and the page's scroll runs it too, so that its bar stands at the card's edge and not 16 points inside it.
        let card = anatomy::sheet_frame(&theme)
            .w(px(width))
            .h(px(height))
            .overflow_hidden()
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
            .child(foot);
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
    fn header(&self, wide: bool, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let title = format!("{} settings", self.facts.title);
        let close = named(
            controls::icon_button("agent-close", assets::CLOSE, theme)
                .on(Tone::Floating)
                .tip("Close", Some("Esc"))
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SheetEvent::Close))),
            || "agent-close".to_string(),
        );
        // The one place that shows what every agent can use, narrowed to this agent (`Customize`, build172). The title says whose sheet it is, so the
        // button need not: a button with the name (`Customize Claude Code...`) took the room of the line under the title.
        let customize = wide.then(|| {
            named(
                widgets::button("agent-customize", "Customize\u{2026}", widgets::Kind::Quiet, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| cx.emit(SheetEvent::Customize(this.facts.vendor)))),
                || "agent-customize".to_string(),
            )
        });
        let head = anatomy::head(&theme, title, [anatomy::sub(theme.text_dim).child("What it starts with, read from its own files.")]);
        div()
            .flex_none()
            .flex()
            .items_start()
            .gap(px(anatomy::GAP))
            .px(px(anatomy::SHEET_PAD))
            .pt(px(anatomy::SHEET_PAD))
            .pb(px(anatomy::GAP))
            .child(crate::welcome_ui::agent_tile(theme, self.facts.title, 32.0, None))
            .child(div().flex_1().min_w_0().child(named(head, || "agent-title".to_string())))
            .children(customize)
            .child(close)
    }

    /// The foot of the card: what the sheet says of itself, and under it the doors, at the bottom right with the main one last
    /// (`anatomy::foot`). It runs the card's width and ends where the card does (`agent-foot`), so it carries the padding that the frame
    /// does not.
    fn foot_part(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let note = anatomy::sub(theme.text_faint).child(SharedString::from(self.foot()));
        named(
            div()
                .w_full()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(anatomy::GAP))
                .px(px(anatomy::SHEET_PAD))
                .pt(px(anatomy::GAP))
                .pb(px(anatomy::SHEET_PAD))
                .child(note)
                .child(self.doors(cx)),
            || "agent-foot".to_string(),
        )
        .into_any_element()
    }

    /// The doors, with the looks `door_kinds` gives them: the folder of the agent's files, a word, and the config file, which is the main one, a tone, and so stands last: the two
    /// recipes of a foot, in the library's own colours, which show on the card in both looks (a fill of the raised tone was lifted off the
    /// well the doors used to stand in, and is no ground at all on a white card). An agent with no settings file has no button for one, and
    /// then the folder is the foot's one door and its main one, a tone; a file that is not there yet has its button put by, and a folder
    /// that is not there has its.
    fn doors(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let can_open_file = self.facts.can_open_file();
        let can_open_folder = self.facts.folder_exists;
        let (folder_kind, file_kind) = door_kinds(self.facts.file.is_some());
        let open_file = self.facts.file.as_ref().map(|file| {
            let path = file.path.clone();
            named(
                widgets::button("agent-open-file", "Open config file", file_kind, theme)
                    .disabled(!can_open_file)
                    // The file is the person's to edit in the editor they have for text (as the settings' own link does), and the sheet goes:
                    // what it says is read when it is opened, so it is opened again to read the file as it is after the edit.
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        crate::files::open(&path, crate::files::Open::Text);
                        cx.emit(SheetEvent::Close);
                    })),
                || "agent-open-file".to_string(),
            )
            .into_any_element()
        });
        let folder = self.facts.folder.clone();
        let open_folder = named(
            widgets::button("agent-open-folder", "Open folder", folder_kind, theme)
                .disabled(!can_open_folder)
                .on_click(move |_: &ClickEvent, _, _| crate::files::open(&folder, crate::files::Open::Show)),
            || "agent-open-folder".to_string(),
        )
        .into_any_element();
        anatomy::foot([open_folder].into_iter().chain(open_file))
    }

    /// The small word that heads a part of the page: the label of the anatomy, with the room of a part above it.
    fn head(&self, words: impl Into<SharedString>, name: &'static str) -> AnyElement {
        named(div().w_full().flex_none().pt(px(anatomy::GAP)).child(anatomy::label(&self.theme, words)), move || name.to_string()).into_any_element()
    }

    /// A line of the page that is not a fact, on the page's one left edge.
    fn quiet_line(&self, words: impl Into<SharedString>, name: &'static str) -> AnyElement {
        named(anatomy::sub(self.theme.text_dim).w_full().flex_none().child(words.into()), move || name.to_string()).into_any_element()
    }

    /// A quiet line of the page with the door to the file at its end: what the page has no control for is set there. The button does what the
    /// foot's door does (the file opens in the editor for text and the sheet goes, to be read again when it is opened again), and it is put by while
    /// there is no file to open.
    fn file_line(&self, words: impl Into<SharedString>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let can_open = self.facts.can_open_file();
        let door = self.facts.file.as_ref().map(|file| {
            let path = file.path.clone();
            let name = format!("agent-sheet-{}-file", self.facts.vendor.spec().key);
            named(
                widgets::button(("agent-sheet-keys-file", 0usize), "Open file", widgets::Kind::Quiet, theme).disabled(!can_open).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    crate::files::open(&path, crate::files::Open::Text);
                    cx.emit(SheetEvent::Close);
                })),
                move || name,
            )
        });
        named(
            div().w_full().flex_none().flex().flex_wrap().items_center().gap_x(px(anatomy::GAP)).child(anatomy::sub(theme.text_dim).child(words.into())).children(door),
            || "agent-unset".to_string(),
        )
        .into_any_element()
    }

    /// Rows of a list in the card, `ROW_GAP` apart.
    fn list(rows: Vec<AnyElement>) -> AnyElement {
        div().w_full().flex_none().flex().flex_col().gap(px(anatomy::ROW_GAP)).children(rows).into_any_element()
    }

    fn page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut lines: Vec<AnyElement> = Vec::new();
        lines.push(self.head("Config file", "agent-head-file"));
        lines.push(self.file_block());
        let state = self.facts.file.as_ref().map(|file| &file.state);
        let unreadable = matches!(state, Some(FileState::Unreadable(_)));
        let no_file = matches!(state, Some(FileState::Missing));
        // A page that writes offers its controls for every key of the card that is written, set in the file or not (a key that is not set is on
        // its default, and the control says `Default`); a file that is not there yet is made by the first press, in a folder that is.
        let offers = self.facts.can_change();
        if !self.facts.settings.is_empty() && (!no_file || offers) {
            lines.push(self.head("A new Thread starts with", "agent-head-settings"));
            let (mut shown, mut left): (usize, Vec<Setting>) = (0, Vec::new());
            for (at, setting) in self.facts.settings.clone().iter().enumerate() {
                if offers && setting.key.kind.is_written() {
                    lines.push(self.control_row(at, setting, cx));
                    shown += 1;
                } else if setting.shown.is_some() {
                    lines.push(self.row(at, setting));
                    shown += 1;
                } else {
                    left.push(setting.clone());
                }
            }
            let names: Vec<&str> = left.iter().map(|setting| setting.key.label).collect();
            let title = self.facts.title;
            if let Some(words) = self.keys_line() {
                lines.push(self.file_line(words, cx));
            } else if !left.is_empty() {
                let words = if shown == 0 {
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
            if count > 0 {
                lines.push(Self::list(self.facts.servers.iter().enumerate().map(|(at, server)| self.server_row(at, server)).collect()));
            }
            for note in self.facts.servers_notes.clone() {
                lines.push(self.quiet_line(format!("Not read: {note}"), "agent-servers-note"));
            }
        }
        lines.push(self.head("Rules it reads", "agent-head-rules"));
        if self.facts.rules.is_empty() {
            lines.push(self.quiet_line(self.facts.rules_hint, "agent-no-rules"));
        }
        if !self.facts.rules.is_empty() {
            lines.push(Self::list(self.facts.rules.iter().enumerate().map(|(at, rule)| self.rule_row(at, rule)).collect()));
        }
        let list = div()
            .id("agent-page")
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(anatomy::SHEET_PAD))
            .pb(px(anatomy::GAP))
            .flex()
            .flex_col()
            .gap(px(anatomy::GAP))
            .children(lines);
        named(widgets::scrolling(list, &self.scroll), || "agent-page".to_string()).into_any_element()
    }

    /// The file: where it is and what is there, in a sunken well that stands at the page's left edge. The doors are the foot's.
    fn file_block(&mut self) -> AnyElement {
        let theme = self.theme;
        let mono = self.mono.clone();
        let title = self.facts.title;
        let (path_line, state_line, state_ink, format) = match &self.facts.file {
            Some(file) => {
                let (words, ink) = state_words(&file.state, title, &theme);
                (file.label.clone(), words, ink, Some(file.format.name()))
            }
            None => (self.facts.folder_label.clone(), format!("{title} has no settings file that Cursio knows of."), theme.text_dim, None),
        };
        let top = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(anatomy::GAP))
            .child(anatomy::sub(theme.text).flex_1().truncate().font_family(mono).child(SharedString::from(path_line)))
            .children(format.map(|name| anatomy::label(&theme, name).flex_none()));
        named(
            div()
                .w_full()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(anatomy::ROW_GAP))
                .p(px(anatomy::PAD))
                .rounded(px(anatomy::CORNER_IN))
                .tone(&theme, Tone::Sunken)
                .child(top)
                .child(named(anatomy::sub(state_ink).child(SharedString::from(state_line)), || "agent-file-state".to_string()))
                .children(
                    self.facts.file_notes.iter().map(|note| named(anatomy::sub(theme.text_dim).child(SharedString::from(note.clone())), || "agent-file-note".to_string())),
                ),
            || "agent-file".to_string(),
        )
        .into_any_element()
    }

    /// One setting that the file sets: its label over what the file says (a fact of the anatomy), and under that, quiet, what the key is
    /// for. At every width the same: there is no column of labels for a narrow card to give up.
    fn row(&self, at: usize, setting: &Setting) -> AnyElement {
        let theme = self.theme;
        let key = setting.key;
        let value = named(anatomy::sub(theme.text).child(SharedString::from(setting.shown.clone().unwrap_or_default())), move || format!("agent-value-{}", key.id));
        let words = div().flex().flex_col().child(value).child(anatomy::sub(theme.text_dim).child(key.about));
        named(div().id(("agent-row", at)).w_full().flex_none().child(anatomy::fact(anatomy::label(&theme, key.label), words)), move || format!("agent-row-{}", key.id))
            .into_any_element()
    }

    /// What the line under the rows of a page that writes says (`file_line`): the keys that no control writes are set in the file, so it names the ones
    /// that are not there yet, or, when all are, says that the rest is the file's. None for a page that does not write.
    fn keys_line(&self) -> Option<String> {
        if !self.facts.can_change() {
            return None;
        }
        let names: Vec<&str> = self.facts.settings.iter().filter(|setting| !setting.key.kind.is_written() && setting.shown.is_none()).map(|setting| setting.key.label).collect();
        Some(if names.is_empty() { "Other keys are set in the file.".to_string() } else { format!("Not in the file: {}. {} uses its own default for each.", names.join(", "), self.facts.title) })
    }

    /// What the Thread under the sheet holds for the key `id`, in words: `This Thread uses Default`. None where the Thread has no chip against the key.
    fn uses_line(&self, id: &str) -> Option<String> {
        self.uses.iter().find(|(held, _)| *held == id).map(|(_, name)| format!("This Thread uses {name}"))
    }

    /// What a row says under its control, each sentence with whether it is a refusal (drawn in red): what was done to the key last, and what the
    /// file holds that no control offers. A row of a page that has no controls says nothing.
    fn lines_of(&self, setting: &Setting) -> Vec<(String, bool)> {
        let key = setting.key;
        let mut lines = Vec::new();
        if !(self.facts.can_change() && key.kind.is_written()) {
            return lines;
        }
        let next = if self.screen { "the next start" } else { "the next Thread" };
        match self.said.iter().find(|(id, _)| *id == key.id).map(|(_, said)| said) {
            Some(Said::Wrote(_)) => lines.push((format!("Applies to {next}"), false)),
            Some(Said::PutBack) => lines.push((format!("Put back. Applies to {next}"), false)),
            Some(Said::Refused(words)) => lines.push((words.clone(), true)),
            None if setting.held == Held::Other => lines.push((format!("The file says {}; a choice here replaces it.", setting.shown.clone().unwrap_or_default()), false)),
            None => {}
        }
        lines
    }

    /// One setting that the page writes: its label over the control (the choices in a track, or a switch), the line of what the key is for, and, when
    /// there is something to say, the line under that, with `Undo` where there is a change to put back. A fact of the anatomy, as `row` is, so that a
    /// wide card and a narrow one are the same page.
    fn control_row(&self, at: usize, setting: &Setting, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let key = setting.key;
        let id = key.id;
        let base = format!("agent-sheet-{}-{id}", self.facts.vendor.spec().key);
        let control = match key.kind {
            KeyKind::Toggle => self.flip(at, setting, &base, cx),
            _ => self.track(at, setting, &base, cx),
        };
        // What the Thread under the sheet holds stands beside the control where there is room, and under it where there is not.
        let uses = self.uses_line(id).map(|text| {
            let name = format!("{base}-thread");
            named(anatomy::sub(theme.text_dim).child(SharedString::from(text)), move || name)
        });
        let beside = div().w_full().flex_none().flex().flex_wrap().items_center().gap_x(px(anatomy::GAP)).gap_y(px(anatomy::ROW_GAP)).child(control).children(uses);
        let mut words = div().flex().flex_col().gap(px(anatomy::ROW_GAP)).child(beside).child(anatomy::sub(theme.text_dim).child(key.about));
        let undoable = matches!(self.said.iter().find(|(held, _)| *held == id), Some((_, Said::Wrote(_))));
        for (line_at, (text, refused)) in self.lines_of(setting).into_iter().enumerate() {
            let ink = if refused { theme.danger } else { theme.text_dim };
            let undo = (undoable && line_at == 0).then(|| {
                named(
                    widgets::button(("agent-sheet-undo", at), "Undo", widgets::Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.undo(id, cx))),
                    { let name = format!("{base}-undo"); move || name },
                )
            });
            words = words.child(div().w_full().flex_none().flex().flex_wrap().items_center().gap_x(px(anatomy::GAP)).child(anatomy::sub(ink).child(SharedString::from(text))).children(undo));
        }
        named(div().id(("agent-row", at)).w_full().flex_none().child(anatomy::fact(anatomy::label(&theme, key.label), words)), move || format!("agent-row-{id}")).into_any_element()
    }

    /// The choices of a key that has words, in one track: `Default` (the key is not in the file) and then the card's words, the one that the file
    /// holds lit. The track is as wide as its choices and never wider than the room it has: where they do not all fit the last go onto a second line.
    fn track(&self, at: usize, setting: &Setting, base: &str, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let id = setting.key.id;
        let KeyKind::Pick(pick) = setting.key.kind else { return div().into_any_element() };
        let mut choices: Vec<(&'static str, &'static str, bool, Press)> = vec![("default", "Default", setting.held == Held::Unset, Press::Default)];
        choices.extend(pick.words.iter().map(|word| (word.value, word.shown, setting.held == Held::Word(word.value), Press::Word(word.value))));
        let track = controls::segmented(theme).flex_wrap().max_w_full().min_w_0().self_start().children(choices.into_iter().enumerate().map(|(ix, (value, label, lit, press))| {
            let name = format!("{base}-{value}");
            named(
                controls::segment(("agent-sheet-segment", at * 10 + ix), label, lit, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.press(id, press, cx))),
                move || name,
            )
        }));
        named(track, { let name = base.to_string(); move || name }).into_any_element()
    }

    /// The switch of a key that is on or off. A key that is not in the file shows the switch where Codex's own default stands, and says `Default`.
    fn flip(&self, at: usize, setting: &Setting, base: &str, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let id = setting.key.id;
        let held = setting.held;
        // The box is the height of a control, so that the press of a script and of a hand lands on the switch.
        let switch = named(
            div().id(("agent-switch-box", at)).h(px(controls::HIT)).flex().flex_none().items_center().child(
                Switch::new(("agent-sheet-switch", at))
                    .checked(held == Held::Flag(true))
                    .tab_stop(false)
                    .on_click(cx.listener(move |this, flipped: &bool, _, cx| this.press(id, Press::Flag(*flipped), cx))),
            ),
            { let name = base.to_string(); move || name },
        );
        div().flex().items_center().gap(px(anatomy::GAP)).child(switch).children((held == Held::Unset).then(|| anatomy::sub(theme.text_dim).child("Default"))).into_any_element()
    }

    /// The file and the path of a key that the page writes, and what the file holds there as the sheet last read it.
    fn target(&self, id: &'static str) -> Option<(PathBuf, &'static [&'static str], Held)> {
        let setting = self.facts.settings.iter().find(|setting| setting.key.id == id && setting.key.kind.is_written())?;
        let file = self.facts.file.as_ref()?.path.clone();
        Some((file, *setting.key.paths.first()?, setting.held))
    }

    /// A press on a control of the row `id`: the key is written at once, and the page reads the file again. Nothing is told to the agent: a Thread that
    /// runs keeps what it began with, and the next one has what the file says.
    fn press(&mut self, id: &'static str, press: Press, cx: &mut Context<Self>) {
        let Some((file, path, held)) = self.target(id) else { return };
        // The choice that is lit is what the file says already: a press on it changes nothing.
        let lit = match (press, held) {
            (Press::Default, Held::Unset) => true,
            (Press::Word(word), Held::Word(held)) => word == held,
            (Press::Flag(on), Held::Flag(held)) => on == held,
            _ => false,
        };
        if lit {
            return;
        }
        let vendor = self.facts.vendor;
        let done = match press {
            Press::Default => write::unset(vendor, &file, path),
            Press::Word(word) => write::set(vendor, &file, path, Put::Word(word)),
            Press::Flag(on) => write::set(vendor, &file, path, Put::Flag(on)),
        };
        self.settle(id, done.map(|done| done.changed.then_some(Said::Wrote(done.was))), cx);
    }

    /// `Undo`: the key goes back to what it held before the last change of this row, as the file spelled it.
    fn undo(&mut self, id: &'static str, cx: &mut Context<Self>) {
        let Some((file, path, _)) = self.target(id) else { return };
        let Some(Said::Wrote(was)) = self.said.iter().find(|(held, _)| *held == id).map(|(_, said)| said.clone()) else { return };
        let done = write::put_back(self.facts.vendor, &file, path, &was);
        self.settle(id, done.map(|_| Some(Said::PutBack)), cx);
    }

    /// What a write came to: the page shows the file as it is now (also after a refusal: the file may have changed under the sheet), and the row says
    /// what was done, or why nothing was.
    fn settle(&mut self, id: &'static str, outcome: Result<Option<Said>, Refusal>, cx: &mut Context<Self>) {
        let said = match outcome {
            Ok(said) => said,
            Err(refusal) => Some(Said::Refused(refusal.words(self.facts.title))),
        };
        if let Some(facts) = self.facts.read_again(&self.project) {
            self.facts = facts;
        }
        self.said.retain(|(held, _)| *held != id);
        self.said.extend(said.map(|said| (id, said)));
        cx.notify();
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
                .h(px(anatomy::ROW))
                .flex()
                .items_center()
                .gap(px(anatomy::GAP))
                .child(anatomy::sub(theme.text).flex_none().font_weight(FontWeight::MEDIUM).child(SharedString::from(name)))
                .child(anatomy::sub(theme.text_dim).flex_1().truncate().font_family(self.mono.clone()).child(SharedString::from(server.how.clone())))
                .child(anatomy::label(&theme, right).flex_none()),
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
                .h(px(anatomy::ROW))
                .flex()
                .items_center()
                .gap(px(anatomy::GAP))
                .child(
                    anatomy::sub(if skipped { theme.text_dim } else { theme.text })
                        .flex_1()
                        .truncate()
                        .font_family(self.mono.clone())
                        .child(SharedString::from(rule.label.clone())),
                )
                .child(anatomy::label(&theme, right).flex_none()),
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
        let vendor = crate::vendors::by_name(&self.terminal.read(cx).chat()?.who)?;
        vendor.spec().settings_sheet.map(|_| vendor)
    }

    /// Opens the sheet over this Thread: the files that are read are the agent's, under this home, and the rules are those of the
    /// Thread's folder. Nothing is written.
    pub(in crate::chat_ui) fn open_agent_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vendor) = self.sheet_vendor(cx) else { return };
        let project = self.agent_root(cx).or_else(|| std::env::current_dir().ok()).unwrap_or_default();
        let Some(facts) = Facts::read(vendor, &project) else { return };
        let (theme, mono) = (self.theme, self.mono.clone());
        let uses = self.terminal.read(cx).chat().map(|log| facts.thread_uses(&log.settings)).unwrap_or_default();
        let sheet = cx.new(|cx| AgentSheet::new(theme, mono, facts, project, false, uses, cx));
        let events = cx.subscribe_in(&sheet, window, |this, _, event: &SheetEvent, window, cx| match event {
            SheetEvent::Close => this.close_agent_sheet(window, cx),
            SheetEvent::Customize(vendor) => {
                this.close_agent_sheet(window, cx);
                cx.emit(super::ChatEvent::Customize(None, Some(*vendor)));
            }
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
    /// when the sheet is closed (by its cross, Esc, or the person going to the file to edit it), and `customize` what it does when the button
    /// of the head asks for Customize, narrowed to that agent.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn open<T: 'static>(
        theme: Theme,
        vendor: VendorId,
        project: PathBuf,
        config: &crate::config::Config,
        window: &mut Window,
        cx: &mut Context<T>,
        put_away: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
        customize: impl Fn(&mut T, VendorId, &mut Window, &mut Context<T>) + 'static,
    ) -> Option<Self> {
        let facts = Facts::read(vendor, &project)?;
        let mono = SharedString::from(config.font.family.clone());
        let sheet = cx.new(|cx| AgentSheet::new(theme, mono, facts, project, true, Vec::new(), cx));
        let events = cx.subscribe_in(&sheet, window, move |this, _, event: &SheetEvent, window, cx| match event {
            SheetEvent::Close => put_away(this, window, cx),
            SheetEvent::Customize(vendor) => customize(this, *vendor, window, cx),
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
