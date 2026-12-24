//! The window of the sheet of omp's settings: a layer over the thread that `ChatView` holds while it is open. It opens at once, reads the
//! settings while it says so, and then lists them by tab or by search; a change shows in its control before omp has answered and goes
//! to omp in the background, one at a time (`omp_settings::Model` keeps that order and what became of each). Nothing here waits for omp
//! on the thread that draws: every call runs on the background executor, so the thread under the sheet goes on as it was.

use super::{
    APPEARANCE_NOTE, Change, Job, Model, NOT_SET, PicksUp, ROLES_HEAD, Request, Row, SETTINGS_HEAD, TABS, foot_by, last_tab, read_failed,
    remember_tab, role_of, role_settings, shown_of, start_tab, write_role,
};
use crate::acp::omp_rpc::OmpModelConfig;
use crate::agents::Form;
use crate::assets;
use crate::chat_ui::{ChatEvent, ChatView};
use crate::controls::{self, FieldState};
use crate::design::{Lit, Surface as _, Tone};
use crate::field::{Field, FieldEvent};
use crate::omp_config::{self, Error, Kind, Out, Runner, Saved, Setting};
use crate::probe::{forget_named, named, slug};
use crate::scale::{self, px};
use crate::theme::Theme;
use crate::vendors::VendorId;
use crate::widgets;
use crate::workspace::glyph;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, DismissEvent, Div, Entity, EventEmitter, FocusHandle, Focusable as _,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, canvas, div,
};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use crate::design::Shaped;

/// How wide and how high the sheet is at most, in design points; in a smaller pane it keeps `MARGIN` clear all round.
const WIDTH: f32 = 760.0;
const HEIGHT: f32 = 560.0;
const MARGIN: f32 = controls::LG;
/// Under this width of the sheet the tabs are a row of chips over the page instead of a list at its left: a list of ten at the left
/// would leave the page less than 360 points, which a row with a description and a control is too wide for.
const NARROW: f32 = 560.0;
/// How wide the list of tabs is.
const TABS_WIDTH: f32 = 176.0;
/// How wide the thin field and the button of a menu are.
const FIELD_WIDTH: f32 = 168.0;
/// An enum of this many choices or fewer is a row of segments; one of more is a menu.
const MOST_SEGMENTS: usize = 4;
/// How tall a choice of the menu is, and what the menu has besides its choices, and the most of it that is shown before it scrolls.
const MENU_ITEM: f32 = controls::MENU_PITCH;
const MENU_PAD: f32 = 8.0;
const MENU_MOST: f32 = 320.0;
/// The page, in design points, below which a wide control (a field, a row of choices, a menu button) goes under the words of its row:
/// beside them it would leave the words a sliver.
const STACK_BELOW: f32 = 380.0;
/// The most rows that are drawn at once: a search for one letter finds nearly all of the settings, and the page is not a list that
/// is cut into what is in sight.
const MOST_ROWS: usize = 150;
/// How long a change that was saved stays marked as saved, where motion is wanted.
const SAVED_FOR: Duration = Duration::from_millis(1600);
/// The height of the title line of a row, which its control is centred on (the settings window's).
const TITLE_LINE: f32 = 22.0;

/// What the sheet asks of the thread that holds it.
pub(in crate::chat_ui) enum SheetEvent {
    /// Esc, a click outside, the close button, or `/settings` once more.
    Close,
    /// What the sheet could not do is wanted in omp's own screen.
    OpenTerminal,
}

/// Where the button of each menu was drawn, by the id of its setting: its left, its top and its bottom, in design points.
type Places = Rc<RefCell<HashMap<String, (f32, f32, f32)>>>;

/// What the sheet knows of the settings: it is reading them, it could not, or it has them.
/// The settings are boxed: the model is far larger than the two other states.
enum Load {
    Reading,
    Failed { title: String, why: String },
    Ready(Box<Model>),
}

/// The thin field of a number or a text that is being edited: what is typed goes to omp on Enter, and Esc gives back what was there.
struct Edit {
    id: String,
    field: Entity<Field>,
    _changes: Subscription,
}

/// The menu of an enum with many choices, open under its button.
struct Menu {
    popup: Entity<PopupMenu>,
    at: (f32, f32),
    _let_go: Subscription,
}

/// What a sheet is opened with: where omp runs, the line at its foot, and the form of omp that it is opened over.
pub(in crate::chat_ui) struct Setup {
    /// Where omp runs for this thread (here, or over ssh) with the thread's profile.
    pub runner: Arc<dyn Runner + Send + Sync>,
    /// The name of the computer when it is not this one, for what is said of a computer that cannot be reached.
    pub machine: Option<String>,
    /// The line at the foot: where a change is written and when a running thread has it.
    pub foot: String,
    /// The Thread that omp is drawn in, or its own screen: which tab the sheet begins on, and what it says of itself, follow from it.
    pub form: Form,
    /// The models that the roles can be given, when the Thread knows them: a role is a menu of them. With none it is a field.
    pub models: Vec<String>,
    /// The folder of the profile whose `config.yml` the roles are in, on this computer. None where the roles cannot be written from
    /// here (a computer over ssh): the Model tab has no role rows then.
    pub roles: Option<PathBuf>,
}

/// The sheet: one view over a thread of omp.
pub(in crate::chat_ui) struct Sheet {
    theme: Theme,
    /// The font of what a program said (the reason of a failure).
    mono: SharedString,
    /// Where omp runs for this thread (here, or over ssh) with the thread's profile.
    runner: Arc<dyn Runner + Send + Sync>,
    /// The name of the computer when it is not this one, for what is said of a computer that cannot be reached.
    machine: Option<String>,
    /// The line at the foot: where a change is written and when a running thread has it.
    foot: String,
    /// What the sheet was opened over (`Setup::form`).
    form: Form,
    /// What the roles can be given (`Setup::models`), and where they are written (`Setup::roles`).
    models: Vec<String>,
    roles: Option<PathBuf>,
    load: Load,
    /// Where the keyboard is when it is in the sheet and not in one of its fields.
    focus: FocusHandle,
    search: Entity<Field>,
    edit: Option<Edit>,
    menu: Option<Menu>,
    /// The row the arrow keys are on, by the id of its setting.
    cursor: Option<String>,
    scroll: ScrollHandle,
    /// How big the pane under the sheet was when it was last drawn, in design points: the sheet is made to fit it.
    room: Rc<Cell<(f32, f32)>>,
    /// Where the button of each menu was drawn (its left, its top and its bottom, in design points), for the menu to open under it, or
    /// over it where the window has no room below.
    places: Places,
    reading: Option<Task<()>>,
    calling: Option<Task<()>>,
    _search_changes: Subscription,
}

impl EventEmitter<SheetEvent> for Sheet {}

/// What a failed call to omp is when the thread's computer is not one that the config knows: every call says so.
struct Unknown(Error);

impl Runner for Unknown {
    fn run(&self, _: &[String]) -> Result<Out, Error> {
        Err(self.0.clone())
    }
}

/// Whether the choices of a setting are a menu under a button, and not a row of segments: an enum of many choices is, and so is a
/// role, whose choices are models with names too long for segments, however few the Thread offers.
fn is_menu(setting: &Setting) -> bool {
    matches!(&setting.kind, Kind::Choice(choices) if choices.len() > MOST_SEGMENTS || role_of(&setting.id).is_some())
}

impl Sheet {
    fn new(theme: Theme, mono: SharedString, setup: Setup, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| Field::new(tr!("Search omp's settings"), theme, 12.5, window, cx));
        let changes = cx.subscribe_in(&search, window, |this, _, _: &FieldEvent, _, cx| this.searched(cx));
        // The settings that are listed are a list under the line: its ends and its pages are asked for from the line (`Field::list_keys`), and the arrows are `key_down`'s.
        let this = cx.weak_entity();
        search.update(cx, |field, _| field.list_keys(move |key, window, cx| this.update(cx, |sheet, cx| sheet.edge(key, window, cx)).unwrap_or(false)));
        let Setup { runner, machine, foot, form, models, roles } = setup;
        let mut sheet = Sheet {
            theme,
            mono,
            runner,
            machine,
            foot,
            form,
            models,
            roles,
            load: Load::Reading,
            focus: cx.focus_handle(),
            search,
            edit: None,
            menu: None,
            cursor: None,
            scroll: ScrollHandle::new(),
            room: Rc::new(Cell::new((0.0, 0.0))),
            places: Rc::new(RefCell::new(HashMap::new())),
            reading: None,
            calling: None,
            _search_changes: changes,
        };
        sheet.read(cx);
        sheet
    }

    /// The look of the window changed (a colour scheme, light or dark): the sheet and the fields in it are drawn in the new one, and a
    /// menu that was open is let go, as it was made in the old.
    pub(in crate::chat_ui) fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        self.search.update(cx, |field, cx| field.set_theme(theme, cx));
        if let Some(edit) = &self.edit {
            edit.field.update(cx, |field, cx| field.set_theme(theme, cx));
        }
        self.menu = None;
        cx.notify();
    }

    // ---- what is read and written -------------------------------------------------------------------------------------

    /// Asks omp for its settings, in the background; the sheet says that it is reading until they come.
    fn read(&mut self, cx: &mut Context<Self>) {
        self.load = Load::Reading;
        let runner = self.runner.clone();
        let roles = self.roles.clone();
        self.reading = Some(cx.spawn(async move |this, cx| {
            // The roles are in the profile's file, which `omp config` does not list: it is read beside the settings, off this thread.
            let (outcome, roles) = cx
                .background_executor()
                .spawn(async move { (omp_config::list(runner.as_ref()), roles.map(|dir| OmpModelConfig::load_from_dir(&dir))) })
                .await;
            this.update(cx, |this, cx| this.read_done(outcome, roles, cx)).ok();
        }));
        cx.notify();
    }

    fn read_done(&mut self, outcome: Result<omp_config::Parsed, Error>, roles: Option<OmpModelConfig>, cx: &mut Context<Self>) {
        self.reading = None;
        self.load = match outcome {
            Ok(parsed) => {
                // No row is the keyboard's until an arrow puts it there: a ring on the first one would say that something is chosen.
                self.cursor = None;
                let mut model = Model::new(parsed.settings);
                if let Some(config) = roles {
                    model = model.with_roles(role_settings(&config.roles, &self.models));
                }
                model.begin(self.form, last_tab(self.form).as_deref());
                Load::Ready(Box::new(model))
            }
            Err(error) => {
                let (title, why) = read_failed(&error, self.machine.as_deref());
                Load::Failed { title, why }
            }
        };
        cx.notify();
    }

    /// A setting is asked to be `text`: the control shows it from now on, and omp is asked in the background (at once, or after the
    /// changes that are ahead of it).
    fn ask(&mut self, id: &str, text: &str, cx: &mut Context<Self>) -> Request {
        let Load::Ready(model) = &mut self.load else { return Request::Same };
        let request = model.request(id, text);
        if let Request::Start(job) = &request {
            self.call(job.clone(), cx);
        }
        cx.notify();
        request
    }

    /// The call that writes one change. The next that waits is made when this one is answered.
    fn call(&mut self, job: Job, cx: &mut Context<Self>) {
        let runner = self.runner.clone();
        let roles = self.roles.clone();
        let id = job.setting.id.clone();
        self.calling = Some(cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    // A role is not one of the settings that `omp config` knows: it goes into the profile's file by the call that `/role` makes.
                    if let Some(role) = role_of(&job.setting.id) {
                        write_role(roles.as_deref(), role, &job.text)
                    } else if job.reset {
                        omp_config::reset(runner.as_ref(), &job.setting.id)
                    } else {
                        omp_config::set(runner.as_ref(), &job.setting, &job.text)
                    }
                })
                .await;
            this.update(cx, |this, cx| this.called(&id, outcome, cx)).ok();
        }));
    }

    fn called(&mut self, id: &str, outcome: Result<Saved, Error>, cx: &mut Context<Self>) {
        let Load::Ready(model) = &mut self.load else { return };
        let next = model.finished(outcome);
        let saved = matches!(model.change(id), Change::Saved);
        match next {
            Some(job) => self.call(job, cx),
            None => self.calling = None,
        }
        // The mark of a change that was saved goes after a moment where motion is wanted; where it is not, it stays, as a picture of it
        // must not depend on the clock.
        if saved && widgets::moves() {
            let id = id.to_string();
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SAVED_FOR).await;
                this.update(cx, |this, cx| {
                    if let Load::Ready(model) = &mut this.load {
                        model.settle(&id);
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
        cx.notify();
    }

    // ---- search, tabs, rows -------------------------------------------------------------------------------------------

    /// The words of the search changed: the page lists what they find, from its top, and the arrows start again from the first row.
    fn searched(&mut self, cx: &mut Context<Self>) {
        let text = self.search.read(cx).text().to_string();
        self.edit = None;
        if let Load::Ready(model) = &mut self.load {
            model.search(&text);
        }
        self.cursor = None;
        self.scroll.scroll_to_item(0);
        cx.notify();
    }

    /// A tab was picked: a search that was running is over, and the page is that tab's. The next sheet of this form begins on it.
    fn pick_tab(&mut self, tab: &str, window: &mut Window, cx: &mut Context<Self>) {
        remember_tab(self.form, tab);
        self.edit = None;
        self.menu = None;
        if !self.search.read(cx).text().is_empty() {
            self.search.update(cx, |field, cx| field.clear(window, cx));
        }
        if let Load::Ready(model) = &mut self.load {
            model.select(tab);
        }
        self.cursor = None;
        self.scroll.scroll_to_item(0);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The ids of the rows that are drawn, in order.
    fn visible(&self) -> Vec<String> {
        match &self.load {
            Load::Ready(model) => model.rows().into_iter().take(MOST_ROWS).map(|row| row.setting.id.clone()).collect(),
            _ => Vec::new(),
        }
    }

    /// How many children the page has before its first row: the note of the Appearance tab, or the head of the roles on the Model tab.
    fn lead(&self) -> usize {
        match &self.load {
            Load::Ready(model) => usize::from(self.shows_note(model)) + usize::from(model.role_rows() > 0),
            _ => 0,
        }
    }

    /// Where the row at `at` is among the children of the page: after what leads, and after the head of the settings, which stands
    /// between the roles and the rest.
    fn child_of(&self, at: usize) -> usize {
        let roles = match &self.load {
            Load::Ready(model) => model.role_rows(),
            _ => 0,
        };
        self.lead() + at + usize::from(roles > 0 && at >= roles)
    }

    /// Whether the page says, before its rows, that the settings are for omp's own screen: on the Appearance tab, in a Thread. Over omp's
    /// own screen these are the settings of the screen that the person is looking at, and there is nothing to say.
    fn shows_note(&self, model: &Model) -> bool {
        self.form == Form::Chat && !model.searching() && model.tab() == "appearance"
    }

    fn cursor_setting(&self) -> Option<Setting> {
        let Load::Ready(model) = &self.load else { return None };
        model.setting(self.cursor.as_deref()?).cloned()
    }

    // ---- the keyboard -------------------------------------------------------------------------------------------------

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let key = keys.key.as_str();
        let plain = !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt;
        let searching_here = self.search.read(cx).focus.is_focused(window);
        let editing_here = self.edit.as_ref().is_some_and(|edit| edit.field.read(cx).focus.is_focused(window));
        let on_list = self.focus.is_focused(window);
        match key {
            // Escape is the sheet's wherever the keyboard is in it, and stops here: it is not the stop of the agent underneath.
            "escape" if plain => {
                self.escape(window, cx);
                cx.stop_propagation();
            }
            "enter" if plain && !keys.modifiers.shift => {
                if editing_here {
                    self.commit_edit(window, cx);
                } else if searching_here {
                    self.go_down_to_rows(window, cx);
                } else {
                    self.activate(window, cx);
                }
                cx.stop_propagation();
            }
            "down" | "up" if plain && !editing_here => {
                self.step(if key == "down" { 1 } else { -1 }, window, cx);
                cx.stop_propagation();
            }
            // Home and End are the first and the last row, and the page keys a page on, where the keyboard is on the list: the fields keep them for their text, and the search takes the chords instead.
            "home" | "end" | "pageup" | "pagedown" if plain && !keys.modifiers.shift && on_list => {
                self.edge(key, window, cx);
                cx.stop_propagation();
            }
            "left" | "right" if plain && !keys.modifiers.shift && on_list => {
                self.nudge(if key == "right" { 1 } else { -1 }, cx);
                cx.stop_propagation();
            }
            "space" if plain && on_list => {
                self.toggle_at_cursor(cx);
                cx.stop_propagation();
            }
            "/" if plain && on_list => {
                self.look(window, cx);
                cx.stop_propagation();
            }
            _ => {
                // A letter pressed with the keyboard on the list is the first of the words of a search.
                let letter = keys.key_char.as_deref().filter(|text| text.chars().count() == 1 && !text.chars().any(char::is_control));
                if let Some(letter) = letter.filter(|_| plain && on_list) {
                    self.look(window, cx);
                    let letter = letter.to_string();
                    self.search.update(cx, |field, cx| field.type_text(&letter, window, cx));
                    cx.stop_propagation();
                }
            }
        }
    }

    /// Escape: what is being edited gives back what was there; then the search that is typed is cleared; then the sheet closes.
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.edit.is_some() {
            self.cancel_edit(window, cx);
        } else if !self.search.read(cx).text().is_empty() {
            self.search.update(cx, |field, cx| field.clear(window, cx));
        } else {
            cx.emit(SheetEvent::Close);
        }
    }

    /// The keyboard goes to the search field, with what was typed there selected.
    pub(in crate::chat_ui) fn look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edit = None;
        self.menu = None;
        let focus = self.search.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.search.update(cx, |field, cx| field.select_all(window, cx));
        cx.notify();
    }

    /// Words typed as an input method delivers them (or a script types them): they go to the field that has the keyboard, and to the
    /// search when none has.
    pub(in crate::chat_ui) fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(edit) = self.edit.as_ref().filter(|edit| edit.field.read(cx).focus.is_focused(window)) {
            edit.field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        if !self.search.read(cx).focus.is_focused(window) {
            self.look(window, cx);
        }
        self.search.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    /// Enter in the search: the keyboard goes down to the rows.
    fn go_down_to_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.cursor = self.visible().first().cloned();
        self.scroll.scroll_to_item(self.lead());
        cx.notify();
    }

    /// The arrows: the keyboard goes to the next or the previous row.
    fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let ids = self.visible();
        if ids.is_empty() {
            return;
        }
        let at = self.cursor.as_ref().and_then(|cursor| ids.iter().position(|id| id == cursor));
        let next = match at {
            Some(at) => (at as isize + by).clamp(0, ids.len() as isize - 1) as usize,
            None if by > 0 => 0,
            None => ids.len() - 1,
        };
        self.cursor = Some(ids[next].clone());
        window.focus(&self.focus, cx);
        self.scroll.scroll_to_item(self.child_of(next));
        cx.notify();
    }

    /// An end of the list or a page on (`controls::step`): the light goes to the first or the last row that is listed, or a page away, and stops there; the keyboard goes to the list, as an arrow takes it.
    /// False where no row is listed, and the key is the field's.
    fn edge(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let ids = self.visible();
        if ids.is_empty() {
            return false;
        }
        let at = self.cursor.as_ref().and_then(|cursor| ids.iter().position(|id| id == cursor)).unwrap_or(0);
        let next = controls::step(at, key, ids.len(), controls::PAGE);
        self.cursor = Some(ids[next].clone());
        window.focus(&self.focus, cx);
        self.scroll.scroll_to_item(self.child_of(next));
        cx.notify();
        true
    }

    /// Enter on a row: a switch flips, a number or a text is edited, and the menu of an enum with many choices opens.
    fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(setting) = self.cursor_setting() else { return };
        if setting.redacted {
            return;
        }
        match &setting.kind {
            Kind::Bool => self.toggle_at_cursor(cx),
            Kind::Number | Kind::Text => self.begin_edit(&setting.id, window, cx),
            Kind::Choice(_) if is_menu(&setting) => self.open_menu(&setting.id, window, cx),
            _ => {}
        }
    }

    fn toggle_at_cursor(&mut self, cx: &mut Context<Self>) {
        let Some(setting) = self.cursor_setting().filter(|setting| matches!(setting.kind, Kind::Bool) && !setting.redacted) else { return };
        let Load::Ready(model) = &self.load else { return };
        let to = if model.is_on(&setting.id) { "false" } else { "true" };
        self.ask(&setting.id, to, cx);
    }

    /// Left and right on a row of a few choices: the one before or after what is chosen.
    fn nudge(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(setting) = self.cursor_setting().filter(|setting| !setting.redacted) else { return };
        let Kind::Choice(choices) = &setting.kind else { return };
        let Load::Ready(model) = &self.load else { return };
        if is_menu(&setting) {
            return;
        }
        let now = model.text(&setting.id);
        let at = choices.iter().position(|choice| *choice == now).map_or(0, |at| at as isize);
        let next = (at + by).clamp(0, choices.len() as isize - 1);
        if next != at {
            self.ask(&setting.id, &choices[next as usize], cx);
        }
    }

    // ---- editing a number or a text -----------------------------------------------------------------------------------

    /// The thin field opens on a row, with what was there selected, and the keyboard is in it.
    fn begin_edit(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Load::Ready(model) = &mut self.load else { return };
        let Some(setting) = model.setting(id).cloned() else { return };
        if !matches!(setting.kind, Kind::Number | Kind::Text) || setting.redacted {
            return;
        }
        model.forget(id);
        let text = model.text(id);
        let theme = self.theme;
        let field = cx.new(|cx| Field::new(tr!(NOT_SET), theme, 12.5, window, cx));
        field.update(cx, |field, cx| {
            field.preset(&text, window, cx);
            field.select_all(window, cx);
        });
        let typed = {
            let id = id.to_string();
            cx.subscribe_in(&field, window, move |this, _, _: &FieldEvent, _, cx| this.typed(&id, cx))
        };
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.menu = None;
        self.cursor = Some(id.to_string());
        self.edit = Some(Edit { id: id.to_string(), field, _changes: typed });
        cx.notify();
    }

    /// Typing after a refusal takes the refusal away: it was said of what was typed before.
    fn typed(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Load::Ready(model) = &mut self.load {
            model.forget(id);
        }
        cx.notify();
    }

    /// Enter in the thin field: what is typed is asked of omp. A number that is not one is refused here and the field stays, red, with the
    /// reason under it; the rest closes the field and the row shows what was asked.
    fn commit_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = &self.edit else { return };
        let (id, text) = (edit.id.clone(), edit.field.read(cx).text().to_string());
        if !matches!(self.ask(&id, &text, cx), Request::Refused(_)) {
            self.edit = None;
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// Esc in the thin field: what was there is there again, and nothing was asked.
    fn cancel_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(edit) = self.edit.take()
            && let Load::Ready(model) = &mut self.load
        {
            model.forget(&edit.id);
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    // ---- the menu of an enum with many choices ------------------------------------------------------------------------

    /// The choices of an enum with many are a menu under its button (the button knows where it was drawn); the one chosen is marked,
    /// and a choice is asked of omp when it is picked.
    fn open_menu(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Load::Ready(model) = &self.load else { return };
        let Some(setting) = model.setting(id).cloned() else { return };
        let Kind::Choice(choices) = setting.kind else { return };
        let current = model.text(id);
        let (left, top, bottom) = self.places.borrow().get(id).copied().unwrap_or((200.0, 200.0, 220.0));
        // Under the button; over it where the window has no room below, so that the menu does not hide the button it belongs to.
        let height = (choices.len() as f32 * MENU_ITEM + MENU_PAD).min(MENU_MOST);
        let below = bottom + height + controls::SM <= f32::from(scale::viewport(window).height);
        let at = (left, if below { bottom } else { (top - height).max(controls::SM) });
        let (view, key, id_owned) = (cx.entity().downgrade(), slug(id, || "setting".to_string()), id.to_string());
        let popup = crate::controls::build_menu(window, cx, Some(MENU_MOST), move |mut menu, _, _| {
            menu = menu.min_w(px(200.0));
            for choice in &choices {
                let (view, id, value) = (view.clone(), id_owned.clone(), choice.clone());
                let name = format!("omp-set-{key}-{}", slug(choice, || "value".to_string()));
                let title = SharedString::from(choice.clone());
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        let name = name.clone();
                        named(div().w_full().min_h(px(controls::MENU_ROW)).flex().items_center().text_size(px(12.5)).child(title.clone()), move || name)
                    })
                    .checked(*choice == current)
                    .on_click(move |_, _, cx| {
                        view.update(cx, |this, cx| {
                            this.ask(&id, &value, cx);
                        })
                        .ok();
                    }),
                );
            }
            menu
        });
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_menu(window, cx));
        window.focus(&popup.focus_handle(cx), cx);
        self.edit = None;
        self.cursor = Some(id.to_string());
        self.menu = Some(Menu { popup, at, _let_go: let_go });
        cx.notify();
    }

    fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    // ---- for a scripted run -------------------------------------------------------------------------------------------

    /// What the sheet says, as text: the state, the tabs and the rows with what each shows and how its last change stands.
    pub(in crate::chat_ui) fn report(&self, cx: &App) -> String {
        let mut out = String::new();
        match &self.load {
            Load::Reading => out.push_str("omp settings: reading\n"),
            Load::Failed { title, why } => out.push_str(&format!("omp settings: failed: {title} | {why}\n")),
            Load::Ready(model) => {
                out.push_str(&format!("omp settings: ready, tab {}, search {:?}\n", model.tab(), model.query()));
                let tabs: Vec<String> = model.tabs().iter().map(|tab| format!("{} {}", tab.name, tab.count)).collect();
                out.push_str(&format!("omp tabs: {}\n", tabs.join(", ")));
                let rows = model.rows();
                out.push_str(&format!("omp rows: {}, saving: {}\n", rows.len(), if model.busy() { "yes" } else { "no" }));
                for row in rows.iter().take(MOST_ROWS) {
                    let id = &row.setting.id;
                    let change = match model.change(id) {
                        Change::Idle => "idle".to_string(),
                        Change::Saving(text) => format!("saving {text}"),
                        Change::Saved => "saved".to_string(),
                        Change::Failed(why) => format!("failed {why}"),
                    };
                    let tab = row.tab.as_ref().map(|tab| format!(" in {tab}")).unwrap_or_default();
                    out.push_str(&format!("omp row {id}: {}{tab} = {:?}, {change}\n", row.label, model.text(id)));
                }
                // What a role's control says, in the words it is drawn with: the model, or `Not set`.
                for row in rows.iter().filter(|row| row.role) {
                    if let Some(role) = role_of(&row.setting.id) {
                        out.push_str(&format!("omp role {role}: {}\n", shown_of(&model.text(&row.setting.id))));
                    }
                }
            }
        }
        if let Some(cursor) = &self.cursor {
            out.push_str(&format!("omp cursor: {cursor}\n"));
        }
        if let Some(edit) = &self.edit {
            out.push_str(&format!("omp editing: {} {:?}\n", edit.id, edit.field.read(cx).text()));
        }
        out.push_str(&format!("omp foot: {}\n", self.foot));
        out
    }
}

// ---- drawing ------------------------------------------------------------------------------------------------------------

impl Render for Sheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        forget_named("omp-");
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
        let narrow = width < NARROW;
        // The page is the card less the tabs (when they are at its left) and the room around the rows.
        let stacked = (if narrow { width } else { width - TABS_WIDTH }) - 2.0 * (controls::SM + controls::MD) < STACK_BELOW;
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
        let header = self.header(window, cx);
        let body = self.body(narrow, stacked, window, cx);
        let foot = div()
            .flex_none()
            .px(px(controls::LG))
            .pt(px(controls::XS))
            .pb(px(controls::MD))
            .text_size(px(11.5))
            .line_height(px(16.0))
            .text_color(theme.text_faint)
            .child(SharedString::from(self.foot.clone()));
        let card = div()
            .w(px(width))
            .h(px(height))
            .flex()
            .flex_col()
            .overflow_hidden()
            .elevated(&theme, crate::design::SHEET)
            .p_0()
            // A click inside is not a click on the scrim; it takes the keyboard back to the sheet, and what was being edited is let go.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    if this.edit.is_some() {
                        this.cancel_edit(window, cx);
                    }
                    window.focus(&this.focus, cx);
                    cx.stop_propagation();
                }),
            )
            .child(header)
            .child(body)
            .child(named(foot, || "omp-foot".to_string()));
        let away: widgets::MenuDismiss = {
            let this = cx.entity();
            Rc::new(move |window, cx| {
                this.update(cx, |this, cx| this.close_menu(window, cx));
            })
        };
        named(
            // Tab walks the stops of the sheet round, and never the ones of the Thread under it.
            div()
                .id("omp-settings")
                .focus_trap("omp-settings-trap", &self.focus)
                .key_context("OmpSettings")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(theme.scrim)
                .on_key_down(cx.listener(Self::key_down))
                .on_mouse_down(MouseButton::Left, cx.listener(|_, _: &MouseDownEvent, _, cx| cx.emit(SheetEvent::Close)))
                .child(measure)
                .child(controls::arrive(card, "omp-settings-arrive"))
                .children(self.menu.as_ref().map(|menu| controls::popup_layer("omp-menu", &menu.popup, menu.at, away))),
            || "omp-settings".to_string(),
        )
    }
}

impl Sheet {
    /// The search over everything, and the way to close.
    fn header(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let focused = self.search.read(cx).focus.is_focused(window);
        let searching = !self.search.read(cx).text().is_empty();
        let focus = self.search.read(cx).focus.clone();
        let state = if focused { FieldState::Focused } else { FieldState::Rest };
        let well = named(
            controls::field_well(&theme, state)
                .id("omp-search-well")
                .flex_1()
                .min_w_0()
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                })
                .child(glyph(assets::SEARCH, controls::ICON, theme.text_dim))
                .child(div().flex_1().min_w_0().child(self.search.clone()))
                .when(searching, |well| {
                    well.child(named(
                        controls::small_button("omp-search-clear", assets::CLOSE, theme).on(Tone::Sunken).on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| {
                                this.search.update(cx, |field, cx| field.clear(window, cx));
                                window.focus(&this.focus, cx);
                            },
                        )),
                        || "omp-search-clear".to_string(),
                    ))
                }),
            || "omp-search".to_string(),
        );
        let close = named(
            controls::icon_button("omp-close", assets::CLOSE, theme)
                .on(Tone::Floating)
                .tip(tr!("Close"), Some(tr!("Esc")))
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SheetEvent::Close))),
            || "omp-close".to_string(),
        );
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .px(px(controls::MD))
            .pt(px(controls::MD))
            .pb(px(controls::SM))
            .child(well)
            .child(close)
    }

    /// The tabs, and the page that goes with them: at the left of it, or over it as a row of chips when the sheet is narrow.
    fn body(&mut self, narrow: bool, stacked: bool, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let tabs = self.tabs_view(narrow, cx);
        let page = self.page(stacked, window, cx);
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .when(narrow, |body| body.flex_col())
            .child(tabs)
            .child(div().flex_1().min_w_0().min_h_0().flex().flex_col().child(page))
    }

    fn tabs_view(&self, narrow: bool, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let (tabs, front, searching) = match &self.load {
            Load::Ready(model) => (
                model.tabs().into_iter().map(|tab| (tab.id, tab.name, Some(tab.count))).collect::<Vec<_>>(),
                model.tab().to_string(),
                model.searching(),
            ),
            // While the settings are read, or could not be, the tab that the sheet will be on is the one that shows.
            _ => (
                TABS.iter().map(|(id, name)| (id.to_string(), tr!(*name).to_string(), None)).collect(),
                start_tab(self.form, last_tab(self.form).as_deref()).to_string(),
                false,
            ),
        };
        if narrow {
            return div().flex_none().flex().flex_wrap().items_center().gap(px(controls::XS)).px(px(controls::MD)).pb(px(controls::SM)).children(
                tabs.into_iter().enumerate().map(|(ix, (id, name, count))| {
                    let active = id == front && !searching;
                    let label = match count {
                        Some(count) if searching => format!("{name} {count}"),
                        _ => name,
                    };
                    let key = id.clone();
                    named(
                        controls::chip(("omp-chip", ix), label, theme).on(Tone::Floating).selected(active).on_click(cx.listener(
                            move |this, _: &ClickEvent, window, cx| this.pick_tab(&id, window, cx),
                        )),
                        move || format!("omp-tab-{key}"),
                    )
                }),
            );
        }
        div()
            .w(px(TABS_WIDTH))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .px(px(controls::SM))
            .pb(px(controls::SM))
            .children(tabs.into_iter().enumerate().map(|(ix, (id, name, count))| {
                let active = id == front && !searching;
                let none = searching && count == Some(0);
                let key = id.clone();
                named(
                    div()
                        .id(("omp-tab", ix))
                        .w_full()
                        .h(px(32.0))
                        .flex_none()
                        .px(px(controls::MD))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(controls::SM))
                        .shaped(crate::design::Form::Control)
                        .cursor_pointer()
                        .text_size(px(13.0))
                        .text_color(if active {
                            theme.text
                        } else if none {
                            theme.text_faint
                        } else {
                            theme.text_dim
                        })
                        .when(active, |tab| tab.selected_tone(&theme, Tone::Floating))
                        .when(!active, |tab| tab.lit_shaped(&theme, Lit::Tab))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.pick_tab(&id, window, cx)))
                        .child(div().min_w_0().truncate().child(SharedString::from(name)))
                        .children(count.map(|count| {
                            div()
                                .flex_none()
                                .text_size(px(11.5))
                                .text_color(if searching && count > 0 { theme.text_dim } else { theme.text_faint })
                                .child(SharedString::from(count.to_string()))
                        })),
                    move || format!("omp-tab-{key}"),
                )
            }))
    }

    /// What the page says: that it is reading, that it could not, that nothing goes with the words, or the rows.
    fn page(&mut self, stacked: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mono = self.mono.clone();
        let model = match &self.load {
            Load::Reading => {
                return div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(controls::state_block(controls::Phase::Loading, controls::Room::Page, tr!("Reading omp's settings\u{2026}"), &theme).named("omp-reading"))
                    .into_any_element();
            }
            Load::Failed { title, why } => {
                let block = controls::StateBlock::failed(
                    controls::Room::Page,
                    title.clone(),
                    controls::Why::said(why, mono),
                    controls::Way::retry("omp-retry", cx.listener(|this, _: &ClickEvent, _, cx| this.read(cx))),
                    &theme,
                );
                // Over omp's own screen the way to omp's own screen is the one the person is on.
                let block = if self.form == Form::Chat {
                    block.also("omp-open-terminal", tr!("Open omp in Terminal"), cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SheetEvent::OpenTerminal)))
                } else {
                    block
                };
                return div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(block.named("omp-failed"))
                    .into_any_element();
            }
            Load::Ready(model) => model,
        };
        let rows = model.rows();
        if rows.is_empty() {
            let (title, hint) = if model.searching() {
                (tr!("No setting matches"), tr!("Try another word, or look through the tabs."))
            } else {
                (tr!("Nothing in this tab"), tr!("Another tab of omp's has settings."))
            };
            return div()
                .flex_1()
                .min_h_0()
                .flex()
                .items_center()
                .justify_center()
                .child(controls::state_block(controls::Phase::Empty, controls::Room::Page, title, &theme).icon(assets::SEARCH).hint(hint).named("omp-none"))
                .into_any_element();
        }
        let note = self.shows_note(model).then(|| {
            named(
                div().w_full().flex_none().px(px(controls::MD)).pb(px(controls::SM)).text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(tr!(APPEARANCE_NOTE)),
                || "omp-note".to_string(),
            )
        });
        let more = rows.len().saturating_sub(MOST_ROWS);
        let keyboard = window.last_input_was_keyboard();
        // The roles of omp's models are the first rows of the Model tab, with a head over them and another over the settings after them.
        let mut lines: Vec<AnyElement> = Vec::new();
        let mut after_roles = false;
        for (at, row) in rows.iter().take(MOST_ROWS).enumerate() {
            if row.role && at == 0 {
                lines.push(self.head(tr!(ROLES_HEAD), "omp-roles-head"));
            } else if after_roles && !row.role {
                lines.push(self.head(tr!(SETTINGS_HEAD), "omp-settings-head"));
            }
            after_roles = row.role;
            lines.push(self.row(at, row, model, keyboard, stacked, cx));
        }
        let list = div()
            .id("omp-page")
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(controls::SM))
            .pb(px(controls::MD))
            .flex()
            .flex_col()
            .children(note)
            .children(lines)
            .when(more > 0, |list| {
                list.child(
                    div()
                        .w_full()
                        .flex_none()
                        .px(px(controls::MD))
                        .py(px(controls::SM))
                        .text_size(px(12.0))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(tr_f!("{more} more. Type more of the word to narrow them.", more = more))),
                )
            });
        named(widgets::scrolling(list, &self.scroll), || "omp-page".to_string()).into_any_element()
    }

    /// The small word that heads a part of a page of rows: the five roles, and then the settings of the tab.
    fn head(&self, words: &'static str, name: &'static str) -> AnyElement {
        let theme = self.theme;
        named(
            div()
                .w_full()
                .flex_none()
                .px(px(controls::MD))
                .pt(px(controls::SM))
                .pb(px(controls::XS))
                .text_size(px(11.5))
                .font_weight(crate::theme::medium())
                .text_color(theme.text_faint)
                .child(words),
            move || name.to_string(),
        )
        .into_any_element()
    }

    /// One setting: its words at the left (what it is called, what it does, who decides when it is not the file, why a change was not
    /// made), its control at the right, and between them the mark of a change that is under way or was made.
    fn row(&self, at: usize, row: &Row<'_>, model: &Model, keyboard: bool, stacked: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let setting = row.setting;
        // A switch and a word are small and stay beside the words; a field, a row of choices and a menu button are wide.
        let stack = stacked && !setting.redacted && matches!(setting.kind, Kind::Number | Kind::Text | Kind::Choice(_));
        let id = setting.id.clone();
        let key = slug(&id, || at.to_string());
        let change = model.change(&id);
        let on_cursor = self.cursor.as_deref() == Some(id.as_str());
        let failure = match change {
            Change::Failed(why) => Some(why.clone()),
            _ => None,
        };
        let described = SharedString::from(setting.description.clone());
        // Two lines of it are shown; what does not fit is in the tip.
        let long = setting.description.chars().count() > 80;
        let title = div()
            .id(("omp-label", at))
            .min_w_0()
            .truncate()
            .text_size(px(13.5))
            .line_height(px(TITLE_LINE))
            .font_weight(crate::theme::medium())
            .text_color(theme.text)
            // What omp calls it: the id, which is also what the search reads.
            .tooltip(widgets::tip_of(id.clone(), None, theme))
            .child(SharedString::from(row.label.clone()));
        let head = div().flex().items_baseline().gap(px(controls::SM)).child(title).children(row.tab.clone().map(|tab| {
            div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(tab))
        }));
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(head)
            .when(!setting.description.is_empty(), |words| {
                words.child(
                    div()
                        .id(("omp-about", at))
                        .text_size(px(12.0))
                        .line_height(px(17.0))
                        .text_color(theme.text_dim)
                        .line_clamp(2)
                        .text_ellipsis()
                        .when(long, |about| about.tooltip(widgets::tip_of(setting.description.clone(), None, theme)))
                        .child(described.clone()),
                )
            })
            .children(model.winner(&id).map(|winner| {
                named(
                    div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(winner.words())),
                    {
                        let key = key.clone();
                        move || format!("omp-winner-{key}")
                    },
                )
            }))
            .children(failure.map(|why| {
                named(
                    div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.danger).child(SharedString::from(why)),
                    {
                        let key = key.clone();
                        move || format!("omp-failure-{key}")
                    },
                )
            }));
        // A place that is always there, so that the control does not move when the mark comes.
        let mark = div()
            .flex_none()
            .size(px(controls::ICON))
            .flex()
            .items_center()
            .justify_center()
            .children(match change {
                Change::Saving(_) => Some(named(
                    div().child(widgets::spinner(controls::ICON_SMALL, theme.text_faint, ("omp-saving", at))),
                    {
                        let key = key.clone();
                        move || format!("omp-saving-{key}")
                    },
                )),
                Change::Saved => Some(named(div().child(glyph(assets::CHECK, controls::ICON, theme.text_faint)), {
                    let key = key.clone();
                    move || format!("omp-saved-{key}")
                })),
                _ => None,
            });
        let control = self.control(at, setting, model, keyboard, cx);
        let row_id = id.clone();
        named(
            div()
                .id(("omp-row", at))
                .w_full()
                .flex_none()
                .relative()
                .min_h(px(scale::row_height(scale::Row::Setting)))
                .px(px(controls::MD))
                .py(px(scale::row_pad(scale::Row::Setting)))
                .shaped(crate::design::Form::Control)
                .flex()
                .when(stack, |line| line.flex_col().gap(px(controls::XS)))
                .when(!stack, |line| line.items_start().gap(px(controls::XL)))
                .when(on_cursor, |line| line.selected_tone(&theme, Tone::Floating))
                .when(!on_cursor, |line| line.lit_shaped(&theme, Lit::Row))
                .when(on_cursor && keyboard, |line| line.shadow(controls::focus_ring(&theme)))
                // A press on a row puts the arrow keys on it; the keyboard stays in the field that is being edited.
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                        this.cursor = Some(row_id.clone());
                        if this.edit.as_ref().is_none_or(|edit| edit.id != row_id) {
                            window.focus(&this.focus, cx);
                        }
                        cx.notify();
                    }),
                )
                .child(words)
                .child({
                    let line = div().flex_none().h(px(TITLE_LINE)).flex().items_center().gap(px(controls::SM));
                    // Under the words the control starts where they do and the mark follows it; beside them the mark is the control's left.
                    if stack { line.child(control).child(mark) } else { line.child(mark).child(control) }
                }),
            move || format!("omp-row-{key}"),
        )
        .into_any_element()
    }

    /// The control of a setting by its kind: a switch, a row of segments for up to four choices or a menu for more, a thin field for
    /// a number or a text, and a word for what cannot be edited here. `keyboard` is whether a key was the last input: the ring of an open menu is a key's.
    fn control(&self, at: usize, setting: &Setting, model: &Model, keyboard: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let id = setting.id.clone();
        let key = slug(&id, || at.to_string());
        let text = model.text(&id);
        let quiet = |words: &'static str| div().flex_none().text_size(px(12.5)).text_color(theme.text_faint).child(words);
        if setting.redacted {
            return named(quiet(tr!("Set (hidden)")), move || format!("omp-set-{key}")).into_any_element();
        }
        match &setting.kind {
            Kind::List | Kind::Record => {
                let tip = widgets::tip_with(
                    tr!("Not editable here").to_string(),
                    tr!("Edit this one in omp, in Terminal: type /settings there.").to_string(),
                    theme,
                );
                named(
                    div().id(("omp-plain", at)).flex_none().text_size(px(12.5)).text_color(theme.text_faint).tooltip(tip).child(tr!("Not editable here")),
                    move || format!("omp-set-{key}"),
                )
                .into_any_element()
            }
            Kind::Bool => named(
                div().id(("omp-switch-box", at)).flex().flex_none().child(
                    Switch::new(("omp-switch", at)).checked(text == "true").tab_stop(false).on_click(cx.listener(
                        move |this, flipped: &bool, _, cx| {
                            this.cursor = Some(id.clone());
                            this.ask(&id, if *flipped { "true" } else { "false" }, cx);
                        },
                    )),
                ),
                move || format!("omp-set-{key}"),
            )
            .into_any_element(),
            Kind::Choice(choices) if !is_menu(setting) => {
                let track = controls::segmented(theme).children(choices.iter().enumerate().map(|(ix, choice)| {
                    let (picked, value) = (id.clone(), choice.clone());
                    let name = format!("omp-set-{key}-{}", slug(choice, || ix.to_string()));
                    named(
                        controls::segment(("omp-segment", at * 10 + ix), choice.clone(), *choice == text, theme).on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                this.cursor = Some(picked.clone());
                                this.ask(&picked, &value, cx);
                            },
                        )),
                        move || name,
                    )
                }));
                named(track, move || format!("omp-set-{key}")).into_any_element()
            }
            Kind::Choice(_) => {
                let places = self.places.clone();
                let seen = {
                    let id = id.clone();
                    canvas(
                        move |bounds, _, _| {
                            places
                                .borrow_mut()
                                .insert(id.clone(), (scale::design(f32::from(bounds.left())), scale::design(f32::from(bounds.top())), scale::design(f32::from(bounds.bottom()))));
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                };
                let open = self.menu.is_some() && self.cursor.as_deref() == Some(id.as_str());
                let shown = shown_of(&text).to_string();
                named(
                    controls::field_well(&theme, FieldState::Rest)
                        .id(("omp-menu-button", at))
                        .relative()
                        .w(px(FIELD_WIDTH))
                        .cursor_pointer()
                        .justify_between()
                        .eased_hover_tone(&theme, Tone::Sunken)
                        // An open menu is told by the step of tone that the pointer gives; the ring is for a key (`controls::ring_shown`), and a click that opens the menu is not one.
                        .when(open, |well| well.bg(crate::design::hover(&theme, Tone::Sunken)))
                        .when(controls::ring_shown(open, keyboard), |well| well.shadow(controls::focus_ring(&theme)))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.open_menu(&id, window, cx)))
                        .child(div().min_w_0().truncate().text_color(if text.is_empty() { theme.text_faint } else { theme.text }).child(SharedString::from(shown)))
                        .child(glyph(assets::CHEVRON_DOWN, controls::ICON_SMALL, theme.text_faint))
                        .child(seen),
                    move || format!("omp-set-{key}"),
                )
                .into_any_element()
            }
            Kind::Number | Kind::Text => {
                let refused = matches!(model.change(&id), Change::Failed(_));
                if let Some(edit) = self.edit.as_ref().filter(|edit| edit.id == id) {
                    // The thin field, with the ring (or the red of a refusal): a click in it is its own and does not go on to the sheet.
                    let state = if refused { FieldState::Refused } else { FieldState::Focused };
                    return named(
                        controls::field_well(&theme, state)
                            .id(("omp-field", at))
                            .w(px(FIELD_WIDTH))
                            .cursor_text()
                            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                            .child(div().flex_1().min_w_0().child(edit.field.clone())),
                        move || format!("omp-set-{key}"),
                    )
                    .into_any_element();
                }
                let shown = shown_of(&text).to_string();
                named(
                    controls::field_well(&theme, FieldState::Rest)
                        .id(("omp-field", at))
                        .w(px(FIELD_WIDTH))
                        .cursor_text()
                        .eased_hover_tone(&theme, Tone::Sunken)
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.begin_edit(&id, window, cx)))
                        .child(div().min_w_0().truncate().text_color(if text.is_empty() { theme.text_faint } else { theme.text }).child(SharedString::from(shown))),
                    move || format!("omp-set-{key}"),
                )
                .into_any_element()
            }
        }
    }
}

// ---- the thread's side ---------------------------------------------------------------------------------------------------

/// What `ChatView` holds while the sheet is open.
pub(in crate::chat_ui) struct Open {
    pub(in crate::chat_ui) sheet: Entity<Sheet>,
    _events: Subscription,
}

impl ChatView {
    /// The agent of this Thread, when it has an in-window settings door (`vendors::settings_door`): omp, whose sheet asks omp for its
    /// settings, or an agent whose card has the facts of its own files (`agent_sheet`), whose settings are its page in Settings (`agent_page`). A Thread
    /// on another computer has the second no more: the page reads the files of this one.
    pub fn settings_agent(&self, cx: &App) -> Option<VendorId> {
        let vendor = crate::vendors::by_name(&self.terminal.read(cx).chat()?.who)?;
        crate::vendors::settings_door(vendor)?;
        (vendor == VendorId::Omp || self.local).then_some(vendor)
    }

    /// The label of the in-window settings door for the agent of this thread, when it has one (`vendors::settings_door`).
    pub fn settings_door(&self, cx: &App) -> Option<&'static str> {
        self.settings_agent(cx).and_then(crate::vendors::settings_door)
    }

    /// Whether the agent of this thread is omp: its sheet has tabs and a search, and its gear is in the footer.
    pub fn is_omp_thread(&self, cx: &App) -> bool {
        self.settings_agent(cx) == Some(VendorId::Omp)
    }

    /// The models that this thread offers, by the id that omp knows each by: what a role of omp's can be given.
    fn omp_models(&self, cx: &App) -> Vec<String> {
        let terminal = self.terminal.read(cx);
        let option = terminal.chat().and_then(|log| log.settings.iter().find(|setting| setting.id == "model" || setting.category == "model"));
        option.map(|setting| setting.choices.iter().map(|choice| choice.value.clone()).collect()).unwrap_or_default()
    }

    /// Opens the settings of this Thread's agent over it: omp's sheet, which `/settings` once more puts away, or the page of another agent in Settings (`open_settings`).
    pub fn toggle_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.omp_sheet.is_some() {
            self.close_settings(window, cx);
        } else {
            self.open_settings(window, cx);
        }
    }

    /// The settings of this Thread's agent: omp's sheet over the Thread, or for any other agent its page in Settings, which the window opens (`Shell::open_agent_settings`: Settings are a
    /// sheet over the window, so the person does not leave the Thread). The page is no sheet of this Thread's, so there is nothing here to toggle: the door asked again asks again.
    pub(in crate::chat_ui) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.settings_agent(cx) {
            Some(VendorId::Omp) => self.open_omp_settings(window, cx),
            Some(vendor) => {
                // The list of the `/` menu that the row was chosen in is let go, as omp's sheet lets it go.
                self.offering = None;
                cx.emit(ChatEvent::AgentSettings(vendor));
                cx.notify();
            }
            None => {}
        }
    }

    pub(in crate::chat_ui) fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_omp_settings(window, cx);
    }

    fn open_omp_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.omp_sheet.is_some() || !self.is_omp_thread(cx) {
            return;
        }
        let (runner, profile, machine) = self.omp_runner(cx);
        self.open_omp_settings_with_runner(runner, profile, machine, window, cx);
    }

    pub(in crate::chat_ui) fn open_omp_settings_with_runner(
        &mut self,
        runner: Arc<dyn Runner + Send + Sync>,
        profile: Option<PathBuf>,
        machine: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let live = self.terminal.read(cx).chat().is_some_and(|log| log.can_rewind);
        let line = foot_by(Form::Chat, profile.as_deref(), crate::procinfo::home().as_deref(), machine.as_deref(), picks_up(live));
        let (theme, mono, computer) = (self.theme, self.mono.clone(), machine.clone());
        // The roles are written into the profile's file on this computer: a Thread on another computer has no rows for them.
        let roles = if !self.local {
            None
        } else if self.terminal.read(cx).chat().and_then(|log| log.account_told()).is_some() {
            profile
        } else {
            crate::acp::omp_rpc::omp_agent_dir()
        };
        let setup = Setup { runner, machine: computer, foot: line, form: Form::Chat, models: self.omp_models(cx), roles };
        let sheet = cx.new(|cx| Sheet::new(theme, mono, setup, window, cx));
        let events = cx.subscribe_in(&sheet, window, |this, _, event: &SheetEvent, window, cx| match event {
            SheetEvent::Close => this.close_omp_settings(window, cx),
            SheetEvent::OpenTerminal => {
                this.close_omp_settings(window, cx);
                cx.emit(ChatEvent::OpenTerminal);
            }
        });
        let focus = sheet.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.omp_sheet = Some(Open { sheet, _events: events });
        self.offering = None;
        cx.notify();
    }

    pub(in crate::chat_ui) fn close_omp_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.omp_sheet.take().is_some() {
            window.focus(&self.focus, cx);
            // The sheet has the approval mode among its settings, so the chip of the access reads it again.
            self.approval_refresh(cx);
            cx.notify();
        }
    }

    /// Whether the window may ask omp's `config` by itself, with no sheet open (the chip of the approval does). A test never runs the program: it asks only the stand-in it has put in its place
    /// (`stand_in_for_omp`), and only for a Thread on this computer, whose runner that is.
    pub(in crate::chat_ui) fn may_ask_omp_config(&self) -> bool {
        #[cfg(test)]
        {
            self.local && STAND_IN.with(|cell| cell.borrow().is_some())
        }
        #[cfg(not(test))]
        {
            true
        }
    }

    /// The `/settings` that was written is taken out of the field as a message that was sent is, and none of it is kept as a draft.
    pub(in crate::chat_ui) fn leave_the_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.draft_task = None;
        let mut keys = self.current_draft_keys(cx);
        for old in &self.draft_keys {
            if !keys.contains(old) {
                keys.push(old.clone());
            }
        }
        if let Some(state_dir) = crate::scrollsave::draft_state_dir() {
            crate::scrollsave::clear_draft_in(&state_dir, &keys);
        }
        self.composer.update(cx, |input, cx| input.set_value("", window, cx));
        self.draft_edited = false;
        self.empty = true;
        self.offering = None;
        cx.notify();
    }

    /// What the sheet says, for a scripted run: nothing while it is shut.
    pub fn omp_settings_report(&self, cx: &App) -> Option<String> {
        self.omp_sheet.as_ref().map(|open| open.sheet.read(cx).report(cx))
    }

    /// Where omp's `config` is run for this thread: on this computer with the thread's profile (an account's folder, unless the
    /// environment already names one), or on the thread's computer over ssh. The profile and the computer are for the foot line.
    pub(in crate::chat_ui) fn omp_runner(&self, cx: &App) -> (Arc<dyn Runner + Send + Sync>, Option<PathBuf>, Option<String>) {
        let log = self.terminal.read(cx).chat();
        if log.and_then(|log| log.declared.as_ref()).is_some_and(|said| !said.agent.is_empty() && said.agent != VendorId::Omp.spec().key) {
            return (Arc::new(Unknown(super::profile::unavailable())), None, None);
        }
        let account = log.and_then(|log| log.account_told());
        let cwd = log.map(|log| log.cwd.as_str()).filter(|folder| !folder.is_empty());
        if self.local {
            let (runner, profile) = local_runner(account, cwd);
            return (runner, profile, None);
        }
        let name = self.machine.clone().unwrap_or_default();
        let (config, _) = crate::config::Config::load();
        let profile = account.filter(|name| !name.is_empty() && crate::accounts::valid_profile_name(name).is_ok()).map(PathBuf::from);
        (remote_runner(&config, &name, account, cwd), profile, Some(name).filter(|name| !name.is_empty()))
    }
}

/// Where omp's `config` is run on this computer: with the folder of the account that is active for omp, unless the environment already
/// names a folder. The second is the folder for the foot line, when it is not omp's own.
fn local_runner(account: Option<&str>, cwd: Option<&str>) -> (Arc<dyn Runner + Send + Sync>, Option<PathBuf>) {
    #[cfg(test)]
    if let Some(runner) = STAND_IN.with(|cell| cell.borrow().clone()) {
        return (runner, None);
    }
    // A folder that the person moved omp's to with a variable of their shell is given to omp's `config` as their terminal would give it: this window may have none of the variables itself (`moved_homes`).
    let moved = |name: &'static str| crate::moved_homes::var_os(name).filter(|value| !value.is_empty()).map(|value| (name, value));
    let given = moved("OMP_CODING_AGENT_DIR").or_else(|| moved(PROFILE_VARIABLE)).or_else(|| moved("PI_CONFIG_DIR"));
    let dir = match super::profile::local(account, given.is_some()) {
        Ok(dir) => dir,
        Err(error) => return (Arc::new(Unknown(error)), None),
    };
    let mut env = Vec::new();
    if let Some(dir) = &dir {
        env.push((PROFILE_VARIABLE.to_string(), dir.to_string_lossy().into_owned()));
    }
    if let Some((variable, way)) = given.filter(|(variable, _)| dir.is_none() && std::env::var_os(variable).is_none()) {
        env.push((variable.to_string(), way.to_string_lossy().into_owned()));
    }
    let home = crate::procinfo::home().unwrap_or_default();
    let folder = dir.unwrap_or_else(|| crate::vendors::omp::omp_folder_from(&home, crate::moved_homes::var_os, None));
    let profile = (folder != home.join(".omp").join("agent") || account.is_some()).then_some(folder);
    let mut runner = omp_config::Local::new(env);
    if let Some(cwd) = cwd {
        let home = crate::os_paths::home_var().map(PathBuf::from);
        let folder = PathBuf::from(crate::keymap::scripts::expand_home(cwd, home.as_deref()));
        if !folder.is_absolute() {
            return (Arc::new(Unknown(super::profile::unavailable())), None);
        }
        runner.folder = Some(folder);
    }
    (Arc::new(runner), profile)
}

/// Where it is run for the computer `name` of the config: over ssh. A name the config does not know is a runner that says so on every call.
fn remote_runner(config: &crate::config::Config, name: &str, account: Option<&str>, cwd: Option<&str>) -> Arc<dyn Runner + Send + Sync> {
    match crate::control::find_machine(config, name) {
        Ok(machine) => match account.filter(|name| !name.is_empty()) {
            Some(name) => Arc::new(super::profile::NamedRemote::new(machine, name, cwd)),
            None => Arc::new(omp_config::Remote { machine, env: Vec::new(), folder: cwd.map(str::to_owned) }),
        },
        Err(why) => Arc::new(Unknown(Error::Ssh(why))),
    }
}

/// The variable that names omp's folder of its own for a profile.
const PROFILE_VARIABLE: &str = "PI_CODING_AGENT_DIR";

#[cfg(test)]
thread_local! {
    /// What a test runs omp's `config` through where the program would be run on this computer: a window test of `workspace` opens the
    /// sheet through the menu of a pane and cannot hand the runner over. A window is one thread, so this is one for each test.
    static STAND_IN: RefCell<Option<Arc<dyn Runner + Send + Sync>>> = const { RefCell::new(None) };
}

/// Puts this stand-in in place of omp's `config` on this computer for as long as the guard lives, and no program is run.
#[cfg(test)]
pub(crate) fn stand_in_for_omp(runner: Arc<dyn Runner + Send + Sync>) -> impl Drop {
    struct Put;
    impl Drop for Put {
        fn drop(&mut self) {
            STAND_IN.with(|cell| *cell.borrow_mut() = None);
        }
    }
    STAND_IN.with(|cell| *cell.borrow_mut() = Some(runner));
    Put
}

// ---- the screen's side ---------------------------------------------------------------------------------------------------

/// What a pane holds while the sheet is open over omp's own screen, the Terminal form of the agent: the same sheet as `Open` is for a
/// Thread. The pane's menu opens it (`workspace::omp_door`); it begins on Appearance, which is what omp's screen shows of its own
/// settings, and it says that the omp that is running has a change at once.
pub(crate) struct Door {
    sheet: Entity<Sheet>,
    _events: Subscription,
}

impl Door {
    /// Opens the sheet over the screen of the omp that runs on `machine` (this computer when None). `put_away` is what the holder does when the
    /// sheet asks to be closed (Esc, a click outside, its button). The roles are text here: a screen has no list of models to pick from.
    pub(crate) fn open<T: 'static>(
        theme: Theme,
        machine: Option<String>,
        config: &crate::config::Config,
        window: &mut Window,
        cx: &mut Context<T>,
        put_away: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
    ) -> Self {
        let (runner, profile, roles) = match machine.as_deref() {
            None => {
                let (runner, profile) = local_runner(None, None);
                (runner, profile, crate::acp::omp_rpc::omp_agent_dir())
            }
            Some(name) => (remote_runner(config, name, None, None), None, None),
        };
        // The foot of a screen's sheet is about omp itself, which watches the file: the word for a Thread is not read.
        let line = foot_by(Form::Terminal, profile.as_deref(), crate::procinfo::home().as_deref(), machine.as_deref(), picks_up(false));
        let mono = SharedString::from(config.font.family.clone());
        let setup = Setup { runner, machine, foot: line, form: Form::Terminal, models: Vec::new(), roles };
        let sheet = cx.new(|cx| Sheet::new(theme, mono, setup, window, cx));
        let events = cx.subscribe_in(&sheet, window, move |this, _, event: &SheetEvent, window, cx| {
            if matches!(event, SheetEvent::Close) {
                put_away(this, window, cx);
            }
        });
        let focus = sheet.read(cx).focus.clone();
        window.focus(&focus, cx);
        Door { sheet, _events: events }
    }

    /// The sheet, to be drawn over the pane's body.
    pub(crate) fn element(&self) -> AnyElement {
        self.sheet.clone().into_any_element()
    }

    /// The look of the window changed.
    pub(crate) fn set_theme(&self, theme: Theme, cx: &mut App) {
        self.sheet.update(cx, |sheet, cx| sheet.set_theme(theme, cx));
    }

    /// Types, as the input method would: into the sheet's search, or into the field it has open.
    pub(crate) fn type_text(&self, text: &str, window: &mut Window, cx: &mut App) {
        self.sheet.update(cx, |sheet, cx| sheet.type_text(text, window, cx));
    }

    /// Where the keyboard is when it is in the sheet and not in one of its fields.
    pub(crate) fn focus(&self, cx: &App) -> FocusHandle {
        self.sheet.read(cx).focus.clone()
    }

    /// What the sheet says, for a scripted run.
    pub(crate) fn report(&self, cx: &App) -> String {
        self.sheet.read(cx).report(cx)
    }
}

/// When a thread that is running has a change: omp's own screen and its `--mode rpc` watch the file (`live = true`),
/// while `omp acp` reads it when it starts (`live = false`).
fn picks_up(live: bool) -> PicksUp {
    if live { PicksUp::Live } else { PicksUp::Next }
}
