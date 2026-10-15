use super::*;
use crate::controls::{Phase, Room, state_block};

/// How tall the head of the panel at the right is: it holds the switch between the files and the changes.
const DOCK_HEAD: f32 = 36.0;

/// The small pill that names the branch the project is on.
fn branch_chip(id: &'static str, branch: String, theme: Theme) -> Stateful<gpui_kit::Div> {
    probe::named(
        div()
            .id(id)
            // It is cut with an ellipsis before anything beside it is pushed out of a head that is narrow.
            .flex_shrink(1.0)
            .min_w(px(36.0))
            .max_w(px(112.0))
            .h(px(20.0))
            .px(px(7.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .rounded_full()
            .bg(theme.chip)
            .text_size(px(11.0))
            .text_color(theme.text_dim)
            .tooltip(widgets::tip_of(branch.clone(), Some("The branch the project is on"), theme))
            .child(glyph(assets::GIT_BRANCH, controls::ICON_SMALL, theme.text_dim))
            .child(div().min_w_0().truncate().child(SharedString::from(branch))),
        move || id.to_string(),
    )
}

/// How wide and where a side panel's box is drawn when `done` of its `Motion::BASE` opening has gone by: it grows from the
/// edge of the window it sits on, while the panes under it are resized once to their final place.
pub(super) fn eased_dock_box(side: files_panel::Side, rect: Rect, done: f32) -> (f32, f32) {
    let way = widgets::settle(done);
    let w = (rect.w * way).max(0.0);
    let x = match side {
        files_panel::Side::Left => rect.x,
        files_panel::Side::Right => rect.x + rect.w - w,
    };
    (x, w)
}

impl Workspace {
    /// What the panels call the project of the pane in front: the name of its folder; the computer, on another computer that
    /// has none yet; and `nothing` where there is no folder to show.
    fn project_name(&self, nothing: &str) -> String {
        match (&self.machine, self.files.tree.as_ref()) {
            (_, Some(tree)) => {
                tree.root().file_name().map_or_else(|| "/".to_string(), |name| name.to_string_lossy().into_owned())
            }
            (Some(machine), None) => machine.clone(),
            (None, None) => nothing.to_string(),
        }
    }

    /// The frame of a panel: a card on the glass, where `rect` is, to be given its head and what it shows.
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
            .bg(theme.card)
            .border_1()
            .border_color(theme.card_border)
            .shadow(soft_shadow(theme.card_shadow, 18.0))
    }

    /// The sessions of the project, a panel at the left of the panes, after the sidebar when there is one. Its head is the
    /// project, which is where the others are gone to from, and the way to put the panel away.
    pub(super) fn render_sessions(&self, rect: Rect, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let branch = self.files.tree.as_ref().and_then(|tree| tree.branch()).map(str::to_string);
        let name = self.project_name("Sessions");
        let switchable = self.machine.is_none() || self.far.is_some();
        let header = div()
            .h(px(HEADER_HEIGHT))
            .flex_none()
            .pl(px(8.0))
            .pr(px(8.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(probe::named(
                div()
                    .id("sessions-project")
                    .min_w_0()
                    .h(px(24.0))
                    .px(px(6.0))
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .rounded(px(widgets::RADIUS))
                    .when(switchable, |this| {
                        this.cursor_pointer()
                            .hover(|style| style.bg(theme.chip))
                            .active(|style| style.bg(theme.pill_active))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_projects(window, cx)))
                    })
                    .child(glyph(assets::FOLDER, controls::ICON, theme.text_dim))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(SharedString::from(name)),
                    )
                    .when(switchable, |this| this.child(glyph(assets::CHEVRON_DOWN, controls::ICON_SMALL, theme.text_faint))),
                || "sessions-project".to_string(),
            ))
            .children(branch.map(|branch| branch_chip("sessions-branch", branch, theme)))
            .child(div().flex_1())
            .child(probe::named(
                round_button("sessions-close", assets::CLOSE, theme, 22.0)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_sessions(window, cx))),
                || "sessions-close".to_string(),
            ));
        let card = self
            .dock_card("sessions", rect)
            .child(header)
            .child(div().flex_1().min_h_0().flex().flex_col().child(self.card_sessions(window, cx)));
        widgets::eased(
            widgets::moves() && !self.files.sessions.resizing,
            card,
            "dock-width-sessions",
            widgets::Motion::BASE,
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
            probe::named(
                widgets::pill(
                    "files-changes",
                    22.0,
                    widgets::Colours {
                        fill: if only { theme.warn.opacity(0.16) } else { theme.chip },
                        text: if only { theme.text } else { theme.text_dim },
                        hover: if only { theme.warn.opacity(0.26) } else { theme.pill_hover },
                        press: if only { theme.warn.opacity(0.34) } else { theme.pill_active },
                    },
                )
                    .px(px(8.0))
                    .border_1()
                    .border_color(if only { theme.warn.opacity(0.45) } else { gpui_kit::transparent_black() })
                    .text_size(px(11.5))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .child(div().size(px(6.0)).rounded_full().bg(theme.warn))
                    .child(SharedString::from(changed.to_string()))
                    .tooltip(widgets::tip(
                        "Changed since the last commit",
                        Some(if only { "Click to see all the files again" } else { "Click to see only these files" }),
                        None,
                        theme,
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.files.changed_only = !this.files.changed_only;
                        cx.notify();
                    })),
                || "files-changes".to_string(),
            )
        });
        // What the head has room for at this width (`card::head_fit`): where it is crowded, the quiet name of the project goes first
        // (it is only the room that is left), then the words of the chip of the pull request are cut with an ellipsis, then the count
        // of the changes goes, and last the chip. The way to put the panel away is never clipped.
        let digits = if changed > 0 { changed.to_string().len() } else { 0 };
        let fit = card::head_fit(rect.w, digits, self.files.card.ship.pr().is_some());
        let header = div()
            .h(px(DOCK_HEAD))
            .flex_none()
            .pl(px(8.0))
            .pr(px(8.0))
            .flex()
            .items_center()
            .child(self.card_switch(fit.count, cx))
            // The room that is left is the name's, with its gap inside, so that it takes no gap with it when it is gone.
            .child(div().flex_1().min_w_0().overflow_hidden().flex().justify_end().child(probe::named(
                div()
                    .id("files-project")
                    .min_w_0()
                    .truncate()
                    .pl(px(8.0))
                    .text_size(px(11.5))
                    .text_color(theme.text_faint)
                    .child(SharedString::from(if view == card::View::Browser { String::new() } else { self.project_name("Files") })),
                || "files-project".to_string(),
            )))
            // The pull request of the branch, when it has one: its number and how its checks stand.
            .children(self.ship_chip(cx).filter(|_| fit.chip))
            .child(div().flex_none().ml(px(8.0)).child(probe::named(
                round_button("files-close", assets::CLOSE, theme, 22.0)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_files(window, cx))),
                || "files-close".to_string(),
            )));
        // The branch, and how many files have changed, under the head.
        let status = ((branch.is_some() || changes_chip.is_some()) && view != card::View::Browser).then(|| {
            div()
                .flex_none()
                .h(px(24.0))
                .mx(px(10.0))
                .mb(px(4.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .children(branch.map(|branch| branch_chip("files-branch", branch, theme)))
                .child(div().flex_1())
                .children(changes_chip)
        });
        // What the panel says when it has nothing to list is one thing wherever it is said (`controls::state_block`).
        let block = |phase: Phase, title: String| state_block(phase, Room::Panel, title, &theme);
        // Where a file is looked for by a few letters of its name.
        let search = (tree.is_some() && view == card::View::Files).then(|| {
            let field = self.files.search.clone();
            let focused = field.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window));
            probe::named(
                div()
                    .id("files-search")
                    .mx(px(10.0))
                    .mb(px(6.0))
                    .h(px(28.0))
                    .px(px(9.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .rounded(px(widgets::RADIUS))
                    .bg(theme.chip)
                    .border_1()
                    .border_color(if focused { theme.accent } else { gpui_kit::transparent_black() })
                    .cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, window, cx| {
                            this.find_file(window, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(glyph(assets::SEARCH, controls::ICON, theme.text_dim))
                    .child(match field {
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
                            round_button("files-search-clear", assets::CLOSE, theme, 18.0)
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.end_search(window, cx))),
                            || "files-search-clear".to_string(),
                        ))
                    }),
                || "files-search".to_string(),
            )
        });
        // On another computer, the computer is the first thing the foot of the panel says.
        let machine_said = self.machine.clone();
        let footer = move |text: &'static str| {
            div()
                .flex_none()
                .px(px(14.0))
                .py(px(8.0))
                .border_t_1()
                .border_color(theme.card_border)
                .text_size(px(11.0))
                .text_color(theme.text_faint)
                .child(SharedString::from(match &machine_said {
                    Some(machine) => format!("{machine} \u{b7} {text}"),
                    None => text.to_string(),
                }))
        };
        // What went wrong in reaching the other computer: what it is, why in a quiet line, and a way to ask again now.
        let mono = SharedString::from(self.config.font.family.clone());
        let trouble = self.files.trouble.as_ref().map(|trouble| {
            let title = match &self.machine {
                Some(machine) => format!("Could not read the files on {machine}"),
                None => "Could not read the files".to_string(),
            };
            let failed = block(Phase::Failed, title).reason(trouble, mono.clone());
            if self.machine.is_some() && crate::far::is_older(trouble) {
                // It answered: it is the Cursio there that is older, and no asking again mends that. Putting this one there does.
                failed
                    .hint("The computer answers, but it needs this build of Cursio to show its files.")
                    .action("files-update-there", "Update there", cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.computer_do(crate::settings_ui::Computing::Update, cx)
                    }))
                    .also("files-try-again", controls::RETRY, cx.listener(|this, _: &ClickEvent, _, cx| this.files_again(cx)))
            } else {
                failed
                    .hint("Check that the computer is on and that ssh reaches it.")
                    .retry("files-try-again", cx.listener(|this, _: &ClickEvent, _, cx| this.files_again(cx)))
            }
        });
        let body = match tree {
            _ if view == card::View::Changes => self.card_changes(rect.w, cx),
            _ if view == card::View::Browser => self.render_browser(rect.w, window, cx).into_any_element(),
            None => match (&self.machine, &self.files.trouble) {
                (Some(machine), None) if self.far.is_some() => {
                    block(Phase::Loading, format!("Looking at {machine}\u{2026}")).into_any_element()
                }
                (Some(machine), None) => block(Phase::Failed, format!("{machine} is not in the config any more"))
                    .hint("Add it again under Settings, Computers, or close this tab.")
                    .into_any_element(),
                (Some(_), Some(_)) => div().flex_1().min_h_0().children(trouble).into_any_element(),
                (None, _) => block(Phase::Empty, "No folder is open".to_string())
                    .icon(assets::FOLDER)
                    .hint("Open one to see its files.")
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
                            block(Phase::Empty, format!("No file goes with \u{201c}{query}\u{201d}"))
                                .icon(assets::SEARCH)
                                .hint("Try a part of the name, or of the folder it is in.")
                                .into_any_element()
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
                    let shown = files_list::Shown {
                        theme,
                        root: tree.root().to_path_buf(),
                        listed: only,
                        looks: self.files.looks.clone(),
                        chosen: Rc::new(self.files.card.chosen.iter().cloned().collect()),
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
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .children(trouble)
                        .child(div().flex_1().min_h_0().px(px(6.0)).pb(px(8.0)).child(files_list::view(&list, shown, cx)))
                        .children(self.choice_bar(cx))
                        .children(self.new_row(window, cx))
                        .child(self.foot_with_new("Click a file to read it", rect.w, &footer, cx))
                        .into_any_element()
                }
                // An empty folder is where a new file is most wanted.
                _ => div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(div().flex_1().min_h_0().flex().flex_col().child(block(Phase::Empty, "Nothing in this folder".to_string()).icon(assets::FOLDER)))
                    .children(self.new_row(window, cx))
                    .child(self.foot_with_new("Make a file to start", rect.w, &footer, cx))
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
            widgets::Motion::BASE,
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
                        .group_hover(group, |style| style.w(px(3.0)).bg(theme.text_faint.opacity(0.8))),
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
            color: Some(theme.accent),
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
            .h(px(24.0))
            .flex_none()
            .px(px(8.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .rounded(px(7.0))
            .cursor_pointer()
            .when(index == self.files.pick, |this| this.bg(theme.row_selected))
            .when(chosen, |this| this.bg(theme.accent.opacity(0.12)))
            .hover(|style| style.bg(theme.pill_hover))
            .active(|style| style.bg(theme.pill_active))
            .child(if chosen {
                glyph(assets::CHECK, controls::ICON, theme.accent)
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
