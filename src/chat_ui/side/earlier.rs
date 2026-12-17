//! What a Thread remembers of its side's earlier questions (b2432): the newest five that were asked and answered, for as long as the Thread is open and no longer. A card
//! that is asked for again lists them in a quiet block over its rows, each a line that opens to its answer, so that what was asked a minute ago is read again and not asked
//! twice. The agents that keep such a list (omp's `/btw` history, Claude Code's list of its side questions) keep it as long as their own session; so does this one, in the
//! window's memory: nothing is written to a file and nothing is put in the Thread.

use super::*;
use crate::chat::Item;
use crate::chat_ui::code_blocks;
use gpui_kit::ClickEvent;

/// How many exchanges a Thread keeps: the newest ones.
pub(super) const KEPT: usize = 5;

/// How tall a line of the block is: the one dim line that the card draws under a question (`live::LINE`).
const LINE: f32 = live::LINE;
/// The most that the block is tall, and the share of the pane that it may take: past either it scrolls, so that the rows and the field under it keep their room.
const MOST: f32 = 240.0;
const SHARE: f32 = 0.35;

/// A question that was put to a side and the answer that came back, as the words of the rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Exchange {
    pub question: String,
    pub answer: String,
}

/// The exchanges of a side's log that were asked and answered, in the order they were asked. A question with no words of an answer is none, and neither is one whose turn
/// is not over: a side takes its next question only after it has answered the last, so a later question means the turn is over, and the last one is over when a footer
/// comes after its last words (the footer that ended an earlier turn may stand after a question that waited, so it is not enough that one is there).
pub(super) fn answered(items: &[Item]) -> Vec<Exchange> {
    let asked: Vec<usize> = items.iter().enumerate().filter(|(_, item)| matches!(item, Item::User { queued: false, .. })).map(|(at, _)| at).collect();
    let mut found = Vec::new();
    for (n, &from) in asked.iter().enumerate() {
        let Item::User { text, .. } = &items[from] else { continue };
        // What the question was asked with (the brief of a side with no fork, the replies that were picked for it) is not part of it.
        let text = crate::chat_restart::displayed_user_text(text);
        let turn = &items[from + 1..asked.get(n + 1).copied().unwrap_or(items.len())];
        let last_footer = turn.iter().rposition(|item| matches!(item, Item::Footer { .. }));
        let last_words = turn.iter().rposition(|item| matches!(item, Item::Said(_)));
        let over = n + 1 < asked.len() || last_footer > last_words;
        let words: Vec<&str> = turn.iter().filter_map(|item| if let Item::Said(words) = item { Some(words.trim()) } else { None }).filter(|words| !words.is_empty()).collect();
        if over && !words.is_empty() && !text.trim().is_empty() {
            found.push(Exchange { question: text.trim().to_string(), answer: words.join("\n\n") });
        }
    }
    found
}

/// What a Thread has kept of its side, oldest first and never more than `KEPT`.
#[derive(Clone, Default)]
pub(super) struct Earlier(Vec<Exchange>);

impl Earlier {
    /// The exchanges of a card that ended go after what was kept, and the oldest go when there are more than `KEPT`.
    pub(super) fn remember(&mut self, done: Vec<Exchange>) {
        self.0.extend(done);
        let over = self.0.len().saturating_sub(KEPT);
        self.0.drain(..over);
    }

    /// What a card that is made now lists.
    pub(super) fn list(&self) -> Vec<Exchange> {
        self.0.clone()
    }

    /// The questions, for the tests.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn questions(&self) -> Vec<String> {
        self.0.iter().map(|exchange| exchange.question.clone()).collect()
    }
}

/// A question as one line: the lines that it was written in run together, for the block shows each in a line of its own height.
pub(super) fn one_line(question: &str) -> SharedString {
    question.split_whitespace().collect::<Vec<_>>().join(" ").into()
}

impl SideCard {
    /// What the Thread remembered of its earlier questions on the side, listed over the rows of this card.
    pub(super) fn with_earlier(mut self, earlier: Vec<Exchange>) -> Self {
        self.earlier = earlier;
        self
    }

    /// The exchanges of this card that were asked and answered: what the Thread keeps when the card ends.
    pub(super) fn answered(&self, cx: &App) -> Vec<Exchange> {
        self.terminal.read(cx).chat().map(|log| answered(&log.items)).unwrap_or_default()
    }

    /// A line of the block was pressed: its answer opens, or shuts where it was open.
    fn toggle_earlier(&mut self, at: usize, cx: &mut Context<Self>) {
        if !self.earlier_open.remove(&at) {
            self.earlier_open.insert(at);
        }
        cx.notify();
    }

    /// The block over the rows: a dim line for each earlier question, oldest first so that the newest is the one nearest the new rows, and under a line that is open the
    /// answer it had, in the quiet ink. None where the Thread remembers nothing, and while the card says that its side failed (it says why, and `Try again` begins another).
    pub(super) fn earlier_block(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.earlier.is_empty() || matches!(self.phase, Phase::Failed(_)) {
            return None;
        }
        let (theme, door) = (self.theme, self.view.downgrade());
        let mut lines = Vec::new();
        for (at, exchange) in self.earlier.iter().enumerate() {
            let open = self.earlier_open.contains(&at);
            let line = named(
                div()
                    .id(("chat-side-earlier-line", at))
                    .w_full()
                    .h(px(LINE))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(S1))
                    .cursor_pointer()
                    .text_size(px(THREAD_META))
                    .text_color(dim(theme))
                    .child(div().flex_none().child(if open { "\u{25be}" } else { "\u{25b8}" }))
                    .child(div().min_w_0().truncate().child(one_line(&exchange.question)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_earlier(at, cx))),
                move || format!("chat-side-earlier-{at}"),
            );
            let answer = open.then(|| {
                named(
                    div()
                        .w_full()
                        .flex_none()
                        .pl(px(S3 + S1))
                        .pb(px(S2))
                        .child(code_blocks::prose_view_inked(("chat-side-earlier-answer", at), exchange.answer.clone().into(), theme, Some(dim(theme)), &door)),
                    move || format!("chat-side-earlier-{at}-answer"),
                )
            });
            lines.push(div().w_full().flex_none().flex().flex_col().child(line).children(answer));
        }
        let room = self.room.get().1;
        let most = if room > 0.0 { MOST.min(room * SHARE) } else { MOST };
        let scroll = div().id("chat-side-earlier-scroll").w_full().flex().flex_col().max_h(px(most)).overflow_y_scroll().px(px(S3)).children(lines);
        Some(named(div().flex_none().w_full().pb(px(S1)).child(scroll), || "chat-side-earlier".to_string()).into_any_element())
    }
}
