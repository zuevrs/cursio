//! The Thread's side of the windows that come after the sessions and the models (`build72_omp_windows_2`): the history of the prompts that were
//! typed in every session of omp (`/history`, `ctrl+r`). What a window lists is plain data made by a function of its own (`history`); this reads
//! what it needs, off the window's thread, hands it to the sheet and does what a pick asks. The files are omp's: they are read, never written.

use super::history;
use super::host::HISTORY;
use super::resume::Scope;
use super::view::{Load, Open, PickerSheet, SheetEvent};
use crate::chat_ui::{ChatView, end_of};
use crate::sessions::{self, Prompt};
use gpui_kit::{AppContext as _, Context, Window};

impl ChatView {
    /// Opens the window of the prompts that were typed in omp's sessions, at once, and reads them in the background (the newest 500; the rest is
    /// a search of the sessions away). A Thread on another computer has none of the files here, and says so. `words` go into the search.
    pub(in crate::chat_ui) fn open_history_sheet(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker_sheet.is_some() {
            self.close_picker_sheet(window, cx);
            return;
        }
        if !self.is_omp_thread(cx) {
            return;
        }
        if !self.local {
            self.quiet("The prompts are read from files on this computer. Look through them from omp's own screen on the other one.", cx);
            return;
        }
        self.close_settings(window, cx);
        self.offering = None;
        let (theme, mono) = (self.theme, self.mono.clone());
        let words = words.to_string();
        let empty = history::props(&[], sessions::wall_now());
        let sheet = cx.new(|cx| PickerSheet::new(theme, mono, HISTORY, empty, Load::Reading, Scope::Folder, &words, window, cx));
        let events = cx.subscribe_in(&sheet, window, |this, _, event: &SheetEvent, window, cx| this.picker_event(event, window, cx));
        let focus = sheet.read(cx).search_focus(cx);
        window.focus(&focus, cx);
        self.picker_sheet = Some(Open::new(sheet, events, self.omp_home()));
        self.read_prompts(cx);
        cx.notify();
    }

    /// `ctrl+r` in the field: the window of the prompts, in a Thread of omp. Whether the key was the Thread's (it is not, in the Thread of another
    /// agent, whose field has no use for it).
    pub(in crate::chat_ui) fn open_history_by_key(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.is_omp_thread(cx) {
            return false;
        }
        self.open_history_sheet("", window, cx);
        true
    }

    /// Reads the prompts of omp's session files off the window's thread and hands them to the sheet.
    fn read_prompts(&mut self, cx: &mut Context<Self>) {
        let Some(home) = self.picker_sheet.as_ref().and_then(|open| open.home.clone()) else {
            self.prompts_failed("omp keeps its sessions in a folder that could not be found".to_string(), cx);
            return;
        };
        let task = cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { sessions::omp_prompts(&home, sessions::MOST_PROMPTS) }).await;
            this.update(cx, |this, cx| this.prompts_read(found, cx)).ok();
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

    /// The prompts came: they are what the sheet lists, in the groups of the day.
    fn prompts_read(&mut self, found: Vec<Prompt>, cx: &mut Context<Self>) {
        let Some(open) = self.picker_sheet.as_ref().filter(|open| open.sheet.read(cx).name() == HISTORY) else { return };
        let props = history::props(&found, sessions::wall_now());
        open.sheet.update(cx, |sheet, cx| sheet.set_props(props, Scope::Folder, cx));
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
