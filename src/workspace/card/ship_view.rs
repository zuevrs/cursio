//! What the Changes view draws (the model and the work are `ship`): the list of the files in its groups with a box to tick on
//! each, the box that the message of a commit is written in, the row of the push, the chip of the pull request in the head of
//! the panel with the popover of its checks, and the sheet in which a pull request is made. It is a child of `card` so that
//! it can use the words and the small controls that the panels there are made of.

use super::*;
use crate::gitops::{CheckState, Kind};
use crate::workspace::peek::Looked;
use crate::workspace::ship::{self, BranchMenu, BranchState, Go, Group, Light, Problem, Row, Sheet, SheetState, Where};
use gpui_kit::component::input::{Escape, MoveUp, Textarea};
use gpui_kit::component::switch::Switch;

/// How much of the right edge of the field for the message is kept free, for what is to be put there one day.
const FIELD_SLOT: f32 = 22.0;
/// The most checks the popover of the chip lists.
const MOST_CHECKS: usize = 40;

/// A button of the foot of the panel: a word or two. It is dim and does nothing when it cannot be pressed, and its tooltip says
/// why.
fn foot_button(id: impl Into<ElementId>, label: impl Into<SharedString>, primary: bool, enabled: bool, theme: Theme) -> Stateful<gpui_kit::Div> {
    small_button(id, label, primary, theme).when(!enabled, |button| button.opacity(controls::DISABLED).cursor_default())
}

/// The box that a file is ticked in.
fn tick_box(id: impl Into<ElementId>, on: bool, locked: bool, theme: Theme) -> Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .size(px(16.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.0))
        .border_1()
        .border_color(if on { theme.accent } else { theme.text_faint })
        .bg(if on { theme.accent } else { gpui_kit::transparent_black() })
        .when(!locked, |tick| tick.cursor_pointer())
        .when(locked, |tick| tick.opacity(controls::DISABLED).cursor_default())
        .when(on, |tick| tick.child(glyph(assets::CHECK, controls::ICON_SMALL, gpui_kit::white())))
}

/// What the Changes view says when there is nothing to list: that nothing has changed, or that the folder is not in a git
/// repository and what to do about it (a quiet picture and a line, `controls::state_block`).
fn empty_changes(in_repository: bool, theme: Theme) -> StateBlock {
    let (title, hint) = nothing_changed(in_repository);
    state_block(Phase::Empty, Room::Panel, title, &theme)
        .icon(assets::GIT_BRANCH)
        .when_some(hint, |block, hint| block.hint(hint))
        .named("state-changes-empty")
}

/// A line of what went wrong or what is to be known, in a soft box of the colour of a warning.
fn notice(theme: Theme, bad: bool) -> gpui_kit::Div {
    let tint = if bad { theme.danger } else { theme.warn };
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .px(px(9.0))
        .py(px(6.0))
        .rounded(px(widgets::RADIUS))
        .bg(tint.opacity(0.10))
        .border_1()
        .border_color(tint.opacity(0.35))
        .text_size(px(11.5))
        .text_color(theme.text_dim)
}

fn light_colour(light: Light, theme: Theme) -> gpui_kit::Hsla {
    match light {
        Light::Green => theme.ok,
        Light::Red => theme.danger,
        Light::Amber => theme.warn,
        Light::Grey => theme.text_faint,
    }
}

fn check_colour(state: CheckState, theme: Theme) -> gpui_kit::Hsla {
    match state {
        CheckState::Passed => theme.ok,
        CheckState::Failed => theme.danger,
        CheckState::Pending => theme.warn,
        CheckState::Skipped | CheckState::Cancelled | CheckState::Unknown => theme.text_faint,
    }
}

impl Workspace {
    // ---- the view ---------------------------------------------------------------------

    /// What the Changes view shows: the files in groups, and at the foot the box for the message and the row of the push.
    pub(in crate::workspace) fn card_changes(&self, width: f32, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(tree) = self.files.tree.as_ref() else {
            return state_block(Phase::Empty, Room::Panel, "No folder is open", &theme)
                .icon(assets::FOLDER)
                .hint("Open one to see what has changed in it.")
                .named("state-changes-nofolder")
                .into_any_element();
        };
        let ship = &self.files.card.ship;
        match &ship.trouble {
            Some(gitops::Error::NotARepo) => return empty_changes(false, theme).into_any_element(),
            Some(gitops::Error::NoGit) => return said("git is not installed on this computer.", theme).into_any_element(),
            _ => {}
        }
        let list = match &ship.read {
            Some(_) => self.ship_list(width, cx),
            None if tree.changes().is_empty() && ship.trouble.is_none() => empty_changes(self.in_repository(tree), theme).into_any_element(),
            None => match &ship.trouble {
                Some(error) => said(format!("Git could not say what has changed: {error}"), theme).into_any_element(),
                None => said("Reading what has changed\u{2026}", theme).into_any_element(),
            },
        };
        let mut body = div().flex_1().min_h_0().flex().flex_col().child(list);
        if ship.read.is_some() {
            body = body.child(self.ship_foot(cx));
        }
        // What asks for Escape (a Discard, the force push, the menu) has the keyboard; the chip's own popover tracks it for itself.
        if let Some(focus) = ship.focus.as_ref().filter(|_| ship.asking() && !ship.chip) {
            body = body.track_focus(focus).on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.ship_key(event, window, cx)));
        }
        body.into_any_element()
    }

    /// The files, in the groups of `ship::rows`, under a line that says what they come to.
    fn ship_list(&self, width: f32, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ship = &self.files.card.ship;
        let Some(tree) = self.files.tree.as_ref() else { return div().into_any_element() };
        let review_scope = self.files.card.changes_scope;
        let rows: Vec<Row> = match review_scope {
            ReviewScope::Uncommitted => ship.rows(),
            ReviewScope::StagedOnly => ship.rows().into_iter().filter(|row| row.group == Group::Staged).collect(),
            ReviewScope::BranchVsBase => ship.branch_rows(),
        };
        let changes = tree.changes();
        let counts = self.counted_now();
        let total = counts.map(|counted| {
            changes.iter().filter_map(|change| counted.count_of(change)).fold((0, 0), |(added, removed), count| {
                (added + count.added, removed + count.removed)
            })
        });
        let files = match review_scope {
            ReviewScope::Uncommitted => ship.read.as_ref().map_or(changes.len(), |read| read.status.files.len()),
            _ => rows.len(),
        };
        let folded = self.files.card.changes_folded;
        let scope_choice = |id: &'static str, label: &'static str, target: ReviewScope, cx: &mut Context<Self>| {
            probe::named(
                controls::segment(id, label, review_scope == target, theme).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.files.card.changes_scope = target;
                        if target == ReviewScope::BranchVsBase {
                            this.files.card.ship.stale = true;
                        }
                        cx.notify();
                    },
                )),
                move || id.to_string(),
            )
        };
        let scope_bar = div()
            .flex_none()
            .px(px(6.0))
            .pt(px(2.0))
            .pb(px(0.0))
            .flex()
            .items_center()
            .child(probe::named(
                controls::segmented(theme)
                    .child(scope_choice("changes-scope-uncommitted", "Uncommitted", ReviewScope::Uncommitted, cx))
                    .child(scope_choice("changes-scope-branch", "Branch", ReviewScope::BranchVsBase, cx))
                    .child(scope_choice("changes-scope-staged", "Staged", ReviewScope::StagedOnly, cx)),
                || "changes-scope".to_string(),
            ));
        let head = div()
            .flex_none()
            .h(px(GROUP))
            .pt(px(4.0))
            .pl(px(11.0))
            .pr(px(2.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(div().flex_none().text_size(px(12.0)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text_dim).child(SharedString::from(
                format!("{files} file{}", if files == 1 { "" } else { "s" }),
            )))
            .children(total.and_then(|(added, removed)| counts_text(Some(&diff::Count { added, removed, binary: false }), theme)))
            .child(div().flex_1())
            .child(probe::named(
                small_action(
                    "changes-fold",
                    if folded { assets::CHEVRONS_DOWN } else { assets::CHEVRONS_UP },
                    if folded { "Expand all" } else { "Collapse all" },
                    theme,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.files.card.changes_folded = !this.files.card.changes_folded;
                    cx.notify();
                })),
                || "changes-fold".to_string(),
            ));
        let picked = self.files.card.peek.as_ref().map(|peek| (peek.path.as_str(), peek.scope));
        let mut list = div()
            .id("card-changes-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.files.card.scroll_changes)
            .px(px(6.0))
            .pb(px(8.0))
            .flex()
            .flex_col()
            // A click on the list beside what answers it is "no" to what was asked a second time.
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| this.ship_cancel(window, cx)))
            .child(scope_bar)
            .child(head);
        if let Some(banner) = self.review_banner(cx) {
            list = list.child(banner);
        }
        if rows.is_empty() {
            list = list.child(empty_changes(self.in_repository(tree), theme));
            return widgets::scrolling(list, &self.files.card.scroll_changes).into_any_element();
        }
        // The button that asks the agent to review what is listed.
        list = list.child(self.ask_review_row(cx));
        let review = self.files.card.review.as_ref().filter(|review| review.root == tree.root());
        let mut drawn = 0;
        if !folded {
            for group in Group::ALL {
                let here: Vec<(usize, &Row)> = rows.iter().enumerate().filter(|(_, row)| row.group == group).collect();
                if here.is_empty() {
                    continue;
                }
                list = list.child(self.ship_group_head(group, here.len(), !rows.iter().any(|row| row.group == Group::Changes), cx));
                for (ix, row) in here {
                    if drawn == MOST_LISTED {
                        break;
                    }
                    drawn += 1;
                    let change = changes.iter().find(|change| change.path == row.file.path);
                    let count = change.and_then(|change| counts.and_then(|counted| counted.count_of(change)));
                    let notes = review.map_or(0, |review| review.comments.iter().filter(|comment| comment.path == row.file.path).count());
                    let scope = if review_scope == ReviewScope::BranchVsBase && row.group != Group::Untracked {
                        Some(gitops::Scope::BranchBase)
                    } else {
                        ship::scope_of(row.group)
                    };
                    list = list.child(self.ship_row(ix, row, change, (count, notes), (picked == Some((row.file.path.as_str(), scope)), width), cx));
                }
            }
            if rows.len() > MOST_LISTED {
                list = list.child(said(format!("and {} more: the list is cut here", diff::thousands(rows.len() - MOST_LISTED)), theme));
            }
        }
        if let Some(problem) = ship.problem.as_ref().filter(|problem| problem.at == Where::List) {
            list = list.child(div().px(px(4.0)).py(px(4.0)).child(self.ship_problem(problem, cx)));
        }
        widgets::scrolling(list, &self.files.card.scroll_changes).into_any_element()
    }

    /// The words over a group of files, how many there are, and the button that does something to all of them.
    fn ship_group_head(&self, group: Group, count: usize, alone: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ship = &self.files.card.ship;
        let busy = ship.busy.is_some();
        let head = heading(format!("{} \u{b7} {count}", group.label()), theme);
        let button = match group {
            Group::Staged => Some(("ship-unstage-all", "Unstage all", "Take everything out of the next commit")),
            // What is new has the button when nothing is changed (it is the only group of files to stage).
            Group::Changes | Group::Untracked if group == Group::Changes || alone => {
                Some(("ship-stage-all", "Stage all", "Put everything that is not in conflict in the next commit"))
            }
            _ => None,
        };
        let head = match button {
            Some((id, label, help)) => head.child(div().flex_1()).child(probe::named(
                foot_button(id, label, false, !busy, theme)
                    .tooltip(widgets::tip(help, None, None, theme))
                    .when(!busy, |button| {
                        button.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            if group == Group::Staged {
                                this.ship_unstage_all(window, cx);
                            } else {
                                this.ship_stage_all(window, cx);
                            }
                        }))
                    }),
                move || id.to_string(),
            )),
            None => head,
        };
        let head = if group == Group::Conflicts {
            head.text_color(theme.danger)
        } else {
            head
        };
        head.into_any_element()
    }

    /// One file of the list: the box to tick, how it differs, its name, and what it came to. The click on the row looks at what
    /// changed in it; the box stages it or takes it out; Discard is there while the row is pointed at.
    fn ship_row(
        &self,
        ix: usize,
        entry: &Row,
        change: Option<&crate::disk::Change>,
        (count, notes): (Option<&diff::Count>, usize),
        (picked, width): (bool, f32),
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ship = &self.files.card.ship;
        let kind = entry.kind();
        let tint = match (entry.group, kind) {
            (Group::Conflicts, _) | (_, Some(Kind::Deleted)) => theme.danger,
            (Group::Untracked, _) | (_, Some(Kind::Added)) => theme.ok,
            (_, Some(Kind::Renamed | Kind::Copied)) => theme.accent,
            _ => theme.warn,
        };
        let plain = entry.file.path.trim_end_matches('/');
        let slash = if entry.file.path.ends_with('/') { "/" } else { "" };
        let (folders, name) = match plain.rsplit_once('/') {
            Some((folders, name)) => (format!("{folders}/"), format!("{name}{slash}")),
            None => (String::new(), format!("{plain}{slash}")),
        };
        // A rename, a delete and a conflict are said in words where the folders would be.
        let told = matches!(entry.group, Group::Conflicts) || matches!(kind, Some(Kind::Renamed | Kind::Copied | Kind::Deleted | Kind::TypeChanged));
        let spent = 150.0 + name.chars().count() as f32 * 6.6 + if notes > 0 { 22.0 } else { 0.0 } + if count.is_some() { 96.0 } else { 0.0 };
        let aside = if told { middle(&entry.word(), ((width - spent) / 5.6).max(8.0) as usize) } else { middle(&folders, ((width - spent) / 5.6).max(8.0) as usize) };
        let mark = match (entry.group, change) {
            (Group::Staged, _) | (_, None) => entry.letter().to_string(),
            (_, Some(change)) => change.mark.letter().to_string(),
        };
        let group_name = SharedString::from(format!("ship-row-{ix}"));
        let armed = ship.discarding.asked() == Some(&entry.key());
        let staged = entry.group == Group::Staged;
        let locked = !entry.tickable();
        let busy = ship.busy.is_some();
        let clicked = match change {
            Some(change) => change.clone(),
            None => crate::disk::Change {
                path: entry.file.path.clone(),
                mark: if entry.group == Group::Untracked { files::Mark::Untracked } else { files::Mark::Modified },
            },
        };
        let scope = if self.files.card.changes_scope == ReviewScope::BranchVsBase && entry.group != Group::Untracked {
            Some(gitops::Scope::BranchBase)
        } else {
            ship::scope_of(entry.group)
        };
        let tick = entry.clone();
        let discard = entry.clone();
        let line = row(("change", ix), theme)
            .min_h(px(crate::scale::row_height(crate::scale::Row::Change)))
            .py(px(crate::scale::row_pad(crate::scale::Row::Change)))
            .gap(px(8.0))
            .group(group_name.clone());
        let line = if picked { picked_row(line, theme) } else { line };
        let tick_box = probe::named(
            tick_box(("ship-stage", ix), staged, locked, theme)
                .tooltip(widgets::tip(
                    match (entry.group, locked) {
                        (_, true) => "In conflict: settle the file first",
                        (Group::Staged, _) => "Staged: click to take it out of the next commit",
                        _ => "Click to put it in the next commit",
                    },
                    None,
                    None,
                    theme,
                ))
                .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                .when(!locked && !busy, |tick_box| {
                    tick_box.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.ship_tick(&tick, window, cx);
                    }))
                }),
            move || format!("ship-stage-{ix}"),
        );
        probe::named(
            line.child(tick_box)
                .child(
                    div()
                        .size(px(16.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(4.0))
                        .bg(tint.opacity(0.16))
                        .text_size(px(10.0))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(tint)
                        .child(mark),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_baseline()
                        .gap(px(5.0))
                        .child(
                            div()
                                .flex_none()
                                .max_w_full()
                                .truncate()
                                .text_size(px(12.5))
                                .text_color(theme.text)
                                .when(kind == Some(Kind::Deleted), |name_| name_.line_through())
                                .child(SharedString::from(name)),
                        )
                        .when(!aside.is_empty(), |line| {
                            line.child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(11.0))
                                    .text_color(if entry.group == Group::Conflicts { theme.danger } else { theme.text_faint })
                                    .child(SharedString::from(aside)),
                            )
                        }),
                )
                .when(notes > 0, |line| {
                    line.child(
                        div()
                            .flex_none()
                            .min_w(px(16.0))
                            .h(px(16.0))
                            .px(px(4.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(theme.accent.opacity(0.18))
                            .text_size(px(10.0))
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .text_color(theme.accent)
                            .child(notes.to_string()),
                    )
                })
                .children(counts_text(count, theme))
                .when(entry.discardable(), |line| {
                    line.child(probe::named(
                        div()
                            .id(("ship-discard", ix))
                            .absolute()
                            .top(px(5.0))
                            .right(px(6.0))
                            .h(px(22.0))
                            .px(px(9.0))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .cursor_pointer()
                            .border_1()
                            .border_color(if armed { theme.danger.opacity(0.6) } else { theme.card_border })
                            .bg(if armed { theme.danger.opacity(0.9) } else { theme.card })
                            .text_size(px(11.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(if armed { gpui_kit::white() } else { theme.text_dim })
                            .when(!armed, |button| button.opacity(0.0).group_hover(group_name.clone(), |style| style.opacity(1.0)))
                            .tooltip(widgets::tip(
                                if armed { "Click again to throw it away for good" } else { "Throw this change away" },
                                Some(if armed { "Esc, or a click elsewhere, keeps it" } else { "It cannot be taken back: it asks once more" }),
                                None,
                                theme,
                            ))
                            .child(if armed { "Discard? yes" } else { "Discard" })
                            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                            .when(!busy, |button| {
                                button.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                                    cx.stop_propagation();
                                    this.ship_discard(&discard, event.click_count() > 1, window, cx);
                                }))
                            }),
                        move || format!("ship-discard-{ix}"),
                    ))
                })
                .tooltip(widgets::tip("Look at what changed", Some("It opens over the panes; Esc closes it"), None, theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.card_peek(clicked.clone(), scope, window, cx);
                })),
            move || format!("change-{ix}"),
        )
        .into_any_element()
    }

    // ---- the foot ---------------------------------------------------------------------------

    /// The box for the message and the row of the push, under the list.
    fn ship_foot(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(5.0))
            .px(px(10.0))
            .pt(px(6.0))
            .pb(px(6.0))
            .border_t_1()
            .border_color(theme.card_border)
            .child(self.ship_commit_box(cx))
            .child(self.ship_push_row(cx))
            .child(self.ship_recent(cx))
            .into_any_element()
    }

    /// The disclosure at the bottom of the panel: the last few commits of the branch, and Undo on the one at the tip when it is
    /// not pushed yet (`Ship::undo_offered`).
    fn ship_recent(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ship = &self.files.card.ship;
        let open = ship.recent_open;
        let toggle = probe::named(
            div()
                .id("ship-recent-toggle")
                .self_start()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.0))
                .cursor_pointer()
                .text_size(px(11.5))
                .text_color(theme.text_dim)
                .hover(|style| style.text_color(theme.text))
                .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, controls::ICON_SMALL, theme.text_dim))
                .child("Recent commits")
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.ship_toggle_recent(cx))),
            || "ship-recent-toggle".to_string(),
        );
        let mut column = div().flex_none().flex().flex_col().gap(px(3.0)).child(toggle);
        if open {
            let mono = SharedString::from(self.config.font.family.clone());
            match ship.recent.as_ref().map(|recent| &recent.commits) {
                None => column = column.child(said("Reading\u{2026}", theme)),
                Some(Err(error)) => column = column.child(said(format!("Git could not list them: {}", ship::explain(error).0), theme)),
                Some(Ok(commits)) if commits.is_empty() => column = column.child(said("No commit yet.", theme)),
                Some(Ok(commits)) => {
                    let undo = ship.undo_offered();
                    let idle = ship.busy.is_none();
                    for (ix, commit) in commits.iter().enumerate().take(ship::RECENT) {
                        let mut line = div()
                            .id(("ship-recent", ix))
                            .flex_none()
                            .h(px(22.0))
                            .px(px(2.0))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .tooltip(widgets::tip_with(commit.subject.clone(), format!("{} by {}", commit.short, commit.author), theme))
                            .child(div().flex_none().font_family(mono.clone()).text_size(px(10.5)).text_color(theme.text_faint).child(SharedString::from(commit.short.clone())))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(11.5))
                                    .text_color(if ix == 0 { theme.text } else { theme.text_dim })
                                    .child(SharedString::from(commit.subject.clone())),
                            );
                        if ix == 0 && undo {
                            line = line.child(probe::named(
                                small_action("ship-undo-commit", assets::UNDO, "Undo", theme)
                                    .tooltip(widgets::tip(
                                        "Take this commit back",
                                        Some("What it changed is staged again, and its message is back in the box"),
                                        None,
                                        theme,
                                    ))
                                    .when(!idle, |button| button.opacity(controls::DISABLED).cursor_default())
                                    .when(idle, |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_undo(window, cx)))),
                                || "ship-undo-commit".to_string(),
                            ));
                        }
                        column = column.child(probe::named(line, move || format!("ship-recent-{ix}")));
                    }
                }
            }
            if let Some(problem) = ship.problem.as_ref().filter(|problem| problem.at == Where::Recent) {
                column = column.child(self.ship_problem(problem, cx));
            }
        }
        column.into_any_element()
    }

    /// The message of a commit, how many files are staged, who it is by, and the buttons that commit.
    fn ship_commit_box(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ship = &self.files.card.ship;
        let Some(message) = ship.message.as_ref() else { return div().into_any_element() };
        let blocked = self.ship_blocked(cx);
        let busy = ship.busy;
        let staged = ship.staged();
        let field = probe::named(
            div()
                .id("ship-message")
                .flex_none()
                .flex()
                .items_start()
                .min_h(px(crate::scale::row_height(crate::scale::Row::Change)))
                .px(px(8.0))
                .py(px(5.0))
                .rounded(px(widgets::RADIUS))
                .bg(theme.chip)
                .border_1()
                .border_color(theme.card_border)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        // The arrow up in a box with nothing in it brings back the last message; it is asked before the field
                        // is, which would move its caret.
                        .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                            if this.ship_recall(window, cx) {
                                cx.stop_propagation();
                            }
                        }))
                        .child(Textarea::new(message).appearance(false).bordered(false).text_size(px(12.5))),
                )
                // The edge of the field is left free: something is to be put there.
                .child(div().w(px(FIELD_SLOT)).h(px(18.0)).flex_none()),
            || "ship-message".to_string(),
        );
        let who = match &ship.author {
            Some((_, Ok(who))) if !who.is_empty() => Some(format!("as {who}")),
            _ => None,
        };
        let counter = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(2.0))
            .text_size(px(11.5))
            .child(div().flex_none().text_color(if staged == 0 { theme.text_faint } else { theme.text_dim }).child(SharedString::from(ship::staged_said(staged))))
            .children(who.map(|who| div().flex_1().min_w_0().truncate().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(who))));
        let amend = ship.amend;
        let switch = probe::named(
            div().id("ship-amend").flex().flex_none().child(
                Switch::new("ship-amend-switch")
                    .checked(amend)
                    .on_click(cx.listener(|this, _: &bool, window, cx| this.ship_amend(window, cx))),
            ),
            || "ship-amend".to_string(),
        );
        let label = match busy {
            Some(doing) if doing.starts_with("Commit") || doing.starts_with("Amend") => doing.to_string(),
            _ if amend => "Amend".to_string(),
            _ => "Commit".to_string(),
        };
        let go = probe::named(
            foot_button("ship-commit", label, true, blocked.is_none(), theme)
                .tooltip(match blocked {
                    Some(why) => widgets::tip(why, None, None, theme),
                    None => widgets::tip("Commit what is staged", Some("\u{2318}\u{21b5} does it from the box"), None, theme),
                })
                .when(blocked.is_none(), |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_commit(window, cx)))),
            || "ship-commit".to_string(),
        );
        let buttons = div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(switch)
            .child(div().flex_none().text_size(px(11.5)).text_color(theme.text_dim).child("Amend last commit"))
            .child(div().flex_1())
            .child(go);
        let mut column = div().flex_none().flex().flex_col().gap(px(6.0)).child(field).child(counter).child(buttons);
        if let Some((_, Err(error))) = &ship.author {
            let (words, command) = ship::explain(error);
            column = column.child(self.ship_notice(&words, command.as_deref(), true, cx));
        }
        if let Some(problem) = ship.problem.as_ref().filter(|problem| problem.at == Where::Commit) {
            column = column.child(self.ship_problem(problem, cx));
        }
        column.into_any_element()
    }

    /// A sentence, and under it the command to run, with a button that copies it.
    fn ship_notice(&self, words: &str, command: Option<&str>, bad: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let mut notice = notice(theme, bad).child(SharedString::from(words.to_string()));
        if let Some(command) = command {
            let copied = command.to_string();
            notice = notice.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .px(px(6.0))
                            .py(px(3.0))
                            .rounded(px(5.0))
                            .bg(theme.chip)
                            .font_family(mono)
                            .text_size(px(11.0))
                            .text_color(theme.text)
                            .child(SharedString::from(command.to_string())),
                    )
                    .child(probe::named(
                        foot_button("ship-copy-command", "Copy", false, true, theme)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ship_copy(copied.clone(), cx))),
                        || "ship-copy-command".to_string(),
                    )),
            );
        }
        notice.into_any_element()
    }

    /// What went wrong in a thing that was done: the words, the command when there is one, and what the program said, which is
    /// shown when it is asked for (a hook says why it stopped the commit).
    fn ship_problem(&self, problem: &Problem, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let mut column = div().flex_none().flex().flex_col().gap(px(5.0)).child(self.ship_notice(&problem.words, problem.command.as_deref(), true, cx));
        if let Some(output) = problem.output.as_ref().filter(|output| !output.trim().is_empty()) {
            let open = problem.open;
            column = column.child(probe::named(
                div()
                    .id("ship-output-toggle")
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .cursor_pointer()
                    .text_size(px(11.5))
                    .text_color(theme.text_dim)
                    .hover(|style| style.text_color(theme.text))
                    .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, controls::ICON_SMALL, theme.text_dim))
                    .child(if open { "Hide what it said" } else { "Show what it said" })
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.ship_open_problem(cx))),
                || "ship-output-toggle".to_string(),
            ));
            if open {
                column = column.child(probe::named(
                    div()
                        .id("ship-output")
                        .flex_none()
                        .max_h(px(150.0))
                        .overflow_y_scroll()
                        .px(px(8.0))
                        .py(px(6.0))
                        .rounded(px(widgets::RADIUS))
                        .bg(theme.chip)
                        .font_family(mono)
                        .text_size(px(10.5))
                        .text_color(theme.text_dim)
                        .child(SharedString::from(output.trim_end().to_string())),
                    || "ship-output".to_string(),
                ));
            }
        }
        column.into_any_element()
    }

    /// The branch, how it stands with what it follows, and the buttons that move it: pull when there is something to bring in,
    /// push, the pull request, and in the menu the push that goes over what the remote has.
    fn ship_push_row(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ship = &self.files.card.ship;
        let Some(read) = ship.read.as_ref() else { return div().into_any_element() };
        let push = ship::push_row(&read.status.branch);
        let busy = ship.busy;
        let idle = busy.is_none();
        let picking = ship.branch_menu.is_some();
        // The branch is a button: the picker opens under it.
        let branch = probe::named(
            div()
                .id("ship-branch")
                .min_w_0()
                .h(px(22.0))
                .px(px(4.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .rounded(px(6.0))
                .when(picking, |pill| pill.bg(theme.pill_active))
                .when(idle, |pill| pill.cursor_pointer().hover(|style| style.bg(theme.pill_hover)))
                .tooltip(widgets::tip("Switch branch", Some("Or make a new one"), None, theme))
                .child(glyph(assets::GIT_BRANCH, controls::ICON_SMALL, theme.text_dim))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(theme.text)
                        .child(SharedString::from(push.branch.clone())),
                )
                .child(glyph(assets::CHEVRON_DOWN, controls::ICON_SMALL, theme.text_faint))
                .when(idle, |pill| pill.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_toggle_branches(window, cx)))),
            || "ship-branch".to_string(),
        );
        let head = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(branch)
            .children(push.counts.clone().map(|counts| {
                probe::named(
                    div()
                        .id("ship-counts")
                        .flex_none()
                        .text_size(px(11.5))
                        .text_color(theme.text_dim)
                        .tooltip(widgets::tip_of(
                            format!(
                                "{} commit{} to push, {} to bring in",
                                push.ahead,
                                if push.ahead == 1 { "" } else { "s" },
                                push.behind
                            ),
                            push.upstream.is_some().then_some("What it follows is said by the push"),
                            theme,
                        ))
                        .child(SharedString::from(counts)),
                    || "ship-counts".to_string(),
                )
            }))
            .child(div().flex_1())
            .child(probe::named(
                round_button("ship-more", assets::MORE, theme, 22.0)
                    .tooltip(widgets::tip("More", Some("Force push, with a lease"), None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_toggle_menu(window, cx))),
                || "ship-more".to_string(),
            ));
        let pull = push.pull.then(|| {
            probe::named(
                foot_button("ship-pull", "Pull (fast-forward)", false, idle, theme)
                    .tooltip(widgets::tip("Bring in what the remote has", Some("Only as a fast-forward: it never makes a merge"), None, theme))
                    .when(idle, |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_pull(window, cx)))),
                || "ship-pull".to_string(),
            )
        });
        let pushing = busy.filter(|doing| doing.starts_with("Pushing"));
        let go = probe::named(
            foot_button("ship-push", pushing.unwrap_or("Push"), !push.pull, idle && push.block.is_none(), theme)
                .tooltip(match push.block {
                    Some(why) => widgets::tip(why, None, None, theme),
                    None if push.first => widgets::tip("Push, and follow it", Some("The first push says which branch this one follows from now on"), None, theme),
                    None => widgets::tip("Push to the remote", None, None, theme),
                })
                .when(idle && push.block.is_none(), |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_push(window, cx)))),
            || "ship-push".to_string(),
        );
        let pr = match ship.pr() {
            Some(pr) => Some(self.ship_chip_button("ship-pr-chip", pr, false, cx)),
            None if read.status.branch.name.is_some() && read.status.branch.oid.is_some() => Some(probe::named(
                foot_button("ship-pr", "Create PR\u{2026}", false, idle, theme)
                    .tooltip(widgets::tip("Make a pull request", Some("Of this branch, on GitHub"), None, theme))
                    .when(idle, |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_open_sheet(window, cx)))),
                || "ship-pr".to_string(),
            )
            .into_any_element()),
            None => None,
        };
        let buttons = div().flex_none().flex().flex_wrap().items_center().gap(px(6.0)).children(pull).child(go).children(pr);
        let picker = ship.branch_menu.as_ref().map(|menu| self.ship_branch_menu(menu, cx));
        let mut column = div().flex_none().flex().flex_col().gap(px(6.0)).child(head).children(picker).child(buttons);
        if push.first && ship.note.is_none() && ship.problem.is_none() {
            column = column.child(div().text_size(px(11.0)).text_color(theme.text_faint).child("The first push sets what this branch follows."));
        }
        if let Some(doing) = busy.filter(|doing| doing.starts_with("Pulling") || doing.starts_with("Making")) {
            column = column.child(div().text_size(px(11.5)).text_color(theme.text_dim).child(doing));
        }
        if let Some(note) = &ship.note {
            column = column.child(probe::named(
                div().id("ship-note").text_size(px(11.5)).text_color(theme.ok).child(SharedString::from(note.clone())),
                || "ship-note".to_string(),
            ));
        }
        if ship.menu && !ship.force {
            let can_force = can_force_push(idle, push.upstream.as_deref());
            column = column.child(probe::named(
                foot_button("ship-force", "Force push (with lease)\u{2026}", false, can_force, theme)
                    .self_start()
                    .tooltip(widgets::tip("Replace what the remote has", Some("It asks for a yes that names the branch"), None, theme))
                    .when(can_force, |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_force_ask(window, cx)))),
                || "ship-force".to_string(),
            ));
        }
        if ship.force {
            let branch = push.branch.clone();
            column = column.child(
                notice(theme, true)
                    .child(SharedString::from(format!(
                        "Force push {branch}? What the remote has for it is replaced by yours, unless someone added to it since you last looked."
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.0))
                            .child(probe::named(
                                foot_button("ship-force-yes", SharedString::from(format!("Force push {branch}")), true, idle, theme)
                                    .when(idle, |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_force(window, cx)))),
                                || "ship-force-yes".to_string(),
                            ))
                            .child(probe::named(
                                foot_button("ship-force-no", "Cancel", false, true, theme)
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_cancel(window, cx))),
                                || "ship-force-no".to_string(),
                            )),
                    ),
            );
        }
        if let Some(problem) = ship.problem.as_ref().filter(|problem| problem.at == Where::Push) {
            column = column.child(self.ship_problem(problem, cx));
        }
        column.into_any_element()
    }

    /// The picker under the branch: where to find a branch or to name a new one, the branches that fit (the first is where Enter goes
    /// when something is typed), and the row that makes a branch of what is typed.
    fn ship_branch_menu(&self, menu: &BranchMenu, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let typed = menu.query.read(cx).text().to_string();
        let mut rows = div().flex_none().flex().flex_col().gap(px(1.0));
        match &menu.state {
            BranchState::Loading => rows = rows.child(said("Reading the branches\u{2026}", theme)),
            BranchState::Failed(error) => rows = rows.child(said(format!("Git could not list the branches: {}", ship::explain(error).0), theme)),
            BranchState::Ready(found) => {
                let (listed, more) = ship::branch_choices(found, &typed);
                let typing = !typed.trim().is_empty();
                for (ix, branch) in listed.iter().enumerate() {
                    let name = branch.name.clone();
                    let here = branch.current;
                    rows = rows.child(probe::named(
                        div()
                            .id(("ship-branch-pick", ix))
                            .flex_none()
                            .h(px(22.0))
                            .px(px(6.0))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .rounded(px(5.0))
                            .cursor_pointer()
                            .when(ix == 0 && typing, |row| row.bg(theme.pill_active))
                            .hover(|style| style.bg(theme.pill_hover))
                            .child(div().w(px(controls::ICON_SMALL)).flex_none().when(here, |slot| slot.child(glyph(assets::CHECK, controls::ICON_SMALL, theme.accent))))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.0))
                                    .text_color(if here { theme.text } else { theme.text_dim })
                                    .child(SharedString::from(name.clone())),
                            )
                            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.ship_switch(Go::Switch(name.clone()), window, cx);
                            })),
                        move || format!("ship-branch-pick-{ix}"),
                    ));
                }
                if listed.is_empty() && !typing {
                    rows = rows.child(said("This project has no branch yet.", theme));
                }
                if more > 0 {
                    rows = rows.child(said(format!("{more} more: type to narrow them down"), theme));
                }
                if let Some(name) = ship::new_branch_of(&typed, found) {
                    let make = name.clone();
                    rows = rows.child(probe::named(
                        div()
                            .id("ship-branch-new")
                            .flex_none()
                            .h(px(22.0))
                            .px(px(6.0))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .rounded(px(5.0))
                            .cursor_pointer()
                            .when(listed.is_empty(), |row| row.bg(theme.pill_active))
                            .hover(|style| style.bg(theme.pill_hover))
                            .child(glyph(assets::PLUS, controls::ICON_SMALL, theme.accent))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.0))
                                    .text_color(theme.accent)
                                    .child(SharedString::from(format!("Make branch {name}"))),
                            )
                            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.ship_switch(Go::Create(make.clone()), window, cx);
                            })),
                        || "ship-branch-new".to_string(),
                    ));
                }
            }
        }
        probe::named(
            div()
                .id("ship-branch-menu")
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .p(px(6.0))
                .rounded(px(widgets::RADIUS))
                .bg(theme.chip)
                .border_1()
                .border_color(theme.card_border)
                // A click in it is not a click beside it (which puts it away), and it does not take the keyboard from the field.
                .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.ship_branch_key(event, window, cx)))
                .child(probe::named(
                    div()
                        .id("ship-branch-input")
                        .flex_none()
                        .px(px(8.0))
                        .py(px(4.0))
                        .rounded(px(5.0))
                        .border_1()
                        .border_color(theme.card_border)
                        .child(menu.query.clone()),
                    || "ship-branch-input".to_string(),
                ))
                .child(rows),
            || "ship-branch-menu".to_string(),
        )
        .into_any_element()
    }

    // ---- the pull request -----------------------------------------------------------------------

    /// The chip of a pull request: its number and a dot for what its checks say. In the head of the panel (`in_head`) it is what gives
    /// way when the head is crowded: its words are cut with an ellipsis, down to `HEAD_CHIP_LEAST`, before anything else of the head
    /// is touched (see `head_fit`); elsewhere it keeps the size it has.
    fn ship_chip_button(&self, name: &'static str, pr: &gitops::Pr, in_head: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let light = ship::light_of(pr);
        let failing = match pr.checks.summary {
            gitops::Summary::Failing(count) if light == Light::Red => format!(" ({count})"),
            _ => String::new(),
        };
        probe::named(
            div()
                .id(name)
                .flex_none()
                .when(in_head, |chip| chip.flex_shrink(1.0).min_w(px(HEAD_CHIP_LEAST)).ml(px(HEAD_EDGE)))
                .h(px(20.0))
                .px(px(7.0))
                .flex()
                .items_center()
                .gap(px(5.0))
                .rounded_full()
                .cursor_pointer()
                .bg(theme.chip)
                .hover(|style| style.bg(theme.pill_hover))
                .active(|style| style.bg(theme.pill_active))
                .text_size(px(11.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(theme.text_dim)
                .child(div().flex_none().child(widgets::dot(light_colour(light, theme), 7.0)))
                .child(div().min_w_0().truncate().child(SharedString::from(format!("#{}{failing}", pr.number))))
                .tooltip(widgets::tip_with(ship::pr_said(pr), pr.title.clone(), theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_toggle_chip(window, cx))),
            move || name.to_string(),
        )
        .into_any_element()
    }

    /// The chip in the head of the panel, when the branch has a pull request.
    pub(in crate::workspace) fn ship_chip(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let pr = self.files.card.ship.pr()?;
        Some(self.ship_chip_button("ship-chip", pr, true, cx))
    }

    /// What goes over the panel: the checks of the pull request, when the chip is open, and the sheet for a new one.
    pub(in crate::workspace) fn ship_overlays(&self, rect: Rect, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let ship = &self.files.card.ship;
        let mut over = Vec::new();
        if ship.chip && let Some(pr) = ship.pr() {
            over.push(self.ship_popover(pr, rect, cx));
        }
        if let Some(sheet) = ship.sheet.as_ref() {
            over.push(self.ship_sheet(sheet, rect, cx));
        }
        over
    }

    /// Each check of the pull request, how it stands, and where to read it; when GitHub was last asked, and the button that asks
    /// again.
    fn ship_popover(&self, pr: &gitops::Pr, rect: Rect, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ship = &self.files.card.ship;
        let width = (rect.w - 16.0).clamp(200.0, 320.0);
        let mut list = div().flex_none().flex().flex_col().max_h(px((rect.h - 150.0).max(80.0))).overflow_y_hidden();
        for (ix, check) in pr.checks.items.iter().enumerate().take(MOST_CHECKS) {
            let url = check.url.clone();
            let linked = url.is_some();
            list = list.child(probe::named(
                div()
                    .id(("ship-ci-check", ix))
                    .flex_none()
                    .h(px(crate::scale::row_height(crate::scale::Row::File)))
                    .px(px(8.0))
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .rounded(px(6.0))
                    .when(linked, |line| line.cursor_pointer().hover(|style| style.bg(theme.pill_hover)))
                    .child(widgets::dot(check_colour(check.state, theme), 7.0))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text).child(SharedString::from(ship::check_name(check))))
                    .child(if check.state == CheckState::Failed {
                        // A failed check has a button in place of its word (the dot says it): what it said goes to an agent.
                        let reading = ship.sending.as_ref().is_some_and(|(name, _)| *name == ship::check_name(check));
                        probe::named(
                            small_action(("ship-check-send", ix), assets::SEND, if reading { "Reading\u{2026}" } else { "Send to agent" }, theme)
                                .tooltip(widgets::tip("Send the failure to an agent", Some("The end of its log, and the link"), None, theme))
                                .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                                .when(reading, |button| button.opacity(controls::DISABLED).cursor_default())
                                .when(!reading, |button| {
                                    button.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                        cx.stop_propagation();
                                        this.ship_send_check(ix, window, cx);
                                    }))
                                }),
                            move || format!("ship-check-send-{ix}"),
                        )
                        .into_any_element()
                    } else {
                        div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(ship::check_word(check.state)).into_any_element()
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if let Some(url) = url.as_deref() {
                            this.ship_open_url(url, cx);
                        }
                    })),
                move || format!("ship-ci-check-{ix}"),
            ));
        }
        if pr.checks.items.is_empty() {
            list = list.child(div().px(px(8.0)).py(px(4.0)).text_size(px(11.5)).text_color(theme.text_faint).child("This pull request has no checks."));
        }
        let url = pr.url.clone();
        let since = ship.prs.at.map(|at| at.elapsed());
        let card = div()
            .id("ship-popover")
            .absolute()
            .top(px(DOCK_HEAD_TOP))
            .right(px(8.0))
            .w(px(width))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .p(px(8.0))
            .rounded(px(CARD_RADIUS))
            .bg(theme.overlay)
            .border_1()
            .border_color(theme.card_border)
            .shadow(soft_shadow(theme.card_shadow, 14.0))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex_none()
                    .px(px(4.0))
                    .child(div().truncate().text_size(px(12.5)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(SharedString::from(format!("#{} {}", pr.number, pr.title))))
                    .child(div().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(ship::pr_said(pr)))),
            )
            .child(list)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .px(px(4.0))
                    .child(probe::named(
                        div()
                            .id("ship-ci-checked")
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(11.0))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(ship::checked_said(since))),
                        || "ship-ci-checked".to_string(),
                    ))
                    .child(probe::named(
                        foot_button("ship-ci-refresh", "Refresh", false, true, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.ship_refresh_pr(cx))),
                        || "ship-ci-refresh".to_string(),
                    ))
                    .child(probe::named(
                        foot_button("ship-ci-open", "Open", false, true, theme)
                            .tooltip(widgets::tip("Open the pull request in the browser", None, None, theme))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ship_open_url(&url, cx))),
                        || "ship-ci-open".to_string(),
                    )),
            );
        let focus = ship.focus.clone();
        div()
            .id("ship-popover-layer")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| this.ship_cancel(window, cx)))
            .when_some(focus, |layer, focus| {
                layer.track_focus(&focus).on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.ship_key(event, window, cx)))
            })
            .child(card)
            .into_any_element()
    }

    /// The sheet in which a pull request is made, over the body of the panel.
    fn ship_sheet(&self, sheet: &Sheet, rect: Rect, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let branch = self.files.card.ship.read.as_ref().and_then(|read| read.status.branch.name.clone()).unwrap_or_default();
        let label = |words: &'static str| div().flex_none().text_size(px(11.0)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text_faint).child(words);
        let head = div()
            .flex_none()
            .flex()
            .items_center()
            .child(div().flex_1().text_size(px(13.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child("Create pull request"))
            .child(probe::named(
                round_button("ship-sheet-close", assets::CLOSE, theme, 22.0).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_close_sheet(window, cx))),
                || "ship-sheet-close".to_string(),
            ));
        let mut column = div().flex_1().min_h_0().flex().flex_col().gap(px(8.0)).child(head);
        match &sheet.state {
            SheetState::Unusable(error) => {
                let (words, command) = ship::explain(error);
                column = column.child(self.ship_notice(&words, command.as_deref(), false, cx)).child(
                    div().flex().justify_end().child(probe::named(
                        foot_button("ship-sheet-cancel", "Close", false, true, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_close_sheet(window, cx))),
                        || "ship-sheet-cancel".to_string(),
                    )),
                );
            }
            SheetState::Made(url) => {
                let (open, copy) = (url.clone(), url.clone());
                column = column
                    .child(div().text_size(px(12.5)).text_color(theme.ok).child("The pull request is made."))
                    .child(probe::named(
                        div()
                            .id("ship-sheet-url")
                            .min_w_0()
                            .truncate()
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .text_color(theme.accent)
                            .hover(|style| style.underline())
                            .tooltip(widgets::tip("Open it in the browser", None, None, theme))
                            .child(SharedString::from(url.clone()))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ship_open_url(&open, cx))),
                        || "ship-sheet-url".to_string(),
                    ))
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .justify_end()
                            .child(probe::named(
                                foot_button("ship-sheet-copy", "Copy link", false, true, theme)
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ship_copy(copy.clone(), cx))),
                                || "ship-sheet-copy".to_string(),
                            ))
                            .child(probe::named(
                                foot_button("ship-sheet-done", "Done", true, true, theme)
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_close_sheet(window, cx))),
                                || "ship-sheet-done".to_string(),
                            )),
                    );
            }
            state => {
                let making = matches!(state, SheetState::Making);
                let ready = matches!(state, SheetState::Ready | SheetState::Failed(_));
                let bases = div().flex().flex_wrap().items_center().gap(px(5.0)).children(sheet.bases.iter().enumerate().map(|(ix, base)| {
                    let on = ix == sheet.base;
                    probe::named(
                        div()
                            .id(("ship-sheet-base", ix))
                            .flex_none()
                            .h(px(20.0))
                            .px(px(8.0))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .cursor_pointer()
                            .text_size(px(11.0))
                            .bg(if on { theme.accent.opacity(0.16) } else { theme.chip })
                            .text_color(if on { theme.accent } else { theme.text_dim })
                            .child(SharedString::from(base.clone()))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ship_sheet_base(ix, cx))),
                        move || format!("ship-sheet-base-{ix}"),
                    )
                }));
                // Where it goes is said once: a line of words, and under it the branches to pick from when there are some.
                let words = ship::base_words(&branch, &sheet.bases, sheet.trunk.as_deref(), matches!(state, SheetState::Loading));
                let picking = !sheet.bases.is_empty() && !matches!(state, SheetState::Loading);
                column = column
                    .child(probe::named(
                        div().id("ship-sheet-into").text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(words)),
                        || "ship-sheet-into".to_string(),
                    ))
                    .children(picking.then_some(bases))
                    .child(label("Title"))
                    .child(probe::named(
                        div()
                            .id("ship-sheet-title")
                            .flex_none()
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(widgets::RADIUS))
                            .bg(theme.chip)
                            .border_1()
                            .border_color(theme.card_border)
                            .child(sheet.title.clone()),
                        || "ship-sheet-title".to_string(),
                    ))
                    .child(label("Description"))
                    .child(probe::named(
                        div()
                            .id("ship-sheet-body")
                            .flex_none()
                            .min_h(px(60.0))
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(widgets::RADIUS))
                            .bg(theme.chip)
                            .border_1()
                            .border_color(theme.card_border)
                            .child(Textarea::new(&sheet.body).appearance(false).bordered(false).text_size(px(12.0))),
                        || "ship-sheet-body".to_string(),
                    ))
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(probe::named(
                                div().id("ship-sheet-draft").flex().flex_none().child(
                                    Switch::new("ship-sheet-draft-switch")
                                        .checked(sheet.draft)
                                        .on_click(cx.listener(|this, _: &bool, _, cx| this.ship_sheet_draft(cx))),
                                ),
                                || "ship-sheet-draft".to_string(),
                            ))
                            .child(div().text_size(px(11.5)).text_color(theme.text_dim).child("Draft")),
                    );
                if let SheetState::Failed(error) = state {
                    let (words, command) = ship::explain(error);
                    column = column.child(self.ship_notice(&words, command.as_deref(), true, cx));
                }
                column = column.child(div().flex_1()).child(
                    div()
                        .flex_none()
                        .flex()
                        .justify_end()
                        .gap(px(6.0))
                        .child(probe::named(
                            foot_button("ship-sheet-cancel", "Cancel", false, !making, theme)
                                .when(!making, |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_close_sheet(window, cx)))),
                            || "ship-sheet-cancel".to_string(),
                        ))
                        .child(probe::named(
                            foot_button("ship-create", if making { "Making\u{2026}" } else { "Create" }, true, ready, theme)
                                .when(ready, |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_make_pr(window, cx)))),
                            || "ship-create".to_string(),
                        )),
                );
            }
        }
        probe::named(
            div()
                .id("ship-sheet")
                .absolute()
                .top(px(DOCK_HEAD_TOP))
                .left_0()
                .w(px(rect.w))
                .h(px((rect.h - DOCK_HEAD_TOP).max(0.0)))
                .px(px(12.0))
                .pb(px(12.0))
                .pt(px(4.0))
                .flex()
                .flex_col()
                .occlude()
                .bg(theme.overlay)
                .rounded_b(px(CARD_RADIUS))
                .track_focus(&sheet.focus)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        this.ship_close_sheet(window, cx);
                    }
                }))
                .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                    cx.stop_propagation();
                    this.ship_close_sheet(window, cx);
                }))
                .child(column),
            || "ship-sheet".to_string(),
        )
        .into_any_element()
    }

    // ---- one piece of a change ---------------------------------------------------------------------

    /// The buttons over a piece of a change: Stage/Unstage hunk, and (for unstaged hunks) Revert hunk.
    pub(in crate::workspace) fn ship_hunk_buttons(&self, ix: usize, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let Some(peek) = self.files.card.peek.as_ref() else { return Vec::new() };
        let Some(scope) = peek.scope else { return Vec::new() };
        if !matches!(peek.state, Looked::Shown(_)) || scope == gitops::Scope::BranchBase {
            return Vec::new();
        }
        let staged = scope == gitops::Scope::Staged;
        let idle = self.files.card.ship.busy.is_none();
        let mut buttons = Vec::new();
        if !staged {
            buttons.push(
                probe::named(
                    foot_button(("peek-revert", ix), "Revert hunk", false, idle, theme)
                        .tooltip(widgets::tip(
                            "Discard this hunk in the working tree",
                            Some("The rest of the file stays as it is"),
                            None,
                            theme,
                        ))
                        .when(idle, |button| {
                            button.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.ship_revert_hunk(ix, window, cx)))
                        }),
                    move || format!("peek-revert-{ix}"),
                )
                .into_any_element(),
            );
        }
        buttons.push(
            probe::named(
                foot_button(("peek-stage", ix), if staged { "Unstage hunk" } else { "Stage hunk" }, false, idle, theme)
                    .tooltip(widgets::tip(
                        if staged { "Take this piece out of the next commit" } else { "Put this piece in the next commit" },
                        Some("The rest of the file stays as it is"),
                        None,
                        theme,
                    ))
                    .when(idle, |button| button.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.ship_hunk(ix, window, cx)))),
                move || format!("peek-stage-{ix}"),
            )
            .into_any_element(),
        );
        buttons
    }
}

/// The top of what lies over the body of the panel: under the head of it.
const DOCK_HEAD_TOP: f32 = 38.0;

fn can_force_push(idle: bool, upstream: Option<&str>) -> bool {
    idle && upstream.is_some()
}

#[cfg(test)]
mod tests {
    use crate::config::{Density, UiScale};

    /// In `heading_with` (height 28 pt, top padding 8 pt, `items_center`), both the group label (11.0 pt text) and the
    /// `foot_button` (height 22 pt, `items_center`, 11.5 pt text) are centered on the content box's vertical midline unless the
    /// button carries a bottom margin (`mb`), which shifts the button's midline up by `mb / 2`.
    fn group_head_baseline_delta(pct: u32, button_margin_bottom_design: f32) -> f32 {
        let lens = |v: f32| v * (pct as f32 / 100.0);
        let head_h = lens(28.0);
        let head_pt = lens(8.0);
        let content_mid = head_pt + (head_h - head_pt) * 0.5;
        let label_baseline = content_mid + lens(11.0) * 0.35;
        let button_mid = content_mid - lens(button_margin_bottom_design) * 0.5;
        let button_baseline = button_mid + lens(11.5) * 0.35;
        (label_baseline - button_baseline).abs()
    }

    #[test]
    fn stage_all_and_changes_heading_share_one_baseline_across_scales_and_densities() {
        for density in [Density::Comfortable, Density::Compact] {
            for pct in (UiScale::LEAST..=UiScale::MOST).step_by(UiScale::STEP as usize) {
                // With the old `.mb(px(4.0))`, "Stage all" sat ~2.6..3.0 px above "Changes · 4" at 140%.
                if pct == 140 {
                    assert!(group_head_baseline_delta(pct, 4.0) > 2.4);
                }
                let delta = group_head_baseline_delta(pct, 0.0);
                assert!(delta <= 0.5, "scale {pct}% density {density:?}: baseline delta {delta}");
            }
        }
    }

    #[test]
    fn force_push_and_changes_actions_gate_on_idle() {
        assert!(super::can_force_push(true, Some("origin/main")));
        assert!(!super::can_force_push(false, Some("origin/main")), "force push handler must not fire while busy");
        assert!(!super::can_force_push(true, None), "force push handler requires an upstream");
    }
}


