//! Moving some of the settings to another computer, or from one to this one, from Settings (General, More): one sheet for the file that is saved and the file that is read.
//!
//! `Export…` says which parts of the settings may go into a file (Appearance, Terminal and Shortcuts, each with how many it has), says what stays on this computer, and on the one press opens the system's
//! panel for a new file and writes it there. `Import…` opens the system's panel for a file, reads it as data (`settings_transfer::file`: nothing in it is run, opened or followed), and lists what it
//! would change, row by row, with what each setting is now and what it would be, what is in the way, and what the file has that this Cursio does not take. Nothing is written until the person
//! has ticked what they want and pressed `Apply`; a row that cannot be applied here says why and has no tick; a shortcut that comes over by changing Command for Control, or the other way, is
//! not ticked for them. What is written is checked against the file once more under the lock that every writer of `config.toml` takes (`settings_transfer::apply`), and is put back by `Undo`, which leaves
//! whatever was changed since.
//!
//! The window that is open takes up the new file by itself, as it takes up any change of the file from outside (`Shell::config_file_read`), so the sheet has nothing to tell it. The file it reads and
//! writes is the one that this window has (`config::config_path`), so a window that keeps its data apart from the person's own moves settings of its own.

use super::*;
use crate::design::card as anatomy;
use crate::settings_transfer::Platform;
use crate::settings_transfer::allow::{Left, Section};
use crate::settings_transfer::apply::{self, Fault};
use crate::settings_transfer::file::{self, Refusal};
use crate::settings_transfer::preview::{Preview, Row as Offered, What};
use std::path::{Path, PathBuf};

/// The title of the row of General, `More` (the name is two words and the line under it one: `calm.rs`), what is said under it and the words that find it.
pub(super) const TITLE: &str = tr_const!("Move settings");
pub(super) const ABOUT: &str = tr_const!("Export some settings to a file, or bring them in from another computer.");
pub(super) const WORDS: &str = "move transfer export import share copy settings preferences another computer mac windows file backup shortcuts keys theme font terminal";

/// The title of the sheet, whichever way it is opened.
const SHEET_TITLE: &str = tr_const!("Move settings");

/// How wide the sheet is: a little wider than the sheets of the agents, for the two values of a row.
const SHEET_WIDTH: f32 = 480.0;

/// The name that the panel proposes for the file.
const FILE_NAME: &str = "cursio-settings.toml";

/// How far the sheet has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Which parts of the settings go into the file.
    Export,
    /// The file was written.
    Exported,
    /// What a file would change, for the person to tick.
    Preview,
    /// The ticked rows were written.
    Applied,
    /// What the last transfer wrote was put back.
    Undone,
    /// Something cannot be done: the reason is said, and nothing was changed.
    Failed,
}

/// A part of the settings that the file may carry, and whether the person left it ticked.
struct Part {
    section: Section,
    count: usize,
    ticked: bool,
}

/// What a file that was written holds.
struct Saved {
    name: String,
    carried: usize,
    left: Vec<Left>,
}

/// One open sheet.
pub(super) struct Sheet {
    /// Which sheet of the window this is: each one that is opened has the next number, so that what the system's panel answers late is for the sheet that asked it and for no other.
    id: u64,
    focus: FocusHandle,
    stage: Stage,
    parts: Vec<Part>,
    saved: Option<Saved>,
    preview: Option<Preview>,
    /// The name of the file that was read, as the window says it.
    file: String,
    applied: Option<apply::Applied>,
    undone: Option<apply::Undone>,
    /// Why nothing was done, in words.
    problem: String,
}

/// What the window keeps of the sheet.
#[derive(Default)]
pub(super) struct Transfer {
    sheet: Option<Sheet>,
    /// The settings file and the folder of the way back that a test of the window gave the sheet, so that it never reads or writes the files of whoever runs the tests; none is the window's own.
    files: Option<(PathBuf, PathBuf)>,
    /// How many sheets the window has opened (`Sheet::id`).
    opened: u64,
}

impl Transfer {
    /// Whether the sheet is open.
    pub(super) fn is_open(&self) -> bool {
        self.sheet.is_some()
    }

    /// The settings file that the sheet moves settings to and from.
    fn config_file(&self) -> PathBuf {
        self.files.as_ref().map_or_else(config::config_path, |(file, _)| file.clone())
    }

    /// The folder where the sheet keeps how to put back what it wrote.
    fn way_back(&self) -> PathBuf {
        self.files.as_ref().map_or_else(config::data_dir, |(_, folder)| folder.clone())
    }

    /// Gives the sheet a settings file and a folder of its own to work in.
    #[cfg(test)]
    pub(super) fn in_files(&mut self, config_file: PathBuf, way_back: PathBuf) {
        self.files = Some((config_file, way_back));
    }
}

/// What a person who opened the file in a window reads of its name: whole letters, and not long.
pub(super) fn name_of(path: &Path) -> String {
    let name = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
    let cut = crate::graphemes::head(&name, 48);
    let mut shown: String = cut.chars().map(|ch| if ch.is_control() { '?' } else { ch }).collect();
    if cut.len() < name.len() {
        shown.push('\u{2026}');
    }
    shown
}

/// Whether `path` is this computer's own settings file: the file that is saved must never be written over it.
fn is_the_settings_file(path: &Path, own: &Path) -> bool {
    match (std::fs::canonicalize(path), std::fs::canonicalize(own)) {
        (Ok(one), Ok(other)) => one == other,
        _ => path == own,
    }
}

/// The words of a file that could not be made from this computer's own settings: its own mistake is the person's to put right, whatever the file.
fn own_file_words(refusal: Refusal) -> String {
    match refusal {
        Refusal::Unreadable { line: Some(line) } => tr_f!("Your settings file has a mistake at line {line}. Nothing can be saved from it until that is put right", line = line),
        Refusal::Unreadable { line: None } => tr!("Your settings file has a mistake. Nothing can be saved from it until that is put right").to_string(),
        other => other.words(),
    }
}

/// Whether the rows that are ticked set shortcuts: the shortcuts are then not what the Keyboard page last left, and the Undo that its row still offers would write over them.
fn sets_keys(preview: &Preview) -> bool {
    preview.selected().any(|row| matches!(row.what, What::Keys { .. }))
}

/// The file of the parts picked, made from this computer's settings as they are now.
fn made_from_here(config_file: &Path, picked: &[Section]) -> Result<file::Made, String> {
    let text = apply::read_destination(config_file)?;
    file::export(text.as_deref(), Platform::here(), picked).map_err(own_file_words)
}

/// A kind of computer in the words of a sentence that says where a file was written.
fn computer_words(platform: Platform) -> &'static str {
    match platform {
        Platform::Mac => tr!("a Mac"),
        Platform::Windows => tr!("Windows"),
    }
}

/// How many a part has, in its own word.
fn count_words(section: Section, count: usize) -> String {
    match section {
        Section::Keys => tr_n!(count, "{n} shortcut", "{n} shortcuts"),
        _ => tr_n!(count, "{n} setting", "{n} settings"),
    }
}

/// What was left out of a file, by name and no longer than a line: the names that the file may be asked about, and how many more there were.
fn left_names(left: &[Left]) -> String {
    let shown: Vec<String> = left.iter().take(4).map(Left::name).collect();
    let rest = left.len().saturating_sub(shown.len());
    if rest == 0 { shown.join(", ") } else { tr_n!(rest, "{names} and {n} more", "{names} and {n} more", names = shown.join(", ")) }
}

// ---- the row and what a press does -------------------------------------------------------------------------------------------------------

impl SettingsView {
    /// The row of General, `More`: its two buttons open the sheet of what is saved and the panel for the file to read.
    pub(super) fn transfer_item(&self, cx: &mut Context<Self>) -> Item {
        let export = named(
            widgets::button("transfer-export", tr!("Export\u{2026}"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.transfer_open_export(window, cx))),
            || "transfer-export".to_string(),
        );
        let import = named(
            widgets::button("transfer-import", tr!("Import\u{2026}"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.transfer_ask_for_file(window, cx))),
            || "transfer-import".to_string(),
        );
        self.row(tr!(TITLE), tr!(ABOUT), WORDS, div().flex().items_center().gap(px(controls::XS)).child(export).child(import))
    }

    fn transfer_blank(&mut self, cx: &mut Context<Self>) -> Sheet {
        self.transfer.opened += 1;
        Sheet {
            id: self.transfer.opened,
            focus: cx.focus_handle(),
            stage: Stage::Export,
            parts: Vec::new(),
            saved: None,
            preview: None,
            file: String::new(),
            applied: None,
            undone: None,
            problem: String::new(),
        }
    }

    /// Puts a sheet over the page and gives it the keyboard.
    fn transfer_show(&mut self, sheet: Sheet, window: &mut Window, cx: &mut Context<Self>) {
        let focus = sheet.focus.clone();
        self.transfer.sheet = Some(sheet);
        window.focus(&focus, cx);
        cx.notify();
    }

    /// `Export…`: the sheet that says what could go into a file, with how many of each. Nothing is written.
    pub(super) fn transfer_open_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.transfer.is_open() {
            return;
        }
        let mut sheet = self.transfer_blank(cx);
        match made_from_here(&self.transfer.config_file(), &Section::ALL) {
            Ok(made) if made.counts.is_empty() => {
                sheet.stage = Stage::Failed;
                sheet.problem = tr!("None of the settings that can be moved is changed here, so there is nothing to save").to_string();
            }
            Ok(made) => sheet.parts = made.counts.iter().map(|(section, count)| Part { section: *section, count: *count, ticked: true }).collect(),
            Err(words) => {
                sheet.stage = Stage::Failed;
                sheet.problem = words;
            }
        }
        self.transfer_show(sheet, window, cx);
    }

    /// `Save…`: the system's panel for a new file (a script answers it with `answer_save`); what it answers is `transfer_saved_to`.
    fn transfer_ask_where(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(asking) = self.transfer.sheet.as_ref().filter(|sheet| sheet.stage == Stage::Export && sheet.parts.iter().any(|part| part.ticked)).map(|sheet| sheet.id) else {
            return;
        };
        let dir = crate::os_paths::home_var().map(std::path::PathBuf::from).filter(|dir| dir.is_dir()).unwrap_or_else(std::env::temp_dir);
        let asked = cx.prompt_for_new_path(&dir, Some(FILE_NAME));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(path))) = asked.await {
                // The panel may answer after the sheet that asked it was put away and another opened, which has parts ticked of its own: the place is for the first one only.
                let _ = this.update_in(cx, |this, _, cx| {
                    if this.transfer.sheet.as_ref().is_some_and(|sheet| sheet.id == asking) {
                        this.transfer_saved_to(&path, cx);
                    }
                });
            }
        })
        .detach();
    }

    /// The panel answered with a place for the file: the parts that are ticked are made from this computer's settings as they are now, and written there in one piece. The tests of the window and a
    /// script's `answer_save` come here.
    pub(super) fn transfer_saved_to(&mut self, path: &Path, cx: &mut Context<Self>) {
        let own = self.transfer.config_file();
        let Some(sheet) = self.transfer.sheet.as_mut().filter(|sheet| sheet.stage == Stage::Export) else { return };
        let picked: Vec<Section> = sheet.parts.iter().filter(|part| part.ticked).map(|part| part.section).collect();
        if picked.is_empty() {
            return;
        }
        let written = if is_the_settings_file(path, &own) {
            Err(tr!("That is this computer's own settings file, so nothing is written over it").to_string())
        } else {
            made_from_here(&own, &picked).and_then(|made| {
                crate::atomic_file::write(path, made.text.as_bytes(), crate::atomic_file::Mode::Usual)
                    .map_err(|error| tr_f!("The file was not saved: {why}", why = crate::io_words::why(&error)))?;
                Ok(made)
            })
        };
        match written {
            Ok(made) => {
                sheet.saved = Some(Saved { name: name_of(path), carried: made.carries(), left: made.left });
                sheet.stage = Stage::Exported;
            }
            Err(words) => {
                sheet.problem = words;
                sheet.stage = Stage::Failed;
            }
        }
        cx.notify();
    }

    /// `Import…`: the system's panel for a file of any name (a script answers it with `answer_paths`); what it answers is `transfer_file_chosen`. A panel that is closed with no file changes nothing.
    pub(super) fn transfer_ask_for_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.transfer.is_open() {
            return;
        }
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr!("Import").into()) });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| this.transfer_file_chosen(&path, window, cx));
            }
        })
        .detach();
    }

    /// A file was chosen: it is read as data within the bounds of a settings file, and compared with this computer's own. What it would change is listed, and nothing is written. The tests of the window and
    /// a script's `answer_paths` come here.
    pub(super) fn transfer_file_chosen(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if self.transfer.is_open() {
            return;
        }
        let mut sheet = self.transfer_blank(cx);
        sheet.file = name_of(path);
        let installed = crate::termfont::installed(cx);
        let fonts = (!installed.is_empty()).then_some(installed);
        let config_file = self.transfer.config_file();
        let previewed = file::read_path(path).map_err(|refusal| refusal.words()).and_then(|doc| {
            let own = apply::read_destination(&config_file)?;
            Preview::build(&doc, own.as_deref(), fonts)
        });
        match previewed {
            Ok(preview) => {
                sheet.preview = Some(preview);
                sheet.stage = Stage::Preview;
            }
            Err(words) => {
                sheet.problem = words;
                sheet.stage = Stage::Failed;
            }
        }
        self.transfer_show(sheet, window, cx);
    }

    /// A part of the file to save was ticked or unticked.
    fn transfer_toggle_part(&mut self, section: Section, on: bool, cx: &mut Context<Self>) {
        let Some(sheet) = self.transfer.sheet.as_mut().filter(|sheet| sheet.stage == Stage::Export) else { return };
        if let Some(part) = sheet.parts.iter_mut().find(|part| part.section == section) {
            part.ticked = on;
            cx.notify();
        }
    }

    /// A row of the preview was ticked or unticked. A row that cannot be applied, or that would take a key that another command has, stays as it was (`Preview::toggle`).
    fn transfer_toggle_row(&mut self, at: usize, on: bool, cx: &mut Context<Self>) {
        let Some(preview) = self.transfer.sheet.as_mut().filter(|sheet| sheet.stage == Stage::Preview).and_then(|sheet| sheet.preview.as_mut()) else { return };
        if preview.rows.get(at).is_some_and(|row| row.ticked != on) {
            preview.toggle(at);
            cx.notify();
        }
    }

    /// A row of the preview ticked or unticked by the name of its setting or command, as a press on its tick does.
    #[cfg(test)]
    pub(super) fn transfer_tick(&mut self, id: &str, on: bool, cx: &mut Context<Self>) {
        let at = self.transfer.sheet.as_ref().and_then(|sheet| sheet.preview.as_ref()).and_then(|preview| preview.rows.iter().position(|row| Self::transfer_id(row) == id));
        if let Some(at) = at {
            self.transfer_toggle_row(at, on, cx);
        }
    }

    /// The tick at the head of a part of the preview: every row of it that can be ticked, or none.
    fn transfer_toggle_section(&mut self, section: Section, on: bool, cx: &mut Context<Self>) {
        let Some(preview) = self.transfer.sheet.as_mut().filter(|sheet| sheet.stage == Stage::Preview).and_then(|sheet| sheet.preview.as_mut()) else { return };
        preview.set_section(section, on);
        cx.notify();
    }

    /// `Apply`: the ticked rows are written, after a last look at this computer's file (`apply::apply_in`).
    pub(super) fn transfer_apply(&mut self, cx: &mut Context<Self>) {
        let (config_file, way_back) = (self.transfer.config_file(), self.transfer.way_back());
        let Some(sheet) = self.transfer.sheet.as_mut().filter(|sheet| sheet.stage == Stage::Preview) else { return };
        let Some(preview) = sheet.preview.as_ref().filter(|preview| preview.ticked() > 0) else { return };
        match apply::apply_in(&config_file, &way_back, preview) {
            Ok(done) => {
                sheet.applied = Some(done);
                sheet.stage = Stage::Applied;
                if sets_keys(preview) {
                    self.keys_page.undo = None;
                }
            }
            Err(fault) => {
                sheet.problem = fault.words();
                sheet.stage = Stage::Failed;
            }
        }
        cx.notify();
    }

    /// `Undo`: what the last apply wrote is put back, except what was changed after it.
    pub(super) fn transfer_undo(&mut self, cx: &mut Context<Self>) {
        let (config_file, way_back) = (self.transfer.config_file(), self.transfer.way_back());
        let Some(sheet) = self.transfer.sheet.as_mut().filter(|sheet| sheet.stage == Stage::Applied) else { return };
        match apply::undo_in(&config_file, &way_back) {
            Ok(done) => {
                sheet.undone = Some(done);
                sheet.stage = Stage::Undone;
                if sheet.preview.as_ref().is_some_and(sets_keys) {
                    self.keys_page.undo = None;
                }
            }
            Err(Fault::NothingToUndo) => {
                sheet.problem = Fault::NothingToUndo.words();
                sheet.stage = Stage::Failed;
            }
            Err(fault) => {
                sheet.problem = fault.words();
                sheet.stage = Stage::Failed;
            }
        }
        cx.notify();
    }

    /// The sheet is put away, and the keyboard goes back to the page.
    fn transfer_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.transfer.sheet.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// Every key while the sheet is open is the sheet's: Escape puts it away, and the page behind hears none of the others. Whether a key was the sheet's.
    pub(super) fn transfer_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.transfer.sheet.is_none() {
            return false;
        }
        if event.keystroke.key == "escape" {
            self.transfer_close(window, cx);
        }
        true
    }

    /// What the window says of an open sheet, for the scripts: how far it is, what each part or row says and whether it is ticked, and how it ended. Only words of Cursio's own and names that were
    /// made safe to say (`allow::tidy`) are in it; nothing the file said is.
    pub(super) fn transfer_describe(&self) -> String {
        let Some(sheet) = self.transfer.sheet.as_ref() else { return String::new() };
        let mut out = format!("  transfer sheet: {:?}\n", sheet.stage).to_lowercase();
        let tick = |on: bool| if on { "ticked" } else { "unticked" };
        match sheet.stage {
            Stage::Export => {
                for part in &sheet.parts {
                    out.push_str(&format!("    part {}: {}; {}\n", part.section.word(), tick(part.ticked), part.count));
                }
            }
            Stage::Exported => {
                if let Some(saved) = &sheet.saved {
                    out.push_str(&format!("    saved: {}; carries {}; left out {}\n", saved.name, saved.carried, saved.left.len()));
                    for left in &saved.left {
                        out.push_str(&format!("    left out: {}\n", left.name()));
                    }
                }
            }
            Stage::Preview => {
                let Some(preview) = sheet.preview.as_ref() else { return out };
                out.push_str(&format!("    file: {}; from {}; here {}\n", sheet.file, preview.from.word(), preview.here.word()));
                for offer in &preview.rows {
                    let id = Self::transfer_id(offer);
                    out.push_str(&format!("    row {id}: {}; {}: {} -> {}\n", tick(offer.ticked), offer.title, offer.now, offer.next));
                    if let Some(why) = &offer.blocked {
                        out.push_str(&format!("      blocked: {why}\n"));
                    }
                    if !offer.meets.is_empty() {
                        out.push_str(&format!("      meets: {}\n", offer.meets.join(", ")));
                    }
                    for note in &offer.notes {
                        out.push_str(&format!("      note: {note}\n"));
                    }
                }
                out.push_str(&format!("    same: {}; not taken: {}; sets: {}\n", preview.same, preview.unsupported.len(), preview.ticked()));
                for left in &preview.unsupported {
                    out.push_str(&format!("    not taken: {}\n", left.name()));
                }
            }
            Stage::Applied => {
                if let Some(done) = &sheet.applied {
                    out.push_str(&format!("    applied: {}; copy kept: {}\n", done.rows, done.backup.is_some()));
                }
            }
            Stage::Undone => {
                if let Some(done) = &sheet.undone {
                    out.push_str(&format!("    put back: {}; left as changed since: {}\n", done.restored, done.kept));
                }
            }
            Stage::Failed => out.push_str(&format!("    problem: {}\n", sheet.problem)),
        }
        out
    }

    /// What a row of the preview is called to a script: the name of its setting in the file, or of its command.
    fn transfer_id(offer: &Offered) -> &'static str {
        match &offer.what {
            What::Setting { field, .. } => field.id,
            What::Keys { command, .. } => command.id,
        }
    }
}

// ---- what is drawn -----------------------------------------------------------------------------------------------------------------------

impl SettingsView {
    /// A button of the sheet, named for the tests and scripts that press it. The main one is lit while there is something to do and quiet while there is not.
    fn transfer_button(
        &self,
        id: &'static str,
        label: impl Into<SharedString>,
        kind: Kind,
        enabled: bool,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        named(
            widgets::button(id, label, kind, self.theme).disabled(!enabled).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| act(this, window, cx))),
            || id.to_string(),
        )
        .into_any_element()
    }

    /// A part of the file to save: its tick, its name, and how many it has.
    fn transfer_part(&self, part: &Part, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let section = part.section;
        let name = format!("transfer-part-{}", section.word());
        let tick = self.switched(
            SharedString::from(name.clone()).into(),
            name.clone(),
            part.ticked,
            move |this: &mut Self, now: bool, cx: &mut Context<Self>| this.transfer_toggle_part(section, now, cx),
            cx,
        );
        let words = div()
            .min_w_0()
            .flex_1()
            .child(anatomy::fact(anatomy::label(&theme, section.title()), anatomy::sub(theme.text_dim).child(SharedString::from(count_words(section, part.count)))));
        named(div().flex().items_start().gap(px(controls::SM)).child(tick).child(words), move || format!("transfer-row-{}", section.word())).into_any_element()
    }

    /// A row of the preview: its tick (a row that cannot be applied has none), its name, what it is now and what it would be, and under them what is in its way.
    fn transfer_offer(&self, at: usize, offer: &Offered, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let id = Self::transfer_id(offer);
        let mut lines: Vec<Div> = vec![anatomy::sub(theme.text_dim).child(SharedString::from(format!("{} \u{2192} {}", offer.now, offer.next)))];
        if let Some(why) = &offer.blocked {
            lines.push(anatomy::sub(theme.warn).child(SharedString::from(why.clone())));
        }
        if !offer.meets.is_empty() {
            lines.push(anatomy::sub(theme.warn).child(SharedString::from(tr_f!("Already used by {commands}", commands = offer.meets.join(", ")))));
        }
        for note in &offer.notes {
            lines.push(anatomy::sub(theme.text_faint).child(SharedString::from(note.clone())));
        }
        let tick = offer.can_tick().then(|| {
            let name = format!("transfer-tick-{id}");
            self.switched(
                SharedString::from(name.clone()).into(),
                name,
                offer.ticked,
                move |this: &mut Self, now: bool, cx: &mut Context<Self>| this.transfer_toggle_row(at, now, cx),
                cx,
            )
        });
        let words = div().min_w_0().flex_1().child(anatomy::fact(anatomy::label(&theme, SharedString::from(offer.title.clone())), div().flex().flex_col().children(lines)));
        named(div().flex().items_start().gap(px(controls::SM)).children(tick).child(words), move || format!("transfer-row-{id}")).into_any_element()
    }

    /// The head of a part of the preview, with the tick that takes all of its rows or none.
    fn transfer_section_head(&self, section: Section, preview: &Preview, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let all = preview.rows.iter().filter(|row| row.section == section && row.can_tick()).all(|row| row.ticked);
        let name = format!("transfer-section-{}", section.word());
        let tick = self.switched(
            SharedString::from(name.clone()).into(),
            name,
            all,
            move |this: &mut Self, now: bool, cx: &mut Context<Self>| this.transfer_toggle_section(section, now, cx),
            cx,
        );
        div().flex().items_center().gap(px(controls::SM)).child(tick).child(anatomy::label(&theme, section.title())).into_any_element()
    }

    /// The card of the sheet: its head, what it says and shows, and its foot.
    fn transfer_body(&self, sheet: &Sheet, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let say = |ink: Hsla, text: &str| anatomy::sub(ink).child(SharedString::from(text.to_string()));
        let mut subs: Vec<Div> = Vec::new();
        let mut middle: Vec<AnyElement> = Vec::new();
        let mut buttons: Vec<AnyElement> = Vec::new();
        let close = |this: &Self, label: &'static str, cx: &mut Context<Self>| this.transfer_button("transfer-close", label, Kind::Secondary, true, cx, |this, window, cx| this.transfer_close(window, cx));
        match sheet.stage {
            Stage::Export => {
                subs.push(say(theme.text_dim, tr!("Choose what goes into the file.")));
                subs.push(say(theme.text_faint, tr!("Accounts, folders, projects, commands and programs stay on this computer.")));
                middle.extend(sheet.parts.iter().map(|part| self.transfer_part(part, cx)));
                buttons.push(self.transfer_button("transfer-cancel", tr!("Cancel"), Kind::Quiet, true, cx, |this, window, cx| this.transfer_close(window, cx)));
                let ready = sheet.parts.iter().any(|part| part.ticked);
                buttons.push(self.transfer_button("transfer-save", tr!("Save\u{2026}"), if ready { Kind::Primary } else { Kind::Secondary }, ready, cx, |this, window, cx| this.transfer_ask_where(window, cx)));
            }
            Stage::Exported => {
                if let Some(saved) = &sheet.saved {
                    subs.push(say(theme.ok, &tr_n!(saved.carried, "Saved {n} setting to {file}.", "Saved {n} settings to {file}.", file = saved.name)));
                    if !saved.left.is_empty() {
                        let words = tr_n!(saved.left.len(), "{n} entry was left out: {names}", "{n} entries were left out: {names}", names = left_names(&saved.left));
                        middle.push(named(say(theme.text_dim, &words), || "transfer-left".to_string()).into_any_element());
                    }
                }
                buttons.push(close(self, tr!("Done"), cx));
            }
            Stage::Preview => {
                let Some(preview) = sheet.preview.as_ref() else { return anatomy::sheet_frame(&theme) };
                subs.push(say(theme.text_dim, &tr_f!("From {file}, saved on {computer}.", file = sheet.file, computer = computer_words(preview.from))));
                if preview.rows.is_empty() {
                    middle.push(say(theme.text_dim, tr!("This computer already has everything in this file.")).into_any_element());
                } else {
                    subs.push(say(theme.text_faint, tr!("Nothing is changed until you press Apply. Untick what you do not want.")));
                    for section in Section::ALL {
                        if !preview.rows.iter().any(|row| row.section == section) {
                            continue;
                        }
                        middle.push(self.transfer_section_head(section, preview, cx));
                        middle.extend(preview.rows.iter().enumerate().filter(|(_, row)| row.section == section).map(|(at, row)| self.transfer_offer(at, row, cx)));
                    }
                }
                if preview.same > 0 {
                    let words = tr_n!(preview.same, "{n} setting is the same here already.", "{n} settings are the same here already.");
                    middle.push(named(say(theme.text_faint, &words), || "transfer-same".to_string()).into_any_element());
                }
                if !preview.unsupported.is_empty() {
                    let words = tr_n!(preview.unsupported.len(), "{n} entry in the file is not taken: {names}", "{n} entries in the file are not taken: {names}", names = left_names(&preview.unsupported));
                    middle.push(named(say(theme.text_faint, &words), || "transfer-not-taken".to_string()).into_any_element());
                }
                buttons.push(self.transfer_button("transfer-cancel", tr!("Cancel"), Kind::Quiet, true, cx, |this, window, cx| this.transfer_close(window, cx)));
                let ticked = preview.ticked();
                let go = if ticked == 0 { tr!("Apply").to_string() } else { tr_n!(ticked, "Apply {n} change", "Apply {n} changes") };
                buttons.push(self.transfer_button("transfer-apply", go, if ticked > 0 { Kind::Primary } else { Kind::Secondary }, ticked > 0, cx, |this, _, cx| this.transfer_apply(cx)));
            }
            Stage::Applied => {
                if let Some(done) = &sheet.applied {
                    subs.push(say(theme.ok, &tr_n!(done.rows, "Applied {n} change.", "Applied {n} changes.")));
                    if done.backup.is_some() {
                        subs.push(say(theme.text_faint, tr!("Your settings file as it was is kept beside it.")));
                    }
                    subs.push(say(theme.text_faint, tr!("Undo puts back what this changed, and leaves anything you changed after it.")));
                }
                buttons.push(self.transfer_button("transfer-undo", tr!("Undo"), Kind::Secondary, true, cx, |this, _, cx| this.transfer_undo(cx)));
                buttons.push(self.transfer_button("transfer-close", tr!("Done"), Kind::Primary, true, cx, |this, window, cx| this.transfer_close(window, cx)));
            }
            Stage::Undone => {
                if let Some(done) = &sheet.undone {
                    subs.push(say(theme.ok, &tr_n!(done.restored, "Put back {n} setting.", "Put back {n} settings.")));
                    if done.kept > 0 {
                        subs.push(say(theme.text_dim, &tr_n!(done.kept, "{n} was changed after the transfer and is left as it is.", "{n} were changed after the transfer and are left as they are.")));
                    }
                }
                buttons.push(close(self, tr!("Done"), cx));
            }
            Stage::Failed => {
                subs.push(say(theme.danger, &sheet.problem));
                buttons.push(close(self, tr!("Close"), cx));
            }
        }
        // The head and the foot keep their places and the middle scrolls: a preview is taller than the card in the least window the settings are made at.
        anatomy::sheet_frame(&theme)
            .min_h_0()
            .gap(px(controls::MD))
            .p(px(anatomy::SHEET_PAD))
            .child(anatomy::head(&theme, tr!(SHEET_TITLE), subs).flex_none())
            .children((!middle.is_empty()).then(|| {
                named(
                    div().id("transfer-scroll").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().gap(px(anatomy::GAP)).children(middle),
                    || "transfer-scroll".to_string(),
                )
            }))
            .children((!buttons.is_empty()).then(|| anatomy::foot(buttons).flex_none()))
    }

    /// The open sheet over the whole window, on the scrim that takes the press and the keyboard: the card, which the keys of the window do not reach (`transfer_key`).
    pub(super) fn transfer_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let sheet = self.transfer.sheet.as_ref()?;
        let theme = self.theme;
        let body = self.transfer_body(sheet, cx);
        Some(
            named(
                div()
                    .id("transfer-sheet")
                    // The sheet holds Tab (`focus_trap`): its stops go round, and the stops of the page behind it, which nobody can see, are never reached.
                    .focus_trap("transfer-trap", &sheet.focus)
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .flex()
                    .justify_center()
                    .items_center()
                    .bg(theme.scrim)
                    // A press beside the card puts it away. `prevent_default`, for the reason that the sheet of the agents says: the root of the sheet tracks a focus handle, and GPUI gives the
                    // focus to such an element after its listeners ran, so the keyboard that `transfer_close` puts back into the page would go into the handle of the sheet that is gone.
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            this.transfer_close(window, cx);
                        }),
                    )
                    .child(widgets::arrive(
                        div()
                            .w(px(SHEET_WIDTH))
                            .max_w(gpui_kit::relative(0.94))
                            .max_h(gpui_kit::relative(0.94))
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                            .child(body),
                        "transfer-card",
                    )),
                || "transfer-sheet".to_string(),
            )
            .into_any_element(),
        )
    }
}
