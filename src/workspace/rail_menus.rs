use super::*;
use crate::design::{Form, Shaped, Surface as _};

/// How wide the menu that marks a pane is, in points: where it is put beside a list at the right (`tab_menu_do`) needs it too.
pub(super) const MARK_MENU_WIDTH: f32 = 280.0;

impl Workspace {
    /// The menu to mark a pane with, under the bar: a colour and a picture to
    /// tell its agent by. Until one is chosen each is what it is without a
    /// mark: the colour of the kind, and the initials. A click anywhere else
    /// closes it.
    pub(super) fn render_mark_menu(&self, menu: &MarkMenu, window_width: f32, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        const WIDTH: f32 = MARK_MENU_WIDTH;
        let theme = self.theme;
        let id = menu.pane;
        let mark = self.panes.get(&id)?.mark;
        let agents = self.agents(cx);
        let agent = agents.iter().find(|agent| agent.key == (self.machine.clone(), id));
        let title = agent.map_or_else(|| tr!("This pane").to_string(), |agent| agent.title().to_string());
        let kind = agent.map_or("shell".to_string(), |agent| agent.name.clone());
        // What it is told by without a picture of its own choosing.
        let own = own_face(agent, false);
        let tint = widgets::Tint { rgb: mark.tint_rgb().unwrap_or_else(|| mark::auto_rgb(&kind)), chosen: !mark.is_empty() };
        // The name of its tab, as it stands in the field: the field is the menu's own, so it is the same each frame.
        let name_field = menu.name.clone();
        let tab_named = self.tabs.iter().any(|tab| self.float.holds(tab, id) && tab.name.is_some());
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
                    .shaped(Form::Round)
                    .cursor_pointer()
                    .border_2()
                    .border_color(if chosen { theme.text } else { gpui_kit::transparent_black() })
                    // The pointed swatch takes the window's one wash, as the rows of colours of a tab's menu and of a project do, and its edge stays the chosen one's alone.
                    .when(!chosen, |this| controls::fade_fill(this, controls::hover_fill(&theme)))
                    .child(div().size(px(16.0)).shaped(Form::Round).bg(colour))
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
                    .shaped(Form::Mark)
                    .cursor_pointer()
                    .border_1()
                    // accent: owed — the edge of the chosen row of a rail menu (B6)
                    .when(chosen, |this| this.bg(theme.pill_active).border_color(theme.accent))
                    .when(!chosen, |this| crate::controls::fade_fill_with_press(this.border_color(gpui_kit::transparent_black()), theme.pill_hover).active(|style| style.bg(crate::design::press(&theme))))
                    .child(match choice {
                        Some(ix) => glyph(mark::GLYPHS[ix].1, controls::ICON, if chosen { theme.text } else { theme.text_dim }).into_any_element(),
                        // Its own: the logo of the program, when it has one.
                        None => match &own {
                            widgets::Face::Logo(path) => glyph(path, controls::ICON, if chosen { theme.text } else { theme.text_dim }).into_any_element(),
                            _ => div()
                                .text_size(px(11.0))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(if chosen { theme.text } else { theme.text_dim })
                                .child(tr!("Aa"))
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
            widgets::button("mark-reset", tr!("Reset"), widgets::Kind::Quiet, theme)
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
                    // Esc and Enter both end it: what was chosen, and what was typed in the name, is kept as it is.
                    if event.keystroke.key == "escape" || event.keystroke.key == "enter" {
                        cx.stop_propagation();
                        this.close_mark_menu(window, cx);
                    }
                }))
                // Anywhere else closes it.
                .on_mouse_down(MouseButton::Left, close)
                .on_mouse_down(MouseButton::Right, close_again)
                .child(widgets::arrive(
                    widgets::card_of(theme, crate::design::CARD)
                        .absolute()
                        // It hangs under the bar along the top and RISES from the whole bar where that stands at the foot, as the other cards of the bar do (`card_rises_from`).
                        .map(|this| match self.card_rises_from() {
                            Some(rise) => this.bottom(px(rise)),
                            None => this.top(px(self.bar_menu_top())),
                        })
                        .left(px(left))
                        .w(px(WIDTH))
                        .p(px(crate::design::MD))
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
                                                .child(tr!("How it is told apart in the tabs and the rail.")),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(label(tr!("Name"), if tab_named { tr!("its own").to_string() } else { tr!("its title").to_string() }))
                                .child(probe::named(
                                    div()
                                        .h(px(30.0))
                                        .px(px(10.0))
                                        .flex()
                                        .items_center()
                                        .shaped(Form::Control)
                                        .bg(theme.chip)
                                        .edged(crate::design::edge_on(&theme, crate::theme::over(theme.chip, theme.overlay)))
                                        .child(name_field),
                                    || "mark-name".to_string(),
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(label(
                                    tr!("Color"),
                                    mark.tint.and_then(|ix| mark::TINTS.get(ix)).map_or(tr!("its kind's own").to_string(), |(name, _)| (*name).to_string()),
                                ))
                                .child(div().flex().items_center().justify_between().children(swatches)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(label(
                                    tr!("Picture"),
                                    mark.glyph.and_then(|ix| mark::GLYPHS.get(ix)).map_or(
                                        match (&own, agent.is_some()) {
                                            (widgets::Face::Logo(_), _) => tr!("its logo"),
                                            (_, true) => tr!("its initials"),
                                            _ => tr!("the prompt"),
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
