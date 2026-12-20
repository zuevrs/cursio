//! What the Thread does with a preview of the session (build89, `s2` and `s3`): the rows that were read from the agent's own file stand while the
//! agent starts, and give way to the session as the agent tells it, whole and at once (`chat::ChatLog::end_preview`).
//!
//! When the rows are replaced, everything that is made of the rows is made again, as a Thread that is begun over a conversation that is there
//! already makes it (`ChatView::new`). The list is not: the rows that the preview and the session say alike (found by what they say, from the end,
//! `ChatLog::swapped`) stay in it as they are, and only what lies between them is replaced (`splice_between`), so that the row at the top of a
//! reader who had gone up stands where they stood, and no row is drawn twice. A reader at the end has the list made again at its end, which is
//! where they stay (and is what a Thread that loaded the session has). Where no row is the same (the file was not the session) the list is made
//! again too, and a reader who had gone up is taken to the message they were at by what it says, as a place that was kept over a trip to the
//! agent's own screen is (`reading_place::come_back`).
//!
//! While the preview stands the field says who it connects to, and a quiet way back to the Terminal is offered after a while, as the card of
//! a start offers it (`workspace::switch_cover::OFFERS_BACK_AFTER`): the card is not up, so its button is not there. The way back stands in the
//! pill on the field's top edge, where the words of a start stand when there is no preview (`view_strips::edge`).

use super::*;
use std::ops::Range;

/// How long a preview may stand before the way back to the Terminal is offered on the field's top edge, as the card of a start offers it.
pub(super) const OFFERS_BACK_AFTER: Duration = Duration::from_secs(3);

/// Where the rows of a swap are built from: the cut of a long conversation (`chat_msgs::first_from`), which is what lets a session of thousands of
/// items cost what its last rows cost.
#[cfg(not(test))]
fn built_from(items: &[Item]) -> usize {
    chat_msgs::first_from(items)
}

/// The same, with a seam for a test (`build_every_row`): a swap that is put back to the slow path builds every row of the session, and the test
/// of what a swap costs (`window_tests::preview_swap`) must say so then. Nothing else uses it.
#[cfg(test)]
fn built_from(items: &[Item]) -> usize {
    if EVERY_ROW.with(std::cell::Cell::get) { 0 } else { chat_msgs::first_from(items) }
}

#[cfg(test)]
thread_local! {
    static EVERY_ROW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Puts the swaps of this thread on the slow path while the returned guard lives (a test of the bound of the swap's cost).
#[cfg(test)]
pub(super) fn build_every_row() -> impl Drop {
    struct Back;
    impl Drop for Back {
        fn drop(&mut self) {
            EVERY_ROW.with(|on| on.set(false));
        }
    }
    EVERY_ROW.with(|on| on.set(true));
    Back
}

/// The list of rows is made the new one by replacing only what lies between the rows that both lists have: `pairs` are those rows, in the old list
/// and in the new one, in order and of the same number. Whether the list has the `new_count` rows that it is to have when this is done.
fn splice_between(
    list: &mut MessageScrollerState,
    pairs: &[(Range<usize>, Range<usize>)],
    old_count: usize,
    new_count: usize,
    cx: &mut Context<MessageScrollerState>,
) -> bool {
    // From the end, so that the places of the rows that are not yet looked at are the same in the old list as before.
    let (mut old_end, mut new_end) = (old_count, new_count);
    for (old, new) in pairs.iter().rev() {
        if (old.end < old_end || new.end < new_end) && !list.splice(old.end..old_end, new_end - new.end, cx) {
            return false;
        }
        (old_end, new_end) = (old.start, new.start);
    }
    if (old_end > 0 || new_end > 0) && !list.splice(0..old_end, new_end, cx) {
        return false;
    }
    list.item_count() == new_count
}

impl ChatView {
    /// The rows that were shown were replaced whole: the list is made again over the conversation as it is now.
    pub(super) fn rebuild_after_swap(&mut self, cx: &mut Context<Self>) {
        // Where the rows that the old list has and the new one will have stand in the old one: looked at before anything is replaced.
        let old_count = self.list.read(cx).item_count();
        // The rows the list has were drawn when the log had `seen` replacements: more than one may have come since, if the Thread was told of them before it was drawn.
        let seen = self.swaps;
        let kept: Vec<(usize, Range<usize>)> = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| log.swapped_since(seen).iter().enumerate().filter_map(|(old, new)| Some((new.to_owned()?, self.list_rows_of(old)?))).collect())
            .unwrap_or_default();
        // The message the reader was at, if they had gone up from the end, for a list that has to be made again: it is looked for among the rows
        // that came, and gone to by `come_back_now` once the agent is up (it is, when the rows are replaced for good). A place that the window
        // kept for this session is the older wish.
        let place = self.reading_place(cx).and_then(|at| self.terminal.read(cx).chat().and_then(|log| log.after_swap_since(seen, at)));
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let from = built_from(&log.items);
        let heads = heads::of(log);
        let tree = log.tree();
        let history = log.history;
        // The words of a spoken call that a line stands for are left out of the new list as they were of the old (`call_fold.rs`).
        let talk = self.talk_now(log);
        let slots = slots_hiding_talk(self.hide_calls, self.thought_rows, self.calls, history, &log.items, &heads, &tree, &talk, 0, &[], None);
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
        self.read_mark = (log.ready || !log.items.is_empty()).then_some(log.items.len());
        self.told = log.told;
        self.swaps = log.swaps;
        self.who = log.who.clone();
        self.from = from;
        self.heads = heads;
        self.talk = talk;
        self.tree = tree;
        self.history = history;
        self.slots = slots;
        self.sigs = sigs;
        self.render_summary = summary;
        self.rows = rows;
        self.recall = recall;
        self.took = took;
        self.helper_spoke.clear();
        subagent_card::note_words(&mut self.helper_spoke, &log.items, &self.tree, &self.took, std::time::Instant::now());
        // What was opened, kept or marked on the rows that went is of those rows.
        self.flipped.clear();
        self.began_again();
        self.folds.clear();
        self.stamps.clear();
        // What the person said and the end of each turn are stamped with the time that they came, and what was told again from the session's own
        // history is not (b570): the moment that the window loaded it is no time of theirs. A thing that the file gave a time (`ChatLog::told_time`)
        // shows that, and the rest shows none; only what is after the replay (a message that came while the swap was made) is stamped here.
        sync_stamps_from(&mut self.stamps, &log.items, log.history.max(log.preview_rows()), when::wall());
        // The rows were replaced whole: none of them was seen to come.
        self.moments.whens.restart(log.items.len(), widgets::now());
        self.strips.borrow_mut().clear();
        self.copied = None;
        self.moves.get_mut().clear();
        self.widened = false;
        self.hunk_states.clear();
        self.kept_turns.clear();
        self.revert_confirm = None;
        self.revert_ask = None;
        self.cancelled_subagents.clear();
        // The list of helpers and the panel of one of them belong to the Thread that was left.
        self.subs = super::subagent_list::Hold::default();
        self.arrived.clear();
        self.unread = 0;
        // The earlier prompts go below what the Thread said; the log is not borrowed any more.
        self.read_earlier_prompts(cx);
        let count = self.rows.len() + usize::from(from > 0);
        let mut pairs: Vec<(Range<usize>, Range<usize>)> = Vec::new();
        for (item, old) in kept {
            let Some(new) = self.list_rows_of(item) else { continue };
            if old.len() == new.len() && pairs.last().is_none_or(|(before, after)| before.end <= old.start && after.end <= new.start) {
                pairs.push((old, new));
            }
        }
        // A reader at the end stays at the end whatever lies above, so for them the list is made again, as a Thread that loaded the session has it:
        // the rows are measured afresh and the Thread is the one that a start with no preview ends with. A reader who had gone up has the rows that
        // both lists have kept in place.
        let at_the_end = self.list.read(cx).is_following_tail();
        if !at_the_end && !pairs.is_empty() && self.list.update(cx, |list, cx| splice_between(list, &pairs, old_count, count, cx)) {
            return;
        }
        self.list.update(cx, |list, cx| list.reset(count, cx));
        if self.come_back.is_none() {
            self.come_back = place;
        }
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

    /// The way back to the Terminal, a quiet word that is a button, which `edge` puts into the pill on the field's top edge once the preview has
    /// stood for `OFFERS_BACK_AFTER` and the agent is still not up. Nothing before that, so that a start that is quick never shows it.
    pub(super) fn way_back(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if widgets::now().saturating_duration_since(self.previewed?) < OFFERS_BACK_AFTER {
            return None;
        }
        let view = cx.weak_entity();
        // The size of the pill that it stands in, and of the words in it (`edge`).
        let button = widgets::button("chat-back-to-terminal", tr!("Back to Terminal"), widgets::Kind::Quiet, self.theme)
            .h(px(CHIP))
            .px(px(S2))
            .text_size(px(META))
            .on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |_, cx| cx.emit(ChatEvent::OpenTerminal)).ok();
            });
        Some(named(button, || "chat-back-to-terminal".to_string()).into_any_element())
    }
}
