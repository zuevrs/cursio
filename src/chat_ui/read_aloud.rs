//! Reading an answer of the agent aloud from the paragraph that was chosen with the bar over a selection (`BarAction::Read`), to the end of that answer: the Thread's side of it.
//!
//! What is read and how it is cut is `voice::reader::passage`, how one reading goes on is `voice::reader::reading`, and which voice may speak is `voice::reader::floor`. What is here is what only
//! the Thread knows: which answer was chosen, what the small bar over the end of the list says and does while a reading is on, and when the Thread that began a reading is not the one it was begun
//! in any more. A reading is the person's own act and nothing else: it sends the agent nothing, adds no row to the log, takes no key from the field and does not move the list.

use super::cursor::bar_frame;
use super::*;
use crate::design::Lit;
use crate::voice::reader::floor::{self, Refused, Ticket};
use crate::voice::reader::passage::{LeftOut, Passage};
use crate::voice::reader::reading::{End, Reading, Stage, Why};
use crate::voice::turns::{Mute, NoVoice};
use gpui_kit::{anchored, deferred, point};

/// How often the voice is asked how a reading goes. A sentence takes seconds, so this is fast enough for the next one to follow without a gap and slow enough to cost nothing.
const BEAT: Duration = Duration::from_millis(100);

/// How long a word about a reading that did not begin, or that ended with something left out, stays over the list.
const NOTE_FOR: Duration = Duration::from_secs(6);

/// How many answers before the one a selection was let go in are looked into for the words that it began with: a drag from the end of one answer into the next begins in the first.
const LOOK_BACK: usize = 12;

/// How many bytes of the beginning of an answer are kept to tell, later, that it is still the same answer.
const PREFIX: usize = 96;

/// A reading that this Thread began, or the word about one that did not.
pub(super) struct ReadAloud {
    mode: Mode,
    /// The beat that asks the voice how it goes and takes a word away when its time is up; it ends with the reading, which holds it.
    beat: Option<gpui_kit::Task<()>>,
}

enum Mode {
    /// A reading that is going on, or paused.
    On(Going),
    /// What became of a reading, in words, and when it was said: it stays for `NOTE_FOR`.
    Note { words: String, since: Instant },
}

/// One reading and what it holds on to. It lets go of the voice when it is dropped, which silences it: a Thread that is closed, a pane that is gone and a reading that is replaced all end it there.
struct Going {
    reading: Reading,
    ticket: Ticket,
    /// Which item of the log is read, how long its words were and how they began when the reading was begun: an item that is not that answer any more, or is shorter, closes the reading.
    item: usize,
    length: usize,
    prefix: String,
    /// The agent's session when it began (`call::generation_of`): another one is a Thread that is not this one any more.
    generation: u64,
}

impl Going {
    fn blocked(&self) -> bool {
        floor::with(|floor| floor.blocked(self.ticket))
    }
}

fn call_notice() -> String {
    tr!("A voice call is going on, so nothing is read aloud now").to_string()
}

impl Drop for Going {
    fn drop(&mut self) {
        floor::let_go(self.ticket);
    }
}

/// The answer that was chosen and where in it the reading begins.
pub(super) struct Chosen {
    pub item: usize,
    pub passage: Passage,
    pub unit: usize,
    pub length: usize,
    pub prefix: String,
}

/// The answer whose paragraph was chosen, and the paragraph, for a selection that was let go in the item `release` and holds `selected`. The words of a selection begin in the answer where it
/// was let go or in one before it, so those answers are asked in turn, the nearest first, which of them holds the words that the selection begins with (`Passage::locate`). Where none does
/// (the words as they are drawn are not the words as they were written) the answer it was let go in is read from where `estimate` says, how far down it the pointer was (none: from its start).
pub(super) fn chosen(items: &[Item], release: usize, selected: &str, estimate: Option<f32>) -> Option<Chosen> {
    let made = |item: usize, passage: Passage, unit: usize| {
        let Item::Said(reply) = &items[item] else { return None };
        Some(Chosen { item, passage, unit, length: reply.len(), prefix: head(reply).to_string() })
    };
    for item in (release.saturating_sub(LOOK_BACK)..=release.min(items.len().saturating_sub(1))).rev() {
        let Some(Item::Said(reply)) = items.get(item) else { continue };
        let passage = Passage::of(reply, "");
        if let Some(unit) = passage.locate(selected, if item == release { estimate } else { None }) {
            return made(item, passage, unit);
        }
    }
    let Some(Item::Said(reply)) = items.get(release) else { return None };
    let passage = Passage::of(reply, "");
    let unit = estimate.and_then(|fraction| passage.unit_at(fraction)).unwrap_or(0);
    made(release, passage, unit)
}

/// The first bytes of an answer, cut at a letter.
fn head(reply: &str) -> &str {
    let mut end = reply.len().min(PREFIX);
    while !reply.is_char_boundary(end) {
        end -= 1;
    }
    &reply[..end]
}

/// Whether the item that a reading was begun from is still that answer: the same beginning, and no shorter (an answer that is still written is longer by now, which is no change).
fn is_the_answer(items: &[Item], item: usize, length: usize, prefix: &str) -> bool {
    matches!(items.get(item), Some(Item::Said(reply)) if reply.len() >= length && reply.starts_with(prefix))
}

/// What a reading that did not begin, or ended with something that the person should know of, says; nothing for one that was read to its end or that the person ended.
fn end_words(end: &End) -> Option<String> {
    match end {
        End::Done { skipped } if skipped.is_empty() => None,
        End::Done { skipped } => Some(tr_f!("Some of it was not read: no voice for {language} is installed", language = skipped.join(", "))),
        End::Failed(why) => Some(why_words(why)),
        End::Stopped | End::Taken | End::Closed => None,
    }
}

/// Why nothing could be read, in words that say what is true: what was left out of the answer, or what the computer's voice lacks.
fn why_words(why: &Why) -> String {
    match why {
        Why::NothingToRead(left) => nothing_words(*left),
        Why::Voice(NoVoice::Language(language)) => tr_f!("No voice for {language} is installed", language = language),
        Why::Voice(NoVoice::Unavailable) => tr!("This computer has no voice to read with").to_string(),
        Why::Voice(NoVoice::Failed(why)) if why.trim().is_empty() => tr!("The voice could not start").to_string(),
        Why::Voice(NoVoice::Failed(why)) => tr_f!("The voice failed: {why}", why = why),
    }
}

/// The word for an answer that has nothing to read from the chosen paragraph on: it is only code, tables or the output of programs, which are not read, or there is no text at all.
fn nothing_words(left: LeftOut) -> String {
    if left.any() {
        tr!("Nothing to read from here: code, tables and logs are not read aloud").to_string()
    } else {
        tr!("There is nothing to read from here").to_string()
    }
}

/// What a button of the bar does with the Thread.
type Act = fn(&mut ChatView, &mut Context<ChatView>);

fn toggle(this: &mut ChatView, cx: &mut Context<ChatView>) {
    this.read_aloud_pause_or_continue(cx);
}

fn halt(this: &mut ChatView, cx: &mut Context<ChatView>) {
    this.read_aloud_stop(cx);
}

impl ChatView {
    /// What `Read from here` does: the answer that the selection was let go in (or began in) is read aloud from the paragraph that holds its first words, to its end. `selected` is the words that
    /// the bar holds.
    pub(super) fn read_from_selection(&mut self, selected: &str, cx: &mut Context<Self>) {
        // A refused selection during a call must not discard the saved place.
        if let Some(ReadAloud { mode: Mode::On(going), .. }) = &self.read_aloud
            && going.blocked()
        {
            return;
        }
        let Some((release, at)) = self.picked.as_ref().and_then(|picked| picked.row.map(|(ix, _)| (ix, picked.at))) else {
            return;
        };
        let estimate = self.spans.borrow().fraction_of(release, f32::from(at.y));
        let found = {
            let terminal = self.terminal.read(cx);
            let Some(log) = terminal.chat() else { return };
            chosen(&log.items, release, selected, estimate).map(|chosen| (chosen, crate::voice::call::generation_of(terminal.restarts(), log.session.as_deref())))
        };
        match found {
            Some((chosen, generation)) => self.begin_reading(chosen, generation, cx),
            None => self.note_reading(nothing_words(LeftOut::default()), cx),
        }
    }

    /// Begins the reading of `chosen`, in place of the one that this Thread had. A voice that another reading has is taken from it; a conversation that is on keeps the voice, and then nothing is read.
    fn begin_reading(&mut self, chosen: Chosen, generation: u64, cx: &mut Context<Self>) {
        self.read_aloud = None;
        let reading = match Reading::new(&chosen.passage, chosen.unit) {
            Ok(reading) => reading,
            Err(why) => return self.note_reading(why_words(&why), cx),
        };
        let ticket = match floor::with(|floor| floor.claim()) {
            Ok(ticket) => ticket,
            Err(Refused::Call) => return self.note_reading(call_notice(), cx),
        };
        let mut going = Going { reading, ticket, item: chosen.item, length: chosen.length, prefix: chosen.prefix, generation };
        floor::with(|floor| {
            if let Some(voice) = floor.voice(ticket) {
                going.reading.begin(voice);
            }
        });
        if let Stage::Over(end) = going.reading.stage().clone() {
            drop(going);
            return match end_words(&end) {
                Some(words) => self.note_reading(words, cx),
                None => cx.notify(),
            };
        }
        self.read_aloud = Some(ReadAloud { mode: Mode::On(going), beat: None });
        self.read_aloud_beat(cx);
        cx.notify();
    }

    /// Puts a word over the list for `NOTE_FOR`: what became of a reading that could not begin.
    fn note_reading(&mut self, words: String, cx: &mut Context<Self>) {
        self.read_aloud = Some(ReadAloud { mode: Mode::Note { words, since: widgets::now() }, beat: None });
        self.read_aloud_beat(cx);
        cx.notify();
    }

    /// The beat: it asks the voice how the reading goes (`read_aloud_tick`) until the reading, or the word that took its place, is gone. It is held by the reading, so it is cancelled with it.
    fn read_aloud_beat(&mut self, cx: &mut Context<Self>) {
        let Some(read) = self.read_aloud.as_mut() else { return };
        read.beat = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(BEAT).await;
                if !this.update(cx, |this, cx| this.read_aloud_tick(cx)).unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// Whether the Thread is still the one that the reading was begun in, and the answer is the one it reads.
    fn read_aloud_source_stands(&self, going: &Going, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        let Some(log) = terminal.chat() else { return false };
        crate::voice::call::generation_of(terminal.restarts(), log.session.as_deref()) == going.generation && is_the_answer(&log.items, going.item, going.length, &going.prefix)
    }

    /// One beat. A reading whose source is gone, or whose voice another has, is ended; otherwise the voice is asked what it did and the next sentence follows the one that ended. A word that
    /// has been said for long enough goes. Whether another beat is wanted.
    fn read_aloud_tick(&mut self, cx: &mut Context<Self>) -> bool {
        let stands = match self.read_aloud.as_ref().map(|read| &read.mode) {
            None => return false,
            Some(Mode::Note { since, .. }) => {
                if widgets::now().saturating_duration_since(*since) >= NOTE_FOR {
                    self.read_aloud = None;
                    cx.notify();
                    return false;
                }
                return true;
            }
            Some(Mode::On(going)) => self.read_aloud_source_stands(going, cx),
        };
        let Some(ReadAloud { mode: Mode::On(going), .. }) = self.read_aloud.as_mut() else { return false };
        let changed = floor::with(|floor| floor.update_reading(going.ticket, &mut going.reading, stands, false));
        if changed {
            cx.notify();
        }
        self.read_aloud_after(cx)
    }

    /// A reading that is over is replaced by what it has to say, or taken away. Whether the beat is still wanted.
    fn read_aloud_after(&mut self, cx: &mut Context<Self>) -> bool {
        let over = match self.read_aloud.as_ref().map(|read| &read.mode) {
            Some(Mode::On(going)) => match going.reading.stage() {
                Stage::Over(end) => Some(end.clone()),
                _ => None,
            },
            _ => None,
        };
        let Some(end) = over else { return self.read_aloud.is_some() };
        match end_words(&end) {
            Some(words) => {
                if let Some(read) = self.read_aloud.as_mut() {
                    read.mode = Mode::Note { words, since: widgets::now() };
                }
            }
            None => self.read_aloud = None,
        }
        cx.notify();
        self.read_aloud.is_some()
    }

    /// Pause, while it reads; Continue, while it is paused. A pause keeps the place, and a continue goes on from the sentence that was cut, not from the top of the answer.
    pub(super) fn read_aloud_pause_or_continue(&mut self, cx: &mut Context<Self>) {
        let Some(ReadAloud { mode: Mode::On(going), .. }) = self.read_aloud.as_ref() else { return };
        // A session can change between the last beat and Continue.
        let stands = self.read_aloud_source_stands(going, cx);
        if stands && going.reading.stage() == &Stage::Paused && self.reveal.is_behind() {
            return;
        }
        let Some(ReadAloud { mode: Mode::On(going), .. }) = self.read_aloud.as_mut() else { return };
        floor::with(|floor| floor.update_reading(going.ticket, &mut going.reading, stands, true));
        self.read_aloud_after(cx);
        cx.notify();
    }

    /// The Thread went behind the tab in front (`set_in_front`): a reading that is saying something is paused where it is, for the bar to stop it by is not drawn now, and the person
    /// finds it paused, with its Continue, when they come back. A reading that is paused already, or has only a word to show, is left as it is.
    pub(super) fn read_aloud_hold(&mut self, cx: &mut Context<Self>) {
        let Some(ReadAloud { mode: Mode::On(going), .. }) = self.read_aloud.as_ref() else { return };
        if going.reading.stage() == &Stage::Reading {
            self.read_aloud_pause_or_continue(cx);
        }
    }

    /// Stop: what is being said is silenced at once and the bar goes. It also takes away a word that a reading left, which is what its button says then.
    pub(super) fn read_aloud_stop(&mut self, cx: &mut Context<Self>) {
        if let Some(ReadAloud { mode: Mode::On(going), .. }) = self.read_aloud.as_mut() {
            floor::with(|floor| match floor.voice(going.ticket) {
                Some(voice) => going.reading.stop(voice),
                None => going.reading.end(End::Stopped, &mut Mute),
            });
        }
        self.read_aloud = None;
        cx.notify();
    }

    /// Whether a reading is on or paused in this Thread (not one whose word is up).
    #[cfg(test)]
    pub(crate) fn is_reading_aloud(&self) -> bool {
        matches!(self.read_aloud, Some(ReadAloud { mode: Mode::On(_), .. }))
    }

    /// The word that stands over the list about a reading that did not begin or ended with something left out, if one does.
    #[cfg(test)]
    pub(crate) fn read_aloud_words(&self) -> Option<String> {
        match &self.read_aloud {
            Some(ReadAloud { mode: Mode::On(going), .. }) if going.blocked() => Some(call_notice()),
            Some(ReadAloud { mode: Mode::Note { words, .. }, .. }) => Some(words.clone()),
            _ => None,
        }
    }

    /// The small bar over the end of the list while a reading is on: what it is doing, and its Pause (Continue, while paused) and Stop. It is the bar of a selection's family (`bar_frame`) at the
    /// foot of the list, at the right where lines of words seldom run to, and it is there only for as long as the reading; it is no control of the composer and no row of the Thread. A word about a
    /// reading that could not begin stands in its place with a Close. Where the list has not been drawn yet there is no corner to stand against, and the next frame draws it. `lift` is how far the strip
    /// on the field's top edge reaches up into the list in this frame (none: 0): the bar stands over it, as the way back to the latest does, and never over a pill.
    pub(super) fn read_aloud_bar(&mut self, lift: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(read) = self.read_aloud.as_ref() else {
            forget_named("chat-reading");
            return None;
        };
        let Some((right, bottom)) = self.spans.borrow().corner() else {
            forget_named("chat-reading");
            return None;
        };
        let theme = self.theme;
        let view = cx.entity().downgrade();
        // A word about a reading that did not begin is a fact (the information mark); a reading that is on is the speaker.
        let picture = if matches!(read.mode, Mode::Note { .. }) { assets::INFORMATION_CIRCLE } else { assets::VOLUME_HIGH };
        let (state, words, acts): (&'static str, String, Vec<(&'static str, String, Act)>) = match &read.mode {
            Mode::On(going) if going.blocked() => (
                "chat-reading-paused",
                call_notice(),
                vec![("chat-reading-stop", tr!("Stop").to_string(), halt as Act)],
            ),
            Mode::On(going) if going.reading.stage() == &Stage::Paused => (
                "chat-reading-paused",
                tr!("Paused").to_string(),
                vec![("chat-reading-continue", tr!("Continue").to_string(), toggle as Act), ("chat-reading-stop", tr!("Stop").to_string(), halt as Act)],
            ),
            Mode::On(_) => (
                "chat-reading-on",
                tr!("Reading aloud").to_string(),
                vec![("chat-reading-pause", tr!("Pause").to_string(), toggle as Act), ("chat-reading-stop", tr!("Stop").to_string(), halt as Act)],
            ),
            Mode::Note { words, .. } => ("chat-reading-note", words.clone(), vec![("chat-reading-close", tr!("Close").to_string(), halt as Act)]),
        };
        let button = |id: &'static str, label: String, act: Act| {
            let view = view.clone();
            let stop = self.stop_handle(id, cx);
            named(
                crate::controls::key_stop(
                    div()
                        .id(id)
                        .h(px(selection::ACTION_H))
                        .px(px(selection::ACTION_PAD))
                        .flex()
                        .flex_none()
                        .items_center()
                        .shaped(Form::Chip)
                        .text_size(px(THREAD_ROW))
                        .text_color(theme.text)
                        .cursor_pointer()
                        .lit_shaped(&theme, Lit::Menu)
                        .on_click(move |_: &ClickEvent, _, cx| {
                            view.update(cx, |this, cx| act(this, cx)).ok();
                        })
                        .child(label),
                    &stop,
                    id,
                    &theme,
                ),
                move || id.to_string(),
            )
        };
        let hairline = || div().flex_none().w(px(1.0)).h(px(selection::HAIR_H)).mx(px(selection::HAIR_GAP)).bg(design::line(&theme, Tone::Floating));
        let mut drawn: Vec<AnyElement> = vec![named(
            div()
                .min_h(px(selection::ACTION_H))
                .py(px(S1 / 2.0))
                .px(px(selection::ACTION_PAD))
                .flex()
                .flex_initial()
                .min_w_0()
                .items_center()
                .gap(px(S1))
                .text_size(px(THREAD_ROW))
                .text_color(theme.text_dim)
                .child(glyph(picture, crate::controls::ICON_SMALL, theme.text_faint))
                .child(words),
            move || state.to_string(),
        )
        .into_any_element()];
        for (id, label, act) in acts {
            drawn.push(hairline().into_any_element());
            drawn.push(button(id, label, act).into_any_element());
        }
        let card = bar_frame(&theme)
            .max_w(px(READ_MOST))
            // Nothing under the bar takes a press that was meant for it.
            .occlude()
            .children(drawn);
        Some(
            deferred(
                anchored()
                    .position(point(crate::scale::raw(right - crate::scale::lens(S2 + SCROLLBAR)), crate::scale::raw(bottom - crate::scale::lens(S2 + lift))))
                    .anchor(Anchor::BottomRight)
                    .snap_to_window_with_margin(px(S2))
                    .child(named(card, || "chat-reading".to_string())),
            )
            .with_priority(crate::layers::Layer::Menu.level())
            .into_any_element(),
        )
    }
}

/// The widest the bar of a reading is, in points: a word about a reading that could not begin is cut here, and never makes the bar the width of the pane.
const READ_MOST: f32 = 420.0;

/// How far from the right edge of the list the bar stands besides `S2`: what the scrollbar takes.
const SCROLLBAR: f32 = 10.0;

#[cfg(test)]
mod tests;
