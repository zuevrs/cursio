//! A scoped view inside the Files dock. The chooser is a child of the
//! dock so scrolling, window resizing and a change of side cannot move it outside.
use super::*;
use crate::assistants::id::AssistantId;
use crate::design::{self, Form, Lit, Shaped, Surface as _, Tone};
use crate::whole_letters::WholeLetters as _;
use gpui_kit::AnyElement;
use gpui_kit::component::input::{Textarea, TextareaState};

pub(in crate::workspace) struct Panel {
    pub(super) pane: PaneId,
    pub(super) owner: Option<AssistantId>,
    pub(super) scope: Option<Scope>,
    pub(super) locations: Option<Picker>,
    pub(super) page: Option<Page>,
    pub(super) rows: Vec<Row>,
    search: Option<Entity<Field>>,
    observed: Option<u64>,
    form: Option<WriteForm>,
    // The panel alone holds a strong reference. A late read must never reopen a closed page.
    live: Rc<()>,
}

struct WriteForm {
    input: WriteInput,
    saving: bool,
    error: Option<String>,
}

enum WriteInput {
    Edit(std::sync::Arc<path::Edit>, Entity<TextareaState>),
    New(bool, Entity<Field>),
}

fn write_error(error: path::WriteError) -> String {
    use path::WriteError::*;
    match error {
        Conflict => tr!("This file changed on the disk after you began.").into(),
        InvalidName => tr!("the name is not allowed").into(),
        Exists => tr!("That name is taken or has nothing in it").into(),
        TooLarge => tr!("This file is too big to edit here.").into(),
        InvalidText => tr!("This file is not text that a save would write back as it is.").into(),
        Denied => tr!("Check the assistant’s folder and Project access, then reopen Files.").into(),
        Disk(why) => why,
    }
}

pub(super) struct Picker {
    rows: Vec<(Row, String)>,
    cursor: usize,
    scroll: ScrollHandle,
}

impl Panel {
    pub(super) fn writing(&self) -> bool { self.form.is_some() }

    fn revalidate(&mut self, store: &crate::assistants::store::Store, people: &crate::assistants::snapshot::Snapshot,
        tie: Option<&Of>, thread: Option<&Path>)
    {
        let Some(scope) = &self.scope else { return };
        let same = tie == Some(&scope.tie) && thread == Some(scope.thread.as_path())
            && if self.observed == Some(people.revision()) {
                scope.folder.current()
            } else {
                Scope::resolve(store, people, scope.tie.clone(), scope.thread.clone(), Some(scope.selected)).as_ref() == Some(scope)
            };
        self.observed = Some(people.revision());
        if same { return }
        self.form = None;
        self.live = Rc::new(());
        self.scope = None;
        self.locations = None;
        self.page = None;
        self.search = None;
        self.rows = recovery_rows();
    }

    fn browsing(&self) -> Option<&Folder> {
        match self.page.as_ref()?.origin() {
            Page::Browse(folder) | Page::File { folder, .. } => Some(folder),
            _ => None,
        }
    }

    fn siblings(&self) -> Option<(&[Row], &str)> {
        match self.page.as_ref()?.origin() {
            Page::File { siblings, name, .. } if !siblings.is_empty() => Some((siblings, name)),
            _ => None,
        }
    }

    pub(in crate::workspace) fn has_siblings(&self) -> bool {
        self.siblings().is_some()
    }
}

fn picker_room(width: f32, height: f32, top: f32) -> (f32, f32) {
    ((width - 2.0 * design::SM).clamp(0.0, 200.0), (height - top - design::SM).max(0.0))
}

impl Workspace {
    pub(super) fn files_panel_rows(&mut self, pane: PaneId, scope: Option<Scope>, rows: Vec<Row>, page: Option<Page>,
        window: &mut Window, cx: &mut Context<Self>) -> std::rc::Weak<()>
    {
        let owner = scope.as_ref().map(|held| held.tie.assistant.clone()).or_else(|| self.files_settings_owner(pane, cx));
        let live = Rc::new(());
        let request = Rc::downgrade(&live);
        let first = self.files.card.assistant.is_none();
        self.files.card.assistant = Some(Panel { pane, owner, scope, rows, page, live, locations: None, search: None, form: None, observed: None });
        if first {
            if self.zen_on() { self.leave_zen(window, cx); }
            self.board_gives_way(window, cx);
            // The sheet routes focus by the host view. A stale Changes view would
            // reopen the ordinary repository panel and discard this scope.
            self.follow_panel_memory();
            self.files.card.view = card::View::Files;
            self.files.open = true;
            self.files_menu = None;
            self.close_panel_menu();
            self.say_if_no_room(window, cx);
            self.touch(cx);
        }
        cx.notify();
        request
    }

    pub(in crate::workspace) fn follow_assistant_files(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(panel) = &self.files.card.assistant else { return false };
        if !self.files.open || self.tabs.get(self.active).is_none_or(|tab| tab.focused != panel.pane) {
            self.files.card.assistant = None;
            return false;
        }
        // Never leave a preview from a revoked grant on screen. Every action additionally
        // checks the live store and the directory identity before starting a read.
        if panel.scope.is_some() {
            let people = self.assistants_seen().snapshot;
            let tie = self.tie_of_pane(panel.pane, &people, cx);
            let thread = self.panes.get(&panel.pane).and_then(|pane| pane.terminal.read(cx).chat()?.folder());
            self.files.card.assistant.as_mut().unwrap().revalidate(&self.assistants.store, &people, tie.as_ref(), thread.as_deref());
        }
        true
    }

    pub(in crate::workspace) fn find_assistant_file(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(panel) = &self.files.card.assistant else { return false };
        let folder = panel.browsing().cloned().unwrap_or_default();
        self.files_action(Page::Find(folder), window, cx);
        true
    }

    pub(super) fn files_find(&mut self, folder: Folder, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.files.card.assistant.as_mut() else { return };
        if let Some(field) = &panel.search {
            field.update(cx, |field, cx| {
                window.focus(&field.focus, cx);
                field.select_all(window, cx);
            });
            return;
        }
        let field = cx.new(|cx| Field::new(tr!("File name or relative path in this folder"), self.theme, 12.5, window, cx));
        field.update(cx, |field, cx| {
            field.preset(&folder.query, window, cx);
            window.focus(&field.focus, cx);
            field.select_all(window, cx);
        });
        panel.search = Some(field);
        cx.notify();
    }

    pub(super) fn files_write_action(&mut self, action: Page, scope: Scope, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.files.card.assistant.as_mut() else { return };
        if panel.form.as_ref().is_some_and(|form| form.saving) { return }
        let Some(folder) = panel.browsing().cloned() else { return };
        let input = match action {
            Page::Edit(edit) => {
                let field = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).submit_on_enter(false));
                field.update(cx, |field, cx| field.set_value(edit.text().to_owned(), window, cx));
                window.focus(&field.focus_handle(cx), cx);
                WriteInput::Edit(edit, field)
            }
            Page::New(directory) => {
                let label = if directory { tr!("New folder") } else { tr!("New file") };
                let field = cx.new(|cx| Field::new(label, self.theme, 12.5, window, cx));
                window.focus(&field.read(cx).focus.clone(), cx);
                WriteInput::New(directory, field)
            }
            Page::Cancel => {
                panel.form = None;
                window.focus(&self.card_stop_handle("assistant-files-folder", cx), cx);
                return;
            }
            Page::Save => {
                let Some(form) = &mut panel.form else { return };
                let Some(page) = panel.page.clone() else { return };
                let (edit, text) = match &form.input {
                    WriteInput::Edit(edit, field) => (Some(edit.clone()), field.read(cx).value().to_string()),
                    WriteInput::New(_, field) => (None, field.read(cx).text().to_owned()),
                };
                let directory = matches!(form.input, WriteInput::New(true, _));
                form.saving = true;
                form.error = None;
                let pane = panel.pane;
                let live = Rc::downgrade(&panel.live);
                let store = self.assistants.store.clone();
                let held = scope.clone();
                cx.spawn_in(window, async move |this, cx| {
                    let result: Result<Page, path::WriteError> = cx.background_executor().spawn(async move {
                        let access = path::Access {
                            store: &store, owner: &held.tie.assistant, grant: &held.grant, revision: held.owner_revision,
                            thread: &held.thread, project: &held.tie.project, binding: held.tie.binding.as_ref(),
                        };
                        if let Some(edit) = edit {
                            held.folder.write_file(&access, &edit, &text)?;
                            Ok(page)
                        } else {
                            held.folder.create_entry(&access, &folder.relative, &text, directory)?;
                            // Clear old filters and reveal the new entry even beyond the first page.
                            let index = held.folder.list(&folder.relative, "")
                                .and_then(|list| list.entries.iter().position(|(_, name)| name == &text));
                            let offset = index.unwrap_or_default() / rows::PAGE * rows::PAGE;
                            let query = if index.is_none() { text } else { String::new() };
                            Ok(Page::Browse(Folder { relative: folder.relative, offset, query, ..Folder::default() }))
                        }
                    }).await;
                    let _ = this.update_in(cx, |this, window, cx| {
                        if live.upgrade().is_none() { return }
                        if this.files_for_assistant(pane, Some(scope.selected), cx).as_ref() != Some(&scope) {
                            return this.files_recover(pane, window, cx);
                        }
                        match result {
                            Ok(page) => {
                                window.focus(&this.card_stop_handle("assistant-files-folder", cx), cx);
                                this.files_load(pane, scope, page, window, cx);
                            }
                            Err(error) => {
                                if let Some(form) = this.files.card.assistant.as_mut().and_then(|panel| panel.form.as_mut()) {
                                    form.saving = false;
                                    form.error = Some(write_error(error));
                                    cx.notify();
                                }
                            }
                        }
                    });
                }).detach();
                return;
            }
            _ => return,
        };
        panel.search = None;
        panel.form = Some(WriteForm { input, saving: false, error: None });
    }

    fn assistant_write_form(&self, form: &WriteForm, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mut body = div().flex_1().min_h_0().flex().flex_col().p(px(design::SM)).gap(px(design::SM));
        let (key, label) = match &form.input {
            WriteInput::Edit(_, field) => {
                let area = div().flex_1().min_h_0().w_full().text_color(theme.text)
                    .font_family(SharedString::from(self.config.font.code_mono().to_string()))
                    .whole_letters_of(field)
                    .child(Textarea::new(field).appearance(false).bordered(false).readonly(form.saving)
                        .h_full().text_size(px(12.0)).line_height(px(18.0)));
                body = body.child(probe::named(area, || "assistant-files-editor".into()));
                ("save", tr!("Save"))
            }
            WriteInput::New(_, field) => {
                let well = files_view::search_well(&theme, field.read(cx).focus.is_focused(window))
                    .flex_none().cursor_text().child(div().flex_1().min_w_0().child(field.clone()))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        let action = match event.keystroke.key.as_str() {
                            "enter" => Page::Save,
                            "escape" => Page::Cancel,
                            _ => return,
                        };
                        this.files_action(action, window, cx);
                        cx.stop_propagation();
                    }));
                body = body.child(probe::named(well, || "assistant-files-name".into()));
                ("create", tr!("Create"))
            }
        };
        if let Some(error) = &form.error {
            let note = div().text_size(px(12.0)).text_color(theme.warn).child(SharedString::from(error.clone()));
            body = body.child(probe::named(note, || "assistant-files-error".into()));
        }
        let mut bar = div().flex_none().flex().items_center().gap(px(design::XS));
        if form.saving {
            let status = if key == "save" { tr!("Saving…") } else { tr!("Creating…") };
            bar = bar.child(div().text_size(px(12.0)).text_color(theme.text_dim).child(status));
        } else {
            bar = bar.child(self.files_control(key, Page::Save, controls::chip("files-write", label, theme), window, cx))
                .child(self.files_control("cancel", Page::Cancel, controls::chip("files-cancel", tr!("Cancel"), theme), window, cx));
        }
        body.child(bar).into_any_element()
    }

    fn folder_name(&self, root: &Path) -> String {
        if crate::assistants::store::is_home(&root.to_string_lossy()) {
            tr!("Personal files").into()
        } else {
            self.config.project_label(root)
        }
    }

    pub(super) fn files_locations(&mut self, pane: PaneId, scope: &Scope, window: &mut Window, cx: &mut Context<Self>) {
        let people = self.assistants.store.read();
        let Some(one) = people.get(&scope.tie.assistant).filter(|_| scope.held_in(&people)) else {
            return self.files_recover(pane, window, cx);
        };
        let labels = one.allowed.iter().map(|grant| {
            let root = Path::new(&grant.root);
            if crate::assistants::store::is_home(&grant.root) {
                return (crate::assistants::store::owner_of_home(&grant.root).as_ref() == Some(&one.id))
                    .then(|| tr!("Personal files").to_owned());
            }
            path::location(root).then(|| self.config.project_label(root))
        });
        let home = crate::procinfo::home();
        let mut rows: Vec<_> = rows::locations(labels).into_iter().map(|row| {
            let place = match &row.2 {
                Some(Page::Select(index)) => {
                    let path = if *index == scope.selected { scope.folder.path() } else { Path::new(&one.allowed[*index].root) };
                    assistant_allow::place_of(path, home.as_deref(), 29)
                }
                _ => String::new(),
            };
            (row, place)
        }).collect();
        rows.sort_by_key(|(row, _)| match &row.2 {
            Some(Page::Select(index)) => usize::from(!crate::assistants::store::is_home(&one.allowed[*index].root)),
            _ => 2,
        });
        let cursor = rows.iter().position(|(row, _)| matches!(row.2, Some(Page::Select(i)) if i == scope.selected)).unwrap_or(0);
        let scroll = ScrollHandle::new();
        scroll.scroll_to_item(cursor);
        if let Some(panel) = self.files.card.assistant.as_mut() {
            panel.locations = Some(Picker { rows, cursor, scroll });
            window.focus(&self.card_stop_handle("assistant-files-picker", cx), cx);
        }
    }

    // A native pick can select an existing grant. A new folder still needs the ordinary access confirmation.
    pub(super) fn files_choose(&mut self, pane: PaneId, scope: Scope, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = &self.files.card.assistant else { return };
        let live = Rc::downgrade(&panel.live);
        let at = window.mouse_position();
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: false, directories: true, multiple: false, prompt: Some(tr!("Choose").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = asked.await else { return };
            let Some(folder) = paths.into_iter().next() else { return };
            let _ = this.update_in(cx, |this, window, cx| {
                if live.upgrade().is_none() || this.files_for_assistant(pane, Some(scope.selected), cx).as_ref() != Some(&scope) { return }
                let people = this.assistants.store.read();
                let Some(one) = people.get(&scope.tie.assistant).filter(|_| scope.held_in(&people)) else { return };
                if let Some(index) = one.allowed.iter().position(|grant| Path::new(&grant.root) == folder) {
                    this.files_action(Page::Select(index), window, cx);
                } else if this.add_access_project(one.id.clone(), pane, one.revision, at, window, cx) {
                    this.assistant_allow_take_folder(&one.id, folder, window, cx);
                } else {
                    this.open_assistant_preferences(one.id.clone(), false, window, cx);
                }
            });
        }).detach();
    }

    fn files_picker_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picker) = self.files.card.assistant.as_mut().and_then(|panel| panel.locations.as_mut()) else { return };
        let action = match key {
            "escape" | "tab" => Page::Locations,
            "enter" | "space" => {
                let Some(action) = picker.rows[picker.cursor].0.2.clone() else { return };
                action
            }
            _ => {
                picker.cursor = controls::walk(key, picker.cursor, picker.rows.len(), false)
                    .unwrap_or_else(|| controls::step(picker.cursor, key, picker.rows.len(), controls::PAGE));
                picker.scroll.scroll_to_item(picker.cursor);
                cx.notify();
                return;
            }
        };
        self.files_action(action, window, cx);
    }

    fn files_picker(&self, picker: &Picker, selected: usize, rect: Rect, top: f32, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let (width, height) = picker_room(rect.w, rect.h, top);
        let rows: Vec<_> = picker.rows.iter().enumerate().map(|(i, (Row(label, key, action), place))| {
            let checked = matches!(action, Some(Page::Select(index)) if *index == selected);
            let choose = matches!(action, Some(Page::Choose));
            let action = action.clone();
            let text = div().flex_1().min_w_0().flex().flex_col()
                .child(div().truncate().child(SharedString::from(label.clone())))
                .when(!place.is_empty(), |row| row.child(div().text_size(px(11.0)).text_color(theme.text_faint)
                    .truncate().child(SharedString::from(place.clone()))));
            let row = div().id(("assistant-location", i)).flex_none().flex().items_center()
                .px(px(design::SM)).py(px(design::HALF)).gap(px(design::XS))
                .text_size(px(12.0)).text_color(if choose { theme.text_dim } else { theme.text })
                .cursor_pointer().lit(&theme, Lit::Menu)
                .when(i == picker.cursor, |row| row.selected_tone(&theme, Tone::Floating))
                .child(text).when(checked, |row| row.child(glyph(assets::CHECK, 13.0, theme.accent)))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    if let Some(action) = action.clone() { this.files_action(action, window, cx); }
                    cx.stop_propagation();
                }));
            div().flex_none()
                .when(choose, |line| line.child(div().my(px(design::XS)).h(px(1.0)).bg(design::line(&theme, Tone::Floating))))
                .child(probe::named(row, || format!("assistant-files-{key}")))
        }).collect();
        let picker = div().id("assistant-files-picker").absolute().right(px(design::SM)).top(px(top))
            .w(px(width)).max_h(px(height)).occlude().elevated(&theme, design::POP.list())
            .track_focus(&self.card_stop_handle("assistant-files-picker", cx))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.files_picker_key(&event.keystroke.key, window, cx);
                cx.stop_propagation();
            }))
            .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, window, cx| {
                if this.files.card.assistant.as_ref().is_some_and(|panel| panel.locations.is_some()) {
                    this.files_action(Page::Locations, window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(div().id("assistant-files-choices").max_h(px((height - 2.0 * design::XS).max(0.0)))
                .flex().flex_col().overflow_y_scroll().track_scroll(&picker.scroll).children(rows));
        probe::named(picker, || "assistant-files-menu".into()).into_any_element()
    }

    fn files_control(&self, key: &str, action: Page, element: impl IntoElement, window: &Window, cx: &mut Context<Self>) -> Stateful<gpui_kit::Div> {
        let name = format!("assistant-files-{key}");
        let click = action.clone();
        let live = self.files.card.assistant.as_ref().map(|panel| Rc::downgrade(&panel.live));
        let press = live.clone();
        let button = div().id(SharedString::from(name.clone())).cursor_pointer().min_w_0().child(element)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                if press.as_ref().and_then(std::rc::Weak::upgrade).is_some() {
                    this.files_action(click.clone(), window, cx);
                }
                cx.stop_propagation();
            }));
        // The original find probe moves from the launcher to the well while the field is open.
        let in_use = key == "find" && self.files.card.assistant.as_ref().is_some_and(|panel| panel.search.is_some());
        let button = button.when(!in_use, |button| probe::named(button, || name.clone()));
        self.card_stop(&name, button, Form::Chip.corner(), window, cx, move |this, window, cx| {
            if live.as_ref().and_then(std::rc::Weak::upgrade).is_some() {
                this.files_action(action.clone(), window, cx);
            }
        }).min_w_0()
    }

    fn assistant_files_search(&self, panel: &Panel, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let field = panel.search.clone()?;
        let folder = panel.browsing().cloned().unwrap_or_default();
        let well = files_view::search_well(&theme, field.read(cx).focus.is_focused(window))
            .mx(px(design::SM)).mb(px(design::SM)).flex_none().cursor_text()
            .child(glyph(assets::SEARCH, controls::ICON, theme.text_faint))
            .child(div().flex_1().min_w_0().child(field.clone()))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                if !matches!(key, "enter" | "escape") { return }
                if let Some(panel) = this.files.card.assistant.as_mut() { panel.search = None; }
                window.focus(&this.card_stop_handle("assistant-files-folder", cx), cx);
                if key == "enter" {
                    let query = field.read(cx).text().trim().to_owned();
                    this.files_action(Page::Browse(Folder { query, extension: String::new(), offset: 0, ..folder.clone() }), window, cx);
                }
                cx.stop_propagation();
                cx.notify();
            }));
        Some(probe::named(well, || "assistant-files-find".into()).into_any_element())
    }

    fn assistant_file_list(&self, id: &'static str, rows: &[Row], current: Option<&str>, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mut list = div().id(id).flex_1().min_h_0().overflow_y_scroll().px(px(design::HALF));
        for Row(label, key, action) in rows {
            let text = div().min_w_0().text_size(px(12.0)).line_height(px(18.0)).text_color(theme.text)
                .child(SharedString::from(label.clone()));
            if let Some(action) = action {
                let icon = if key.starts_with("dir-") { Some(assets::FOLDER) }
                    else if key.starts_with("file-") || key.starts_with("result-") { Some(assets::FILE) }
                    else if key == "back" { Some(assets::CHEVRON_LEFT) } else { None };
                let selected = matches!(action, Page::File { name, .. } if current == Some(name.as_str()));
                // Navigation on the left must not share a keyboard stop with preview navigation.
                let nav;
                let key = if current.is_some() && matches!(key.as_str(), "back" | "previous" | "next") {
                    nav = format!("siblings-{key}");
                    nav.as_str()
                } else {
                    key.as_str()
                };
                let row = div().id(SharedString::from(format!("files-entry-{key}"))).flex().items_center()
                    .when(selected, |row| row.selected_tone(&theme, Tone::Panel))
                    .gap(px(design::HALF)).px(px(design::SM)).py(px(design::XS)).lit(&theme, Lit::Row)
                    .children(icon.map(|icon| glyph(icon, 13.0, theme.text_faint)))
                    .child(text.truncate()).tooltip(widgets::tip_of(label.clone(), None, theme));
                list = list.child(self.files_control(key, action.clone(), row, window, cx));
            } else {
                let note = text.w_full().whitespace_normal().px(px(design::SM)).py(px(design::XS)).text_color(theme.text_dim);
                list = list.child(probe::named(note, || format!("assistant-files-{key}")));
            }
        }
        list.into_any_element()
    }

    pub(in crate::workspace) fn assistant_files_view(&self, panel: &Panel, rect: Rect, window: &Window, cx: &mut Context<Self>) -> Stateful<gpui_kit::Div> {
        let theme = self.theme;
        let changes = matches!(panel.page.as_ref().map(Page::origin), Some(Page::Changes(_) | Page::Result(..)));
        let head = files_view::DOCK_HEAD;
        let floating = self.files.fills;
        let under_group = self.files_under_the_group(rect);
        let corner = self.corner_of_files();
        let gap = design::pane_head().gap;
        let buttons = if corner.is_some() { self.corner_buttons(cx) } else { Vec::new() };
        // The window buttons occupy the left corner. The bar overlaps the right
        // edge. Neither needs a row above the Files and Changes tabs.
        let mut header = div().id("files-head").flex_none().flex().items_center().h(px(head))
            .pl(px(corner.map_or(design::HALF, |corner| corner.pad)))
            .pr(px(design::HALF + under_group)).gap(px(design::XS))
            .children(corner.and_then(|corner| self.corner_drag(corner)))
            .when(!buttons.is_empty(), |row| row.child(div().flex_none().flex().items_center().gap(px(gap)).children(buttons)));
        if let Some(form) = &panel.form {
            let title = match &form.input {
                WriteInput::Edit(..) => panel.rows.iter().find(|row| row.1 == "inspect").map(|row| row.0.clone())
                    .unwrap_or_else(|| tr!("Edit").to_owned()),
                WriteInput::New(directory, _) => {
                    let label = if *directory { tr!("New folder") } else { tr!("New file") };
                    let folder = panel.browsing().map(|folder| folder.relative.display().to_string()).unwrap_or_default();
                    if folder.is_empty() { label.to_owned() } else { format!("{label} · {folder}") }
                }
            };
            header = header.child(div().min_w_0().truncate().px(px(design::SM)).text_size(px(12.0))
                .text_color(theme.text_dim).child(SharedString::from(title)));
            let dock = self.dock_card("files", rect).child(header).child(self.assistant_write_form(form, window, cx));
            return probe::named(dock, || "assistant-files-panel".into());
        }
        for (key, title, active, action) in [
            ("folder", tr!("Files"), !changes, Page::Browse(Folder::default())),
            ("changes", tr!("Changes"), changes, Page::Changes(0)),
        ] {
            let word = card::head_word(SharedString::from(format!("files-tab-{key}")), title, active, theme)
                .px(px(design::HALF)).truncate();
            header = header.child(self.files_control(key, action, word, window, cx));
        }
        if let Some(scope) = &panel.scope {
            let label = self.folder_name(Path::new(&scope.grant.root));
            let pill = div().id("files-folder-pill").h(px(26.0)).min_w_0().flex().items_center()
                .gap(px(design::XS)).px(px(design::HALF)).shaped(Form::Chip).lit_shaped(&theme, Lit::Chip)
                .when(panel.locations.is_some(), |pill| pill.selected_tone(&theme, Tone::Panel))
                .text_size(px(12.0)).text_color(theme.text_dim)
                .child(div().min_w_0().truncate().child(SharedString::from(label)))
                .child(glyph(assets::CHEVRON_DOWN, 11.0, theme.text_dim));
            header = header.child(self.files_control("locations", Page::Locations, pill, window, cx)
                .min_w(px(controls::ICON_BUTTON)).max_w(px(TREE_WIDTH)));
        }
        let can_fill = floating || !self.one_row(f32::from(crate::scale::viewport(window).width));
        let mut middle = div().id("files-head-bare").flex_1().min_w_0().h_full().flex().items_center().overflow_hidden()
            .when(can_fill, |bare| Self::fills_on_double_press(bare, cx));
        let mut tools = div().flex_none().flex().items_center().gap(px(design::XS));
        let mut tool = |key: &'static str, icon, tip, action| {
            let id = format!("assistant-files-tool-{key}");
            let button = controls::icon_button(id.clone(), icon, theme).tip(tip, None)
                .selected(key == "find" && panel.search.is_some());
            self.files_control(key, action, probe::named(button, || id), window, cx)
        };
        if let Some(folder) = panel.browsing() {
            let label = if !folder.query.is_empty() { folder.query.clone() }
                else if !folder.extension.is_empty() { format!("*.{}", folder.extension) }
                else { folder.relative.display().to_string() };
            middle = middle.child(div().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_dim)
                .child(SharedString::from(label)));
            if !panel.rows.iter().any(|row| row.1 == "loading") {
                tools = tools.child(tool("new-file", assets::FILE_PLUS, tr!("New file"), Page::New(false)))
                    .child(tool("new-folder", assets::FOLDER_PLUS, tr!("New folder"), Page::New(true)));
            }
            tools = tools.child(tool("find", assets::SEARCH, tr!("Find a file"), Page::Find(folder.clone())))
                .child(tool("filter", assets::FILTER, tr!("Filter"), Page::Filter(folder.clone())));
        }
        if let Some(page) = &panel.page {
            // The click takes its listing from the live panel, so a frame need not copy it for the button.
            let refresh = match page {
                Page::File { folder, name, start, .. } => Page::File {
                    folder: folder.clone(), name: name.clone(), start: *start, siblings: Vec::new(),
                },
                _ => page.clone(),
            };
            tools = tools.child(tool("refresh", assets::RELOAD, tr!("Refresh"), refresh));
        }
        if can_fill {
            tools = tools.child(self.fill_tool(1.0, None, window, cx));
        }
        if floating {
            tools = tools.child(self.files_close_tool(window, cx));
        }
        header = header.child(probe::named(middle, || "files-head-bare".into())).child(tools);
        let search = self.assistant_files_search(panel, window, cx);
        let body = if let Some((siblings, current)) = panel.siblings().filter(|_| floating && rect.w >= files_fill::SHEET_SPLIT) {
            let tree = self.assistant_file_list("assistant-file-list", siblings, Some(current), window, cx);
            let read = self.assistant_file_list("assistant-file-preview", &panel.rows, None, window, cx);
            self.files_split(tree, files_panel::tree_width(self.files.tree_width, rect.w), Some(read), cx)
        } else {
            self.assistant_file_list("assistant-file-list", &panel.rows, None, window, cx)
        };
        let mut dock = self.dock_card("files", rect).child(header).children(search).child(body);
        if let (Some(picker), Some(scope)) = (&panel.locations, &panel.scope) {
            dock = dock.child(self.files_picker(picker, scope.selected, rect, head, cx));
        }
        probe::named(dock, || "assistant-files-panel".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unrelated_store_edit_keeps_the_open_page_but_revocation_retires_it() {
        use crate::testkit::assistants::{personal, place, store_at};
        let store = store_at(&place("bot-files-revision"));
        let owner = store.create(personal("Wren")).unwrap();
        let other = store.create(personal("Finch")).unwrap();
        let folder = store.home_of(&owner, "Wren");
        std::fs::create_dir_all(&folder).unwrap();
        let grant = store.allow_folder(&owner, 1, &folder).unwrap();
        let thread = PathBuf::from(&grant.root);
        let tie = Of { assistant: owner.clone(), project: grant.project.clone(), host: String::new(),
            agent: "claude".into(), account: String::new(), binding: None };
        let before = store.read();
        let scope = Scope::resolve(&store, &before, tie.clone(), thread.clone(), None).unwrap();
        let folder = Folder { query: "note".into(), offset: rows::PAGE, ..Folder::default() };
        let page = Page::File { folder, name: "notes.md".into(), start: rows::PAGE, siblings: Vec::new() };
        let mut panel = Panel {
            pane: 1, owner: Some(owner.clone()), scope: Some(scope), locations: None, page: Some(page),
            rows: vec![Row("reviewed".into(), "line-0".into(), None)], search: None, form: None,
            live: Rc::new(()), observed: Some(before.revision()),
        };
        let live = Rc::downgrade(&panel.live);
        store.rename(&other, "Robin", 1).unwrap();
        let after = store.read();
        assert_ne!(before.revision(), after.revision());
        panel.revalidate(&store, &after, Some(&tie), Some(&thread));
        assert!(live.upgrade().is_some());
        assert_eq!(panel.rows[0].0, "reviewed");
        assert!(matches!(&panel.page, Some(Page::File { folder, start, .. })
            if folder.query == "note" && folder.offset == rows::PAGE && *start == rows::PAGE));
        store.revoke_project(&owner, 2, &grant.project).unwrap();
        panel.revalidate(&store, &store.read(), Some(&tie), Some(&thread));
        assert!(live.upgrade().is_none());
        assert!(panel.scope.is_none() && panel.page.is_none());
        assert!(panel.rows.iter().any(|row| matches!(row.2, Some(Page::Retry))));
    }

    #[test]
    fn folder_choices_stay_inside_the_dock_below_its_header() {
        for width in [95.0, 180.0, 260.0, 500.0] {
            for height in [42.0, 180.0, 600.0] {
                let (w, h) = picker_room(width, height, 36.0);
                assert!(w >= 0.0 && w + 2.0 * design::SM <= width);
                assert!(h >= 0.0 && h + 36.0 <= height);
            }
        }
    }
}
