//! The place a Thread was read at, kept over a trip to the agent's own screen and back. The Thread of a pane is a view that the switch lets go of,
//! and the one that comes back is told the conversation again from its beginning, so it began at its end: a reader who had gone back to a message
//! found himself at the end of twenty. The Thread that is left says where it was read (`reading_place`), the window keeps that by the session
//! (`keep`), and the Thread of the same session takes it (`take`) and goes there once the conversation is told and its list is built.
//!
//! What is kept is the ITEM at the top of the list and not how far into it the top was: a long answer is cut into rows, the rows differ after a
//! told-again conversation, and the reader looks for the message, not for a row's height.
//!
//! The number of the item is of the list of the Thread that was left, and that list has rows that the record of the session does not: the end of each
//! turn (`Footer`) and the notes and cards that the window makes itself. The Thread that comes back is told the record, so the same number is a later
//! message there (a reader at the third message came back at the fifth, found by the night audit of the switch, `night_switch_thread_terminal`). So the
//! place goes with what the message at (or before) the top said (`Anchor`), and the Thread that comes back looks for that message by its words once
//! the conversation is told, and goes by the number only where no message says the same.
//!
//! The same words may be said again, and the person may have gone on at the agent's own screen, so the conversation that is told when the Thread comes back has more at its
//! end, and a `yes` there is not the `yes` that was read. A message is the very one when it says the same and the same conversation stands before it (`Told::lead`): what
//! came after the trip is at the end and is not counted against it. Where the telling does not begin as the list that was left did (its older turns are not told, an earlier
//! answer is worded otherwise) nothing before the message can say that, and it is found by how many rows after it say the same, counted from the end, as it always was.
//!
//! A call that stands at the top is named by its id, which the program tells again as it told it first (`Of::Call`), so that a reader among the calls of a long run of work is
//! brought to the call and not to the message before the run. The window that ends takes the memory with it, so the same anchors are kept in a file for the next window
//! (`reading_file`), and that window goes to them as the Thread that comes back from the agent's own screen does, once the conversation is told: unless the reader has taken the list
//! in his hands first, or said something, or the place is no longer in the conversation. No word of the conversation is kept in either: the anchors are hashes.

use super::*;
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};

/// A hash that is the same in every build and on every machine (FNV-1a), so that what a window kept is found again by the next one. The hash of the standard library is only for the
/// process that made it: its keys and its way of mixing may be other in the next build.
#[derive(Clone, Copy)]
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
        }
    }

    fn write_u64(&mut self, number: u64) {
        self.write(&number.to_le_bytes());
    }
}

/// A hash of some words or of an id, as every build has it.
fn words_hash(text: &str) -> u64 {
    let mut hasher = Fnv::new();
    text.hash(&mut hasher);
    hasher.finish()
}

/// What an anchor says: a message of the person, an answer, or a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Of {
    User,
    Said,
    Call,
}

/// What a message said, to be found again in the conversation as the next telling has it: whether it is a message of the person or an answer, what it said
/// (trimmed; as a hash, for an answer can be long and only has to be the same), what was said before it (`lead`, one hash of all of it, so that no message is kept
/// whole) and how many rows after it say the same (a `yes` that is said again), so that the one that was read is found and not one of the others. A call is
/// named the same way by the hash of its id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Anchor {
    pub(super) of: Of,
    pub(super) words: u64,
    pub(super) lead: u64,
    pub(super) later: usize,
}

/// A place that was kept: the item of the list that was left, and the messages it is looked for by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Kept {
    pub(crate) item: usize,
    pub(crate) anchors: Vec<Anchor>,
}

thread_local! {
    /// Where the Thread of each session was read when its pane went to the agent's own screen, for the Thread that comes back to take. A window is
    /// one thread, so this is one list for each app; an entry goes when it is taken, and only the last few are kept.
    static KEPT: std::cell::RefCell<Vec<(String, Kept)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// How many places are kept at most: one for each Thread that went to its agent's own screen and has not come back.
const KEPT_AT_MOST: usize = 8;

/// Keeps where the Thread of `session` was read when its pane went to the agent's own screen, or lets go of what was kept for it when it was at its end (`None`): a Thread that comes back
/// after the reader had read it to the end begins at its end, as it always did. This keeps the number of the item only (what the older tests of the place keep); the window keeps it
/// with the words of the message that stood there (`keep_for`).
#[cfg(test)]
pub(crate) fn keep(session: &str, place: Option<usize>) {
    keep_in(session, place, &[]);
}

/// `keep`, with the items of the list that the place is a number of: the place goes with what the message at (or before) the top said (`Anchor`), so that
/// the Thread that comes back finds the same message in a list that has other rows between the messages.
pub(crate) fn keep_in(session: &str, place: Option<usize>, items: &[Item]) {
    KEPT.with(|kept| {
        let mut kept = kept.borrow_mut();
        kept.retain(|(of, _)| of != session);
        if let Some(item) = place {
            if kept.len() == KEPT_AT_MOST {
                kept.remove(0);
            }
            kept.push((session.to_string(), Kept { item, anchors: anchors_at(items, item) }));
        }
    });
}

/// `keep_in` for the conversation of the pane that is let go of: what the window asks when a Thread goes to the agent's own screen (`Workspace::switch_form_with`).
pub(crate) fn keep_for(session: &str, place: Option<usize>, log: Option<&crate::chat::ChatLog>) {
    keep_in(session, place, log.map(|log| log.items.as_slice()).unwrap_or_default());
}

/// What was kept for `session`, as the number of the item, once: it is gone after it is taken.
#[cfg(test)]
pub(crate) fn take(session: &str) -> Option<usize> {
    take_kept(session).map(|kept| kept.item)
}

/// `take`, with the messages the place is looked for by.
pub(crate) fn take_kept(session: &str) -> Option<Kept> {
    KEPT.with(|kept| {
        let mut kept = kept.borrow_mut();
        let at = kept.iter().position(|(of, _)| of == session)?;
        Some(kept.remove(at).1)
    })
}

/// What a row says when it is a message of the person that was told to the agent or an answer: whether it is the person's, and a hash of its words. The rows that the
/// record has not (the end of a turn, a note, a card of the window's own), a message that still waits to be sent and a row of no words say nothing.
fn said_of(item: &Item) -> Option<(bool, u64)> {
    let (user, text) = match item {
        Item::User { text, queued: false, .. } => (true, text.trim()),
        Item::Said(text) => (false, text.trim()),
        _ => return None,
    };
    if text.is_empty() {
        return None;
    }
    Some((user, words_hash(text)))
}

/// The longest id of a call that is kept: an id that is longer is no id that a session would tell again.
const CALL_ID_AT_MOST: usize = 256;

/// A hash of the id of a call, for a call that has one. A call that has none could not be found again.
fn call_of(item: &Item) -> Option<u64> {
    match item {
        Item::Tool(tool) if !tool.id.is_empty() && tool.id.len() <= CALL_ID_AT_MOST => Some(words_hash(&tool.id)),
        _ => None,
    }
}

/// What a row says (`said_of`, `call_of`) and what was said before it: `lead` is one hash of every message before the row, in order, so that a message that is said again is another
/// message, and the same message in another telling of the conversation has the same `lead` when that telling begins as the first one did.
#[derive(Clone, Copy)]
struct Told {
    said: Option<(bool, u64)>,
    call: Option<u64>,
    lead: u64,
}

impl Told {
    /// Whether the row is what an anchor of kind `of` says by `words`.
    fn is(&self, of: Of, words: u64) -> bool {
        match of {
            Of::User => self.said == Some((true, words)),
            Of::Said => self.said == Some((false, words)),
            Of::Call => self.call == Some(words),
        }
    }
}

/// `said_of` for each row of `items`, with what was said before it. It is one look through the rows, the hash of what came before a row going on from the row before it:
/// no row is compared with another, and no message is kept.
fn told_of(items: &[Item]) -> Vec<Told> {
    let mut lead = Fnv::new();
    items
        .iter()
        .map(|item| {
            let told = Told { said: said_of(item), call: call_of(item), lead: lead.finish() };
            if let Some(said) = told.said {
                said.hash(&mut lead);
            }
            told
        })
        .collect()
}

/// The anchor of the row `at`: what it says, what was said before it, and how many rows after it say the same.
fn anchor_at(told: &[Told], at: usize) -> Option<Anchor> {
    let row = told.get(at)?;
    let (of, words) = match (row.said, row.call) {
        (Some((true, words)), _) => (Of::User, words),
        (Some((false, words)), _) => (Of::Said, words),
        (None, Some(id)) => (Of::Call, id),
        (None, None) => return None,
    };
    let later = told[at + 1..].iter().filter(|other| other.is(of, words)).count();
    Some(Anchor { of, words, lead: row.lead, later })
}

/// The messages that the place `item` of `items` is looked for by in another telling of the conversation: the call at it when it is one that has an id, the nearest message at or before it (the first after it
/// when none is before), and the nearest message of the person at or before it when that is another one, for an answer that the record words differently.
/// None where the list has no message and no call.
fn anchors_at(items: &[Item], item: usize) -> Vec<Anchor> {
    let told = told_of(items);
    let item = item.min(told.len().saturating_sub(1));
    let is_said = |at: usize| told.get(at).is_some_and(|row| row.said.is_some());
    let call = told.get(item).is_some_and(|row| row.call.is_some()).then_some(item);
    let nearest = (0..=item).rev().find(|&at| is_said(at)).or_else(|| (item + 1..told.len()).find(|&at| is_said(at)));
    let person = (0..=item).rev().find(|&at| told.get(at).is_some_and(|row| row.said.is_some_and(|(user, _)| user)));
    let mut anchors = Vec::new();
    for at in [call, nearest, person].into_iter().flatten() {
        if let Some(anchor) = anchor_at(&told, at)
            && !anchors.contains(&anchor)
        {
            anchors.push(anchor);
        }
    }
    anchors
}

/// Where the item that the `anchors` say stands in `items`, as that conversation is told now: the first anchor that finds its message wins. A message is found as the very one
/// when it says the same and the same conversation stands before it (`Told::lead`), whatever was said after the list was left: the person may have gone on at the agent's own screen,
/// and what is told at the end now is not counted against it. Where no message stands so (the older turns are not told, an earlier answer is worded otherwise), it is found by what
/// it said and by how many rows after it say the same, counted from the end of the conversation, which is where two tellings of one session agree.
fn find_in(anchors: &[Anchor], items: &[Item]) -> Option<usize> {
    if anchors.is_empty() {
        return None;
    }
    let told = told_of(items);
    anchors.iter().find_map(|anchor| {
        let very_one = told.iter().position(|row| row.is(anchor.of, anchor.words) && row.lead == anchor.lead);
        if very_one.is_some() {
            return very_one;
        }
        let mut later = 0;
        for at in (0..told.len()).rev() {
            if told[at].is(anchor.of, anchor.words) {
                if later == anchor.later {
                    return Some(at);
                }
                later += 1;
            }
        }
        None
    })
}

/// What a place that waits to be taken again is to do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Come {
    /// The conversation is not all told yet, or its list is not built: look again at the next change.
    Wait,
    /// Go there.
    Go,
    /// The conversation has no such item (it is shorter than it was): the list stays at its end.
    Drop,
}

/// Whether the item `item` can be gone back to. Not before the program has told the whole conversation (`ready`: a replay that is under way
/// is hidden behind the card of its loading, `hidden`) and the list has a row for each of the `told` items (`built`), and never to an item
/// that the conversation does not have.
pub(super) fn come_back(item: usize, ready: bool, hidden: bool, told: usize, built: usize) -> Come {
    if !ready || hidden || built < told {
        Come::Wait
    } else if item >= told {
        Come::Drop
    } else {
        Come::Go
    }
}

/// Whether the reader has the list: a hand has moved it since the place was asked for (`hand_then` and `hand_now` count the hand's moves), or he has said something before the agent
/// was up. What an earlier window left is not his word then, and the Thread stays where he has it.
fn taken_over(spoke: bool, hand_then: u32, hand_now: u32) -> bool {
    spoke || hand_then != hand_now
}

/// What the Thread does with its file once the list has been still.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Leave,
    /// Write the place, unless the file has it already.
    Write,
    /// The reader is back at the end: the place goes.
    Forget,
}

/// The step for what the last frame showed. A list that was put at the place of a file and has not drawn it yet (`settling`, and no hand has moved it since) shows the end, and that is no
/// word of the reader; a Thread that is not drawn says nothing at all.
fn step(reading: Reading, settling: bool, hand_moved: bool, filed: bool) -> Step {
    match reading {
        Reading::Unknown => Step::Leave,
        Reading::At(_) => Step::Write,
        Reading::End if settling && !hand_moved => Step::Leave,
        Reading::End if filed => Step::Forget,
        Reading::End => Step::Leave,
    }
}

/// Where a Thread is read, as the last frame that was drawn has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reading {
    /// Nothing is drawn of the Thread yet (a tab that was not shown since the window began, or a Thread with no rows): nothing is known of where it is read, and what a file says of it is left alone.
    Unknown,
    /// The end is in sight: the Thread is followed, or has been read to its end.
    End,
    /// The list is up from its end and this item stands at its top.
    At(usize),
}

/// What a Thread knows of the file that keeps its place for the next window (`reading_file`).
#[derive(Default)]
pub(super) struct Filing {
    /// The place that the file holds now, when this window wrote it or went to it: it is not written again while it is the same.
    filed: Option<Vec<Anchor>>,
    /// The count of a hand's moves when the place was asked for: a hand that has moved the list since has taken it, and a place that waits is given up.
    hand: u32,
    /// Whether the place that waits to be gone back to was read from a file, and not kept by the window over a trip.
    from_file: bool,
    /// The list was put at the place of a file and has not drawn it yet: the end that it shows till then is no word of the reader.
    settling: bool,
    /// The pause after the list moved, at the end of which its place is written (`ChatView::place_moved`).
    wait: Option<gpui_kit::Task<()>>,
}

/// How long the list is still before its place is written.
const SETTLE: std::time::Duration = std::time::Duration::from_millis(700);

impl ChatView {
    /// Where the Thread is read: the first row that the list stands on (`Spans::standing`) and never the row that shows in the band over it, which a frame that kept its rows has and another has not.
    pub(crate) fn reading(&self, cx: &App) -> Reading {
        let spans = self.spans.borrow();
        let top = spans.top();
        let Some(item) = spans.standing().iter().find(|(_, _, bottom)| *bottom > top + 0.5).map(|(item, ..)| *item) else {
            return Reading::Unknown;
        };
        if self.list.read(cx).is_scrolled_up() { Reading::At(item) } else { Reading::End }
    }

    /// The item at the top of the list when the reader is away from the end of the Thread, for the window to keep when the pane goes to the
    /// agent's own screen. `None` when the end is in sight (nothing is to be kept: a Thread begins there) or nothing is drawn yet.
    pub(crate) fn reading_place(&self, cx: &App) -> Option<usize> {
        match self.reading(cx) {
            Reading::At(item) => Some(item),
            Reading::End | Reading::Unknown => None,
        }
    }

    /// The folder that the Thread is read in, for the file of its place: the folder of its pane, or the folder of the disk that the program's words for where it works name.
    fn place_folder(&self, cx: &App) -> String {
        let terminal = self.terminal.read(cx);
        let folder = terminal.cwd.clone().or_else(|| terminal.chat().and_then(|log| log.folder()));
        folder.map_or_else(String::new, |folder| folder.display().to_string())
    }

    /// Takes the place that the window kept for this Thread's session, if it kept one, and goes to it when the conversation is told: the list
    /// is shown at that message and not at the end. Asked at each change of the conversation, and does nothing once the place is taken or
    /// there was none (`place_asked`). Where the window kept none, the file that an earlier window left is read (`reading_file`).
    pub(super) fn come_back_now(&mut self, cx: &mut Context<Self>) {
        if !self.place_asked {
            let Some(session) = self.terminal.read(cx).chat().and_then(|log| log.session.clone()) else {
                return;
            };
            self.place_asked = true;
            // A place that the rows of a preview left (`rebuild_after_swap`) is not lost to the place the window kept: that is the older wish when
            // there is one.
            let kept = take_kept(&session);
            self.come_back_by = kept.as_ref().map(|kept| kept.anchors.clone()).unwrap_or_default();
            self.come_back = kept.map(|kept| kept.item).or(self.come_back);
            if self.come_back.is_none() {
                let places = reading_file::load(&self.place_folder(cx), &session);
                if !places.is_empty() {
                    // The file has no number of the list: where no anchor stands in the conversation the place is dropped.
                    self.come_back = Some(usize::MAX);
                    self.come_back_by = places;
                    self.filing.from_file = true;
                }
            }
            self.filing.hand = self.list.read(cx).hand().0;
        }
        let Some(item) = self.come_back else {
            return;
        };
        if self.filing.from_file && self.reader_has_the_list(cx) {
            self.let_go_of_place(cx);
            return;
        }
        let hidden = self.states.read(cx).hides_the_list(cx);
        let Some((ready, told)) = self.terminal.read(cx).chat().map(|log| (log.ready, log.items.len())) else {
            return;
        };
        // The number that was kept is of the list that was left, which has rows that the record has not: once the conversation is told, the message that stood at the top is
        // looked for by its words, and the number is what is left where no message says the same.
        let item = match self.terminal.read(cx).chat() {
            Some(log) if ready => find_in(&self.come_back_by, &log.items).unwrap_or(item),
            _ => item,
        };
        match come_back(item, ready, hidden, told, self.slots.len()) {
            Come::Wait => {}
            Come::Drop => self.let_go_of_place(cx),
            Come::Go => {
                self.come_back = None;
                let by = std::mem::take(&mut self.come_back_by);
                self.stand_at(item, cx);
                if std::mem::take(&mut self.filing.from_file) {
                    self.filing.settling = true;
                    self.filing.filed = Some(by);
                }
            }
        }
    }

    /// Whether the reader has taken the list (`taken_over`).
    fn reader_has_the_list(&self, cx: &App) -> bool {
        let spoke = self.terminal.read(cx).chat().is_some_and(|log| log.early_words.is_some() || matches!(log.items.last(), Some(Item::User { queued: true, .. })));
        taken_over(spoke, self.filing.hand, self.list.read(cx).hand().0)
    }

    /// The place that waits is given up: the Thread stays at its end. A place that was read from a file is no longer where the Thread stands, so the file goes.
    fn let_go_of_place(&mut self, cx: &App) {
        self.come_back = None;
        self.come_back_by.clear();
        if std::mem::take(&mut self.filing.from_file) {
            self.forget_filed_place(cx);
        }
    }

    /// The file of this Thread's place goes, and what this window knew of it.
    fn forget_filed_place(&mut self, cx: &App) {
        self.filing.filed = None;
        let session = self.terminal.read(cx).chat().and_then(|log| log.session.clone());
        if let Some(session) = session {
            reading_file::forget(&self.place_folder(cx), &session);
        }
    }

    /// A test reads the Thread away from its end: the list stands at `item`, as it does for a reader who went back to a message by hand (no hand is counted).
    #[cfg(test)]
    pub(crate) fn read_at_for_test(&mut self, item: usize, cx: &mut Context<Self>) {
        self.stand_at(item, cx);
    }

    /// The list goes to the item `ix` and nothing else changes: where `ix` is a row of a run of work that is shut, the list stands at the line of the run, which a reveal would open.
    pub(super) fn stand_at(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.from {
            self.widen_to(ix.saturating_sub(chat_msgs::STEP), cx);
        }
        let first = match self.slots.get(ix).map(|slot| slot.shown) {
            Some(Shown::Inside(first)) if !self.fold_open(first, self.slots.get(first).is_some_and(|slot| slot.shut)) => first,
            _ => ix,
        };
        if let Some(row) = self.list_row_of(first) {
            self.list.update(cx, |list, cx| {
                list.scroll_to_item_at(row, 0.0, cx);
            });
        }
        cx.notify();
    }

    /// The list said that it moved: its place is written once it has been still for a moment (`keep_place_now`). The place is written when the program quits too (`ChatView::new`).
    pub(super) fn place_moved(&mut self, cx: &mut Context<Self>) {
        if self.filing.wait.is_some() {
            return;
        }
        self.filing.wait = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            let _ = this.update(cx, |this, cx| {
                this.filing.wait = None;
                this.keep_place_now(cx);
            });
        }));
    }

    /// Writes where the Thread is read to its file, so that the next window goes there; takes the file away when the reader is back at the end. Nothing is done while
    /// the place of an earlier window waits to be gone to (the list shows the end till then, and that is no word of the reader), nothing for a Thread that is not drawn, and nothing
    /// is written for a place that is written already.
    pub(crate) fn keep_place_now(&mut self, cx: &App) {
        if !self.place_asked || self.come_back.is_some() {
            return;
        }
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let Some(session) = log.session.as_deref().filter(|session| !session.is_empty()) else { return };
        let reading = self.reading(cx);
        let hand_moved = self.list.read(cx).hand().0 != self.filing.hand;
        match step(reading, self.filing.settling, hand_moved, self.filing.filed.is_some()) {
            Step::Leave => {}
            Step::Forget => {
                self.filing.settling = false;
                self.forget_filed_place(cx);
            }
            Step::Write => {
                self.filing.settling = false;
                let Reading::At(item) = reading else { return };
                let anchors = anchors_at(&log.items, item);
                if anchors.is_empty() || self.filing.filed.as_ref() == Some(&anchors) {
                    return;
                }
                match reading_file::save(&self.place_folder(cx), session, &anchors) {
                    Ok(()) => self.filing.filed = Some(anchors),
                    Err(error) => eprintln!("cursio: where a Thread was read could not be kept: {}", crate::io_words::why(&error)),
                }
            }
        }
    }

    /// Where the Thread is read and what is known of its file, for a script to say: the item at the top, which turn it is of (by the messages of the person before it), the id of
    /// the call that stands there, the name of the project its file is kept under, and whether a place waits or is filed.
    pub(crate) fn reading_describe(&self, cx: &App) -> Option<String> {
        let log = self.terminal.read(cx).chat()?;
        let waits = if self.come_back.is_some() { "yes" } else { "no" };
        let filed = if self.filing.filed.is_some() { "yes" } else { "no" };
        let project = reading_file::project_of(&self.place_folder(cx));
        Some(match self.reading(cx) {
            Reading::Unknown => format!("reading: not drawn; project {project}; waits {waits}; filed {filed}\n"),
            Reading::End => format!("reading: end; project {project}; waits {waits}; filed {filed}\n"),
            Reading::At(item) => {
                let turn = log.items.iter().take(item + 1).filter(|row| matches!(row, Item::User { queued: false, .. })).count();
                let (kind, id) = match log.items.get(item) {
                    Some(Item::Tool(tool)) => ("call", format!(" {}", tool.id)),
                    Some(Item::User { .. }) => ("user", String::new()),
                    Some(Item::Said(_)) => ("said", String::new()),
                    Some(_) => ("other", String::new()),
                    None => ("none", String::new()),
                };
                format!("reading: item {item} of {} turn {turn} {kind}{id}; project {project}; waits {waits}; filed {filed}\n", log.items.len())
            }
        })
    }
}

/// What one Thread's list was left as by its last frame, for a test of a window that has several Threads: they draw the same probe names, so a name says nothing of which of them drew it, and the
/// list's own account of its rows does.
#[cfg(all(test, feature = "offscreen"))]
#[derive(Clone, Debug, Default)]
pub(crate) struct ListFacts {
    /// The box of the list in the window's points: its top and its height, and where its left and right edges are.
    pub top: f32,
    pub height: f32,
    pub sides: Option<(f32, f32)>,
    /// Each row that was drawn (the list builds rows round its box too) as its item, its top and its bottom; and the items that are ONE row of the list (an answer that is cut into a row for each
    /// block has, for its item, the top of whichever block is first, which says nothing of where it stands).
    pub rows: Vec<(usize, f32, f32)>,
    pub single: Vec<usize>,
    /// The place the list keeps: the item at its top, which block of it, and how far into it the list stands.
    pub place: Option<(usize, usize, f32)>,
    pub scrolled_up: bool,
    pub follows: bool,
    /// How far the list is from its end.
    pub below: f32,
    /// Words of this Thread are selected and its list stands where it is for them (`selection_holds_the_list`).
    pub held_for_words: bool,
}

#[cfg(all(test, feature = "offscreen"))]
impl ChatView {
    pub(crate) fn list_facts(&self, cx: &App) -> ListFacts {
        let spans = self.spans.borrow();
        let list = self.list.read(cx);
        let top = list.logical_scroll_top();
        let place = top
            .item_ix
            .checked_sub(usize::from(self.from > 0))
            .and_then(|row| self.rows.get(row))
            .map(|entry| (entry.ix, entry.part, f32::from(top.offset_in_item)));
        ListFacts {
            top: spans.top(),
            height: spans.height(),
            sides: spans.sides(),
            rows: spans.rows().to_vec(),
            single: self.rows.iter().filter(|entry| entry.parts_len == 1).map(|entry| entry.ix).collect(),
            place,
            scrolled_up: list.is_scrolled_up(),
            follows: list.is_following_tail(),
            below: list.below(),
            held_for_words: self.selection_holds,
        }
    }

    /// The list is put at `item`, `inset` points into it, as a Thread that was left there is when it comes back to its window.
    pub(crate) fn stand_at_for_test(&mut self, item: usize, inset: f32, cx: &mut Context<Self>) {
        let row = self.list_row_of(item).expect("the item has a row");
        self.list.update(cx, |list, cx| list.scroll_to_item_at(row, inset, cx));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_given_back_once_and_only_to_the_session_it_was_kept_for() {
        keep("alpha", Some(7));
        keep("beta", Some(3));
        assert_eq!(take("gamma"), None, "another session has no place");
        assert_eq!(take("alpha"), Some(7));
        assert_eq!(take("alpha"), None, "once");
        assert_eq!(take("beta"), Some(3), "the other session still has its own");
    }

    #[test]
    fn a_thread_left_at_its_end_lets_go_of_the_place_that_was_kept_before() {
        keep("alpha", Some(7));
        keep("alpha", Some(9));
        assert_eq!(take("alpha"), Some(9), "the later place is the one that is kept");
        keep("alpha", Some(9));
        keep("alpha", None);
        assert_eq!(take("alpha"), None, "read to the end the second time, it is to begin at its end");
    }

    #[test]
    fn only_the_last_few_places_are_kept() {
        for n in 0..KEPT_AT_MOST + 3 {
            keep(&format!("session-{n}"), Some(n));
        }
        assert_eq!(take("session-0"), None, "the oldest is let go of");
        assert_eq!(take("session-2"), None);
        assert_eq!(take("session-3"), Some(3));
        assert_eq!(take(&format!("session-{}", KEPT_AT_MOST + 2)), Some(KEPT_AT_MOST + 2));
    }

    #[test]
    fn the_message_at_the_top_is_found_by_its_words_and_the_same_words_said_again_are_told_apart() {
        let user = |words: &str| Item::User { text: words.to_string(), queued: false, files: Vec::new() };
        let said = |words: &str| Item::Said(words.to_string());
        let footer = || Item::Footer { how: crate::chat::How::Fine, words: String::new(), secs: 0 };
        // The list that was left: the end of each turn between the messages, and the same `yes` said in two turns.
        let left = vec![user("yes"), said("one"), footer(), user("yes"), said("two"), footer(), user("go on"), said("three"), footer()];
        // The conversation as the record tells it: the same messages, no end of a turn.
        let told = vec![user("yes"), said("one"), user("yes"), said("two"), user("go on"), said("three")];
        assert_eq!(find_in(&anchors_at(&left, 3), &told), Some(2), "the second `yes`, not the first and not the number it had");
        assert_eq!(find_in(&anchors_at(&left, 0), &told), Some(0), "the first of the same words is the first");
        assert_eq!(find_in(&anchors_at(&left, 5), &told), Some(3), "the end of a turn is a place of the answer before it");
        // An answer that the record words otherwise leaves the message of the person before it.
        let worded = vec![user("yes"), said("one"), user("yes"), said("2"), user("go on"), said("three")];
        assert_eq!(find_in(&anchors_at(&left, 4), &worded), Some(2));
        // No message that says the same, or no words kept: the number stays what looks for it.
        let other = vec![user("no"), said("nothing of it")];
        assert_eq!(find_in(&anchors_at(&left, 4), &other), None);
        assert_eq!(find_in(&anchors_at(&[], 4), &told), None);
    }

    #[test]
    fn a_place_is_gone_to_when_the_conversation_is_told_and_its_list_is_built_and_not_before() {
        // Ready, shown, every item with its row, and the item there: go.
        assert_eq!(come_back(9, true, false, 18, 18), Come::Go);
        // The program has not said it is ready, or the card of the loading hides the list, or the rows are not built yet: wait.
        assert_eq!(come_back(9, false, false, 18, 18), Come::Wait);
        assert_eq!(come_back(9, true, true, 18, 18), Come::Wait);
        assert_eq!(come_back(9, true, false, 18, 12), Come::Wait);
        // A conversation that is shorter than it was has no such message: it stays at its end.
        assert_eq!(come_back(18, true, false, 18, 18), Come::Drop);
        assert_eq!(come_back(0, true, false, 0, 0), Come::Drop);
    }

    fn user(words: &str) -> Item {
        Item::User { text: words.to_string(), queued: false, files: Vec::new() }
    }

    /// A message of the person that still waits to be sent.
    fn waiting(words: &str) -> Item {
        Item::User { text: words.to_string(), queued: true, files: Vec::new() }
    }

    fn said(words: &str) -> Item {
        Item::Said(words.to_string())
    }

    fn footer() -> Item {
        Item::Footer { how: crate::chat::How::Fine, words: String::new(), secs: 0 }
    }

    /// The list that was left, as the test of the words of the message at the top has it: the end of each turn between the messages, and the same `yes` said in two turns.
    fn left_list() -> Vec<Item> {
        vec![user("yes"), said("one"), footer(), user("yes"), said("two"), footer(), user("go on"), said("three"), footer()]
    }

    /// The conversation as the record of that session tells it to the Thread that comes back: the same messages, no end of a turn.
    fn told_list() -> Vec<Item> {
        vec![user("yes"), said("one"), user("yes"), said("two"), user("go on"), said("three")]
    }

    #[test]
    fn a_message_of_the_person_said_again_after_the_trip_is_not_taken_for_the_one_that_was_read() {
        let left = left_list();
        // The person went on at the agent's own screen and said `yes` once more: the record that comes back has that turn at its end.
        let mut told = told_list();
        told.extend([user("yes"), said("new answer")]);
        assert_eq!(find_in(&anchors_at(&left, 0), &told), Some(0), "the first `yes` is still the first, though two more are said after it");
        assert_eq!(find_in(&anchors_at(&left, 3), &told), Some(2), "the second `yes` is the one that was read, and not the one said after the trip");
        // Nothing said again, nothing to tell apart: the messages that are said once are found where they stood.
        assert_eq!(find_in(&anchors_at(&left, 6), &told), Some(4));
        assert_eq!(find_in(&anchors_at(&left, 7), &told), Some(5));
    }

    #[test]
    fn an_answer_said_again_after_the_trip_is_not_taken_for_the_one_that_was_read() {
        let left = left_list();
        // The same answer, said again in a turn that came after the trip, which began with a `yes` too.
        let mut told = told_list();
        told.extend([user("yes"), said("new answer"), user("next"), said("two")]);
        assert_eq!(find_in(&anchors_at(&left, 4), &told), Some(3), "the answer `two` that was read, and not the one said after the trip");
        assert_eq!(find_in(&anchors_at(&left, 5), &told), Some(3), "the end of a turn is a place of the answer before it");
        assert_eq!(find_in(&anchors_at(&left, 3), &told), Some(2));
    }

    #[test]
    fn a_conversation_told_without_its_older_turns_is_found_by_counting_from_its_end_as_it_was() {
        let left = left_list();
        // The record has not the first turn, so nothing before the messages is what stood before them there: they are found by how many say the same after them.
        let mut told = vec![user("yes"), said("two"), user("go on"), said("three")];
        assert_eq!(find_in(&anchors_at(&left, 3), &told), Some(0), "the `yes` of the second turn is the only one left");
        assert_eq!(find_in(&anchors_at(&left, 4), &told), Some(1));
        assert_eq!(find_in(&anchors_at(&left, 7), &told), Some(3));
        // Said once more after the trip, by words that no other message of the list says.
        told.extend([user("more"), said("done")]);
        assert_eq!(find_in(&anchors_at(&left, 4), &told), Some(1));
    }

    #[test]
    fn a_conversation_whose_earlier_answer_is_worded_otherwise_is_found_by_counting_from_its_end_as_it_was() {
        let left = left_list();
        // The first answer is `1` here and was `one` there: what stood before the later messages is not what stood before them in the list that was left.
        let told = vec![user("yes"), said("1"), user("yes"), said("two"), user("go on"), said("three")];
        assert_eq!(find_in(&anchors_at(&left, 0), &told), Some(0));
        assert_eq!(find_in(&anchors_at(&left, 3), &told), Some(2));
        assert_eq!(find_in(&anchors_at(&left, 4), &told), Some(3));
    }

    #[test]
    fn an_answer_that_the_record_words_otherwise_leaves_the_message_before_it_though_that_is_said_again_later() {
        let left = left_list();
        // The answer that was read is `2` here, and the person said `yes` once more after the trip: the message before the answer is the one of the turn that was read.
        let mut told = vec![user("yes"), said("one"), user("yes"), said("2"), user("go on"), said("three")];
        told.extend([user("yes"), said("later")]);
        assert_eq!(find_in(&anchors_at(&left, 4), &told), Some(2));
    }

    #[test]
    fn a_message_that_waited_to_be_sent_says_nothing_and_what_is_told_of_it_later_is_not_counted_against_the_place() {
        // `yes` waited at the end of the list that was left; after the trip the record tells it as a message like the others, with an answer.
        let left = vec![user("yes"), said("one"), footer(), waiting("yes")];
        let told = vec![user("yes"), said("one"), user("yes"), said("more")];
        assert_eq!(find_in(&anchors_at(&left, 0), &told), Some(0), "the `yes` that was read, and not the one that waited");
        assert_eq!(find_in(&anchors_at(&left, 3), &told), Some(1), "a place at the message that waits is the message before it");
        assert!(anchors_at(&[waiting("yes")], 0).is_empty(), "a message that waits is no message to look for");
    }

    #[test]
    fn a_list_with_no_message_a_conversation_with_none_and_a_place_past_the_end_look_for_what_they_can() {
        let told = told_list();
        assert!(anchors_at(&[], 0).is_empty(), "no rows, no message to look for");
        assert!(anchors_at(&[footer(), footer()], 1).is_empty(), "rows that say nothing, no message to look for");
        assert_eq!(find_in(&anchors_at(&[footer()], 0), &told), None);
        let left = left_list();
        assert_eq!(find_in(&anchors_at(&left, 0), &[]), None, "a conversation that is not told has no message");
        // A place past the end of the list is its last row; the answer that stood there is found, though the same words are said again at the end of what is told now.
        let mut told = told_list();
        told.extend([user("three"), said("three")]);
        assert_eq!(find_in(&anchors_at(&left, 99), &told), Some(5));
    }

    #[test]
    fn a_long_conversation_of_the_same_words_is_looked_through_once_for_each_place() {
        // Ten thousand turns of one message and one answer, and one more told after the trip: each place is found by looking through the rows, not by comparing each with each.
        const TURNS: usize = 10_000;
        let left: Vec<Item> = (0..TURNS).flat_map(|_| [user("yes"), said("ok"), footer()]).collect();
        let told: Vec<Item> = (0..=TURNS).flat_map(|_| [user("yes"), said("ok")]).collect();
        for turn in [0, TURNS / 3, TURNS - 1] {
            assert_eq!(find_in(&anchors_at(&left, turn * 3), &told), Some(turn * 2), "the message of turn {turn}");
            assert_eq!(find_in(&anchors_at(&left, turn * 3 + 1), &told), Some(turn * 2 + 1), "the answer of turn {turn}");
        }
    }

    fn call(id: &str) -> Item {
        Item::Tool(crate::chat::Tool {
            id: id.into(),
            title: format!("Read {id}"),
            kind: "read".into(),
            state: crate::chat::ToolState::Done,
            details: Vec::new(),
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        })
    }

    #[test]
    fn words_are_hashed_the_same_in_every_build() {
        // What a window filed is read by the next one, which may be another build on another machine: the hash is a fixed one and not the standard library's.
        assert_eq!(words_hash("yes"), 0x7c93_e849_776a_b19d);
        assert_eq!(words_hash("call-0007-1"), 0xe4bf_9351_2a1f_cb58);
        assert_eq!(words_hash(""), 0xaf64_724c_8602_eb6e);
    }

    #[test]
    fn a_call_at_the_top_is_found_by_its_id_whatever_the_messages_around_it_say() {
        let left = vec![user("yes"), call("c1"), call("c2"), said("done"), footer(), user("yes"), call("c3"), call("c4"), said("done"), footer()];
        let told = vec![user("yes"), call("c1"), call("c2"), said("done"), user("yes"), call("c3"), call("c4"), said("done")];
        assert_eq!(find_in(&anchors_at(&left, 6), &told), Some(5), "the third call, among rows that say the same");
        assert_eq!(find_in(&anchors_at(&left, 2), &told), Some(2), "the second call, among messages that say the same");
        // A session that tells its calls with other ids still brings the reader to the turn: the message before the call is the place.
        let renamed = vec![user("yes"), call("x1"), call("x2"), said("done"), user("yes"), call("x3"), call("x4"), said("done")];
        assert_eq!(find_in(&anchors_at(&left, 6), &renamed), Some(4), "the message of the turn of the call");
        // A call that has no id could not be found again: the message before it is the place, as it was.
        let nameless = vec![user("yes"), call(""), said("done"), user("yes"), call(""), said("done")];
        assert_eq!(anchors_at(&nameless, 4).first().map(|anchor| anchor.of), Some(Of::User));
        assert_eq!(anchors_at(&left, 6).first().map(|anchor| anchor.of), Some(Of::Call));
    }

    #[test]
    fn calls_that_are_numbered_again_in_every_turn_are_told_apart_by_what_was_said_before_them() {
        // An agent that names its calls `1` and `2` in each turn, and says the same words in each: the same id and the same words stand in every turn.
        let left: Vec<Item> = (0..6).flat_map(|_| [user("go"), call("1"), call("2"), said("ok")]).collect();
        let mut told = left.clone();
        told.extend([user("go"), call("1"), said("ok")]);
        for place in [1, 6, 18, 22] {
            assert_eq!(find_in(&anchors_at(&left, place), &told), Some(place), "item {place}, a call of turn {}", place / 4);
        }
    }

    #[test]
    fn a_place_names_hashes_and_no_word_of_the_conversation() {
        let left = vec![user("my secret plan"), call("call-secret-id-77"), said("the secret answer"), user("another secret")];
        let folder = crate::testkit::scratch::Scratch::new("reading_place_hashes");
        let dir = folder.create();
        let project = reading_file::project_of("/work/app");
        for item in 0..left.len() {
            let anchors = anchors_at(&left, item);
            reading_file::save_in(dir, &project, "sess-1", &anchors, 10, 30).unwrap();
            let text = std::fs::read_to_string(dir.join(format!("{project}-sess-1.json"))).unwrap();
            for word in ["secret", "plan", "answer", "another", "call-"] {
                assert!(!text.contains(word), "item {item}: the file says `{word}`: {text}");
            }
            assert_eq!(reading_file::read_in(dir, &project, "sess-1", 10).unwrap(), anchors, "item {item}: what was written is what is read");
        }
    }

    #[test]
    fn a_place_that_was_filed_is_found_in_the_conversation_as_the_next_window_is_told_it() {
        // The window that ended had the end of every turn among its rows and the record has none; the person said the same words again in a turn that the record has at its end.
        let left: Vec<Item> = (0..8).flat_map(|n| [user("continue"), call(&format!("call-{n}")), said("Done."), footer()]).collect();
        let mut told: Vec<Item> = (0..8).flat_map(|n| [user("continue"), call(&format!("call-{n}")), said("Done.")]).collect();
        told.extend([user("continue"), call("call-8"), said("Done.")]);
        for turn in [0, 3, 7] {
            // The top of the list is the message, the call or the answer of the turn.
            for (within, kept_at) in [(0, 0), (1, 1), (2, 2)] {
                let at = turn * 4 + within;
                assert_eq!(find_in(&anchors_at(&left, at), &told), Some(turn * 3 + kept_at), "turn {turn}, row {within}");
            }
        }
        // The end of a turn is a place of the answer before it.
        assert_eq!(find_in(&anchors_at(&left, 3 * 4 + 3), &told), Some(3 * 3 + 2));
    }

    #[test]
    fn what_is_done_with_the_file_follows_what_the_last_frame_showed() {
        // A place is written once the list is up from its end, whatever was written before (the caller says whether it is the same).
        assert_eq!(step(Reading::At(4), false, false, false), Step::Write);
        assert_eq!(step(Reading::At(4), true, false, true), Step::Write, "drawn at the place at last");
        // The end after a place was filed takes it away; with nothing filed there is nothing to take.
        assert_eq!(step(Reading::End, false, false, true), Step::Forget);
        assert_eq!(step(Reading::End, false, false, false), Step::Leave);
        // The list that was just put at the place of a file shows the end until it is drawn: that is no word of the reader, unless a hand has moved it since.
        assert_eq!(step(Reading::End, true, false, true), Step::Leave);
        assert_eq!(step(Reading::End, true, true, true), Step::Forget);
        // A Thread that is not drawn (a tab that has not been shown) says nothing and loses nothing.
        assert_eq!(step(Reading::Unknown, false, false, true), Step::Leave);
        assert_eq!(step(Reading::Unknown, true, true, true), Step::Leave);
    }

    #[test]
    fn a_place_of_a_file_is_not_gone_to_over_a_reader_who_has_the_list() {
        assert!(!taken_over(false, 3, 3), "nothing happened since the place was asked for");
        assert!(taken_over(false, 3, 4), "a hand moved the list");
        assert!(taken_over(true, 3, 3), "he said something before the agent was up");
        assert!(taken_over(true, 3, 9));
    }
}
