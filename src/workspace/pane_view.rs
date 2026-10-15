use super::*;

/// How much of a chip in the header of a pane is drawn when the pane is narrow:
/// its words in full, a word of it cut to an ellipsis, its icon alone with a
/// tooltip, or none of it (the pane's menu has it instead).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ChipFit {
    Hidden,
    Icon,
    Ellipsis,
    Full,
}

impl ChipFit {
    fn step_down(self) -> Option<Self> {
        match self {
            Self::Full => Some(Self::Ellipsis),
            Self::Ellipsis => Some(Self::Icon),
            Self::Icon => Some(Self::Hidden),
            Self::Hidden => None,
        }
    }
}

/// What chips a pane's header has to show, before the width of the pane is asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct HeaderChips {
    /// How many letters the name of the pane has.
    pub heading_chars: usize,
    /// The pane is the zoomed one of a tab with more than one pane.
    pub zoomed: bool,
    /// The Chat / Terminal switch.
    pub form: bool,
    /// How many letters the git branch has, when the pane is in a git repo.
    pub branch_chars: Option<usize>,
    /// What the agent says of itself ("working", "waiting", "done", "failed").
    pub said: bool,
    /// How many subagents are at work.
    pub helpers: usize,
    /// The agent does not report its state: `Some(true)` when it has a "Set up" button, `Some(false)` when it needs a restart.
    pub silence: Option<bool>,
    /// The program looks like an agent and offers to track it.
    pub suggestion: bool,
    /// The tab has more than one pane, so the header's right-hand controls include the zoom button.
    pub zoomable: bool,
}

/// How each chip of a pane's header is drawn at a given width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HeaderFit {
    pub zoomed: ChipFit,
    pub form: ChipFit,
    pub branch: ChipFit,
    pub said: ChipFit,
    pub helpers: ChipFit,
    pub silence: ChipFit,
    pub suggestion: ChipFit,
    /// The most points the name of the pane may take before it cuts with an ellipsis, so that the close button never goes out.
    pub heading_max: f32,
}

/// What a line of the pane's menu does when a chip of the pane's header had no
/// room and went behind the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum HeaderMenuDo {
    SwitchForm(Form),
    SetUp,
    Track(String),
    NotAnAgent(String),
    Info,
}

/// Cuts a word to at most `keep` letters and an ellipsis when it is longer.
fn ellipsised_word(word: &str, keep: usize) -> String {
    let chars: Vec<char> = word.chars().collect();
    if chars.len() <= keep {
        word.to_string()
    } else {
        format!("{}\u{2026}", chars[..keep.max(1)].iter().collect::<String>())
    }
}

/// How the chips of a pane's header give way as the pane narrows: the least needed
/// first (`helpers`, `branch`, `said`, `silence`, `suggestion`, `zoomed`, `form`),
/// each stepping from its full words to an ellipsis, then to its icon with a
/// tooltip, and then behind the pane's menu, so nothing overlaps or pushes the
/// close button out.
pub(super) fn header_fit(width: f32, chips: HeaderChips) -> HeaderFit {
    let present = |on: bool| if on { ChipFit::Full } else { ChipFit::Hidden };
    let mut fit = HeaderFit {
        zoomed: present(chips.zoomed),
        form: present(chips.form),
        branch: present(chips.branch_chars.is_some()),
        said: present(chips.said),
        helpers: present(chips.helpers > 0),
        silence: present(chips.silence.is_some()),
        suggestion: present(chips.suggestion),
        heading_max: 340.0,
    };
    let controls_w = if chips.zoomable { 128.0 } else { 102.0 };
    let chrome_w = 22.0 + 8.0 + controls_w;
    let heading_w = (chips.heading_chars as f32 * 7.0 + 15.0).clamp(48.0, 96.0);
    let chips_width = |fit: &HeaderFit| -> f32 {
        let helpers_w = match fit.helpers {
            ChipFit::Full => 86.0,
            ChipFit::Ellipsis => 58.0,
            ChipFit::Icon => 30.0,
            ChipFit::Hidden => 0.0,
        };
        let branch_full = (chips.branch_chars.unwrap_or(0) as f32 * 6.5 + 14.0).clamp(38.0, 120.0);
        let branch_w = match fit.branch {
            ChipFit::Full => branch_full + 8.0,
            ChipFit::Ellipsis => branch_full.min(56.0) + 8.0,
            ChipFit::Icon => 30.0,
            ChipFit::Hidden => 0.0,
        };
        let said_w = match fit.said {
            ChipFit::Full => 62.0,
            ChipFit::Ellipsis => 48.0,
            ChipFit::Icon => 30.0,
            ChipFit::Hidden => 0.0,
        };
        let silence_w = match fit.silence {
            ChipFit::Full => if chips.silence == Some(true) { 236.0 } else { 164.0 },
            ChipFit::Ellipsis => if chips.silence == Some(true) { 114.0 } else { 76.0 },
            ChipFit::Icon => 32.0,
            ChipFit::Hidden => 0.0,
        };
        let suggestion_w = match fit.suggestion {
            ChipFit::Full => 196.0,
            ChipFit::Ellipsis => 120.0,
            ChipFit::Icon => 32.0,
            ChipFit::Hidden => 0.0,
        };
        let zoomed_w = match fit.zoomed {
            ChipFit::Full => 64.0,
            ChipFit::Ellipsis => 52.0,
            ChipFit::Icon => 30.0,
            ChipFit::Hidden => 0.0,
        };
        let form_w = match fit.form {
            ChipFit::Full => 112.0,
            ChipFit::Ellipsis => 92.0,
            ChipFit::Icon => 60.0,
            ChipFit::Hidden => 0.0,
        };
        helpers_w + branch_w + said_w + silence_w + suggestion_w + zoomed_w + form_w
    };
    while chrome_w + heading_w + chips_width(&fit) > width {
        let order = [
            &mut fit.helpers,
            &mut fit.branch,
            &mut fit.said,
            &mut fit.silence,
            &mut fit.suggestion,
            &mut fit.zoomed,
            &mut fit.form,
        ];
        let Some(slot) = order.into_iter().find(|slot| **slot != ChipFit::Hidden) else {
            break;
        };
        if let Some(next) = slot.step_down() {
            *slot = next;
        }
    }
    fit.heading_max = (width - chrome_w - chips_width(&fit)).clamp(36.0, 340.0);
    fit
}

impl Workspace {
    /// The lines the pane's menu gets for header chips that had no room in a narrow pane.
    pub(super) fn header_menu_rows(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<(String, String, HeaderMenuDo, bool)> {
        let Some(pane) = self.panes.get(&id) else {
            return Vec::new();
        };
        let Some(width) = self.layout.rect_of(id).map(|rect| rect.w) else {
            return Vec::new();
        };
        let shows_chat = pane.shows_chat();
        let has_chat = pane.chat.is_some();
        let switch_to = self.form_to_switch_to(id, cx);
        let (heading, exited, lost, status, process) = {
            let terminal = pane.terminal.read(cx);
            (
                terminal.heading(),
                terminal.exited,
                terminal.lost,
                terminal.status.clone(),
                terminal.process.clone(),
            )
        };
        let silence = self
            .silence_of(process.as_deref(), status.is_some(), pane.seen.is_some())
            .filter(|_| exited.is_none() && !lost);
        let said = match &status {
            Some(status) if status.state == AgentState::Working && pane.seen == Some(Seen::Asking) => Some("waiting"),
            Some(status) => Some(match status.state {
                AgentState::Working => "working",
                AgentState::Waiting => "waiting",
                AgentState::Done => "done",
                AgentState::Error => "failed",
            }),
            None => match pane.seen {
                Some(Seen::Working) => Some("working"),
                Some(Seen::Asking) => Some("waiting"),
                None => None,
            },
        }
        .filter(|_| exited.is_none() && !lost);
        let branch = pane.project.as_ref().and_then(|project| project.branch.clone()).filter(|_| exited.is_none() && !lost);
        let helpers = if exited.is_none() && !lost {
            status.as_ref().map_or(0, |status| status.subagents.iter().filter(|sub| !sub.done).count())
        } else {
            0
        };
        let suggestion = self.suggestion(id).filter(|_| exited.is_none() && !lost);
        let zoom = self.zoom_state(id);
        let fit = header_fit(
            width,
            HeaderChips {
                heading_chars: heading.chars().count(),
                zoomed: zoom == Some(true),
                form: has_chat || switch_to.is_some(),
                branch_chars: branch.as_ref().map(|branch| branch.chars().count()),
                said: said.is_some(),
                helpers,
                silence: silence.map(|silence| matches!(silence, rail::Silence::SetUp(_))),
                suggestion: suggestion.is_some(),
                zoomable: zoom.is_some(),
            },
        );
        let mut rows = Vec::new();
        if fit.form == ChipFit::Hidden && (has_chat || switch_to.is_some()) {
            let (label, key, target) = if shows_chat {
                ("Show Terminal".to_string(), "form-screen".to_string(), Form::Terminal)
            } else {
                ("Show Chat".to_string(), "form-chat".to_string(), Form::Chat)
            };
            rows.push((label, key, HeaderMenuDo::SwitchForm(target), true));
        }
        if fit.silence == ChipFit::Hidden
            && let Some(silence) = silence
        {
            match silence {
                rail::Silence::SetUp(which) => {
                    rows.push((format!("Set up {}", which.title()), "set-up".to_string(), HeaderMenuDo::SetUp, true));
                }
                rail::Silence::Restart(_) => {
                    rows.push(("Restart it to see its state".to_string(), "restart-state".to_string(), HeaderMenuDo::Info, false));
                }
            }
        }
        if fit.suggestion == ChipFit::Hidden
            && let Some(program) = suggestion
        {
            rows.push(("Track as agent".to_string(), "track-agent".to_string(), HeaderMenuDo::Track(program.clone()), true));
            rows.push(("Not an agent".to_string(), "not-agent".to_string(), HeaderMenuDo::NotAnAgent(program), true));
        }
        if fit.branch == ChipFit::Hidden
            && let Some(branch) = branch
        {
            rows.push((format!("Branch: {branch}"), "branch".to_string(), HeaderMenuDo::Info, false));
        }
        if fit.said == ChipFit::Hidden
            && let Some(word) = said
        {
            rows.push((format!("Status: {word}"), "status".to_string(), HeaderMenuDo::Info, false));
        }
        if fit.helpers == ChipFit::Hidden && helpers > 0 {
            rows.push((
                format!("{helpers} subagent{}", if helpers == 1 { "" } else { "s" }),
                "subagents".to_string(),
                HeaderMenuDo::Info,
                false,
            ));
        }
        rows
    }

    pub(super) fn header_menu_do(&mut self, what: HeaderMenuDo, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.pane_menu = None;
        self.focus_current(window, cx);
        match what {
            HeaderMenuDo::SwitchForm(want) => match self.form_to_switch_to(id, cx) {
                Some(to) if to == want => self.switch_form_with(id, false, window, cx),
                Some(_) => {}
                None => self.show_chat(id, want == Form::Chat, window, cx),
            },
            HeaderMenuDo::SetUp => self.set_up_pane(id, cx),
            HeaderMenuDo::Track(program) => self.teach(&program, id, cx),
            HeaderMenuDo::NotAnAgent(program) => self.not_an_agent(&program, cx),
            HeaderMenuDo::Info => {}
        }
        cx.notify();
    }

    /// Handles a mouse-down on a split divider between panes: a double-click (`click_count >= 2`)
    /// equalizes that split to `50/50` (`0.5`), whereas a single click begins dragging the divider.
    pub(super) fn divider_mouse_down(
        &mut self,
        path: Vec<bool>,
        axis: Axis,
        parent: Rect,
        click_count: usize,
        cx: &mut Context<Self>,
    ) {
        if click_count >= 2 {
            self.drag = None;
            if let Some(tab) = self.tabs.get_mut(self.active)
                && tab.root.reset_ratio(&path)
            {
                self.tmux_dragged(&path, axis, parent, 0.5, cx);
                self.touch(cx);
                cx.notify();
            }
            return;
        }
        self.drag = Some(Drag { path, axis, parent });
        cx.notify();
    }

    pub(super) fn render_pane(
        &self,
        id: PaneId,
        rect: Rect,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = self.theme;
        let pane = &self.panes[&id];
        let shows_chat = pane.shows_chat();
        let has_chat = pane.chat.is_some();
        // The form it would be switched to, when the agent in the pane has both.
        let switch_to = self.form_to_switch_to(id, cx);
        let (heading, dir, exited, lost, reconnecting, status, process) = {
            let terminal = pane.terminal.read(cx);
            (
                terminal.heading(),
                terminal.short_dir(),
                terminal.exited,
                terminal.lost,
                terminal.reconnecting,
                terminal.status.clone(),
                terminal.process.clone(),
            )
        };
        // An agent that does not say how it is, and why.
        let silence = self
            .silence_of(process.as_deref(), status.is_some(), pane.seen.is_some())
            .filter(|_| exited.is_none() && !lost);
        // What an agent in the pane says of itself: a word, in a colour.
        let said = match &status {
            Some(status) if status.state == AgentState::Working && pane.seen == Some(Seen::Asking) => {
                Some(("waiting", theme.warn))
            }
            Some(status) => Some(match status.state {
                AgentState::Working => ("working", theme.accent),
                AgentState::Waiting => ("waiting", theme.warn),
                AgentState::Done => ("done", theme.text_dim),
                AgentState::Error => ("failed", theme.danger),
            }),
            // One that says nothing is as its screen shows it.
            None => match pane.seen {
                Some(Seen::Working) => Some(("working", theme.accent)),
                Some(Seen::Asking) => Some(("waiting", theme.warn)),
                None => None,
            },
        };
        let said_message = status.as_ref().and_then(|status| status.message.clone());
        // The branch of the project it is in.
        let branch = pane.project.as_ref().and_then(|project| project.branch.clone()).filter(|_| exited.is_none() && !lost);
        // The helpers it has at work (its subagents).
        let helpers = status.as_ref().map_or(0, |status| status.subagents.iter().filter(|sub| !sub.done).count());
        // A program that looks like an agent, and is not known to be one.
        let suggestion = self.suggestion(id).filter(|_| exited.is_none() && !lost);
        let group = SharedString::from(format!("pane-{id}"));
        let multiple = self.layout.panes.len() > 1;
        // Zoom: nothing for a pane that is alone in its tab, else whether this is the zoomed one.
        let zoom = self.zoom_state(id);
        let banner = self.link_banner(id, cx);
        let waits_for_a_person = matches!(self.session.condition(), crate::session::Condition::Stuck { .. });

        let controls = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.0))
            .opacity(0.0)
            .group_hover(group.clone(), |style| style.opacity(1.0))
            .when_some(zoom, |this, zoomed| this.child(self.zoom_button(id, zoomed, cx)))
            .child(probe::named(
                controls::icon_button(("pane-move", id), assets::MOVE_OUT, theme)
                    .tooltip(widgets::tip("Move to another tab", None, None, theme))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_move_menu(id, event.position(), window, cx);
                    })),
                move || format!("pane-move-{id}"),
            ))
            .child(probe::named(
                controls::icon_button(("pane-split-right", id), assets::SPLIT_RIGHT, theme)
                    .tooltip(widgets::tip("Split right", None, Some("\u{2318}D".to_string()), theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.focus_pane(id, window, cx);
                        this.split(Axis::Columns, window, cx);
                    })),
                move || format!("pane-split-right-{id}"),
            ))
            .child(probe::named(
                controls::icon_button(("pane-split-down", id), assets::SPLIT_DOWN, theme)
                    .tooltip(widgets::tip("Split down", None, Some("\u{21e7}\u{2318}D".to_string()), theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.focus_pane(id, window, cx);
                        this.split(Axis::Rows, window, cx);
                    })),
                move || format!("pane-split-down-{id}"),
            ))
            .child(probe::named(
                controls::icon_button(("pane-close", id), assets::CLOSE, theme).on_click(cx.listener(
                    move |this, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.request_close_pane(id, event.click_count() > 1, window, cx);
                    },
                )),
                move || format!("pane-close-{id}"),
            ));

        let drag_label = SharedString::from(heading.clone());
        let active_said = said.filter(|_| exited.is_none() && !lost);
        let active_helpers = if exited.is_none() && !lost { helpers } else { 0 };
        let fit = header_fit(
            rect.w,
            HeaderChips {
                heading_chars: heading.chars().count(),
                zoomed: zoom == Some(true),
                form: has_chat || switch_to.is_some(),
                branch_chars: branch.as_ref().map(|branch| branch.chars().count()),
                said: active_said.is_some(),
                helpers: active_helpers,
                silence: silence.map(|silence| matches!(silence, rail::Silence::SetUp(_))),
                suggestion: suggestion.is_some(),
                zoomable: zoom.is_some(),
            },
        );
        let header = div()
            .h(px(HEADER_HEIGHT))
            .flex_none()
            .overflow_hidden()
            .pl(px(14.0))
            .pr(px(8.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    this.focus_pane(id, window, cx);
                }),
            )
            // What the pane is called, and its dot, are what it is picked up by: carried to another tab, or against another pane.
            .child(probe::named(
                div()
                    .id(("pane-drag", id))
                    .min_w_0()
                    .max_w(px(fit.heading_max))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_grab()
                    .on_drag(DraggedPane { id, label: drag_label }, {
                        let this = cx.entity().downgrade();
                        move |carried, _, _, cx| {
                            let id = carried.id;
                            this.update(cx, |this, cx| {
                                this.carrying = Some(id);
                                cx.notify();
                            })
                            .ok();
                            cx.new(|_| TabGhost::new(carried.label.clone(), theme))
                        }
                    })
                    .child(
                        div()
                            .size(px(7.0))
                            .flex_none()
                            .rounded_full()
                            .bg(if exited.is_some() || lost {
                                theme.danger
                            } else if let Some((_, color)) = said {
                                color
                            } else if focused && multiple {
                                theme.accent
                            } else {
                                theme.text_faint
                            }),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .max_w(px((fit.heading_max - 15.0).max(20.0)))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(13.0))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(if focused { theme.text } else { theme.text_dim })
                            .child(SharedString::from(heading)),
                    ),
                move || format!("pane-drag-{id}"),
            ))
            // Said quietly, and a click puts the panes back.
            .when(zoom == Some(true) && fit.zoomed != ChipFit::Hidden, |this| {
                match fit.zoomed {
                    ChipFit::Full => this.child(self.zoomed_chip(id, cx)),
                    ChipFit::Ellipsis | ChipFit::Icon => this.child(probe::named(
                        div()
                            .id(("pane-zoomed", id))
                            .flex_none()
                            .h(px(18.0))
                            .px(px(if fit.zoomed == ChipFit::Icon { 5.0 } else { 7.0 }))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.chip)
                            .hover(|style| style.bg(theme.pill_hover))
                            .text_size(px(11.0))
                            .text_color(theme.text_dim)
                            .tooltip(widgets::tip("Put the panes back", None, Some("\u{21e7}\u{2318}\u{21a9}".to_string()), theme))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.toggle_zoom(id, window, cx);
                            }))
                            .when(fit.zoomed == ChipFit::Ellipsis, |chip| chip.child("Zoom\u{2026}"))
                            .when(fit.zoomed == ChipFit::Icon, |chip| chip.child(glyph(assets::MINIMIZE, controls::ICON_SMALL, theme.text_dim))),
                        move || format!("pane-zoomed-{id}"),
                    )),
                    ChipFit::Hidden => this,
                }
            })
            // A conversation that the agent tells is shown in its own way; its screen is the other choice. An agent
            // that has both forms (Claude Code, Codex, omp) is in either at any time: the other one is put in the
            // place of this one, and goes on from the session.
            .when((has_chat || switch_to.is_some()) && fit.form != ChipFit::Hidden, |this| {
                // The two forms as one choice of two, raised where it is: the same control as the other choices of the app.
                let choose = |want: Form| {
                    cx.listener(move |this, event: &ClickEvent, window, cx| match this.form_to_switch_to(id, cx) {
                        Some(to) if to == want => this.switch_form_with(id, event.click_count() > 1, window, cx),
                        Some(_) => {}
                        None => this.show_chat(id, want == Form::Chat, window, cx),
                    })
                };
                let chat_seg = match fit.form {
                    ChipFit::Full | ChipFit::Ellipsis => controls::segment(("pane-view-chat", id), "Chat", shows_chat, theme),
                    ChipFit::Icon | ChipFit::Hidden => controls::segment(("pane-view-chat", id), "", shows_chat, theme)
                        .px(px(6.0))
                        .child(glyph(assets::CHAT, controls::ICON_SMALL, if shows_chat { theme.text } else { theme.text_dim }))
                        .tooltip(widgets::tip("Chat", None, None, theme)),
                };
                let screen_seg = match fit.form {
                    ChipFit::Full => controls::segment(("pane-view-screen", id), "Terminal", !shows_chat, theme),
                    ChipFit::Ellipsis => controls::segment(("pane-view-screen", id), "Term\u{2026}", !shows_chat, theme)
                        .tooltip(widgets::tip("Terminal", None, None, theme)),
                    ChipFit::Icon | ChipFit::Hidden => controls::segment(("pane-view-screen", id), "", !shows_chat, theme)
                        .px(px(6.0))
                        .child(glyph(assets::PROMPT, controls::ICON_SMALL, if !shows_chat { theme.text } else { theme.text_dim }))
                        .tooltip(widgets::tip("Terminal", None, None, theme)),
                };
                this.child(
                    controls::segmented(theme)
                        .child(probe::named(chat_seg.on_click(choose(Form::Chat)), move || format!("pane-chat-{id}")))
                        .child(probe::named(screen_seg.on_click(choose(Form::Terminal)), move || format!("pane-screen-{id}"))),
                )
            })
            .when_some(branch.filter(|_| fit.branch != ChipFit::Hidden), |this, branch| {
                let tip_branch = branch.clone();
                let short = ellipsised_word(&branch, 6);
                this.child(probe::named(
                    div()
                        .id(("pane-branch", id))
                        .flex_none()
                        .max_w(px(if fit.branch == ChipFit::Ellipsis { 56.0 } else { 120.0 }))
                        .truncate()
                        .px(px(if fit.branch == ChipFit::Icon { 5.0 } else { 7.0 }))
                        .py(px(1.0))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .bg(theme.chip)
                        .text_size(px(11.0))
                        .text_color(theme.text_dim)
                        .when(fit.branch != ChipFit::Full, |chip| chip.tooltip(widgets::tip_of(tip_branch, None, theme)))
                        .when(fit.branch == ChipFit::Full, |chip| chip.child(SharedString::from(branch)))
                        .when(fit.branch == ChipFit::Ellipsis, |chip| chip.child(SharedString::from(short)))
                        .when(fit.branch == ChipFit::Icon, |chip| chip.child(glyph(assets::GIT_BRANCH, controls::ICON_SMALL, theme.text_dim))),
                    move || format!("pane-branch-{id}"),
                ))
            })
            .when_some(active_said.filter(|_| fit.said != ChipFit::Hidden), |this, (word, color)| {
                let short = ellipsised_word(word, 4);
                let icon = if matches!(word, "waiting" | "failed") { assets::ALERT } else { assets::ZAP };
                this.child(
                    div()
                        .id(("pane-said", id))
                        .flex_none()
                        .px(px(if fit.said == ChipFit::Icon { 5.0 } else { 7.0 }))
                        .py(px(1.0))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .bg(color.opacity(0.14))
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(color)
                        .when(fit.said != ChipFit::Full, |chip| chip.tooltip(widgets::tip(word, None, None, theme)))
                        .when(fit.said == ChipFit::Full, |chip| chip.child(word))
                        .when(fit.said == ChipFit::Ellipsis, |chip| chip.child(SharedString::from(short)))
                        .when(fit.said == ChipFit::Icon, |chip| chip.child(glyph(icon, controls::ICON_SMALL, color))),
                )
            })
            .when(active_helpers > 0 && fit.helpers != ChipFit::Hidden, |this| {
                let full = format!("{active_helpers} subagent{}", if active_helpers == 1 { "" } else { "s" });
                let short = format!("{active_helpers} sub\u{2026}");
                this.child(
                    div()
                        .id(("pane-helpers", id))
                        .flex_none()
                        .px(px(if fit.helpers == ChipFit::Icon { 5.0 } else { 7.0 }))
                        .py(px(1.0))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .bg(theme.accent.opacity(0.14))
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(theme.accent)
                        .when(fit.helpers != ChipFit::Full, |chip| chip.tooltip(widgets::tip_of(full.clone(), None, theme)))
                        .when(fit.helpers == ChipFit::Full, |chip| chip.child(SharedString::from(full)))
                        .when(fit.helpers == ChipFit::Ellipsis, |chip| chip.child(SharedString::from(short)))
                        .when(fit.helpers == ChipFit::Icon, |chip| chip.child(glyph(assets::BOT, controls::ICON_SMALL, theme.accent))),
                )
            })
            .when_some(silence.filter(|_| fit.silence != ChipFit::Hidden), |this, silence| {
                let which = silence.agent();
                let is_setup = matches!(silence, rail::Silence::SetUp(_));
                let full_note = match silence {
                    rail::Silence::SetUp(_) => "Can\u{2019}t see its state",
                    rail::Silence::Restart(_) => "Restart it to see its state",
                };
                if fit.silence == ChipFit::Icon {
                    this.child(
                        div()
                            .id(("pane-silent", id))
                            .flex_none()
                            .h(px(20.0))
                            .px(px(5.0))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .bg(theme.warn.opacity(0.14))
                            .when(is_setup, |chip| {
                                chip.cursor_pointer().on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.set_up_pane(id, cx);
                                }))
                            })
                            .when(is_setup, |chip| {
                                chip.tooltip(widgets::tip_with(full_note.to_string(), format!("Set up {}", which.title()), theme))
                            })
                            .when(!is_setup, |chip| chip.tooltip(widgets::tip(full_note, None, None, theme)))
                            .child(glyph(assets::ALERT, controls::ICON_SMALL, theme.warn)),
                    )
                } else {
                    let note = match (fit.silence, silence) {
                        (ChipFit::Ellipsis, rail::Silence::SetUp(_)) => "State\u{2026}",
                        (ChipFit::Ellipsis, rail::Silence::Restart(_)) => "Restart\u{2026}",
                        _ => full_note,
                    };
                    let button_label = if fit.silence == ChipFit::Ellipsis {
                        "Set up".to_string()
                    } else {
                        format!("Set up {}", which.title())
                    };
                    this.child(
                        div()
                            .id(("pane-silent", id))
                            .flex_none()
                            .h(px(20.0))
                            .pl(px(8.0))
                            .pr(px(if is_setup { 3.0 } else { 8.0 }))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .rounded_full()
                            .bg(theme.warn.opacity(0.14))
                            .text_size(px(11.0))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.warn)
                            .when(fit.silence == ChipFit::Ellipsis, |chip| chip.tooltip(widgets::tip(full_note, None, None, theme)))
                            .child(note)
                            .when(is_setup, |this| {
                                this.child(
                                    widgets::pill(
                                        ("pane-set-up", id),
                                        15.0,
                                        widgets::Colours {
                                            fill: theme.warn,
                                            text: theme.on_fill,
                                            hover: theme.warn.opacity(0.85),
                                            press: theme.warn.opacity(0.7),
                                        },
                                    )
                                        .px(px(7.0))
                                        .text_size(px(11.0))
                                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                                        .child(SharedString::from(button_label))
                                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                            cx.stop_propagation();
                                            this.set_up_pane(id, cx);
                                        })),
                                )
                            }),
                    )
                }
            })
            .when_some(suggestion.filter(|_| fit.suggestion != ChipFit::Hidden), |this, program| {
                let track = program.clone();
                if fit.suggestion == ChipFit::Icon {
                    this.child(
                        div()
                            .id(("pane-looks", id))
                            .flex_none()
                            .h(px(20.0))
                            .px(px(5.0))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.accent.opacity(0.12))
                            .tooltip(widgets::tip("Looks like an agent", Some("Click to track"), None, theme))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                this.teach(&track, id, cx);
                            }))
                            .child(glyph(assets::BOT, controls::ICON_SMALL, theme.accent)),
                    )
                } else {
                    let note = if fit.suggestion == ChipFit::Ellipsis { "Agent\u{2026}" } else { "Looks like an agent" };
                    this.child(
                        div()
                            .id(("pane-looks", id))
                            .flex_none()
                            .h(px(20.0))
                            .pl(px(8.0))
                            .pr(px(3.0))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .rounded_full()
                            .bg(theme.accent.opacity(0.12))
                            .text_size(px(11.0))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.accent)
                            .when(fit.suggestion == ChipFit::Ellipsis, |chip| chip.tooltip(widgets::tip("Looks like an agent", None, None, theme)))
                            .child(note)
                            .child(
                                widgets::pill(
                                    ("pane-track", id),
                                    15.0,
                                    widgets::Colours {
                                        fill: theme.accent,
                                        text: theme.on_fill,
                                        hover: theme.accent.opacity(0.85),
                                        press: theme.accent.opacity(0.7),
                                    },
                                )
                                    .px(px(7.0))
                                    .text_size(px(11.0))
                                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                                    .child("Track")
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        cx.stop_propagation();
                                        this.teach(&track, id, cx);
                                    })),
                            )
                            .child(
                                round_button(("pane-not-agent", id), assets::CLOSE, theme, 17.0).on_click(
                                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        cx.stop_propagation();
                                        this.not_an_agent(&program, cx);
                                    }),
                                ),
                            ),
                    )
                }
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.5))
                    // The path is the name's other half, as bright as the name is dim or bright: both follow the focus.
                    .text_color(if (said_message.is_some() && exited.is_none() && !lost) || focused {
                        theme.text_dim
                    } else {
                        theme.text_faint
                    })
                    .child(SharedString::from(match (exited, dir) {
                        _ if lost => "the session server went away".to_string(),
                        _ if reconnecting && waits_for_a_person => "cannot reach the session server".to_string(),
                        _ if reconnecting => "reconnecting to the session server…".to_string(),
                        (Some(code), _) => format!("exited with code {code}"),
                        // What the agent says matters more than where it is.
                        (None, _) if said_message.is_some() => said_message.clone().unwrap_or_default(),
                        (None, Some(dir)) => dir,
                        (None, None) => String::new(),
                    })),
            )
            .children(self.render_pane_header_hud(id, rect.w, shows_chat, exited.is_some() || lost, cx))
            .child(controls);

        div()
            .id(("pane", id))
            .group(group)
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
            .border_color(if focused && multiple {
                theme.pane_focus
            } else {
                theme.card_border
            })
            .shadow(soft_shadow(theme.card_shadow, 18.0))
            .when_some(pane.flash, |this, flash| {
                let glow = div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(px(CARD_RADIUS))
                    .border_2()
                    .border_color(theme.accent)
                    .bg(theme.accent.opacity(0.07));
                if cx.reduce_motion() {
                    // A flash that moves is no use to someone who asked for
                    // less of that: it stays, still, for as long as it lasts.
                    this.child(glow.opacity(0.7))
                } else {
                    this.child(glow.with_animation(
                        ("bell", flash),
                        Animation::new(FLASH).with_easing(|delta| 1.0 - widgets::Motion::leave(delta)),
                        |glow, delta| glow.opacity(delta.clamp(0.0, 1.0)),
                    ))
                }
            })
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .px(px(12.0))
                    .pb(px(10.0))
                    .when(!shows_chat, |this| this.child(pane.view.clone()))
                    .when_some(pane.chat.clone().filter(|_| shows_chat), |this, chat| this.child(chat))
                    // Outside the terminal's own view, so that its keys (paste,
                    // select all) are not the find field's.
                    .children(pane.view.read(cx).find.clone().filter(|_| !shows_chat))
                    .children(self.render_pane_hud_overlays(id, rect, focused, shows_chat, exited.is_some() || lost, cx))
                    .when_some(pane.note.as_ref(), |this, note| {
                        this.child(pane_note(note, theme, cx.reduce_motion()))
                    })
                    .when_some(banner, |this, (veil, banner)| this.child(veil).child(banner)),
            )
            .children(pane.view.read(cx).prompt_bar.clone().filter(|_| !shows_chat))
            // While a pane is carried: where it would go if it were dropped against an edge of this one.
            .children(self.drop_zones(id, rect, cx))
    }

    /// The veil and the banner over a pane of a computer that the window lost the connection to: never a screen that
    /// is simply frozen. The veil lets the pointer through (what is on the screen can still be read, and copied).
    fn link_banner(&self, id: PaneId, cx: &mut Context<Self>) -> Option<(gpui_kit::Div, gpui_kit::Div)> {
        let theme = self.theme;
        let machine = self.machine.as_deref()?;
        let Some((headline, rest, button)) = link_words(machine, &self.session.condition()) else {
            // The button of a computer that is back is not where it was.
            probe::forget_named(&format!("pane-reconnect-{id}"));
            return None;
        };
        let stuck = button == "Try again";
        // The server there was made by another build: a new Cursio put there is the way out (it is used by the next connection).
        let build_differs = matches!(self.session.condition(), crate::session::Condition::Stuck { short, .. } if short == crate::remote::Needs::Build.short());
        let color = if stuck { theme.danger } else { theme.warn };
        let veil = div().absolute().top_0().left_0().size_full().rounded(px(CARD_RADIUS)).bg(theme.card.opacity(0.55));
        let banner = div()
            .absolute()
            .left(px(12.0))
            .right(px(12.0))
            .bottom(px(12.0))
            .px(px(12.0))
            .py(px(8.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .rounded(px(8.0))
            .bg(theme.overlay)
            .border_1()
            .border_color(color.opacity(0.6))
            .child(glyph(assets::ALERT, 14.0, color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(SharedString::from(headline)),
                    )
                    .child(div().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(rest))),
            )
            .when(build_differs, |banner| {
                banner.child(probe::named(
                    crate::machines::again_button(("pane-update", id), format!("Update Cursio on {machine}"), color, 22.0).on_click(cx.listener(
                        |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.computer_do(crate::settings_ui::Computing::Update, cx);
                        },
                    )),
                    move || format!("pane-update-{id}"),
                ))
            })
            .child(probe::named(
                crate::machines::again_button(("pane-reconnect", id), button, color, 22.0).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.reconnect_now(cx);
                    },
                )),
                move || format!("pane-reconnect-{id}"),
            ));
        Some((veil, banner))
    }
}

/// What the banner over the panes of a computer says when the connection to it dropped: the headline, the rest, and the
/// word on the button. Nothing when it is up. Typing is not sent meanwhile (a key said minutes late, to a screen that has
/// moved on, does harm), and this is where that is said.
fn link_words(machine: &str, link: &crate::session::Condition) -> Option<(String, String, &'static str)> {
    use crate::session::Condition;
    match link {
        Condition::Up => None,
        Condition::Mending { tries } => Some((
            format!("Lost the connection to {machine}. Reconnecting (try {tries})."),
            "Typing is paused: nothing you type now is sent. What runs there is not stopped by this.".to_string(),
            "Reconnect now",
        )),
        Condition::Stuck { short, said } => {
            Some((format!("Cannot reconnect to {machine}: {short}."), said.clone(), "Try again"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Condition;

    #[test]
    fn a_connection_that_is_up_says_nothing_and_one_that_dropped_says_what_it_does() {
        assert_eq!(link_words("devbox", &Condition::Up), None);
        let (headline, rest, button) = link_words("devbox", &Condition::Mending { tries: 3 }).unwrap();
        assert_eq!(headline, "Lost the connection to devbox. Reconnecting (try 3).");
        assert!(rest.contains("nothing you type now is sent"), "{rest}");
        assert_eq!(button, "Reconnect now");
    }

    #[test]
    fn what_needs_a_person_says_what_and_offers_another_try() {
        let stuck = Condition::Stuck { short: "host key changed", said: "Find out first.".into() };
        let (headline, rest, button) = link_words("devbox", &stuck).unwrap();
        assert_eq!(headline, "Cannot reconnect to devbox: host key changed.");
        assert_eq!(rest, "Find out first.");
        assert_eq!(button, "Try again");
    }

    #[test]
    fn narrow_pane_header_steps_chips_down_in_order_and_keeps_close_inside() {
        let crowded = HeaderChips {
            heading_chars: 10,
            zoomed: true,
            form: true,
            branch_chars: Some(18),
            said: true,
            helpers: 3,
            silence: Some(true),
            suggestion: true,
            zoomable: true,
        };
        let wide = header_fit(1200.0, crowded);
        assert_eq!(wide.zoomed, ChipFit::Full);
        assert_eq!(wide.form, ChipFit::Full);
        assert_eq!(wide.branch, ChipFit::Full);
        assert_eq!(wide.said, ChipFit::Full);
        assert_eq!(wide.helpers, ChipFit::Full);
        assert_eq!(wide.silence, ChipFit::Full);
        assert_eq!(wide.suggestion, ChipFit::Full);

        // At 140% scale, a 440..560 pt pane is 314..400 design pt wide.
        let narrow_140 = header_fit(314.0, crowded);
        assert_eq!(narrow_140.helpers, ChipFit::Hidden);
        assert_eq!(narrow_140.branch, ChipFit::Hidden);
        assert_eq!(narrow_140.said, ChipFit::Hidden);
        assert_eq!(narrow_140.silence, ChipFit::Hidden);
        // The most important chip (`form`) stays on the bar in compact form,
        // while `heading_max` is capped so the right-hand controls (`pane-close`, `pane-menu`) never overflow the pane.
        assert_ne!(narrow_140.form, ChipFit::Hidden);
        assert!(narrow_140.heading_max >= 36.0 && narrow_140.heading_max <= 180.0);

        // Stepping down across widths is monotonic: no chip grows more verbose as the pane narrows.
        let rank = |fit: ChipFit| match fit {
            ChipFit::Hidden => 0,
            ChipFit::Icon => 1,
            ChipFit::Ellipsis => 2,
            ChipFit::Full => 3,
        };
        let mut prev = wide;
        for w in (180..=1200).rev().step_by(10) {
            let cur = header_fit(w as f32, crowded);
            assert!(rank(cur.helpers) <= rank(prev.helpers));
            assert!(rank(cur.branch) <= rank(prev.branch));
            assert!(rank(cur.said) <= rank(prev.said));
            assert!(rank(cur.silence) <= rank(prev.silence));
            assert!(rank(cur.suggestion) <= rank(prev.suggestion));
            assert!(rank(cur.zoomed) <= rank(prev.zoomed));
            assert!(rank(cur.form) <= rank(prev.form));
            prev = cur;
        }
    }

    #[test]
    fn ellipsised_word_shortens_only_when_longer_than_the_cap() {
        assert_eq!(ellipsised_word("main", 6), "main");
        assert_eq!(ellipsised_word("par/scale2-very-long-branch", 7), "par/sca\u{2026}");
    }
}
