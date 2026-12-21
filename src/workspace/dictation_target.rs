//! Where the words of a dictation go: the pane the talk began in, and nowhere else.
//!
//! The words of a talk come seconds after the key was pressed, and the keyboard may be somewhere else by then: another pane, another tab, the program's own screen under the Thread. They used to
//! be typed into whatever pane had the keyboard when they came, and a send word pressed Return there. Now the pane is decided when the talk BEGINS (`dictation_begins`, which also asks the
//! Thread to keep its place in the draft, `chat_ui/dictation_seat.rs`) and the words are written only if everything that was true then is true still: the tab (by its number and not by its
//! name, which two tabs may share), the pane, the form it shows (the conversation or the program's own screen), the program under it, and that the keyboard has not gone to another pane since,
//! not for a moment and not to come back (`pane_trail::Trail::moves`). Where something changed the words are KEPT with the pane they were said for, to be put in by hand: in the Thread, or, for a talk that
//! began on a program's own screen, over that screen (`screen_words.rs`); where there is nothing to keep them in (a Browser, a pane that is closed) they are let go of. They are never typed or pasted
//! into another pane, and never into a program's screen that they were not said for: no byte of them reaches it, a Return least of all.
//!
//! The Browser's pane has no screen to type on, but it is where the keyboard is after a person points at the page (Select an element, Inspect, Area), and what they say next is a comment on what they pointed at.
//! Where a draft of a Thread of the tab holds something that the page gave it (`browser_note_for`), a talk that begins with the keyboard in the Browser is for that draft (`Form::Picked`): its words are
//! written in the field of that Thread, beside the chip or the part of the page, or kept over it when the keyboard has gone elsewhere by the time they come, as every Thread's are, and nothing sends them.
//! Where nothing is in a draft yet but a pick is on its way (one of the pickers waits for its click, or the click was made and the pick has not come), the words are for the Thread that it goes to and are
//! kept over its field until a pick has come to the draft: a guess is never written into one. With no pick at all the Browser is as it was: nowhere.

use super::*;
use super::browser_view::Note;
use crate::chat_ui::{Dictated, Wrote};
use crate::dictation::terms::Corrections;
use gpui_kit::{App, EntityId};

/// Where a talk began: what has to be the same when its words come for them to be written there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Seat {
    talk: u64,
    tab: u64,
    pane: PaneId,
    /// How many times the keyboard had gone to another pane when the talk began (`Trail::moves`).
    moves: u64,
    form: Form,
}

/// What the pane showed when the talk began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    /// The conversation of the pane, and the program under it.
    Thread { chat: EntityId, program: EntityId },
    /// The program's own screen.
    Screen { program: EntityId },
    /// The Browser's pane, which has no screen to type on.
    Nowhere,
    /// The Browser's pane while something of its page is picked for the draft of the Thread `chat`, which the pane `holder` shows: the words are for that draft. The keyboard is in the Browser's pane.
    /// `coming` is true where the pick is only on its way to that draft, and the words are kept until it has come.
    Picked { holder: PaneId, chat: EntityId, coming: bool },
}

/// What became of the words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arrival {
    /// They were typed where the talk began.
    Typed,
    /// They were typed and Return followed (a message sent, or a line run).
    Sent,
    /// They are kept with the pane they were said for: in its Thread, or over its program's screen. Nothing was typed.
    Kept,
    /// They have no place to go: the pane is closed, has no screen to type on, or they were nothing but a send word. Nothing was typed.
    Gone,
}

fn form_of(pane: &Pane) -> Form {
    if pane.browser.is_some() {
        return Form::Nowhere;
    }
    match pane.chat.as_ref().filter(|_| pane.shows_chat()) {
        Some(chat) => Form::Thread { chat: chat.entity_id(), program: pane.terminal.entity_id() },
        None => Form::Screen { program: pane.terminal.entity_id() },
    }
}

impl Seat {
    /// The number of the Thread's entity where the talk began, when it began in one: the screen control knows a Thread by it (`attended::thread_name`).
    pub(crate) fn thread(&self) -> Option<u64> {
        match self.form {
            Form::Thread { chat, .. } => Some(chat.as_u64()),
            // The words about a picked element are a comment for the draft, never a spoken command to a screen control.
            Form::Screen { .. } | Form::Nowhere | Form::Picked { .. } => None,
        }
    }

    /// The pane whose Thread shows the strip of the talk: the pane the talk began in, or the pane of the Thread that the Browser's talk is for.
    fn strip_pane(&self) -> PaneId {
        self.keeps_words_in().map_or(self.pane, |(pane, _)| pane)
    }

    /// The pane that shows the Thread the words of this talk are for, and that Thread: where they are written or kept. None where the talk has no Thread (a program's screen, a Browser with no pick).
    fn keeps_words_in(&self) -> Option<(PaneId, EntityId)> {
        match self.form {
            Form::Thread { chat, .. } => Some((self.pane, chat)),
            Form::Picked { holder, chat, .. } => Some((holder, chat)),
            Form::Screen { .. } | Form::Nowhere => None,
        }
    }
}

impl Workspace {
    /// A talk begins with the keyboard in the pane in front: it is the pane that the words are for. A Thread is told, so that it keeps the place in its draft.
    pub(crate) fn dictation_begins(&mut self, talk: u64, window: &mut Window, cx: &mut Context<Self>) -> Option<Seat> {
        self.note_trail();
        let tab = self.tabs.get(self.active)?;
        let (tab, pane_id) = (tab.id, tab.focused);
        let pane = self.panes.get(&pane_id)?;
        let mut form = form_of(pane);
        if let (Form::Thread { .. }, Some(chat)) = (form, pane.chat.clone()) {
            chat.update(cx, |chat, cx| chat.dictation_begins(talk, window, cx));
        }
        // The Browser has the keyboard because the person pointed at its page: what they say is a comment on what they pointed at, and it is for the draft that holds it, or the one that it is on its way to.
        if form == Form::Nowhere
            && let Some(note) = self.browser_note_for(cx)
        {
            let (holder, chat, coming) = match note {
                Note::Beside(holder, chat) => (holder, chat, false),
                Note::Coming(holder, chat) => (holder, chat, true),
            };
            form = Form::Picked { holder, chat: chat.entity_id(), coming };
            chat.update(cx, |chat, cx| chat.dictation_begins_beside(talk, cx));
        }
        Some(Seat { talk, tab, pane: pane_id, moves: self.nav.trail.moves(), form })
    }

    /// The talk ended with no words: the place that its Thread kept is let go of.
    pub(crate) fn dictation_ends(&mut self, seat: &Seat, cx: &mut Context<Self>) {
        if let Some((pane, chat)) = seat.keeps_words_in()
            && let Some(chat) = self.panes.get(&pane).and_then(|pane| pane.chat.clone()).filter(|held| held.entity_id() == chat)
        {
            chat.update(cx, |chat, _| chat.dictation_ends(seat.talk));
        }
    }

    /// The screen control of the Thread that the talk which began at `seat` was said in heard its words, and the Thread says what came of them and asks for what they wait for (`ChatView::screen_heard`).
    /// Only the Thread that the talk began in is told, though the pane may show another meanwhile: a Thread that is not that one heard nothing of it, and a talk that began in a program's screen or
    /// in a Browser has none.
    pub(crate) fn dictation_heard(&mut self, seat: &Seat, hearing: &crate::screen::attended::Hearing, cx: &mut Context<Self>) {
        let Form::Thread { chat: began_in, .. } = seat.form else { return };
        let Some(chat) = self.panes.get(&seat.pane).and_then(|pane| pane.chat.clone()).filter(|held| held.entity_id() == began_in) else { return };
        chat.update(cx, |chat, cx| {
            chat.screen_heard(hearing, cx);
        });
    }

    /// The screen control of the Thread that the talk which began at `seat` was said in is told whether the agent of that Thread is at work, as the Thread knows it now (`ChatView::agent_at_work`).
    /// Words said to an agent at rest are the order that sets it to work and hold nothing back from it; words said over one in motion hold its window back until the person goes on
    /// (`attended::Controller::agent_works`). Only the Thread that the talk began in is told. Where the pane shows another meanwhile, or the Thread says nothing, nothing is said, and what is not
    /// said is taken as at work.
    pub(crate) fn dictation_works(&self, seat: &Seat, cx: &App) {
        let Form::Thread { chat: began_in, .. } = seat.form else { return };
        let Some(chat) = self.panes.get(&seat.pane).and_then(|pane| pane.chat.as_ref()).filter(|held| held.entity_id() == began_in) else { return };
        let Some(working) = chat.read(cx).agent_at_work(cx) else { return };
        if let Some(ears) = crate::screen::attended::Ears::shared(crate::screen::attended::thread_name(began_in.as_u64())) {
            ears.agent_works(working);
        }
    }

    /// Whether the place that a talk's words were for is there still, for the second try that a failed talk's sound is held for: the tab and the pane where it began, the Thread it began in (the pane
    /// may be showing its program's screen meanwhile, which is the same Thread), and the agent and account that Thread had then. A talk that began in a program's screen or in a Browser with no element picked has
    /// no Thread to keep words in, and no sound is held for it; one that began in a Browser for the draft of a picked element is held for the Thread that holds the element, wherever that Thread stands now.
    pub(crate) fn dictation_place_holds(&self, seat: &Seat, cx: &App) -> bool {
        let Some((holder, began_in)) = seat.keeps_words_in() else { return false };
        if matches!(seat.form, Form::Thread { .. }) {
            let Some(ix) = self.tabs.iter().position(|tab| tab.id == seat.tab) else { return false };
            if self.panes.get(&holder).is_none() || self.tab_of_pane(holder) != Some(ix) {
                return false;
            }
        }
        self.panes.get(&holder).and_then(|pane| pane.chat.as_ref()).filter(|held| held.entity_id() == began_in).is_some_and(|chat| chat.read(cx).dictation_stands(seat.talk, cx))
    }

    /// The words of the talk that began at `seat` have come. `same_computer` is the window's word that the computer in front is the one the talk began on and has not been left since.
    pub(crate) fn dictation_arrives(&mut self, seat: &Seat, same_computer: bool, said: &Dictated, window: &mut Window, cx: &mut Context<Self>) -> Arrival {
        // A keyboard that moved since the last frame is told before it is asked.
        self.note_trail();
        if matches!(seat.form, Form::Picked { .. }) {
            return self.dictation_arrives_beside(seat, same_computer, said, window, cx);
        }
        let Some(ix) = self.tabs.iter().position(|tab| tab.id == seat.tab) else { return Arrival::Gone };
        let Some(pane) = self.panes.get(&seat.pane).filter(|_| self.tab_of_pane(seat.pane) == Some(ix)) else { return Arrival::Gone };
        let (chat, terminal) = (pane.chat.clone(), pane.terminal.clone());
        let same = same_computer
            && ix == self.active
            && self.tabs[ix].focused == seat.pane
            && self.nav.trail.moves() == seat.moves
            && form_of(pane) == seat.form;
        match seat.form {
            // A Browser's talk for a picked element has been dealt with above; this is a Browser with none, which has no screen to type on.
            Form::Nowhere | Form::Picked { .. } => Arrival::Gone,
            Form::Thread { chat: began_in, .. } => {
                // The Thread that the talk began in, though the pane may not show it any more: it is the one the words are kept in.
                let Some(chat) = chat.filter(|held| held.entity_id() == began_in) else { return Arrival::Gone };
                let corrections = self.dictation_corrections(seat.pane);
                Self::arrival_of(chat.update(cx, |chat, cx| chat.dictation_arrives(seat.talk, same, said, &corrections, window, cx)))
            }
            Form::Screen { .. } => {
                if !same || !self.screen_takes_words(seat.pane, cx) {
                    // The place changed since the talk began: what the program has on its line is the person's, and no word is typed into it or Return pressed. Nor is a word put on a line that is cut or
                    // whose program has ended, where it would be sent nowhere and kept nowhere. The pane keeps the words for the person.
                    return if self.keep_screen_words(seat.pane, &said.words, cx) { Arrival::Kept } else { Arrival::Gone };
                }
                Self::type_into_screen(&terminal, &said.words, said.send, cx);
                if said.send { Arrival::Sent } else { Arrival::Typed }
            }
        }
    }

    /// The words of a talk that began in the Browser for the draft of what was picked on its page (`Form::Picked`) have come. They are written in that draft while the keyboard is in the Browser's pane still and
    /// never left it, and kept over its field when it is not: in the Thread they were said for, though the Browser's pane may be gone or the Thread may stand in another tab by now, and never in another one.
    /// Where the pick was only on its way when the talk began, the words are written only if it has come to the draft by now and the keyboard is where it was: Select an element puts its chip in at once, while
    /// Inspect and Area give the Thread the keyboard when theirs comes, which leaves the words kept over the field to be put in beside the pick.
    fn dictation_arrives_beside(&mut self, seat: &Seat, same_computer: bool, said: &Dictated, window: &mut Window, cx: &mut Context<Self>) -> Arrival {
        let Some((holder, began_in)) = seat.keeps_words_in() else { return Arrival::Gone };
        let Some(chat) = self.panes.get(&holder).and_then(|pane| pane.chat.clone()).filter(|held| held.entity_id() == began_in) else { return Arrival::Gone };
        let come = !matches!(seat.form, Form::Picked { coming: true, .. }) || chat.read(cx).holds_browser_pick();
        let same = come
            && same_computer
            && self.tabs.get(self.active).is_some_and(|tab| tab.id == seat.tab && tab.focused == seat.pane)
            && self.panes.get(&seat.pane).is_some_and(|pane| form_of(pane) == Form::Nowhere)
            && self.nav.trail.moves() == seat.moves;
        let corrections = self.dictation_corrections(holder);
        Self::arrival_of(chat.update(cx, |chat, cx| chat.dictation_arrives(seat.talk, same, said, &corrections, window, cx)))
    }

    /// What became of the words, as the window says it.
    fn arrival_of(wrote: Wrote) -> Arrival {
        match wrote {
            Wrote::Written => Arrival::Typed,
            Wrote::Sent => Arrival::Sent,
            Wrote::Kept => Arrival::Kept,
            Wrote::Gone => Arrival::Gone,
        }
    }

    /// What the corrected words of the person say for the Thread of `pane`: the entries and the send words of the settings, and the project and the computer that the Thread is in. A copy, taken when
    /// the words come: the offer after a correction is made against what was kept then, and asks again before anything is written (`keep_term`).
    fn dictation_corrections(&self, pane: PaneId) -> Corrections {
        let project = self.panes.get(&pane).and_then(|pane| pane.project.as_ref()).map(|found| found.root.clone());
        Corrections {
            terms: self.config.voice_terms.clone(),
            send_words: self.config.voice.send_words.clone(),
            machine: self.machine.clone(),
            project_removed: project.as_deref().is_some_and(|root| self.project_taken_out(self.machine.as_deref(), root)),
            project: project.map(|root| root.to_string_lossy().into_owned()),
        }
    }

    /// Whether the project at `root` on `machine` is taken out of the list (Settings, Projects). The tables of `[projects]` are the folders of this computer: the folder of another computer that has
    /// the same path is another project, one that this file never lists or takes out (`known_projects`), so what the file says of the folder here is no word about it.
    fn project_taken_out(&self, machine: Option<&str>, root: &std::path::Path) -> bool {
        machine.is_none() && self.config.project_removed(root)
    }

    /// `This project` or `All projects` was pressed on the offer of a Thread: the entries are read again, and the entry is written only if the offer still says what is kept (the same place has
    /// the same words, or none). An offer that was made against entries that have changed since is not saved, and the Thread says so. The write is the pick of the settings, as the page of
    /// Settings makes it (`Pick::VoiceTerm`), so the file, the page and every Thread are told the same way. The Thread holds the offer until it is answered: here when nothing is to be written (the
    /// entry is kept already, the offer is outgrown, or the list would refuse it), and by `term_written` once the shell has written the file or could not.
    pub(super) fn keep_term(&mut self, id: PaneId, offer: &crate::dictation::terms::learn::Offer, machine: Option<String>, project: Option<String>, cx: &mut Context<Self>) {
        use crate::dictation::terms::learn::{self, Unwritten};
        let here = crate::dictation::terms::Here {
            machine: machine.as_deref(),
            project: project.as_deref(),
            project_removed: project.as_deref().is_some_and(|root| self.project_taken_out(machine.as_deref(), std::path::Path::new(root))),
        };
        let weighed = learn::weigh(offer, &self.config.voice_terms, here, &self.config.voice.send_words);
        let chat = self.panes.get(&id).and_then(|pane| pane.chat.clone());
        let answer = |cx: &mut Context<Self>, trouble: Option<String>| {
            if let Some(chat) = &chat {
                chat.update(cx, |chat, cx| chat.term_answered(None, trouble, cx));
            }
        };
        match weighed {
            Ok(edit) => {
                if let Some(chat) = &chat {
                    chat.update(cx, |chat, _| chat.term_handed(edit.clone()));
                }
                cx.emit(WorkspaceEvent::Setting(crate::config_edit::Pick::VoiceTerm(edit)));
            }
            // The same entry is kept already: what was asked for is so, and the Thread lets the offer go as it does for a write that went through.
            Err(Unwritten::Kept) => answer(cx, None),
            // Pressing an offer that says what is not so says nothing else: it goes, and the Thread says why.
            Err(Unwritten::Changed) => {
                answer(cx, None);
                self.say(id, tr!("The corrected words changed meanwhile, so nothing was kept").to_string(), true, cx);
            }
            // The list would refuse the entry now (it is full, a send word was set, ...): the offer stands again with the reason, and the same press asks again once that is put right.
            Err(Unwritten::Refused(why)) => answer(cx, Some(learn::refusal_words(why).to_string())),
        }
    }

    /// The write that `keep_term` asked of the shell was made, or could not be (`problem` says why, nothing was changed): the Thread that asked is told, in this window and in the windows that hold
    /// an agent of it. A write that was made lets the offer go. One that was not gives it back with the reason, as it was, for the place where the words were typed.
    pub(crate) fn term_written(&mut self, edit: &crate::config::voice_terms::TermEdit, problem: Option<&str>, cx: &mut Context<Self>) {
        let chats: Vec<Entity<ChatView>> = self.panes.values().filter_map(|pane| pane.chat.clone()).collect();
        for chat in chats {
            chat.update(cx, |chat, cx| chat.term_answered(Some(edit), problem.map(str::to_string), cx));
        }
        self.term_written_in_agent_windows(edit, problem, cx);
    }

    /// The strip over the field of the Thread where the talk began follows the talk (b3286), wherever the keyboard goes meanwhile: the words are for that Thread and no other, and every other
    /// Thread is shown nothing (a talk that went on while the keyboard moved leaves no strip behind). Without a seat it is the Thread that has the keyboard.
    pub fn dictation_bar_at(&mut self, bar: Option<crate::dictation::Bar>, seat: Option<&Seat>, cx: &mut Context<Self>) {
        let focused = self.tabs.get(self.active).map(|tab| tab.focused);
        let target = seat.map(Seat::strip_pane).or(focused);
        let threads: Vec<(PaneId, Entity<ChatView>, bool)> =
            self.panes.iter().filter_map(|(id, pane)| pane.chat.clone().map(|chat| (*id, chat, pane.shows_chat()))).collect();
        for (id, chat, shown) in threads {
            let here = bar.clone().filter(|_| Some(id) == target && (seat.is_some() || shown));
            chat.update(cx, |chat, cx| chat.set_dictation(here, cx));
        }
    }
}
