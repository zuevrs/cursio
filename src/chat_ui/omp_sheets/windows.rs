//! The Thread's side of the windows that come after the sessions and the models (`build72_omp_windows_2`): the history of the prompts that were
//! typed in every session of omp (`/history`, `ctrl+r`). What a window lists is plain data made by a function of its own (`history`); this reads
//! what it needs, off the window's thread, hands it to the sheet and does what a pick asks. The files are omp's: they are read, never written.

use super::history;
use super::host::{HISTORY, TREE};
use super::info::{self, FileFact};
use super::picker::Props;
use super::resume::Scope;
use super::tree;
use super::view::{InfoOpen, Load, Open, PickerSheet, SheetEvent, TreeOpen};
use crate::chat;
use crate::chat_ui::recall_earlier::homes_for;
use crate::chat_ui::{ChatView, end_of};
use crate::sessions::{self, Product, Prompt};
use gpui_kit::{App, AppContext as _, Context, Window};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How long the window of the tree waits for omp before it says that it did not answer: the whole tree is a long answer, and a line over the bound
/// of a message is never read, so the wait has an end.
const TREE_WITHIN: Duration = Duration::from_secs(8);

/// What a refusal says when the agent is at work: the Thread is not taken back under it.
const BUSY: &str = tr_const!("Stop what the agent is doing, or answer it, and then go back.");

/// How soon after one Escape another one is a double Escape, the way to omp's rewind. The time is this window's own: omp's code for it is not among
/// what was studied.
const DOUBLE_ESCAPE: Duration = Duration::from_millis(500);

/// Whether an Escape at `now` is the second of two: the one before it (`before`, one that did nothing) was at most `DOUBLE_ESCAPE` ago.
pub(in crate::chat_ui) fn escape_twice(before: Option<Instant>, now: Instant) -> bool {
    before.is_some_and(|before| now.saturating_duration_since(before) <= DOUBLE_ESCAPE)
}

/// Where the window of prompts reads them from: omp's own folder, which holds every session of every folder, or the files that Claude Code, Codex and Gemini CLI keep for the
/// project of the Thread (`recall_earlier`).
enum PromptsFrom {
    Omp,
    Project(Product, PathBuf),
}

impl ChatView {
    /// Where the prompts of this Thread's agent are read from, none for an agent whose prompts are not read.
    fn prompts_from(&self, cx: &App) -> Option<PromptsFrom> {
        if self.is_omp_thread(cx) {
            return Some(PromptsFrom::Omp);
        }
        self.earlier_source(cx).map(|(product, folder)| PromptsFrom::Project(product, folder))
    }

    /// Opens the window of the prompts that were typed in omp's sessions, or in the project's sessions of Claude Code, Codex or Gemini CLI, at once, and reads them in the
    /// background (the newest 500; the rest is a search of the sessions away). A Thread of omp on another computer has none of the files here, and says so. `words` go
    /// into the search.
    pub(in crate::chat_ui) fn open_history_sheet(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker_sheet.is_some() {
            self.close_picker_sheet(window, cx);
            return;
        }
        let Some(from) = self.prompts_from(cx) else {
            return;
        };
        if !self.local {
            self.quiet(tr!("The prompts are read from files on this computer. Look through them from omp's own screen on the other one."), cx);
            return;
        }
        self.close_settings(window, cx);
        self.offering = None;
        let (theme, mono) = (self.theme, self.mono.clone());
        let words = words.to_string();
        let empty = match from {
            PromptsFrom::Omp => history::props(&[], sessions::wall_now()),
            PromptsFrom::Project(..) => history::project_props(&[], sessions::wall_now()),
        };
        let sheet = cx.new(|cx| PickerSheet::new(theme, mono, HISTORY, empty, Load::Reading, Scope::Folder, &words, window, cx));
        let events = cx.subscribe_in(&sheet, window, |this, _, event: &SheetEvent, window, cx| this.picker_event(event, window, cx));
        let focus = sheet.read(cx).search_focus(cx);
        window.focus(&focus, cx);
        self.picker_sheet = Some(Open::new(sheet, events, self.omp_home()));
        self.read_prompts(from, cx);
        cx.notify();
    }

    /// `ctrl+r` in the field: the window of the prompts, in a Thread of omp, of Claude Code, of Codex or of Gemini CLI, as the agent's own screen has it. Whether the key was the
    /// Thread's (it is not, in the Thread of another agent, whose prompts are not read, and in a Thread that is not on this computer, whose files are not here).
    pub(in crate::chat_ui) fn open_history_by_key(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.prompts_from(cx).is_none() {
            return false;
        }
        self.open_history_sheet("", window, cx);
        true
    }

    /// Reads the prompts of omp's session files, or of the project's sessions of Claude Code, Codex or Gemini CLI, off the window's thread and hands them to the sheet.
    fn read_prompts(&mut self, from: PromptsFrom, cx: &mut Context<Self>) {
        let (product, folder) = match from {
            PromptsFrom::Omp => {
                let Some(home) = self.picker_sheet.as_ref().and_then(|open| open.home.clone()) else {
                    self.prompts_failed("omp keeps its sessions in a folder that could not be found".to_string(), cx);
                    return;
                };
                let task = cx.spawn(async move |this, cx| {
                    let found = cx.background_executor().spawn(async move { sessions::omp_prompts(&home, sessions::MOST_PROMPTS) }).await;
                    this.update(cx, |this, cx| this.prompts_read(found, false, cx)).ok();
                });
                if let Some(open) = &mut self.picker_sheet {
                    open.reading = Some(task);
                }
                return;
            }
            PromptsFrom::Project(product, folder) => (product, folder),
        };
        let Some(homes) = homes_for(&folder) else {
            self.prompts_failed(tr!("The sessions of this agent are kept in a folder that could not be found").to_string(), cx);
            return;
        };
        // What this Thread sent and the agent has not written down yet is not in the files for a moment.
        let own = self.recall.own();
        let task = cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { sessions::earlier_prompts(product, &folder, &homes, sessions::MOST_PROMPTS) }).await;
            this.update(cx, |this, cx| this.prompts_read(history::with_own(found, &own, sessions::wall_now()), true, cx)).ok();
        });
        if let Some(open) = &mut self.picker_sheet {
            open.reading = Some(task);
        }
    }

    fn prompts_failed(&mut self, why: String, cx: &mut Context<Self>) {
        if let Some(open) = self.picker_sheet.as_ref().filter(|open| open.sheet.read(cx).name() == HISTORY) {
            open.sheet.update(cx, |sheet, cx| sheet.fail(why, cx));
        }
    }

    /// The prompts came: they are what the sheet lists, in the groups of the day. `project` says that they are those of one project's sessions.
    fn prompts_read(&mut self, found: Vec<Prompt>, project: bool, cx: &mut Context<Self>) {
        let Some(open) = self.picker_sheet.as_ref().filter(|open| open.sheet.read(cx).name() == HISTORY) else { return };
        let props = if project { history::project_props(&found, sessions::wall_now()) } else { history::props(&found, sessions::wall_now()) };
        open.sheet.update(cx, |sheet, cx| sheet.set_props(props, Scope::Folder, cx));
    }

    /// Opens the window of the turns of the session, at once: `/tree` as the session's tree, `/branch` and Escape twice on an empty field as the rewind
    /// (`rewind`; the list is the same). The way to where the session is comes first and the whole tree after it, as omp answers (`Event::Tree`); the
    /// window waits for the whole tree for `TREE_WITHIN` and then says what it has. `words` go into the search.
    pub(in crate::chat_ui) fn open_tree_sheet(&mut self, rewind: bool, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker_sheet.is_some() {
            self.close_picker_sheet(window, cx);
            return;
        }
        if !self.is_omp_thread(cx) {
            return;
        }
        if !self.terminal.read(cx).chat().is_some_and(|log| log.ready) {
            self.quiet(tr!("omp is not ready yet. Open the tree again in a moment."), cx);
            return;
        }
        self.close_settings(window, cx);
        self.offering = None;
        let start = self.terminal.read(cx).chat().and_then(|log| log.tree.as_ref().map(|told| told.seq)).unwrap_or(0);
        let (theme, mono) = (self.theme, self.mono.clone());
        let words = words.to_string();
        let empty = tree::props(&tree::Facts { rewind, ..tree::Facts::default() }, sessions::wall_now());
        let sheet = cx.new(|cx| PickerSheet::new(theme, mono, TREE, empty, Load::Reading, Scope::Folder, &words, window, cx));
        let events = cx.subscribe_in(&sheet, window, |this, _, event: &SheetEvent, window, cx| this.picker_event(event, window, cx));
        let focus = sheet.read(cx).search_focus(cx);
        window.focus(&focus, cx);
        let mut open = Open::new(sheet, events, None);
        open.tree = TreeOpen { rewind, start, seen: start, ..TreeOpen::default() };
        open.reading = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(TREE_WITHIN).await;
            this.update(cx, |this, cx| this.tree_unheard(cx)).ok();
        }));
        self.picker_sheet = Some(open);
        self.tell_quietly(&chat::Input::ReadTree, cx);
        cx.notify();
    }

    /// Escape twice on an empty field of an omp Thread: the rewind. Whether the key was the Thread's (a Thread of another agent has no such window).
    pub(in crate::chat_ui) fn open_rewind_by_key(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.is_omp_thread(cx) {
            return false;
        }
        self.open_tree_sheet(true, "", window, cx);
        true
    }

    /// What the log says of the tree, and what the window of it keeps, as the rows: the turns that came since the window opened (what the log held
    /// before is of an earlier reading), and the line under the head. None where the window is not open.
    fn tree_props(&self, cx: &App) -> Option<Props> {
        let open = self.picker_sheet.as_ref().filter(|open| open.sheet.read(cx).name() == TREE)?;
        let told = self.terminal.read(cx).chat().and_then(|log| log.tree.as_ref()).filter(|told| told.seq > open.tree.start);
        let (turns, complete, error) = match told {
            Some(told) => (told.turns.as_slice(), told.complete, told.error.as_deref()),
            None => (&[][..], false, None),
        };
        // The wait ended and the rest of the tree had not come: what there is of it is shown, and the line says that the rest is lost.
        let late = open.tree.late && !complete;
        let facts = tree::Facts { turns, complete, error, late, said: open.tree.said.as_deref(), rewind: open.tree.rewind };
        Some(tree::props(&facts, sessions::wall_now()))
    }

    /// The log has told more of the tree than the window shows: its rows are made again, and the light stays on its row where the row is still there.
    pub(in crate::chat_ui) fn tree_sheet_follows(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.picker_sheet.as_ref().filter(|open| open.sheet.read(cx).name() == TREE) else { return };
        let (start, seen) = (open.tree.start, open.tree.seen);
        let now = self.terminal.read(cx).chat().and_then(|log| log.tree.as_ref().map(|told| told.seq)).filter(|seq| *seq > start);
        if now.is_none_or(|seq| seq == seen) {
            return;
        }
        self.show_tree(now.unwrap_or(seen), cx);
    }

    /// The rows are made from what the log has, as the groups that had come up to `seq`. A reading that gave nothing and said why is the sheet's
    /// failure, in the place of the list.
    fn show_tree(&mut self, seq: u64, cx: &mut Context<Self>) {
        let Some(props) = self.tree_props(cx) else { return };
        let nothing = self
            .terminal
            .read(cx)
            .chat()
            .and_then(|log| log.tree.as_ref())
            .filter(|told| told.seq > self.picker_sheet.as_ref().map_or(0, |open| open.tree.start) && told.turns.is_empty())
            .and_then(|told| told.error.clone());
        let Some(open) = &mut self.picker_sheet else { return };
        open.tree.seen = seq;
        let sheet = open.sheet.clone();
        match nothing {
            Some(why) => sheet.update(cx, |sheet, cx| sheet.fail(tr_f!("omp could not read the tree of this session: {why}", why = why), cx)),
            None => sheet.update(cx, |sheet, cx| sheet.set_props(props, Scope::Folder, cx)),
        }
    }

    /// The wait for the tree ended: where nothing came, the window says that omp did not answer; where only the way came, the rows stay and the line
    /// under the head says that the other branches are lost.
    fn tree_unheard(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.picker_sheet.as_mut().filter(|open| open.sheet.read(cx).name() == TREE) else { return };
        let (start, sheet) = (open.tree.start, open.sheet.clone());
        let told = self.terminal.read(cx).chat().and_then(|log| log.tree.as_ref()).filter(|told| told.seq > start).map(|told| told.complete);
        match told {
            None => sheet.update(cx, |sheet, cx| sheet.fail(tr!(tree::NO_ANSWER).to_string(), cx)),
            Some(true) => {}
            Some(false) => {
                if let Some(open) = &mut self.picker_sheet {
                    open.tree.late = true;
                }
                if let Some(props) = self.tree_props(cx) {
                    sheet.update(cx, |sheet, cx| sheet.set_props(props, Scope::Folder, cx));
                }
            }
        }
    }

    /// `Go back to here`: where the turn is among the Thread's messages (`tree::thread_ix`), the window goes away and the Thread goes back to just before
    /// it, as the arrow under a message does (`begin_revert`: where files were kept, it asks first, and says what would change); the turn's words come
    /// back into the field. A turn of another branch is gone to by asking omp to stand there (`Input::GoToTurn`, omp's `navigate_tree`): the Thread is told again as it
    /// is on that branch when omp has moved, and the turn's words come into the field with that. Where it cannot be done, nothing is changed and the line under the head
    /// says why, so that another turn can be picked.
    pub(in crate::chat_ui) fn go_back_to_turn(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let start = self.picker_sheet.as_ref().map_or(0, |open| open.tree.start);
        let verdict = match self.terminal.read(cx).chat() {
            None => return,
            Some(log) if log.working.is_some() || log.asked().is_some() => Err(tr!(BUSY)),
            Some(log) => {
                let turns = log.tree.as_ref().filter(|told| told.seq > start).map(|told| told.turns.as_slice()).unwrap_or_default();
                tree::thread_ix(turns, &id, &log.items)
            }
        };
        match verdict {
            Ok(tree::Place::Branch) => {
                self.close_picker_sheet(window, cx);
                self.tell(&chat::Input::GoToTurn { id }, cx);
            }
            Ok(tree::Place::Message(ix)) => {
                self.close_picker_sheet(window, cx);
                self.begin_revert(ix, window, cx);
                // The question about the files stands under the message: it is brought into view.
                if self.revert_ask.is_some() {
                    self.reveal(ix, cx);
                }
            }
            Err(why) => {
                let Some(open) = &mut self.picker_sheet else { return };
                open.tree.said = Some(why.to_string());
                let sheet = open.sheet.clone();
                if let Some(props) = self.tree_props(cx) {
                    sheet.update(cx, |sheet, cx| sheet.set_props(props, Scope::Folder, cx));
                }
            }
        }
    }

    /// Opens one of the small windows that only tell (`/session`, `/usage`, `/jobs`, `/hotkeys`), at once, from what the Thread knows. The window of the
    /// session looks for its file off the window's thread and says so while it does. A window that is open is shut by the same command, as the others are.
    pub(in crate::chat_ui) fn open_info_sheet(&mut self, kind: info::Kind, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker_sheet.is_some() {
            self.close_picker_sheet(window, cx);
            return;
        }
        if !self.is_omp_thread(cx) {
            return;
        }
        self.close_settings(window, cx);
        self.offering = None;
        let file = match (kind, self.local) {
            (info::Kind::Session, true) => FileFact::Looking,
            (info::Kind::Session, false) => FileFact::Elsewhere,
            _ => FileFact::Missing,
        };
        let props = self.info_props(kind, &file, cx);
        let (theme, mono) = (self.theme, self.mono.clone());
        let sheet = cx.new(|cx| PickerSheet::new(theme, mono, kind.name(), props, Load::Ready, Scope::Folder, "", window, cx));
        let events = cx.subscribe_in(&sheet, window, |this, _, event: &SheetEvent, window, cx| this.picker_event(event, window, cx));
        // The window has no search: the keyboard is in the sheet itself, so that Escape and the buttons' keys are its.
        let focus = sheet.read(cx).search_focus(cx);
        window.focus(&focus, cx);
        let mut open = Open::new(sheet, events, self.omp_home());
        open.info = InfoOpen { file: file.clone() };
        self.picker_sheet = Some(open);
        if file == FileFact::Looking {
            self.look_for_the_file(cx);
        }
        cx.notify();
    }

    /// What the table of a small window says now, of what the Thread knows: the session's id and counts, the context, the jobs.
    fn info_props(&self, kind: info::Kind, file: &FileFact, cx: &App) -> Props {
        let log = self.terminal.read(cx).chat();
        match kind {
            info::Kind::Session => {
                let (mut you, mut answers, mut tools) = (0, 0, 0);
                for item in log.map_or(&[][..], |log| log.items.as_slice()) {
                    match item {
                        chat::Item::User { queued: false, .. } => you += 1,
                        chat::Item::Said(_) => answers += 1,
                        chat::Item::Tool(_) => tools += 1,
                        _ => {}
                    }
                }
                let folder = log.map(|log| log.cwd.clone()).filter(|cwd| !cwd.is_empty()).or_else(|| self.thread_folder(cx).map(|folder| folder.display().to_string())).unwrap_or_default();
                let facts = info::SessionFacts {
                    id: log.and_then(|log| log.session.as_deref()),
                    title: log.and_then(|log| log.title.as_deref()),
                    folder: &folder,
                    file,
                    you,
                    answers,
                    tools,
                    served: log.map_or(&[][..], |log| log.served.as_slice()),
                    refused: log.map_or(&[][..], |log| log.refused.as_slice()),
                };
                info::session_props(&facts, sessions::wall_now())
            }
            // The lines that say where omp's own screen is name the way that the window has now (`screen_way`): the icon only while the head draws it.
            info::Kind::Usage => info::usage_props(log.and_then(|log| log.usage.as_ref()), self.screen_way(cx), self.talk(cx).is_some_and(|talk| talk.shows_context())),
            info::Kind::Jobs => info::jobs_props(log.map_or(&[][..], |log| log.subagents.as_slice()), self.screen_way(cx)),
            info::Kind::Hotkeys => info::hotkeys_props(self.screen_way(cx)),
        }
    }

    /// Looks for the file of the session in omp's folder of sessions, off the window's thread.
    fn look_for_the_file(&mut self, cx: &mut Context<Self>) {
        let id = self.terminal.read(cx).chat().and_then(|log| log.session.clone());
        let home = self.picker_sheet.as_ref().and_then(|open| open.home.clone());
        let (Some(id), Some(home)) = (id, home) else {
            self.file_found(FileFact::Missing, cx);
            return;
        };
        let task = cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { info::find_file(&home, &id) }).await;
            this.update(cx, |this, cx| this.file_found(found, cx)).ok();
        });
        if let Some(open) = &mut self.picker_sheet {
            open.reading = Some(task);
        }
    }

    fn file_found(&mut self, found: FileFact, cx: &mut Context<Self>) {
        let Some(open) = self.picker_sheet.as_mut().filter(|open| open.sheet.read(cx).name() == info::SESSION) else { return };
        open.info.file = found;
        self.info_sheet_follows(cx);
    }

    /// The Thread knows more than the window that only tells shows (a job came, the context grew): its table is made again, and only when it differs.
    pub(in crate::chat_ui) fn info_sheet_follows(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.picker_sheet.as_ref() else { return };
        let Some(kind) = info::Kind::of(open.sheet.read(cx).name()) else { return };
        let props = self.info_props(kind, &open.info.file, cx);
        let sheet = open.sheet.clone();
        if sheet.read(cx).props() != &props {
            sheet.update(cx, |sheet, cx| sheet.set_props(props, Scope::Folder, cx));
        }
    }

    /// The button `Ask omp` of a window that only tells: the window goes away and the command is said to omp as it was typed, so that omp's own words
    /// come into the Thread as a note, as they did before the window.
    pub(in crate::chat_ui) fn ask_for_own_words(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = self.picker_sheet.as_ref().and_then(|open| info::Kind::of(open.sheet.read(cx).name())) else { return };
        if !kind.has_own_words() {
            return;
        }
        self.close_picker_sheet(window, cx);
        if self.tell(&chat::Input::Say { text: format!("/{}", kind.command()), files: Vec::new() }, cx) {
            cx.notify();
        }
    }

    /// The button `Context breakdown` of the Usage window: the window goes away and `/context` is said to omp as it would be typed, so that omp's own words on what the context is made of come into the
    /// Thread as the card of the command (X10 of the parity study: no turn of the model).
    pub(in crate::chat_ui) fn ask_for_the_parts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker_sheet.as_ref().and_then(|open| info::Kind::of(open.sheet.read(cx).name())) != Some(info::Kind::Usage) {
            return;
        }
        self.close_picker_sheet(window, cx);
        if self.ask_context_parts(cx) {
            cx.notify();
        }
    }

    /// `/context`, said to omp as it would be typed: the tray of the ring and the Usage window ask for the breakdown of the context here, and nothing is asked where the agent does not advertise
    /// the command (the button and the row are not drawn there). Whether it was sent.
    pub(in crate::chat_ui) fn ask_context_parts(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.talk(cx).is_some_and(|talk| talk.shows_context()) {
            return false;
        }
        let sent = self.say_again("/context".to_string(), Vec::new(), cx);
        if sent {
            self.note_look(cx);
        }
        sent
    }

    /// `Insert`: the words of the prompt go into the field, in the place of what was there, and the field has the keyboard. Nothing is sent. What was
    /// written in the field is not lost: it is the first thing that the arrow up brings back once the field is emptied, as a message that was sent is.
    pub(in crate::chat_ui) fn insert_prompt(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.close_picker_sheet(window, cx);
        let before = self.draft(cx);
        if before.trim() != text.trim() {
            self.recall.push(&before, &[]);
        }
        self.composer.update(cx, |input, cx| {
            input.replace_all(text.clone(), window, cx);
            input.set_cursor_position(end_of(&text), window, cx);
            input.focus(window, cx);
        });
        self.empty = text.trim().is_empty();
        self.offering = None;
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_escapes_that_come_soon_after_each_other_are_a_double_one_and_one_alone_is_not() {
        let first = Instant::now();
        assert!(!escape_twice(None, first), "the first is never the second");
        assert!(escape_twice(Some(first), first + Duration::from_millis(120)));
        assert!(escape_twice(Some(first), first + DOUBLE_ESCAPE), "at the very end of the time");
        assert!(!escape_twice(Some(first), first + DOUBLE_ESCAPE + Duration::from_millis(1)), "a moment too late");
        assert!(escape_twice(Some(first + Duration::from_millis(50)), first), "a clock that runs back is the same instant, not a day later");
    }
}
