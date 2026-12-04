//! How the answer that is being written comes into view (`design20_thread_reveal`, the owner's of 2026-10-25 15:54: the words of a running
//! Thread come "abruptly, jerkily").
//!
//! An agent's words come in pieces with long pauses and sudden bursts between them (see `governor`), and shown as they come, each burst is on
//! the screen in one frame and the list jumps by what it holds. Here the answer that is being written (the last item of a turn that is at
//! work, while the reader is at its end) is cut at what `Governor` says is in view, and nothing else of the Thread knows: the blocks of the
//! answer, its rows and their signatures go by the cut (`SaidStore::shown`), so a row that is paced is measured again when more of it comes
//! into view and by no other rule.
//!
//! What is paced and what is not:
//! - Only the last item, a `Said`, of a turn that is at work, while the reader is at the end of the list and motion is wanted
//!   (`widgets::moves`: not for reduced motion, not in a scripted run that does not ask for motion). An answer that is finished, one that
//!   was restored with the session, a message of the user and a thought are shown as they always were.
//! - When the turn ends, something else follows the answer (a tool, a plan), the reader scrolls away from the end or motion is turned off, what
//!   is left comes into view within a hundred milliseconds and a step, and the pace lets go.
//! - When the message that the reader sent comes to its line and the list is put on it (the move of the page lands, `page`), what is left comes into
//!   view at once, in that frame (`reveal_ends_at_settle`, `fix222`): the room that the page keeps under the end was worked out from the answer as far
//!   as it was in view, and the next frame has to see the answer whole to say whether it is taller than the box. A wait of a hundred milliseconds of a
//!   clock that a run stepped by hand does not move kept the first words of a long answer, and under them the room that was worked out for those words
//!   alone. The pace that begins again in that look begins from all that came and not from the rows, which are made again of it only after the look
//!   (`Reveal::ended`, b1005).
//! - A page that holds does not make the reader away from the end: the message is at the top and the answer grows under it into the room, which is where
//!   the reader is looking, so the answer that is written under a page comes into view at its pace as it does anywhere else (`ChatView::reader_is_away`,
//!   b977). It is away only when the list is scrolled up and the end of what was said last is not in sight.
//!
//! What it does to the rest of the window:
//! - Selection is of what the text view draws, which is what is in view: what has not come into view cannot be selected. The Copy under an
//!   answer (it shows when the pointer is over the answer, also while it is written) copies what is in view and not the words that came and
//!   are not on the screen yet (`ChatView::copy_message`); the copy of a whole turn is the end of the turn's, when all is in view.
//! - Find searches all that came (the log's own words, as the history rail does), and so counts a word a third of a second before it is on
//!   the screen at the most; its ring stays on the part of the answer that is in view.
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
mod governor;
#[cfg(all(test, feature = "offscreen"))]
mod tests;

use super::*;
pub(super) use fade::{given_to, mark as fade_mark, motion_for};
use governor::Governor;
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

/// The answer that is paced: its item, and the governor of its words.
struct Active {
    ix: usize,
    gov: Governor,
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
    epoch: Option<Instant>,
    active: Option<Active>,
    /// The answer whose pace ended in the last look, and how many bytes of it were in view then (all that came: the pace ends at once when the page lands, `end_at_once`). The
    /// rows are made again of it after that look, and the look that follows in the same frame (`ChatView::sync`) begins a pace for the same answer from where the rows say
    /// they were made, which is for less: it begins from this instead. It is read once, by the next look.
    ended: Option<(usize, usize)>,
    /// What is in view moved while the log did not change: the list is to be set again (`ChatView::sync` looks at it).
    pub(super) dirty: bool,
    /// The one task that is asleep until the next step, and the time it is set for: dropping it calls it off.
    wake: Option<(u64, Task<()>)>,
}

impl Reveal {
    /// Whether no answer is paced: a frame has nothing to ask of it.
    pub(super) fn is_idle(&self) -> bool {
        self.active.is_none()
    }

    /// Looks at the log at `now`: begins to pace the answer that is being written, tells the pace of the words that came, ends it when the
    /// turn is over or the answer is left, and sets the cut that the rows are made by. `away` is the reader being somewhere else than the
    /// end of the list: what is written there is not seen, and is not worth a frame.
    pub(super) fn advance(&mut self, log: &chat::ChatLog, cache: &SaidCache, away: bool, allowed: bool, now: Instant) -> Outcome {
        let epoch = *self.epoch.get_or_insert(now);
        let ms = now.saturating_duration_since(epoch).as_millis() as u64;
        let before = cache.cut();
        let ended = self.ended.take();
        // The answer that is being written: the last item of a turn that is at work, while the reader is at the end (a message that waits behind it is not its end: `ChatLog::writing_item`).
        let writing = log.writing_item().filter(|_| allowed && !away);
        if !allowed {
            self.active = None;
        }
        if let Some(active) = self.active.as_mut() {
            match log.items.get(active.ix) {
                Some(Item::Said(_)) if writing == Some(active.ix) => {}
                // The turn is over, something follows the answer, or the reader went away from the end: what is left comes into view.
                Some(Item::Said(_)) => active.gov.end(ms),
                // The item is gone: the conversation began again, or was cut.
                _ => self.active = None,
            }
        }
        if self.active.is_none()
            && let Some(ix) = writing
            && let Some(Item::Said(text)) = log.items.get(ix)
        {
            // What was in view of it is what the rows were last made for (nothing, for an answer that begins): its words that are more than
            // that are the ones that come into view. A pace that ended in the look before left all that came in view (`ended`), though the rows are not made again yet.
            let seen = cache.borrow().get(&ix).map_or(0, |cached| cached.len);
            let seen = ended.filter(|(at, _)| *at == ix).map_or(seen, |(_, bytes)| seen.max(bytes));
            let seen = if seen <= text.len() && text.is_char_boundary(seen) { cut::chars_of(&text[..seen]) } else { 0 };
            self.active = Some(Active { ix, gov: Governor::begin(ms, seen) });
        }
        let mut outcome = Outcome { changed: false, next: None, now: ms };
        let mut cut_now = None;
        if let Some(active) = self.active.as_mut() {
            match log.items.get(active.ix) {
                Some(Item::Said(text)) if cut::chars_of(text) >= active.gov.arrived() => {
                    active.gov.arrive(ms, cut::chars_of(text));
                    let frame = active.gov.show(ms, text);
                    let done = active.gov.is_ending() && frame.next.is_none() && frame.chars == active.gov.arrived();
                    outcome.next = frame.next;
                    if done {
                        self.ended = Some((active.ix, text.len()));
                        self.active = None;
                    } else {
                        cut_now = Some((active.ix, frame.bytes));
                    }
                }
                // Its words are fewer than they were: it began again.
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
        self.active.as_ref().map_or(0, |active| active.gov.waiting())
    }

    /// The page put the list on the message that was sent: what is left of the answer that is being written comes into view at the next look, whatever
    /// the time is (`Governor::end_at_once`), and the pace lets go in that look. Whether an answer was being paced, which is whether the rows are to be
    /// made again.
    pub(super) fn end_at_once(&mut self) -> bool {
        let Some(active) = self.active.as_mut() else { return false };
        active.gov.end_at_once();
        true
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

    /// Whether the reader is away from the end of the Thread, which is what the pace of the answer (and the count of what is new) asks: the list is scrolled up for the kit, and
    /// the end of what was said last is not in sight under a page that holds. The kit's own value is true while a page holds, because there is room under the end (`page`), and a
    /// reader who sent his message from the end is at the end, so every place that asks says it this way and an answer that is written under a page comes in at its pace (b977,
    /// brought back in b1005: fix222 put `page.settled()` in its place, which made the reader away for as long as a page holds and the answer came in a burst under every page).
    pub(super) fn reader_is_away(&self, cx: &App) -> bool {
        let end = last_drawn(&self.slots).and_then(|last| self.spans.borrow().end_of(last));
        self.list.read(cx).is_scrolled_up() && !self.rest.page.reads_end(end)
    }

    /// The move of the message that was sent landed in this frame (`Page::take_settle`): the pace of the answer that is being written ends at once and
    /// its rows are made again of all that came, before the rows are laid out. The room that the page took was worked out from the answer as far as it
    /// was in view; whole, the answer says in the next frame whether it is taller than the room (`Page::frame`, `outgrown`), and the list follows its end
    /// if it is, as it does where the first chunk comes after the move (`fix222`).
    pub(super) fn reveal_ends_at_settle(&mut self, cx: &mut Context<Self>) {
        if self.reveal.end_at_once() {
            self.reveal_frame(cx);
        }
    }
}
