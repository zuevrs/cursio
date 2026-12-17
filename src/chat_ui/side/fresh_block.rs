//! The replies that the Thread completed while its side was open, in the card (`fresh`): a quiet line under the head says how many there are, opens to a line for each, and a
//! reply that the person picks goes along with the next question, shown above the field until it goes. Nothing is picked for the person and nothing goes by itself: the side
//! does not have these replies, and it is told only of those that the person chose, once.

use super::fresh::{self, Reply};
use super::*;
use crate::chat_ui::code_blocks;
use crate::design::card as anatomy;
use gpui_kit::ClickEvent;

/// How tall a line of the block is: the one dim line that the card draws under a question (`live::LINE`).
const LINE: f32 = live::LINE;
/// The most that the list is tall, and the share of the pane that it may take: past either it scrolls, so that the rows and the field under it keep their room.
const MOST: f32 = 200.0;
const SHARE: f32 = 0.3;

/// What the card says when a reply that was picked is not what the Thread says any more.
pub(super) const LEFT_OUT: &str = tr_const!("A reply you picked has changed in the Thread, so it was left out.");

impl SideCard {
    /// The replies of the Thread that this side does not have and was not handed: none where the Thread is another session or another agent than the side was made beside.
    pub(super) fn fresh_replies(&self, cx: &App) -> Vec<Reply> {
        self.parent.read(cx).chat().map(|log| self.known.fresh(log, &self.handed)).unwrap_or_default()
    }

    /// The line that opens the list was pressed.
    fn toggle_fresh(&mut self, cx: &mut Context<Self>) {
        self.fresh_open = !self.fresh_open;
        cx.notify();
    }

    /// A reply's line was pressed: its words open under it, or shut where they were open.
    fn toggle_fresh_read(&mut self, nth: usize, cx: &mut Context<Self>) {
        if !self.fresh_read.remove(&nth) {
            self.fresh_read.insert(nth);
        }
        cx.notify();
    }

    /// A reply is picked for the next question, or let go where it was.
    fn toggle_pick(&mut self, reply: Reply, cx: &mut Context<Self>) {
        match self.picked.iter().position(|picked| picked.key() == reply.key()) {
            Some(at) => {
                self.picked.remove(at);
            }
            None => self.picked.push(reply),
        }
        cx.notify();
    }

    /// A reply that was picked is taken out of the question.
    fn unpick(&mut self, key: &(fresh::Source, u64), cx: &mut Context<Self>) {
        self.picked.retain(|picked| picked.key() != *key);
        cx.notify();
    }

    /// The replies that were picked and are still what the Thread says (`fresh::still_standing`): those that changed or went are dropped, and whether any was.
    fn drop_what_changed(&mut self, cx: &App) -> bool {
        if self.picked.is_empty() {
            return false;
        }
        let standing = self.parent.read(cx).chat().map(|log| fresh::still_standing(&self.picked, &self.known, log)).unwrap_or_default();
        let dropped = standing.len() < self.picked.len();
        self.picked = standing;
        dropped
    }

    /// Before the card is drawn: a pick that the Thread has changed under it is dropped, and the card says so once.
    pub(super) fn settle_picks(&mut self, cx: &App) {
        if self.drop_what_changed(cx) {
            self.said = Some(tr!(LEFT_OUT).into());
        }
    }

    /// The words that go before the next question: the replies that were picked, as the Thread says them now. None where nothing is picked or nothing that was picked stands.
    pub(super) fn picked_for_question(&mut self, cx: &App) -> Option<String> {
        if self.drop_what_changed(cx) {
            self.said = Some(tr!(LEFT_OUT).into());
        }
        let words: Vec<String> = self.picked.iter().map(|reply| reply.words.clone()).collect();
        (!words.is_empty()).then(|| crate::chat_restart::picked_context(&words))
    }

    /// The question went with the replies that were picked: they are handed, and are not offered or sent again.
    pub(super) fn hand_over(&mut self) {
        for reply in self.picked.drain(..) {
            self.handed.insert(reply.key());
        }
        self.fresh_read.clear();
    }

    /// The block under the head: one dim line that says how many replies the Thread completed that the side does not have, and, where it is open, a line for each (its first
    /// words, a press on it opens the whole of it) with the word that picks it for the next question. None where there are none, and while the card says that its side failed.
    pub(super) fn fresh_block(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if matches!(self.phase, Phase::Failed(_)) {
            return None;
        }
        let fresh = self.fresh_replies(cx);
        if fresh.is_empty() {
            return None;
        }
        let (theme, door) = (self.theme, self.view.downgrade());
        let head = named(
            div()
                .id("chat-side-fresh-head")
                .w_full()
                .h(px(LINE))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(S1))
                .cursor_pointer()
                .text_size(px(THREAD_META))
                .text_color(dim(theme))
                .child(div().flex_none().child(if self.fresh_open { "\u{25be}" } else { "\u{25b8}" }))
                .child(div().min_w_0().truncate().child(tr_n!(fresh.len(), "{n} new reply in the Thread", "{n} new replies in the Thread")))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_fresh(cx))),
            || "chat-side-fresh-head".to_string(),
        );
        let list = self.fresh_open.then(|| {
            let mut lines = Vec::new();
            for (at, reply) in fresh.iter().enumerate() {
                let nth = reply.source.nth;
                let picked = self.picked.iter().any(|picked| picked.key() == reply.key());
                let open = self.fresh_read.contains(&nth);
                let for_pick = reply.clone();
                let read = named(
                    div()
                        .id(("chat-side-fresh-read", at))
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .items_center()
                        .gap(px(S1))
                        .cursor_pointer()
                        .child(div().flex_none().child(if open { "\u{25be}" } else { "\u{25b8}" }))
                        .child(div().min_w_0().truncate().child(reply.preview()))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_fresh_read(nth, cx))),
                    move || format!("chat-side-fresh-{at}"),
                );
                let pick = named(
                    div()
                        .id(("chat-side-fresh-pick", at))
                        .flex_none()
                        .cursor_pointer()
                        .text_color(if picked { theme.text } else { dim(theme) })
                        .hover(move |style| style.text_color(theme.text))
                        .child(if picked { tr!("Picked") } else { tr!("Pick") })
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_pick(for_pick.clone(), cx))),
                    move || format!("chat-side-fresh-pick-{at}"),
                );
                let line = div().w_full().h(px(LINE)).flex_none().flex().items_center().gap(px(S2)).text_size(px(THREAD_META)).text_color(dim(theme)).child(read).child(pick);
                let words = open.then(|| {
                    named(
                        div()
                            .w_full()
                            .flex_none()
                            .pl(px(S3 + S1))
                            .pb(px(S2))
                            .child(code_blocks::prose_view_inked(("chat-side-fresh-words", at), reply.words.clone().into(), theme, Some(dim(theme)), &door)),
                        move || format!("chat-side-fresh-{at}-words"),
                    )
                });
                lines.push(div().w_full().flex_none().flex().flex_col().child(line).children(words));
            }
            let room = self.room.get().1;
            let most = if room > 0.0 { MOST.min(room * SHARE) } else { MOST };
            named(div().id("chat-side-fresh-scroll").w_full().flex().flex_col().max_h(px(most)).overflow_y_scroll().children(lines), || "chat-side-fresh-list".to_string())
        });
        Some(named(div().flex_none().w_full().flex().flex_col().px(px(S3)).pb(px(S1)).child(head).children(list), || "chat-side-fresh".to_string()).into_any_element())
    }

    /// What the next question goes with, above the field: one dim line that says so and a line for each reply that was picked, with the word that takes it out again. The words go
    /// once, with the question, and the rows show the question alone. None where nothing is picked.
    pub(super) fn context_strip(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.picked.is_empty() {
            return None;
        }
        let theme = self.theme;
        let title = named(
            div().w_full().h(px(LINE)).flex_none().flex().items_center().text_size(px(THREAD_META)).text_color(dim(theme)).child(tr!("With your next question")),
            || "chat-side-context-title".to_string(),
        );
        let mut rows = vec![title];
        for (at, reply) in self.picked.iter().enumerate() {
            let key = reply.key();
            let remove = named(
                div()
                    .id(("chat-side-context-remove", at))
                    .flex_none()
                    .cursor_pointer()
                    .text_color(dim(theme))
                    .hover(move |style| style.text_color(theme.text))
                    .child(tr!("Remove"))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.unpick(&key, cx))),
                move || format!("chat-side-context-remove-{at}"),
            );
            rows.push(named(
                div()
                    .w_full()
                    .h(px(LINE))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .text_size(px(THREAD_META))
                    .text_color(theme.text)
                    .child(div().flex_1().min_w_0().truncate().child(reply.preview()))
                    .child(remove),
                move || format!("chat-side-context-{at}"),
            ));
        }
        Some(named(div().w_full().flex_none().flex().flex_col().px(px(anatomy::PAD)).pb(px(S1)).children(rows), || "chat-side-context".to_string()).into_any_element())
    }
}
