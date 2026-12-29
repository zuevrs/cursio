//! Where a dictation goes in a Thread, decided when the talk BEGINS and not when its words come.
//!
//! A talk begins with the keyboard in a field of this Thread (`Workspace::dictation_begins`) and its last words come seconds later, whatever the person has done meanwhile. The words are
//! written where the talk began, at the place the person was at, which is carried over what they write in the time between (`dictation::Place`): typing before it moves it, typing after it
//! leaves it, and a selected range is written over only while its words are still the words that stand there. When they cannot go there (the place was touched, the Thread is not the same
//! one, the keyboard left the pane even for a moment, the input method has letters marked) they are KEPT in this Thread (`dictation_kept.rs`) for the person to put in by hand. They are never
//! moved to another pane, to another Thread or to the clipboard, and the sound is not kept here: only the words that were recognized. (A person who asked for it has the sound of a talk that FAILED held in the
//! window's memory for two minutes, `dictation::keep`; a try to hear it again brings its words to this same seat, which stays for as long as that sound does.)
//!
//! A send word is the command that sends what the field holds, so it sends only while the field holds what it held when the talk began, the words are the only change and nothing else moved (the
//! files, the question that waits for an answer: a send lets a question go). In every other case it is a word like the rest: it stays in the words that are written or kept, and the person reads
//! it and may take it out. A send that was asked for by the setting or by `Send voice input` and cannot be done is not done and says nothing: its words are written (or kept) without it.

use super::*;
use crate::dictation::terms::Corrections;
use crate::dictation::Place;
use std::ops::Range;

/// The words of a talk, as the window has them when they come.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Dictated {
    /// What goes into the field: the words that were said, less a send word that ended them. It may be empty (only the send word was said).
    pub words: String,
    /// The words as they were said, a send word and all: what is kept when nothing may be written or sent, and what the person then reads.
    pub literal: String,
    /// Return follows the words: a send word ended them, the setting says so or `Send voice input` was pressed.
    pub send: bool,
}

impl Dictated {
    /// Whether a send word ended the words, and so is part of what was said (the setting and the button are not words).
    fn ended_with_a_send_word(&self) -> bool {
        self.words != self.literal && self.send
    }
}

/// What became of the words of a talk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wrote {
    /// They are in the field, or in the field that had the keyboard when the talk began.
    Written,
    /// They are in the field and the message went.
    Sent,
    /// They are kept over the field, for the person to put in.
    Kept,
    /// This Thread keeps no place for that talk (it was cancelled, it ended with no words, or its words came once already): nothing was done with them, and nothing is kept.
    Gone,
}

/// Which Thread it is: the session, the agent in it and the account that agent runs on. What was not known when the talk began (a Thread whose agent is still starting has no session and says
/// no name yet) is not asked for later: the Thread that finds its name is the same Thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Who {
    session: Option<String>,
    agent: String,
    account: Option<PathBuf>,
}

impl Who {
    /// A known agent that was replaced cannot receive even the recovery strip.
    fn replaced_by(&self, now: &Who) -> bool {
        !self.agent.is_empty() && !now.agent.is_empty() && self.agent != now.agent
    }

    /// Whether `now` is the Thread that this was.
    pub(super) fn is_still(&self, now: &Who) -> bool {
        (self.session.is_none() || self.session == now.session)
            && (self.agent.is_empty() || (self.agent == now.agent && self.account == now.account))
    }
}

/// Where the words of the talk that is going on go in this Thread.
pub(super) struct Seat {
    talk: u64,
    who: Who,
    /// The files that went along with the message when the talk began: a change of them is a change of what a send would send.
    files: Vec<Attached>,
    /// The question that waited for an answer when the talk began, if one did: a send is the answer that lets the question go, so a question that came or went since is no place for it.
    asked: Option<u64>,
    editor: Editor,
    /// The keyboard was in a pane beside this Thread and not in it (the Browser, with something of its page picked for this draft): the words are a comment on that and nothing the person
    /// sees go into the field they are in, so a send word is no command there and the setting that sends every dictation does not send them.
    beside: bool,
}

enum Editor {
    /// A strip press sends only its own words, even with a selection or files in the composer.
    Strip { input: std::rc::Rc<crate::shell::strip_voice::Recording>, session: u64 },
    /// The field under the conversation, and the place in it where the words go.
    Composer(Place),
    /// Something else takes what is typed (the card that asks, the bar of the find, the box that edits a message, a sheet over the Thread): the words are typed there, as they always were, for as
    /// long as the keyboard is where it was when the talk began (what had it then, or nothing).
    Field(Option<FocusHandle>),
}

impl ChatView {
    /// Which Thread this is, as far as it can be told now.
    fn dictation_who(&self, cx: &App) -> Who {
        let terminal = self.terminal.read(cx);
        let log = terminal.chat();
        let agent = log.map(|log| log.who.clone()).unwrap_or_default();
        let session = log.and_then(|log| log.session.clone());
        let folder = terminal.cwd.clone().or_else(|| log.and_then(|log| log.folder()));
        let account = crate::accounts::product_for_command(&[], &agent)
            .and_then(|product| crate::accounts::active_env_kept(&crate::accounts::accounts_dir(), product, folder.as_deref()))
            .map(|(_, dir)| dir);
        Who { session, agent, account }
    }

    /// The number of the question that waits for an answer, if one does.
    fn question_waiting(&self, cx: &App) -> Option<u64> {
        self.terminal.read(cx).chat().and_then(|log| log.asked().map(|ask| ask.id))
    }

    /// A talk begins with the keyboard in this Thread: where its words go, and what the Thread is, are taken now.
    pub(crate) fn dictation_begins(&mut self, talk: u64, window: &Window, cx: &mut Context<Self>) {
        let focused = window.focused(cx);
        let elsewhere = focused.as_ref().is_some_and(|handle| *handle != self.focus) || self.page.is_some() || self.picker_sheet.is_some() || self.omp_sheet.is_some();
        let editor = if let Some(input) = crate::shell::strip_voice::Recording::bind(&self.share_owner(cx), talk, cx) {
            Editor::Strip { input, session: self.share_generation(cx) }
        } else if elsewhere {
            Editor::Field(focused)
        } else {
            let field = self.composer.read(cx);
            Editor::Composer(Place::begin(&field.value(), field.selected_range()))
        };
        self.dictation_seat = Some(Seat { talk, who: self.dictation_who(cx), files: self.files.clone(), asked: self.question_waiting(cx), editor, beside: false });
    }

    /// A talk begins with the keyboard in a pane beside this Thread, the Browser, while something of its page is picked for this draft, or on its way to it (`Workspace::browser_note_for`): the words are a
    /// comment on that, and they go into the field of THIS Thread, at the place the caret is at now (after what is selected: a comment never writes over words the person selected), beside the chip or the
    /// part of the page. They are written only while the keyboard has not left that pane, as every talk's are, and kept over this field when it has. Nothing sends them (`Seat::beside`).
    pub(crate) fn dictation_begins_beside(&mut self, talk: u64, cx: &mut Context<Self>) {
        let editor = {
            let field = self.composer.read(cx);
            let at = field.selected_range().end;
            Editor::Composer(Place::begin(&field.value(), at..at))
        };
        self.dictation_seat = Some(Seat { talk, who: self.dictation_who(cx), files: self.files.clone(), asked: self.question_waiting(cx), editor, beside: true });
    }

    /// The draft changed: the place of a talk that is going on is carried over the change.
    pub(super) fn dictation_follows(&mut self, cx: &mut Context<Self>) {
        // The words that the last talk wrote are carried over the change too, so that a word put right by hand in them is found (`dictation_terms.rs`).
        self.dictation_terms_follow(cx);
        let Some(Seat { editor: Editor::Composer(place), .. }) = self.dictation_seat.as_mut() else { return };
        place.follow(&self.composer.read(cx).value());
    }

    /// Whether this Thread keeps the place of the talk `talk` still and is the Thread that talk began in (the same session, agent and account): what the sound of a failed talk is held for.
    pub(crate) fn dictation_stands(&self, talk: u64, cx: &App) -> bool {
        self.dictation_seat.as_ref().is_some_and(|seat| seat.talk == talk && seat.who.is_still(&self.dictation_who(cx)))
    }

    /// The talk ended with no words (it was cancelled, or nothing was said, or it failed): its place is let go of.
    pub(crate) fn dictation_ends(&mut self, talk: u64) {
        if self.dictation_seat.as_ref().is_some_and(|seat| seat.talk == talk) {
            self.dictation_seat = None;
        }
    }

    /// The words of the talk `talk` have come. `same_place` is the window's word that the keyboard is in this pane still, that it never left it (not for a moment), and that the pane shows the
    /// conversation, as it did when the talk began; where it is false nothing is written. The words are written at the place where the talk began, and sent if they are to be; or they are kept
    /// (see the top of this file). The corrected words of the person (`corrections`) are put into the words that are written, never into the ones that are kept, which are what was said
    /// (`dictation_terms.rs`).
    pub(crate) fn dictation_arrives(&mut self, talk: u64, same_place: bool, said: &Dictated, corrections: &Corrections, window: &mut Window, cx: &mut Context<Self>) -> Wrote {
        // A talk that was given up has nothing more to say here, and a second call for words that came is no new phrase: a seat of another (a newer) talk is left as it is.
        let Some(seat) = self.dictation_seat.take_if(|seat| seat.talk == talk) else { return Wrote::Gone };
        let owner = self.dictation_who(cx);
        if seat.who.replaced_by(&owner) {
            return Wrote::Gone;
        }
        if let Editor::Strip { input, .. } = &seat.editor && !input.valid() {
            return Wrote::Gone;
        }
        if !same_place || !seat.who.is_still(&owner) {
            self.dictation_keep(said, cx);
            return Wrote::Kept;
        }
        let question = self.question_waiting(cx);
        match seat.editor {
            Editor::Strip { input, session } => {
                if !input.heard_live() || session != self.share_generation(cx) || question != seat.asked {
                    self.dictation_keep(said, cx);
                    return Wrote::Kept;
                }
                let words = Self::dictation_corrected_words(said, corrections).words;
                if words.trim().is_empty() { return Wrote::Gone }
                // The normal voice send checks the Workspace (including first-turn isolation).
                // Wait until its dictation update returns, then validate the exact recipient again.
                cx.defer_in(window, move |this, _, cx| {
                    use crate::voice::turns::Delivery;
                    if !input.valid() || this.share_generation(cx) != session || !owner.is_still(&this.dictation_who(cx)) {
                        return;
                    }
                    let delivery = if this.voice_at_work(false, cx).steers { Delivery::Steer } else { Delivery::Turn };
                    if this.say_by_voice_placed(&words, false, delivery, None, cx).is_err() {
                        this.keep_unsent_words(&words, cx);
                    }
                    cx.refresh_windows();
                });
                Wrote::Sent
            }
            Editor::Field(handle) => {
                if window.focused(cx) != handle || question != seat.asked {
                    self.dictation_keep(said, cx);
                    return Wrote::Kept;
                }
                // The words are typed where the keyboard was and still is, as they always were. A send word sends the message, so it is a command only where the words become the message (the page
                // that starts a Thread): in the bar of the find or a card's own field it is a word like the rest, and Return is not pressed for it.
                let message = self.page.is_some();
                let sends = said.send && message;
                // The words of the message that starts a Thread are corrected as any message's are; the words of any other field are what was said.
                let said = &if message { Self::dictation_corrected_words(said, corrections) } else { said.clone() };
                let words = if said.ended_with_a_send_word() && !message { said.literal.clone() } else { said.words.clone() };
                self.type_text(&if words.is_empty() || sends { words } else { format!("{words} ") }, window, cx);
                if sends {
                    self.send_written_after(window, cx);
                    return Wrote::Sent;
                }
                Wrote::Written
            }
            Editor::Composer(mut place) => {
                let draft = self.composer.read(cx).value();
                place.follow(&draft);
                let composing = self.composer.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some();
                let untouched = !seat.beside && !place.edited() && self.files == seat.files && question == seat.asked;
                let range = place.range().filter(|_| place.holds_the_selection() && !composing);
                let Some(range) = range else {
                    self.dictation_keep(said, cx);
                    return Wrote::Kept;
                };
                // A send word that cannot send is not a command, and the words that carry it stay whole in what the person can read.
                if said.ended_with_a_send_word() && !untouched {
                    self.dictation_keep(said, cx);
                    return Wrote::Kept;
                }
                let sends = said.send && untouched;
                // The corrected words are put in where it is known what the words go into (a line of a command, a block of code and prose are not the same) and where they go.
                let (typed, corrected) = Self::dictation_corrected(&draft, &range, said, corrections);
                let at = range.start;
                // No space after words that Return was to follow, whether or not it can.
                self.dictation_write(range, words_with_a_space(&typed), window, cx);
                if sends {
                    self.dictation_insertion_goes(cx);
                    self.send_written_after(window, cx);
                    return Wrote::Sent;
                }
                // Where they stand is followed from now on, so that a word that the person puts right in them can be offered (`dictation_terms.rs`).
                if let Some(corrected) = corrected {
                    self.dictation_inserted(at, &said.words, corrected, corrections, cx);
                } else {
                    // Editing a literal command, path or code sample is not a dictionary correction.
                    self.dictation_insertion_goes(cx);
                }
                Wrote::Written
            }
        }
    }

    /// Sends what the field holds as soon as the update that is going on is over. The words of a dictation are written inside the window's update of the pane that holds this Thread, and
    /// the first message of a new Thread asks that very window where its work will run (`isolation_now`), which it cannot say while it is the one being updated.
    pub(crate) fn send_written_after(&mut self, window: &Window, cx: &mut Context<Self>) {
        cx.defer_in(window, |this, window, cx| this.send_written(window, cx));
    }

    /// Writes `text` over `range` of the field as ONE step of undo, leaving the keyboard's place where the person had it (moved by what was written before it) and not at the words, unless it was
    /// at the place the words went (the caret of a talk that nothing moved: it goes after them, as typing takes it).
    fn dictation_write(&mut self, range: Range<usize>, text: String, window: &mut Window, cx: &mut Context<Self>) {
        if text.is_empty() {
            return;
        }
        let selection = self.composer.read(cx).selected_range();
        let after = selection_after(&selection, &range, text.len());
        self.composer.update(cx, |field, cx| {
            field.set_selected_range(range, cx);
            field.replace(text, window, cx);
            field.set_selected_range(after, cx);
        });
        self.empty = self.composer.read(cx).value().trim().is_empty();
        self.draft_edited = true;
        self.draft_save_now(cx);
        cx.notify();
    }

    /// Keeps the words of a talk in this Thread for the person to put in, after those that were kept before: nothing that was said is lost to a second phrase.
    fn dictation_keep(&mut self, said: &Dictated, cx: &mut Context<Self>) {
        if said.literal.is_empty() {
            return;
        }
        match self.dictation_kept.as_mut() {
            Some(kept) => {
                kept.push(' ');
                kept.push_str(&said.literal);
            }
            None => self.dictation_kept = Some(said.literal.clone()),
        }
        cx.notify();
    }
}

/// What is typed for words that were said: a space after them for what is said next, unless Return follows or there are none.
fn words_with_a_space(said: &Dictated) -> String {
    if said.words.is_empty() || said.send { said.words.clone() } else { format!("{} ", said.words) }
}

/// Where the selection of the field is after `added` bytes were written over `wrote`: where it was when it lay before them or after them (moved by what was added or taken away), and
/// after them when it was at them (a caret where the words went, or the selected words that they replaced) or reached into them.
fn selection_after(selection: &Range<usize>, wrote: &Range<usize>, added: usize) -> Range<usize> {
    let end = wrote.start + added;
    if selection == wrote || (selection.start < wrote.end && selection.end > wrote.start) {
        return end..end;
    }
    if selection.end <= wrote.start {
        return selection.clone();
    }
    let (start, stop) = (selection.start - wrote.len() + added, selection.end - wrote.len() + added);
    start..stop
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_selection_stays_where_the_person_had_it_and_goes_after_the_words_only_when_it_was_at_them() {
        // The words go to 10..10; the person's caret was there: it goes after the words, as typing takes it.
        assert_eq!(selection_after(&(10..10), &(10..10), 5), 15..15);
        // The caret was before the place (the person went back to mend a word): it stays.
        assert_eq!(selection_after(&(3..3), &(10..10), 5), 3..3);
        assert_eq!(selection_after(&(3..10), &(10..10), 5), 3..10, "a selection that ends where the words go is before them");
        // The caret was after the place: it is moved by what was written, and still stands before the same letter.
        assert_eq!(selection_after(&(14..14), &(10..10), 5), 19..19);
        assert_eq!(selection_after(&(10..14), &(10..10), 5), 15..19, "a selection that begins where the words go is after them");
        // A selected range that was written over: the caret is after the words that took its place.
        assert_eq!(selection_after(&(4..9), &(4..9), 3), 7..7);
        assert_eq!(selection_after(&(6..8), &(4..9), 3), 7..7, "a selection inside what was replaced");
        assert_eq!(selection_after(&(20..24), &(4..9), 3), 18..22, "words after it move back by what was taken away");
    }

    #[test]
    fn a_send_word_is_a_word_only_where_a_send_word_ended_the_words() {
        let ended = Dictated { words: "fix the login".into(), literal: "fix the login send".into(), send: true };
        assert!(ended.ended_with_a_send_word());
        let setting = Dictated { words: "fix the login".into(), literal: "fix the login".into(), send: true };
        assert!(!setting.ended_with_a_send_word(), "the setting that sends every dictation is no word");
        let plain = Dictated { words: "fix the login".into(), literal: "fix the login".into(), send: false };
        assert!(!plain.ended_with_a_send_word());
        let alone = Dictated { words: String::new(), literal: "send".into(), send: true };
        assert!(alone.ended_with_a_send_word(), "a send word said alone is a send word");
        assert_eq!(words_with_a_space(&plain), "fix the login ");
        assert_eq!(words_with_a_space(&ended), "fix the login", "Return follows: no space");
        assert_eq!(words_with_a_space(&alone), "");
    }

    #[test]
    fn what_a_thread_that_had_no_name_yet_finds_is_the_same_thread_and_what_it_had_is_asked_for() {
        let named = |session: Option<&str>, agent: &str, account: Option<&str>| Who {
            session: session.map(str::to_string),
            agent: agent.to_string(),
            account: account.map(PathBuf::from),
        };
        let starting = named(None, "", None);
        assert!(starting.is_still(&named(Some("s-1"), "Claude Code", Some("/accounts/work"))), "a Thread whose agent was starting has found its name");
        let begun = named(Some("s-1"), "Claude Code", Some("/accounts/work"));
        assert!(begun.is_still(&named(Some("s-1"), "Claude Code", Some("/accounts/work"))));
        assert!(!begun.is_still(&named(Some("s-2"), "Claude Code", Some("/accounts/work"))), "another session");
        assert!(!begun.is_still(&named(Some("s-1"), "Codex", Some("/accounts/work"))), "another agent");
        assert!(!begun.is_still(&named(Some("s-1"), "Claude Code", Some("/accounts/home"))), "another account");
        assert!(!begun.is_still(&named(Some("s-1"), "Claude Code", None)), "an account that is gone");
        let unsaved = named(None, "Claude Code", None);
        assert!(unsaved.is_still(&named(Some("s-9"), "Claude Code", None)), "a session that was not named yet is named by the agent");
    }
}
