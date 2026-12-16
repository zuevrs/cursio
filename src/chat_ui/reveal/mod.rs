//! How the answer that is being written comes into view (`design20_thread_reveal`, the owner's of 2026-10-25 15:54: the words of a running
//! Thread come "abruptly, jerkily"; and again of the answer that should flow at a steady, readable pace however its words arrive).
//!
//! An agent's words come in pieces with long pauses and sudden walls between them (see `pacer`), and shown as they come, each wall is on
//! the screen in one frame and the list jumps by what it holds. Here the answer that is being written (the last item of a turn that is at
//! work, while the reader is at its end) is cut at what `Pacer` says is in view, and nothing else of the Thread knows: the blocks of the
//! answer, its rows and their signatures go by the cut (`SaidStore::shown`), so a row that is paced is measured again when more of it comes
//! into view and by no other rule.
//!
//! What is paced and what is not:
//! - Only the last item, a `Said`, of a turn that is at work, while the reader is at the end of the list, the window can be seen and motion is
//!   wanted (`widgets::moves`: not for reduced motion, not in a scripted run that does not ask for motion). An answer that is finished, one that
//!   was restored with the session, a message of the user and a thought are shown as they always were.
//! - When the turn ends or something else follows the answer (a tool, a plan), what is left comes into view within a quarter of a second and
//!   a step, and the pace lets go. An answer of some length that comes in the very look in which its turn ends (an agent that does not write by the
//!   word, or a wall and its end read together) is brought in the same way (`Reveal::advance`, `WHOLE_AT_END`), so that it is not one frame.
//!   When the reader scrolls away from the end, the window is covered or minimised, or motion is turned off,
//!   all that came is in view at once: no pace is kept for nobody, and no timer runs for a window that is not drawn.
//! - A text that is not the one the pace knows with more after it (the answer was cut or written again) begins a new pace (`Pacer::extends`).
//! - The pace that begins again in the look after one that ended begins from all that came and not from the rows, which are made again of it only after the look
//!   (`Reveal::ended`, b1005).
//! - The reader is away when the list is scrolled up (`ChatView::reader_is_away`): a message that was sent goes to the end like every other and the answer grows
//!   under it, where the reader is looking, so the answer comes into view at its pace.
//!
//! What it does to the rest of the window:
//! - Selection is of what the text view draws, which is what is in view: what has not come into view cannot be selected. The Copy under an
//!   answer (it shows when the pointer is over the answer, also while it is written) copies what is in view and not the words that came and
//!   are not on the screen yet (`ChatView::copy_message`); the copy of a whole turn is the end of the turn's, when all is in view.
//! - Find searches all that came (the log's own words, as the history rail does), and so counts a word that is a moment from the screen
//!   at the most; its ring stays on the part of the answer that is in view.
//! - The list follows the end as it did (`glide`): the row grows in its box over a moment and the rows above rise with it.
//!
//! The pace asks for a frame only while something is left to come into view (one task asleep until the next step), and for none when all is
//! in view. In a run that steps motion by hand (`CURSIO_MOTION=step`) no task is made: each `tick` draws a frame, and the frame steps the pace.
//!
//! The words that the pace lets into view come in faint and clear over `Tempo::WORD_IN` (`build123`, `fade`): the text view of the library does
//! it, for the views of the paced item only, as paint, so none of the above knows of it. The library's clock is the wall's, not the one that a
//! `tick` steps: a stepped run shows the words at once.

mod cut;
mod fade;
#[cfg(all(test, feature = "offscreen"))]
mod fade_tests;
mod pacer;
#[cfg(all(test, feature = "offscreen"))]
mod long_answer_tests;
#[cfg(all(test, feature = "offscreen"))]
mod tests;
#[cfg(all(test, feature = "offscreen"))]
mod behind_tests;

use super::*;
pub(super) use fade::{given_to, mark as fade_mark, motion_for};
use pacer::Pacer;
use gpui_kit::Task;

/// Whether motion is wanted at all: it is not for reduced motion, and not in a scripted run that does not ask for it.
pub(super) fn allowed() -> bool {
    widgets::moves()
}

/// What time it is for the pace: the executor's clock, the one that the task's timer sleeps by, so that a frame that a task asked for never
/// reads a time before it was set for. In a run that steps motion by hand it is the motion clock that `tick` steps (as the creature's is).
pub(super) fn clock(cx: &App) -> Instant {
    if widgets::step_mode() { widgets::now() } else { cx.background_executor().now() }
}

/// How many characters an answer must have that comes in the look in which its turn ends before it is let in by the pace of an end, and not shown whole: a few
/// lines come as one frame and nobody minds, a screenful does.
const WHOLE_AT_END: usize = 1200;

/// How many characters may come at once and be let into view by the pace. The rows are made again of what is in view at each
/// step, and a wall of megabytes, let in over some forty steps, held the window for seconds at each of them; nobody reads it
/// as it comes, so it is in view at once, as it is for a reader who is away from the end. The words that come after it are paced.
const MOST_WALL: usize = 128 * 1024;

/// The answer that is paced: its item, and the pace of its words.
struct Active {
    ix: usize,
    pace: Pacer,
}

/// What a look at the log found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Outcome {
    /// What is in view of the answer is not what the rows were made for: the rows are to be made again.
    pub changed: bool,
    /// When the pace has more to show (milliseconds of its own clock); none when all is in view.
    pub next: Option<u64>,
    /// The time of this look, on the same clock.
    pub now: u64,
}

/// The pace of the answer that is being written in one Thread.
#[derive(Default)]
pub(super) struct Reveal {
    /// The window cannot be seen (covered, minimised, on a sleeping display): nothing is paced, as nobody would see it (`ChatView::window_seen`).
    hidden: bool,
    /// The Thread is in a tab behind the one in front (`ChatView::set_in_front`): it is paced for nobody either, and it is a reason of its own, so that a window that is seen
    /// again does not pace a Thread that is still behind.
    behind: bool,
    epoch: Option<Instant>,
    active: Option<Active>,
    /// The answer whose pace ended in the last look, and how many bytes of it were in view then (all that came). The
    /// rows are made again of it after that look, and the look that follows in the same frame (`ChatView::sync`) begins a pace for the same answer from where the rows say
    /// they were made, which is for less: it begins from this instead. It is read once, by the next look.
    ended: Option<(usize, usize)>,
    /// How many times the rows were replaced whole and how many items there were at the look before: what stands after them is new, and the first look (and the first after
    /// the rows were replaced) sees nothing new, so that a Thread that is opened late shows what it has as it always did.
    looked: Option<(u64, usize)>,
    /// What is in view moved while the log did not change: the list is to be set again (`ChatView::sync` looks at it).
    pub(super) dirty: bool,
    /// The one task that is asleep until the next step, and the time it is set for: dropping it calls it off.
    wake: Option<(u64, Task<()>)>,
}

/// How many characters of the answer at `ix` are in view: what the rows were last made for (nothing, for an answer that begins), and all that came when a pace ended in the look
/// before (`Reveal::ended`), though the rows are not made again yet. The words that are more than that are the ones that come into view.
fn seen_of(cache: &SaidCache, ended: Option<(usize, usize)>, ix: usize, text: &str) -> usize {
    let seen = cache.borrow().get(&ix).map_or(0, |cached| cached.len);
    let seen = ended.filter(|(at, _)| *at == ix).map_or(seen, |(_, bytes)| seen.max(bytes));
    if seen <= text.len() && text.is_char_boundary(seen) { cut::chars_of(&text[..seen]) } else { 0 }
}

impl Reveal {
    /// Whether no answer is paced: a frame has nothing to ask of it.
    pub(super) fn is_idle(&self) -> bool {
        self.active.is_none()
    }

    /// The item whose words are being let into view, if any: its row grows while they come, and the list lets the end of the list begin at it
    /// when rows that came after it stand below it (`glide`).
    pub(super) fn paced_item(&self) -> Option<usize> {
        self.active.as_ref().map(|active| active.ix)
    }

    /// Tells that the window cannot be seen, or can again; whether that is a change.
    pub(super) fn set_hidden(&mut self, hidden: bool) -> bool {
        std::mem::replace(&mut self.hidden, hidden) != hidden
    }

    /// Tells that the Thread is in a tab behind the one in front, or in front again; whether that is a change.
    pub(super) fn set_behind(&mut self, behind: bool) -> bool {
        std::mem::replace(&mut self.behind, behind) != behind
    }

    /// Whether the Thread is in a tab behind the one in front: nobody sees its seconds or its answer.
    pub(super) fn is_behind(&self) -> bool {
        self.behind
    }

    /// Looks at the log at `now`: begins to pace the answer that is being written, tells the pace of the words that came, ends it when the
    /// turn is over or the answer is left, and sets the cut that the rows are made by. `away` is the reader being somewhere else than the
    /// end of the list: what is written there is not seen, and is not worth a frame.
    pub(super) fn advance(&mut self, log: &chat::ChatLog, cache: &SaidCache, away: bool, allowed: bool, now: Instant) -> Outcome {
        let epoch = *self.epoch.get_or_insert(now);
        let ms = now.saturating_duration_since(epoch).as_millis() as u64;
        let before = cache.cut();
        let ended = self.ended.take();
        let looked = self.looked.replace((log.swaps, log.items.len())).filter(|(swaps, _)| *swaps == log.swaps).map(|(_, len)| len);
        // A window that cannot be seen, and a Thread in a tab behind the one in front, are a reader who is away: what comes is shown as it comes, and nothing is asked of the clock.
        let away = away || self.hidden || self.behind;
        // The answer that is being written: the last item of a turn that is at work, while the reader is at the end (a message that waits behind it is not its end: `ChatLog::writing_item`).
        let writing = log.writing_item().filter(|_| allowed && !away);
        if !allowed {
            self.active = None;
        }
        if let Some(active) = self.active.as_mut() {
            match log.items.get(active.ix) {
                Some(Item::Said(_)) if writing == Some(active.ix) => {}
                // The reader went away from the end, or the window cannot be seen: all that came is in view at once.
                Some(Item::Said(_)) if away => active.pace.end_at_once(ms),
                // The turn is over, or something follows the answer: what is left comes into view.
                Some(Item::Said(_)) => active.pace.end(ms),
                // The item is gone: the conversation began again, or was cut.
                _ => self.active = None,
            }
        }
        if self.active.is_none()
            && let Some(ix) = writing
            && let Some(Item::Said(text)) = log.items.get(ix)
        {
            let seen = seen_of(cache, ended, ix, text);
            if cut::chars_of(text).saturating_sub(seen) <= MOST_WALL {
                self.active = Some(Active { ix, pace: Pacer::begin(ms, seen) });
            }
        }
        // An answer that came in the look in which its turn ended was never at work in one: it comes into view as an end does, in the quarter of a second and a step, and not as one frame.
        // The footer that stands after it is new (`looked`) and the answer is the item before it; a Thread that was opened with its turn over, or whose rows were replaced whole, has no look before it.
        if self.active.is_none()
            && writing.is_none()
            && allowed
            && !away
            && let Some(looked) = looked
            && let Some(footer) = log.items.iter().rposition(|item| matches!(item, Item::Footer { .. }))
            && footer >= looked
            && let Some(ix) = footer.checked_sub(1)
            && let Some(Item::Said(text)) = log.items.get(ix)
        {
            let seen = seen_of(cache, ended, ix, text);
            if (WHOLE_AT_END..=MOST_WALL).contains(&cut::chars_of(text).saturating_sub(seen)) {
                let mut pace = Pacer::begin(ms, seen);
                pace.arrive(ms, text);
                // The first words are in view in this look, as they are for every answer, and what is left comes from there.
                let _ = pace.show(ms, text);
                pace.end(ms);
                self.active = Some(Active { ix, pace });
            }
        }
        let mut outcome = Outcome { changed: false, next: None, now: ms };
        let mut cut_now = None;
        if let Some(active) = self.active.as_mut() {
            match log.items.get(active.ix) {
                Some(Item::Said(text)) if active.pace.extends(text) => {
                    active.pace.arrive(ms, text);
                    // A wall that is more than the pace takes in is in view at once, and the pace goes on from it.
                    if active.pace.waiting() > MOST_WALL {
                        active.pace.end_at_once(ms);
                    }
                    let frame = active.pace.show(ms, text);
                    let done = active.pace.is_ending() && frame.next.is_none() && frame.chars == active.pace.arrived();
                    outcome.next = frame.next;
                    if done {
                        self.ended = Some((active.ix, text.len()));
                        self.active = None;
                    } else {
                        cut_now = Some((active.ix, frame.bytes));
                    }
                }
                // Its words are fewer than they were, or are not the ones that came: it began again.
                _ => self.active = None,
            }
        }
        cache.set_cut(cut_now);
        outcome.changed = before != cut_now;
        // A recording writes down how much of the answer is in view and how much has come (a run that is not recorded asks nothing of it).
        #[cfg(feature = "offscreen")]
        super::flash_frames::note_cut(cut_now.and_then(|(ix, bytes)| match log.items.get(ix) {
            Some(Item::Said(text)) => Some((ix, bytes, text.len())),
            _ => None,
        }));
        outcome
    }

    /// Sets the one task to ask for a frame at `next`, in place of the one that was set, or none when nothing is left to come.
    fn sleep_until(&mut self, next: Option<u64>, now: u64, cx: &mut Context<ChatView>) {
        let Some(at) = next else {
            self.wake = None;
            return;
        };
        // A run that steps motion by hand draws a frame at each step, and a timer of the wall clock would be nobody's time there.
        if widgets::step_mode() || self.wake.as_ref().is_some_and(|(due, _)| *due == at) {
            return;
        }
        let wait = Duration::from_millis(at.saturating_sub(now));
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| {
                this.reveal.wake = None;
                // The step is taken here and not in the frame that the notice asks for, so that the step is one frame and not two: a list
                // that is set again while a frame is drawn asks for another.
                this.reveal_frame(cx);
                cx.notify();
            });
        });
        self.wake = Some((at, task));
    }

    /// Whether a task is asleep: the proof that a Thread with nothing to come into view has made no timer.
    #[cfg(test)]
    pub(super) fn is_asleep(&self) -> bool {
        self.wake.is_some()
    }

    /// How many of the answer's characters are not in view yet, and how many came: for the tests and the study of the pace.
    #[cfg(test)]
    pub(super) fn waiting(&self) -> usize {
        self.active.as_ref().map_or(0, |active| active.pace.waiting())
    }

}

impl ChatView {
    /// The frame's look at the pace: if a step is due, the list is set again for what is in view now (what the log's own change does when
    /// words come), and the task that asks for the next step is set.
    pub(super) fn reveal_frame(&mut self, cx: &mut Context<Self>) {
        if self.reveal.is_idle() {
            return;
        }
        let away = self.reader_is_away(cx);
        let now = clock(cx);
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let outcome = self.reveal.advance(log, &self.said_blocks, away, allowed(), now);
        if outcome.changed {
            self.reveal.dirty = true;
            self.sync(cx);
        }
        self.reveal.sleep_until(outcome.next, outcome.now, cx);
    }

    /// The window was covered, minimised or shown again (`WindowVisibility`): a window that cannot be seen is paced for nobody, so the pace of the answer lets go
    /// at once and no timer runs for it; when it can be seen again, what comes after is paced from what is in view.
    pub(super) fn window_seen(&mut self, seen: bool, cx: &mut Context<Self>) {
        if self.reveal.set_hidden(!seen) {
            self.reveal_frame(cx);
            cx.notify();
        }
    }

    /// Whether the reader is away from the end of the Thread, which is what the pace of the answer (and the count of what is new) asks: the list is scrolled up for the kit.
    pub(super) fn reader_is_away(&self, cx: &App) -> bool {
        self.list.read(cx).is_scrolled_up()
    }
}
