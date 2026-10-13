use super::*;

impl Workspace {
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
        let header = div()
            .h(px(HEADER_HEIGHT))
            .flex_none()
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
                    .max_w(px(340.0))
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
                            .max_w(px(320.0))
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
            .when(zoom == Some(true), |this| this.child(self.zoomed_chip(id, cx)))
            // A conversation that the agent tells is shown in its own way; its screen is the other choice. An agent
            // that has both forms (Claude Code, Codex, omp) is in either at any time: the other one is put in the
            // place of this one, and goes on from the session.
            .when(has_chat || switch_to.is_some(), |this| {
                // The two forms as one choice of two, raised where it is: the same control as the other choices of the app.
                let choose = |want: Form| {
                    cx.listener(move |this, event: &ClickEvent, window, cx| match this.form_to_switch_to(id, cx) {
                        Some(to) if to == want => this.switch_form_with(id, event.click_count() > 1, window, cx),
                        Some(_) => {}
                        None => this.show_chat(id, want == Form::Chat, window, cx),
                    })
                };
                this.child(
                    controls::segmented(theme)
                        .child(probe::named(
                            controls::segment(("pane-view-chat", id), "Chat", shows_chat, theme).on_click(choose(Form::Chat)),
                            move || format!("pane-chat-{id}"),
                        ))
                        .child(probe::named(
                            controls::segment(("pane-view-screen", id), "Terminal", !shows_chat, theme).on_click(choose(Form::Terminal)),
                            move || format!("pane-screen-{id}"),
                        )),
                )
            })
            .when_some(branch, |this, branch| {
                this.child(probe::named(
                    div()
                        .flex_none()
                        .max_w(px(120.0))
                        .truncate()
                        .px(px(7.0))
                        .py(px(1.0))
                        .rounded_full()
                        .bg(theme.chip)
                        .text_size(px(11.0))
                        .text_color(theme.text_dim)
                        .child(SharedString::from(branch)),
                    move || format!("pane-branch-{id}"),
                ))
            })
            .when_some(said.filter(|_| exited.is_none() && !lost), |this, (word, color)| {
                this.child(
                    div()
                        .flex_none()
                        .px(px(7.0))
                        .py(px(1.0))
                        .rounded_full()
                        .bg(color.opacity(0.14))
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(color)
                        .child(word),
                )
            })
            .when(helpers > 0 && exited.is_none() && !lost, |this| {
                this.child(
                    div()
                        .flex_none()
                        .px(px(7.0))
                        .py(px(1.0))
                        .rounded_full()
                        .bg(theme.accent.opacity(0.14))
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(theme.accent)
                        .child(SharedString::from(format!(
                            "{helpers} subagent{}",
                            if helpers == 1 { "" } else { "s" }
                        ))),
                )
            })
            .when_some(silence, |this, silence| {
                let which = silence.agent();
                this.child(
                    div()
                        .id(("pane-silent", id))
                        .flex_none()
                        .h(px(20.0))
                        .pl(px(8.0))
                        .pr(px(3.0))
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .rounded_full()
                        .bg(theme.warn.opacity(0.14))
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(theme.warn)
                        .child(match silence {
                            rail::Silence::SetUp(_) => "Can\u{2019}t see its state",
                            rail::Silence::Restart(_) => "Restart it to see its state",
                        })
                        .when(matches!(silence, rail::Silence::SetUp(_)), |this| {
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
                                    .child(SharedString::from(format!("Set up {}", which.title())))
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        cx.stop_propagation();
                                        this.set_up_pane(id, cx);
                                    })),
                            )
                        }),
                )
            })
            .when_some(suggestion, |this, program| {
                let track = program.clone();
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
                        .child("Looks like an agent")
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
                    .when_some(pane.note.as_ref(), |this, note| {
                        this.child(pane_note(note, theme, cx.reduce_motion()))
                    })
                    .when_some(banner, |this, (veil, banner)| this.child(veil).child(banner)),
            )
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
}
