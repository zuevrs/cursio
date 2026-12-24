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
//! made for a talk's words, and what was answered or let go of is not offered again. A press is held until the window says how it went (`term_answered`): an entry that could not be kept (the file
//! could not be written, the list would not take it) gives the offer back as it was, over the field, under the reason, and the same press asks again for the place where the words were typed.

use super::dictation_seat::Dictated;
use super::foot_card::{FootCard, Sign, Way};
use super::*;
use crate::config::voice_terms::TermEdit;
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
    /// Why the last press did not keep the entry, while the offer stands again under it.
    trouble: Option<String>,
}

/// An offer that was pressed and not yet answered: the offer and the words it was for are held, so that an entry that was not kept gives them back as they were. The words it was for are all that the
/// talk wrote, as they stand, and not only the word that was put right: a change to any word of them while the window answers is a change to what the offer was made for.
pub(super) struct Asked {
    offered: Offered,
    wrote: Insertion,
    /// The change that the window sent to be written, once it says so: the answer for that change is the one that is meant.
    edit: Option<TermEdit>,
}

impl ChatView {
    /// The words of a talk with the entries put in, for the place that they are written at: what is written, and what was put in. The words that were heard stay what they were in `said.literal`.
    pub(super) fn dictation_corrected(draft: &str, range: &Range<usize>, said: &Dictated, corrections: &Corrections) -> (Dictated, Option<Corrected>) {
        let kind = terms::kind_at(draft, range.clone(), &said.words);
        let corrected = terms::apply(&corrections.terms, corrections.here(), kind, &said.words);
        (Dictated { words: corrected.text.clone(), ..said.clone() }, (kind == terms::Kind::Prose).then_some(corrected))
    }

    /// The words of a message that starts a Thread (the new tab's page) with the entries put in: there is no draft to read, so what the words are is read from the words.
    pub(super) fn dictation_corrected_words(said: &Dictated, corrections: &Corrections) -> Dictated {
        let kind = terms::kind_at("", 0..0, &said.words);
        Dictated { words: terms::apply(&corrections.terms, corrections.here(), kind, &said.words).text, ..said.clone() }
    }

    /// The words were written at `at` of the field: where they stand is followed from here on, and the offer that stood for words before them goes.
    pub(super) fn dictation_inserted(&mut self, at: usize, phrase: &str, typed: Corrected, corrections: &Corrections, cx: &mut Context<Self>) {
        self.drop_term_offer(cx);
        self.term_asked = None;
        let draft = self.composer.read(cx).value();
        let span = Span::begin(&draft, at..at + typed.text.len());
        let there = !typed.text.is_empty() && span.words() == Some(typed.text.as_str());
        self.dictation_insertion = there.then(|| Insertion { phrase: phrase.to_string(), seen: typed.text.clone(), typed, span, corrections: corrections.clone(), changes: 0 });
    }

    /// The words that were written are not the draft's any more (the message was sent, or another talk will write new ones): they are let go of, and so is their offer.
    pub(super) fn dictation_insertion_goes(&mut self, cx: &mut Context<Self>) {
        self.dictation_insertion = None;
        self.term_asked = None;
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
        self.term_offer = Some(Offered { now: now.to_string(), project, everywhere, trouble: None });
        cx.notify();
    }

    /// The offer goes, if there is one.
    fn drop_term_offer(&mut self, cx: &mut Context<Self>) {
        if self.term_offer.take().is_some() {
            cx.notify();
        }
    }

    /// `This project` or `All projects`: the entry is asked of the window, for the words as they stand. Words that were changed since the offer was made are no longer what it says, and nothing is asked.
    /// The offer and the words are held until the window answers (`term_answered`), so that an entry that was not kept can be asked for again, where the words were typed and not where the Thread is now.
    fn keep_term(&mut self, scope: Scope, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(offered), Some(wrote)) = (self.term_offer.take(), self.dictation_insertion.take()) else { return };
        self.focus.focus(window, cx);
        cx.notify();
        if wrote.span.words() != Some(offered.now.as_str()) {
            return;
        }
        let offer = match scope {
            Scope::Project => offered.project.clone(),
            Scope::AllProjects => offered.everywhere.clone(),
        };
        let Some(offer) = offer else { return };
        let (machine, project) = (wrote.corrections.machine.clone(), wrote.corrections.project.clone());
        self.term_asked = Some(Asked { offered, wrote, edit: None });
        cx.emit(ChatEvent::KeepTerm { offer, machine, project });
    }

    /// The window sent `edit` to be written for the offer that was pressed: its answer is told for that change.
    pub(crate) fn term_handed(&mut self, edit: TermEdit) {
        if let Some(asked) = self.term_asked.as_mut() {
            asked.edit = Some(edit);
        }
    }

    /// The window answered the press (`Workspace::keep_term`, then the shell once the file was written or could not be). `edit` is the change that it sent, none where it sent nothing; an answer for
    /// another change is not for this press. With no `trouble` the entry is kept (or was kept already) and the offer is let go of. With one the offer is put back over the field as it was, under the
    /// reason, with the words it was for, and the same press asks again. Words that are not what was offered any more are not given back: an offer is never for words that are not there.
    pub(crate) fn term_answered(&mut self, edit: Option<&TermEdit>, trouble: Option<String>, cx: &mut Context<Self>) {
        if !self.term_asked.as_ref().is_some_and(|asked| asked.edit.as_ref() == edit) {
            return;
        }
        let Some(Asked { mut offered, mut wrote, .. }) = self.term_asked.take() else { return };
        let Some(trouble) = trouble else { return };
        let draft = self.composer.read(cx).value();
        wrote.span.follow(&draft);
        if wrote.span.words() != Some(offered.now.as_str()) {
            return;
        }
        offered.trouble = Some(trouble);
        self.term_offer = Some(offered);
        self.dictation_insertion = Some(wrote);
        cx.notify();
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
        for name in ["chat-term-offer", "chat-term-offer-words", "chat-term-offer-note", "chat-term-offer-body", "chat-term-offer-dismiss", "chat-term-offer-project", "chat-term-offer-all"] {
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
        // An entry that was not kept: the card is the one that was pressed, and says why, in the ink of what did not go.
        if let Some(trouble) = &offered.trouble {
            card = card.said(tr_f!("Not kept: {}", trouble)).said_warns(true);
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

    /// For a test: why the offer over the field stands again, after an entry was not kept.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn term_trouble_for_test(&self) -> Option<String> {
        self.term_offer.as_ref().and_then(|offered| offered.trouble.clone())
    }

    /// For a test: whether a press on the offer waits for the window's answer, and the words that it is held for: all that the talk wrote, as it stands, and not only the word that was put right.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn term_asked_for_test(&self) -> Option<String> {
        self.term_asked.as_ref().and_then(|asked| asked.wrote.span.words().map(str::to_string))
    }
}
