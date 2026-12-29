//! The helpers that a Manager began and that are over (`build62_family_remembered`, the owner's answer A to question 3 of
//! `research17_orchestration_gap`: "keep a small file of who started whom; closed helpers stay on the Board with a 'bring back' button"):
//! under the card of the Manager, after the cards of the helpers that are alive, a block that says `Closed` and a row for each of the newest
//! six (one line says how many more there are), each with the helper's name, its agent, how it ended and how long ago, and a button that
//! starts it again in the session it was in.
//!
//! Bring back is ONE launch under the Manager (`Session::bring_back`, the same request as `cursio agent start`), so the caps of `[orchestration]`
//! and the power rule are the server's to say, and the words it refuses with stand on the row. A helper that has no way back says why in four
//! words and has no button. The memory is the server's (`lineage`, `server_lineage`); this is only how the Board tells it. What a row says,
//! how high the block is and which card of a lane carries it are plain functions; the elements only lay those out.

use super::*;
use crate::lineage::{End, NoWay};
use crate::wire::Closed;

/// How many rows the block draws: the rest are one line (`and 3 more`).
const SHOWN: usize = 6;
/// How long a press waits for the server before its button is itself again, and how long the words of a refusal stay on the row.
const BACK_WAIT: Duration = Duration::from_secs(10);
const REFUSED_FOR: Duration = Duration::from_secs(60);
/// The air over the block (from the card above it), the line that says `Closed` and the air under it.
const OVER: f32 = design::SM;
const LABEL_H: f32 = 16.0;
const LABEL_GAP: f32 = design::XS;
/// A row: its line of name and button (as high as a control), the line that says how it ended, and where there is more to say, the line
/// of the cause that it cannot be brought back (one) and the words of a refusal (up to two).
const NAME_H: f32 = anatomy::ROW;
const WORDS_H: f32 = anatomy::SUB_LINE;
const NOTE_LINES: usize = 2;
/// The line `and 3 more`.
const MORE_H: f32 = 16.0;

/// How a helper ended, in the words of its row.
fn outcome(how: End) -> &'static str {
    match how {
        End::Done => tr!("Done"),
        End::Failed => tr!("Failed"),
        End::Closed => tr!("Closed"),
        End::Lost => tr!("Lost when Cursio restarted"),
    }
}

/// Why a helper cannot be brought back, in four words: what its row says in place of the button.
fn cause(no_way: NoWay) -> &'static str {
    match no_way {
        NoWay::Agent => tr!("Not a known agent"),
        NoWay::Session => tr!("Never said its session"),
        NoWay::Resume => tr!("Agent cannot be resumed"),
    }
}

/// The line under the rows that are not drawn: `and 3 more`.
fn more_words(more: usize) -> String {
    tr_f!("and {more} more", more = more)
}

/// What a row says while the server holds its press for a place (`Session::back_waits`), in the words that a start on the command line says when it waits: `ahead` is how many starts of the Manager asked before it.
fn waiting_words(ahead: u32) -> String {
    if ahead == 0 { tr!("Waiting for a place").to_string() } else { tr_f!("Waiting for a place, {} before it", ahead) }
}

/// What a row says of one helper that is over.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    /// The helper's entry in the Manager's memory (`Closed::id`): what a press names.
    id: u64,
    /// The pane that began it: the one that Bring back starts the new helper under.
    manager: PaneId,
    /// What it was called, or its agent's name, or `Helper`.
    title: String,
    /// `Claude Code · Done 5m ago`: its agent, how it ended and how long ago.
    words: String,
    /// Whether there is a way back, or why there is none.
    way: Result<(), &'static str>,
    /// What the server refused the last press with, while that is news.
    note: Option<String>,
    /// A press waits for the server's answer: the button says so and is dimmed.
    waiting: bool,
    /// How many starts of the Manager asked before this helper's press, while the server holds the press for a place (every place for helpers is taken): the row says that it waits, in a line of its own that goes when the place comes.
    queue: Option<u32>,
}

/// The row of one helper that the server told of, `note` being what the last press was refused with and `waiting` whether a press is still
/// to be answered.
fn row_of(manager: PaneId, closed: &Closed, note: Option<String>, waiting: bool) -> Row {
    let name = closed.name.trim();
    let agent = closed.agent.as_deref().filter(|agent| !agent.is_empty());
    let ended = format!("{} {}", outcome(closed.how), crate::elapsed::ago(closed.ago()));
    let (title, words) = match (name.is_empty(), agent) {
        (false, Some(agent)) => (name.to_string(), format!("{agent} \u{b7} {ended}")),
        (false, None) => (name.to_string(), ended),
        // A worker that had no name is told by its agent, which then says no more than once.
        (true, Some(agent)) => (agent.to_string(), ended),
        (true, None) => (tr!("Worker").to_string(), ended),
    };
    let way = match (&closed.way, closed.no_way) {
        (Some(_), _) => Ok(()),
        (None, Some(why)) => Err(cause(why)),
        (None, None) => Err(cause(NoWay::Resume)),
    };
    Row { id: closed.id, manager, title, words, way, note, waiting, queue: None }
}

/// How high a row is: its two lines and what more it has to say.
fn row_h(row: &Row) -> f32 {
    let cause = if row.way.is_err() { WORDS_H } else { 0.0 };
    let queue = if row.queue.is_some() { WORDS_H } else { 0.0 };
    let note = if row.note.is_some() { NOTE_LINES as f32 * WORDS_H } else { 0.0 };
    NAME_H + WORDS_H + cause + queue + note
}

/// The block that stands under a family's last card: the newest helpers of its Manager that are over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace::overview) struct Block {
    /// The tab whose card heads the family: the number that the names a script knows the parts by carry.
    head: usize,
    rows: Vec<Row>,
    /// How many helpers more there are than the rows that are drawn.
    more: usize,
}

impl Block {
    /// The block of these rows, newest first as they are given: the first `SHOWN` are drawn and the rest counted. None for none.
    fn of(head: usize, mut rows: Vec<Row>) -> Option<Block> {
        if rows.is_empty() {
            return None;
        }
        let more = rows.len().saturating_sub(SHOWN);
        rows.truncate(SHOWN);
        Some(Block { head, rows, more })
    }

    /// How high the block is: the air over it, the line `Closed`, the rows with the room between, and the line for the rest.
    fn height(&self) -> f32 {
        let rows = self.rows.iter().map(row_h).sum::<f32>() + anatomy::ROW_GAP * self.rows.len().saturating_sub(1) as f32;
        let more = if self.more > 0 { anatomy::ROW_GAP + MORE_H } else { 0.0 };
        OVER + LABEL_H + LABEL_GAP + rows + more
    }

    /// The helper that a press of `Bring back` by name starts: the newest row whose own button would be answered, which is one that has a way back and is not waiting for the server already. The Manager's
    /// pane and the entry of the helper, which is what the button's press names (`board_bring_back`), and the words that tell the helper apart: its name, its agent, how it ended and how long ago.
    pub(in crate::workspace::overview) fn to_bring_back(&self) -> Option<(PaneId, u64, String)> {
        let row = self.rows.iter().find(|row| row.way.is_ok() && !row.waiting)?;
        Some((row.manager, row.id, format!("{} \u{b7} {}", row.title, row.words)))
    }

    /// What the block says, a line for each part, for a script (`describe`).
    pub(in crate::workspace::overview) fn describe(&self) -> Vec<String> {
        let mut lines = vec![format!("closed: {} shown, {} more", self.rows.len(), self.more)];
        for (n, row) in self.rows.iter().enumerate() {
            let way = match row.way {
                Ok(()) if row.waiting => Act::BringBack.said(true).to_string(),
                Ok(()) => Act::BringBack.label().to_string(),
                Err(why) => why.to_string(),
            };
            let queue = row.queue.map(|ahead| format!(" | {}", waiting_words(ahead))).unwrap_or_default();
            let note = row.note.as_deref().map(|note| format!(" | {note}")).unwrap_or_default();
            lines.push(format!("closed {n}: {} | {} | {way}{queue}{note}", row.title, row.words));
        }
        if self.more > 0 {
            lines.push(format!("closed more: {}", more_words(self.more)));
        }
        lines
    }
}

/// The head of the family that the tab at `ix` is in (the head and the tabs it began, together: `Laid::by_col`), and the last card of the family in its lane, which carries its block.
fn family_end(ix: usize, laid: &Laid) -> Option<(usize, usize)> {
    let head = laid.under.get(ix).copied().flatten().unwrap_or(ix);
    let last = laid.kids.get(head)?.last().copied().unwrap_or(head);
    Some((head, last))
}

/// Which tab's card carries the block of the family that the tab at `ix` is in: the last card of the family in its lane. `ix` is that card when this gives its head.
fn carried_by(ix: usize, laid: &Laid) -> Option<usize> {
    let (head, last) = family_end(ix, laid)?;
    (last == ix).then_some(head)
}

/// What the Managers of one tab were told, as one list: the helpers that are over, the one that ended the least time ago first, each ONCE.
/// An agent that is resumed in a second pane of the tab is the Manager in both and is told the same helpers in both, and one helper is
/// one row; the pane that comes first in the tab is the one a press goes by.
fn newest_first(told: Vec<(PaneId, Vec<Closed>)>) -> Vec<(PaneId, Closed)> {
    let mut seen = std::collections::HashSet::new();
    let mut gone: Vec<(PaneId, Closed)> = Vec::new();
    for (pane, rows) in told {
        gone.extend(rows.into_iter().filter(|closed| seen.insert(closed.id)).map(|closed| (pane, closed)));
    }
    gone.sort_by_key(|(_, closed)| closed.ago());
    gone
}

/// What the presses of Bring back wait for and what the server refused them with: kept with the Board and gone with it.
#[derive(Default)]
pub(in crate::workspace::overview) struct Backs {
    /// The helpers that a press asked for, with when: their buttons are dimmed until the row goes (it came back) or the server refused.
    asked: Vec<(PaneId, u64, Instant)>,
    /// What the server refused with, for the row it was asked for.
    refused: Vec<(PaneId, u64, String, Instant)>,
}

impl Backs {
    /// A press of the row of helper `id` of `manager`.
    fn ask(&mut self, manager: PaneId, id: u64, now: Instant) {
        self.asked.retain(|&(_, _, at)| now.saturating_duration_since(at) < BACK_WAIT);
        self.asked.retain(|&(held, other, _)| (held, other) != (manager, id));
        self.refused.retain(|(held, other, _, at)| (*held, *other) != (manager, id) && now.saturating_duration_since(*at) < REFUSED_FOR);
        self.asked.push((manager, id, now));
    }

    /// The server refused the press with `words`.
    fn refuse(&mut self, manager: PaneId, id: u64, words: String, now: Instant) {
        self.asked.retain(|&(held, other, _)| (held, other) != (manager, id));
        self.refused.retain(|(held, other, _, at)| (*held, *other) != (manager, id) && now.saturating_duration_since(*at) < REFUSED_FOR);
        self.refused.push((manager, id, words, now));
    }

    /// Whether a press of this row is waiting for the server.
    fn waiting(&self, manager: PaneId, id: u64, now: Instant) -> bool {
        self.asked.iter().any(|&(held, other, at)| (held, other) == (manager, id) && now.saturating_duration_since(at) < BACK_WAIT)
    }

    /// What the server refused the last press of this row with, while that is news.
    fn note(&self, manager: PaneId, id: u64, now: Instant) -> Option<&str> {
        self.refused
            .iter()
            .rev()
            .find(|(held, other, _, at)| (*held, *other) == (manager, id) && now.saturating_duration_since(*at) < REFUSED_FOR)
            .map(|(_, _, words, _)| words.as_str())
    }
}

impl Workspace {
    /// The block that the card of the tab at `ix` carries: when it is the last card of its family and the head of the family has a Manager
    /// that began helpers that are over (`Session::closed_helpers`), the newest of them, from every Manager of the head's tab, newest first.
    pub(in crate::workspace::overview) fn closed_block(&self, ix: usize, laid: &Laid) -> Option<Block> {
        let head = carried_by(ix, laid)?;
        let panes = self.float.panes(self.tabs.get(head)?);
        let now = Instant::now();
        let backs = self.overview.as_ref().map(|overview| &overview.board.backs);
        let told = panes.into_iter().filter(|&pane| self.session.is_manager(pane)).map(|pane| (pane, self.session.closed_helpers(pane))).collect();
        let rows = newest_first(told)
            .iter()
            .map(|(manager, closed)| {
                let note = backs.and_then(|backs| backs.note(*manager, closed.id, now)).map(str::to_string);
                // A press that the server holds for a place waits for as long as that takes, which is longer than a press is dimmed for (`BACK_WAIT`): the server says where it stands.
                let queue = self.session.back_waits(*manager, closed.id).map(|(ahead, _)| ahead);
                let waiting = queue.is_some() || backs.is_some_and(|backs| backs.waiting(*manager, closed.id, now));
                Row { queue, ..row_of(*manager, closed, note, waiting) }
            })
            .collect();
        Block::of(head, rows)
    }

    /// The block of the family that the card of the tab at `ix` is in, whichever of the family's cards that is: the block hangs from the last one.
    pub(in crate::workspace::overview) fn closed_block_of_family(&self, ix: usize, laid: &Laid) -> Option<Block> {
        let (_, last) = family_end(ix, laid)?;
        self.closed_block(last, laid)
    }

    /// How high the block under the card of the tab at `ix` is, nothing when its card carries none.
    pub(super) fn closed_height(&self, ix: usize, laid: &Laid) -> f32 {
        self.closed_block(ix, laid).map_or(0.0, |block| block.height())
    }

    /// The button of a row: `Bring back` as a secondary button, with the row's number after the card's, or `Bringing back...` and dimmed
    /// while the server has not answered.
    fn closed_button(&self, head: usize, n: usize, row: &Row, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (manager, id) = (row.manager, row.id);
        let name = format!("{}-{head}-{n}", Act::BringBack.slug());
        let button = widgets::button((Act::BringBack.slug(), head * 100 + n), Act::BringBack.said(row.waiting), widgets::Kind::Secondary, theme)
            .when(row.waiting, |button| button.opacity(0.5))
            // The library's button is a stop of the Tab key: this gives it the name that the other buttons of the Board have (`inbox_button`).
            .key_context(crate::controls::stop_context(name.clone()))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.board_bring_back(manager, id, cx);
            }));
        probe::named(button, move || name).into_any_element()
    }

    /// The block drawn, in the step that a card under its head stands in, its words in the lines of the card under it.
    pub(super) fn closed_element(&self, block: &Block, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let head = block.head;
        let rows: Vec<gpui_kit::AnyElement> = block
            .rows
            .iter()
            .enumerate()
            .map(|(n, row)| {
                let button = row.way.is_ok().then(|| self.closed_button(head, n, row, cx));
                let key = head * 100 + n;
                let line = div()
                    .h(px(NAME_H))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(design::SM))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.5))
                            .font_weight(crate::theme::medium())
                            .text_color(theme.text)
                            .id(("board-closed-title", key))
                            .tooltip(widgets::tip_of(row.title.clone(), None, theme))
                            .child(short_row(&row.title, if button.is_some() { 8 } else { 10 })),
                    )
                    .children(button);
                let words = div()
                    .h(px(WORDS_H))
                    .flex_none()
                    .truncate()
                    .text_size(px(11.5))
                    .line_height(px(WORDS_H))
                    .text_color(theme.text_dim)
                    .id(("board-closed-words", key))
                    .tooltip(widgets::tip_of(row.words.clone(), None, theme))
                    .child(short_row(&row.words, 10));
                let why = row.way.err().map(|why| {
                    div().h(px(WORDS_H)).flex_none().truncate().text_size(px(11.5)).line_height(px(WORDS_H)).text_color(theme.text_faint).child(why)
                });
                // While the server holds the press for a place: one muted line that says so, and that goes when the place comes.
                let queue = row.queue.map(|ahead| {
                    div().h(px(WORDS_H)).flex_none().truncate().text_size(px(11.5)).line_height(px(WORDS_H)).text_color(theme.text_dim).child(SharedString::from(waiting_words(ahead)))
                });
                // What the server refused with, in its own words (cut to a line by `family::refusal_note`), up to two lines of them.
                let note = row.note.clone().map(|note| {
                    div()
                        .h(px(NOTE_LINES as f32 * WORDS_H))
                        .flex_none()
                        .line_clamp(NOTE_LINES)
                        .text_ellipsis()
                        .text_size(px(11.5))
                        .line_height(px(WORDS_H))
                        .text_color(theme.warn)
                        .id(("board-closed-note", key))
                        .tooltip(widgets::tip_of(note.clone(), None, theme))
                        .child(short_row(&note, 10))
                });
                let row = div().w_full().h(px(row_h(row))).flex_none().flex().flex_col().child(line).child(words).children(why).children(queue).children(note);
                probe::named(row, move || format!("board-closed-{head}-{n}")).into_any_element()
            })
            .collect();
        let more = (block.more > 0).then(|| {
            div().h(px(MORE_H)).flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(more_words(block.more)))
        });
        let label = div().h(px(LABEL_H)).flex_none().flex().items_center().text_size(px(11.0)).text_color(theme.text_faint).child(tr!("Closed"));
        let list = div().w_full().flex().flex_col().gap(px(anatomy::ROW_GAP)).children(rows).children(more);
        let block_h = block.height();
        let body = div()
            .w_full()
            .h(px(block_h))
            .flex_none()
            .flex()
            .flex_col()
            // The words stand where the words of a card under its head do, and the buttons end where its buttons would.
            .pl(px(KID_INDENT + KID_PAD))
            .pr(px(KID_PAD))
            .pt(px(OVER))
            // What is on the block is not "anywhere else", as what is on a card is not (`inbox_reach`).
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(label)
            .child(div().h(px(LABEL_GAP)).flex_none())
            .child(list);
        probe::named(body, move || format!("board-closed-{head}")).into_any_element()
    }

    /// The button of a row of the block was pressed: the helper of entry `id` that the Manager in `manager` began is started again in the
    /// session it was in. ONE launch under the Manager, whose answer is the row going (it is back) or the words of a refusal on it
    /// (`board_bring_back_refused`); a row that is already waiting for its answer is not asked twice.
    pub(in crate::workspace) fn board_bring_back(&mut self, manager: PaneId, id: u64, cx: &mut Context<Self>) {
        let Some(closed) = self.session.closed_helpers(manager).into_iter().find(|closed| closed.id == id) else { return };
        let now = Instant::now();
        if self.overview.as_ref().is_some_and(|overview| overview.board.backs.waiting(manager, id, now)) || self.session.back_waits(manager, id).is_some() {
            return;
        }
        if closed.way.is_none() {
            return;
        }
        if let Some(overview) = self.overview.as_mut() {
            overview.board.backs.ask(manager, id, now);
        }
        if !self.session.bring_back(manager, &closed) {
            let words = tr!("the server is not reached, try again").to_string();
            self.board_bring_back_refused(manager, id, &words, cx);
            return;
        }
        cx.notify();
    }

    /// The server could not bring the helper back (`News::BackFailed`: the caps, the power rule, a name that is taken, a folder that is gone):
    /// its words stand on the row for a minute. With the Board closed they are said where the person is looking.
    pub(in crate::workspace) fn board_bring_back_refused(&mut self, manager: PaneId, id: u64, message: &str, cx: &mut Context<Self>) {
        let note = crate::family::refusal_note(message);
        let words = tr_f!("Not brought back: {}", note.strip_prefix("refused: ").unwrap_or(&note));
        match self.overview.as_mut() {
            Some(overview) => overview.board.backs.refuse(manager, id, words, Instant::now()),
            None => self.say_here(words, true, cx),
        }
        cx.notify();
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_closed_tests.rs"]
mod tests;
