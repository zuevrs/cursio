use super::*;

impl ChatView {
    // Only the field's own Return and Send button call this. Programmatic sends,
    // reviewed prompts and queue drains must bypass it.
    fn local_action_allowed(&self, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        let facts = self.send_facts(cx);
        !terminal.picks_wait && !terminal.pointer_waits && !self.words_wait()
            && !facts.working && !facts.stopping && !facts.asked && !facts.files
            && self.waiting == 0 && self.held.is_empty() && !self.restarting
            && self.edit_session.is_none() && self.editing.is_none()
            && self.recall.at.is_none() && !self.code.here()
            && self.composer.read(cx).tokens().is_empty()
            && terminal.chat().is_some_and(|log| log.ready && !log.over)
    }

    pub(super) fn offer_new_chat(&mut self, cx: &mut Context<Self>) -> bool {
        if self.assistant_page.target.is_none() {
            return false;
        }
        let field = self.composer.read(cx);
        let draft = field.value();
        if super::assistant_command::intent(draft.as_ref()).is_none() {
            return false;
        }
        let allowed = self.local_action_allowed(cx);
        if self.assistant_page.confirmation.offer(draft.as_ref(), self.assistant_page.target.clone(), allowed) {
            cx.notify();
            return true;
        }
        false
    }

    /// Consume the local command only after its new conversation actually opened.
    pub(crate) fn new_thread_opened(&mut self, command: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.draft(cx) == command && super::assistant_command::intent(command).is_some()
            && self.composer.read(cx).tokens().is_empty() && self.files.is_empty()
        {
            self.composer.update(cx, |input, cx| input.set_value("", window, cx));
            self.keep_draft(cx);
            cx.notify();
        }
    }

    pub(super) fn cancel_new_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.assistant_page.confirmation.cancel() {
            return false;
        }
        self.composer.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
        true
    }

    pub(super) fn new_chat_question(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let press = self.assistant_page.confirmation.pending()?;
        let theme = self.theme;
        let cancel = widgets::button("assistant-command-cancel", tr!("Cancel"), widgets::Kind::Secondary, theme)
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.cancel_new_chat(window, cx);
            }));
        let question = tr_f!("Start a new Thread with {name}?", name = press.name);
        let create = widgets::button("assistant-command-create", tr!("New Thread"), widgets::Kind::Secondary, theme)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                let current = this.local_action_allowed(cx).then_some(&this.assistant_page.target).and_then(Option::as_ref);
                if let Some(target) = this.assistant_page.confirmation.accept(&press, current) {
                    cx.emit(ChatEvent::AssistantSpace(SpaceAct::ConfirmedThread(target)));
                }
                cx.notify();
            }));
        Some(div().w_full().min_w_0().flex().flex_col().gap(px(4.0)).p(px(6.0))
            .text_color(theme.text).child(question)
            .child(div().flex().flex_wrap().gap(px(4.0))
                .child(named(div().child(cancel), || "assistant-command-cancel".to_string()))
                .child(named(div().child(create), || "assistant-command-create".to_string())))
            .into_any_element())
    }
}
