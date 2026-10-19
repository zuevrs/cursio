use super::overview::{Alerts, Door};
use super::*;
use crate::design::{self, Surface, Tone};

/// A name for each tab of the strip, and what follows it when something does (the folder of the tab, or where it is).
type Names = Vec<(String, Option<String>)>;

#[cfg(test)]
std::thread_local! {
    static STRIP_CHIPS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(super) fn strip_chips_built() -> usize {
    STRIP_CHIPS_BUILT.with(std::cell::Cell::get)
}

/// Whether the horizontal tab strip is built and drawn: not when the tabs are in the vertical sidebar, and not when a
/// full-screen sheet covers the bar.
pub(super) fn strip_is_drawn(vertical: bool, covered: bool) -> bool {
    !vertical && !covered
}

/// Whether the rows of the vertical sidebar are built and drawn: only when the sidebar is on screen and no full-screen
/// overview or sheet covers the area under the bar.
pub(super) fn sidebar_rows_drawn(vertical: bool, overview_open: bool, covered: bool) -> bool {
    vertical && !overview_open && !covered
}

impl Workspace {
    /// The picture of a tab that was closed a moment ago, narrowing to nothing where its chip was; the tabs after it come to
    /// the gap as it goes. It is a picture and nothing else: it takes no click.
    pub(super) fn chip_leaving(&self, ghost: &tab_ops::Leaving) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (width, serial, row) = (ghost.width, ghost.serial, &ghost.row);
        // The chip is its full size inside a box that narrows: a padding would keep the box from reaching nothing.
        let inside = div()
            .w(px(width))
            .h(px(tabs::HEIGHT))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .pl(px(10.0))
            .rounded(px(design::R_FULL))
            .when(row.front, |this| this.picked_pill(&theme))
            .child(self.side_face_small(row))
            .when(!row.pinned, |this| {
                this.child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_size(px(13.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(if row.front { theme.text } else { theme.text_dim })
                        .child(SharedString::from(row.title.clone())),
                )
            });
        let outside = div().h(px(tabs::HEIGHT)).w(px(width)).flex_none().overflow_hidden().child(inside);
        widgets::eased(true, outside, ("tab-leaves", serial), tabs::CLOSING, move |outside: gpui_kit::Div, done| {
            let (left, _) = tabs::closing_look(done);
            // The gap before the next chip goes with it, so that nothing jumps when the picture is taken away.
            outside.w(px(width * left)).mr(px(-tabs::GAP * (1.0 - left)))
        })
    }

    /// One chip for the tabs of a project that is folded: its name, how many tabs it stands for, and the one mark of how they
    /// stand (what asks of the user, what failed, what is at work). A click puts the tabs back.
    fn folded_chip(&self, root: &Path, members: &[usize], cell: Option<f32>, cx: &Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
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
        let status = mark::Status::most_pressing([
            (asking > 0).then_some(mark::Status::Needs),
            (failed > 0).then_some(mark::Status::Failed),
            (working > 0).then_some(mark::Status::Working),
        ]);
        let root = root.to_path_buf();
        let join = root.clone();
        let chip = div()
            .id(("tab-folded", id))
            .h(px(tabs::HEIGHT))
            .pl(px(controls::MD))
            .pr(px(controls::MD))
            .max_w(px(220.0))
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .rounded(px(design::R_FULL))
            .cursor_pointer()
            .hover_tone(&theme, Tone::Ground)
            .pressed_tone(&theme, Tone::Ground)
            .when_some(cell, |this, cell| this.w(px(cell)).min_w(px(cell)).max_w(px(cell)))
            .flex_none()
            .tooltip(widgets::tip_with(format!("Unfold {named}"), tip, theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.unfold_project(&root, cx);
            }))
            // A tab carried here joins the project, pinned to it.
            .drag_over::<DraggedTab>(move |style, _, _, _| style.bg(design::selected(&theme, Tone::Ground)))
            .on_drop(cx.listener(move |this, carried: &DraggedTab, _, cx| {
                cx.stop_propagation();
                this.drop_tab_on_project(carried.id, &join, cx);
            }))
            .child(glyph(assets::FOLDER, controls::ICON, theme.text_dim))
            .child(
                div()
                    .min_w_0()
                    .flex_shrink(1.0)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(13.0))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.text_dim)
                    .child(SharedString::from(label)),
            )
            .child(div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(members.len().to_string())))
            .children(status.map(|status| mark::alone(status, theme, ("tab-folded-busy", id))));
        probe::named(chip, move || format!("tab-folded-{first}")).into_any_element()
    }

    /// The button that opens the sessions of the project, at the left of the panes. With the tabs along the top it is the
    /// first thing in the bar; with the tabs in the sidebar it is in the sidebar's first row, level with the eye, where a
    /// window puts the button for its sidebar (the bar has it only while a panel has taken the sidebar's room).
    pub(super) fn sessions_toggle(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        probe::named(
            controls::icon_button("sessions", assets::PANEL_LEFT, self.theme)
                .on(Tone::Ground)
                .selected(self.files.sessions.open)
                .tooltip(widgets::tip(
                    "Sessions",
                    None,
                    None,
                    self.theme,
                ))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_sessions(window, cx))),
            || "sessions".to_string(),
        )
    }

    /// The bar over the panes, from `left` (where the sidebar ends: nothing without one) to the right edge of the window.
    pub(super) fn render_bar(&self, left: f32, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        STRIP_CHIPS_BUILT.with(|count| count.set(0));
        let theme = self.theme;
        // With the tabs in the sidebar the strip is not drawn. A sidebar that is on screen has the button of the sessions in
        // its first row, and the bar names the tab in front only when its list does not (the eye lists what is going on,
        // and a shell is not that): what the bar keeps is the project, the files, the search and the settings.
        let vertical = self.vertical();
        let draw_strip = strip_is_drawn(vertical, self.gallery);
        let top = crate::sidebar::top(vertical, left > 0.0, self.front_is_listed(cx));
        let front = top.front_in_bar.then(|| self.render_front_tab(left == 0.0, cx));

        let sessions_toggle = self.sessions_toggle(cx);
        let agents = self.agents(cx);
        let (host, pinned_row, strip_row, has_pins, no_room, hidden, more_before, more_after) = if draw_strip {
            // The machines are told apart only when there is more than one: with this Mac alone a chip would say its name to nobody.
            let host = (self.machines.read(cx).chips.len() > 1).then(|| machines::chips(&self.machines, theme, cx));
            // When there are more tabs than the strip shows, they are of one width, so that it shows whole tabs, and not a piece of
            // one at its edge.
            let room = self.strip_room();
            // What the strip has: the tabs, and a chip for each project whose tabs are folded.
            let items = self.strip_items();
            // The pinned tabs are small and stand before the strip that moves: its room is for the others.
            let pinned_items = items.iter().filter(|item| matches!(item, tabs::Item::Tab(ix) if self.tabs[*ix].pinned)).count();
            // A tab that was just closed still has its room while it narrows: the others keep their width until it is gone, and
            // the row does not run over for that moment.
            let going = self.leaving.iter().filter(|ghost| !ghost.row.pinned && tabs::is_closing(ghost.since.elapsed())).count();
            let cell = tabs::cell_width(room, items.len() - pinned_items + going);
            let (labels, words) = self.strip_tab_words(&agents, cx);

            let built: Vec<gpui_kit::AnyElement> = items.iter().map(|item| {
                #[cfg(test)]
                STRIP_CHIPS_BUILT.with(|count| count.set(count.get() + 1));
                let ix = match item {
                    tabs::Item::Tab(ix) => *ix,
                    tabs::Item::Folded { root, tabs: members } => {
                        return self.folded_chip(root, members, cell, cx);
                    }
                };
                let tab = &self.tabs[ix];
                let active = ix == self.active;
                // The card and the tooltip tell the whole name and the folder; the chip says what `strip_words` chose, which may be less.
                let (label, folder) = labels[ix].clone();
                let (name, suffix) = words[ix].clone();
                let field = self
                    .renaming
                    .as_ref()
                    .filter(|renaming| renaming.tab == tab.id)
                    .map(|renaming| renaming.field.clone());
                let renaming = field.is_some();
                // A pinned tab is small: its tile and a pin, with its name in the tooltip. Renamed, it is as wide as a name needs.
                let compact = tab.pinned && !renaming;
                let carried = DraggedTab {
                    id: tab.id,
                    from: ix,
                    label: SharedString::from(name.clone()),
                };
                let leaves = tab.root.leaves();
                let started_by = self.tab_started_by(ix, cx);
                // Each pane has a tile, which says what it is. The pane that is in front of the tab has the one in front, and the
                // others lie behind it, a little of each showing, as cards in a hand do.
                let mut badges = self.badges(&leaves, &agents);
                badges.sort_by_key(|badge| badge.pane != tab.focused);
                // The tab has one mark for how it stands, the pane's that most wants a look, and it is on the tile in front.
                let status = mark::Status::most_pressing(badges.iter().map(|badge| mark::Status::of(badge.look, badge.unseen)));
                let group = SharedString::from(format!("tab-{}", tab.id));
                let discs = !badges.is_empty();
                // The tiles of the panes, the first in front of the rest; with more than three, how many more there are.
                let stack = discs.then(|| {
                    const DISC: f32 = tabs::DISC;
                    // How much of a tile shows from behind the one in front of it.
                    const PEEK: f32 = tabs::PEEK;
                    let shown = badges.len().min(3);
                    let more = badges.len() - shown;
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(controls::XS))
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
                                    let tile = mark::tile(DISC, badge.tint, badge.face, status.filter(|_| n == 0), theme, ("tab-mark", tab.id))
                                        .when(n + 1 < shown, |tile| tile.shadow(deck_shadow(theme)));
                                    probe::named(
                                        div()
                                            .id(("tab-disc", tab.id * 4 + n as u64))
                                            .absolute()
                                            .top_0()
                                            .left(px(PEEK * n as f32))
                                            .flex()
                                            .cursor_pointer()
                                            .tooltip(widgets::tip_of(said, Some("Right click marks it"), theme))
                                            // A click on a tile is a click on that pane: it comes to the front.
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
                                            .child(tile),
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
                // Flat on the bar at rest, a tone when pointed at, and the pane's own tone, raised, when it is the one in front: no line
                // goes round it and nothing marks its edge.
                let chip = div()
                    .id(("tab", tab.id))
                    .group(group.clone())
                    .relative()
                    .h(px(tabs::HEIGHT))
                    .pl(px(if discs { 10.0 } else { controls::MD }))
                    // The room the close comes into when the tab is pointed at: the tab does not grow for it.
                    .pr(px(20.0))
                    // When there are more tabs than fit, they all give way a little, down
                    // to a width at which a name can still be read; past that the strip scrolls,
                    // by whole tabs (`cell`).
                    .min_w(px(if renaming { 200.0 } else { tabs::MIN_WIDTH }))
                    .max_w(px(if renaming { 260.0 } else if discs && leaves.len() > 2 { 224.0 } else { 200.0 }))
                    .flex_shrink(1.0)
                    .when_some(cell.filter(|_| !renaming && !tab.pinned), |this, cell| {
                        this.w(px(cell)).min_w(px(cell)).max_w(px(cell)).flex_none()
                    })
                    .when(compact, |this| {
                        this.w(px(tabs::PINNED_WIDTH)).min_w(px(tabs::PINNED_WIDTH)).max_w(px(tabs::PINNED_WIDTH)).flex_none().justify_center().px(px(0.0))
                    })
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .rounded(px(design::R_FULL))
                    .cursor_pointer()
                    .when(active, |this| this.picked_pill(&theme));
                // What is pointed at is lit, and fades where motion is wanted: the one fill of the frame.
                let chip = controls::lit_on(chip, ElementId::from(("tab", tab.id)), active, design::R_FULL, Tone::Ground, &theme, window, cx);
                // What the tab says of itself is on a card that comes when the chip is rested on, and stays for a link to be clicked.
                let card = (!renaming).then(|| self.facts_card(ix, label.clone(), folder.clone(), cx)).flatten();
                // A compact chip has no name to read: it says it when it is rested on, unless it has a card that says more.
                let says = compact.then(|| widgets::tip_with(label.clone(), folder.clone().unwrap_or_else(|| "Pinned tab".to_string()), theme));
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
                    // Where a carried tab would land: the tone of what is picked, and no line.
                    .drag_over::<DraggedTab>(move |style, carried, _, _| {
                        if carried.from == ix {
                            style
                        } else {
                            style.bg(design::selected(&theme, Tone::Ground))
                        }
                    })
                    .on_drop(cx.listener(move |this, carried: &DraggedTab, _, cx| {
                        cx.stop_propagation();
                        this.drop_tab_on(carried.id, ix, cx);
                    }))
                    // A pane carried here goes into this tab, beside the one that has the keyboard there.
                    .drag_over::<DraggedPane>(move |style, _, _, _| {
                        style.bg(design::selected(&theme, Tone::Ground)).border_1().border_color(theme.accent)
                    })
                    .on_drop(cx.listener(move |this, carried: &DraggedPane, window, cx| {
                        cx.stop_propagation();
                        this.drop_pane_on_tab(carried.id, ix, window, cx);
                    }))
                    .when(layout::keep_zoom(tab.zoomed, &tab.root).is_some(), |this| this.child(self.zoom_dot(ix)))
                    // A right click opens the menu of the tab (the tile in it still marks its pane at once).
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
                    .when_some(stack, |this, stack| this.child(stack))
                    // A pinned tab says so after its tile.
                    .when(tab.pinned, |this| {
                        this.child(probe::named(
                            div().flex_none().flex().items_center().child(glyph(assets::PIN, controls::ICON_SMALL, theme.text_faint)),
                            move || format!("tab-pin-{ix}"),
                        ))
                    })
                    // A tab that another pane began (an agent started it) says so with a branch before its name, and whose it is when it is rested on.
                    .when_some(started_by.filter(|_| !compact), |this, who| {
                        this.child(probe::named(
                            div()
                                .id(("tab-kid", tab.id))
                                .flex_none()
                                .flex()
                                .items_center()
                                .tooltip(widgets::tip_of(format!("Started by {who}"), None, theme))
                                .child(glyph(assets::GIT_BRANCH, controls::ICON_SMALL, theme.text_faint)),
                            move || format!("tab-kid-{ix}"),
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
                            .text_size(px(13.0))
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
                            .when_some(suffix, |this, folder| {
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
                    // The close shows on the tab that is pointed at, in the room the padding leaves it; a pinned tab has none.
                    .when(!renaming && !tab.pinned, |this| {
                        // The picked pill is lit one step above the pane's and the one under the pointer is lit already: the close's own
                        // states are a step further than either.
                        let on = if active { Tone::Floating } else { Tone::Ground };
                        let close = controls::small_button(("tab-close", tab.id), assets::CLOSE, theme).on(on).lifted();
                        this.child(
                            div().absolute().top(px(8.0)).right(px(4.0)).child(
                                close
                                    .shown_with(group)
                                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                        cx.stop_propagation();
                                        this.request_close_tab(ix, window, cx);
                                    })),
                            ),
                        )
                    });
                let chip = probe::named(chip, move || format!("tab-{ix}"));
                let chip = probe::named(chip, move || format!("drop-tab-{ix}"));
                // A tab that came from somewhere (a pane moved out, a new one) comes into view: the one motion that says where it is.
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
            let has_pins = !pinned_row.is_empty();

            // A strip with no room for even one whole tab draws none: what it could show is a piece of the picked tab's pill, cut off at its
            // edge (a half disc and a seam of tone, at 560 points beside a plugin chip). It is laid out as it always was and only not
            // drawn, so that what it draws or not never changes the room it is measured by; the list of all tabs, below, is the way to them.
            let no_room = !tabs::strip_fits_a_tab(room);
            // More tabs than the strip shows: a way to all of them, by name.
            let hidden = folded_out || self.tab_scroll.max_offset().x > px(2.0);
            // Where the strip goes on past its edge there is a fade into the bar on that side: more tabs, and no button to say so.
            let (more_before, more_after) = {
                let seen = -f32::from(self.tab_scroll.offset().x);
                (seen > 2.0, seen < f32::from(self.tab_scroll.max_offset().x) - 2.0)
            };
            (host, pinned_row, strip_row, has_pins, no_room, hidden, more_before, more_after)
        } else {
            (None, Vec::new(), Vec::new(), false, false, false, false, false)
        };
        let count = self.tabs.len();
        // The strip is always the compact row. A gallery of live thumbnails used to open here behind an eye button, and nobody could
        // tell what the eye was for; the thumbnail of every tab is "Show All Tabs" (⇧⌘\), which makes them only while it is open.
        let bar_height = strip_bar_height(false);
        let alerts = self.board_alerts(&agents, cx);
        let ground = design::fill(&theme, Tone::Ground);
        let news = self.run_news();
        let menu_open = self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == "bar-menu");
        // What the schedules have to say is one quiet dot on the menu's button: the menu has the number.
        let news_dot = (!news.is_empty()).then(|| {
            widgets::dot(schedules_view::news_fill(theme, news), 6.0).absolute().top(px(3.0)).right(px(3.0))
        });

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
            // The machines, only when there is more than one to tell apart.
            .when(draw_strip, |this| {
                this.children(host)
                    .children(has_pins.then(|| div().flex_none().flex().items_center().gap(px(tabs::GAP)).children(pinned_row)))
                    // The strip, over the whole height of the bar so that what a raised tab casts is not cut, with a fade at each end that
                    // has more beyond it.
                    .child(
                        div()
                            .relative()
                            .h_full()
                            .min_w_0()
                            .flex()
                            .when(no_room, |this| this.invisible())
                            .child(
                                div()
                                    .id("tab-strip")
                                    .h_full()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(tabs::GAP))
                                    .overflow_x_scroll()
                                    .track_scroll(&self.tab_scroll)
                                    .children(strip_row),
                            )
                            .when(more_before, |this| this.child(edge_fade(ground, true)))
                            .when(more_after, |this| this.child(edge_fade(ground, false))),
                    )
            })
            .children(front)
            // With nothing named here the free part of the bar is a place to take the window by, as the strip's free end is.
            .when(vertical && !top.front_in_bar, |this| {
                this.child(div().flex_1().h_full().on_mouse_down(MouseButton::Left, drag_window))
            })
            .when(hidden && draw_strip, |this| {
                this.child(probe::named(
                    controls::chip("tabs-all", count.to_string(), theme)
                        .on(Tone::Ground)
                        .chevron()
                        .tooltip(widgets::tip("All tabs", None, None, theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_tabs(window, cx))),
                    || "tabs-all".to_string(),
                ))
            })
            .when(draw_strip, |this| {
                this.child(probe::named(
                    controls::icon_button("new-tab", assets::PLUS, theme)
                        .on(Tone::Ground)
                        .tooltip(widgets::tip("New tab", Some("Right click: closed tabs"), Some("\u{2318}T".to_string()), theme))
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
                        .drag_over::<DraggedTab>(move |style, _, _, _| style.bg(design::selected(&theme, Tone::Ground)))
                        .on_drop(cx.listener(|this, carried: &DraggedTab, _, cx| {
                            let last = this.tabs.len().saturating_sub(1);
                            this.move_tab(carried.id, last, cx);
                        }))
                        // A pane carried here has a tab of its own.
                        .drag_over::<DraggedPane>(move |style, _, _, _| style.bg(design::selected(&theme, Tone::Ground)))
                        .on_drop(cx.listener(|this, carried: &DraggedPane, window, cx| {
                            this.break_pane_out(carried.id, window, cx);
                        })),
                    || "new-tab".to_string(),
                ))
                .child({
                    let spare = self.spare.clone();
                    probe::named(
                        div()
                            .id("strip-free")
                            .flex_1()
                            .h_full()
                            .hover(|style| style)
                            .on_mouse_down(MouseButton::Left, drag_window)
                            // A pane carried to the free space of the strip has a tab of its own, as on the plus.
                            .drag_over::<DraggedPane>(move |style, _, _, _| style.bg(design::selected(&theme, Tone::Ground)))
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
            // The chips of the plugins that are running stand at the right end of the strip, before the project: they are the first
            // thing to fold away behind one chip when the window is narrow.
            .children(self.render_plugin_chips(f32::from(crate::scale::viewport(window).width), cx))
            // With the sessions beside the panes, the project is told there, at the head of their panel.
            .when(!self.dock_drawn(files_panel::Side::Left, window), |this| this.child(self.render_project_chip(cx)))
            // The buttons, in two groups with the room of a gap between them and no line: what is done at once (the search, a new task,
            // the board of the agents), then the panel of files and changes and the one menu that has the rest.
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(controls::MD))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(controls::XS))
                            .child(probe::named(
                                controls::icon_button("palette", assets::SEARCH, theme)
                                    .on(Tone::Ground)
                                    .tooltip(widgets::tip("Search", None, Some("\u{2318}P".to_string()), theme))
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                        this.toggle_palette(window, cx);
                                    })),
                                || "palette".to_string(),
                            ))
                            .child(self.cockpit_strip(alerts, window, cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(controls::XS))
                            .child(probe::named(
                                controls::icon_button("files", assets::PANEL_RIGHT, theme)
                                    .on(Tone::Ground)
                                    .selected(self.files.open)
                                    .tooltip(widgets::tip("Files and changes", None, Some("\u{2318}B".to_string()), theme))
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_files(window, cx))),
                                || "files".to_string(),
                            ))
                            .child(
                                div()
                                    .relative()
                                    .flex_none()
                                    .child(probe::named(
                                        controls::icon_button("bar-more", assets::MORE, theme)
                                            .on(Tone::Ground)
                                            .selected(menu_open)
                                            .opens_list(menu_open)
                                            .tooltip(widgets::tip("More", None, None, theme))
                                            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                                                this.open_more_menu(event.position(), window, cx);
                                            })),
                                        || "bar-more".to_string(),
                                    ))
                                    .children(news_dot),
                            ),
                    ),
            )
    }

    /// What the bar keeps for the person's own flows, next to the search: a new task (a worktree of its own, and an agent started in
    /// it), a live picture of every tab (the key `Show All Tabs` has), and the Board of what the agents are doing, with the number of what
    /// waits for the person said on it in words and in the colour of what it is, and no fill. The browser, the
    /// schedules and the rest are in the bar's one menu (`bar_menu.rs`).
    fn cockpit_strip(&self, alerts: Alerts, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let remote = self.machine.is_some();
        let open = self.door_is_open(Door::Board);
        let ink = controls::ink(if open { controls::State::Active } else { controls::State::Rest }, &theme);
        let count = alerts.badge().map(|text| {
            probe::named(
                div()
                    .flex_none()
                    .text_size(px(11.5))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(if alerts.urgent() { theme.waiting } else { theme.text_dim })
                    .child(SharedString::from(text)),
                || "bar-board-badge".to_string(),
            )
        });
        // The same button as the others are, which grows by the width of its number when it has one.
        let board = div()
            .id("bar-board")
            .h(px(controls::ICON_BUTTON))
            .min_w(px(controls::ICON_BUTTON))
            .px(px(5.0))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(controls::XS))
            .rounded(px(controls::RADIUS))
            .cursor_pointer()
            .when(open, |this| this.selected_tone(&theme, Tone::Ground));
        let board = controls::lit_on(board, ElementId::from("bar-board"), open, controls::RADIUS, Tone::Ground, &theme, window, cx);
        let board = probe::named(
            board
                .child(glyph(BOARD_ICON, controls::ICON, ink))
                .children(count)
                .tooltip(widgets::tip_with("Board".to_string(), board_hint(alerts), theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_board(window, cx))),
            || "bar-board".to_string(),
        );
        let new_task = controls::icon_button("bar-new-task", NEW_TASK_ICON, theme)
            .on(Tone::Ground)
            // The click says why when it is on another computer: a task is made on this Mac.
            .disabled(remote)
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_new_task(window, cx)));
        let new_task = if remote {
            new_task.tooltip(widgets::tip("New task", Some("Tasks are made on this Mac"), None, theme))
        } else {
            new_task.tooltip(widgets::tip_for_icon("New task", None, theme))
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::XS))
            .child(probe::named(new_task, || "bar-new-task".to_string()))
            // A live picture of every tab, which the key (and the palette) had and the bar did not. It is lit while the grid is up and
            // the same click puts it away; the Board's button next to it is lit only for the Board, for the two are two doors.
            .child(probe::named(
                controls::icon_button("bar-all-tabs", ALL_TABS_ICON, theme)
                    .on(Tone::Ground)
                    .selected(self.door_is_open(Door::AllTabs))
                    .tooltip(widgets::tip(
                        "Show all tabs",
                        Some("Live pictures of every tab"),
                        Command::ShowAllTabs.shortcut().map(str::to_string),
                        theme,
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.run_command(Command::ShowAllTabs, window, cx))),
                || "bar-all-tabs".to_string(),
            ))
            .child(board)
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
    pub(super) fn fold_project(&mut self, root: &Path, window: &mut Window, cx: &mut Context<Self>) -> bool {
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

    /// What each tab is called (`tab_label`: its whole name and its folder) and what the strip says of it. A tab with no twin says
    /// its name, and that is all. Tabs of one name are told apart by what each is for (the task its agent was asked), else by where
    /// each is, and by that only when it is not the same for them all (`tabs::strip_words`).
    fn strip_tab_words(&self, agents: &[rail::Agent], cx: &gpui_kit::App) -> (Names, Names) {
        let labels: Names = (0..self.tabs.len()).map(|ix| self.tab_label(ix, cx)).collect();
        let tasks: Vec<Option<String>> = (0..self.tabs.len()).map(|ix| self.tab_task(ix, agents)).collect();
        let words = {
            let wordings: Vec<tabs::Wording> = (0..self.tabs.len())
                .map(|ix| tabs::Wording {
                    title: &labels[ix].0,
                    named: tabs::non_empty(self.tabs[ix].name.as_deref()).is_some(),
                    folder: labels[ix].1.as_deref(),
                    task: tasks[ix].as_deref(),
                })
                .collect();
            tabs::strip_words(&wordings)
        };
        (labels, words)
    }

    /// For a script: what the strip says for the tabs that share a name, one line each (the others say their name, which `describe`
    /// has already), and nothing when no two tabs are alike.
    pub(super) fn describe_strip_words(&self, cx: &gpui_kit::App) -> String {
        let (labels, words) = self.strip_tab_words(&self.agents(cx), cx);
        let names: Vec<&str> = labels.iter().map(|(name, _)| name.as_str()).collect();
        let twins = tabs::shared_names(&names);
        words
            .iter()
            .enumerate()
            .filter(|(ix, _)| twins[*ix])
            .map(|(ix, (title, place))| format!("strip tab {ix}: {title}{}\n", place.as_ref().map(|place| format!(" | {place}")).unwrap_or_default()))
            .collect()
    }

    /// What the agent of the tab at `ix` was asked to do, for the strip to tell tabs of one name apart: the agent in the pane in
    /// front first, else the first pane of the tab whose agent has said.
    fn tab_task(&self, ix: usize, agents: &[rail::Agent]) -> Option<String> {
        let tab = self.tabs.get(ix)?;
        let task_of = |id: PaneId| {
            let agent = agents.iter().find(|agent| agent.key == (self.machine.clone(), id))?;
            tabs::non_empty(agent.task.as_deref())
        };
        std::iter::once(tab.focused).chain(tab.root.leaves()).find_map(task_of).map(str::to_string)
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
                    Some("Go to another project"),
                    Some("\u{2318}O".to_string()),
                    theme,
                ))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_projects(window, cx))),
            || "projects-chip".to_string(),
        )
    }

    /// Height of the top bar (`44pt` when compact or in vertical sidebar mode, `116pt` when the horizontal thumbnail strip is expanded).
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
    /// When collapsed, returns an empty vector immediately so no thumbnail extraction runs. Not drawn: see `toggle_strip_expanded`.
    #[allow(dead_code)]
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
    #[allow(dead_code)]
    fn render_strip_thumb_card(&self, card: StripThumbCard, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ix = card.index;
        let active = card.active;
        let dot_color = match card.look {
            rail::Look::Waiting => theme.waiting,
            rail::Look::Error => theme.danger,
            rail::Look::Working => theme.working(),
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
                        .rounded(px(crate::design::R_SMALL))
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
                .rounded(px(crate::design::R_CONTROL))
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
/// it is drawn in `assets`).
const BOARD_ICON: &str = assets::KANBAN;
/// A new task is written to an agent: the pen on a square. The branch is the picture of a branch.
const NEW_TASK_ICON: &str = assets::SQUARE_PEN;
/// Every tab as a card: a card with two behind it (Lucide's gallery-vertical-end, in the kit's default set), for the cards that Show
/// All Tabs opens. The kit's four panels are not it: they would be taken for the Board's.
const ALL_TABS_ICON: &str = "icons/gallery-vertical-end.svg";

/// What the Board button says when it is rested on: what waits for the person, or else what the Board is (and not what Show All Tabs
/// is: the two are two doors).
fn board_hint(alerts: Alerts) -> String {
    if alerts.total() == 0 { "Agents by state".to_string() } else { alerts.words() }
}

/// How wide the fade is where the strip of tabs goes on past its edge.
const EDGE_FADE: f32 = 28.0;

/// The fade at one end of the strip, from the colour of the bar to nothing: what is beyond the edge goes into the bar and is not cut off.
fn edge_fade(ground: Hsla, at_start: bool) -> gpui_kit::Div {
    let clear = Hsla { a: 0.0, ..ground };
    let (from, to) = if at_start { (ground, clear) } else { (clear, ground) };
    let fade = div().absolute().top_0().bottom_0().w(px(EDGE_FADE)).bg(gpui_kit::linear_gradient(
        90.0,
        gpui_kit::linear_color_stop(from, 0.0),
        gpui_kit::linear_color_stop(to, 1.0),
    ));
    if at_start { fade.left_0() } else { fade.right_0() }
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

/// Returns the height of the horizontal top bar (`44pt` when compact, `116pt` when expanded).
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
        let icons = [BOARD_ICON, NEW_TASK_ICON, ALL_TABS_ICON];
        for path in icons {
            let svg = crate::assets::Assets.load(path).unwrap().unwrap_or_else(|| panic!("{path} is not in the kit's set"));
            let svg = std::str::from_utf8(&svg).unwrap();
            assert!(svg.contains("stroke=\"currentColor\"") && svg.contains("viewBox=\"0 0 24 24\""), "{path}");
        }
        assert_eq!(BOARD_ICON, assets::KANBAN, "the Board has its own glyph, not the kit's four panels");
        assert_eq!(NEW_TASK_ICON, assets::SQUARE_PEN, "a new task has the pen on a square, not the branch");
        let distinct: HashSet<&str> = icons.into_iter().collect();
        assert_eq!(distinct.len(), icons.len(), "no two of the buttons share a picture");
    }

    #[test]
    fn the_new_task_button_has_a_picture_that_is_not_a_branch_a_plus_or_a_pencil() {
        for other in [assets::GIT_BRANCH, assets::PLUS, assets::PENCIL, assets::KANBAN] {
            assert_ne!(NEW_TASK_ICON, other, "a new task has its own picture, not {other}");
        }
        assert!(NEW_TASK_ICON.starts_with("cursio/"), "{NEW_TASK_ICON} is drawn here");
    }

    #[test]
    fn the_board_button_says_what_waits_for_the_person_or_else_what_the_board_is() {
        assert_eq!(board_hint(Alerts::default()), "Agents by state");
        assert_eq!(board_hint(Alerts { asking: 2, review: 0 }), "2 tabs ask for you");
        assert_eq!(board_hint(Alerts { asking: 0, review: 3 }), "3 to review");
    }

    #[test]
    fn strip_bar_height_expands_from_44pt_compact_to_116pt_gallery_of_168x96_cards() {
        assert_eq!(strip_bar_height(false), 44.0);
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

#[cfg(test)]
#[path = "bar_perf_tests.rs"]
mod perf_tests;

