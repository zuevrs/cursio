//! Hybrid bottom prompt bar for terminal panes (`Command::TogglePromptBar`).
//!
//! Provides a toggleable native multiline GPUI editor (`TextareaState`) at the bottom of a terminal
//! pane (`probe::named`: `term-prompt-bar`) with:
//! - 1-click mode switch (`probe::named`: `term-prompt-mode`) between running in the shell (`$`)
//!   and adding to the coding agent's prompt (`@`),
//! - `@file` mention completion against the pane's working directory,
//! - shell history search and recall (`↑` / `↓`).

use crate::whole_letters::WholeLetters as _;
use crate::controls::{self, FieldState};
use crate::design::{self, Lit, Surface as _, Tone};
use crate::history;
use crate::probe;
use crate::scale::px;
use crate::terminal::Terminal;
use crate::theme::Theme;
use crate::widgets;
use crate::workspace::glyph;
use gpui_kit::component::input::{Escape, InputEvent, MoveDown, MoveUp, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable as _,
    FontWeight, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    ParentElement, Render, SharedString, StatefulInteractiveElement as _, Styled, Subscription,
    Window, div,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use crate::design::{Form, Shaped};

/// Whether the prompt bar executes the input in the terminal's shell (`$`) or adds it to an agent's prompt (`@`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PromptMode {
    #[default]
    Shell,
    Agent,
}

impl PromptMode {
    pub fn toggle(self) -> Self {
        match self {
            PromptMode::Shell => PromptMode::Agent,
            PromptMode::Agent => PromptMode::Shell,
        }
    }

    /// What the mode is called, with its mark: the words of the tooltip of the mark at the start of the line.
    pub fn badge(self) -> &'static str {
        match self {
            PromptMode::Shell => tr!("$ Shell"),
            PromptMode::Agent => tr!("@ Agent"),
        }
    }

    /// The mark at the start of the line.
    pub fn glyph(self) -> &'static str {
        match self {
            PromptMode::Shell => "$",
            PromptMode::Agent => "@",
        }
    }

    /// What clicking the mark does, and what the keys of the line are: the second line of its tooltip.
    pub fn switch_hint(self) -> &'static str {
        match self {
            PromptMode::Shell => tr!("Ask the agent \u{b7} \u{2191}\u{2193} history \u{b7} @ a file"),
            PromptMode::Agent => tr!("Run in the shell \u{b7} \u{2191}\u{2193} history \u{b7} @ a file"),
        }
    }

    /// What the button that follows a typed line says. The shell runs the line; an agent is only given it: the words land on its prompt
    /// (`Workspace::ask_agent_with`, nothing is sent), which is the act with the one name.
    pub fn action_label(self) -> &'static str {
        match self {
            PromptMode::Shell => tr!("Run"),
            PromptMode::Agent => tr!(super::card::ADD_TO_PROMPT),
        }
    }

    /// The picture on that button: the arrow for a line that is run, the plus for words that are added to a prompt (the arrow says a
    /// message has left, and none does).
    pub fn action_icon(self) -> &'static str {
        match self {
            PromptMode::Shell => crate::assets::SEND,
            PromptMode::Agent => super::card::ADD_ICON,
        }
    }

    /// What the empty line says: what it is for, in as few words as there are.
    pub fn placeholder(self) -> &'static str {
        match self {
            PromptMode::Shell => tr!("Run a command"),
            PromptMode::Agent => tr!("Ask the agent"),
        }
    }
}

pub enum PromptBarEvent {
    Close,
    SendToAgent(String),
}

impl EventEmitter<PromptBarEvent> for PromptBar {}

/// Extracts the trailing `@<query>` mention token from `text`, returning `(byte_start_of_at, query)`.
pub fn extract_at_mention(text: &str) -> Option<(usize, &str)> {
    let at_pos = text.rfind('@')?;
    if at_pos > 0 {
        let prev = text[..at_pos].chars().next_back()?;
        if !prev.is_whitespace() {
            return None;
        }
    }
    let query = &text[at_pos + 1..];
    if query.chars().any(char::is_whitespace) {
        return None;
    }
    Some((at_pos, query))
}

/// Completes `@file` mentions against `files`, ranking prefix and filename matches ahead of substring matches.
pub fn complete_file_mentions(query: &str, files: &[String], limit: usize) -> Vec<String> {
    if limit == 0 {
        return Vec::new();
    }
    // Both sides are put in the one form and the one case (`fold::lower`, b2727: a name that macOS wrote with a letter and its mark is found by the letter typed
    // as one, and the other way, and `гл` is the beginning of `Глава.md`, as everywhere a person looks for a word). The names have `/` between the folders: a `\`
    // typed on Windows is read as one.
    let q = crate::fold::lower(&crate::os_paths::with_slashes(query.trim()));
    let mut scored: Vec<(u8, usize, &String)> = files
        .iter()
        .filter_map(|path| {
            let lower = crate::fold::lower(path);
            if q.is_empty() {
                return Some((3, path.len(), path));
            }
            let file_name = crate::fold::lower(crate::os_paths::last_part(path));
            if file_name.starts_with(&q) {
                Some((0, path.len(), path))
            } else if lower.starts_with(&q) {
                Some((1, path.len(), path))
            } else if file_name.contains(&q) {
                Some((2, path.len(), path))
            } else if lower.contains(&q) {
                Some((3, path.len(), path))
            } else {
                None
            }
        })
        .collect();
    scored.sort_by(|a, b| (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)));
    scored.into_iter().take(limit).map(|(_, _, p)| p.clone()).collect()
}

/// Replaces the active `@<query>` mention at the end of `text` with `chosen_path`.
pub fn apply_at_mention(text: &str, chosen_path: &str, mode: PromptMode) -> String {
    if chosen_path.chars().any(|ch| ch.is_ascii_control()) {
        return text.to_string();
    }
    let Some((at_pos, _)) = extract_at_mention(text) else {
        return text.to_string();
    };
    let prefix = &text[..at_pos];
    match mode {
        PromptMode::Agent => format!("{prefix}@{chosen_path} "),
        PromptMode::Shell => {
            let Some(quoted) = crate::view::shell_quote(chosen_path) else {
                return text.to_string();
            };
            format!("{prefix}{quoted} ")
        }
    }
}

/// Filters command history entries (ordered newest-first) matching `query` (case-insensitive).
pub fn search_history(query: &str, entries: &[String], limit: usize) -> Vec<String> {
    if limit == 0 {
        return Vec::new();
    }
    let q = crate::fold::lower(query.trim());
    let mut out = Vec::new();
    for entry in entries {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            continue;
        }
        if (q.is_empty() || crate::fold::lower(trimmed).contains(&q))
            && !out.iter().any(|seen: &String| seen == trimmed)
        {
            out.push(trimmed.to_string());
            if out.len() >= limit {
                break;
            }
        }
    }
    out
}

/// How many of the lines that were sent from a bar it keeps for the Up key, the newest of them. Up reaches the last hundred lines that match what was typed
/// (`search_history`), and the history of the shell (`history::Cache`) holds what is older.
const MOST_RECALLED: usize = 500;

/// How many bytes of them it keeps. A line that is longer than this (a file that was pasted into the bar) is sent and not kept for Up, since every press of the
/// key reads each line that is kept.
const MOST_RECALLED_BYTES: usize = 1 << 20;

/// Puts `line`, which was just sent, at the end of `lines`, the ones that were sent from the bar, oldest first. A pane stays open for weeks and the bar sends a
/// line for each prompt, so the oldest go once there are more than `MOST_RECALLED` of them or they weigh more than `MOST_RECALLED_BYTES`.
fn remember(lines: &mut Vec<String>, line: String) {
    if line.len() > MOST_RECALLED_BYTES {
        return;
    }
    lines.push(line);
    let mut bytes: usize = lines.iter().map(String::len).sum();
    let mut oldest = 0;
    while lines.len() - oldest > MOST_RECALLED || bytes > MOST_RECALLED_BYTES {
        bytes -= lines[oldest].len();
        oldest += 1;
    }
    lines.drain(..oldest);
}

/// The key that the words of the bar of the pane `pane` are kept under. A pane of this Mac is kept by its number alone, as it always was; a pane of a Computer by the Computer's name
/// first: every server numbers its panes from 1, so pane 7 of a Computer and pane 7 of this Mac are two panes, and the words of one were read, kept and let go of as the other's.
fn pane_key(computer: Option<&str>, pane: u32) -> String {
    match computer {
        Some(computer) => format!("prompt-pane:{computer}:{pane}"),
        None => format!("prompt-pane:{pane}"),
    }
}

/// The key that the words kept for a folder are under, where a pane has none of its own: the folder of a Computer is that Computer's, so `/home/me/app` on two Computers, or on one and
/// on this Mac, are different folders that happen to be called the same.
fn folder_key(computer: Option<&str>, folder: &Path) -> String {
    match computer {
        Some(computer) => format!("prompt-cwd:{computer}:{}", folder.display()),
        None => format!("prompt-cwd:{}", folder.display()),
    }
}

pub struct PromptBar {
    terminal: Entity<Terminal>,
    editor: Entity<TextareaState>,
    theme: Theme,
    mode: PromptMode,
    history_cache: Option<Arc<history::Cache>>,
    local_history: Vec<String>,
    history_index: Option<usize>,
    draft_before_history: String,
    cached_cwd: Option<PathBuf>,
    project_files: Vec<String>,
    /// The read of the folder's files (`refresh_project_files`) while it goes on: it is on a thread of its own, and a bar that is let go of or a pane that went to another folder drops it.
    reading_files: Option<gpui_kit::Task<()>>,
    completions: Vec<String>,
    selected_completion: usize,
    draft_task: Option<gpui_kit::Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl PromptBar {
    pub fn new(
        terminal: Entity<Terminal>,
        theme: Theme,
        history_cache: Option<Arc<history::Cache>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mode = PromptMode::Shell;
        let editor = cx.new(|cx| {
            TextareaState::new(window, cx)
                .scroll_bounce(false)
                .auto_grow(1, 5)
                .placeholder(mode.placeholder())
        });
        let sub = cx.subscribe(&editor, |this, _, event: &InputEvent, cx| match event {
            InputEvent::Change => this.on_editor_changed(cx),
            InputEvent::Blur => this.draft_save_now(cx),
            _ => {}
        });
        // The end of the app waits for neither the pause in the typing nor the thread of the drafts: what was typed in the last moments is written, and what was asked of the thread is on the disk, before it ends.
        let quit = cx.on_app_quit(|this: &mut PromptBar, cx| {
            this.keep_words(cx);
            crate::scrollsave::settle_drafts();
            async {}
        });
        // The bar goes with its pane, and the keyboard may be in its editor then: the window is not left holding the editor as the place of it (`keyboard_let_go`).
        crate::keyboard_let_go::forget_when_let_go(window, cx, |bar: &PromptBar, window, cx| gpui_kit::Focusable::focus_handle(&bar.editor, cx).is_focused(window));
        let mut bar = PromptBar {
            terminal,
            editor,
            theme,
            mode,
            history_cache,
            local_history: Vec::new(),
            history_index: None,
            draft_before_history: String::new(),
            cached_cwd: None,
            project_files: Vec::new(),
            reading_files: None,
            completions: Vec::new(),
            selected_completion: 0,
            draft_task: None,
            _subscriptions: vec![sub, quit],
        };
        bar.refresh_project_files(cx);
        bar.draft_restore(window, cx);
        bar.focus(window, cx);
        bar
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        let fh: FocusHandle = self.editor.read(cx).focus_handle(cx);
        window.focus(&fh, cx);
    }

    pub fn has_focus(&self, window: &Window, cx: &App) -> bool {
        self.editor.read(cx).focus_handle(cx).is_focused(window)
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    pub fn toggle_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.mode = self.mode.toggle();
        let placeholder = self.mode.placeholder();
        self.editor
            .update(cx, |editor, cx| editor.set_placeholder(placeholder, window, cx));
        cx.notify();
    }

    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.editor.read(cx).value().to_string();
        let updated = format!("{current}{text}");
        self.editor
            .update(cx, |editor, cx| editor.set_value(updated, window, cx));
        self.draft_save_now(cx);
        self.on_editor_changed(cx);
    }

    /// The keys that the words of the bar are kept under: the number of the pane, then its folder, each of a Computer's panes under the Computer's name (`pane_key`, `folder_key`). Never the number that
    /// the pane had before a restart made it again (`revived_key`): the restart gives the numbers out from the start, so that number is another pane's now, and a bar that wrote its words there put them
    /// in the field of another.
    fn draft_keys(&self, cx: &App) -> Vec<String> {
        let term = self.terminal.read(cx);
        let computer = term.computer();
        let mut keys = vec![pane_key(computer.as_deref(), term.pane_id())];
        if let Some(cwd) = &term.cwd {
            keys.push(folder_key(computer.as_deref(), cwd));
        }
        keys
    }

    /// The key of the number that this pane had before a restart made it again (`Terminal::revive`), when that is not the number it has now: what the window before
    /// left there is looked for once (`draft_restore`) and never written to.
    fn revived_key(&self, cx: &App) -> Option<String> {
        let term = self.terminal.read(cx);
        term.revive.filter(|old| *old != term.pane_id()).map(|old| pane_key(term.computer().as_deref(), old))
    }

    /// The folder key is shared by other bars. Check this pane's own record before leaving.
    pub(super) fn save_for_update(&self, state: &std::path::Path, cx: &App) -> std::io::Result<()> {
        let words = self.editor.read(cx).value().to_string();
        if words.trim().is_empty() && self.draft_task.is_none() {
            return Ok(());
        }
        let keys = self.draft_keys(cx);
        if words.len() > crate::scrollsave::DRAFT_MAX_BYTES {
            return Err(std::io::ErrorKind::FileTooLarge.into());
        }
        crate::scrollsave::write_draft_in(state, &keys, &words)?;
        if crate::scrollsave::read_draft_in(state, &keys[..1]).as_deref() != Some(words.as_str()).filter(|s| !s.trim().is_empty()) {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        Ok(())
    }

    fn draft_save_now(&mut self, cx: &App) {
        let Some(state_dir) = crate::scrollsave::draft_state_dir() else {
            return;
        };
        let keys = self.draft_keys(cx);
        let value = self.editor.read(cx).value().to_string();
        let _ = crate::scrollsave::write_draft_in(&state_dir, &keys, &value);
    }

    /// The same words at a pause in the typing, written by the thread of the drafts (`scrollsave::later`): a busy disk does not hold the next key up.
    fn draft_save_later(&self, cx: &App) {
        let Some(state_dir) = crate::scrollsave::draft_state_dir() else {
            return;
        };
        let keys = self.draft_keys(cx);
        let value = self.editor.read(cx).value().to_string();
        crate::scrollsave::write_draft_later(state_dir, keys, value);
    }

    /// Writes the words now where the pause in the typing has not written them yet. The bar is let go of (Escape, its window) or the app ends before the pause is over, and the pause goes with
    /// the bar: what was typed in the last moments would else be gone. Where no pause is waiting nothing is written, and the words are as the last pause or the last save left them.
    pub fn keep_words(&mut self, cx: &App) {
        if self.draft_task.take().is_some() {
            self.draft_save_now(cx);
        }
    }

    /// A keystroke as the editor takes it, for tests: the words are in the editor, it says it changed, and the pause in the typing begins. Nothing is written until the pause is over.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn typed_apart(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.editor.update(cx, |editor, cx| editor.set_value(text, window, cx));
        self.on_editor_changed(cx);
    }

    fn draft_touch(&mut self, cx: &mut Context<Self>) {
        if self.draft_task.is_some() {
            return;
        }
        self.draft_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(300))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.draft_task = None;
                this.draft_save_later(cx);
            });
        }));
    }

    fn draft_restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editor.read(cx).value().trim().is_empty() {
            return;
        }
        let Some(state_dir) = crate::scrollsave::draft_state_dir() else {
            return;
        };
        let keys = self.draft_keys(cx);
        // The words under the number the pane has come first. A pane that has none finds what the window before left under the number it had: they go over to the
        // number it has now, and that key is let go of only once they are there (words that could not be written are not lost). The folder's words come last.
        let saved = crate::scrollsave::read_draft_in(&state_dir, &keys[..1]).or_else(|| {
            let old = self.revived_key(cx)?;
            let words = crate::scrollsave::read_draft_in(&state_dir, std::slice::from_ref(&old))?;
            if crate::scrollsave::write_draft_in(&state_dir, &keys[..1], &words).is_ok() {
                crate::scrollsave::clear_draft_in(&state_dir, &[old]);
            }
            Some(words)
        });
        if let Some(saved) = saved.or_else(|| crate::scrollsave::read_draft_in(&state_dir, &keys[1..])) {
            self.editor
                .update(cx, |editor, cx| editor.set_value(saved, window, cx));
        }
    }

    fn on_editor_changed(&mut self, cx: &mut Context<Self>) {
        self.draft_touch(cx);
        let value = self.editor.read(cx).value().to_string();
        if extract_at_mention(&value).is_some() {
            self.refresh_project_files(cx);
        }
        self.complete_mentions(cx);
        cx.notify();
    }

    /// The files that the `@` at the end of the field can name, from the list of the folder's files as it is now: none while it is being read.
    fn complete_mentions(&mut self, cx: &App) {
        let value = self.editor.read(cx).value().to_string();
        match extract_at_mention(&value) {
            Some((_, query)) => self.completions = complete_file_mentions(query, &self.project_files, 6),
            None => self.completions.clear(),
        }
        self.selected_completion = 0;
    }

    /// Reads the folder's files for what an `@` can name, when the pane is in a folder that was not read yet. The folder may be on a mount that does not answer, so it is read on a thread of its own
    /// (`read_later`) and the list is what it finds when it arrives; until then the list is empty, and a pane that goes to another folder lets the read of the first go.
    fn refresh_project_files(&mut self, cx: &mut Context<Self>) {
        let (cwd, on_a_computer) = {
            let term = self.terminal.read(cx);
            (term.cwd.clone(), term.computer().is_some())
        };
        if cwd == self.cached_cwd && (!self.project_files.is_empty() || self.reading_files.is_some()) {
            return;
        }
        self.cached_cwd = cwd.clone();
        self.project_files.clear();
        self.reading_files = None;
        // The folder of a pane of a Computer is on that Computer's disk: this Mac's folder of the same name is another folder, and its files are no files to `@`.
        let Some(root) = cwd.filter(|_| !on_a_computer) else {
            return;
        };
        let asked = root.clone();
        self.reading_files = Some(cx.spawn(async move |this, cx| {
            let files = crate::read_later::off_the_window(cx.background_executor(), move || collect_shallow_files(&root, 250)).await;
            this.update(cx, |this, cx| this.project_files_read(&asked, files, cx)).ok();
        }));
    }

    /// The files of `root` were read: they are the list that an `@` names from, if the pane is still in that folder, and what is typed after one is completed from them now.
    fn project_files_read(&mut self, root: &Path, files: Vec<String>, cx: &mut Context<Self>) {
        if self.cached_cwd.as_deref() != Some(root) {
            return;
        }
        self.reading_files = None;
        self.project_files = files;
        self.complete_mentions(cx);
        cx.notify();
    }

    fn accept_completion(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(chosen) = self.completions.get(ix).cloned() else {
            return false;
        };
        let current = self.editor.read(cx).value().to_string();
        let next = apply_at_mention(&current, &chosen, self.mode);
        self.editor
            .update(cx, |editor, cx| editor.set_value(next, window, cx));
        self.completions.clear();
        self.selected_completion = 0;
        cx.notify();
        true
    }

    fn combined_history(&self) -> Vec<String> {
        let mut entries = self.local_history.clone();
        entries.reverse();
        if let Some(cache) = &self.history_cache {
            for item in cache.commands(history::Kind::Zsh).iter() {
                if !entries.iter().any(|e| e == item) {
                    entries.push(item.clone());
                }
            }
        }
        entries
    }

    fn recall_history(&mut self, older: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let all = self.combined_history();
        if all.is_empty() {
            return false;
        }
        let current = self.editor.read(cx).value().to_string();
        let next_idx = match (self.history_index, older) {
            (None, true) => {
                self.draft_before_history = current.clone();
                let matches = search_history(&self.draft_before_history, &all, 100);
                if matches.is_empty() {
                    return false;
                }
                Some(0)
            }
            (None, false) => return false,
            (Some(idx), true) => {
                let matches = search_history(&self.draft_before_history, &all, 100);
                if idx + 1 < matches.len() {
                    Some(idx + 1)
                } else {
                    Some(idx)
                }
            }
            (Some(idx), false) => {
                if idx == 0 {
                    None
                } else {
                    Some(idx - 1)
                }
            }
        };
        self.history_index = next_idx;
        let replacement = match next_idx {
            Some(i) => {
                let matches = search_history(&self.draft_before_history, &all, 100);
                matches.get(i).cloned().unwrap_or_else(|| self.draft_before_history.clone())
            }
            None => self.draft_before_history.clone(),
        };
        self.editor
            .update(cx, |editor, cx| editor.set_value(replacement, window, cx));
        cx.notify();
        true
    }

    pub fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.editor.read(cx).value().trim().to_string();
        if value.is_empty() {
            return;
        }
        remember(&mut self.local_history, value.clone());
        self.history_index = None;
        self.draft_before_history.clear();
        self.completions.clear();
        self.draft_task = None;
        if let Some(state_dir) = crate::scrollsave::draft_state_dir() {
            crate::scrollsave::clear_draft_in(&state_dir, &self.draft_keys(cx));
        }
        self.editor
            .update(cx, |editor, cx| editor.set_value("", window, cx));
        match self.mode {
            PromptMode::Shell => {
                if value.contains('\n') {
                    self.terminal.read(cx).paste(&value);
                    self.terminal.read(cx).input(b"\r".to_vec());
                } else {
                    let mut bytes = value.into_bytes();
                    bytes.push(b'\r');
                    self.terminal.read(cx).input(bytes);
                }
            }
            PromptMode::Agent => {
                cx.emit(PromptBarEvent::SendToAgent(value));
            }
        }
        cx.notify();
    }
}

fn collect_shallow_files(root: &Path, limit: usize) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(read) = std::fs::read_dir(root) else {
        return out;
    };
    let mut dirs = Vec::new();
    for entry in read.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        if let Ok(ft) = entry.file_type() {
            if ft.is_dir() {
                dirs.push((name, entry.path()));
            } else {
                out.push(name);
            }
        }
        if out.len() >= limit {
            return out;
        }
    }
    for (dir_name, dir_path) in dirs {
        let Ok(sub) = std::fs::read_dir(dir_path) else {
            continue;
        };
        for entry in sub.flatten() {
            let sub_name = entry.file_name().to_string_lossy().into_owned();
            if sub_name.starts_with('.') {
                continue;
            }
            out.push(format!("{dir_name}/{sub_name}"));
            if out.len() >= limit {
                return out;
            }
        }
    }
    out.sort();
    out
}

impl Render for PromptBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let mode = self.mode;
        let focused = self.has_focus(window, cx);
        let typed = !self.editor.read(cx).value().trim().is_empty();

        let completions_row = (!self.completions.is_empty()).then(|| {
            let selected = self.selected_completion;
            let (rest, lit) = (design::selected(&theme, Tone::Raised), design::hover(&theme, Tone::Raised));
            let chips = self.completions.iter().enumerate().map(|(ix, path)| {
                let label = format!("@{path}");
                div()
                    .id(("prompt-bar-mention", ix))
                    .px(px(design::SM))
                    .py(px(2.0))
                    .shaped(Form::Chip)
                    .cursor_pointer()
                    .text_size(px(11.5))
                    .when(ix == selected, |d| d.bg(rest).text_color(theme.text))
                    .when(ix != selected, |d| crate::controls::fade_fill_inked(d.text_color(theme.text_dim), lit, theme.text))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.accept_completion(ix, window, cx);
                        }),
                    )
                    .child(SharedString::from(label))
            });
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(4.0))
                .px(px(4.0))
                .pb(px(4.0))
                .children(chips)
        });

        // The mode is a mark at the start of the line, `$` or `@`: what it is called, and what the keys of the line are, are said
        // when it is rested on (it is the one control of the line that is a picture and has no words of its own).
        let mode_btn = probe::named(
            div()
                .id("term-prompt-mode")
                .flex_none()
                .size(px(20.0))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if focused { theme.text } else { theme.text_dim })
                .lit(&theme, Lit::Chip)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.toggle_mode(window, cx);
                }))
                .tooltip(widgets::tip(mode.badge(), Some(mode.switch_hint()), None, theme))
                .child(mode.glyph()),
            || "term-prompt-mode".to_string(),
        );

        // What runs the line stands there only once there is a line: the next thing to do, in the one fill that says so.
        let primary = design::primary(&theme);
        let submit_btn = typed.then(|| {
            probe::named(
                div()
                    .id("term-prompt-submit")
                    .flex_none()
                    .size(px(24.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .shaped(Form::Chip)
                    .cursor_pointer()
                    .bg(primary.fill)
                    .map(|button| crate::controls::fade_fill_with_press(button, primary.hover))
                    .active(move |s| s.bg(primary.pressed))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.submit(window, cx);
                    }))
                    .tooltip(widgets::tip(mode.action_label(), None, Some("\u{23ce}".to_string()), theme))
                    .child(glyph(mode.action_icon(), controls::ICON, primary.ink)),
                || "term-prompt-submit".to_string(),
            )
        });

        let bar = div()
            .id("term-prompt-bar")
            .flex_none()
            .w_full()
            .px(px(12.0))
            .pb(px(10.0))
            .flex()
            .flex_col()
            .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                if this.recall_history(true, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                if this.recall_history(false, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Escape, _, cx| {
                cx.stop_propagation();
                if !this.completions.is_empty() {
                    this.completions.clear();
                    cx.notify();
                } else {
                    cx.emit(PromptBarEvent::Close);
                }
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" && !this.completions.is_empty() {
                    cx.stop_propagation();
                    let ix = this.selected_completion;
                    this.accept_completion(ix, window, cx);
                    return;
                }
                if event.keystroke.key == "enter" && !event.keystroke.modifiers.shift {
                    cx.stop_propagation();
                    this.submit(window, cx);
                }
            }))
            .when_some(completions_row, |d, row| d.child(row))
            // The line: one well, as tall as a field, with the mode at its start and the keyboard's ring when it has it.
            .child(
                controls::field_well(&theme, if focused { FieldState::Focused } else { FieldState::Rest })
                    .h_auto()
                    .min_h(px(controls::CONTROL))
                    .py(px(2.0))
                    .child(mode_btn)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whole_letters_of(&self.editor)
                            .child(Textarea::new(&self.editor).appearance(false).bordered(false).text_size(px(12.5))),
                    )
                    .children(submit_btn),
            );

        probe::named(bar, || "term-prompt-bar".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_mode_toggles_between_shell_and_agent() {
        let mut mode = PromptMode::default();
        assert_eq!(mode, PromptMode::Shell);
        assert_eq!(mode.badge(), "$ Shell");
        mode = mode.toggle();
        assert_eq!(mode, PromptMode::Agent);
        assert_eq!(mode.badge(), "@ Agent");
        assert_eq!(mode.toggle(), PromptMode::Shell);
    }

    #[test]
    fn the_button_after_a_typed_line_runs_it_in_the_shell_and_adds_it_to_the_prompt_of_an_agent() {
        // In agent mode the words only land on the prompt of an agent (`ask_agent_with`): the button says so, with the plus of adding, and
        // never `Send` with the arrow of a message that has left. In the shell the line is run, and the arrow stays.
        assert_eq!(PromptMode::Shell.action_label(), "Run");
        assert_eq!(PromptMode::Agent.action_label(), "Add to prompt");
        assert_eq!(PromptMode::Agent.action_icon(), crate::assets::PLUS);
        assert_eq!(PromptMode::Shell.action_icon(), crate::assets::SEND);
    }

    #[test]
    fn the_button_that_adds_a_line_to_a_prompt_says_so_with_the_row_of_the_table() {
        let key = crate::workspace::card::ADD_TO_PROMPT;
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        let row = crate::i18n::text(key);
        assert_ne!(row, key, "the table has a row for the name of the act");
        assert_eq!(PromptMode::Agent.action_label(), row);
    }

    #[test]
    fn at_mention_extraction_and_file_completion_rank_prefix_and_filename_matches() {
        assert_eq!(extract_at_mention("explain @src/vi"), Some((8, "src/vi")));
        assert_eq!(extract_at_mention("@main"), Some((0, "main")));
        assert_eq!(extract_at_mention("user@example.com"), None);
        assert_eq!(extract_at_mention("explain @src/view.rs now"), None);

        let files = vec![
            "README.md".to_string(),
            "src/main.rs".to_string(),
            "src/view.rs".to_string(),
            "src/workspace/pane_view.rs".to_string(),
        ];
        let hits = complete_file_mentions("view", &files, 4);
        assert_eq!(hits[0], "src/view.rs");
        assert_eq!(hits[1], "src/workspace/pane_view.rs");

        assert_eq!(
            apply_at_mention("check @view", "src/view.rs", PromptMode::Agent),
            "check @src/view.rs "
        );
        // A path that needs no quote is typed as it is where the shell takes it so (a Unix one does); a Windows shell has its own word for `src/view.rs` (`cmd` quotes a
        // name with a `/` in it, PowerShell does not), and the one that runs the test is not the one that the person has.
        let bare = if cfg!(unix) { "src/view.rs".to_string() } else { crate::view::shell_quote("src/view.rs").expect("a name with no control character") };
        assert_eq!(
            apply_at_mention("cat @view", "src/view.rs", PromptMode::Shell),
            format!("cat {bare} ")
        );
        assert_eq!(
            apply_at_mention("cat @bad", "bad\nrm -rf /", PromptMode::Shell),
            "cat @bad"
        );
        assert_eq!(
            apply_at_mention("check @bad", "bad\x03file", PromptMode::Agent),
            "check @bad"
        );
    }

    #[test]
    fn history_search_filters_and_deduplicates_recent_commands() {
        let entries = vec![
            "cargo test --release".to_string(),
            "git status".to_string(),
            "cargo check --features offscreen".to_string(),
            "cargo test --release".to_string(),
        ];
        let matched = search_history("cargo", &entries, 10);
        assert_eq!(
            matched,
            vec![
                "cargo test --release".to_string(),
                "cargo check --features offscreen".to_string(),
            ]
        );
    }

    #[test]
    fn the_bar_keeps_the_newest_lines_that_were_sent_for_the_up_key_and_not_every_one() {
        // A pane that stays open sends a line for each prompt: a hundred thousand come here, many times what a week brings.
        let mut lines = Vec::new();
        for at in 0..100_000 {
            remember(&mut lines, format!("line {at}"));
        }
        assert_eq!(lines.len(), MOST_RECALLED, "the lines that were sent from the bar, kept for Up");
        let oldest = format!("line {}", 100_000 - MOST_RECALLED);
        assert_eq!((lines.first().map(String::as_str), lines.last().map(String::as_str)), (Some(oldest.as_str()), Some("line 99999")), "the newest are the ones that stay");
        // A line that is longer than the bar keeps is sent and not kept, and what was kept stays.
        remember(&mut lines, "x".repeat(MOST_RECALLED_BYTES + 1));
        assert_eq!(lines.len(), MOST_RECALLED);
        assert_eq!(lines.last().map(String::as_str), Some("line 99999"));
        // Lines that weigh more together than the bar keeps push the oldest out, and the newest is always there.
        let big = "y".repeat(MOST_RECALLED_BYTES / 4);
        for _ in 0..6 {
            remember(&mut lines, big.clone());
        }
        assert!(lines.iter().map(String::len).sum::<usize>() <= MOST_RECALLED_BYTES, "{} bytes", lines.iter().map(String::len).sum::<usize>());
        assert_eq!(lines.last(), Some(&big));
    }
}

#[cfg(test)]
mod text_folding_tests;

#[cfg(test)]
mod text_folding_windows_tests;

#[cfg(all(test, feature = "offscreen"))]
mod revived_draft_tests;

#[cfg(all(test, feature = "offscreen"))]
mod mention_files_tests;

#[cfg(all(test, feature = "offscreen"))]
mod computer_bar_tests;

#[cfg(all(test, feature = "offscreen"))]
mod draft_end_tests;

#[cfg(all(test, feature = "offscreen"))]
mod pane_close_tests;

#[cfg(all(test, feature = "offscreen"))]
mod pane_replace_tests;
