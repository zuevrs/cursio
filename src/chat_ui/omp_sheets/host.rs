//! The Thread's side of the picker sheet: it opens it (`/resume`, `/model`, the rows of the `/` menu), reads what the sheet lists off the
//! window's thread and hands it in, and does what a pick asks. The sheet itself (`view.rs`) draws and knows no file and no agent.

use super::models;
use super::picker::{Do, Glance, Props};
use super::resume::{self, Scope};
use super::view::{Load, Open, PickerSheet, SheetEvent};
use crate::chat;
use crate::acp::omp_rpc::OmpModelConfig;
use crate::chat::ModelFact;
use crate::chat_offer::Talk;
use crate::chat_ui::{ChatEvent, ChatView};
use crate::sessions::{self, Opening, Past};
use gpui_kit::{App, AppContext as _, Context, Window};
use std::path::PathBuf;

#[cfg(test)]
thread_local! {
    /// How many times the one door of `/settings` was gone through, for a test that says every way to the sheet reaches it.
    static SETTINGS_DOOR: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many times `open_settings_by_command` was called on this thread, for a test.
#[cfg(test)]
pub(in crate::chat_ui) fn settings_door_calls() -> usize {
    SETTINGS_DOOR.with(std::cell::Cell::get)
}

#[cfg(test)]
thread_local! {
    /// What holds the second part of the list of sessions back (`hold_the_rest`), for a test that stands between the newest rows and the whole list.
    static REST_HELD: std::cell::RefCell<Option<futures::channel::oneshot::Receiver<()>>> = const { std::cell::RefCell::new(None) };
}

/// The whole list of sessions is not read, after the newest rows of it were handed to the sheet, until what this gives back sends (or is dropped): a test that opens the sheet, and
/// looks at it and works it as it is while the rest is not there, holds it so. It holds the next reading only.
#[cfg(test)]
pub(in crate::chat_ui) fn hold_the_rest() -> futures::channel::oneshot::Sender<()> {
    let (release, held) = futures::channel::oneshot::channel();
    REST_HELD.with(|slot| *slot.borrow_mut() = Some(held));
    release
}

/// Waits for what `hold_the_rest` holds back, where a test holds it; at once otherwise.
#[cfg(test)]
async fn the_rest_may_go() {
    let held = REST_HELD.with(|slot| slot.borrow_mut().take());
    if let Some(held) = held {
        let _ = held.await;
    }
}

#[cfg(test)]
thread_local! {
    /// The sessions whose previews reached the sheet, in the order they did (`previews_arrived`).
    static ARRIVED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Notes that the preview of the session `id` reached the sheet.
#[cfg(test)]
fn previews_arrived_log(id: &str) {
    ARRIVED.with(|log| log.borrow_mut().push(id.to_string()));
}

/// The sessions whose previews reached the sheet on this thread since `forget_previews`, in the order they did, for a test of what is read first.
#[cfg(test)]
pub(in crate::chat_ui) fn previews_arrived() -> Vec<String> {
    ARRIVED.with(|log| log.borrow().clone())
}

/// Forgets what `previews_arrived` told.
#[cfg(test)]
pub(in crate::chat_ui) fn forget_previews() {
    ARRIVED.with(|log| log.borrow_mut().clear());
}

#[cfg(test)]
thread_local! {
    /// What holds the next preview back before it is handed to the sheet (`hold_the_previews`).
    static PREVIEW_HELD: std::cell::RefCell<Option<futures::channel::oneshot::Receiver<()>>> = const { std::cell::RefCell::new(None) };
}

/// The next preview that is read is not handed to the sheet until what this gives back sends (or is dropped): a test that ends or overtakes a round of previews while one is on its way holds it so. It holds the
/// next one only.
#[cfg(test)]
pub(in crate::chat_ui) fn hold_the_previews() -> futures::channel::oneshot::Sender<()> {
    let (release, held) = futures::channel::oneshot::channel();
    PREVIEW_HELD.with(|slot| *slot.borrow_mut() = Some(held));
    release
}

/// Waits for what `hold_the_previews` holds back, where a test holds it; at once otherwise.
#[cfg(test)]
async fn the_preview_may_go() {
    let held = PREVIEW_HELD.with(|slot| slot.borrow_mut().take());
    if let Some(held) = held {
        let _ = held.await;
    }
}

/// Which part of the list of sessions a reading brought in: the newest rows, or the older ones that join the end of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    First,
    Rest,
}

/// What a sheet is of: the names of its controls begin with it.
pub(in crate::chat_ui) const RESUME: &str = "omp-resume";
pub(in crate::chat_ui) const MODELS: &str = "omp-models";
pub(in crate::chat_ui) const HISTORY: &str = "omp-history";
pub(in crate::chat_ui) const TREE: &str = "omp-tree";
pub(in crate::chat_ui) const LOGIN: &str = "omp-login";
pub(in crate::chat_ui) const LOGOUT: &str = "omp-logout";

impl ChatView {
    /// What the sheet says, for a test: nothing while it is shut.
    #[cfg(test)]
    pub fn picker_sheet_report(&self, cx: &App) -> Option<String> {
        self.picker_sheet.as_ref().map(|open| open.sheet.read(cx).report(cx))
    }

    /// How far the list of the sheet is scrolled from its top, in points, for a test: none while the sheet is shut.
    #[cfg(test)]
    pub fn picker_sheet_scrolled(&self, cx: &App) -> Option<f32> {
        self.picker_sheet.as_ref().map(|open| open.sheet.read(cx).scrolled())
    }

    /// The list of the sheet scrolled by a hand to `y` points from its top, for a test.
    #[cfg(test)]
    pub fn picker_sheet_scroll_by_hand(&self, y: f32, cx: &App) {
        if let Some(open) = &self.picker_sheet {
            open.sheet.read(cx).scroll_by_hand(y);
        }
    }

    /// The main button of the sheet's foot (its probe name and its words), for a test: none while the sheet is shut or where no button is the main one.
    #[cfg(test)]
    pub fn picker_sheet_main_button(&self, cx: &App) -> Option<(String, String)> {
        self.picker_sheet.as_ref().and_then(|open| open.sheet.read(cx).main_button())
    }

    /// The rows of the sheet as they stand (how far in, whether quiet, the words of its badges, its label), for a test: none while it is shut.
    #[cfg(test)]
    pub fn picker_sheet_rows(&self, cx: &App) -> Vec<(usize, bool, Vec<String>, String)> {
        self.picker_sheet.as_ref().map(|open| open.sheet.read(cx).rows_standing()).unwrap_or_default()
    }

    /// What the pane at the side of the list says of the lit row besides its facts, as `(who, what)` of each turn, for a test: none while the sheet is shut or the row has no preview yet.
    #[cfg(test)]
    pub fn picker_sheet_pane_turns(&self, cx: &App) -> Option<Vec<(String, String)>> {
        self.picker_sheet.as_ref().and_then(|open| open.sheet.read(cx).glance_turns())
    }

    /// Whether the keyboard is in the sheet's search, for a test: where it is not, Escape and Return are not the sheet's.
    #[cfg(test)]
    pub fn picker_sheet_has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.picker_sheet.as_ref().is_some_and(|open| open.sheet.read(cx).search_focus(cx).is_focused(window))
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
    pub(super) fn omp_home(&self) -> Option<PathBuf> {
        crate::acp::omp_rpc::omp_agent_dir()
    }

    /// The folder this Thread works in.
    pub(super) fn thread_folder(&self, cx: &App) -> Option<PathBuf> {
        self.terminal.read(cx).cwd.clone().or_else(|| std::env::current_dir().ok())
    }

    /// The folder the Thread's program SAID it works in (`ChatLog::folder`: the one that a session has to be of for omp to open it here), or none while it has said none.
    pub(in crate::chat_ui) fn folder_it_said(&self, cx: &App) -> Option<PathBuf> {
        self.terminal.read(cx).chat().and_then(|log| log.folder())
    }

    /// Where `past` opens when it is asked for from this Thread: here, or in a new tab where it was made (`Past::opening_from`, the ONE rule of it, which the card of the
    /// session's agent and the folder the Thread said it works in decide).
    pub(in crate::chat_ui) fn session_opening(&self, past: &Past, cx: &App) -> Opening {
        past.opening_from(self.folder_it_said(cx).as_deref())
    }

    /// The window that a command of the agent's own screen has in this Thread, opened over it. `words` go into its search.
    pub(in crate::chat_ui) fn open_sheet(&mut self, sheet: crate::chat_offer::Sheet, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        match sheet {
            crate::chat_offer::Sheet::Resume => self.open_resume_sheet(words, window, cx),
            crate::chat_offer::Sheet::Settings => self.open_settings_by_command(window, cx),
            crate::chat_offer::Sheet::History => self.open_history_sheet(words, window, cx),
            crate::chat_offer::Sheet::Tree => self.open_tree_sheet(false, words, window, cx),
            crate::chat_offer::Sheet::Branch => self.open_tree_sheet(true, words, window, cx),
            crate::chat_offer::Sheet::Session => self.open_info_sheet(super::info::Kind::Session, window, cx),
            crate::chat_offer::Sheet::Usage => self.open_info_sheet(super::info::Kind::Usage, window, cx),
            crate::chat_offer::Sheet::Jobs => self.open_info_sheet(super::info::Kind::Jobs, window, cx),
            crate::chat_offer::Sheet::Hotkeys => self.open_info_sheet(super::info::Kind::Hotkeys, window, cx),
            crate::chat_offer::Sheet::Login => self.open_login_sheet(words, window, cx),
            crate::chat_offer::Sheet::Logout => self.open_logout_sheet(words, window, cx),
        }
    }

    /// `/settings` typed in the Thread of omp: the sheet of its settings, which the gear of the footer and the row of the `/` menu open too. A Thread
    /// that has no such sheet says where the command is, as it did before the sheet, and names the way to the agent's screen as every other command of that
    /// screen does (`screen_way`: the button, the key where the button is hidden, the palette's line where the key is gone too). The exact word, which `send`
    /// takes before anything else, and the word with others after it or with files (`Said::Sheet`) are the same door: both end here (`build72_omp_windows_2` q1).
    pub(in crate::chat_ui) fn open_settings_by_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(test)]
        SETTINGS_DOOR.with(|calls| calls.set(calls.get() + 1));
        if self.settings_door(cx).is_some() {
            self.toggle_settings(window, cx);
        } else if let Some(talk) = self.talk(cx) {
            self.quiet(&crate::chat_offer::away_words_by(&talk.who, "settings", talk.screen, self.screen_way(cx)), cx);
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
            self.quiet(tr!("Sessions are read from files on this computer. Resume them from omp's own screen on the other one."), cx);
            return;
        }
        self.close_settings(window, cx);
        self.offering = None;
        let folder = self.thread_folder(cx).unwrap_or_default();
        let home = crate::procinfo::home();
        let now = sessions::wall_now();
        let empty = resume::props(&[], &[], Scope::Folder, None, now, home.as_deref(), &sessions::folder_name_here(&folder));
        let (theme, mono) = (self.theme, self.mono.clone());
        let words = words.to_string();
        let sheet = cx.new(|cx| PickerSheet::new(theme, mono, RESUME, empty, Load::Reading, Scope::Folder, &words, window, cx));
        let events = cx.subscribe_in(&sheet, window, |this, _, event: &SheetEvent, window, cx| this.picker_event(event, window, cx));
        let focus = sheet.read(cx).search_focus(cx);
        window.focus(&focus, cx);
        self.picker_sheet = Some(Open::new(sheet, events, self.omp_home()));
        self.read_sessions(Scope::Folder, cx);
        cx.notify();
    }

    /// Opens the window of omp's models over the Thread, at once: the models that the menu has, each with what omp's catalog says of it. The
    /// roles are read from the config in the background and come in as chips. `words` go into the search.
    pub(in crate::chat_ui) fn open_model_sheet(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker_sheet.is_some() {
            self.close_picker_sheet(window, cx);
            return;
        }
        if !self.is_omp_thread(cx) {
            return;
        }
        let Some(props) = self.model_props(&[], cx) else {
            self.quiet(tr!("This Thread has no model to switch."), cx);
            return;
        };
        self.close_settings(window, cx);
        self.offering = None;
        let (theme, mono) = (self.theme, self.mono.clone());
        let words = words.to_string();
        let sheet = cx.new(|cx| PickerSheet::new(theme, mono, MODELS, props, Load::Ready, Scope::Folder, &words, window, cx));
        let events = cx.subscribe_in(&sheet, window, |this, _, event: &SheetEvent, window, cx| this.picker_event(event, window, cx));
        let focus = sheet.read(cx).search_focus(cx);
        window.focus(&focus, cx);
        self.picker_sheet = Some(Open::new(sheet, events, self.omp_home()));
        self.read_roles(cx);
        // What omp has may have changed since the Thread began (a sign-in made in omp's own screen adds models): it is asked again, and the
        // window follows the answer (`model_sheet_follows`). A Thread that cannot be asked keeps what it has.
        self.tell_quietly(&chat::Input::ReadModels, cx);
        cx.notify();
    }

    /// Asks the program for something that the window wants for itself and the person did not press a key for: where the link is down it is not asked
    /// and nothing is said (`tell` would say that it is reconnecting, to a person who asked for nothing).
    pub(in crate::chat_ui) fn tell_quietly(&self, input: &chat::Input, cx: &App) {
        #[cfg(all(test, feature = "offscreen"))]
        crate::chat_ui::window_tests::told(input);
        let _ = self.terminal.read(cx).send_chat(input);
    }

    /// The Thread's models changed under the window that lists them (omp answered the question that was asked when it opened, or the agent's
    /// own options moved): the rows are made again from what the Thread has now, with the roles that were read. A window that says what it said
    /// is left alone, so that the light and the search stay where they are.
    pub(in crate::chat_ui) fn model_sheet_follows(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.picker_sheet.as_ref().filter(|open| open.sheet.read(cx).name() == MODELS) else { return };
        let (sheet, roles) = (open.sheet.clone(), open.roles.clone());
        let Some(props) = self.model_props(&roles, cx) else { return };
        if sheet.read(cx).props() != &props {
            sheet.update(cx, |sheet, cx| sheet.set_props(props, Scope::Folder, cx));
        }
    }

    /// The rows of the window of models: the models of the Thread's model setting, in the order of its menu, each with the facts omp told of it.
    fn model_props(&self, roles: &[models::Role], cx: &App) -> Option<Props> {
        let log = self.terminal.read(cx).chat()?;
        let talk = Talk::of(log, self.local);
        let footer = talk.footer();
        let control = footer.model.as_ref().filter(|control| !control.rows.is_empty())?;
        let list: Vec<ModelFact> = control.rows.iter().map(|row| models::fact_for(&row.value, &row.title, &log.model_facts)).collect();
        let current = control.rows.iter().find(|row| row.current).map(|row| row.value.as_str()).unwrap_or_default();
        let used = log.usage.as_ref().map(|usage| usage.used).filter(|used| *used > 0);
        Some(models::props(&list, current, roles, used))
    }

    /// Reads the roles of omp's config (`default`, `smol` ...) off the window's thread: the chips of the rows that they are set to.
    fn read_roles(&mut self, cx: &mut Context<Self>) {
        let Some(home) = self.picker_sheet.as_ref().and_then(|open| open.home.clone()) else { return };
        let task = cx.spawn(async move |this, cx| {
            let config = cx.background_executor().spawn(async move { OmpModelConfig::load_from_dir(&home) }).await;
            let roles = models::roles_of(&config.roles);
            this.update(cx, |this, cx| this.roles_read(roles, cx)).ok();
        });
        if let Some(open) = &mut self.picker_sheet {
            open.reading = Some(task);
        }
    }

    /// The roles came: the rows have their chips, and the light stays where it was.
    fn roles_read(&mut self, roles: Vec<models::Role>, cx: &mut Context<Self>) {
        let Some(open) = self.picker_sheet.as_mut().filter(|open| open.sheet.read(cx).name() == MODELS) else { return };
        open.roles = roles.clone();
        let sheet = open.sheet.clone();
        if let Some(props) = self.model_props(&roles, cx) {
            sheet.update(cx, |sheet, cx| sheet.set_props(props, Scope::Folder, cx));
        }
    }

    /// Reads the list of the sessions for `scope` off the window's thread, in two parts: the newest rows first (`resume::list_first`), which the sheet lists at once, so that a title can be picked
    /// while the rest is read, and then the whole list, of which the older rows join the end of what is listed (`resume::rest_of`). What the disk says of each row (how big its file is, and
    /// where it opens: `resume::facts_of`) is read with the row. The two parts belong to this reading: a reading that is asked for after it (the other scope) lets what this one brings in
    /// later go (`Open::epoch`).
    fn read_sessions(&mut self, scope: Scope, cx: &mut Context<Self>) {
        let folder = self.thread_folder(cx).unwrap_or_default();
        let thread = self.folder_it_said(cx);
        let now = sessions::wall_now();
        let Some(open) = &mut self.picker_sheet else { return };
        open.epoch += 1;
        let epoch = open.epoch;
        open.now = now;
        open.pasts.clear();
        open.facts.clear();
        // A round of previews that is going on was read for the rows of the list that is let go.
        open.glancing = None;
        let home = open.home.clone();
        let task = cx.spawn(async move |this, cx| {
            let first = {
                let (folder, home, thread) = (folder.clone(), home.clone(), thread.clone());
                cx.background_executor()
                    .spawn(async move { resume::list_first(&folder, home.as_deref(), scope, now).map(|found| (resume::facts_of(&found, thread.as_deref()), found)) })
                    .await
            };
            if this.update(cx, |this, cx| this.sessions_read(epoch, scope, Part::First, first, cx)).is_err() {
                return;
            }
            #[cfg(test)]
            the_rest_may_go().await;
            let Ok(shown) = this.update(cx, |this, _| this.picker_sheet.as_ref().map(|open| open.pasts.clone()).unwrap_or_default()) else { return };
            let rest = cx
                .background_executor()
                .spawn(async move { resume::list(&folder, home.as_deref(), scope, now).map(|whole| resume::rest_of(&shown, whole, thread.as_deref())) })
                .await;
            this.update(cx, |this, cx| this.sessions_read(epoch, scope, Part::Rest, rest, cx)).ok();
        });
        if let Some(open) = &mut self.picker_sheet {
            open.reading = Some(task);
        }
    }

    /// The rows of the sheet from what the live reading has so far.
    fn resume_props(&self, scope: Scope, cx: &App) -> Option<Props> {
        let open = self.picker_sheet.as_ref()?;
        let folder = self.thread_folder(cx).unwrap_or_default();
        let current = self.terminal.read(cx).session().map(str::to_string);
        Some(resume::props(&open.pasts, &open.facts, scope, current.as_deref(), open.now, crate::procinfo::home().as_deref(), &sessions::folder_name_here(&folder)))
    }

    /// A part of the list came. The newest rows are what the sheet lists at once, and can be picked; the older ones are added after them when the whole list is read. A part of a reading that is
    /// not the live one any more (the other scope was asked for since) is let go. The newest rows that are none (the newest files are of other folders) are not said: the whole list is waited for.
    fn sessions_read(&mut self, epoch: u64, scope: Scope, part: Part, found: Result<(Vec<resume::Facts>, Vec<Past>), String>, cx: &mut Context<Self>) {
        let Some(open) = self.picker_sheet.as_mut().filter(|open| open.epoch == epoch && open.sheet.read(cx).name() == RESUME) else { return };
        let sheet = open.sheet.clone();
        match (found, part) {
            (Ok((facts, found)), Part::First) => {
                if found.is_empty() {
                    return;
                }
                open.pasts = found;
                open.facts = facts;
                if let Some(props) = self.resume_props(scope, cx) {
                    sheet.update(cx, |sheet, cx| sheet.set_first(props, scope, cx));
                }
            }
            (Ok((facts, found)), Part::Rest) => {
                open.pasts.extend(found);
                open.facts.extend(facts);
                if let Some(props) = self.resume_props(scope, cx) {
                    sheet.update(cx, |sheet, cx| sheet.grew(props, scope, cx));
                }
            }
            (Err(why), Part::Rest) if open.pasts.is_empty() => sheet.update(cx, |sheet, cx| sheet.fail(why, cx)),
            // The newest rows are listed and the rest could not be read: what is listed is all there is, and it can be worked.
            (Err(_), Part::Rest) => {
                if let Some(props) = self.resume_props(scope, cx) {
                    sheet.update(cx, |sheet, cx| sheet.grew(props, scope, cx));
                }
            }
            (Err(_), Part::First) => {}
        }
    }

    /// What the sheet asked of the Thread.
    pub(super) fn picker_event(&mut self, event: &SheetEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            SheetEvent::Close => self.close_picker_sheet(window, cx),
            SheetEvent::Scope(scope) => {
                if let Some(open) = &self.picker_sheet {
                    let scope = *scope;
                    open.sheet.update(cx, |sheet, cx| sheet.reading(scope, cx));
                    self.read_sessions(scope, cx);
                }
            }
            SheetEvent::Glance(ids) => self.read_glances(ids.clone(), cx),
            SheetEvent::Pick(id, how) => self.picker_pick(id.clone(), *how, window, cx),
            SheetEvent::Ask => self.ask_for_own_words(window, cx),
            SheetEvent::AskContext => self.ask_for_the_parts(window, cx),
        }
    }

    /// The previews of the sessions `ids`, each its first words and its last, read from the file off the window's thread one after the other, in the order `ids` are in, and each handed to the sheet as it is
    /// read: the preview of the row that is lit comes first and is on the pane while the ones round it are read. A round that is asked for takes the place of the one that is going on (the light moved on, or the
    /// words changed: an empty round is only that), and a round that belongs to a reading of the list that is not the live one any more (the other scope was asked for) reads no more and hands nothing in.
    fn read_glances(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        let Some(open) = self.picker_sheet.as_mut() else { return };
        open.glancing = None;
        let epoch = open.epoch;
        let wanted: Vec<(String, Past)> =
            ids.into_iter().filter_map(|id| open.pasts.iter().find(|past| resume::id_of(past) == id).cloned().map(|past| (id, past))).collect();
        if wanted.is_empty() {
            return;
        }
        let home = crate::procinfo::home();
        let task = cx.spawn(async move |this, cx| {
            for (id, past) in wanted {
                let (now, home) = (sessions::wall_now(), home.clone());
                let glance: Glance = cx.background_executor().spawn(async move { resume::glance_of(&past, now, home.as_deref()) }).await;
                #[cfg(test)]
                the_preview_may_go().await;
                let live = this.update(cx, |this, cx| {
                    let Some(open) = this.picker_sheet.as_ref().filter(|open| open.epoch == epoch) else { return false };
                    #[cfg(test)]
                    previews_arrived_log(&id);
                    open.sheet.update(cx, |sheet, cx| sheet.set_glance(id, glance, cx));
                    true
                });
                if !live.unwrap_or(false) {
                    return;
                }
            }
        });
        if let Some(open) = &mut self.picker_sheet {
            open.glancing = Some(task);
        }
    }

    /// A row was picked: the main button goes back to it in this Thread (a session of another folder is not this Thread's to open, so the main button opens it in a new tab,
    /// where it was made: `resume_here`), the other one in a new tab.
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
            Some(MODELS) => self.use_model(&id, window, cx),
            Some(HISTORY) => self.insert_prompt(id, window, cx),
            Some(TREE) => self.go_back_to_turn(id, window, cx),
            Some(LOGIN) => self.sign_in_to(id, window, cx),
            Some(LOGOUT) => self.sign_out_of(id, window, cx),
            _ => {}
        }
    }

    /// `Use for session`: the model is set for this session as the menu of the chip sets it. The roles of omp's config stay as they are.
    fn use_model(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(talk) = self.terminal.read(cx).chat().map(|log| Talk::of(log, self.local)) else { return };
        let footer = talk.footer();
        let Some(control) = footer.model.as_ref() else { return };
        let Some(row) = control.rows.iter().find(|row| row.value == value) else { return };
        let (setting, title, current) = (control.id.clone(), row.title.clone(), row.current);
        self.close_picker_sheet(window, cx);
        if current {
            return;
        }
        if self.tell(&chat::Input::Set { id: setting, value: value.to_string() }, cx) {
            self.quiet(&tr_f!("Model set to {title} for this session.", title = title), cx);
        }
    }

    /// Goes back to `past` in this Thread: the program opens it (`chat::Input::OpenSession`), and the Thread is the session's when it is open; when it
    /// cannot be, the Thread stays as it is and says why. A Thread that is in that session says so, and one that is at work is not asked: it is stopped
    /// first, as the program would say. A session that this Thread cannot go to (another folder: `session_opening`) is not asked of the program at all, for the program
    /// would refuse it: it opens in a new tab where it was made, as the other button does, and this Thread stays exactly as it is, at work or not (`fix198`).
    fn resume_here(&mut self, past: &Past, cx: &mut Context<Self>) {
        if self.terminal.read(cx).session().is_some_and(|session| session == past.id) {
            self.quiet(tr!("This Thread is already in that session."), cx);
            return;
        }
        if self.session_opening(past, cx) == Opening::NewTab {
            cx.emit(ChatEvent::ResumeOmp(Box::new(past.clone())));
            return;
        }
        if self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.asked().is_some()) {
            self.quiet(tr!("Stop what the agent is doing, or answer it, and then open another session."), cx);
            return;
        }
        // Kept for the button of the note that may come back in place of the session (`notes/new_tab.rs`).
        self.remember_refusal(past, cx);
        if self.tell(&chat::Input::OpenSession { session: resume::id_of(past) }, cx) {
            self.quiet(tr!(crate::chat_ui::notes::ON_ITS_WAY), cx);
        }
    }
}
