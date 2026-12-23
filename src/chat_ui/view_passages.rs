//! The passages of an earlier Thread, chosen inside the `@` list: the arrow to the right on the row of a Thread opens what was said in it (`thread_refs::passages`),
//! the arrows walk among it, the arrow to the right marks a passage and Return adds what is marked, and the arrow to the left (or Escape) goes back to the Threads. What is added is one chip for
//! each passage, with its words and nothing else of the Thread (`thread_refs::quote`); the quick excerpt that a plain Return on the Thread's row makes is as it always was.
//!
//! Nothing here reads a file on the window's thread: the Thread is read away from the keys, what is typed while it is read narrows the list when it comes, and an answer
//! that is not of the Thread that was asked for last is let go (`Passaging::generation`).

use super::*;
use chat_offer::{PassageNote, PassagePlace, PassageRow, Quoting};
use std::collections::BTreeSet;
use thread_refs::passages::{self, Passage, Source};
use thread_refs::quote::{self, Chosen};

/// How many passages the list names at most: the newest of what goes with what was typed, so that a Thread of ten thousand paragraphs is still a list of eight rows in sight.
const ROWS_MOST: usize = 400;
/// How much of a passage the tip of its row says.
const TIP_MOST: usize = 800;
/// How much of a passage the row begins with, in letters; the row cuts it again to its width.
const LINE_MOST: usize = 160;

/// How the passages of the Thread stand.
pub(super) enum Reading {
    /// They are being read, away from the keys.
    Waiting,
    Ready(Arc<Source>),
    /// They are not to be had, and why, in words for the person.
    Failed(String),
}

/// The passages of one earlier Thread that are being chosen from, inside the `@` list.
pub(super) struct Passaging {
    pub(super) thread: thread_refs::Thread,
    /// What was typed after the `@` when the Thread was entered: what is typed after it narrows the passages, and a word that no longer begins with it is no longer this list.
    base: String,
    pub(super) reading: Reading,
    /// Which reading this is: the answer of an earlier one is let go.
    generation: u64,
    /// The passages that are marked, by their place among the Thread's passages (which is their order in it).
    marked: BTreeSet<usize>,
}

/// The record of where a chip's words came from, which is kept beside its file: a quote of an earlier Thread has one (`quote`), and so do words that were selected in a Terminal (`crate::excerpt`).
pub(super) enum Kept {
    Quote(quote::Record),
    Excerpt(crate::excerpt::Record),
}

/// What goes along with the file of a quote: the name that makes it its own, the record of where it came from, and what the chip says when it is rested on.
pub(super) struct Beside {
    pub(super) stem: String,
    pub(super) record: Kept,
    pub(super) tip: String,
}

impl Beside {
    /// The record is written beside the file at `path`, whole or not at all.
    pub(super) fn keep(&self, path: &Path) -> std::io::Result<()> {
        match &self.record {
            Kept::Quote(record) => quote::keep_record(path, record),
            Kept::Excerpt(record) => crate::excerpt::keep_record(path, record),
        }
    }
}

/// Whether `text` has `needle` in it, as a find does where it does not tell capitals apart; `needle` is in small letters.
fn says(text: &str, needle: &str) -> bool {
    if needle.is_ascii() {
        let needle = needle.as_bytes();
        text.as_bytes().windows(needle.len()).any(|window| window.eq_ignore_ascii_case(needle))
    } else {
        text.to_lowercase().contains(needle)
    }
}

impl ChatView {
    /// Whether the word that is written is still the one that opened the passages: it begins with what it began with, and the list is of the Thread that is in hand.
    pub(super) fn passaging_holds(&self, word: &chat_offer::Word) -> bool {
        self.passaging.as_ref().is_some_and(|passaging| word.typed.starts_with(&passaging.base))
    }

    /// The arrow to the right while the list is open: on the row of a Thread it opens the Thread's passages in the list; among the passages it marks the passage that is chosen.
    /// Says whether it did something, for the key goes on to move the caret where it did not.
    pub(super) fn offer_into(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(offering) = self.offering.as_ref() else { return false };
        if self.passaging.is_some() {
            return match offering.rows.get(offering.at).cloned() {
                Some(Offer::Passage(row)) => {
                    self.passage_mark(row.at, cx);
                    true
                }
                // The head and the row that adds are the list's: the key does nothing there, and does not move the caret under it.
                Some(Offer::Quoting(_) | Offer::QuoteAdd(_) | Offer::PassageNote(_)) => true,
                _ => false,
            };
        }
        let Some(Offer::Thread(earlier)) = offering.rows.get(offering.at).cloned() else { return false };
        let typed = offering.word.typed.clone();
        self.enter_passages(&earlier, typed, cx)
    }

    /// The arrow to the left while the passages are listed: back to the Threads. Says whether it did.
    pub(super) fn offer_out(&mut self, cx: &mut Context<Self>) -> bool {
        if self.passaging.is_none() {
            return false;
        }
        self.passages_back(cx);
        true
    }

    /// The passages of the Thread that a row stands for are listed in place of the Threads, and read away from the keys. A Thread that cannot be read says why in the list.
    pub(super) fn enter_passages(&mut self, earlier: &chat_offer::Earlier, typed: String, cx: &mut Context<Self>) -> bool {
        let Some(root) = self.agent_root(cx).filter(|_| self.local) else { return false };
        let found = self.mentions.threads.as_ref().and_then(|(_, list)| list.iter().find(|thread| thread.product == earlier.product && thread.id == earlier.id).cloned());
        let Some(thread) = found else { return false };
        self.passage_reads += 1;
        let generation = self.passage_reads;
        let reading = match passages::unreadable(&thread, &root) {
            Some(why) => Reading::Failed(why),
            None => Reading::Waiting,
        };
        let waiting = matches!(reading, Reading::Waiting);
        self.passaging = Some(Passaging { thread: thread.clone(), base: typed, reading, generation, marked: BTreeSet::new() });
        if waiting {
            cx.spawn(async move |this, cx| {
                let read = cx.background_executor().spawn(async move { passages::read(&thread, &root) }).await;
                this.update(cx, |this, cx| this.passages_read(generation, read, cx)).ok();
            })
            .detach();
        }
        self.offer(cx);
        true
    }

    /// The answer of a reading: taken where it is for the Thread that is in hand, and let go where the person went on to another (or back) while it was read.
    fn passages_read(&mut self, generation: u64, read: Result<Source, String>, cx: &mut Context<Self>) {
        let Some(passaging) = self.passaging.as_mut().filter(|passaging| passaging.generation == generation) else { return };
        passaging.reading = match read {
            Ok(source) => Reading::Ready(Arc::new(source)),
            Err(why) => Reading::Failed(why),
        };
        self.offer(cx);
    }

    /// Back to the list of the Threads, with the words as they are: nothing that was marked is kept.
    pub(super) fn passages_back(&mut self, cx: &mut Context<Self>) {
        self.passaging = None;
        self.passage_reads += 1;
        self.offer(cx);
    }

    /// The rows of the passages for the word that is typed: the head, the row that adds what is marked, and the newest passages that go with what was typed after the word that opened them.
    pub(super) fn passage_rows(&self, typed: &str) -> Vec<Offer> {
        let Some(passaging) = self.passaging.as_ref() else { return Vec::new() };
        let mut rows = vec![Offer::Quoting(Quoting { name: passaging.thread.name.clone(), marked: passaging.marked.len() })];
        let note = |title: String, why: String| Offer::PassageNote(PassageNote { title, why });
        let source = match &passaging.reading {
            Reading::Waiting => {
                rows.push(note(tr!("Reading\u{2026}").to_string(), tr!("The passages of this Thread are being read").to_string()));
                return rows;
            }
            Reading::Failed(why) => {
                rows.push(note(tr!("Nothing to quote").to_string(), why.clone()));
                return rows;
            }
            Reading::Ready(source) => source,
        };
        if !passaging.marked.is_empty() {
            rows.push(Offer::QuoteAdd(passaging.marked.len()));
        }
        if source.cut {
            rows.push(note(tr!("Only the beginning is listed").to_string(), tr!("This Thread says more than can be listed here").to_string()));
        }
        let needle = typed.strip_prefix(passaging.base.as_str()).unwrap_or_default().trim().to_lowercase();
        // A word that was typed asks for the paragraphs that say it: the whole of a message says the same words again, and is not listed for it.
        let wanted = |passage: &Passage| needle.is_empty() || (passage.part.is_some() && says(&passage.text, &needle));
        let mut listed: Vec<usize> = Vec::new();
        let mut left_out = false;
        for at in (0..source.passages.len()).rev() {
            if wanted(&source.passages[at]) {
                if listed.len() == ROWS_MOST {
                    left_out = true;
                    break;
                }
                listed.push(at);
            }
        }
        listed.reverse();
        if left_out {
            rows.push(note(tr!("Earlier passages are not listed").to_string(), tr!("Type words of the passage to narrow the list").to_string()));
        } else if listed.is_empty() {
            rows.push(note(tr!("No passage says that").to_string(), tr!("Delete some of the words to see more").to_string()));
        }
        rows.extend(listed.into_iter().map(|at| Offer::Passage(passage_row(at, &source.passages[at], passaging.marked.contains(&at)))));
        rows
    }

    /// Which row is chosen when the list of passages was made again: the same passage if it is still listed, the head and the row that adds if one of those was, else the newest passage.
    /// The head was the choice of a list that had no passage yet (it only says that it reads), and that is no choice: once passages are listed the newest rests.
    pub(super) fn passage_pick(&self, was: Option<&Offering>, rows: &[Offer]) -> usize {
        let same = was.and_then(|was| match was.rows.get(was.at)? {
            Offer::Passage(row) => rows.iter().position(|now| matches!(now, Offer::Passage(next) if next.at == row.at)),
            Offer::Quoting(_) if was.rows.iter().any(|row| matches!(row, Offer::Passage(_))) => Some(0),
            Offer::QuoteAdd(_) => rows.iter().position(|now| matches!(now, Offer::QuoteAdd(_))),
            _ => None,
        });
        same.unwrap_or_else(|| rows.iter().rposition(|row| matches!(row, Offer::Passage(_))).unwrap_or(0))
    }

    /// A passage is marked, or its mark taken off. A whole message and the paragraphs of it say the same words, so marking one takes the other off: a quote never says a paragraph twice.
    fn passage_mark(&mut self, at: usize, cx: &mut Context<Self>) {
        let room = MOST_FILES.saturating_sub(self.plain_files() + self.mentions.reading.len());
        let Some(passaging) = self.passaging.as_mut() else { return };
        let Reading::Ready(source) = &passaging.reading else { return };
        let Some(passage) = source.passages.get(at) else { return };
        let source = source.clone();
        if passaging.marked.remove(&at) {
            self.offer(cx);
            return;
        }
        if passage.too_long {
            let said = tr_f!("{lead}: that passage is too long to quote whole: mark the parts of it", lead = context::Kind::Quote.lead());
            self.terminal.update(cx, |terminal, cx| terminal.note(&said, cx));
            return;
        }
        // Only a whole message overlaps its paragraphs. Two separate paragraphs can both be quoted.
        passaging.marked.retain(|other| {
            source.passages.get(*other).is_none_or(|other| other.message != passage.message || (other.part.is_some() && passage.part.is_some()))
        });
        if passaging.marked.len() >= room {
            let said = format!("{}: {}", context::Kind::Quote.lead(), tr_f!("a message can carry up to {most} files", most = MOST_FILES));
            self.terminal.update(cx, |terminal, cx| terminal.note(&said, cx));
            return;
        }
        passaging.marked.insert(at);
        self.offer(cx);
    }

    /// Return, Tab or a press on a row of the passages. A press on a passage marks it; Return on one adds what is marked, or that passage alone where nothing is. The head goes back to the Threads,
    /// and the row that adds, adds. Says whether the key was for the passages (it is not once they are left).
    pub(super) fn passage_accept(&mut self, at: Option<usize>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.passaging.is_none() {
            return false;
        }
        let Some(offering) = self.offering.as_ref() else { return true };
        let Some(row) = offering.rows.get(at.unwrap_or(offering.at)).cloned() else { return true };
        match row {
            Offer::Quoting(_) => self.passages_back(cx),
            Offer::QuoteAdd(_) => self.passages_add(None, window, cx),
            Offer::Passage(row) if at.is_some() => self.passage_mark(row.at, cx),
            Offer::Passage(row) => self.passages_add(Some(row.at), window, cx),
            Offer::PassageNote(_) => {}
            _ => return false,
        }
        true
    }

    /// What is marked goes along with the message, one chip for each in the order the Thread said them; the passage `only` where nothing is marked. The word that opened the list leaves the field,
    /// as the word of any mention does, and what is typed stays.
    fn passages_add(&mut self, only: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(passaging) = self.passaging.as_ref() else { return };
        let Reading::Ready(source) = &passaging.reading else { return };
        let picks: Vec<usize> = if passaging.marked.is_empty() { only.into_iter().collect() } else { passaging.marked.iter().copied().collect() };
        let chosen: Vec<Chosen> = picks.iter().filter_map(|at| source.passages.get(*at)).map(|passage| Chosen::new(&passaging.thread, passage)).collect();
        if chosen.iter().any(|chosen| chosen.passage.too_long) {
            let said = tr_f!("{lead}: that passage is too long to quote whole: mark the parts of it", lead = context::Kind::Quote.lead());
            self.terminal.update(cx, |terminal, cx| terminal.note(&said, cx));
            return;
        }
        let word = self.offering.as_ref().map(|offering| offering.word.clone());
        self.passaging = None;
        self.passage_reads += 1;
        self.offering = None;
        if let Some(word) = word {
            let text = self.composer.read(cx).value().to_string();
            // The editor counts in UTF-16 units.
            let units = |upto: usize| text.get(..upto).map_or(0, |head| head.encode_utf16().count());
            let range = units(word.range.start)..units(word.range.end);
            self.composer.update(cx, |composer, cx| composer.replace_text_in_range(Some(range), "", window, cx));
        }
        window.focus(&self.focus, cx);
        for chosen in &chosen {
            if !self.keep_quote(chosen, cx) {
                break;
            }
        }
        cx.notify();
    }

    /// One passage is kept as a file for the message, with the record of where it came from beside it, under a chip of its own. True where it is among the files of the message afterwards.
    fn keep_quote(&mut self, chosen: &Chosen, cx: &mut Context<Self>) -> bool {
        let record = chosen.record();
        let beside = Beside { stem: chosen.stem(), tip: quote::tip_of(&record, &chosen.passage.text), record: Kept::Quote(record) };
        let snapshot = context::Snapshot { kind: context::Kind::Quote, label: chosen.label(), text: chosen.payload() };
        self.keep_context_as(snapshot, Some(beside), cx)
    }

    /// A press on the chip of a quote that was sent: the window is asked to show the passage where it was said. A quote whose record is gone has nowhere to go, and says that.
    pub(super) fn open_quote_source(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(record) = quote::record_of(path) else {
            let said = tr!("This quote has no record of where it came from, so there is nowhere to go").to_string();
            self.terminal.update(cx, |terminal, cx| terminal.note(&said, cx));
            return;
        };
        cx.emit(ChatEvent::QuoteSource { agent: record.agent, session: record.session, name: record.name, anchor: Box::new(record.anchor) });
    }
}

/// The row of a passage.
fn passage_row(at: usize, passage: &Passage, marked: bool) -> PassageRow {
    let place = match (passage.part, passage.parts) {
        (None, _) => PassagePlace::Whole,
        (Some(_), 1) => PassagePlace::Only,
        (Some(part), parts) => PassagePlace::Part(part + 1, parts),
    };
    let head = crate::graphemes::head(&passage.text, TIP_MOST);
    let tip = if head.len() < passage.text.len() { format!("{head}\u{2026}") } else { head.to_string() };
    PassageRow { at, by_person: passage.voice == passages::Voice::Person, line: passage.line(LINE_MOST), place, marked, too_long: passage.too_long, hidden: passage.hidden, tip }
}

/// The card of a quote that was sent, in the message that carries it (`rows.rs`): the card that `file_card` makes of it, with a last line in its tip that says what a press does and which key comes
/// back. None for any other file, and for a quote that has no record beside it, which `file_card` shows as it always did.
pub(super) fn sent_card(path: &str, id: (&'static str, usize), theme: Theme) -> Option<Attachment> {
    if context::kind_of_file(path, &context_dir()) != Some(context::Kind::Quote) {
        return None;
    }
    let words = quote::sent_words(path)?;
    let way = match crate::keymap::live::hint("go-back") {
        Some(chord) => tr_f!("Press to show where it was said \u{b7} {chord} comes back", chord = chord),
        None => tr!("Press to show where it was said").to_string(),
    };
    let pill = context::Pill { kind: context::Kind::Quote, label: words.label, tip: Some(format!("{}\n\n{way}", words.tip)) };
    Some(super::cards::context_card(&pill, path, None, None, id, theme))
}

/// The chip of a quote that was sent, in the message that carries it (`rows.rs`): pressed, or taken by Tab and pressed by Return, it shows the Thread that the passage was quoted from, at the
/// passage. Any other chip is returned as it was.
pub(super) fn quote_door(chip: gpui_kit::Stateful<Div>, path: &str, id: usize, view: &WeakEntity<ChatView>, cx: &App, theme: Theme) -> gpui_kit::Stateful<Div> {
    if context::kind_of_file(path, &context_dir()) != Some(context::Kind::Quote) {
        return chip;
    }
    let name = format!("user-quote-{id}");
    let (on, path) = (view.clone(), path.to_string());
    let chip = chip.cursor_pointer().on_click(move |_: &ClickEvent, _, cx| {
        on.update(cx, |this, cx| this.open_quote_source(&path, cx)).ok();
    });
    match view.read_with(cx, |this, cx| this.stop_handle(&name, cx)).ok() {
        Some(stop) => crate::controls::key_stop(chip, &stop, name, &theme),
        None => chip,
    }
}
