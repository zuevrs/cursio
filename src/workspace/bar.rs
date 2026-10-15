use super::overview::Alerts;
use super::*;

impl Workspace {
    /// The picture of a tab that was closed a moment ago, narrowing and fading where its chip was; the tabs after it come to
    /// the gap as it goes. It is a picture and nothing else: it takes no click.
    pub(super) fn chip_leaving(&self, ghost: &tab_ops::Leaving) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (width, serial, row) = (ghost.width, ghost.serial, &ghost.row);
        // The chip is its full size inside a box that narrows: a border or a padding would keep the box from reaching nothing.
        let inside = div()
            .w(px(width))
            .h(px(tabs::HEIGHT))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .pl(px(controls::XS))
            .rounded(px(controls::RADIUS))
            .border_1()
            .border_color(if row.front { theme.pill_active_border } else { gpui_kit::transparent_black() })
            .when(row.front, |this| this.bg(controls::active_fill(&theme)))
            .child(self.side_face_small(row))
            .when(!row.pinned, |this| {
                this.child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_size(px(12.5))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(if row.front { theme.text } else { theme.text_dim })
                        .child(SharedString::from(row.title.clone())),
                )
            });
        let outside = div().h(px(tabs::HEIGHT)).w(px(width)).flex_none().overflow_hidden().child(inside);
        widgets::eased(true, outside, ("tab-leaves", serial), tabs::CLOSING, move |outside: gpui_kit::Div, done| {
            let (left, clear) = tabs::closing_look(done);
            // The gap before the next chip goes with it, so that nothing jumps when the picture is taken away.
            outside.w(px(width * left)).mr(px(-tabs::GAP * (1.0 - left))).opacity(clear)
        })
    }

    /// One chip for the tabs of a project that is folded: its name, how many tabs it stands
    /// for, and how many of their panes ask something of the user. A click puts the tabs back.
    fn folded_chip(
        &self,
        root: &Path,
        members: &[usize],
        _tint: Option<usize>,
        cell: Option<f32>,
        cx: &Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let colour = theme.text_dim;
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
        // What the agents in the tabs do, that the chip would otherwise hide: one at work, one that stopped with an error.
        let (mut working, mut failed) = (0, 0);
        for pane in members.iter().filter_map(|ix| self.tabs.get(*ix)).flat_map(|tab| tab.root.leaves()) {
            let state = self.panes.get(&pane).and_then(|pane| pane.terminal.read(cx).status.as_ref().map(|status| status.state));
            match state {
                Some(AgentState::Working) => working += 1,
                Some(AgentState::Error) => failed += 1,
                _ => {}
            }
        }
        let names: Vec<String> = members.iter().map(|ix| self.tab_label(*ix, cx).0).collect();
        let tip = tabs::fold_tip(&names, asking, working, failed);
        let root = root.to_path_buf();
        let join = root.clone();
        let chip = div()
            .id(("tab-folded", id))
            .h(px(tabs::HEIGHT))
            .pl(px(controls::SM))
            .pr(px(controls::SM))
            .max_w(px(220.0))
            .flex()
            .items_center()
            .gap(px(controls::XS))
            .rounded(px(controls::RADIUS))
            .cursor_pointer()
            .border_1()
            .border_color(if asking > 0 { theme.waiting.opacity(0.6) } else { theme.card_border })
            .bg(theme.chip)
            .hover(|style| style.bg(theme.pill_hover))
            .active(|style| style.bg(theme.pill_active))
            .when_some(cell, |this, cell| this.w(px(cell)).min_w(px(cell)).max_w(px(cell)))
            .flex_none()
            .tooltip(widgets::tip_with(format!("Unfold {named}"), tip, theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.unfold_project(&root, cx);
            }))
            // A tab carried here joins the project, pinned to it.
            .drag_over::<DraggedTab>(move |style, _, _, _| style.bg(theme.pill_hover).border_color(theme.accent))
            .on_drop(cx.listener(move |this, carried: &DraggedTab, _, cx| {
                cx.stop_propagation();
                this.drop_tab_on_project(carried.id, &join, cx);
            }))
            .child(glyph(assets::FOLDER, controls::ICON_SMALL, colour))
            .child(
                div()
                    .min_w_0()
                    .flex_shrink(1.0)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.0))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.text)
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
                    .bg(theme.pill_hover)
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
            // An error is told by a red dot and work by a breathing one: both are in the tabs that the chip hides.
            .when(failed > 0 || working > 0, |this| {
                let dot = div().size(px(6.0)).flex_none().rounded_full().bg(if failed > 0 { theme.danger } else { theme.accent });
                this.child(if failed > 0 { dot.into_any_element() } else { widgets::breathing(dot, ("tab-folded-busy", id)) })
            })
            .child(glyph(assets::CHEVRON_RIGHT, controls::ICON_SMALL, colour.opacity(0.8)));
        probe::named(chip, move || format!("tab-folded-{first}")).into_any_element()
    }

    /// The button that opens the sessions of the project, at the left of the panes. With the tabs along the top it is the
    /// first thing in the bar; with the tabs in the sidebar it is in the sidebar's first row, level with the eye, where a
    /// window puts the button for its sidebar (the bar has it only while a panel has taken the sidebar's room).
    pub(super) fn sessions_toggle(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        probe::named(
            controls::icon_button("sessions", assets::PANEL_LEFT, self.theme)
                .selected(self.files.sessions.open)
                .tooltip(widgets::tip(
                    "Sessions",
                    Some("The agents of the project, running and earlier, at the left of the panes"),
                    None,
                    self.theme,
                ))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_sessions(window, cx))),
            || "sessions".to_string(),
        )
    }

    /// The bar over the panes, from `left` (where the sidebar ends: nothing without one) to the right edge of the window.
    pub(super) fn render_bar(&self, left: f32, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        // With the tabs in the sidebar the strip is not drawn. A sidebar that is on screen has the button of the sessions in
        // its first row, and the bar names the tab in front only when its list does not (the eye lists what is going on,
        // and a shell is not that): what the bar keeps is the project, the files, the search and the settings.
        let vertical = self.vertical();
        let top = crate::sidebar::top(vertical, left > 0.0, self.front_is_listed(cx));
        let front = top.front_in_bar.then(|| self.render_front_tab(left == 0.0, cx));

        let host = machines::chips(&self.machines, theme, cx);
        let sessions_toggle = self.sessions_toggle(cx);
        let agents = self.agents(cx);
        // The tabs of one project share a colour. And when there are more of
        // them than the strip shows, they are of one width, so that it shows
        // whole tabs, and not a piece of one at its edge.
        let tints = self.tab_tints();
        let room = self.strip_room();
        // What the strip has: the tabs, and a chip for each project whose tabs are folded.
        let items = self.strip_items();
        // The pinned tabs are small and stand before the strip that moves: its room is for the others.
        let pinned_items = items.iter().filter(|item| matches!(item, tabs::Item::Tab(ix) if self.tabs[*ix].pinned)).count();
        // A tab that was just closed still has its room while it narrows: the others keep their width until it is gone, and
        // the row does not run over for that moment.
        let going = self.leaving.iter().filter(|ghost| !ghost.row.pinned && tabs::is_closing(ghost.since.elapsed())).count();
        let cell = tabs::cell_width(room, items.len() - pinned_items + going);
        // The first tab of each run of a project says which it is, if all of them
        // fit with that said: with more tabs than room, their colour is all they have.
        let labels: Vec<Option<(String, f32)>> = {
            // By what the strip has: a chip that stands for folded tabs has its project's name in it.
            let roots: Vec<Option<&Path>> = items
                .iter()
                .map(|item| match item {
                    // A pinned tab says nothing of its project but by its colour.
                    tabs::Item::Tab(ix) => {
                        self.tabs.get(*ix).filter(|tab| !tab.pinned).and_then(|tab| self.tab_group(tab))
                    }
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
            // The tab that is going still takes its room, so the names of the projects come back when it is gone, not before.
            let loose = items.len() - pinned_items + going;
            let needed = loose as f32 * tabs::MIN_WIDTH
                + loose.saturating_sub(1) as f32 * tabs::GAP
                + said.iter().flatten().map(|(_, width)| *width).sum::<f32>()
                + items.iter().filter(|item| matches!(item, tabs::Item::Folded { .. })).count() as f32 * 40.0;
            if cell.is_none() && room >= needed { said } else { vec![None; self.tabs.len()] }
        };

        let built: Vec<gpui_kit::AnyElement> = items.iter().map(|item| {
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
            // A pinned tab is small: its disc and a pin, with its name in the tooltip. Renamed, it is as wide as a name needs.
            let compact = tab.pinned && !renaming;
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
                                let is_agent = badge.tint.rgb != SHELL_GREY;
                                let brand: Hsla = gpui_kit::rgb(badge.tint.rgb).into();
                                let disc_el = widgets::disc(DISC, badge.tint, badge.face, ring, theme)
                                    .rounded(px(4.5))
                                    .when(is_agent && !badge.tint.chosen, |d| {
                                        let base = widgets::quiet_tile(theme);
                                        d.bg(crate::theme::mix(base, brand, 0.22))
                                            .when(ring.is_none(), |d| d.border_1().border_color(brand.opacity(0.42)))
                                    })
                                    .when(n + 1 < shown, |disc| disc.shadow(deck_shadow(theme)));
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
                                                this.open_mark_menu(pane, crate::scale::design(f32::from(event.position.x)), window, cx);
                                            }),
                                        )
                                        .child(disc_el),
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
                .pl(px(if discs { controls::XS } else { controls::SM }))
                .pr(px(controls::XS))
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
                .when_some(cell.filter(|_| !renaming && !tab.pinned), |this, cell| {
                    this.w(px(cell)).min_w(px(cell)).max_w(px(cell)).flex_none()
                })
                .when(compact, |this| {
                    this.w(px(tabs::PINNED_WIDTH)).min_w(px(tabs::PINNED_WIDTH)).max_w(px(tabs::PINNED_WIDTH)).flex_none().justify_center()
                })
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .rounded(px(controls::RADIUS))
                .cursor_pointer()
                .border_1()
                .border_color(gpui_kit::transparent_black())
                .when(active, |this| {
                    this.bg(controls::active_fill(&theme))
                        .border_color(theme.accent.opacity(0.38))
                        .shadow(soft_shadow(gpui_kit::black().opacity(0.18), 6.0))
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left(px(8.0))
                                .right(px(8.0))
                                .h(px(1.5))
                                .rounded_full()
                                .bg(theme.accent.opacity(0.85)),
                        )
                });
            // What is pointed at is lit, and fades where motion is wanted: the one fill of the frame.
            let chip = controls::lit(chip, ElementId::from(("tab", tab.id)), active, controls::RADIUS, &theme, window, cx);
            // What the tab says of itself is on a card that comes when the chip is rested on, and stays for a link to be clicked.
            let card = (!renaming).then(|| self.facts_card(ix, self.tab_label(ix, cx).0, folder.clone(), cx)).flatten();
            // A compact chip has no name to read: it says it when it is rested on, unless it has a card that says more.
            let says = compact.then(|| widgets::tip_with(name.clone(), folder.clone().unwrap_or_else(|| "Pinned tab".to_string()), theme));
            let chip = chip
                .when_some(says.filter(|_| card.is_none()), |this, tip| this.tooltip(tip))
                .when_some(card, |this, card| this.hoverable_tooltip(card))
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
                        style.bg(controls::hover_fill(&theme)).border_color(theme.accent)
                    }
                })
                .on_drop(cx.listener(move |this, carried: &DraggedTab, _, cx| {
                    cx.stop_propagation();
                    this.drop_tab_on(carried.id, ix, cx);
                }))
                // A pane carried here goes into this tab, beside the one that has the keyboard there.
                .drag_over::<DraggedPane>(move |style, _, _, _| style.bg(controls::hover_fill(&theme)).border_color(theme.accent))
                .on_drop(cx.listener(move |this, carried: &DraggedPane, window, cx| {
                    cx.stop_propagation();
                    this.drop_pane_on_tab(carried.id, ix, window, cx);
                }))
                .when(layout::keep_zoom(tab.zoomed, &tab.root).is_some(), |this| this.child(self.zoom_dot(ix)))
                // A right click opens the menu of the tab (the disc in it still marks its pane at once).
                .when(!renaming, |this| {
                    let id = tab.id;
                    this.on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.open_tab_menu(id, event.position, window, cx);
                        }),
                    )
                })
                .when_some(labels[ix].clone().zip(tints.get(ix).copied().flatten()), |this, ((label, _), _)| {
                    let colour = theme.text_dim;
                    let root = self.tab_root_at(ix);
                    let named = projects::name_of(root.as_deref().unwrap_or(Path::new("")));
                    // The name of the project, which is also what folds its tabs into one chip.
                    this.child(probe::named(
                        widgets::pill(
                            ("tab-fold", tab.id),
                            16.0,
                            widgets::Colours {
                                fill: theme.chip,
                                text: colour,
                                hover: theme.pill_hover,
                                press: theme.pill_active,
                            },
                        )
                            .pl(px(7.0))
                            .pr(px(5.0))
                            .text_size(px(11.0))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .tooltip(widgets::tip_of(format!("Fold {named}"), Some("Its tabs become one chip: click that to unfold"), theme))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                if let Some(root) = root.as_deref() {
                                    this.fold_project(root, window, cx);
                                }
                            }))
                            .child(SharedString::from(label))
                            .child(glyph(assets::CHEVRON_DOWN, controls::ICON_SMALL, colour.opacity(0.75))),
                        move || format!("tab-fold-{ix}"),
                    ))
                })
                .when_some(stack, |this, stack| this.child(stack))
                // A tab that was kept with a project says so, and a click on it lets it go.
                .when_some(tab.kept_with.as_deref().map(projects::name_of).filter(|_| !compact), |this, kept_with| {
                    let colour = theme.text_dim;
                    let id = tab.id;
                    this.child(probe::named(
                        widgets::pill(
                            ("tab-keep", id),
                            16.0,
                            widgets::Colours {
                                fill: gpui_kit::transparent_black(),
                                text: colour,
                                hover: theme.pill_hover,
                                press: theme.pill_active,
                            },
                        )
                            .size(px(16.0))
                            .justify_center()
                            .tooltip(widgets::tip_of(
                                format!("Kept with {kept_with}"),
                                Some("It stays among that project's tabs. A click lets it go"),
                                theme,
                            ))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                this.set_kept_with(id, None, cx);
                            }))
                            .child(glyph(assets::FOLDER, controls::ICON_SMALL, colour)),
                        move || format!("tab-keep-{ix}"),
                    ))
                })
                // A pinned tab says so after its disc.
                .when(tab.pinned, |this| {
                    this.child(probe::named(
                        div().flex_none().flex().items_center().child(glyph(assets::PIN, controls::ICON_SMALL, theme.text_faint)),
                        move || format!("tab-pin-{ix}"),
                    ))
                })
                .when(!compact, |this| this.child(match field {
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
                }))
                .when(asking > 1 && !renaming && !compact, |this| {
                    this.child(
                        div()
                            .flex_none()
                            .h(px(controls::LG))
                            .min_w(px(controls::LG))
                            .px(px(controls::XS))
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
                // The close shows on the tab that is picked and on the one that is pointed at; a pinned tab has none.
                .when(!renaming && !tab.pinned, |this| this.child(
                    controls::small_button(("tab-close", tab.id), assets::CLOSE, theme)
                        .opacity(if active { 0.7 } else { 0.0 })
                        .group_hover(group, |style| style.opacity(1.0))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.request_close_tab(ix, window, cx);
                        })),
                ));
            let chip = probe::named(chip, move || format!("tab-{ix}"));
            let chip = probe::named(chip, move || format!("drop-tab-{ix}"));
            if widgets::moves() && self.arrived == Some(tab.id) {
                chip.with_animation(("tab-arrives", tab.id), Animation::new(widgets::FADE), |chip, done| {
                    chip.opacity(widgets::settle(done))
                })
                .into_any_element()
            } else {
                chip.into_any_element()
            }
        }).collect();

        // The pinned tabs stand in a row of their own before the strip, which is the one that moves. A picture of a tab that
        // was just closed goes where its chip was: before the chip of the tab that came after it, or at the end of the row it
        // was in; one whose place is gone from the strip (folded away) is not drawn.
        let first_of = |item: &tabs::Item| -> (u64, bool) {
            match item {
                tabs::Item::Tab(ix) => (self.tabs[*ix].id, self.tabs[*ix].pinned),
                tabs::Item::Folded { tabs: members, .. } => (self.tabs[members[0]].id, false),
            }
        };
        let mut pinned_row: Vec<gpui_kit::AnyElement> = Vec::new();
        let mut strip_row: Vec<gpui_kit::AnyElement> = Vec::new();
        let mut strip_items_vec: Vec<tabs::Item> = Vec::new();
        let mut placed = vec![false; self.leaving.len()];
        for (item, chip) in items.iter().zip(built) {
            let (first, pinned) = first_of(item);
            let row = if pinned { &mut pinned_row } else { &mut strip_row };
            for (at, ghost) in self.leaving.iter().enumerate() {
                if !placed[at] && ghost.next == Some(first) && ghost.row.pinned == pinned {
                    placed[at] = true;
                    row.push(self.chip_leaving(ghost));
                }
            }
            if !pinned {
                strip_items_vec.push(item.clone());
            }
            row.push(chip);
        }
        // When a tab in the strip is kept with a project and the strip is too narrow to show them all, the unpinned tabs
        // fold away into the overflow chip first (last first) so the kept tab stays in view.
        let mut folded_out = false;
        if self.leaving.is_empty()
            && strip_items_vec
                .iter()
                .any(|item| matches!(item, tabs::Item::Tab(ix) if self.tabs[*ix].kept_with.is_some()))
        {
            let pins: Vec<bool> = strip_items_vec
                .iter()
                .map(|item| matches!(item, tabs::Item::Tab(ix) if self.tabs[*ix].kept_with.is_some()))
                .collect();
            let front = strip_items_vec
                .iter()
                .position(|item| match item {
                    tabs::Item::Tab(ix) => *ix == self.active,
                    tabs::Item::Folded { tabs: members, .. } => members.contains(&self.active),
                })
                .unwrap_or(0);
            let shown = tabs::shown_in_strip(&pins, front, room, 1.0);
            if shown.len() < strip_row.len() {
                folded_out = true;
                strip_row = strip_row
                    .into_iter()
                    .enumerate()
                    .filter_map(|(at, chip)| shown.contains(&at).then_some(chip))
                    .collect();
            }
        }
        for (at, ghost) in self.leaving.iter().enumerate() {
            if !placed[at] && (ghost.next.is_none() || ghost.row.pinned) {
                let row = if ghost.row.pinned { &mut pinned_row } else { &mut strip_row };
                row.push(self.chip_leaving(ghost));
            }
        }
        let (has_pins, has_rest) = (!pinned_row.is_empty(), !strip_row.is_empty());

        // More tabs than the strip shows: a way to all of them, by name.
        let hidden = folded_out || self.tab_scroll.max_offset().x > px(2.0);
        let count = self.tabs.len();
        // The strip is always the compact row. A gallery of live thumbnails used to open here behind an eye button, and nobody could
        // tell what the eye was for; the thumbnail of every tab is "Show All Tabs" (⇧⌘\), which makes them only while it is open.
        let strip_expanded = false;
        let bar_height = strip_bar_height(strip_expanded);
        let gallery_cards: Vec<gpui_kit::AnyElement> = if strip_expanded {
            self.strip_thumbnail_cards(cx)
                .into_iter()
                .map(|card| self.render_strip_thumb_card(card, cx))
                .collect()
        } else {
            Vec::new()
        };
        let alerts = self.board_alerts(&agents, cx);

        div()
            .absolute()
            .top_0()
            .left(px(left))
            .right_0()
            .h(px(bar_height))
            .pl(px(if left > 0.0 { controls::LG } else { BAR_LEFT }))
            .pr(px(INSET))
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .when(strip_expanded, |this| {
                this.bg(theme.bar).border_b_1().border_color(theme.card_border)
            })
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
            .when(!top.sessions_in_sidebar, |this| this.child(sessions_toggle))
            .when(!vertical, |this| {
                this.child(host)
                    .child(controls::separator(&theme))
                    .when(!strip_expanded, |this| {
                        this.children(has_pins.then(|| {
                            div().flex_none().flex().items_center().gap(px(tabs::GAP)).children(pinned_row)
                        }))
                        .when(has_pins && has_rest, |this| this.child(controls::separator(&theme)))
                    })
                    .child(
                        div()
                            .id("tab-strip")
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(if strip_expanded { 8.0 } else { 4.0 }))
                            .overflow_x_scroll()
                            .track_scroll(&self.tab_scroll)
                            .children(if strip_expanded { gallery_cards } else { strip_row }),
                    )
            })
            .children(front)
            // With nothing named here the free part of the bar is a place to take the window by, as the strip's free end is.
            .when(vertical && !top.front_in_bar, |this| {
                this.child(div().flex_1().h_full().on_mouse_down(MouseButton::Left, drag_window))
            })
            .when(hidden && !vertical && !strip_expanded, |this| {
                this.child(probe::named(
                    controls::chip("tabs-all", count.to_string(), theme)
                        .chevron()
                        .tooltip(widgets::tip("All tabs", Some("Go to a tab by its name"), None, theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_tabs(window, cx))),
                    || "tabs-all".to_string(),
                ))
            })
            .when(!vertical, |this| {
                this.child(probe::named(
                    controls::icon_button("new-tab", assets::PLUS, theme)
                        .tooltip(widgets::tip("New tab", Some("Right click: the tabs closed lately"), Some("\u{2318}T".to_string()), theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            let cwd = this.current_directory(cx);
                            this.open_tab(cwd, None, window, cx);
                        }))
                        // The way back for a tab that was closed, with the mouse: the list of them, to pick one from.
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(|this, event: &MouseDownEvent, window, cx| {
                                cx.stop_propagation();
                                this.open_closed_menu(event.position, window, cx);
                            }),
                        )
                        // Dropped past the last tab, a tab goes to the end.
                        .drag_over::<DraggedTab>(move |style, _, _, _| {
                            style.bg(controls::hover_fill(&theme))
                        })
                        .on_drop(cx.listener(|this, carried: &DraggedTab, _, cx| {
                            let last = this.tabs.len().saturating_sub(1);
                            this.move_tab(carried.id, last, cx);
                        }))
                        // A pane carried here has a tab of its own.
                        .drag_over::<DraggedPane>(move |style, _, _, _| style.bg(controls::hover_fill(&theme)))
                        .on_drop(cx.listener(|this, carried: &DraggedPane, window, cx| {
                            this.break_pane_out(carried.id, window, cx);
                        })),
                    || "new-tab".to_string(),
                ))
                .child({
                    let spare = self.spare.clone();
                    probe::named(
                        div()
                            .flex_1()
                            .h_full()
                            .on_mouse_down(MouseButton::Left, drag_window)
                            // A pane carried to the free space of the strip has a tab of its own, as on the plus.
                            .drag_over::<DraggedPane>(move |style, _, _, _| style.bg(controls::hover_fill(&theme)))
                            .on_drop(cx.listener(|this, carried: &DraggedPane, window, cx| {
                                this.break_pane_out(carried.id, window, cx);
                            }))
                            // Takes no room: it is how wide the free space is.
                            .child(
                                canvas(move |bounds, _, _| spare.set(f32::from(bounds.size.width)), |_, _, _, _| {})
                                    .absolute()
                                    .size_full(),
                            ),
                        || "strip-free".to_string(),
                    )
                })
            })
            // With the sessions beside the panes, the project is told there, at the head of their panel.
            .when(!self.dock_drawn(files_panel::Side::Left, window), |this| this.child(self.render_project_chip(cx)))
            // The buttons are one cluster, all of a size and of a fill: the cockpit first (the board of the agents, a new task,
            // the browser), a hairline, then the panels, the commands and the settings.
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(controls::XS))
                    .child(self.cockpit_strip(alerts, cx))
                    .child(controls::separator(&theme))
                    .child(probe::named(
                        controls::icon_button("files", assets::PANEL_RIGHT, theme)
                            .selected(self.files.open)
                            .tooltip(widgets::tip(
                                "Files and changes",
                                Some("The files of the project and what changed in them, at the right of the panes"),
                                Some("\u{2318}B".to_string()),
                                theme,
                            ))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_files(window, cx))),
                        || "files".to_string(),
                    ))
                    .child(probe::named(
                        controls::icon_button("palette", assets::COMMAND, theme)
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
                        controls::icon_button("point-screen", assets::SCAN, theme)
                            // On another computer the picture could not be read there.
                            .disabled(self.machine.is_some())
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
                    .child(probe::named(
                        controls::icon_button("settings", assets::SETTINGS, theme)
                            .tooltip(widgets::tip(
                                "Settings",
                                Some("Shortcuts, agents, computers, the look; a click on it again puts it away"),
                                Some("\u{2318},".to_string()),
                                theme,
                            ))
                            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WorkspaceEvent::Settings))),
                        || "settings".to_string(),
                    )),
            )
    }

    /// The cockpit at the right of the bar: the Board of what the agents are doing, with a number on it when something waits for the
    /// person; a new task (a worktree of its own, and an agent started in it); the browser; the checkpoints of the project in front;
    /// and the schedules, with a number on them when their runs have news.
    fn cockpit_strip(&self, alerts: Alerts, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let remote = self.machine.is_some();
        let board = probe::named(
            controls::icon_button("bar-board", BOARD_ICON, theme)
                .selected(self.board_is_open())
                .tooltip(widgets::tip_with("Board".to_string(), board_hint(alerts), theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_board(window, cx))),
            || "bar-board".to_string(),
        );
        // The number sits over the corner of the button: it is drawn after it, in the box that holds both.
        let badge = alerts
            .badge()
            .map(|text| corner_badge(text, if alerts.urgent() { theme.waiting } else { theme.warn }, "bar-board-badge"));
        let checkpoints = probe::named(
            controls::icon_button("bar-checkpoints", CHECKPOINTS_ICON, theme)
                // The checkpoints are read from the folders of this Mac: the click says why when the tab is on another computer.
                .disabled(remote)
                .selected(self.checkpoints_open.is_some())
                .tooltip(widgets::tip_with("Checkpoints".to_string(), checkpoints_hint(self.config.checkpoints, remote), theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_checkpoints(window, cx))),
            || "bar-checkpoints".to_string(),
        );
        let news = self.run_news();
        let schedules = probe::named(
            controls::icon_button("bar-schedules", SCHEDULES_ICON, theme)
                .selected(self.schedules_open.is_some())
                .tooltip(widgets::tip_with("Schedules".to_string(), schedules_view::bar_words(self.config.schedules.list.len(), news), theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_schedules(window, cx))),
            || "bar-schedules".to_string(),
        );
        let news_badge = (!news.is_empty()).then(|| corner_badge(news.len().to_string(), schedules_view::news_fill(theme, news), "bar-schedules-badge"));
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::XS))
            .child(div().relative().flex_none().child(board).children(badge))
            .child(probe::named(
                controls::icon_button("bar-new-task", NEW_TASK_ICON, theme)
                    // The click says why when it is on another computer: a task is made on this Mac.
                    .disabled(remote)
                    .tooltip(widgets::tip(
                        "New task",
                        Some(if remote {
                            "A task is made on this Mac, from a tab of this Mac"
                        } else {
                            "An agent on what you want done, in a copy of the project of its own"
                        }),
                        None,
                        theme,
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_new_task(window, cx))),
                || "bar-new-task".to_string(),
            ))
            .child(probe::named(
                controls::icon_button("bar-browser", assets::GLOBE, theme)
                    .selected(self.browser.window_open)
                    .tooltip(widgets::tip("Browser", Some("Open the browser as a full pane card"), None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_browser_window(window, cx))),
                || "bar-browser".to_string(),
            ))
            .child(checkpoints)
            .child(div().relative().flex_none().child(schedules).children(news_badge))
    }

    /// The project a tab is in: that of the pane in front of it, or else of
    /// any pane it has.
    pub(super) fn tab_project(&self, tab: &Tab) -> Option<&Found> {
        let of = |id: &PaneId| self.panes.get(id).and_then(|pane| pane.project.as_ref());
        of(&tab.focused).or_else(|| tab.root.leaves().iter().find_map(of))
    }

    /// The folder of the project a tab is grouped under: the one it was kept with, or else the one it is in.
    pub(super) fn tab_group<'a>(&'a self, tab: &'a Tab) -> Option<&'a Path> {
        tabs::group_of(tab.kept_with.as_deref(), self.tab_project(tab).map(|found| found.root.as_path()))
    }

    /// The folder of the project the tab at `ix` is grouped under, when it is in one.
    pub(super) fn tab_root_at(&self, ix: usize) -> Option<PathBuf> {
        let tab = self.tabs.get(ix)?;
        self.tab_group(tab).map(Path::to_path_buf)
    }

    /// Whether the tab at `ix` is folded away: its project is folded, and it is not the one in front.
    pub(super) fn tab_folded(&self, ix: usize) -> bool {
        ix != self.active
            && !self.tabs.get(ix).is_some_and(|tab| tab.pinned)
            && self.tab_root_at(ix).is_some_and(|root| self.folded.contains(&root))
    }

    /// What the strip shows: each tab, or one chip for the tabs of a folded project that stand together.
    pub(super) fn strip_items(&self) -> Vec<tabs::Item> {
        // A pinned tab is never folded into a chip: it is small already, and stands where it was pinned.
        let roots: Vec<Option<&Path>> =
            self.tabs.iter().map(|tab| if tab.pinned { None } else { self.tab_group(tab) }).collect();
        tabs::strip_items(&roots, self.active, |root| self.folded.contains(root))
    }

    /// Brings the chip of the tab at `ix` into view in the strip (the chip that stands for it, if it is folded).
    pub(super) fn scroll_to_tab(&self, ix: usize) {
        // The chips of the pinned tabs are in a row of their own, so the place in the strip is among the others.
        let pinned = self.tabs.iter().take_while(|tab| tab.pinned).count();
        let slot = tabs::slot_of(&self.strip_items(), ix).unwrap_or(ix);
        if let Some(slot) = slot.checked_sub(pinned) {
            self.tab_scroll.scroll_to_item(slot);
        }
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
        crate::scale::design(f32::from(self.tab_scroll.bounds().size.width) + self.spare.get())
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
        let (name, branch) = match found {
            Some(found) => (projects::name_of(&found.root), found.branch),
            None => ("Projects".to_string(), None),
        };
        probe::named(
            controls::chip("projects-chip", name, theme)
                .icon(assets::FOLDER)
                .bright(known)
                .max_w(px(240.0))
                .when_some(branch, |chip, branch| {
                    chip.child(
                        div()
                            .min_w_0()
                            .max_w(px(110.0))
                            .truncate()
                            .text_size(px(11.0))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(branch)),
                    )
                })
                .tooltip(widgets::tip(
                    "Projects",
                    Some("Go to another project, or open one in a new tab"),
                    Some("\u{2318}O".to_string()),
                    theme,
                ))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_projects(window, cx))),
            || "projects-chip".to_string(),
        )
    }

    /// Height of the top bar (`38pt` when compact or in vertical sidebar mode, `116pt` when the horizontal thumbnail strip is expanded).
    pub(super) fn bar_height(&self) -> f32 {
        bar::strip_bar_height(!self.vertical() && self.strip_expanded)
    }

    /// Whether the Rex-style horizontal thumbnail gallery strip is currently expanded.
    pub fn strip_expanded(&self) -> bool {
        self.strip_expanded
    }

    /// Toggles the Rex-style horizontal thumbnail gallery strip and returns the new state. Nothing calls it since the eye button
    /// went, and `render_bar` no longer draws the gallery: it stays with the gallery's code, for whoever brings that back.
    #[allow(dead_code)]
    pub fn toggle_strip_expanded(&mut self, cx: &mut Context<Self>) -> bool {
        self.strip_expanded = !self.strip_expanded;
        cx.notify();
        self.strip_expanded
    }

    /// Computes live 16:10 thumbnail cards for the horizontal tab strip ONLY while `strip_expanded` is true.
    /// When collapsed, returns an empty vector immediately so no thumbnail extraction runs.
    pub(super) fn strip_thumbnail_cards(&self, cx: &gpui_kit::App) -> Vec<StripThumbCard> {
        let expanded = self.strip_expanded();
        if !expanded {
            return Vec::new();
        }
        let agents = self.agents(cx);
        build_strip_thumbnail_cards(expanded, self.tabs.len(), self.active, |ix| {
            let tab = &self.tabs[ix];
            let leaves = tab.root.leaves();
            let arts = tab
                .root
                .layout_zoomed(
                    Rect::new(0.0, 0.0, STRIP_PREVIEW_WIDTH, STRIP_PREVIEW_HEIGHT),
                    1.0,
                    tab.zoomed,
                )
                .panes
                .into_iter()
                .filter_map(|(id, rect)| {
                    let pane = self.panes.get(&id)?;
                    Some(overview::art_from_terminal(
                        pane.terminal.read(cx),
                        pane.shows_chat(),
                        rect,
                        self.theme,
                    ))
                })
                .collect();
            let look = self
                .badges(&leaves, &agents)
                .into_iter()
                .map(|badge| badge.look)
                .min_by_key(|look| look.urgency())
                .unwrap_or(rail::Look::Idle);
            let title = self.tab_label(ix, cx).0;
            let branch = self
                .tab_facts(ix, cx)
                .branch
                .map(|b| b.name)
                .or_else(|| self.tab_project(tab).and_then(|p| p.branch.clone()));
            (title, branch, look, arts)
        })
    }

    /// Renders a single `168x96pt` live thumbnail card in the expanded horizontal gallery strip.
    fn render_strip_thumb_card(&self, card: StripThumbCard, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ix = card.index;
        let active = card.active;
        let dot_color = match card.look {
            rail::Look::Waiting => theme.waiting,
            rail::Look::Error => theme.danger,
            rail::Look::Working => theme.accent,
            rail::Look::Done => theme.done,
            rail::Look::Idle => theme.text_faint,
        };
        let preview = div()
            .w(px(STRIP_PREVIEW_WIDTH))
            .h(px(STRIP_PREVIEW_HEIGHT))
            .flex_none()
            .rounded(px(6.0))
            .overflow_hidden()
            .child(overview::hover_thumbnail(card.arts, theme));
        let footer = div()
            .h(px(20.0))
            .w_full()
            .px(px(4.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(5.0))
            .child(div().size(px(6.0)).flex_none().rounded_full().bg(dot_color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.0))
                    .font_weight(if active { gpui_kit::FontWeight::SEMIBOLD } else { gpui_kit::FontWeight::MEDIUM })
                    .text_color(if active { theme.text } else { theme.text_dim })
                    .child(SharedString::from(card.title)),
            )
            .when_some(card.branch, |row, branch| {
                row.child(
                    div()
                        .max_w(px(64.0))
                        .px(px(4.0))
                        .h(px(15.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(3.0))
                        .rounded(px(4.0))
                        .bg(theme.chip)
                        .text_size(px(9.5))
                        .text_color(theme.text_faint)
                        .child(glyph(assets::GIT_BRANCH, controls::ICON_SMALL, theme.text_faint))
                        .child(div().truncate().child(SharedString::from(branch))),
                )
            });

        probe::named(
            div()
                .id(("strip-thumb", ix))
                .w(px(card.width))
                .h(px(card.height))
                .p(px(3.0))
                .flex_none()
                .flex()
                .flex_col()
                .justify_between()
                .rounded(px(8.0))
                .border_1()
                .border_color(if active { theme.accent } else { theme.card_border })
                .bg(if active { controls::active_fill(&theme) } else { theme.card })
                .cursor_pointer()
                .hover(move |style| style.bg(controls::hover_fill(&theme)))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.select_tab_at(ix, window, cx);
                }))
                .child(preview)
                .child(footer),
            move || format!("strip-thumb-{}", ix + 1),
        )
        .into_any_element()
    }
}

/// The picture of the Board button: columns of cards in a frame (the kit embeds only its default set, which has no kanban glyph, so
/// it is drawn in `assets`). A new task has the branch, for a task is a branch of its own.
const BOARD_ICON: &str = assets::KANBAN;
const NEW_TASK_ICON: &str = assets::GIT_BRANCH;
/// The checkpoints are a clock going back, the schedules a day with a clock on it.
const CHECKPOINTS_ICON: &str = assets::HISTORY;
const SCHEDULES_ICON: &str = assets::CALENDAR_CLOCK;

/// What the Board button says when it is rested on: what waits for the person, or else what the Board is.
fn board_hint(alerts: Alerts) -> String {
    if alerts.total() == 0 { "Every tab as a card, by what its agent is doing".to_string() } else { alerts.words() }
}

/// What the checkpoints button says when it is rested on: what it opens, or why it cannot, or that checkpoints are off.
fn checkpoints_hint(keeps: bool, remote: bool) -> String {
    match (remote, keeps) {
        (true, _) => "Checkpoints are of the folders of this Mac, and this tab is on another computer".to_string(),
        (false, true) => "Each turn an agent took in this project, and its files: put them back".to_string(),
        (false, false) => "Off: with Keep checkpoints on in Settings, each turn an agent takes is saved here".to_string(),
    }
}

/// The number over the corner of a button of the bar, in the colour of what it counts. It is drawn after the button, in the box that
/// holds both.
fn corner_badge(text: String, fill: Hsla, name: &'static str) -> gpui_kit::AnyElement {
    probe::named(
        div()
            .absolute()
            .top(px(-3.0))
            .right(px(-3.0))
            .min_w(px(14.0))
            .h(px(14.0))
            .px(px(3.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(fill)
            .text_size(px(9.5))
            .line_height(px(14.0))
            .font_weight(gpui_kit::FontWeight::BOLD)
            .text_color(widgets::on_tint(fill))
            .child(SharedString::from(text)),
        || name.to_string(),
    )
    .into_any_element()
}

/// Height of the expanded Rex-style horizontal thumbnail gallery strip (`116pt`).
pub const STRIP_EXPANDED_HEIGHT: f32 = 116.0;
/// Width of each live thumbnail card in the expanded horizontal strip (`168pt`).
pub const STRIP_THUMB_WIDTH: f32 = 168.0;
/// Height of each live thumbnail card in the expanded horizontal strip (`96pt`).
pub const STRIP_THUMB_HEIGHT: f32 = 96.0;
/// Width of the 16:10 miniature preview inside a `168x96pt` strip card.
pub const STRIP_PREVIEW_WIDTH: f32 = 160.0;
/// Height of the 16:10 miniature preview inside a `168x96pt` strip card (`160x66pt` fits above the 20pt label row).
pub const STRIP_PREVIEW_HEIGHT: f32 = 66.0;

/// Maximum number of live thumbnail cards computed in the expanded horizontal tab strip per frame.
pub const MAX_STRIP_THUMB_CARDS: usize = 16;

/// Returns the height of the horizontal top bar (`38pt` when compact, `116pt` when expanded).
pub fn strip_bar_height(expanded: bool) -> f32 {
    if expanded { STRIP_EXPANDED_HEIGHT } else { BAR_HEIGHT }
}

/// Builds up to `MAX_STRIP_THUMB_CARDS` (`168x96pt`) live thumbnail cards around `active` for the horizontal tab strip
/// ONLY while `expanded` is true. When `expanded` is false, `build_one` is never invoked (`AGENTS.md`: when closed, nothing runs).
pub(super) fn build_strip_thumbnail_cards<F>(
    expanded: bool,
    count: usize,
    active: usize,
    mut build_one: F,
) -> Vec<StripThumbCard>
where
    F: FnMut(usize) -> (String, Option<String>, rail::Look, Vec<overview::Art>),
{
    if !expanded || count == 0 {
        return Vec::new();
    }
    let window = count.min(MAX_STRIP_THUMB_CARDS);
    let half = window / 2;
    let start = active.saturating_sub(half).min(count - window);
    let end = start + window;
    (start..end)
        .map(|ix| {
            let (title, branch, look, arts) = build_one(ix);
            StripThumbCard {
                index: ix,
                title,
                branch,
                look,
                active: ix == active,
                width: STRIP_THUMB_WIDTH,
                height: STRIP_THUMB_HEIGHT,
                arts,
            }
        })
        .collect()
}

/// Descriptor for a single live thumbnail card in the expanded horizontal tab strip.
pub(super) struct StripThumbCard {
    pub index: usize,
    pub title: String,
    pub branch: Option<String>,
    pub look: rail::Look,
    pub active: bool,
    pub width: f32,
    pub height: f32,
    pub arts: Vec<overview::Art>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::AssetSource;

    #[test]
    fn the_cockpit_buttons_have_their_pictures_in_the_kits_set() {
        let icons = [BOARD_ICON, NEW_TASK_ICON, CHECKPOINTS_ICON, SCHEDULES_ICON];
        for path in icons {
            let svg = crate::assets::Assets.load(path).unwrap().unwrap_or_else(|| panic!("{path} is not in the kit's set"));
            let svg = std::str::from_utf8(&svg).unwrap();
            assert!(svg.contains("stroke=\"currentColor\"") && svg.contains("viewBox=\"0 0 24 24\""), "{path}");
        }
        assert_eq!(BOARD_ICON, assets::KANBAN, "the Board has its own glyph, not the kit's four panels");
        let distinct: HashSet<&str> = icons.into_iter().collect();
        assert_eq!(distinct.len(), icons.len(), "no two of the buttons share a picture");
    }

    #[test]
    fn the_checkpoints_button_says_what_it_opens_or_why_it_cannot_or_that_checkpoints_are_off() {
        assert!(checkpoints_hint(true, false).starts_with("Each turn an agent took"));
        assert!(checkpoints_hint(false, false).starts_with("Off: with Keep checkpoints on in Settings"));
        // Another computer's folders are not read from here, whether or not they are kept there.
        for keeps in [true, false] {
            assert!(checkpoints_hint(keeps, true).contains("another computer"), "{keeps}");
        }
    }

    #[test]
    fn the_board_button_says_what_waits_for_the_person_or_else_what_the_board_is() {
        assert_eq!(board_hint(Alerts::default()), "Every tab as a card, by what its agent is doing");
        assert_eq!(board_hint(Alerts { asking: 2, review: 0 }), "2 tabs ask for you");
        assert_eq!(board_hint(Alerts { asking: 0, review: 3 }), "3 to review");
    }

    #[test]
    fn strip_bar_height_expands_from_38pt_compact_to_116pt_gallery_of_168x96_cards() {
        assert_eq!(strip_bar_height(false), 38.0);
        assert_eq!(strip_bar_height(true), 116.0);
        assert_eq!((STRIP_THUMB_WIDTH, STRIP_THUMB_HEIGHT), (168.0, 96.0));
    }

    #[test]
    fn strip_thumbnails_toggle_computes_live_thumbnails_only_when_expanded_and_bounds_window() {
        let mut expanded = false;
        let mut computed = 0usize;
        let collapsed_cards = build_strip_thumbnail_cards(expanded, 3, 1, |ix| {
            computed += 1;
            (format!("tab-{ix}"), Some("main".to_string()), rail::Look::Idle, Vec::new())
        });
        assert!(collapsed_cards.is_empty());
        assert_eq!(computed, 0, "when strip is collapsed, zero thumbnails may be computed");

        // Toggle strip-thumbnails-toggle state to expanded.
        expanded = true;
        assert_eq!(strip_bar_height(expanded), 116.0);

        let expanded_cards = build_strip_thumbnail_cards(expanded, 3, 1, |ix| {
            computed += 1;
            let look = if ix == 1 { rail::Look::Working } else { rail::Look::Idle };
            (
                format!("tab-{}", ix + 1),
                Some("par/r8b_rex_tabs_rail".to_string()),
                look,
                Vec::new(),
            )
        });
        assert_eq!(computed, 3);
        assert_eq!(expanded_cards.len(), 3);
        assert!(!expanded_cards[0].active);
        assert!(expanded_cards[1].active);
        assert_eq!(expanded_cards[1].look, rail::Look::Working);
        assert_eq!(expanded_cards[1].branch.as_deref(), Some("par/r8b_rex_tabs_rail"));
        assert_eq!((expanded_cards[1].width, expanded_cards[1].height), (168.0, 96.0));

        // With 40 tabs, at most MAX_STRIP_THUMB_CARDS around active are computed.
        computed = 0;
        let bounded = build_strip_thumbnail_cards(expanded, 40, 20, |ix| {
            computed += 1;
            (format!("tab-{ix}"), None, rail::Look::Idle, Vec::new())
        });
        assert_eq!(computed, MAX_STRIP_THUMB_CARDS);
        assert_eq!(bounded.len(), MAX_STRIP_THUMB_CARDS);
        assert!(bounded.iter().any(|card| card.index == 20 && card.active));

        // Collapsing again stops thumbnail computation immediately.
        expanded = false;
        computed = 0;
        let after_collapse = build_strip_thumbnail_cards(expanded, 3, 1, |_| {
            computed += 1;
            (String::new(), None, rail::Look::Idle, Vec::new())
        });
        assert!(after_collapse.is_empty());
        assert_eq!(computed, 0);
    }
}
