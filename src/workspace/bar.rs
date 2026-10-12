use super::*;

impl Workspace {
    /// One chip for the tabs of a project that is folded: its name and colour, how many tabs it stands
    /// for, and how many of their panes ask something of the user. A click puts the tabs back.
    fn folded_chip(
        &self,
        root: &Path,
        members: &[usize],
        tint: Option<usize>,
        cell: Option<f32>,
        cx: &Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let colour: Hsla = tint.map_or(theme.text_dim, |ix| gpui_kit::rgb(mark::TINTS[ix].1).into());
        let named = projects::name_of(root);
        let (label, _) = tabs::label_of(&named);
        let first = members.first().copied().unwrap_or(0);
        let id = self.tabs.get(first).map_or(0, |tab| tab.id);
        let wants = |pane: &PaneId| {
            self.panes.get(pane).is_some_and(|pane| pane.attention || pane.seen == Some(Seen::Asking))
        };
        let asking: usize = members
            .iter()
            .filter_map(|ix| self.tabs.get(*ix))
            .map(|tab| tab.root.leaves().iter().filter(|pane| wants(pane)).count())
            .sum();
        let names: Vec<String> = members.iter().map(|ix| self.tab_label(*ix, cx).0).collect();
        let tip = if asking > 0 { format!("{} tabs, {asking} ask something of you", members.len()) } else { names.join(", ") };
        let root = root.to_path_buf();
        let join = root.clone();
        let chip = div()
            .id(("tab-folded", id))
            .h(px(tabs::HEIGHT))
            .pl(px(9.0))
            .pr(px(8.0))
            .max_w(px(220.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .rounded(px(widgets::RADIUS))
            .cursor_pointer()
            .border_1()
            .border_color(colour.opacity(if asking > 0 { 0.7 } else { 0.32 }))
            .bg(colour.opacity(0.14))
            .hover(|style| style.bg(colour.opacity(0.26)))
            .active(|style| style.bg(colour.opacity(0.36)))
            .when_some(cell, |this, cell| this.w(px(cell)).min_w(px(cell)).max_w(px(cell)))
            .flex_none()
            .tooltip(widgets::tip_with(format!("Unfold {named}"), tip, theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.unfold_project(&root, cx);
            }))
            // A tab carried here joins the project, pinned to it.
            .drag_over::<DraggedTab>(move |style, _, _, _| style.bg(colour.opacity(0.34)).border_color(colour))
            .on_drop(cx.listener(move |this, carried: &DraggedTab, _, cx| {
                cx.stop_propagation();
                this.drop_tab_on_project(carried.id, &join, cx);
            }))
            .child(div().size(px(6.0)).flex_none().rounded_full().bg(colour))
            .child(
                div()
                    .min_w_0()
                    .flex_shrink(1.0)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.0))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(colour)
                    .child(SharedString::from(label)),
            )
            .child(
                div()
                    .flex_none()
                    .h(px(16.0))
                    .min_w(px(16.0))
                    .px(px(4.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(colour.opacity(0.18))
                    .text_size(px(10.5))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(colour)
                    .child(SharedString::from(members.len().to_string())),
            )
            .when(asking > 0, |this| {
                this.child(
                    div()
                        .flex_none()
                        .h(px(16.0))
                        .min_w(px(16.0))
                        .px(px(4.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(theme.waiting.opacity(0.22))
                        .text_size(px(10.5))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(theme.warn)
                        .child(SharedString::from(asking.to_string())),
                )
            })
            .child(glyph(assets::CHEVRON_RIGHT, 9.0, colour.opacity(0.8)));
        probe::named(chip, move || format!("tab-folded-{first}")).into_any_element()
    }

    /// The bar over the panes, from `left` (where the sidebar ends: nothing without one) to the right edge of the window.
    pub(super) fn render_bar(&self, left: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        // With the tabs in the sidebar the strip is not drawn: the bar says which tab is in front, and keeps its buttons.
        let vertical = self.vertical();
        let front = vertical.then(|| self.render_front_tab(left == 0.0, cx));

        let host = machines::chips(&self.machines, theme, cx);
        let agents = self.agents(cx);
        // The tabs of one project share a colour. And when there are more of
        // them than the strip shows, they are of one width, so that it shows
        // whole tabs, and not a piece of one at its edge.
        let tints = self.tab_tints();
        let room = self.strip_room();
        // What the strip has: the tabs, and a chip for each project whose tabs are folded.
        let items = self.strip_items();
        let cell = tabs::cell_width(room, items.len());
        // The first tab of each run of a project says which it is, if all of them
        // fit with that said: with more tabs than room, their colour is all they have.
        let labels: Vec<Option<(String, f32)>> = {
            // By what the strip has: a chip that stands for folded tabs has its project's name in it.
            let roots: Vec<Option<&Path>> = items
                .iter()
                .map(|item| match item {
                    tabs::Item::Tab(ix) => self.tabs.get(*ix).and_then(|tab| self.tab_group(tab)),
                    tabs::Item::Folded { root, .. } => Some(root.as_path()),
                })
                .collect();
            let starts = tabs::label_starts(&roots);
            let mut said: Vec<Option<(String, f32)>> = vec![None; self.tabs.len()];
            for ((item, start), root) in items.iter().zip(&starts).zip(&roots) {
                if let (tabs::Item::Tab(ix), true, Some(root)) = (item, *start, root)
                    && tints.get(*ix).copied().flatten().is_some()
                {
                    said[*ix] = Some(tabs::label_of(&projects::name_of(root)));
                }
            }
            let needed = items.len() as f32 * tabs::MIN_WIDTH
                + items.len().saturating_sub(1) as f32 * tabs::GAP
                + said.iter().flatten().map(|(_, width)| *width).sum::<f32>()
                + items.iter().filter(|item| matches!(item, tabs::Item::Folded { .. })).count() as f32 * 40.0;
            if cell.is_none() && room >= needed { said } else { vec![None; self.tabs.len()] }
        };

        let tabs = items.iter().map(|item| {
            let ix = match item {
                tabs::Item::Tab(ix) => *ix,
                tabs::Item::Folded { root, tabs: members } => {
                    return self.folded_chip(root, members, tints.get(members[0]).copied().flatten(), cell, cx);
                }
            };
            let tab = &self.tabs[ix];
            let active = ix == self.active;
            let (name, folder) = self.tab_label(ix, cx);
            let field = self
                .renaming
                .as_ref()
                .filter(|renaming| renaming.tab == tab.id)
                .map(|renaming| renaming.field.clone());
            let renaming = field.is_some();
            let carried = DraggedTab {
                id: tab.id,
                from: ix,
                label: SharedString::from(name.clone()),
            };
            let leaves = tab.root.leaves();
            // Each pane has a disc, which says what it is and how it is. The pane
            // that is in front of the tab has the one in front, and the others lie
            // behind it, a little of each showing, as cards in a hand do.
            let mut badges = self.badges(&leaves, &agents);
            badges.sort_by_key(|badge| badge.pane != tab.focused);
            // An agent that says nothing is as its screen shows it.
            let seen_of = |id: &PaneId| self.panes.get(id).and_then(|pane| pane.seen);
            let wants = |id: &PaneId| {
                self.panes.get(id).is_some_and(|pane| pane.attention) || seen_of(id) == Some(Seen::Asking)
            };
            // How many of its panes want the user: more than one is told.
            let asking = leaves.iter().filter(|id| wants(id)).count();
            let group = SharedString::from(format!("tab-{}", tab.id));
            let discs = !badges.is_empty();
            // The discs of the panes, the first in front of the rest; with more than
            // three, how many more there are.
            let stack = discs.then(|| {
                const DISC: f32 = tabs::DISC;
                // How much of a disc shows from behind the one in front of it.
                const PEEK: f32 = tabs::PEEK;
                let shown = badges.len().min(3);
                let more = badges.len() - shown;
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(3.0))
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .w(px(DISC + PEEK * (shown - 1) as f32))
                            .h(px(DISC))
                            // The one at the back is painted first.
                            .children(badges.into_iter().take(3).enumerate().rev().map(|(n, badge)| {
                                let pane = badge.pane;
                                let said = badge.said.clone();
                                let ring = match badge.look {
                                    rail::Look::Working => Some(theme.accent),
                                    rail::Look::Waiting => Some(theme.waiting),
                                    rail::Look::Error => Some(theme.danger),
                                    _ => None,
                                };
                                probe::named(
                                    div()
                                        .id(("tab-disc", tab.id * 4 + n as u64))
                                        .absolute()
                                        .top_0()
                                        .left(px(PEEK * n as f32))
                                        .flex()
                                        .cursor_pointer()
                                        .tooltip(widgets::tip_of(said, Some("Click to go to it, right click to mark it"), theme))
                                        // A click on a disc is a click on that pane: it comes to the front.
                                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                            cx.stop_propagation();
                                            this.select_tab_at(ix, window, cx);
                                            this.focus_pane(pane, window, cx);
                                        }))
                                        .on_mouse_down(
                                            MouseButton::Right,
                                            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                                cx.stop_propagation();
                                                this.open_mark_menu(pane, f32::from(event.position.x), window, cx);
                                            }),
                                        )
                                        .child(
                                            widgets::disc(DISC, badge.tint, badge.face, ring, theme)
                                                // What is in front throws a little shadow on what is behind it.
                                                .when(n + 1 < shown, |disc| disc.shadow(deck_shadow(theme))),
                                        ),
                                    move || format!("tab-disc-{ix}-{n}"),
                                )
                            })),
                    )
                    .when(more > 0, |this| {
                        this.child(
                            div()
                                .flex_none()
                                .text_size(px(10.5))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(theme.text_faint)
                                .child(SharedString::from(format!("+{more}"))),
                        )
                    })
            });
            let chip = div()
                .id(("tab", tab.id))
                .group(group.clone())
                .relative()
                .h(px(tabs::HEIGHT))
                .pl(px(if discs { 5.0 } else { 10.0 }))
                .pr(px(4.0))
                // When there are more tabs than fit, they all give way a little, down
                // to a width at which a name can still be read; past that the strip scrolls,
                // by whole tabs (`cell`).
                .min_w(px(if renaming {
                    200.0
                } else {
                    tabs::MIN_WIDTH + labels[ix].as_ref().map_or(0.0, |(_, width)| *width)
                }))
                .max_w(px(if renaming { 260.0 } else if discs && leaves.len() > 2 { 224.0 } else { 200.0 }))
                .flex_shrink(1.0)
                .when_some(cell.filter(|_| !renaming), |this, cell| {
                    this.w(px(cell)).min_w(px(cell)).max_w(px(cell)).flex_none()
                })
                .flex()
                .items_center()
                .gap(px(6.0))
                .rounded(px(widgets::RADIUS))
                .cursor_pointer()
                .border_1()
                .border_color(gpui_kit::transparent_black())
                .when(active, |this| {
                    this.bg(theme.pill_active)
                        .border_color(theme.pill_active_border)
                })
                .when(!active, |this| this.hover(|style| style.bg(theme.pill_hover)).active(|style| style.bg(theme.pill_active)))
                .when(!renaming, |this| {
                    this.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        if event.click_count() >= 2 {
                            this.start_rename(ix, window, cx);
                        } else {
                            this.select_tab_at(ix, window, cx);
                        }
                    }))
                    .on_drag(carried, move |carried, _, _, cx| {
                        cx.new(|_| TabGhost::new(carried.label.clone(), theme))
                    })
                })
                // Where a carried tab would land.
                .drag_over::<DraggedTab>(move |style, carried, _, _| {
                    if carried.from == ix {
                        style
                    } else {
                        style.bg(theme.pill_hover).border_color(theme.accent)
                    }
                })
                .on_drop(cx.listener(move |this, carried: &DraggedTab, _, cx| {
                    cx.stop_propagation();
                    this.drop_tab_on(carried.id, ix, cx);
                }))
                // A right click marks the pane that is in front in it.
                .when(!renaming, |this| {
                    this.on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            if let Some(pane) = this.tabs.get(ix).map(|tab| tab.focused) {
                                this.open_mark_menu(pane, f32::from(event.position.x), window, cx);
                            }
                        }),
                    )
                })
                .when_some(labels[ix].clone().zip(tints.get(ix).copied().flatten()), |this, ((label, _), tint)| {
                    let colour: Hsla = gpui_kit::rgb(mark::TINTS[tint].1).into();
                    let root = self.tab_root_at(ix);
                    let named = projects::name_of(root.as_deref().unwrap_or(Path::new("")));
                    // The name of the project, which is also what folds its tabs into one chip.
                    this.child(probe::named(
                        widgets::pill(
                            ("tab-fold", tab.id),
                            16.0,
                            widgets::Colours {
                                fill: colour.opacity(0.16),
                                text: colour,
                                hover: colour.opacity(0.3),
                                press: colour.opacity(0.42),
                            },
                        )
                            .pl(px(7.0))
                            .pr(px(5.0))
                            .text_size(px(11.0))
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .tooltip(widgets::tip_of(format!("Fold {named}"), Some("Its tabs become one chip: click that to unfold"), theme))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                if let Some(root) = root.as_deref() {
                                    this.fold_project(root, window, cx);
                                }
                            }))
                            .child(div().size(px(5.0)).flex_none().rounded_full().bg(colour))
                            .child(SharedString::from(label))
                            .child(glyph(assets::CHEVRON_DOWN, 8.0, colour.opacity(0.75))),
                        move || format!("tab-fold-{ix}"),
                    ))
                })
                .when_some(stack, |this, stack| this.child(stack))
                // A tab that was pinned to a project says so, and a click on it lets it go.
                .when_some(tab.pinned.as_deref().map(projects::name_of), |this, pinned_to| {
                    let colour: Hsla = tints
                        .get(ix)
                        .copied()
                        .flatten()
                        .map_or(theme.text_dim, |tint| gpui_kit::rgb(mark::TINTS[tint].1).into());
                    let id = tab.id;
                    this.child(probe::named(
                        widgets::pill(
                            ("tab-pin", id),
                            16.0,
                            widgets::Colours {
                                fill: gpui_kit::transparent_black(),
                                text: colour,
                                hover: colour.opacity(0.24),
                                press: colour.opacity(0.34),
                            },
                        )
                            .size(px(16.0))
                            .justify_center()
                            .tooltip(widgets::tip_of(
                                format!("Pinned to {pinned_to}"),
                                Some("It stays among that project's tabs. A click lets it go"),
                                theme,
                            ))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                this.set_pin(id, None, cx);
                            }))
                            .child(glyph(assets::PIN, 10.0, colour)),
                        move || format!("tab-pin-{ix}"),
                    ))
                })
                .child(match field {
                    Some(field) => div()
                        .flex_1()
                        .min_w_0()
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                            match event.keystroke.key.as_str() {
                                "enter" => {
                                    cx.stop_propagation();
                                    this.finish_rename(true, true, window, cx);
                                }
                                "escape" => {
                                    cx.stop_propagation();
                                    this.finish_rename(false, true, window, cx);
                                }
                                _ => {}
                            }
                        }))
                        .child(field)
                        .into_any_element(),
                    None => div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_baseline()
                        .gap(px(6.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_size(px(12.5))
                        .child(
                            div()
                                .min_w_0()
                                .flex_shrink(1.0)
                                .overflow_hidden()
                                .text_ellipsis()
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(if active { theme.text } else { theme.text_dim })
                                .child(SharedString::from(name)),
                        )
                        .when_some(folder, |this, folder| {
                            this.child(
                                div()
                                    .min_w_0()
                                    .flex_shrink(2.0)
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .text_size(px(11.5))
                                    .text_color(theme.text_faint)
                                    .child(SharedString::from(folder)),
                            )
                        })
                        .into_any_element(),
                })
                .when(asking > 1 && !renaming, |this| {
                    this.child(
                        div()
                            .flex_none()
                            .h(px(16.0))
                            .min_w(px(16.0))
                            .px(px(5.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(theme.waiting.opacity(0.18))
                            .text_size(px(11.0))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.warn)
                            .child(SharedString::from(asking.to_string())),
                    )
                })
                .when(!renaming, |this| this.child(
                    div()
                        .id(("tab-close", tab.id))
                        .size(px(18.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .opacity(0.0)
                        .when(active, |this| this.opacity(0.7))
                        .group_hover(group, |style| style.opacity(0.9))
                        .hover(|style| style.bg(theme.pill_hover))
                        .active(|style| style.bg(theme.pill_active))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.close_tab_at(ix, window, cx);
                        }))
                        .child(glyph(assets::CLOSE, 10.0, theme.text_dim)),
                ))
                // The colour of its project, as a line under the tab.
                .when_some(tints.get(ix).copied().flatten(), |this, tint| {
                    let colour: Hsla = gpui_kit::rgb(mark::TINTS[tint].1).into();
                    this.child(
                        div()
                            .absolute()
                            .left(px(10.0))
                            .right(px(10.0))
                            .bottom(px(2.0))
                            .h(px(2.0))
                            .rounded_full()
                            .bg(colour.opacity(if active { 0.95 } else { 0.6 })),
                    )
                });
            let chip = probe::named(chip, move || format!("tab-{ix}"));
            if widgets::moves() && self.arrived == Some(tab.id) {
                chip.with_animation(("tab-arrives", tab.id), Animation::new(widgets::ARRIVAL), |chip, done| {
                    chip.opacity(widgets::settle(done))
                })
                .into_any_element()
            } else {
                chip.into_any_element()
            }
        });

        // More tabs than the strip shows: a way to all of them, by name.
        let hidden = self.tab_scroll.max_offset().x > px(2.0);
        let count = self.tabs.len();

        div()
            .absolute()
            .top_0()
            .left(px(left))
            .right_0()
            .h(px(BAR_HEIGHT))
            .pl(px(if left > 0.0 { 16.0 } else { BAR_LEFT }))
            .pr(px(14.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            // The window has no title bar of its own to drag it by, so the
            // empty parts of this one do the job. (With a sidebar, the traffic lights are on that.)
            .when(left == 0.0, |this| {
                this.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .w(px(BAR_LEFT - 8.0))
                        .h_full()
                        .on_mouse_down(MouseButton::Left, drag_window),
                )
            })
            .when(!vertical, |this| {
                this.child(host)
                    .child(div().w(px(1.0)).h(px(16.0)).flex_none().bg(theme.card_border))
                    .child(
                        div()
                            .id("tab-strip")
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .overflow_x_scroll()
                            .track_scroll(&self.tab_scroll)
                            .children(tabs),
                    )
            })
            .children(front)
            .when(hidden && !vertical, |this| {
                this.child(probe::named(
                    div()
                        .id("tabs-all")
                        .h(px(tabs::HEIGHT))
                        .px(px(8.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .rounded(px(widgets::RADIUS))
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.pill_hover))
                        .active(|style| style.bg(theme.pill_active))
                        .tooltip(widgets::tip("All tabs", Some("Go to a tab by its name"), None, theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_tabs(window, cx)))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(theme.text_dim)
                                .child(SharedString::from(count.to_string())),
                        )
                        .child(glyph(assets::CHEVRON_DOWN, 11.0, theme.text_faint)),
                    || "tabs-all".to_string(),
                ))
            })
            .when(!vertical, |this| {
                this.child(probe::named(
                    round_button("new-tab", assets::PLUS, theme, tabs::BUTTON)
                        .tooltip(widgets::tip("New tab", None, Some("\u{2318}T".to_string()), theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            let cwd = this.current_directory(cx);
                            this.open_tab(cwd, None, window, cx);
                        }))
                        // Dropped past the last tab, a tab goes to the end.
                        .drag_over::<DraggedTab>(move |style, _, _, _| {
                            style.bg(theme.pill_hover)
                        })
                        .on_drop(cx.listener(|this, carried: &DraggedTab, _, cx| {
                            let last = this.tabs.len().saturating_sub(1);
                            this.move_tab(carried.id, last, cx);
                        })),
                    || "new-tab".to_string(),
                ))
                .child({
                    let spare = self.spare.clone();
                    div()
                        .flex_1()
                        .h_full()
                        .on_mouse_down(MouseButton::Left, drag_window)
                        // Takes no room: it is how wide the free space is.
                        .child(
                            canvas(move |bounds, _, _| spare.set(f32::from(bounds.size.width)), |_, _, _, _| {})
                                .absolute()
                                .size_full(),
                        )
                })
            })
            // With the files beside the panes, the project is told there, in the card.
            .when(!self.files.open, |this| this.child(self.render_project_chip(cx)))
            .child(probe::named(
                round_button("files", assets::FILES, theme, tabs::BUTTON)
                    .selected(self.files.open)
                    .tooltip(widgets::tip(
                        "Files",
                        Some("The files of the project, beside the panes"),
                        Some("\u{2318}B".to_string()),
                        theme,
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_files(window, cx))),
                || "files".to_string(),
            ))
            .child(probe::named(
                round_button("palette", assets::COMMAND, theme, tabs::BUTTON)
                    .tooltip(widgets::tip(
                        "Commands",
                        Some("All that Cursio does, by name"),
                        Some("\u{2318}P".to_string()),
                        theme,
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.toggle_palette(window, cx);
                    })),
                || "palette".to_string(),
            ))
            .child(probe::named(
                round_button("point-screen", assets::SCAN, theme, tabs::BUTTON)
                    // On another computer the picture could not be read there.
                    .when(self.machine.is_some(), |this| this.opacity(0.45))
                    .tooltip(widgets::tip(
                        "Show the agent the screen",
                        Some(if self.machine.is_some() {
                            "Not for a computer over ssh: the picture is a file of this Mac"
                        } else {
                            "Frame a part of the screen: the agent in this pane gets a picture of it"
                        }),
                        self.config
                            .region
                            .enabled
                            .then(|| crate::settings_ui::describe_key(true, &self.config.region.key)),
                        theme,
                    ))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WorkspaceEvent::PointAtScreen))),
                || "point-screen".to_string(),
            ))
            .child(
                probe::named(
                    round_button("rail-menu", assets::RAIL, theme, tabs::BUTTON)
                        .selected(self.rail_menu)
                        .tooltip(widgets::tip(
                            "Agent rail",
                            Some("The strip at the edge of the screen that tells how the agents are"),
                            None,
                            theme,
                        ))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_rail_menu(cx))),
                    || "rail-menu".to_string(),
                ),
            )
            .child(probe::named(
                round_button("settings", assets::SETTINGS, theme, tabs::BUTTON)
                    .tooltip(widgets::tip(
                        "Settings",
                        Some("Shortcuts, agents, computers, the look; a click on it again puts it away"),
                        Some("\u{2318},".to_string()),
                        theme,
                    ))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WorkspaceEvent::Settings))),
                || "settings".to_string(),
            ))
    }

    /// The project a tab is in: that of the pane in front of it, or else of
    /// any pane it has.
    pub(super) fn tab_project(&self, tab: &Tab) -> Option<&Found> {
        let of = |id: &PaneId| self.panes.get(id).and_then(|pane| pane.project.as_ref());
        of(&tab.focused).or_else(|| tab.root.leaves().iter().find_map(of))
    }

    /// The folder of the project a tab is grouped under: the one it was pinned to, or else the one it is in.
    pub(super) fn tab_group<'a>(&'a self, tab: &'a Tab) -> Option<&'a Path> {
        tabs::group_of(tab.pinned.as_deref(), self.tab_project(tab).map(|found| found.root.as_path()))
    }

    /// The folder of the project the tab at `ix` is grouped under, when it is in one.
    pub(super) fn tab_root_at(&self, ix: usize) -> Option<PathBuf> {
        let tab = self.tabs.get(ix)?;
        self.tab_group(tab).map(Path::to_path_buf)
    }

    /// Whether the tab at `ix` is folded away: its project is folded, and it is not the one in front.
    pub(super) fn tab_folded(&self, ix: usize) -> bool {
        ix != self.active && self.tab_root_at(ix).is_some_and(|root| self.folded.contains(&root))
    }

    /// What the strip shows: each tab, or one chip for the tabs of a folded project that stand together.
    pub(super) fn strip_items(&self) -> Vec<tabs::Item> {
        let roots: Vec<Option<&Path>> =
            self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
        tabs::strip_items(&roots, self.active, |root| self.folded.contains(root))
    }

    /// Brings the chip of the tab at `ix` into view in the strip (the chip that stands for it, if it is folded).
    pub(super) fn scroll_to_tab(&self, ix: usize) {
        let slot = tabs::slot_of(&self.strip_items(), ix).unwrap_or(ix);
        self.tab_scroll.scroll_to_item(slot);
    }

    /// Folds the tabs of a project into one chip. The tab in front goes to another project's tab first,
    /// the next one on, or else the one before: the keyboard is never in a tab that is folded away.
    /// Whether it was done; when there is no tab of another project to stay at, it says so.
    fn fold_project(&mut self, root: &Path, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let of_it = |this: &Self, ix: usize| this.tab_root_at(ix).as_deref() == Some(root);
        if !(0..self.tabs.len()).any(|ix| of_it(self, ix)) {
            return false;
        }
        if self.tabs.iter().enumerate().all(|(ix, _)| of_it(self, ix)) {
            self.say_here("Nothing to fold it into: all the tabs are of this project".to_string(), true, cx);
            return false;
        }
        if of_it(self, self.active) {
            let after = (self.active + 1..self.tabs.len()).find(|ix| !of_it(self, *ix));
            let before = (0..self.active).rev().find(|ix| !of_it(self, *ix));
            if let Some(ix) = after.or(before) {
                self.select_tab_at(ix, window, cx);
            }
        }
        self.folded.insert(root.to_path_buf());
        self.touch(cx);
        cx.notify();
        true
    }

    /// Puts the tabs of a folded project back in the strip.
    fn unfold_project(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.folded.remove(root) {
            self.touch(cx);
            cx.notify();
        }
    }

    /// Folds the project of the tab in front.
    pub(super) fn fold_front_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.tab_root_at(self.active) {
            Some(root) => {
                self.fold_project(&root, window, cx);
            }
            None => self.say_here("This tab is not in a project: there is nothing to fold it with".to_string(), true, cx),
        }
    }

    /// Every project's tabs back in the strip.
    pub(super) fn unfold_all(&mut self, cx: &mut Context<Self>) {
        if !self.folded.is_empty() {
            self.folded.clear();
            self.touch(cx);
            cx.notify();
        }
    }

    /// The room the tabs have, as the last frame found it: what the strip is, and
    /// the free space after it.
    pub(super) fn strip_room(&self) -> f32 {
        f32::from(self.tab_scroll.bounds().size.width) + self.spare.get()
    }

    /// The colour (an index into `mark::TINTS`) of the project each tab is in.
    /// There is none while one project or none is open: a colour that tells
    /// nothing is left out.
    pub(super) fn tab_tints(&self) -> Vec<Option<usize>> {
        let roots: Vec<Option<&Path>> =
            self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
        let mut distinct: Vec<&Path> = roots.iter().flatten().copied().collect();
        distinct.sort();
        distinct.dedup();
        if distinct.len() < 2 {
            return vec![None; roots.len()];
        }
        let tints = tabs::project_tints(&distinct);
        roots.iter().map(|root| root.and_then(|root| tints.get(root).copied())).collect()
    }

    /// The project that the pane in front is in, when it is in one.
    pub(super) fn bar_project(&self) -> Option<Found> {
        self.tabs
            .get(self.active)
            .and_then(|tab| self.panes.get(&tab.focused))
            .and_then(|pane| pane.project.clone())
    }

    /// The project the pane in front is in, in the bar: its name and its branch.
    /// A click on it lists the projects (what ⌘O does), so that the way to
    /// another project is on the screen, and not only under a key.
    fn render_project_chip(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let found = self.bar_project();
        let known = found.is_some();
        // The colour the project has among the tabs, when they show colours.
        let tint: Option<Hsla> = self
            .tab_tints()
            .get(self.active)
            .copied()
            .flatten()
            .map(|ix| gpui_kit::rgb(mark::TINTS[ix].1).into());
        let (name, branch) = match found {
            Some(found) => (projects::name_of(&found.root), found.branch),
            None => ("Projects".to_string(), None),
        };
        probe::named(
            div()
                .id("projects-chip")
                .h(px(tabs::HEIGHT))
                .pl(px(9.0))
                .pr(px(10.0))
                .max_w(px(240.0))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(6.0))
                .rounded(px(widgets::RADIUS))
                .cursor_pointer()
                .hover(|style| style.bg(theme.pill_hover))
                .active(|style| style.bg(theme.pill_active))
                .tooltip(widgets::tip(
                    "Projects",
                    Some("Go to another project, or open one in a new tab"),
                    Some("\u{2318}O".to_string()),
                    theme,
                ))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_projects(window, cx)))
                .child(glyph(assets::FOLDER, 13.0, tint.unwrap_or(if known { theme.text_dim } else { theme.text_faint })))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.5))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(if known { theme.text } else { theme.text_dim })
                        .child(SharedString::from(name)),
                )
                .when_some(branch, |this, branch| {
                    this.child(
                        div()
                            .min_w_0()
                            .max_w(px(110.0))
                            .truncate()
                            .text_size(px(11.0))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(branch)),
                    )
                }),
            || "projects-chip".to_string(),
        )
    }
}
