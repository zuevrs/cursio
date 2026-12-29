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
        self.assistant_page.selection = None;
        cx.notify();
    }

    pub(crate) fn transfer_pending(&self, rows: &[Transfer]) -> bool {
        let Some(target) = self.assistant_page.target.as_ref() else { return false };
        if !rows.first().is_some_and(|row| row.owner == target.assistant && row.project == target.project
            && target.binding.as_deref() == Some(row.destination.as_str())) {
            return false;
        }
        match &self.assistant_page.selection {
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

}
