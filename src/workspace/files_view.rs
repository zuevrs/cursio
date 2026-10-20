use super::*;
use crate::widgets::TipBeside as _;
use crate::controls::{Phase, Room, StateBlock, Way, Why, state_block};
use crate::design::{self, Surface as _, Tone};

/// How tall the head of the panel at the right is: it holds the switch between the files and the changes.
const DOCK_HEAD: f32 = 36.0;

/// The small chip that names the branch the project is on: a tone, no line.
fn branch_chip(id: &'static str, branch: String, theme: Theme) -> Stateful<gpui_kit::Div> {
    probe::named(
        div()
            .id(id)
            // It is cut with an ellipsis before anything beside it is pushed out of a head that is narrow.
            .flex_shrink(1.0)
            .min_w(px(36.0))
            .max_w(px(112.0))
            .h(px(20.0))
            .px(px(design::SM))
            .flex()
            .items_center()
            .gap(px(design::XS))
            .rounded(px(design::R_SMALL))
            .bg(design::hover(&theme, Tone::Raised))
            .text_size(px(11.0))
            .text_color(theme.text_dim)
            .tooltip(widgets::tip_of(branch.clone(), Some("The branch the project is on"), theme))
            .child(glyph(assets::GIT_BRANCH, controls::ICON_SMALL, theme.text_dim))
            .child(div().min_w_0().truncate().child(SharedString::from(branch))),
        move || id.to_string(),
    )
}

/// Whether the head of the sessions, in a panel `width` wide, names the branch beside the project: where the panel is as wide as it
/// begins (`SESSIONS_WIDTH`) and wider. Narrower the room is the project's: the project is what the head says, and a branch cut down to
/// its first letters ("m...") says nothing at all. The panes' own header names the branch of the pane in front as well.
fn head_shows_branch(width: f32) -> bool {
    width >= SESSIONS_WIDTH
}

/// How wide and where a side panel's box is drawn when `done` of its `design::motion::SIDEBAR` opening has gone by: it grows
/// from the edge of the window it sits on, while the panes under it are resized once to their final place.
pub(super) fn eased_dock_box(side: files_panel::Side, rect: Rect, done: f32) -> (f32, f32) {
    let way = design::motion::SIDEBAR.curve.at(done);
    let w = (rect.w * way).max(0.0);
    let x = match side {
        files_panel::Side::Left => rect.x,
        files_panel::Side::Right => rect.x + rect.w - w,
    };
    (x, w)
}

/// What the panels beside the panes call the place that the pane in front is in, and which of two words they speak of it with. A place is
/// a project where a repository is, and then it has the project's name; anywhere else it is the folder that the pane's files are shown
/// for. So one folder has one name and one word in the head of the sessions, in the section under the tabs, in the words of its switch and
/// of its empty line, and in the files: not "No project" in one, "beta" in another, and "This project" in a third.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Place {
    pub(super) name: String,
    /// A repository is there: the place is a project. Else it is a folder (also one that a pane was started in, which is a project of the
    /// kind `Folder` that has no repository).
    pub(super) repository: bool,
}

impl Place {
    /// `found` is what was found for the pane (`projects::find_in`), `folder` the folder that its files are shown for. Nothing when
    /// the window has neither.
    pub(super) fn of(found: Option<&projects::Found>, folder: Option<&Path>) -> Option<Place> {
        match (found, folder) {
            (Some(found), _) => Some(Place { name: found.project().name, repository: found.kind == projects::Kind::Git }),
            (None, Some(folder)) => Some(Place { name: projects::name_of(folder), repository: false }),
            (None, None) => None,
        }
    }

    /// The switch of the sessions, for the choice of this place.
    pub(super) fn this(&self) -> &'static str {
        if self.repository { "This project" } else { "This folder" }
    }

    /// What the tip of the switch says of going back to the choice of this place.
    pub(super) fn back_to(&self) -> &'static str {
        if self.repository { "Back to this project" } else { "Back to this folder" }
    }

    /// What the list of sessions says when this place has none.
    pub(super) fn no_sessions(&self) -> &'static str {
        if self.repository { "No sessions in this project" } else { "No sessions in this folder" }
    }
}

impl Workspace {
    /// What the panels call the project of the pane in front: the name of its folder; the computer, on another computer that
    /// has none yet; and `nothing` where there is no folder to show.
    fn project_name(&self, nothing: &str) -> String {
        match (&self.machine, self.files.tree.as_ref()) {
            (_, Some(tree)) => projects::name_of(tree.root()),
            (Some(machine), None) => machine.clone(),
            (None, None) => nothing.to_string(),
        }
    }

    /// The place that the pane in front is in, as the panels at its sides name it (`Place`).
    pub(super) fn place(&self) -> Option<Place> {
        Place::of(self.focused_pane().and_then(|pane| pane.project.as_ref()), self.files.tree.as_ref().map(|tree| tree.root()))
    }

    /// What the panels call the place of the pane in front, as text for a scripted run: what the head of the sessions and the head of the
    /// files call it, and what the switch of the sessions says for it.
    pub(super) fn describe_place(&self) -> String {
        format!(
            "place: {} | files head {} | switch {}\n",
            self.sessions_project_name("Sessions"),
            self.project_name("Files"),
            self.place().map_or("This project", |place| place.this()),
        )
    }

    /// What the head of the sessions calls the project: the project of the pane in front (not the folder its files are at, which can
    /// be a folder inside it), the folder where there is no repository (the name that the files give it), the computer where that is
    /// not known (`project_name`), and `nothing` where there is no folder to show. The panel at the left and the section under the tabs
    /// both say it, so it is made here once.
    pub(super) fn sessions_project_name(&self, nothing: &str) -> String {
        match (&self.machine, self.files.tree.as_ref()) {
            (None, Some(_)) => self.place().map_or_else(|| projects::NO_PROJECT.to_string(), |place| place.name),
            _ => self.project_name(nothing),
        }
    }

    /// The frame of a panel: a raised tone on the ground, where `rect` is, to be given its head and what it shows.
    fn dock_card(&self, id: &'static str, rect: Rect) -> Stateful<gpui_kit::Div> {
        let theme = self.theme;
        div()
            .id(id)
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .overflow_hidden()
            .flex()
            .flex_col()
            .rounded(px(CARD_RADIUS))
            .tone(&theme, Tone::Raised)
    }

    /// The sessions of the project, a panel at the left of the panes, after the sidebar when there is one. Its head is the
    /// project, which is where the others are gone to from, and the way to put the panel away.
    pub(super) fn render_sessions(&self, rect: Rect, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let branch = self.files.tree.as_ref().and_then(|tree| tree.branch()).map(str::to_string);
        let name = self.sessions_project_name("Sessions");
        let switchable = self.machine.is_none() || self.far.is_some();
        let project_chip = probe::named(
            controls::chip("sessions-project", SharedString::from(name), theme)
                .icon(assets::FOLDER)
                .bright(true)
                .min_w_0()
                .flex_shrink(1.0)
                .when(switchable, |chip| {
                    chip.chevron().on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_projects(window, cx)))
                }),
            || "sessions-project".to_string(),
        );
        let project_stop = self
            .card_stop(
                "sessions-project",
                project_chip,
                controls::RADIUS,
                window,
                cx,
                move |this, window, cx| {
                    if switchable {
                        this.open_projects(window, cx);
                    }
                },
            )
            .min_w_0()
            .flex_shrink(1.0);
        let new_button = probe::named(
            card::calm::primary_icon("session-new", assets::PLUS, theme)
                .tip_beside(widgets::tip_for_icon("New thread", None, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_palette(window, cx))),
            || "session-new".to_string(),
        );
        let close_button = probe::named(
            controls::icon_button("sessions-close", assets::CLOSE, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_sessions(window, cx))),
            || "sessions-close".to_string(),
        );
        let header = div()
            .h(px(HEADER_HEIGHT))
            .flex_none()
            .pl(px(design::SM))
            .pr(px(design::SM))
            .flex()
            .items_center()
            .gap(px(design::XS))
            .child(project_stop)
            .children(branch.filter(|_| head_shows_branch(rect.w)).map(|branch| branch_chip("sessions-branch", branch, theme)))
            .child(div().flex_1())
            // The way to a new session: it is the one fill of the panel.
            .child(self.card_stop(
                "session-new",
                new_button,
                controls::RADIUS,
                window,
                cx,
                |this, window, cx| this.toggle_palette(window, cx),
            ))
            .child(self.card_stop(
                "sessions-close",
                close_button,
                controls::RADIUS,
                window,
                cx,
                |this, window, cx| this.toggle_sessions(window, cx),
            ));
        let card = self
            .dock_card("sessions", rect)
            .child(header)
            .child(div().flex_1().min_h_0().flex().flex_col().child(self.card_sessions(rect, false, window, cx)));
        widgets::eased(
            widgets::moves() && !self.files.sessions.resizing,
            card,
            "dock-width-sessions",
            design::motion::SIDEBAR.time,
            move |card, done| {
                let (x, w) = eased_dock_box(files_panel::Side::Left, rect, done);
                card.left(px(x)).w(px(w))
            },
        )
    }

    /// The files and the changes of the project, a panel at the right of the panes. Its head is the switch between the two,
    /// the name of the project as a quiet label, and the way to put the panel away.
    pub(super) fn render_files(&self, rect: Rect, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let tree = self.files.tree.as_ref();
        let view = self.files.card.view;
        let branch = tree.and_then(|tree| tree.branch()).map(str::to_string);
        let query = self.files_query(cx);
        let searching = !query.is_empty();
        // What has changed in the project: a count that is clicked to see only those.
        let changed = tree.map_or(0, |tree| tree.changed());
        let only = self.files.changed_only && changed > 0;
        let changes_chip = (changed > 0 && view == card::View::Files).then(|| {
            let chip = probe::named(
                controls::chip("files-changes", SharedString::from(format!("{changed} changed")), theme)
                    .selected(only)
                    .tooltip(widgets::tip(
                        "Changed since the last commit",
                        Some(if only { "Show all the files again" } else { "Show only these files" }),
                        None,
                        theme,
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.files.changed_only = !this.files.changed_only;
                        cx.notify();
                    })),
                || "files-changes".to_string(),
            );
            self.card_stop(
                "files-changes",
                chip,
                controls::RADIUS,
                window,
                cx,
                |this, _, cx| {
                    this.files.changed_only = !this.files.changed_only;
                    cx.notify();
                },
            )
        });
        // What the head has room for at this width (`card::head_fit`): where it is crowded, the quiet name of the project goes first
        // (it is only the room that is left), then the words of the chip of the pull request are cut with an ellipsis, then the count
        // of the changes goes, and last the chip. The way to put the panel away is never clipped.
        let digits = if changed > 0 { changed.to_string().len() } else { 0 };
        // The tabs of plugins that stand in the switch keep their room: the name, the chip and the count give way for them.
        let tabs = self.plugin_tabs();
        let shown = plugin_panels::tabs_in_switch(rect.w, &tabs);
        let fit = card::head_fit_with(rect.w, digits, self.files.card.ship.pr().is_some(), plugin_panels::switch_extra(&tabs, shown));
        let close_button = probe::named(
            controls::icon_button("files-close", assets::CLOSE, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_files(window, cx))),
            || "files-close".to_string(),
        );
        let header = div()
            .h(px(DOCK_HEAD))
            .flex_none()
            .pl(px(design::SM))
            .pr(px(design::SM))
            .flex()
            .items_center()
            .child(self.card_switch(fit.count, shown, window, cx))
            // The room that is left is the name's, with its gap inside, so that it takes no gap with it when it is gone.
            .child(div().flex_1().min_w_0().overflow_hidden().flex().justify_end().child(probe::named(
                div()
                    .id("files-project")
                    .min_w_0()
                    .truncate()
                    .pl(px(8.0))
                    .text_size(px(11.5))
                    .text_color(theme.text_faint)
                    .child(SharedString::from(self.project_name("Files"))),
                || "files-project".to_string(),
            )))
            // The pull request of the branch, when it has one: its number and how its checks stand.
            .children(self.ship_chip(cx).filter(|_| fit.chip))
            .child(div().flex_none().ml(px(design::SM)).child(self.card_stop(
                "files-close",
                close_button,
                controls::RADIUS,
                window,
                cx,
                |this, window, cx| this.toggle_files(window, cx),
            )));
        // The branch, and how many files have changed, under the head.
        let status = (view != card::View::Plugin && (branch.is_some() || changes_chip.is_some())).then(|| {
            div()
                .flex_none()
                .h(px(controls::ICON_BUTTON))
                .mx(px(design::SM))
                .mb(px(design::XS))
                .flex()
                .items_center()
                .gap(px(design::XS))
                .children(branch.map(|branch| branch_chip("files-branch", branch, theme)))
                .child(div().flex_1())
                .children(changes_chip)
        });
        // What the panel says when it has nothing to list is one thing wherever it is said (`controls::state_block`).
        let block = |phase: Phase, title: String| state_block(phase, Room::Panel, title, &theme);
        // Where a file is looked for by a few letters of its name.
        let search = (tree.is_some() && view == card::View::Files).then(|| {
            let field = self.files.search.clone();
            let search_stop = self.card_stop_handle("files-search", cx);
            let focused = field.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window)) || search_stop.is_focused(window);
            let well = probe::named(
                controls::field_well(&theme, if focused { controls::FieldState::Focused } else { controls::FieldState::Rest })
                    .id("files-search")
                    .mx(px(design::SM))
                    .mb(px(design::SM))
                    .flex_none()
                    .cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, window, cx| {
                            this.find_file(window, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(glyph(assets::SEARCH, controls::ICON, theme.text_faint))
                    .child(match field.clone() {
                        Some(field) => div()
                            .flex_1()
                            .min_w_0()
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                                this.search_key(event, window, cx);
                            }))
                            .child(field)
                            .into_any_element(),
                        None => div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.5))
                            .text_color(theme.text_faint)
                            .child("Find a file")
                            .into_any_element(),
                    })
                    .when(searching, |row| {
                        row.child(probe::named(
                            controls::small_button("files-search-clear", assets::CLOSE, theme)
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.end_search(window, cx))),
                            || "files-search-clear".to_string(),
                        ))
                    }),
                || "files-search".to_string(),
            );
            if field.is_some() {
                well.into_any_element()
            } else {
                div()
                    .id("stop-files-search")
                    .key_context(controls::stop_context("files-search"))
                    .track_focus(&search_stop)
                    .tab_stop(true)
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.modifiers.platform || event.keystroke.modifiers.control || event.keystroke.modifiers.alt {
                            return;
                        }
                        match event.keystroke.key.as_str() {
                            "enter" | "space" => {
                                this.find_file(window, cx);
                                cx.stop_propagation();
                                cx.notify();
                            }
                            "escape" => {
                                this.focus_current(window, cx);
                                cx.stop_propagation();
                                cx.notify();
                            }
                            _ => {}
                        }
                    }))
                    .child(well)
                    .into_any_element()
            }
        });
        // On another computer, the computer is the first thing the foot of the panel says.
        let machine_said = self.machine.clone();
        let footer = move |text: &'static str| {
            div()
                .flex_none()
                .px(px(design::LG))
                .py(px(design::SM))
                .text_size(px(11.0))
                .text_color(theme.text_faint)
                .child(SharedString::from(match &machine_said {
                    Some(machine) => format!("{machine} \u{b7} {text}"),
                    None => text.to_string(),
                }))
        };
        // What went wrong in reaching the other computer: what it is, what the computer said in a line under it, and the button that
        // mends it (to ask again now, or to update the Cursio over there).
        let mono = SharedString::from(self.config.font.family.clone());
        let trouble = self.files.trouble.as_ref().map(|trouble| {
            let why = Why::said(trouble, mono.clone());
            let failed = if self.machine.is_some() && crate::far::is_older(trouble) {
                // It answered: it is the Cursio there that is older, and no asking again mends that. Putting this one there does.
                let title = format!("The Cursio on {} is older than this one", self.machine.as_deref().unwrap_or("that computer"));
                let update = Way::new("files-update-there", "Update there", cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.computer_do(crate::settings_ui::Computing::Update, cx)
                }));
                StateBlock::failed(Room::Panel, title, why, update, &theme)
            } else {
                let title = match &self.machine {
                    Some(machine) => format!("The files on {machine} did not load"),
                    None => "The files did not load".to_string(),
                };
                let again = Way::retry("files-try-again", cx.listener(|this, _: &ClickEvent, _, cx| this.files_again(cx)));
                StateBlock::failed(Room::Panel, title, why, again, &theme)
            };
            failed.named("state-files-failed")
        });
        let body = match tree {
            _ if view == card::View::Plugin => self.plugin_body(cx),
            _ if view == card::View::Changes => self.card_changes(rect.w, window, cx),
            None => match (&self.machine, &self.files.trouble) {
                (Some(machine), None) if self.far.is_some() => {
                    block(Phase::Loading, format!("Looking at {machine}\u{2026}")).into_any_element()
                }
                (Some(machine), None) => card::computer_gone(machine, "files", "files-open-computers", theme, cx).into_any_element(),
                (Some(_), Some(_)) => div().flex_1().min_h_0().children(trouble).into_any_element(),
                (None, _) => block(Phase::Empty, "Open a folder to see its files".to_string())
                    .icon(assets::FOLDER)
                    .action("files-go-to-project", card::GO_TO_PROJECT, cx.listener(|this, _: &ClickEvent, window, cx| this.open_projects(window, cx)))
                    .named("state-files-nofolder")
                    .into_any_element(),
            },
            Some(tree) if searching => {
                // The files of the project are read out of the way of the window, and what is found while they are is of what has
                // been read so far: the panel says so.
                let reading = !matches!(&self.files.index, Some(index) if index.root == tree.root() && !index.partial);
                let list = if self.files.found.is_empty() {
                    div()
                        .flex_1()
                        .min_h_0()
                        .child(if reading {
                            block(Phase::Loading, "Reading the files\u{2026}".to_string()).into_any_element()
                        } else {
                            block(Phase::Empty, format!("No file goes with \u{201c}{query}\u{201d}")).icon(assets::SEARCH).into_any_element()
                        })
                        .into_any_element()
                } else {
                    let index = self.files.index.as_ref();
                    let mut list = div()
                        .id("files-found")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(&self.files.results)
                        .px(px(6.0))
                        .pb(px(8.0))
                        .flex()
                        .flex_col();
                    for (ix, at) in self.files.found.iter().enumerate() {
                        if let Some(relative) = index.and_then(|index| index.files.get(*at)) {
                            list = list.child(self.found_row(ix, relative, tree.root(), &query, cx));
                        }
                    }
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .child(probe::named(
                            div()
                                .id("files-count")
                                .flex_none()
                                .px(px(14.0))
                                .pb(px(4.0))
                                .text_size(px(11.0))
                                .text_color(theme.text_faint)
                                .child(SharedString::from(found_said(self.files.found.len(), self.files.found_all, reading))),
                            || "files-count".to_string(),
                        ))
                        .child(widgets::scrolling(list, &self.files.results))
                        .into_any_element()
                };
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(list)
                    .children(self.choice_bar(cx))
                    .child(footer("\u{2191}\u{2193} pick \u{b7} \u{21b5} names it \u{b7} esc back"))
                    .into_any_element()
            }
            Some(tree) => match self.files.list.clone() {
                Some(list) if self.files.list_rows > 0 => {
                    let this = cx.entity();
                    let tree_focus = self.card_stop_handle("files-tree", cx);
                    let tree_focused = tree_focus.is_focused(window);
                    let shown = files_list::Shown {
                        theme,
                        root: tree.root().to_path_buf(),
                        listed: only,
                        looks: self.files.looks.clone(),
                        chosen: Rc::new(self.files.card.chosen.iter().cloned().collect()),
                        focused: tree_focused,
                        // A click reads the file; one with ⌘ held picks it with others to be sent to the agent together, and one with
                        // Shift held picks the run of files from the one that was clicked last.
                        clicked: Rc::new({
                            let this = this.clone();
                            move |path, click, window, cx| {
                                let path = path.to_path_buf();
                                this.update(cx, |this, cx| match click {
                                    files_list::Click::Pick => this.file_chosen(&path, cx),
                                    files_list::Click::Range => this.file_ranged(&path, cx),
                                    files_list::Click::Read => {
                                        this.file_anchored(&path);
                                        this.file_clicked(&path, false, window, cx);
                                    }
                                });
                            }
                        }),
                        menu: Rc::new(move |path, dir, at, window, cx| {
                            this.update(cx, |this, cx| this.open_files_menu(path, dir, at, window, cx));
                        }),
                    };
                    let tree_box = div()
                        .id("files-tree-stop")
                        .key_context(controls::stop_context("files-tree"))
                        .track_focus(&tree_focus)
                        .tab_stop(true)
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                            this.files_tree_key(event, window, cx);
                        }))
                        .flex_1()
                        .min_h_0()
                        .px(px(6.0))
                        .pb(px(8.0))
                        .child(files_list::view(&list, shown, cx));
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .children(trouble)
                        .child(tree_box)
                        .children(self.choice_bar(cx))
                        .children(self.new_row(window, cx))
                        .child(self.foot_with_new("Click a file to read it", rect.w, &footer, window, cx))
                        .into_any_element()
                }
                // An empty folder is where a new file is most wanted: the one button is the foot's own "New file" (a folder on another
                // computer is not made in from here, so there it is a line only).
                _ => div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(div().flex_1().min_h_0().flex().flex_col().child({
                        let empty = block(Phase::Empty, "Nothing in this folder".to_string()).icon(assets::FOLDER).hint("A file you make shows up here");
                        let local = self.machine.is_none();
                        let new_file = |this: &mut Self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>| this.new_open(super::files_choice::Make::File, window, cx);
                        let empty = if local { empty.action("files-empty-new-file", "New file", cx.listener(new_file)) } else { empty };
                        empty.named("state-files-empty")
                    }))
                    .children(self.new_row(window, cx))
                    .child(self.foot_with_new("Make a file to start", rect.w, &footer, window, cx))
                    .into_any_element(),
            },
        };
        let card = self
            .dock_card("files", rect)
            .child(header)
            .children(search)
            .children(status)
            // Another view comes in with a short fade where motion is wanted; where it is not, this is the body as it is.
            .child(widgets::eased(
                widgets::moves(),
                div().flex_1().min_h_0().flex().flex_col().child(body),
                ("card-body", view as usize),
                widgets::Motion::FAST,
                |body: gpui_kit::Div, done| body.opacity(done),
            ))
            // The checks of the pull request and the sheet that makes one lie over the panel.
            .children(self.ship_overlays(rect, cx));
        widgets::eased(
            widgets::moves() && !self.files.resizing,
            card,
            "dock-width-files",
            design::motion::SIDEBAR.time,
            move |card, done| {
                let (x, w) = eased_dock_box(files_panel::Side::Right, rect, done);
                card.left(px(x)).w(px(w))
            },
        )
    }

    /// The edge of a panel that faces the panes, which is taken to make the panel wider or narrower, and clicked twice to give
    /// it its width back.
    pub(super) fn render_dock_edge(&self, side: files_panel::Side, rect: Rect, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let (name, resizing) = match side {
            files_panel::Side::Left => ("sessions-edge", self.files.sessions.resizing),
            files_panel::Side::Right => ("files-edge", self.files.resizing),
        };
        // The right of the panel at the left, the left of the one at the right.
        let at = match side {
            files_panel::Side::Left => rect.x + rect.w - 5.0,
            files_panel::Side::Right => rect.x - 5.0,
        };
        let group = SharedString::from(name);
        probe::named(
            div()
                .id(name)
                .group(group.clone())
                .absolute()
                .left(px(at))
                .top(px(rect.y))
                .w(px(10.0))
                .h(px(rect.h))
                .flex()
                .items_center()
                .justify_center()
                .cursor_col_resize()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        let (width, resizing) = match side {
                            files_panel::Side::Left => (&mut this.files.sessions.width, &mut this.files.sessions.resizing),
                            files_panel::Side::Right => (&mut this.files.width, &mut this.files.resizing),
                        };
                        if event.click_count >= 2 {
                            *width = None;
                            *resizing = false;
                            this.touch(cx);
                        } else {
                            *resizing = true;
                        }
                        cx.notify();
                    }),
                )
                .child(
                    // A hairline all along the panel, over the border it has, which thickens when it is pointed at or taken.
                    div()
                        .w(px(if resizing { 3.0 } else { 1.0 }))
                        .h(px((rect.h - 2.0 * CARD_RADIUS).max(0.0)))
                        .rounded_full()
                        .bg(if resizing { theme.text_faint } else { gpui_kit::transparent_black() })
                        .group_hover(group, |style| style.w(px(3.0)).bg(theme.text_faint)),
                ),
            move || name.to_string(),
        )
    }

    /// One line of what was found for what was typed: the name of the file,
    /// and the folders it is in.
    fn found_row(&self, index: usize, relative: &str, root: &Path, query: &str, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (folders, name) = relative.rsplit_once('/').unwrap_or(("", relative));
        // The letters of the query in the name are the strong ones; in the folders, which are quiet, a little less so.
        let marked = files::marks(relative, query);
        let name_first = if folders.is_empty() { 0 } else { folders.chars().count() + 1 };
        let strong = gpui_kit::HighlightStyle {
            font_weight: Some(gpui_kit::FontWeight::BOLD),
            ..Default::default()
        };
        let kept = gpui_kit::HighlightStyle { color: Some(theme.text_dim), ..Default::default() };
        let in_name: Vec<_> = files::marked_ranges(name, name_first, &marked).into_iter().map(|range| (range, strong)).collect();
        let in_folders: Vec<_> = files::marked_ranges(folders, 0, &marked).into_iter().map(|range| (range, kept)).collect();
        let (clicked, menu) = (root.join(relative), root.join(relative));
        // A file that is picked to be sent with others (clicked with ⌘ or Shift held) has a tick where its picture is.
        let chosen = self.files.card.chosen.contains(&clicked);
        let line = div()
            .id(("found", index))
            .w_full()
            .h(px(files_list::row_height()))
            .flex_none()
            .px(px(design::SM))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .rounded(px(design::R_CONTROL))
            .cursor_pointer()
            .hover_tone(&theme, Tone::Raised)
            .pressed_tone(&theme, Tone::Raised)
            .when(index == self.files.pick || chosen, |this| this.selected_tone(&theme, Tone::Raised))
            .child(if chosen {
                glyph(assets::CHECK, controls::ICON, theme.text)
            } else {
                glyph(assets::FILE, controls::ICON, theme.text_faint)
            })
            .child(
                div()
                    .flex_none()
                    .max_w(px(150.0))
                    .truncate()
                    .text_size(px(12.5))
                    .text_color(theme.text)
                    .child(gpui_kit::StyledText::new(SharedString::from(name.to_string())).with_highlights(in_name)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.0))
                    .text_color(theme.text_faint)
                    .child(gpui_kit::StyledText::new(SharedString::from(folders.to_string())).with_highlights(in_folders)),
            )
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| match files_list::Click::of(event.modifiers()) {
                files_list::Click::Pick => this.file_chosen(&clicked, cx),
                files_list::Click::Range => this.file_ranged(&clicked, cx),
                files_list::Click::Read => {
                    this.file_anchored(&clicked);
                    this.found_clicked(&clicked, window, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_files_menu(menu.clone(), false, event.position, window, cx);
                }),
            );
        probe::named(line, || format!("files-found-{}", probe::slug(relative, || index.to_string()))).into_any_element()
    }
}

/// What the line above the rows of what was found says: how many files go with what was typed, that the rows are the best of
/// more, and that the rest of the project is still being read.
fn found_said(shown: usize, all: usize, reading: bool) -> String {
    let files = |count: usize| if count == 1 { "1 file".to_string() } else { format!("{count} files") };
    match (shown < all, reading) {
        (false, false) => files(all),
        (true, false) => format!("The best {shown} of {all} files"),
        (false, true) => format!("{} so far \u{b7} reading the rest\u{2026}", files(all)),
        (true, true) => format!("The best {shown} of {all} so far \u{b7} reading the rest\u{2026}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_over_what_was_found_counts_them_and_says_when_they_are_the_best_of_more_or_not_all_there_is() {
        assert_eq!(found_said(1, 1, false), "1 file");
        assert_eq!(found_said(12, 12, false), "12 files");
        assert_eq!(found_said(200, 1432, false), "The best 200 of 1432 files");
        assert_eq!(found_said(3, 3, true), "3 files so far \u{b7} reading the rest\u{2026}");
        assert_eq!(found_said(1, 1, true), "1 file so far \u{b7} reading the rest\u{2026}");
        assert_eq!(found_said(200, 900, true), "The best 200 of 900 so far \u{b7} reading the rest\u{2026}");
    }

    #[test]
    fn the_head_of_the_sessions_names_the_branch_only_where_the_panel_is_as_wide_as_it_begins() {
        for (width, named) in [
            (SESSIONS_WIDTH + 120.0, true),
            (SESSIONS_WIDTH, true),
            (SESSIONS_WIDTH - 0.5, false),
            (208.0, false),
            (FILES_LEAST, false),
        ] {
            assert_eq!(head_shows_branch(width), named, "a panel {width} wide");
        }
    }

    #[test]
    fn one_place_has_one_name_and_one_word_in_every_panel_whether_or_not_a_repository_is_there() {
        let repository = projects::Found::new("/work/alpha".into(), Some("main".to_string()));
        let bare = projects::Found::new("/srv/git/delta.git".into(), None);
        let started_in = projects::Found { root: "/work/gamma".into(), branch: None, kind: projects::Kind::Folder, copy: None };
        let project = ("This project", "Back to this project", "No sessions in this project");
        let folder = ("This folder", "Back to this folder", "No sessions in this folder");
        // What was found for the pane, the folder that its files are at, and then the name, the switch, its tip and the empty line.
        let table = [
            (Some(&repository), Some("/work/alpha"), Some(("alpha", project))),
            // The files can be at a folder inside the project: the project is still the place.
            (Some(&repository), Some("/work/alpha/src"), Some(("alpha", project))),
            (Some(&bare), Some("/srv/git/delta.git"), Some(("delta", project))),
            // A folder that has no repository, one that a pane was started in or not: its own name, and "folder" for the word.
            (None, Some("/work/beta"), Some(("beta", folder))),
            (Some(&started_in), Some("/work/gamma"), Some(("gamma", folder))),
            (None, None, None),
        ];
        for (found, files, want) in table {
            let place = Place::of(found, files.map(Path::new));
            let got = place.as_ref().map(|place| (place.name.as_str(), (place.this(), place.back_to(), place.no_sessions())));
            assert_eq!(got, want, "found {found:?}, files at {files:?}");
        }
        // The files call a folder what the head of the sessions calls it.
        let beta = Path::new("/work/beta");
        assert_eq!(Place::of(None, Some(beta)).map(|place| place.name), Some(projects::name_of(beta)));
    }

    #[test]
    fn side_panel_box_eases_from_its_outer_edge_to_full_width() {
        let left_rect = Rect { x: 8.0, y: 40.0, w: 240.0, h: 600.0 };
        assert_eq!(eased_dock_box(files_panel::Side::Left, left_rect, 0.0), (8.0, 0.0));
        assert_eq!(eased_dock_box(files_panel::Side::Left, left_rect, 1.0), (8.0, 240.0));

        let right_rect = Rect { x: 952.0, y: 40.0, w: 240.0, h: 600.0 };
        assert_eq!(eased_dock_box(files_panel::Side::Right, right_rect, 0.0), (1192.0, 0.0));
        assert_eq!(eased_dock_box(files_panel::Side::Right, right_rect, 1.0), (952.0, 240.0));
        let (mid_x, mid_w) = eased_dock_box(files_panel::Side::Right, right_rect, 0.5);
        assert!(mid_w > 120.0 && mid_w < 240.0);
        assert!((mid_x + mid_w - 1192.0).abs() < 1e-3);
    }
}
