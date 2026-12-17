//! The corrected words (`[[voice_term]]`) in a Thread: put in when the words of a talk are written into the field, and the offer to keep a correction that the person made to them by hand.
//!
//! The words are changed here, where it is known what they are written into and where (`dictation_seat.rs`), and not where they are heard: the entries of the project that the Thread is in come
//! first, then the ones for all projects, words that go into a Terminal, a line that begins with a mark of a command or code are left as they are, and what the words MEAN, a word that sends,
//! was decided before on the words as they were heard, so no entry can add it, take it away or move it (`dictation::terms`).
//!
//! The range that the words were written into is followed while the person writes on (`dictation::Span`). When what stands in it is other than what was typed, and has stood so for a moment,
//! the difference is read as a correction if it is one (`terms::learn::found`: whole words put in place of whole words, that an entry would find again) and offered over the field in the family's one
//! card. Nothing is saved by itself: `This project` and `All projects` each ask the window for one entry (`ChatEvent::KeepTerm`, which asks the entries again before it writes, so that an offer that no
//! longer says what is kept is not saved), and `Dismiss` lets the offer go. The offer is for THESE words, as they stand: it goes with any change to them, with a talk that writes new words, with a
//! draft that is sent or emptied or in which the words cannot be told from what was written round them, and a press on it asks again whether the words are still what it was made for. One offer is
//! made for a talk's words, and what was answered or let go of is not offered again.

use super::dictation_seat::Dictated;
use super::foot_card::{FootCard, Sign, Way};
use super::*;
use crate::dictation::Span;
use crate::dictation::terms::learn::{self, Offer, Scope, Standing};
use crate::dictation::terms::{self, Corrected, Corrections};
use std::ops::Range;
use std::time::Duration;

/// How long the words stand as they are before a difference in them is read as a correction: what a person types, a letter at a time, is not offered half way.
const SETTLE: Duration = Duration::from_millis(1200);

/// The words that the last talk wrote into the field, kept true while the person writes on.
pub(super) struct Insertion {
    /// The words as they were heard (a send word taken off): what an entry finds its words in.
    phrase: String,
    /// What was typed for them.
    typed: Corrected,
    /// Where they stand in the draft now, and what stands there.
    span: Span,
    /// What the corrected words said when they were written, and where the Thread is.
    corrections: Corrections,
    /// How many times what stands in the range has changed: an offer is for one of them.
    changes: u64,
    /// What stood in the range at the last change.
    seen: String,
}

/// An offer that stands over the field.
pub(super) struct Offered {
    /// The words that stand in the range, which it was made for: a press asks again.
    now: String,
    /// The offer for the project the Thread is in, and the one for every project; none where there is nothing to offer in that place.
    project: Option<Offer>,
    everywhere: Option<Offer>,
}

impl ChatView {
    /// The words of a talk with the entries put in, for the place that they are written at: what is written, and what was put in. The words that were heard stay what they were in `said.literal`.
    pub(super) fn dictation_corrected(draft: &str, range: &Range<usize>, said: &Dictated, corrections: &Corrections) -> (Dictated, Corrected) {
        let kind = terms::kind_at(draft, range.clone(), &said.words);
        let corrected = terms::apply(&corrections.terms, corrections.here(), kind, &said.words);
        (Dictated { words: corrected.text.clone(), ..said.clone() }, corrected)
    }

    /// The words of a message that starts a Thread (the new tab's page) with the entries put in: there is no draft to read, so what the words are is read from the words.
    pub(super) fn dictation_corrected_words(said: &Dictated, corrections: &Corrections) -> Dictated {
        let kind = terms::kind_at("", 0..0, &said.words);
        Dictated { words: terms::apply(&corrections.terms, corrections.here(), kind, &said.words).text, ..said.clone() }
    }

    /// The words were written at `at` of the field: where they stand is followed from here on, and the offer that stood for words before them goes.
    pub(super) fn dictation_inserted(&mut self, at: usize, phrase: &str, typed: Corrected, corrections: &Corrections, cx: &mut Context<Self>) {
        self.drop_term_offer(cx);
        let draft = self.composer.read(cx).value();
        let span = Span::begin(&draft, at..at + typed.text.len());
        let there = !typed.text.is_empty() && span.words() == Some(typed.text.as_str());
        self.dictation_insertion = there.then(|| Insertion { phrase: phrase.to_string(), seen: typed.text.clone(), typed, span, corrections: corrections.clone(), changes: 0 });
    }

    /// The words that were written are not the draft's any more (the message was sent, or another talk will write new ones): they are let go of, and so is their offer.
    pub(super) fn dictation_insertion_goes(&mut self, cx: &mut Context<Self>) {
        self.dictation_insertion = None;
        self.drop_term_offer(cx);
    }

    /// The draft changed: the range that the last talk wrote into is carried over the change. When what stands in it changed, the offer that was made for what stood there goes, and what stands there
    /// now is read as a correction once it stands still.
    pub(super) fn dictation_terms_follow(&mut self, cx: &mut Context<Self>) {
        let Some(wrote) = self.dictation_insertion.as_mut() else { return };
        let draft = self.composer.read(cx).value();
        wrote.span.follow(&draft);
        let Some(now) = wrote.span.words().map(str::to_string) else {
            self.dictation_insertion_goes(cx);
            return;
        };
        if now == wrote.seen {
            return;
        }
        let waits = now != wrote.typed.text;
        wrote.seen = now;
        wrote.changes += 1;
        let changes = wrote.changes;
        self.drop_term_offer(cx);
        if !waits {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            this.update(cx, |this, cx| this.term_offer_settles(changes, cx)).ok();
        })
        .detach();
    }

    /// The words have stood as they are for a moment: a correction in them is offered, in the places where there is something to offer.
    fn term_offer_settles(&mut self, changes: u64, cx: &mut Context<Self>) {
        let Some(wrote) = self.dictation_insertion.as_ref().filter(|wrote| wrote.changes == changes) else { return };
        let Some(now) = wrote.span.words() else { return };
        let Some(one) = learn::found(&wrote.phrase, &wrote.typed, now, &wrote.corrections.send_words) else { return };
        let Corrections { terms, send_words, .. } = &wrote.corrections;
        let here = wrote.corrections.here();
        let project = learn::offer(&one, Scope::Project, terms, here, send_words);
        let everywhere = learn::offer(&one, Scope::AllProjects, terms, here, send_words);
        if project.is_none() && everywhere.is_none() {
            return;
        }
        self.term_offer = Some(Offered { now: now.to_string(), project, everywhere });
        cx.notify();
    }

    /// The offer goes, if there is one.
    fn drop_term_offer(&mut self, cx: &mut Context<Self>) {
        if self.term_offer.take().is_some() {
            cx.notify();
        }
    }

    /// `This project` or `All projects`: the entry is asked of the window, for the words as they stand. Words that were changed since the offer was made are no longer what it says, and nothing is asked.
    fn keep_term(&mut self, scope: Scope, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(offered), Some(wrote)) = (self.term_offer.take(), self.dictation_insertion.take()) else { return };
        self.focus.focus(window, cx);
        cx.notify();
        if wrote.span.words() != Some(offered.now.as_str()) {
            return;
        }
        let offer = match scope {
            Scope::Project => offered.project,
            Scope::AllProjects => offered.everywhere,
        };
        let Some(offer) = offer else { return };
        cx.emit(ChatEvent::KeepTerm { offer, machine: wrote.corrections.machine, project: wrote.corrections.project });
    }

    /// `Dismiss`: the offer is let go of, and the words are not offered again.
    fn let_term_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dictation_insertion_goes(cx);
        self.focus.focus(window, cx);
    }

    /// Whether an offer stands over the field, for the places that make room for the strips of dictation.
    pub(super) fn term_offer_stands(&self) -> bool {
        self.term_offer.is_some()
    }

    /// The card over the field while a correction is offered, or nothing: what would be typed, and for which words, and the ways to keep it for the project or for all of them.
    pub(super) fn term_offer_strip(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        // The names of one frame: a card that is gone leaves none of them.
        for name in ["chat-term-offer", "chat-term-offer-words", "chat-term-offer-note", "chat-term-offer-dismiss", "chat-term-offer-project", "chat-term-offer-all"] {
            crate::probe::forget_exact(name);
        }
        let offered = self.term_offer.as_ref()?;
        let main = offered.project.as_ref().or(offered.everywhere.as_ref())?;
        let (heard, text) = (main.correction.heard.as_str(), main.correction.text.as_str());
        let title = tr_f!("Always type “{text}” for “{heard}”?", text = text, heard = heard);
        let note = offered.everywhere.as_ref().and_then(|offer| offer.overridden.clone()).map(|mine| tr_f!("This project types “{text}” for them", text = mine)).or_else(|| {
            [offered.project.as_ref(), offered.everywhere.as_ref()].into_iter().flatten().find_map(|offer| match &offer.standing {
                Standing::Changes(was) => Some(tr_f!("Replaces “{was}”", was = was)),
                Standing::New => None,
            })
        });
        let mut ways = vec![Way::new("chat-term-offer-dismiss", tr!("Dismiss"), cx.listener(|this, _: &ClickEvent, window, cx| this.let_term_go(window, cx)))];
        if offered.everywhere.is_some() {
            let way = Way::new("chat-term-offer-all", tr!("All projects"), cx.listener(|this, _: &ClickEvent, window, cx| this.keep_term(Scope::AllProjects, window, cx)));
            ways.push(if offered.project.is_none() { way.main() } else { way });
        }
        if offered.project.is_some() {
            ways.push(Way::new("chat-term-offer-project", tr!("This project"), cx.listener(|this, _: &ClickEvent, window, cx| this.keep_term(Scope::Project, window, cx))).main());
        }
        let mut card = FootCard::new(self.theme, "chat-term-offer", Sign::Mic, title).title_also_named("chat-term-offer-words").ways(ways).width(self.foot_width());
        if let Some(note) = note {
            card = card.note(note).note_named("chat-term-offer-note");
        }
        Some(card.element())
    }

    /// For a test: what the offer over the field says, its words and the ways that it has.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn term_offer_for_test(&self) -> Option<(String, String, bool, bool)> {
        let offered = self.term_offer.as_ref()?;
        let main = offered.project.as_ref().or(offered.everywhere.as_ref())?;
        Some((main.correction.heard.clone(), main.correction.text.clone(), offered.project.is_some(), offered.everywhere.is_some()))
    }

    /// For a test: what the last talk wrote is followed, and where it stands now.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn term_words_for_test(&self) -> Option<String> {
        self.dictation_insertion.as_ref().and_then(|wrote| wrote.span.words().map(str::to_string))
    }

    /// For a test: the press of `This project` or `All projects`.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn keep_term_for_test(&mut self, everywhere: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_term(if everywhere { Scope::AllProjects } else { Scope::Project }, window, cx);
    }

    /// For a test: the press of `Dismiss`.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn let_term_go_for_test(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.let_term_go(window, cx);
    }
}
