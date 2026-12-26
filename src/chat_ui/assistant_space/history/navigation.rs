use super::*;
use gpui_kit::ScrollAnchor;

#[derive(Default)]
pub(in crate::chat_ui::assistant_space) struct Navigation {
    pub(super) context: Option<transfer::Selection>,
    pub(super) expanded: std::collections::HashSet<String>,
    pub(super) scope: Scope,
    pub(super) query: String,
    // Several runs can open the same schedule and several rules the same card.
    selected: Option<(String, Go)>,
    rows: Vec<(String, Go)>,
    anchor: Option<ScrollAnchor>,
}

impl Navigation {
    pub(super) fn exclude_caller(&mut self) {
        if matches!(self.rows.last(), Some((_, Go::Conversation(_)))) {
            self.rows.pop();
        }
    }

    pub(super) fn reset(&mut self) {
        self.selected = None;
        self.anchor = None;
        self.rows.clear();
    }
}

impl ChatView {
    pub(super) fn begin_results(&self) {
        self.assistant_page.history_keys.borrow_mut().rows.clear();
    }

    pub(super) fn result_line(&self, name: String, title: String, detail: String, ink: gpui_kit::Hsla, go: Go, cx: &mut Context<Self>) -> AnyElement {
        let mut keys = self.assistant_page.history_keys.borrow_mut();
        let selected = keys.selected.as_ref().is_some_and(|(id, target)| id == &name && target == &go);
        let anchor = if selected { keys.anchor.clone() } else { None };
        let leads = go != Go::Nowhere;
        if leads {
            keys.rows.push((name.clone(), go.clone()));
        }
        drop(keys);
        let preview = matches!(&go, Go::Message(_)).then(|| format!("{detail}\n{title}"));
        let theme = self.theme;
        let owner = self.assistant_page.target.clone();
        let row = div().id(SharedString::from(name.clone())).w_full().min_w_0().flex().items_center().gap(px(S2))
            .when_some(preview, |row, text| row.tooltip(move |window, cx| {
                crate::widgets::tip_of(text.clone(), None, theme)(window, cx)
            }))
            .anchor_scroll(anchor).px(px(S2)).py(px(S1)).shaped(Form::Control)
            .when(leads, |row| crate::controls::fade_fill(row.cursor_pointer(), design::hover(&self.theme, Tone::Raised)))
            .when(selected, |row| row.bg(design::hover(&self.theme, Tone::Raised)))
            .child(div().flex_1().min_w_0().flex().flex_col()
                .child(div().w_full().truncate().text_size(px(WORDS)).text_color(self.theme.text).child(SharedString::from(title)))
                .child(div().w_full().truncate().text_size(px(THREAD_META)).text_color(ink).child(SharedString::from(detail))))
            .when(leads, |row| row.child(glyph(assets::CHEVRON_RIGHT, crate::controls::ICON_SMALL, dim(self.theme)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if !this.space_is_up() || this.assistant_page.tab != PageTab::History
                        || !settings::same_owner(&owner, &this.assistant_page.target)
                        || !this.space_given(false, cx).is_some_and(|given| settings::same_owner(&owner, &given.target)) {
                        return;
                    }
                    cx.emit(ChatEvent::AssistantSpace(Act::Open(go.clone())));
                })));
        named(row, move || name).into_any_element()
    }

    pub(super) fn result_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let page = &self.assistant_page;
        let mut keys = page.history_keys.borrow_mut();
        if key == "enter" {
            // A late disk read may insert rows. Never move an explicit selection to a different target.
            let target = keys.selected.as_ref().filter(|go| keys.rows.contains(go));
            if let Some((_, go)) = target.cloned() {
                drop(keys);
                cx.emit(ChatEvent::AssistantSpace(Act::Open(go)));
            }
        } else if let Some(at) = collection::position(&keys.rows, keys.selected.as_ref(), key) {
            keys.selected = Some(keys.rows[at].clone());
            let anchor = ScrollAnchor::for_handle(page.history_scroll.clone());
            anchor.scroll_to(window, cx);
            keys.anchor = Some(anchor);
            cx.notify();
        }
    }
}
