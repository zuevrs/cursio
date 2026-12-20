//! The dialog that brings another terminal's settings along. It lists the terminals that left settings on this Mac (by their
//! files being there: nothing is opened for that), and reads one only when a click says so, in the background. What it
//! shows is what would come along, what would be left behind and why, and anything worth a look first (the text cannot be
//! read on its own background). Import writes through the same writer as the Settings window, after copying the config
//! to a file of its own, and Undo import puts it back. What is read and written is `import.rs`, which has no window.

use crate::assets;
use crate::import::{self, Found, Imported, Palette, Source};
use crate::probe::{self, named};
use crate::theme::Theme;
use crate::welcome_ui::tail;
use crate::widgets::{self, Kind};
use crate::workspace::round_button;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    ClickEvent, Context, Div, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, ParentElement, Render, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement,
    Styled, Window, div, px,
};
use std::path::PathBuf;
use crate::design::{Form, Shaped};
use files::Files;

/// What the dialog asks of the window.
pub enum ImportEvent {
    /// It is to be put away.
    Close,
    /// An import was written, or taken back, or stopped part way after it had changed the config or a look: the config and the looks are to be read again.
    Changed,
    /// The person chose an agent to finish the keys: the line that starts its own screen and the brief that it is given as its first message. The
    /// window starts it in a new pane at the right of the one the person was in.
    AskAgent { command: String, brief: String },
    /// The person has no agent that can be asked, and wants to set one up.
    SetUpAgents,
}

impl EventEmitter<ImportEvent> for ImportView {}

const WIDTH: f32 = 600.0;

/// What the import reads, said under a file that it could not read (`build134_rex_small_words`, row 27 of Rex's 40 small things): only the
/// formats `import::load` really reads. Ghostty, WezTerm and Alacritty keep text that is read as UTF-8 (Alacritty's is TOML, or YAML when the
/// file ends in `.yml` or `.yaml`), Windows Terminal keeps JSON (its comments and trailing commas are allowed), and iTerm2 and Terminal.app keep a property
/// list, XML or binary (a binary one is turned into XML by macOS's `plutil`). `import_ui/reads_words_tests.rs` pins that it names every terminal of `Source::ALL`.
pub(crate) const READS: &str = tr_const!("Cursio reads the UTF-8 config files of Ghostty, WezTerm (Lua) and Alacritty (TOML or YAML), the JSON settings of Windows Terminal, and the XML or binary property lists of iTerm2 and Terminal.app.");

/// What was read of one terminal.
struct Read {
    source: Source,
    path: PathBuf,
    result: Result<Imported, String>,
}

/// What the last click on Import or Undo import did.
enum Outcome {
    Imported(Vec<String>),
    Undone(String),
    Failed(String),
}

pub struct ImportView {
    focus: FocusHandle,
    theme: Theme,
    /// The terminals that left settings, by their files being there.
    found: Vec<Found>,
    /// The terminal that is being read now.
    reading: Option<Source>,
    /// How many reads were asked for: an answer that is not of the last one is not wanted any more.
    asked: u64,
    read: Option<Read>,
    outcome: Option<Outcome>,
    /// Whether there is an import to take back.
    undoable: bool,
    scroll: ScrollHandle,
    /// The keys part: what the keys of other terminals come to (`keys_part`).
    keys: keys_part::KeysState,
}

impl ImportView {
    pub fn new(found: Vec<Found>, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let view = ImportView {
            focus: cx.focus_handle(),
            theme,
            found,
            reading: None,
            asked: 0,
            read: None,
            outcome: None,
            undoable: import::can_undo(),
            scroll: ScrollHandle::new(),
            keys: keys_part::KeysState::default(),
        };
        window.focus(&view.focus, cx);
        view
    }

    /// Which scheme the sheet is drawn in: the shell asks it to tell a sheet that wears the colours of a scheme sheet that is put away from one that wears another look.
    pub(crate) fn wears(&self) -> &'static str {
        self.theme.scheme
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.theme != theme {
            self.theme = theme;
            cx.notify();
        }
    }

    pub fn take_keyboard(&self, window: &mut Window, cx: &mut gpui_kit::App) {
        window.focus(&self.focus, cx);
    }

    /// Reads the settings of this terminal, in the background (a program may be asked to turn a file into text, and the
    /// window does not wait for it). Only a terminal that was found can be read, and only from where it was found.
    pub fn read_source(&mut self, source: Source, cx: &mut Context<Self>) {
        let Some(found) = self.found.iter().find(|found| found.source == source).cloned() else {
            return;
        };
        self.asked += 1;
        let asked = self.asked;
        self.reading = Some(source);
        self.outcome = None;
        let (path, home) = (found.path, crate::procinfo::home().unwrap_or_default());
        cx.spawn(async move |this, cx| {
            // On the background executor, which is where the window's own waiting work goes: a test steps it with the rest of the app, and
            // no thread of the dialog's own is left for a test to wait on.
            let from = path.clone();
            let result = cx.background_executor().spawn(async move { import::load(source, &from, &home) }).await;
            let _ = this.update(cx, |this, cx| this.heard(asked, Read { source, path, result }, cx));
        })
        .detach();
        cx.notify();
    }

    fn heard(&mut self, asked: u64, read: Read, cx: &mut Context<Self>) {
        if asked != self.asked {
            return;
        }
        self.reading = None;
        self.read = Some(read);
        // What is shown is read from its top.
        self.scroll = ScrollHandle::new();
        cx.notify();
    }

    /// Whether Import has something to write: what was read has something that comes along, and was not written yet.
    fn can_import(&self) -> bool {
        !matches!(self.outcome, Some(Outcome::Imported(_)))
            && self.reading.is_none()
            && matches!(&self.read, Some(Read { result: Ok(imported), .. }) if !imported.is_empty())
    }

    fn apply(&mut self, cx: &mut Context<Self>) {
        if !self.can_import() {
            return;
        }
        let Some(Read { result: Ok(imported), .. }) = &self.read else {
            return;
        };
        let before = Files::seen();
        match import::apply(imported) {
            Ok(applied) => {
                let mut lines = vec![tr_f!("Written to {}.", crate::install::shown(&applied.config))];
                match &applied.backup {
                    Some(backup) => lines.push(tr_f!("The settings file as it was is kept in {}.", crate::install::shown(backup))),
                    None => lines.push(tr!("There was no settings file before this one, so there is no copy to keep.").to_string()),
                }
                if applied.scheme_id.is_some() {
                    lines.push(tr_f!("The colors are a look of their own, \u{201c}{}\u{201d}, and it is chosen.", imported.scheme_name()));
                }
                self.outcome = Some(Outcome::Imported(lines));
                self.undoable = true;
                cx.emit(ImportEvent::Changed);
            }
            Err(problem) => {
                self.outcome = Some(Outcome::Failed(problem));
                // An import that stopped puts back what it wrote, and what it could not put back is on the disk: the window is told if the files are other than they were.
                if Files::seen() != before {
                    cx.emit(ImportEvent::Changed);
                }
            }
        }
        cx.notify();
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        if !self.undoable {
            return;
        }
        let before = Files::seen();
        match import::undo() {
            Ok(said) => {
                self.outcome = Some(Outcome::Undone(said));
                self.undoable = import::can_undo();
                cx.emit(ImportEvent::Changed);
            }
            Err(problem) => {
                self.outcome = Some(Outcome::Failed(problem));
                self.undoable = import::can_undo();
                // An undo puts the settings file back first and stops at the colours of a look when the disk is full: the settings are back and the window is to say so, and the
                // undo that is said again does the rest. One that stopped before it wrote anything leaves the files as they were, and the window is told nothing.
                if Files::seen() != before {
                    cx.emit(ImportEvent::Changed);
                }
            }
        }
        cx.notify();
    }

    /// What the dialog says, for tests.
    pub fn describe(&self) -> String {
        let mut out = String::from("import: open\n");
        if self.found.is_empty() {
            out.push_str("  found: nothing\n");
        }
        for found in &self.found {
            out.push_str(&format!("  found: {} ({})\n", found.source.word(), crate::install::shown(&found.path)));
        }
        if let Some(source) = self.reading {
            out.push_str(&format!("  reading: {}\n", source.word()));
        }
        if let Some(read) = &self.read {
            out.push_str(&format!("  read: {} ({})\n", read.source.word(), crate::install::shown(&read.path)));
            match &read.result {
                Err(problem) => out.push_str(&format!("    problem: {problem}\n    reads: {READS}\n")),
                Ok(imported) => {
                    for (label, value) in imported.comes() {
                        out.push_str(&format!("    comes: {label}: {value}\n"));
                    }
                    if imported.comes().is_empty() {
                        out.push_str("    comes: nothing\n");
                    }
                    for skipped in &imported.skipped {
                        out.push_str(&format!("    left: {}: {}\n", skipped.what, skipped.why));
                    }
                    for note in &imported.keybinds_note {
                        out.push_str(&format!("    left: {note}\n"));
                    }
                    for note in &imported.notes {
                        out.push_str(&format!("    note: {note}\n"));
                    }
                    for warning in &imported.warnings {
                        out.push_str(&format!("    warning: {warning}\n"));
                    }
                }
            }
        }
        match &self.outcome {
            Some(Outcome::Imported(lines)) => {
                for line in lines {
                    out.push_str(&format!("  imported: {line}\n"));
                }
            }
            Some(Outcome::Undone(said)) => out.push_str(&format!("  undone: {said}\n")),
            Some(Outcome::Failed(problem)) => out.push_str(&format!("  failed: {problem}\n")),
            None => {}
        }
        out.push_str(&self.keys_describe());
        out.push_str(&format!("  import: {}\n", if self.can_import() { "can be done" } else { "not offered" }));
        out.push_str(&format!("  undo: {}\n", if self.undoable { "can be done" } else { "nothing to undo" }));
        out
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => {
                cx.emit(ImportEvent::Close);
                cx.stop_propagation();
            }
            "enter" => {
                self.apply(cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    // ---- the pieces ----------------------------------------------------------

    fn section(&self, title: impl Into<SharedString>) -> Div {
        div()
            .flex_none()
            .pt(px(14.0))
            .pb(px(2.0))
            .text_size(px(11.5))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(self.theme.text_dim)
            .child(SharedString::from(title.into().to_uppercase()))
    }

    fn note(&self, text: impl Into<SharedString>, color: gpui_kit::Hsla) -> Div {
        div().flex_none().py(px(3.0)).text_size(px(12.0)).text_color(color).child(text.into())
    }

    fn rule(&self) -> Div {
        div().flex_none().h(px(1.0)).bg(self.theme.card_border)
    }

    fn body(&self) -> Stateful<Div> {
        div()
            .id("import-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(28.0))
            .pb(px(12.0))
            .flex()
            .flex_col()
    }

    /// A line of what comes along: what it is, and what it will be.
    fn line(&self, label: &'static str, value: String) -> Div {
        div()
            .flex_none()
            .py(px(3.0))
            .flex()
            .items_start()
            .gap(px(12.0))
            .child(
                div()
                    .flex_none()
                    .w(px(112.0))
                    .text_size(px(12.5))
                    .text_color(self.theme.text_dim)
                    .child(label),
            )
            .child(div().flex_1().min_w_0().text_size(px(12.5)).text_color(self.theme.text).child(SharedString::from(value)))
    }

    /// The colours as they will look: the background and the text, then the 16 of ANSI.
    fn swatches(&self, palette: &Palette) -> Div {
        let theme = self.theme;
        let square = |colour: import::Rgb| {
            let packed = (u32::from(colour[0]) << 16) | (u32::from(colour[1]) << 8) | u32::from(colour[2]);
            div()
                .flex_none()
                .size(px(18.0))
                .shaped(Form::Mark)
                .border_1()
                .border_color(theme.card_border)
                .bg(gpui_kit::rgb(packed))
        };
        div()
            .flex_none()
            .py(px(6.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(square(palette.bg))
            .child(square(palette.fg))
            .child(div().w(px(10.0)))
            .children(palette.ansi.iter().map(|colour| square(*colour)))
    }

    /// One terminal that left settings: what it is, where, and the click that reads them.
    fn source_row(&self, ix: usize, found: &Found, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let source = found.source;
        let read = self.read.as_ref().is_some_and(|read| read.source == source);
        let label = if self.reading == Some(source) {
            tr!("Reading\u{2026}")
        } else if read {
            tr!("Read again")
        } else {
            tr!("Read settings")
        };
        div()
            .flex_none()
            .min_h(px(44.0))
            .py(px(6.0))
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(crate::theme::medium())
                            .text_color(theme.text)
                            .child(source.title()),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(theme.text_dim)
                            .child(SharedString::from(tail(&crate::install::shown(&found.path), 60))),
                    ),
            )
            .child(named(
                widgets::button(("import-read", ix), label, if read { Kind::Quiet } else { Kind::Secondary }, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.read_source(source, cx))),
                move || format!("import-read-{}", source.word()),
            ))
    }

    /// What was read: what would come, what would not, and what is worth a look.
    fn read_section(&self, read: &Read) -> Div {
        let theme = self.theme;
        let mut column = div().flex_none().flex().flex_col();
        column = column.child(self.section(tr_f!("From {}", read.source.title())));
        match &read.result {
            // What could not be read, and then what can be: a person who pointed it at the wrong file knows what to point it at.
            Err(problem) => column.child(self.note(problem.clone(), theme.danger)).child(self.note(tr!(READS), theme.text_dim)),
            Ok(imported) => {
                let comes = imported.comes();
                if comes.is_empty() {
                    column = column.child(self.note(tr!("Nothing in it comes along: the file has none of what Cursio can take."), theme.text_dim));
                }
                let strip_after = swatches_after(&comes);
                for (at, (label, value)) in comes.into_iter().enumerate() {
                    column = column.child(self.line(label, value));
                    if let (Some(palette), true) = (&imported.colours, strip_after == Some(at)) {
                        column = column.child(self.swatches(palette));
                    }
                }
                for warning in &imported.warnings {
                    column = column.child(self.note(tr_f!("Look first: {warning}", warning = warning), theme.warn));
                }
                if !imported.skipped.is_empty() || !imported.keybinds_note.is_empty() {
                    column = column.child(self.section(tr!("Left behind")));
                    for skipped in &imported.skipped {
                        column = column.child(
                            div()
                                .flex_none()
                                .py(px(3.0))
                                .flex()
                                .flex_col()
                                .child(div().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(skipped.what.clone())))
                                .child(div().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(skipped.why.clone()))),
                        );
                    }
                    for note in &imported.keybinds_note {
                        column = column.child(self.note(note.clone(), theme.text_dim));
                    }
                }
                for note in &imported.notes {
                    column = column.child(self.note(tr_f!("Note: {note}", note = note), theme.text_dim));
                }
                column
            }
        }
    }

    fn outcome_section(&self) -> Option<Div> {
        let theme = self.theme;
        let outcome = self.outcome.as_ref()?;
        let mut column = div().flex_none().flex().flex_col();
        match outcome {
            Outcome::Imported(lines) => {
                column = column.child(self.section(tr!("Done")));
                for line in lines {
                    column = column.child(self.note(line.clone(), theme.text));
                }
                column = column.child(self.note(tr!("Undo import puts the settings file back as it was."), theme.text_dim));
            }
            Outcome::Undone(said) => {
                column = column.child(self.section(tr!("Undone"))).child(self.note(said.clone(), theme.text));
            }
            Outcome::Failed(problem) => {
                column = column.child(self.section(tr!("It did not work"))).child(self.note(problem.clone(), theme.danger));
            }
        }
        Some(column)
    }
}

impl Focusable for ImportView {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ImportView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        probe::forget();
        let theme = self.theme;
        let viewport = window.viewport_size();
        let height = (f32::from(viewport.height) * 0.9).min(720.0);
        let mut sources = Vec::new();
        for (ix, found) in self.found.iter().enumerate() {
            if !sources.is_empty() {
                sources.push(self.rule());
            }
            sources.push(self.source_row(ix, found, cx));
        }
        let none = self.found.is_empty();
        let intro = if none {
            tr!(crate::os_words::system_words(tr_const!("No settings of another terminal were found on this Mac (Ghostty, WezTerm, iTerm2, Alacritty, Terminal.app).")))
        } else {
            tr!(crate::os_words::system_words(tr_const!("These terminals left settings on this Mac. Read shows what would come along; nothing changes until you press Import.")))
        };
        let body = self
            .body()
            .child(self.note(intro, theme.text_dim))
            .children(sources)
            .when_some(self.read.as_ref(), |body, read| body.child(self.read_section(read)))
            .when_some(self.outcome_section(), |body, outcome| body.child(outcome))
            .child(self.keys_part(cx));
        let can_import = self.can_import();
        let imported_now = matches!(self.outcome, Some(Outcome::Imported(_)));
        // Tab walks the stops of the dialog and no others: the ones of what it covers are not to be reached from it.
        div()
            .id("import")
            .focus_trap("import-trap", &self.focus)
            .key_context("Import")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .justify_center()
            .items_start()
            .pt(px((f32::from(viewport.height) * 0.05).max(24.0)))
            .bg(theme.scrim)
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
            .child(
                widgets::card_of(theme, crate::design::CARD)
                    .w(px(WIDTH))
                    .max_w(gpui_kit::relative(0.94))
                    .max_h(px(height))
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        cx.stop_propagation();
                    }))
                    .child(
                        div()
                            .flex_none()
                            .px(px(28.0))
                            .pt(px(22.0))
                            .pb(px(12.0))
                            .flex()
                            .items_start()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                            .text_color(theme.text_dim)
                                            .child(tr!("SETTINGS \u{b7} APPEARANCE")),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(21.0))
                                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child(tr!("Import from another terminal")),
                                    ),
                            )
                            .child(named(
                                round_button("import-x", assets::CLOSE, theme, 28.0)
                                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(ImportEvent::Close))),
                                || "import-x".to_string(),
                            )),
                    )
                    .child(div().h(px(1.0)).flex_none().bg(theme.overlay_border))
                    .child(widgets::scrolling(body, &self.scroll))
                    .child(div().h(px(1.0)).flex_none().bg(theme.overlay_border))
                    .child(
                        div()
                            .h(px(56.0))
                            .flex_none()
                            .px(px(28.0))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(11.5))
                                    .text_color(theme.text_dim)
                                    .child(tr!("The settings file is copied first")),
                            )
                            .when(self.undoable, |footer| {
                                footer.child(named(
                                    widgets::button("import-undo", tr!("Undo import"), Kind::Quiet, theme)
                                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.undo(cx))),
                                    || "import-undo".to_string(),
                                ))
                            })
                            .child(named(
                                widgets::button(
                                    "import-close",
                                    if imported_now { tr!("Done") } else { tr!("Close") },
                                    if imported_now || !can_import { Kind::Primary } else { Kind::Quiet },
                                    theme,
                                )
                                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(ImportEvent::Close))),
                                || "import-close".to_string(),
                            ))
                            .when(can_import, |footer| {
                                footer.child(named(
                                    widgets::button("import-apply", tr!("Import"), Kind::Primary, theme)
                                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.apply(cx))),
                                    || "import-apply".to_string(),
                                ))
                            }),
                    ),
            )
    }
}

/// Which of the lines of what comes the strip of the colours hangs under: the one named `Colours`, so it reads as that line's own. It hung under the
/// LAST line, which was `Colours` itself until the cursor's rows (b330) and the older ones (Scrollback, Option key, Copy on select) came after it.
fn swatches_after(comes: &[(&'static str, String)]) -> Option<usize> {
    comes.iter().position(|(label, _)| *label == "Colours")
}

#[cfg(all(test, feature = "offscreen"))]
mod keys_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod swatches_tests;
mod files;
#[cfg(test)]
mod files_tests;
#[cfg(all(test, feature = "offscreen"))]
mod undo_tests;
mod keys_part;
#[cfg(all(test, feature = "offscreen"))]
mod keys_part_tests;
// What the import says it reads, under a file that it could not read (`build134_rex_small_words`).
#[cfg(all(test, feature = "offscreen"))]
mod reads_words_tests;
