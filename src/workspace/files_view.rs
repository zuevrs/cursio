use super::*;

impl Workspace {
    /// The files of the project, a card at the left of the window.
    pub(super) fn render_files(&self, rect: Rect, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let tree = self.files.tree.as_ref();
        let name = match (&self.machine, tree) {
            (_, Some(tree)) => tree
                .root()
                .file_name()
                .map_or_else(|| "/".to_string(), |name| name.to_string_lossy().into_owned()),
            (Some(machine), None) => machine.clone(),
            (None, None) => "Files".to_string(),
        };
        let branch = tree.and_then(|tree| tree.branch()).map(str::to_string);
        let searching = !self.files_query(cx).is_empty();
        // What has changed in the project: a count that is clicked to see only those.
        let changed = tree.map_or(0, |tree| tree.changed());
        let only = self.files.changed_only && changed > 0;
        let changes_chip = (changed > 0 && self.files.card.view == card::View::Files).then(|| {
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
        // The name of the project is where the others are gone to from.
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
                    .id("files-project")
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
                    .child(glyph(assets::FOLDER, 13.0, theme.text_dim))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(SharedString::from(name)),
                    )
                    .when(switchable, |this| this.child(glyph(assets::CHEVRON_DOWN, 11.0, theme.text_faint))),
                || "files-project".to_string(),
            ))
            .children(branch.map(|branch| {
                probe::named(
                    div()
                        .id("files-branch")
                        .flex_none()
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
                        .child(glyph(assets::GIT_BRANCH, 11.0, theme.text_dim))
                        .child(div().min_w_0().truncate().child(SharedString::from(branch))),
                    || "files-branch".to_string(),
                )
            }))
            .child(div().flex_1())
            .children(changes_chip)
            .child(probe::named(
                round_button("files-close", assets::CLOSE, theme, 22.0)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_files(window, cx))),
                || "files-close".to_string(),
            ));
        let said = |text: String| {
            div()
                .px(px(14.0))
                .py(px(6.0))
                .text_size(px(12.0))
                .text_color(theme.text_faint)
                .child(SharedString::from(text))
                .into_any_element()
        };
        // Where a file is looked for by a few letters of its name.
        let search = (tree.is_some() && self.files.card.view == card::View::Files).then(|| {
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
                    .child(glyph(assets::SEARCH, 13.0, theme.text_dim))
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
        // On another computer, the computer is the first thing the foot of the card says.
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
        // What went wrong in reaching the other computer, in a few lines.
        let trouble = self.files.trouble.as_ref().map(|trouble| {
            let lines: Vec<&str> = trouble.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
            let head = lines.iter().take(3).copied().collect::<Vec<_>>().join(" ");
            div()
                .mx(px(10.0))
                .mb(px(6.0))
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(widgets::RADIUS))
                .bg(theme.warn.opacity(0.10))
                .border_1()
                .border_color(theme.warn.opacity(0.35))
                .text_size(px(11.5))
                .text_color(theme.text_dim)
                .child(SharedString::from(head))
        });
        let body = match tree {
            _ if self.files.card.view == card::View::Sessions => self.card_sessions(cx),
            _ if self.files.card.view == card::View::Changes => self.card_changes(rect.w, cx),
            None => match (&self.machine, &self.files.trouble) {
                (Some(machine), None) if self.far.is_some() => said(format!("Looking at {machine}\u{2026}")),
                (Some(machine), None) => said(format!("{machine} is not in the config any more.")),
                (Some(_), Some(_)) => div().flex_1().min_h_0().children(trouble).into_any_element(),
                (None, _) => said("There is no folder to show.".to_string()),
            },
            Some(tree) if searching => {
                let list = match &self.files.index {
                    Some(index) if index.root == tree.root() => {
                        if self.files.found.is_empty() {
                            said("No file goes with that.".to_string())
                        } else {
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
                                if let Some(relative) = index.files.get(*at) {
                                    list = list.child(self.found_row(ix, relative, tree.root(), cx));
                                }
                            }
                            widgets::scrolling(list, &self.files.results).into_any_element()
                        }
                    }
                    _ => said("Reading the files\u{2026}".to_string()),
                };
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(list)
                    .child(footer("\u{21b5} puts it in the prompt \u{b7} esc back"))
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
                        clicked: Rc::new({
                            let this = this.clone();
                            move |path, window, cx| {
                                let path = path.to_path_buf();
                                this.update(cx, |this, cx| this.file_clicked(&path, false, window, cx));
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
                        .child(footer("Click a file to put its name in the prompt"))
                        .into_any_element()
                }
                _ => said("Nothing in this folder.".to_string()),
            },
        };
        div()
            .id("files")
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .flex()
            .flex_col()
            .rounded(px(CARD_RADIUS))
            .bg(theme.card)
            .border_1()
            .border_color(theme.card_border)
            .shadow(soft_shadow(theme.card_shadow, 18.0))
            .child(header)
            .child(self.card_switch(cx))
            .children(search)
            // Another view comes in with a short fade where motion is wanted; where it is not, this is the body as it is.
            .child(widgets::eased(
                widgets::moves(),
                div().flex_1().min_h_0().flex().flex_col().child(body),
                ("card-body", self.files.card.view as usize),
                Duration::from_millis(120),
                |body: gpui_kit::Div, done| body.opacity(done),
            ))
    }

    /// The edge of the card of the files, which is taken to make it wider or
    /// narrower, and clicked twice to give it its width back.
    pub(super) fn render_files_edge(&self, rect: Rect, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let resizing = self.files.resizing;
        let group = SharedString::from("files-edge");
        probe::named(
            div()
                .id("files-edge")
                .group(group.clone())
                .absolute()
                .left(px(rect.x + rect.w - 5.0))
                .top(px(rect.y))
                .w(px(10.0))
                .h(px(rect.h))
                .flex()
                .items_center()
                .justify_center()
                .cursor_col_resize()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseDownEvent, _, cx| {
                        if event.click_count >= 2 {
                            this.files.width = None;
                            this.files.resizing = false;
                            this.touch(cx);
                        } else {
                            this.files.resizing = true;
                        }
                        cx.notify();
                    }),
                )
                .child(
                    // A hairline all along the card, over the border it has, which thickens when it is pointed at or taken.
                    div()
                        .w(px(if resizing { 3.0 } else { 1.0 }))
                        .h(px((rect.h - 2.0 * CARD_RADIUS).max(0.0)))
                        .rounded_full()
                        .bg(if resizing { theme.text_faint } else { gpui_kit::transparent_black() })
                        .group_hover(group, |style| style.w(px(3.0)).bg(theme.text_faint.opacity(0.8))),
                ),
            || "files-edge".to_string(),
        )
    }

    /// One line of what was found for what was typed: the name of the file,
    /// and the folders it is in.
    fn found_row(&self, index: usize, relative: &str, root: &Path, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (folders, name) = relative.rsplit_once('/').unwrap_or(("", relative));
        let (clicked, menu) = (root.join(relative), root.join(relative));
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
            .hover(|style| style.bg(theme.pill_hover))
            .active(|style| style.bg(theme.pill_active))
            .child(glyph(assets::FILE, 14.0, theme.text_faint))
            .child(
                div()
                    .flex_none()
                    .max_w(px(150.0))
                    .truncate()
                    .text_size(px(12.5))
                    .text_color(theme.text)
                    .child(SharedString::from(name.to_string())),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.0))
                    .text_color(theme.text_faint)
                    .child(SharedString::from(folders.to_string())),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.found_clicked(&clicked, window, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_files_menu(menu.clone(), false, event.position, window, cx);
                }),
            );
        probe::named(line, || format!("files-found-{}", probe::slug(relative, || index.to_string()))).into_any_element()
    }
}
