//! The Thread's side of the picker sheet: it opens it (`/resume`, `/model`, the rows of the `/` menu), reads what the sheet lists off the
//! window's thread and hands it in, and does what a pick asks. The sheet itself (`view.rs`) draws and knows no file and no agent.

use super::picker::{Do, Glance};
use super::resume::{self, Scope};
use super::view::{Load, Open, PickerSheet, SheetEvent};
use crate::chat;
use crate::chat_ui::{ChatEvent, ChatView};
use crate::sessions::{self, Past};
use gpui_kit::{App, AppContext as _, Context, Window};
use std::path::PathBuf;

/// What a sheet is of: the names of its controls begin with it.
pub(in crate::chat_ui) const RESUME: &str = "omp-resume";

impl ChatView {
    /// What the sheet says, for a test: nothing while it is shut.
    pub fn picker_sheet_report(&self, cx: &App) -> Option<String> {
        self.picker_sheet.as_ref().map(|open| open.sheet.read(cx).report(cx))
    }

    /// Puts the sheet away and gives the keyboard back to the field.
    pub(in crate::chat_ui) fn close_picker_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker_sheet.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// Where omp keeps its sessions: its own folder (`OMP_CODING_AGENT_DIR`, the active account's, or `.omp/agent`), which is the one that the
    /// Sessions panel reads too. A test names it (`with_test_omp_agent_dir`), and reads no folder of the person's own.
    fn omp_home(&self) -> Option<PathBuf> {
        crate::acp::omp_rpc::omp_agent_dir()
    }

    /// The folder this Thread works in.
    fn thread_folder(&self, cx: &App) -> Option<PathBuf> {
        self.terminal.read(cx).cwd.clone().or_else(|| std::env::current_dir().ok())
    }

    /// The window that a command of the agent's own screen has in this Thread, opened over it. `words` go into its search.
    pub(in crate::chat_ui) fn open_sheet(&mut self, sheet: crate::chat_offer::Sheet, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        match sheet {
            crate::chat_offer::Sheet::Resume => self.open_resume_sheet(words, window, cx),
        }
    }

    /// Opens the list of omp's sessions over the Thread, at once, and reads them in the background. A Thread that is on another computer has
    /// none of its files here, and the Thread says so. `words` go into the search.
    pub(in crate::chat_ui) fn open_resume_sheet(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker_sheet.is_some() {
            self.close_picker_sheet(window, cx);
            return;
        }
        if !self.is_omp_thread(cx) {
            return;
        }
        if !self.local {
            self.quiet("Sessions are read from files on this computer. Resume them from omp's own screen on the other one.", cx);
            return;
        }
        self.close_settings(window, cx);
        self.offering = None;
        let folder = self.thread_folder(cx).unwrap_or_default();
        let home = crate::procinfo::home();
        let now = sessions::wall_now();
        let empty = resume::props(&[], Scope::Folder, None, now, home.as_deref(), &folder_name(&folder));
        let (theme, mono) = (self.theme, self.mono.clone());
        let words = words.to_string();
        let sheet = cx.new(|cx| PickerSheet::new(theme, mono, RESUME, empty, Load::Reading, Scope::Folder, &words, window, cx));
        let events = cx.subscribe_in(&sheet, window, |this, _, event: &SheetEvent, window, cx| this.picker_event(event, window, cx));
        let focus = sheet.read(cx).search_focus(cx);
        window.focus(&focus, cx);
        self.picker_sheet = Some(Open { sheet, _events: events, reading: None, glancing: None, pasts: Vec::new(), home: self.omp_home() });
        self.read_sessions(Scope::Folder, cx);
        cx.notify();
    }

    /// Reads the list of the sessions for `scope`, off the window's thread, and hands it to the sheet.
    fn read_sessions(&mut self, scope: Scope, cx: &mut Context<Self>) {
        let folder = self.thread_folder(cx).unwrap_or_default();
        let home = self.picker_sheet.as_ref().and_then(|open| open.home.clone());
        let now = sessions::wall_now();
        let task = cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { resume::list(&folder, home.as_deref(), scope, now) }).await;
            this.update(cx, |this, cx| this.sessions_read(scope, found, cx)).ok();
        });
        if let Some(open) = &mut self.picker_sheet {
            open.reading = Some(task);
        }
    }

    /// The sessions came: they are what the sheet lists, in the groups of the day.
    fn sessions_read(&mut self, scope: Scope, found: Result<Vec<Past>, String>, cx: &mut Context<Self>) {
        let Some(open) = self.picker_sheet.as_ref().filter(|open| open.sheet.read(cx).name() == RESUME) else { return };
        let sheet = open.sheet.clone();
        match found {
            Ok(found) => {
                let folder = self.thread_folder(cx).unwrap_or_default();
                let current = self.terminal.read(cx).session().map(str::to_string);
                let props = resume::props(&found, scope, current.as_deref(), sessions::wall_now(), crate::procinfo::home().as_deref(), &folder_name(&folder));
                if let Some(open) = &mut self.picker_sheet {
                    open.pasts = found;
                }
                sheet.update(cx, |sheet, cx| sheet.set_props(props, scope, cx));
            }
            Err(why) => sheet.update(cx, |sheet, cx| sheet.fail(why, cx)),
        }
    }

    /// What the sheet asked of the Thread.
    fn picker_event(&mut self, event: &SheetEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            SheetEvent::Close => self.close_picker_sheet(window, cx),
            SheetEvent::Scope(scope) => {
                if let Some(open) = &self.picker_sheet {
                    let scope = *scope;
                    open.sheet.update(cx, |sheet, cx| sheet.reading(scope, cx));
                    self.read_sessions(scope, cx);
                }
            }
            SheetEvent::Glance(id) => self.read_glance(id.clone(), cx),
            SheetEvent::Pick(id, how) => self.picker_pick(id.clone(), *how, window, cx),
        }
    }

    /// The preview of a session: its first words and its last, read from its file off the window's thread.
    fn read_glance(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(past) = self.picker_sheet.as_ref().and_then(|open| open.pasts.iter().find(|past| resume::id_of(past) == id).cloned()) else { return };
        let now = sessions::wall_now();
        let home = crate::procinfo::home();
        let key = id.clone();
        let task = cx.spawn(async move |this, cx| {
            let glance: Glance = cx.background_executor().spawn(async move { resume::glance_of(&past, now, home.as_deref()) }).await;
            this.update(cx, |this, cx| {
                if let Some(open) = &this.picker_sheet {
                    open.sheet.update(cx, |sheet, cx| sheet.set_glance(key, glance, cx));
                }
            })
            .ok();
        });
        if let Some(open) = &mut self.picker_sheet {
            open.glancing = Some(task);
        }
    }

    /// A row was picked: the main button goes back to it in this Thread, the other one in a new tab.
    fn picker_pick(&mut self, id: String, how: Do, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.picker_sheet.as_ref().map(|open| open.sheet.read(cx).name());
        match name {
            Some(RESUME) => {
                let Some(past) = self.picker_sheet.as_ref().and_then(|open| open.pasts.iter().find(|past| resume::id_of(past) == id).cloned()) else { return };
                self.close_picker_sheet(window, cx);
                if matches!(how, Do::PickOther) {
                    cx.emit(ChatEvent::ResumeOmp(Box::new(past)));
                } else {
                    self.resume_here(&past, cx);
                }
            }
            _ => {}
        }
    }

    /// Goes back to `past` in this Thread: the program opens it (`chat::Input::OpenSession`), and the Thread is the session's when it is open; when it
    /// cannot be, the Thread stays as it is and says why. A Thread that is in that session says so, and one that is at work is not asked: it is stopped
    /// first, as the program would say.
    fn resume_here(&mut self, past: &Past, cx: &mut Context<Self>) {
        if self.terminal.read(cx).session().is_some_and(|session| session == past.id) {
            self.quiet("This Thread is already in that session.", cx);
            return;
        }
        if self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.asked().is_some()) {
            self.quiet("Stop what the agent is doing, or answer it, and then open another session.", cx);
            return;
        }
        if self.tell(&chat::Input::OpenSession { session: resume::id_of(past) }, cx) {
            self.quiet("Opening the session\u{2026}", cx);
        }
    }
}

/// The name of a folder as the placeholder says it: its last part.
fn folder_name(folder: &std::path::Path) -> String {
    folder.file_name().map_or_else(|| folder.display().to_string(), |name| name.to_string_lossy().into_owned())
}
