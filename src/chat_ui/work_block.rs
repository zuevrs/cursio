//! The line under the last row that says what holds the answer, and the list it opens in the transcript.
//!
//! While a turn waits on a question, an approval, a command, a helper or a task, the Thread said it in four places that did not know of each other (the card over the field,
//! the live line, the list of helpers, the tray of what was left running), and while a question waited the tray was not there at all. This is the one place in the
//! transcript where it is said once: a quiet line under the last row (`Waiting on 2 items`) with a chevron, and under a press the list, a row for each thing, joined by
//! identity (`work_join`: an approval and the command it is about are one row). It is no popup and no row of the list: it hangs under the last row as the live line does and
//! the find, the selection and the spans do not know it.
//!
//! A row goes to where its thing is (`work_go`): the card that asks (the keyboard goes there and nothing is picked: a Return answers a card only once a key of its own was
//! used in it), the row of the call that a command or a helper belongs to, or the list of what the agent left running, where a task's Log, Stop and Terminal are. A press
//! that comes after the thing ended goes nowhere. Where it moved the list, Back puts the list and the keyboard where they were (`remember_place`).
//!
//! The list never opens by itself, and what comes while it is open is not moved under the reader's eyes: it hangs in the room under the end, which is below the words
//! that are read. When what held the answer is over the list shuts, and the line stays as `3 finished` until the next message of the person, so that what ran can be looked
//! at again.

use super::foot_card::DOT;
use super::thread_card::{Row, Seat};
use super::view_cite::Kept;
use super::work_join::{self, Call, Entry, Given, Go, Join, Key, MOST, Role};
use super::*;
use crate::acp::plan::Subagent;
use crate::chat::{Item, ToolState};
use std::sync::Arc;
use std::time::Duration;

/// The air between the bottom of the last row (or of the line that hangs under it) and the block.
const AIR: f32 = 4.0;

/// How the names of the stops of the Tab key that the line makes for itself begin: its head, each row of its list and the line that counts what only runs.
const STOPS: &str = "chat-work-";

/// How many items of a turn are looked through for the calls that matter: a turn is far shorter than that, and a Thread that is long is not walked from its start.
const WALK: usize = 4000;

/// What the person has done to the block and what it has seen of the turn.
pub(super) struct Work {
    open: bool,
    had_lines: bool,
    seen: work_join::Seen,
    /// The answer of the scan of the rows that `seen` last wrote the open commands of: the same answer is the same commands, and is not written down again.
    scan_seen: Option<Arc<Scan>>,
    /// How many times the Thread had been told again from its start at the last look (`ChatLog::replays`): a count that moved is a telling that made the rows again.
    told: u32,
    /// How long a command goes before it is listed (`work_join::LONG_CALL`); a test shortens it.
    pub(super) long: Duration,
}

impl Default for Work {
    fn default() -> Self {
        Work { open: false, had_lines: false, seen: work_join::Seen::default(), scan_seen: None, told: 0, long: work_join::LONG_CALL }
    }
}

/// What a walk over the rows of the turn found: the calls that matter, and which turn it is (where the message of the person that began it stands).
struct Scan {
    calls: Vec<Call>,
    turn: usize,
}

/// What the scan is asked about: the call that a question is about and the calls that began the helpers at work, which it keeps whether they are open or not.
#[derive(PartialEq)]
struct Wanted {
    asked: Option<String>,
    begun: Vec<String>,
}

/// The key of the scan in the answers that the rows keep for as long as nothing changes them.
const SCAN: &str = "work_scan";

/// One row of the list, as plain data: the rows are made where they are drawn (`block_el`), once for each row of the list that the last row is.
#[derive(Clone)]
struct Line {
    key: Option<Key>,
    label: String,
    doing: Option<String>,
    held: bool,
    go: Option<Go>,
    stop: Option<FocusHandle>,
    /// What the line is for where it is no thing of the turn: the line that counts what only runs.
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Thing,
    More,
    Alone,
    Ended,
}

/// What one frame draws of the block.
#[derive(Clone)]
pub(super) struct Shown {
    head: String,
    open: bool,
    head_stop: FocusHandle,
    lines: Vec<Line>,
    /// The room it takes under the end of the list.
    pub(super) room: f32,
}

fn row_height() -> f32 {
    Seat::Turn.measures().row
}

/// What the head says: how many things the turn waits on, or, where it waits on none, what went. `lines` is whether the join is told at all (`work_shown`).
fn head_words(join: &Join, ended: usize, lines: bool) -> String {
    if lines {
        return tr_n!(join.holds.len(), "Waiting on {n} item", "Waiting on {n} items").to_string();
    }
    tr_f!("{n} finished", n = ended)
}

fn alone_words(n: usize) -> String {
    tr_n!(n, "{n} runs on its own", "{n} run on their own").to_string()
}

/// What the call is called in a line: the command as the agent gave it.
fn call_label(tool: &crate::chat::Tool) -> String {
    crate::wire::tidy(&tool.title, crate::running::LABEL_MOST).unwrap_or_default()
}

/// The walk over the rows of the turn, from its end back to the message of the person that began it.
fn scan_rows(items: &[Item], asked_call: Option<&str>, roster: &[Subagent]) -> Scan {
    let wanted = |id: &str| asked_call == Some(id) || roster.iter().any(|row| work_join::at_work(row) && row.parent_call.as_deref() == Some(id));
    let mut calls = Vec::new();
    let mut turn = 0;
    for (at, item) in items.iter().enumerate().rev().take(WALK) {
        match item {
            // The turn began here: what is before it is not what the answer waits on.
            Item::User { queued: false, .. } => {
                turn = at + 1;
                break;
            }
            Item::Tool(tool) if tool.parent.is_none() => {
                let open = tool.state == ToolState::Running;
                if open || wanted(&tool.id) {
                    calls.push(Call { id: tool.id.clone(), label: call_label(tool), open, command: tool.kind == "execute" });
                }
            }
            _ => {}
        }
    }
    calls.reverse();
    Scan { calls, turn }
}

/// The scan of this Thread's turn. The rows are walked once for each change of them (or of what is asked), and the answer is handed on again, so that a frame in which nothing
/// was told asks nothing of the rows of a turn, however many calls it has.
fn scan_of(log: &crate::chat::ChatLog, asked_call: Option<&str>) -> Arc<Scan> {
    let begun = log.subagents.iter().filter(|row| work_join::at_work(row)).filter_map(|row| row.parent_call.clone()).collect();
    let about = Wanted { asked: asked_call.map(str::to_string), begun };
    log.items.memo_for(SCAN, about, |items| scan_rows(items, asked_call, &log.subagents))
}

impl ChatView {
    /// What the Thread says now of what holds its answer, joined; whether a question waits; whether a turn is at work (or a question waits), for only then is anything held. What
    /// stands is written into what the block has seen. None where there is no Thread of an agent, it is over, or it is a picture that is kept.
    fn work_join_now(&mut self, cx: &App) -> Option<(Join, bool, bool)> {
        let now = widgets::now();
        let terminal = self.terminal.clone();
        let log = terminal.read(cx).chat()?;
        if log.over || log.previewing() {
            return None;
        }
        // The Thread was told again from its start since the last look: the commands that stood open keep the time they were first seen for when they are told open again, which a long Thread does
        // in parts, with frames between them in which nothing is open. A command that was never seen has none, and is counted from when it is seen.
        if log.replays != self.work.told {
            self.work.told = log.replays;
            self.work.seen.told_again(now);
        }
        let asked = log.asked();
        let scan = (asked.is_some() || log.working.is_some() || log.subagents.iter().any(work_join::at_work)).then(|| scan_of(log, asked.and_then(|ask| ask.call())));
        // What is open is written down once for each answer of the scan, and not in a frame in which nothing was told.
        let same = match (&self.work.scan_seen, &scan) {
            (Some(was), Some(is)) => Arc::ptr_eq(was, is),
            (None, None) => true,
            _ => false,
        };
        if !same {
            let of = work_join::TurnId { session: log.session.clone(), who: log.who.clone(), sent: log.items.sent_users() };
            self.work.seen.note_open(scan.iter().flat_map(|scan| scan.calls.iter()).filter(|call| call.open).map(|call| call.id.as_str()), now, &of);
            self.work.scan_seen = scan.clone();
        }
        let long = self.work.long;
        let seen = &self.work.seen;
        let calls: &[Call] = scan.as_ref().map(|scan| scan.calls.as_slice()).unwrap_or(&[]);
        let given = Given { asked, calls, roster: &log.subagents, programs: log.running.len() };
        let join = work_join::join(&given, &|id| seen.old_enough(id, now, long));
        // Where nothing is scanned the turn is the one that was last seen: what went in it is kept until a message of the person begins another.
        let turn = scan.as_ref().map_or_else(|| self.work.seen.turn(), |scan| scan.turn);
        self.work.seen.note(&join, turn, now);
        Some((join, asked.is_some(), asked.is_some() || log.working.is_some()))
    }

    /// The block for this frame: none where nothing holds the answer and nothing went in this turn.
    pub(super) fn work_shown(&mut self, cx: &mut Context<Self>) -> Option<Shown> {
        let Some((join, asking, at_work)) = self.work_join_now(cx) else {
            self.work = Work { long: self.work.long, ..Work::default() };
            return None;
        };
        // A turn that is over holds nothing, whatever still runs beside it (the strip over the field tells that). A question that is all the turn waits on is the card's to tell:
        // the line stands once there is something beside it.
        let lines = at_work && join.has_lines() && !join.only_asks();
        // The list shuts when what held the answer is over, and does not open when something comes: only a press opens it.
        if lines != self.work.had_lines {
            self.work.had_lines = lines;
            self.work.open = false;
        }
        let ended = self.work.seen.ended().len();
        if !lines && ended == 0 {
            self.work.open = false;
            return None;
        }
        let head = head_words(&join, ended, lines);
        let mut shown = Vec::new();
        if self.work.open {
            let held_by = |entry: &Entry| entry.role == Role::Holds;
            let things: Vec<&Entry> = if lines { join.entries().collect() } else { Vec::new() };
            for (n, entry) in things.iter().take(MOST).enumerate() {
                shown.push(Line {
                    key: Some(entry.key.clone()),
                    label: entry.label.clone(),
                    doing: entry.doing.clone(),
                    held: held_by(entry),
                    // A task's place is the tray, which a question that waits has put away (`tray::may_stand`): the line says what it is and goes nowhere meanwhile.
                    go: entry.go.clone().filter(|go| !(asking && *go == Go::Tray)),
                    stop: Some(self.stop_handle(&format!("chat-work-item-{n}"), cx)),
                    kind: Kind::Thing,
                });
            }
            if things.len() > MOST {
                shown.push(Line { key: None, label: crate::words_running::PROCESSES.and_more(things.len() - MOST), doing: None, held: false, go: None, stop: None, kind: Kind::More });
            }
            if lines && join.alone > 0 {
                let go = (!asking).then_some(Go::Tray);
                let stop = go.is_some().then(|| self.stop_handle("chat-work-alone", cx));
                shown.push(Line { key: None, label: alone_words(join.alone), doing: None, held: false, go, stop, kind: Kind::Alone });
            }
            if !lines {
                for ended in self.work.seen.ended() {
                    shown.push(Line {
                        key: Some(ended.key.clone()),
                        label: ended.label.clone(),
                        doing: Some(tr_f!("Finished after {}", crate::elapsed::took_secs(ended.secs.max(1)))),
                        held: false,
                        go: None,
                        stop: None,
                        kind: Kind::Ended,
                    });
                }
            }
        }
        let room = AIR + (1 + shown.len()) as f32 * row_height();
        Some(Shown { head, open: self.work.open, head_stop: self.stop_handle("chat-work-head", cx), lines: shown, room })
    }

    /// A press on the head: the list opens, or shuts.
    pub(super) fn work_toggle(&mut self, cx: &mut Context<Self>) {
        self.work.open = !self.work.open;
        cx.notify();
    }

    /// The row of the call `id` in this Thread's items, found when it is wanted.
    fn call_row(&self, id: &str, cx: &App) -> Option<usize> {
        self.terminal.read(cx).chat()?.items.iter().rposition(|item| matches!(item, Item::Tool(tool) if tool.id == id))
    }

    /// A press on a row of the list: the Thread goes to where the thing is. The thing is looked for as it stands NOW, and one that ended since the row was drawn is not gone to;
    /// the row it was is gone by the next frame. Nothing is answered, picked, stopped or sent by going. `_door` is the name of the stop of the row that was pressed: the keyboard
    /// is looked for on every stop of the line, whichever row it is on.
    pub(super) fn work_go(&mut self, key: Key, _door: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some((join, ..)) = self.work_join_now(cx) else { return };
        let Some(go) = join.entries().find(|entry| entry.key == key).and_then(|entry| entry.go.clone()) else {
            cx.notify();
            return;
        };
        match go {
            Go::Question => {
                self.ask_show(window, cx);
            }
            Go::Call(id) => {
                let Some(row) = self.call_row(&id, cx) else {
                    cx.notify();
                    return;
                };
                // The keyboard stays where the press found it, and Back gives it back there. A press of the pointer does not move it (`controls::key_stop`): it may be in the card that asks or
                // in its line for words, where the answer is being written, or in the bar of the find. A key that pressed a row has it ON the line under the last row, which hangs under the last row of the
                // Thread and is not drawn once the list has gone up: a window whose focused handle is in no frame sends every key to its root. So there the keyboard goes to the field, which is drawn,
                // and Back leaves it there.
                let on_the_line = crate::controls::stop_here(window).is_some_and(|here| here.starts_with(STOPS));
                let kept = if on_the_line {
                    window.focus(&self.focus, cx);
                    None
                } else {
                    self.keyboard_to_keep(window, cx)
                };
                self.remember_place(kept, cx);
                self.reveal(row, cx);
            }
            Go::Tray => {
                self.show_running(cx);
            }
        }
        cx.notify();
    }

    /// A press on the line that counts what only runs: the list of what the agent left running opens, where there is one.
    pub(super) fn work_go_tray(&mut self, cx: &mut Context<Self>) {
        self.show_running(cx);
        cx.notify();
    }

    /// The keyboard goes to the card that asks, as a place to start from and no decision: nothing in it is picked and no key counts as used (a Return answers a card only once
    /// one did, `card_takes`), so that the press that came here, pressed twice, cannot answer it. A card that was shut opens. Whether there is a card.
    fn ask_show(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.ask_now(cx).is_none() {
            return false;
        }
        if self.ask.draft.shut {
            self.ask_toggle_shut(window, cx);
        }
        self.ask.draft.keys = false;
        window.focus(&self.ask.focus, cx);
        cx.notify();
        true
    }

    /// Where the keyboard is, where it is a place that Back can give it back to (`remember_place`): the card that asks, or its line for words, or the bar of the find. Anywhere else it is, the field has it
    /// after Back. The box that edits a message is not one of them: a turn that begins closes it (`ChatView::sync`), so it is never open under a line that waits on a command.
    fn keyboard_to_keep(&self, window: &Window, cx: &App) -> Option<Kept> {
        let line = self.ask.field.read(cx).focus.clone();
        if line.is_focused(window) {
            Some(Kept::Card(line))
        } else if self.ask.focus.contains_focused(window, cx) {
            Some(Kept::Card(self.ask.focus.clone()))
        } else if self.find_has_keyboard(window, cx) {
            Some(Kept::Find)
        } else {
            None
        }
    }

    /// The keyboard is on a stop of the line under the last row (its head, a row of its list, the line that counts what only runs) that this frame does not draw: the list shut because what held the
    /// answer is over, or the line has gone. A window whose focused handle is in no frame sends every key to its root, so the keyboard goes to the head of the line where it stands, and to the field
    /// where it does not. Where the stop is drawn the keyboard stays.
    pub(super) fn work_stop_kept(&mut self, shown: Option<&Shown>, window: &mut Window, cx: &mut Context<Self>) {
        let stands = shown.is_some_and(|shown| shown.head_stop.is_focused(window) || shown.lines.iter().any(|line| line.stop.as_ref().is_some_and(|stop| stop.is_focused(window))));
        if stands {
            return;
        }
        let on_the_line = self.stops.borrow().iter().any(|(name, stop)| name.starts_with(STOPS) && stop.is_focused(window));
        if !on_the_line {
            return;
        }
        match shown {
            Some(shown) => window.focus(&shown.head_stop, cx),
            None => window.focus(&self.focus, cx),
        }
    }

    /// Whether the list is open, for a test.
    #[cfg(test)]
    pub(super) fn work_open(&self) -> bool {
        self.work.open
    }

    /// How many things that went are kept for this turn, for a test.
    #[cfg(test)]
    pub(super) fn work_kept(&self) -> usize {
        self.work.seen.ended().len()
    }
}

#[cfg(test)]
impl Shown {
    /// What the block says, for a test: its head and a row for each line, with what the row says it is doing.
    pub(super) fn words(&self) -> (String, Vec<(String, Option<String>)>) {
        (self.head.clone(), self.lines.iter().map(|line| (line.label.clone(), line.doing.clone())).collect())
    }
}

/// The row with the block hung under its own bottom edge, when it is the last row that is drawn (`last`) and there is a block. `below` is how far under the row the block
/// begins: where the live line or a plugin's hold already hangs there, under it. The caller puts this whole in the box that the end of the list glides in, as
/// `turn_hold::under` is put.
pub(super) fn under(row: AnyElement, last: bool, shown: Option<&Shown>, below: f32, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let Some(shown) = shown.filter(|_| last) else { return row };
    div()
        .relative()
        .w_full()
        .child(row)
        .child(div().absolute().top(relative(1.0)).left_0().right_0().pt(px(below + AIR)).child(block_el(shown, theme, view)))
        .into_any_element()
}

fn block_el(shown: &Shown, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let seat = Seat::Turn;
    let toggle = view.clone();
    let head = Row::new(("chat-work-head", 0))
        .sign(rich::chevron(shown.open, None, ("chat-work-chevron", 0), theme))
        .quiet()
        .name(shown.head.clone())
        .name_mark("chat-work-title".to_string())
        .press(move |_: &ClickEvent, _, cx| {
            toggle.update(cx, |this, cx| this.work_toggle(cx)).ok();
        })
        .stop(shown.head_stop.clone(), "chat-work-head")
        .mark("chat-work-head".to_string());
    let mut column = div().w_full().flex().flex_col().child(head.element(seat, theme, false));
    for (n, line) in shown.lines.iter().enumerate() {
        column = column.child(line_el(n, line, seat, theme, view));
    }
    // At the text edge, where the words of the rows over it begin: a row of this seat keeps its own `side` inside its box.
    let edge = (super::user_box::TEXT_IN - seat.measures().side).max(0.0);
    named(in_column(div().pl(px(edge)).child(column)), || "chat-work".to_string()).into_any_element()
}

fn line_el(n: usize, line: &Line, seat: Seat, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let ink = if line.held { theme.waiting } else { theme.text_faint };
    let mut row = Row::new(("chat-work-item", n)).quiet().name(line.label.clone());
    row = match line.kind {
        Kind::Thing => row.sign(widgets::dot(ink, DOT)).name_mark(format!("chat-work-label-{n}")).mark(format!("chat-work-row-{n}")),
        Kind::Ended => row.sign(widgets::dot(theme.text_faint, DOT)).name_mark(format!("chat-work-ended-label-{n}")).mark(format!("chat-work-ended-{n}")),
        Kind::More => row.mark("chat-work-more".to_string()),
        Kind::Alone => row.sign(widgets::dot(theme.text_faint, DOT)).mark("chat-work-alone".to_string()),
    };
    if let Some(doing) = line.doing.clone() {
        let says = crate::graphemes::head(&crate::probe::slug(&doing, || "doing".to_string()), 64).to_string();
        let figure = div().flex_none().max_w(px(220.0)).truncate().text_size(px(seat.measures().figure)).text_color(dim(theme)).child(SharedString::from(doing));
        row = row.figures(named(named(figure, move || format!("chat-work-doing-{n}")), move || format!("chat-work-says-{says}")));
    }
    if let (Some(stop), Some(go)) = (line.stop.clone(), line.go.clone()) {
        let (to, key, door) = (view.clone(), line.key.clone(), format!("chat-work-item-{n}"));
        let name = door.clone();
        row = row
            .press(move |_: &ClickEvent, window, cx| match key.clone() {
                Some(key) => {
                    let door = door.clone();
                    to.update(cx, |this, cx| this.work_go(key, door, window, cx)).ok();
                }
                None => {
                    if go == Go::Tray {
                        to.update(cx, |this, cx| this.work_go_tray(cx)).ok();
                    }
                }
            })
            .stop(stop, name);
    }
    row.element(seat, theme, false)
}
