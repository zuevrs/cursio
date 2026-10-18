use super::*;

impl ChatView {
    // ---- the line under the messages

    /// The plan of the turn, pinned over the field while the agent is at it and it has steps to take (`chat_tools::strip`), and only while the
    /// card of the plan in the conversation is out of sight (`strip_wants`): how far it has come and which step is at work, in a line, that
    /// opens to all of it (`rich::plan_strip`). It is gone when the plan is done, the card says how it came out.
    pub(super) fn plan_strip(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let found = self.terminal.read(cx).chat().and_then(|log| {
            let strip = chat_tools::strip(&log.items, log.working.is_some())?;
            match log.items.get(strip.item) {
                Some(Item::Plan(steps)) => Some((strip, steps.clone())),
                _ => None,
            }
        });
        let wanted = found.as_ref().is_some_and(|(strip, _)| {
            let card_in_view = self.spans.borrow_mut().watch(strip.item);
            strip::strip_wants(card_in_view, true, false).plan
        });
        let Some((strip, steps)) = found.filter(|_| wanted) else {
            forget_named("plan-strip");
            forget_named("plan-toggle");
            return None;
        };
        Some(rich::plan_strip(&strip, &steps, self.strip_open, self.theme, &cx.entity().downgrade()))
    }

    /// Opens the plan over the field to all its steps, or shuts it to a line. What was chosen stays for this conversation.
    pub(super) fn toggle_strip(&mut self, cx: &mut Context<Self>) {
        self.strip_open = !self.strip_open;
        if self.terminal.read(cx).chat().is_some_and(|log| !log.todos.is_empty()) {
            self.set_todos_open(!self.todos_open);
        }
        cx.notify();
    }

    /// Toggles the Phases & Todos drawer (`chat-todos-drawer`) between expanded and collapsed.
    pub(crate) fn toggle_todos(&mut self, cx: &mut Context<Self>) {
        self.set_todos_open(!self.todos_open);
        cx.notify();
    }

    /// Opens or shuts the drawer of to-dos. Where motion is wanted a drawer that shuts keeps its body for as long as the move takes, so
    /// that the body can go the way it came (the drawer is looked at as a disclosure, see `todos_drawer`).
    pub(super) fn set_todos_open(&mut self, open: bool) {
        self.moves.get_mut().touched("todos", widgets::now());
        self.todos_open = open;
    }

    /// Toggles the Subagents Roster (`chat-subagents-roster`) between expanded and collapsed.
    pub(crate) fn toggle_subagents(&mut self, cx: &mut Context<Self>) {
        self.subagents_open = !self.subagents_open;
        cx.notify();
    }

    /// Sends a steer prompt for a running subagent (`chat-subagent-steer-{id}`) or prefills the composer draft.
    pub(crate) fn steer_subagent(&mut self, id: String, agent: String, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.composer.read(cx).value().trim().to_string();
        if draft.is_empty() {
            let prompt = format!("Steer {agent}#{id}: ");
            self.add_text(&prompt, window, cx);
            let _ = self.terminal.read(cx).send_chat(&chat::Input::Say {
                text: format!("Steer {agent}#{id}"),
                files: Vec::new(),
            });
            self.terminal.update(cx, |terminal, cx| terminal.note(&format!("Steering subagent {agent}#{id}"), cx));
        } else {
            let _ = self.terminal.read(cx).send_chat(&chat::Input::SteerSubagent {
                id: id.clone(),
                message: draft.clone(),
            });
            let prompt = format!("[Steer {agent}#{id}] {draft}");
            let _ = self.terminal.read(cx).send_chat(&chat::Input::Say {
                text: prompt.clone(),
                files: Vec::new(),
            });
            self.terminal.update(cx, |terminal, cx| terminal.note(&prompt, cx));
            self.composer.update(cx, |input, cx| input.set_value("", window, cx));
            self.empty = true;
        }
        cx.notify();
    }

    /// Cancels a running subagent (`chat-subagent-cancel-{id}`) and records a cancellation note.
    pub(crate) fn cancel_subagent(&mut self, id: String, agent: String, cx: &mut Context<Self>) {
        self.cancelled_subagents.insert(id.clone());
        let _ = self.terminal.read(cx).send_chat(&chat::Input::CancelSubagent { id: id.clone() });
        self.terminal.update(cx, |terminal, cx| {
            terminal.note(&format!("Stopped subagent {agent}#{id}"), cx);
        });
        cx.notify();
    }

    /// Sends a goal lifecycle command (`pause`, `resume`, `drop`, `create`) to the agent (`chat-goal-pause`, `chat-goal-resume`, `chat-goal-clear`).
    pub(crate) fn goal_op(&mut self, op: &str, objective: Option<String>, cx: &mut Context<Self>) {
        let _ = self.terminal.read(cx).send_chat(&chat::Input::Goal {
            op: op.to_string(),
            objective,
        });
        cx.notify();
    }

    /// One quiet line above the composer (`chat-goal-line`) when `ChatLog.goal` is `Some`: objective, state, spent tokens/budget/time,
    /// and pause / resume / clear controls.
    pub(super) fn goal_line(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let goal = self.terminal.read(cx).chat().and_then(|log| log.goal.clone())?;
        let theme = self.theme;
        let dim_col = dim(theme);
        let view = cx.entity().downgrade();
        let state_str = if goal.status.is_empty() { "active" } else { goal.status.as_str() };
        let tone = if goal.is_paused() {
            theme.waiting
        } else if goal.is_done() {
            theme.done
        } else {
            theme.text_dim
        };
        let toggle_btn = if goal.is_paused() {
            let v = view.clone();
            Some(named(
                div()
                    .id("chat-goal-resume-btn")
                    .px(px(S1))
                    .py(px(1.0))
                    .rounded(px(crate::design::R_SMALL))
                    .cursor_pointer()
                    .text_color(legible(theme.accent, theme))
                    .hover(|s| s.bg(theme.pill_hover))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        v.update(cx, |this, cx| this.goal_op("resume", None, cx)).ok();
                    })
                    .child("Resume"),
                || "chat-goal-resume".to_string(),
            ))
        } else if !goal.is_done() {
            let v = view.clone();
            Some(named(
                div()
                    .id("chat-goal-pause-btn")
                    .px(px(S1))
                    .py(px(1.0))
                    .rounded(px(crate::design::R_SMALL))
                    .cursor_pointer()
                    .text_color(dim_col)
                    .hover(|s| s.bg(theme.pill_hover).text_color(theme.text))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        v.update(cx, |this, cx| this.goal_op("pause", None, cx)).ok();
                    })
                    .child("Pause"),
                || "chat-goal-pause".to_string(),
            ))
        } else {
            None
        };
        let clear_v = view;
        let clear_btn = named(
            div()
                .id("chat-goal-clear-btn")
                .px(px(S1))
                .py(px(1.0))
                .rounded(px(crate::design::R_SMALL))
                .cursor_pointer()
                .text_color(theme.text_faint)
                .hover(|s| s.bg(theme.pill_hover).text_color(theme.text))
                .on_click(move |_: &ClickEvent, _, cx| {
                    clear_v.update(cx, |this, cx| this.goal_op("drop", None, cx)).ok();
                })
                .child("Clear"),
            || "chat-goal-clear".to_string(),
        );
        Some(
            named(
                div()
                    .w_full()
                    .min_w_0()
                    .mb(px(S1))
                    .px(px(S3))
                    .py(px(4.0))
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .rounded(px(crate::design::R_SMALL))
                    .bg(theme.chip)
                    .text_size(px(META))
                    .child(glyph(assets::ZAP, 12.0, tone))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(SharedString::from(format!("Goal \u{b7} {state_str}"))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(dim_col)
                            .child(SharedString::from(goal.objective.clone())),
                    )
                    .when_some(goal.budget_words(), |this, bw| {
                        this.child(
                            div()
                                .flex_none()
                                .font_family(self.mono.clone())
                                .text_color(theme.text_faint)
                                .child(SharedString::from(bw)),
                        )
                    })
                    .children(toggle_btn)
                    .child(clear_btn),
                || "chat-goal-line".to_string(),
            )
            .into_any_element(),
        )
    }

    /// Collapsible Phases & Todos drawer above the composer (`chat-todos-drawer`) when `ChatLog.todos` is non-empty.
    pub(super) fn todos_drawer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let phases = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| log.todos.clone())
            .unwrap_or_default();
        if phases.is_empty() {
            forget_named("chat-todos-");
            forget_named("chat-todo-");
            return None;
        }
        let moving = self.looked("todos", self.todos_open, widgets::Tempo::DRAWER);
        if !self.todos_open && moving.is_none() {
            forget_named("chat-todo-");
        }
        Some(rich::todos_drawer(&phases, self.todos_open, moving, self.theme, &self.mono, &cx.entity().downgrade()))
    }

    /// Collapsible Subagents Roster bar/popover above the composer (`chat-subagents-pill` / `chat-subagents-roster`) when `ChatLog.subagents` is non-empty.
    pub(super) fn subagents_roster(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let mut agents = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| log.subagents.clone())
            .unwrap_or_default();
        if agents.is_empty() {
            forget_named("chat-subagents-");
            forget_named("chat-subagent-");
            return None;
        }
        for sub in &mut agents {
            if self.cancelled_subagents.contains(&sub.id) {
                sub.status = crate::acp::plan::AgentStatus::Aborted;
                if let Some(glance) = &mut sub.glance {
                    glance.tool = None;
                }
            }
        }
        if !self.subagents_open {
            forget_named("chat-subagents-roster");
            forget_named("chat-subagent-");
        }
        Some(rich::subagents_roster(&agents, self.subagents_open, self.theme, &self.mono, &cx.entity().downgrade()))
    }

    /// Follow-up messages that wait for their turn while the agent works, docked as a top cap of the composer card.
    pub(super) fn queued_strip(&self, rounded_top: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let dim = dim(theme);
        let view = cx.entity().downgrade();
        let rows: Vec<(usize, String, Vec<String>)> = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| {
                if self.render_summary.told == log.told && self.render_summary.len == log.items.len() {
                    self.render_summary.queued_rows.clone()
                } else {
                    log.items
                        .iter()
                        .enumerate()
                        .filter_map(|(ix, item)| match item {
                            Item::User { text, queued: true, files } => Some((log.queue_place(ix), text.clone(), files.clone())),
                            _ => None,
                        })
                        .collect()
                }
            })
            .unwrap_or_default();
        let summaries: Vec<String> = rows.iter().map(|(_, text, files)| queued_summary(text, files.len())).collect();
        let mut gone = self.queue_moves.borrow_mut().look(&summaries, widgets::now(), widgets::moves()).to_vec();
        if rows.is_empty() && gone.is_empty() {
            forget_named("chat-queued-strip");
            return None;
        }
        let total = rows.len();
        let all_gone = rows.is_empty();
        let mut entries: Vec<AnyElement> = rows
            .into_iter()
            .enumerate()
            .map(|(n, (place, text, files))| {
                let summary = queued_summary(&text, files.len());
                let carried = queued_files(&text, files.len());
                let group: SharedString = format!("queued-{n}").into();
                let menu = queue_menu(n, place, total, text.clone(), files, &view);
                // The one next thing, and a menu for the rest, show when the pointer is on the row: at rest a row is the words that wait.
                let ways = div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(S1))
                    .opacity(0.0)
                    .group_hover(group.clone(), |style| style.opacity(1.0))
                    .child(send_now_button(("queue-send-now", n), place, text, theme, &view))
                    .child(named(
                        div().flex_none().child(more_button(("queue-more", n), theme, cx).dropdown_menu_with_anchor(Anchor::BottomRight, menu)),
                        move || format!("queue-more-{n}"),
                    ));
                div()
                    .id(("queued-row", n))
                    .group(group)
                    .w_full()
                    .h(px(QUEUED_ROW))
                    .px(px(S3))
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .text_size(px(META))
                    .text_color(dim)
                    .hover(move |style| style.bg(theme.pill_hover))
                    .child(glyph(assets::STEER, 12.0, theme.text_faint))
                    .child(div().flex_1().min_w_0().truncate().child(SharedString::from(summary)))
                    .children(carried.map(|words| div().flex_none().text_color(theme.text_faint).child(SharedString::from(words))))
                    .child(ways)
                    .into_any_element()
            })
            .collect();
        // A line that left is put back where it stood, to shrink and clear away there while the lines under it come up.
        gone.sort_by_key(|line| line.at);
        for line in &gone {
            let row = motion::gone_row(line, theme);
            entries.insert(line.at.min(entries.len()), row);
        }
        // As wide as the card and of its tone, with no stroke: the strip rounds with the card where nothing is over it, and ends in a line of
        // one point where it meets the card.
        let strip = div()
            .id("chat-queued-strip")
            .w_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .when(rounded_top, |this| this.rounded_t(px(design::R_PANEL)))
            .bg(field_ground(theme))
            .children(entries)
            .child(named(dock_divider(theme), || "chat-queued-divider".to_string()));
        let strip = named(strip, || "chat-queued-strip".to_string());
        // When the last line has left there is nothing for the strip to hold: it clears with it.
        Some(widgets::eased(all_gone, strip, "chat-queued-strip-gone", widgets::Tempo::LEAVE.time, |strip, done| {
            strip.opacity(1.0 - widgets::Tempo::LEAVE.curve.at(done))
        }))
    }

    /// What is going on, as a pill on the top edge of the field: it is starting, it is at work (for how long, and how to stop it), it
    /// waits to be answered, it is over. Nothing when nothing is.
    pub(super) fn edge(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let log = self.terminal.read(cx).chat()?;
        // The pill shrinks, and what does not fit is cut, where the pane is narrow: what is at work gives way to how many agents run and to
        // how to stop (a pill that cannot shrink ran out of the pane's edge). It is the card's own tone, with no stroke: over the pane it
        // stands off it as the card does, and on the card's top edge it is one with the card, a lip on it.
        let pill = named(div().id("chat-edge"), || "chat-edge".to_string())
            .min_w_0()
            .overflow_hidden()
            .h(px(CHIP))
            .px(px(S3))
            .flex()
            .items_center()
            .gap(px(S2))
            .rounded_full()
            .bg(field_ground(theme))
            .text_size(px(META))
            .text_color(dim(theme));
        // A conversation that is over has no field: a band stands in its place and says it (see `chat_states::ended`), and no pill says it twice.
        if log.over {
            return None;
        }
        let term = self.terminal.read(cx);
        if term.reconnecting || term.lost {
            let text = if term.reconnecting { "Reconnecting\u{2026}" } else { "Disconnected" };
            let dot = if term.reconnecting {
                widgets::spinner(12.0, theme.warn, "chat-reconnect-spin")
            } else {
                widgets::dot(theme.danger, 6.0).into_any_element()
            };
            return Some(
                named(pill.child(dot).child(text), || "chat-reconnecting-line".to_string()).into_any_element(),
            );
        }
        // Starting, unless it is the user who is waited for (the way to sign in to the agent is asked before it is up). Where nothing is
        // said yet the conversation itself says it (see `starting_view`).
        let open_ask = if self.render_summary.told == log.told && self.render_summary.len == log.items.len() {
            self.render_summary.open_ask.clone()
        } else {
            log.items.iter().enumerate().rev().find_map(|(ix, item)| match item {
                Item::Ask(ask) if ask.answer.is_none() => Some((ix, ask.clone())),
                _ => None,
            })
        };
        if !log.ready && open_ask.is_none() {
            if log.items.is_empty() {
                return None;
            }
            let who = if log.who.is_empty() { "the agent" } else { &log.who };
            return Some(
                pill.child(widgets::spinner(12.0, theme.working(), "chat-start"))
                    .child(SharedString::from(format!("Starting {who}\u{2026}")))
                    .into_any_element(),
            );
        }
        // What waits for the user is said by the card over the field and by the dot of the tab, and by nothing else (see `ask_dock`).
        if log.asked().is_some() {
            forget_named("chat-subagents");
            return None;
        }
        let Some(working) = log.working.as_ref() else {
            forget_named("chat-subagents");
            return None;
        };
        #[cfg(feature = "offscreen")]
        let secs = if widgets::deterministic_clock() { 0 } else { working.for_how_long().as_secs() };
        #[cfg(not(feature = "offscreen"))]
        let secs = working.for_how_long().as_secs();
        // One thing shimmers at a time: the verb of what it is doing, when it says one (`Reading`, `Searching`, `Editing`), else the word
        // that it is at work.
        let verb = working.doing.as_deref().map(doing_parts).filter(|(verb, _)| !verb.is_empty());
        let label = if widgets::moves() && verb.is_none() {
            ShimmerText::new("Working").id("chat-working").duration(widgets::Dur::SHIMMER).spread(widgets::SHIMMER_SPREAD).font_weight(FontWeight::MEDIUM).into_any_element()
        } else {
            div().font_weight(FontWeight::MEDIUM).text_color(theme.text).child("Working").into_any_element()
        };
        Some(
            pill.child(widgets::dot_grid(12.0, theme.working(), "chat-working-spin"))
                .child(label)
                .when_some(verb, |this, (verb, rest)| {
                    let verb: AnyElement = if widgets::moves() {
                        ShimmerText::new(verb.to_string()).id("chat-doing").duration(widgets::Dur::SHIMMER).spread(widgets::SHIMMER_SPREAD).into_any_element()
                    } else {
                        SharedString::from(verb.to_string()).into_any_element()
                    };
                    this.child(
                        div()
                            .min_w_0()
                            .max_w(px(280.0))
                            .flex()
                            .gap(px(S1))
                            .child("\u{b7}")
                            .child(div().flex_none().child(verb))
                            .when(!rest.is_empty(), |this| this.child(div().min_w_0().truncate().child(SharedString::from(rest.to_string())))),
                    )
                })
                .children(chat_tools::running_words(if self.render_summary.told == log.told && self.render_summary.len == log.items.len() {
                    self.render_summary.running_subagents
                } else {
                    self.tree.running(&log.items)
                }).map(|words| {
                    named(div().flex_none().child(SharedString::from(format!("\u{b7} {words}"))), || "chat-subagents".to_string())
                }))
                .child(div().flex_none().child(SharedString::from(format!("\u{b7} {secs}s"))))
                .child(div().flex_none().child("\u{b7} esc to stop"))
                .into_any_element(),
        )
    }
}
