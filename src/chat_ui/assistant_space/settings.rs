use super::*;

impl ChatView {
    // Settings is a temporary layer. Keep the saved tab, filters and History field alive.
    fn settings_layer(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.assistant_page.settings = open;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn settings_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let gear = crate::controls::small_button("assistant-space-settings", assets::SETTINGS, self.theme)
            .on(Tone::Raised)
            .tip_said(tr!("Settings"), None)
            .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                view.settings_layer(true, window, cx);
            }));
        named(div().flex_none().child(gear), || "assistant-space-settings".to_string()).into_any_element()
    }

    pub(super) fn space_settings(&self, space: &Space, margin: f32, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let back = crate::controls::small_button("assistant-space-back", assets::ARROW_LEFT, theme)
            .on(Tone::Raised)
            .tip_said(tr!("Back"), None)
            .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                view.settings_layer(false, window, cx);
            }));
        let head = div().w_full().flex().items_center().gap(px(S2)).py(px(S2))
            .child(named(div().flex_none().child(back), || "assistant-space-back".to_string()))
            .child(part_title(theme, tr!("Settings")))
            .child(div().min_w_0().truncate().text_color(dim(theme)).child(SharedString::from(space.name.clone())));
        let mut sections = Vec::new();
        // Reuse the Thread's approval picker, including its confirmation and agent-specific options.
        let setup = self.setup(cx);
        let mut permissions = setup.access.as_ref().map(|plan| {
            let view = cx.entity().downgrade();
            let button = Button::new("assistant-space-access")
                .label(SharedString::from(plan.words.clone()))
                .dropdown_caret(true)
                .dropdown_framed(Anchor::TopLeft, access::menu(plan, self.card_theme.clone(), &view));
            div().w_full().flex().items_center().gap(px(S2)).px(px(S2)).min_h(px(LINE_LEAST))
                .child(glyph(assets::SHIELD, crate::controls::ICON_SMALL, dim(theme)))
                .child(div().min_w_0().flex_1().truncate().text_size(px(WORDS)).text_color(theme.text).child(tr!("Agent permissions")))
                .child(named(div().min_w_0().max_w_full().child(button), || "assistant-space-access".to_string()))
                .into_any_element()
        });
        for (title, items) in [
            (tr!("General"), [
                ("assistant-space-edit", assets::PENCIL, tr!("Name, role and rules"), Act::Edit),
                ("assistant-space-agent", assets::BOT, tr!("Agent and model"), Act::Agent),
                ("assistant-space-project", assets::FOLDER, tr!("Project"), Act::Project),
            ]),
            (tr!("Activity"), [
                ("assistant-space-decisions", assets::BOOK, tr!("Memory"), Act::Open(Go::Decisions)),
                ("assistant-space-automations", assets::HISTORY, tr!("Automations"), Act::Automations),
                ("assistant-space-notifications", assets::BELL, tr!("App notifications"), Act::Notifications),
            ]),
        ] {
            let mut rows: Vec<AnyElement> = items.into_iter().map(|(id, icon, title, action)| {
                let detail = match &action {
                    Act::Edit => space.role.as_str(),
                    Act::Agent => space.chats.iter().find(|chat| chat.here).map_or("", |chat| chat.agent.as_str()),
                    Act::Project => space.project.as_str(),
                    _ => "",
                };
                let row = div().id(id).w_full().min_h(px(LINE_LEAST)).flex().items_center().gap(px(S2))
                    .px(px(S2)).cursor_pointer().shaped(Form::Control)
                    .map(|row| crate::controls::fade_fill(row, design::hover(&theme, Tone::Raised)))
                    .child(glyph(icon, crate::controls::ICON_SMALL, dim(theme)))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(WORDS)).text_color(theme.text).child(title))
                    .when(!detail.is_empty(), |row| row.child(div().flex_1().min_w_0().truncate()
                        .text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(detail.to_owned()))))
                    .child(glyph(assets::CHEVRON_RIGHT, crate::controls::ICON_SMALL, dim(theme)))
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        cx.emit(ChatEvent::AssistantSpace(action.clone()));
                    }));
                named(row, move || id.to_string()).into_any_element()
            }).collect();
            if let Some(row) = permissions.take() {
                rows.push(row);
            }
            sections.push(div().w_full().flex().flex_col().gap(px(S2))
                .child(part_title(theme, title)).child(lines(theme, rows)).into_any_element());
        }
        sections.push(self.space_connections(cx));
        let body = div().id("assistant-space-settings-body").flex_1().min_h_0().overflow_y_scroll()
            .child(in_column(div().w_full().px(px(margin)).py(px(20.0)).flex().flex_col().gap(px(24.0)).children(sections)));
        let page = div().flex_1().min_h_0().flex().flex_col().track_focus(&self.focus)
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                if view.focus.is_focused(window) && event.keystroke.key == "escape" && event.keystroke.modifiers == Default::default() {
                    cx.stop_propagation();
                    view.settings_layer(false, window, cx);
                }
            }))
            .child(in_column(div().w_full().px(px(margin)).child(head)))
            .child(body);
        named(page, || "assistant-space".to_string()).into_any_element()
    }
}
