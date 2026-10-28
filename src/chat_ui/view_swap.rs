//! What the Thread does with a preview of the session (build89, `s2` and `s3`): the rows that were read from the agent's own file stand while the
//! agent starts, and give way to the session as the agent tells it, whole and at once (`chat::ChatLog::end_preview`).
//!
//! When the rows are replaced, everything that is made of the rows is made again, as a Thread that is begun over a conversation that is there
//! already makes it (`ChatView::new`), and the list is built again from the top, at its end: the rows that the preview and the session say
//! alike at the end (the last exchange) stand where they stood, so that nothing moves, and no row is drawn twice. A reader who had gone up
//! into the preview is taken to the message they were at, found among the new rows by what it says (`ChatLog::after_swap`) and gone to as a
//! place that was kept over a trip to the agent's own screen is (`reading_place::come_back`).
//!
//! While the preview stands the field says who it connects to, and a quiet way back to the Terminal is offered after a while, as the card of
//! a start offers it (`workspace::switch_cover::OFFERS_BACK_AFTER`): the card is not up, so its button is not there.

use super::*;

/// How long a preview may stand before the way back to the Terminal is offered in the line of the field, as the card of a start offers it.
pub(super) const OFFERS_BACK_AFTER: Duration = Duration::from_secs(3);

impl ChatView {
    /// The rows that were shown were replaced whole: the list is made again over the conversation as it is now.
    pub(super) fn rebuild_after_swap(&mut self, cx: &mut Context<Self>) {
        // The message the reader was at, if they had gone up from the end, is looked for among the rows that came, and gone to by `come_back_now`
        // once the agent is up (it is, when the rows are replaced for good). A place that the window kept for this session is the older wish.
        let place = self.reading_place(cx).and_then(|at| self.terminal.read(cx).chat().and_then(|log| log.after_swap(at)));
        if self.come_back.is_none() {
            self.come_back = place;
        }
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let from = chat_msgs::first_from(&log.items);
        let heads = log.voice_starts();
        let tree = chat_tools::Tree::of(&log.items);
        let history = log.history;
        let slots = slots_when(self.thought_rows, history, &log.items, &heads, &tree, 0, &[], None);
        let sigs = signatures_from_with_tree(log, &slots, from, &tree);
        let summary = RenderSummary::compute(log, &tree);
        self.said_blocks.borrow_mut().clear();
        let rows = build_rows_range(log, &slots, &sigs, from, from..log.items.len(), summary.last_footer, &self.said_blocks);
        let mut recall = Recall::default();
        for item in &log.items {
            if let Item::User { text, files, queued: false } = item {
                recall.push(text, files);
            }
        }
        let mut took = HashMap::new();
        if log.working.is_some() {
            note_times(&mut took, &log.items);
        }
        self.waiting = waiting_at_end(log);
        self.read_mark = Some(log.items.len()).filter(|_| log.ready || !log.items.is_empty());
        self.told = log.told;
        self.swaps = log.swaps;
        self.who = log.who.clone();
        self.from = from;
        self.heads = heads;
        self.tree = tree;
        self.history = history;
        self.slots = slots;
        self.sigs = sigs;
        self.render_summary = summary;
        self.rows = rows;
        self.recall = recall;
        self.took = took;
        // What was opened, kept or marked on the rows that went is of those rows.
        self.flipped.clear();
        self.folds.clear();
        self.stamps.clear();
        self.strips.borrow_mut().clear();
        self.copied = None;
        self.moves.get_mut().clear();
        self.thoughts.get_mut().clear();
        self.widened = false;
        self.hunk_states.clear();
        self.kept_turns.clear();
        self.revert_confirm = None;
        self.revert_ask = None;
        self.cancelled_subagents.clear();
        self.arrived.clear();
        self.unread = 0;
        let count = self.rows.len() + usize::from(from > 0);
        self.list.update(cx, |list, cx| list.reset(count, cx));
    }

    /// Notes when the rows of a preview first stood (on the clock of the motion, which a test moves), and asks to be drawn again when `OFFERS_BACK_AFTER`
    /// is over, for the way back to appear.
    pub(super) fn note_preview(&mut self, cx: &mut Context<Self>) {
        let on = self.terminal.read(cx).chat().is_some_and(|log| log.previewing() && !log.over);
        if !on {
            self.previewed = None;
            return;
        }
        if self.previewed.is_none() {
            self.previewed = Some(widgets::now());
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(OFFERS_BACK_AFTER).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
    }

    /// The way back to the Terminal, in the line of the field: a quiet word that is a button, offered once the preview has stood for
    /// `OFFERS_BACK_AFTER` and the agent is still not up. Nothing before that, so that a start that is quick never shows it.
    pub(super) fn way_back(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if widgets::now().saturating_duration_since(self.previewed?) < OFFERS_BACK_AFTER {
            return None;
        }
        let view = cx.weak_entity();
        let button = widgets::button("chat-back-to-terminal", "Back to Terminal", widgets::Kind::Quiet, self.theme).on_click(
            move |_: &ClickEvent, _, cx| {
                view.update(cx, |_, cx| cx.emit(ChatEvent::OpenTerminal)).ok();
            },
        );
        Some(named(button, || "chat-back-to-terminal".to_string()).into_any_element())
    }
}
