//! Only an explicit visit includes results from other permitted Projects.
//! Preview and insertion share the same bounded text.
use super::*;

impl Transfer {
    fn block(&self) -> String {
        let thread = tr_f!("From Thread {number}", number = self.number);
        self.draft(&format!("{} · {thread}", self.origin), tr!("Result"))
    }
}

impl ChatView {
    pub(crate) fn cancel_context(&mut self, cx: &mut Context<Self>) {
        self.assistant_page.history_keys.get_mut().context = None;
        self.assistant_page.history_scroll.set_offset(gpui_kit::Point::default());
        cx.notify();
    }

    pub(crate) fn transfer_pending(&self, rows: &[Transfer]) -> bool {
        let keys = self.assistant_page.history_keys.borrow();
        let Some(target) = self.assistant_page.target.as_ref() else { return false };
        if !rows.first().is_some_and(|row| row.owner == target.assistant && row.project == target.project
            && target.binding.as_deref() == Some(row.destination.as_str())) {
            return false;
        }
        match &keys.context {
            Some(selection) => selection.confirms(rows),
            None => matches!(rows, [row] if row.source_project == row.project),
        }
    }

    pub(crate) fn append_transfer(&mut self, rows: &[Transfer], window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(first) = rows.first() else { return false };
        let scope = format!("{}:{}", first.owner, first.project);
        if self.terminal.read(cx).draft_scope() != Some(scope.as_str()) || self.draft_kept_for_switch {
            return false;
        }
        let blocks = rows.iter().map(Transfer::block).collect::<Vec<_>>();
        let current = self.draft(cx);
        let words = transfer::missing(&current, blocks.iter().map(String::as_str));
        if !words.is_empty() {
            // Reserve the entire draft using the same scoped keys and newline policy
            // as add_text. A failed write must leave the field and the picks intact.
            let Some(state) = crate::scrollsave::draft_state_dir() else { return false };
            let keys = self.draft_keys_all(cx);
            let mut draft = self.draft_now(cx);
            if keys.is_empty() || !draft.text.ends_with(&current) {
                return false;
            }
            draft.text.push_str(&crate::chat_ui::added(&current, &words));
            if crate::scrollsave::write_chat_draft_whole_in(&state, &keys, &draft).is_err() {
                return false;
            }
        }
        self.cancel_context(cx);
        self.open_space_thread(window, cx);
        if !words.is_empty() {
            self.add_text(&words, window, cx);
        }
        true
    }

    pub(super) fn context_bar(&self, space: &Space, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mut keys = self.assistant_page.history_keys.borrow_mut();
        let bar = div().w_full().flex().flex_wrap().items_center().gap(px(S2)).px(px(S2)).mt(px(S2));
        let Some(selection) = &mut keys.context else {
            let open = crate::controls::chip("assistant-context-open", tr!("Choose results"), theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.assistant_page.saved_search.get_mut().take();
                    let keys = this.assistant_page.history_keys.get_mut();
                    keys.reset();
                    keys.context = Some(transfer::Selection::default());
                    this.assistant_page.history_scroll.set_offset(gpui_kit::Point::default());
                    cx.notify();
                }));
            return bar.child(named(open, || "assistant-context-open".to_string())).into_any_element();
        };
        if selection.reconcile(&space.transfers) {
            selection.changed = true;
        }
        let cancel = crate::controls::chip("assistant-context-cancel", tr!("Cancel"), theme)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.cancel_context(cx);
            }));
        let other = selection.other_projects;
        let scope = crate::controls::chip("assistant-context-projects", tr!("Other Projects"), theme)
            .selected(other)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                if let Some(pick) = &mut this.assistant_page.history_keys.get_mut().context {
                    if other {
                        pick.restrict();
                    } else {
                        pick.other_projects = true;
                    }
                    this.assistant_page.history_scroll.set_offset(gpui_kit::Point::default());
                    cx.notify();
                }
            }));
        let mut bar = bar.child(named(cancel, || "assistant-context-cancel".to_string()));
        if other || space.transfers.values().any(|row| row.source_project != row.project) {
            bar = bar.child(named(scope, || "assistant-context-projects".to_string()));
        }
        if !selection.chosen.is_empty() && !selection.changed {
            let rows = selection.chosen.clone();
            let label = format!("{} ({})", tr!("Add to draft"), rows.len());
            let add = crate::controls::chip("assistant-context-add", SharedString::from(label), theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if this.space_is_up() && this.space_view().tab == PageTab::History && this.transfer_pending(&rows)
                        && this.space_given(false, cx).is_some_and(|given| settings::same_owner(&this.assistant_page.target, &given.target)) {
                        cx.emit(ChatEvent::AssistantSpace(Act::DraftResult(rows.clone())));
                    }
                }));
            bar = bar.child(named(add, || "assistant-context-add".to_string()));
        }
        bar.into_any_element()
    }

    pub(in crate::chat_ui::assistant_space) fn context_rows(&self, space: &Space, words: &[String], cx: &mut Context<Self>) -> Option<Vec<AnyElement>> {
        let keys = self.assistant_page.history_keys.borrow();
        let pick = keys.context.as_ref()?;
        let mut rows = Vec::new();
        if pick.changed {
            rows.push(self.nothing_words(tr!("Results changed. Check your selection again.")));
        }
        let mut available = space.transfers.values().filter(|row| {
            (pick.other_projects || row.project == row.source_project)
                && records::contains(words, &[&row.title, &row.summary, &row.origin])
                && !pick.chosen.contains(row)
        }).collect::<Vec<_>>();
        available.sort_by(|a, b| b.changed.cmp(&a.changed).then_with(|| a.task.cmp(&b.task)));
        if self.assistant_page.oldest_first {
            available.reverse();
        }
        let empty = pick.chosen.is_empty() && available.is_empty();
        let mut group = div().w_full().flex().flex_col().gap(px(S2));
        let mut local = 0;
        let mut other = 0;
        for (index, row) in pick.chosen.iter().chain(available).enumerate() {
            let selected = index < pick.chosen.len();
            let name = if row.source_project == row.project {
                let name = format!("assistant-context-item-{local}");
                local += 1;
                name
            } else {
                let name = format!("assistant-context-other-{other}");
                other += 1;
                name
            };
            let label = if selected { tr!("Remove") } else { tr!("Select") };
            let preview = row.block();
            let thread = tr_f!("Thread {number}", number = row.target_number);
            let destination = format!("{} · {} · {thread}", tr!("Draft in"), row.target);
            let item = row.clone();
            let toggle = crate::controls::chip(SharedString::from(name.clone()), label, self.theme)
                .selected(selected)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if let Some(selection) = &mut this.assistant_page.history_keys.get_mut().context
                        && selection.chosen.contains(&item) == selected {
                        selection.toggle(&item);
                        selection.changed = false;
                        cx.notify();
                    }
                }));
            group = group.child(div().w_full().flex().items_center().gap(px(S2))
                .child(div().min_w_0().flex_1().flex().flex_col()
                    .child(div().text_size(px(THREAD_META)).text_color(dim(self.theme)).child(SharedString::from(destination)))
                    .child(div().text_size(px(WORDS)).text_color(self.theme.text).child(SharedString::from(preview))))
                .child(named(toggle, || name)));
        }
        if empty {
            rows.push(self.nothing_words(tr!("No matches")));
        } else {
            rows.push(group.into_any_element());
        }
        Some(rows)
    }
}
