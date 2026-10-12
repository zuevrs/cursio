use super::*;

impl Workspace {
    /// The menu of the rail, under its button in the bar: whether it is there,
    /// on which edge, and a way to put it back in the middle of the edge. A
    /// click anywhere else closes it.
    pub(super) fn render_rail_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let info = self.rail_info;
        // The word and what changes it on one line, and under them, in a line of
        // its own so that nothing is pushed out of the card, what it means.
        let row = |label: &'static str, hint: Option<&'static str>, control: gpui_kit::AnyElement| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(theme.text)
                                .child(label),
                        )
                        .child(control),
                )
                .children(hint.map(|hint| {
                    div().text_size(px(11.0)).line_height(px(15.0)).text_color(theme.text_faint).child(hint)
                }))
        };
        let shows = [("Smart", RailShow::Auto), ("Always", RailShow::Always), ("Off", RailShow::Never)];
        let show = widgets::segments().bg(theme.chip).children(shows.into_iter().enumerate().map(
            |(ix, (label, value))| {
                probe::named(
                    widgets::segment(("rail-show", ix), label, info.show == value, theme).on_click(cx.listener(
                        move |_, _: &ClickEvent, _, cx| cx.emit(WorkspaceEvent::RailPick(Pick::RailShow(value))),
                    )),
                    move || format!("rail-show-{}", label.to_lowercase()),
                )
            },
        ));
        let sides = [("Left", RailSide::Left), ("Right", RailSide::Right)];
        let side = widgets::segments().bg(theme.chip).children(sides.into_iter().enumerate().map(
            |(ix, (label, value))| {
                probe::named(
                    widgets::segment(("rail-side", ix), label, info.side == value, theme).on_click(cx.listener(
                        move |_, _: &ClickEvent, _, cx| cx.emit(WorkspaceEvent::RailPick(Pick::RailSide(value))),
                    )),
                    move || format!("rail-side-{}", label.to_lowercase()),
                )
            },
        ));
        let middle = probe::named(
            widgets::button("rail-middle", "Middle", widgets::Kind::Secondary, theme)
                .when(!info.moved, |this| this.opacity(0.45).cursor_default())
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    if info.moved {
                        cx.emit(WorkspaceEvent::RailMiddle);
                    }
                })),
            || "rail-middle".to_string(),
        );
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            // Anywhere else closes it, the button that opened it too: the
            // click is the backdrop's, and does not go on to open it again.
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    this.rail_menu = false;
                    cx.notify();
                }),
            )
            .child(widgets::arrive(
                widgets::card(theme)
                    .absolute()
                    .top(px(BAR_HEIGHT - 4.0))
                    .right(px(12.0))
                    .w(px(318.0))
                    .p(px(14.0))
                    .gap(px(12.0))
                    // What is inside is not "anywhere else".
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .text_color(theme.text)
                                    .child("Agent rail"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .line_height(px(16.0))
                                    .text_color(theme.text_dim)
                                    .child("A notch at the edge of the screen with a mark for each agent. Point at it to open it."),
                            ),
                    )
                    .child(row(
                        "Show",
                        Some("Smart shows it while Cursio is not in front. Always shows it with Cursio in front too."),
                        show.into_any_element(),
                    ))
                    .child(row("Edge", None, side.into_any_element()))
                    .child(row("Position", Some("Drag it along the edge, or to the other one."), middle.into_any_element())),
                "rail-menu-card",
            ))
    }

    /// The menu to mark a pane with, under the bar: a colour and a picture to
    /// tell its agent by. Until one is chosen each is what it is without a
    /// mark: the colour of the kind, and the initials. A click anywhere else
    /// closes it.
    pub(super) fn render_mark_menu(&self, menu: &MarkMenu, window_width: f32, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        const WIDTH: f32 = 280.0;
        let theme = self.theme;
        let id = menu.pane;
        let mark = self.panes.get(&id)?.mark;
        let agents = self.agents(cx);
        let agent = agents.iter().find(|agent| agent.key == (self.machine.clone(), id));
        let title = agent.map_or_else(|| "This pane".to_string(), |agent| agent.title().to_string());
        let kind = agent.map_or("shell".to_string(), |agent| agent.name.clone());
        // What it is told by without a picture of its own choosing.
        let own = own_face(agent, false);
        let tint = mark.tint_rgb().unwrap_or_else(|| mark::auto_rgb(&kind));
        let preview = widgets::disc(
            34.0,
            tint,
            match mark.glyph_path() {
                Some(path) => widgets::Face::Glyph(path),
                None => own.clone(),
            },
            None,
            theme,
        );

        // What a row is about, and what it is now.
        let label = |what: &'static str, now: String| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_size(px(12.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(what))
                .child(div().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(now)))
        };

        let swatches = mark::TINTS.iter().enumerate().map(|(ix, (name, rgb))| {
            let chosen = mark.tint == Some(ix);
            let colour: Hsla = gpui_kit::rgb(*rgb).into();
            probe::named(
                div()
                    .id(("mark-tint", ix))
                    .size(px(26.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .border_2()
                    .border_color(if chosen { theme.text } else { gpui_kit::transparent_black() })
                    .when(!chosen, |this| this.hover(|style| style.border_color(theme.text_faint)))
                    .child(div().size(px(16.0)).rounded_full().bg(colour))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        let now = this.panes.get(&id).map(|pane| pane.mark).unwrap_or_default();
                        // The colour that is chosen, chosen again, is the kind's own.
                        let tint = if now.tint == Some(ix) { None } else { Some(ix) };
                        this.set_mark(id, now.with_tint(tint), cx);
                    })),
                move || format!("mark-tint-{name}"),
            )
            .into_any_element()
        });

        let faces = std::iter::once(None).chain((0..mark::GLYPHS.len()).map(Some)).map(|choice: Option<usize>| {
            let chosen = mark.glyph == choice;
            let name = choice.map_or("own", |ix| mark::GLYPHS[ix].0);
            probe::named(
                div()
                    .id(("mark-glyph", choice.map_or(0, |ix| ix + 1)))
                    .size(px(26.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(widgets::RADIUS - 1.0))
                    .cursor_pointer()
                    .border_1()
                    .when(chosen, |this| this.bg(theme.pill_active).border_color(theme.accent))
                    .when(!chosen, |this| this.border_color(gpui_kit::transparent_black()).hover(|style| style.bg(theme.pill_hover)).active(|style| style.bg(theme.pill_active)))
                    .child(match choice {
                        Some(ix) => glyph(mark::GLYPHS[ix].1, 15.0, if chosen { theme.text } else { theme.text_dim }).into_any_element(),
                        // Its own: the logo of the program, when it has one.
                        None => match &own {
                            widgets::Face::Logo(path) => glyph(path, 15.0, if chosen { theme.text } else { theme.text_dim }).into_any_element(),
                            _ => div()
                                .text_size(px(11.0))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(if chosen { theme.text } else { theme.text_dim })
                                .child("Aa")
                                .into_any_element(),
                        },
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        let now = this.panes.get(&id).map(|pane| pane.mark).unwrap_or_default();
                        this.set_mark(id, now.with_glyph(choice), cx);
                    })),
                move || format!("mark-glyph-{name}"),
            )
            .into_any_element()
        });

        let reset = probe::named(
            widgets::button("mark-reset", "Reset", widgets::Kind::Quiet, theme)
                .when(mark.is_empty(), |this| this.opacity(0.4).cursor_default())
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.set_mark(id, Mark::default(), cx);
                })),
            || "mark-reset".to_string(),
        );

        let left = (menu.at - 24.0).clamp(8.0, (window_width - WIDTH - 8.0).max(8.0));
        let close = cx.listener(|this, _: &MouseDownEvent, window, cx| this.close_mark_menu(window, cx));
        let close_again = cx.listener(|this, _: &MouseDownEvent, window, cx| this.close_mark_menu(window, cx));
        Some(
            div()
                .id("mark-menu")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .track_focus(&self.mark_focus)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        this.close_mark_menu(window, cx);
                    }
                }))
                // Anywhere else closes it.
                .on_mouse_down(MouseButton::Left, close)
                .on_mouse_down(MouseButton::Right, close_again)
                .child(widgets::arrive(
                    widgets::card(theme)
                        .absolute()
                        .top(px(BAR_HEIGHT - 4.0))
                        .left(px(left))
                        .w(px(WIDTH))
                        .p(px(14.0))
                        .gap(px(12.0))
                        // What is inside is not "anywhere else".
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(preview)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(13.5))
                                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                .text_color(theme.text)
                                                .child(SharedString::from(title)),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .line_height(px(16.0))
                                                .text_color(theme.text_dim)
                                                .child("How it is told apart in the tabs and the rail."),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(label(
                                    "Colour",
                                    mark.tint.and_then(|ix| mark::TINTS.get(ix)).map_or("its kind's own".to_string(), |(name, _)| (*name).to_string()),
                                ))
                                .child(div().flex().items_center().justify_between().children(swatches)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(label(
                                    "Picture",
                                    mark.glyph.and_then(|ix| mark::GLYPHS.get(ix)).map_or(
                                        match (&own, agent.is_some()) {
                                            (widgets::Face::Logo(_), _) => "its logo",
                                            (_, true) => "its initials",
                                            _ => "the prompt",
                                        }
                                        .to_string(),
                                        |(name, _)| (*name).to_string(),
                                    ),
                                ))
                                .child(div().flex().flex_wrap().gap(px(4.0)).children(faces)),
                        )
                        .child(div().flex().items_center().justify_end().child(reset)),
                    "mark-menu-card",
                ))
                .into_any_element(),
        )
    }
}
