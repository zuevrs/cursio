//! The card that says what would be handed to an assistant before anything is: who gets it and where it works, the words that were written, the text that is selected in the Thread and the files that are
//! attached (`@name` in the field of a Thread, `chat_ui::hand_over`). It comes down over the window as the other sheets do (`assistant_sheet.rs`); Return hands over, Escape and a click away leave.
//!
//! WHAT CHOOSING DOES: nothing but this card. The field of the Thread keeps its words, its caret and the keyboard, the selection stays selected, the files stay attached, and no agent is started. The
//! list of `@` offers an assistant only where it may be used in the folder of this Thread and its agent can be used (a row that cannot says why, and only where its name was typed in full).
//!
//! WHAT HANDING OVER DOES: the assistant, its folder and its agent are read again at the press (`assistants::handover::confirm`), so one that was put away, disabled, taken out of this Project or
//! changed between the choice and the press receives nothing and the card says why. Where all is as it was shown, the Thread of the assistant comes to the front (or begins, or goes back to its
//! conversation, as a press on its line does) and the message is put on ITS line with the files attached: nothing is sent, the person reads it and sends it. The word that named the assistant then leaves
//! the field it was typed in, where that field still says what it said.
//!
//! Group confirmation checks every preview before opening Threads. A changed recipient needs fresh consent.

use super::assistants::{Act, refused_words, why_words, whose_words};
use super::*;
use crate::assistants::agent::{Facts, Part};
use crate::assistants::handover::{self, File, Parcel, Preview, Stop};
use crate::assistants::id::AssistantId;
use crate::assistants::lines::agent_name;
use crate::assistants::mentions::{self, Unusable};
use crate::assistants::sheet::Reach;
use crate::assistants::snapshot::Snapshot;
use crate::chat_offer::AssistantRow;
use crate::chat_ui::Handing;
use crate::design::{self, card as anatomy};
use crate::keymap::modes;
use crate::open_door::Said;

/// How wide the card is: kept inside the window by the room of its margins.
const CARD_WIDTH: f32 = 440.0;

/// The room that the card leaves at the sides and at the foot of the window.
const INSET: f32 = 12.0;

/// How tall the words and the selected text are before they scroll.
const SHOWN_HEIGHT: f32 = 120.0;

/// How many files the card lists before it scrolls.
const FILE_ROWS: f32 = 4.0;

/// The two buttons of the card, as the keys step between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stand {
    Hand,
    Cancel,
}

/// The second assistant of a card that is for two (`show_handover_pair`): what was shown of it, and the word that named it in the field.
pub(super) struct Second {
    pub(super) preview: Preview,
    handing: Handing,
    /// As `Card::changed`, for this one.
    pub(super) changed: bool,
}

type Removed = std::rc::Rc<std::cell::RefCell<Vec<std::ops::Range<usize>>>>;

/// The card while it is open.
pub(super) struct Card {
    /// The Thread that the words came from.
    pane: PaneId,
    /// What was shown: who gets it, where it works, and what goes.
    pub(super) preview: Preview,
    handing: Handing,
    /// The second row keeps the existing pair controls. Further rows follow in draft order.
    pub(super) also: Option<Second>,
    rest: Vec<Second>,
    /// Ranges already removed from this review, shared with pending startup callbacks.
    beside: Option<Removed>,
    /// The place of the keyboard while the card is open.
    pub(super) focus: FocusHandle,
    /// The button that a Return presses.
    pub(super) stand: Stand,
    /// The assistant was not as it was when the card was first shown: this is how it is now, and it has not been handed anything.
    pub(super) changed: bool,
    /// Tab and Shift-Tab, asked for before the window root's binding of them is, for as long as the card is open (`handover_tab`).
    source_folder: Option<std::path::PathBuf>,
    check_source: bool,
    memory: Vec<Option<(String, super::assistant_told::Reviewed)>>,
    _tab: Subscription,
}

/// What a card is made of, before it has a place for the keyboard.
struct ToShow {
    pane: PaneId,
    preview: Preview,
    handing: Handing,
    also: Option<Second>,
    rest: Vec<Second>,
    beside: Option<Removed>,
    changed: bool,
}

/// Where one message goes, and what the field that named its assistant does afterwards.
struct Delivery {
    review: super::at_assistants::HandoverReview,
    /// What a press on the assistant's line comes to (`Workspace::assistant_act`), decided before either of two is done.
    act: Act,
    /// The Thread that the words came from.
    source: PaneId,
    /// A selection goes with the words: it stands under them, so a blank line ends the message where a space would.
    quoted: bool,
    handing: Handing,
    /// The word of the other assistant that was named in the same field, where one was.
    beside: Option<Removed>,
    send: bool,
    sendable: handover::Sendable,
}

impl Card {
    /// The ring goes to the other button.
    fn step(&mut self) {
        self.stand = if self.stand == Stand::Hand { Stand::Cancel } else { Stand::Hand };
    }
}

/// What a refusal of the hand-over says, in the words of the window.
fn stop_words(stop: &Stop, name: &str, agent: &str) -> String {
    match stop {
        Stop::Empty => tr!("There is nothing to hand over: write something, select some text or attach a file").to_string(),
        Stop::TooLong { most } => tr_f!("The selection is longer than {most} letters: select less of it", most = most),
        Stop::Changed => tr!("It was changed since you looked at it: look at it again").to_string(),
        Stop::Refused(refused) => refused_words(refused, name, agent),
    }
}

/// What the Thread holds, as the parcel that the card shows.
fn parcel_of(handing: &Handing) -> Parcel {
    Parcel {
        words: handing.words.clone(),
        selection: handing.selection.clone(),
        files: handing.files.iter().map(|path| File { path: path.clone(), bytes: std::fs::metadata(path).map_or(0, |found| found.len()) }).collect(),
    }
}

/// What stops one of two assistants, with its name where the words do not say whose it is.
fn spoken(name: &str, words: &str) -> String {
    if name.is_empty() || words.contains(name) { words.to_string() } else { format!("{name}: {words}") }
}

/// Whether a press on an assistant's line comes to a Thread that the message can be put on, or else the words that say why not.
fn deliverable(act: &Act) -> Result<(), String> {
    match act {
        Act::Front(_) | Act::Resume { .. } | Act::Begin { .. } => Ok(()),
        Act::Refuse(words) | Act::Repair { words, .. } => Err(words.clone()),
        _ => Err(tr!("That assistant cannot take it now: look at it again").to_string()),
    }
}

impl Workspace {
    /// The assistants that a message can be handed to from the Thread in `pane`, for the word `typed` after the `@`: the ones that may be used in the folder it works in and whose agent can be used,
    /// by their names, and the ones that cannot where their names were typed in full. None on another Computer's window (the assistants are this Mac's), none for the assistant's own Thread
    /// (what is said there is said to it), and none for a person who has none.
    pub(super) fn assistant_mentions(&self, pane: PaneId, typed: &str, cx: &gpui_kit::App) -> Vec<AssistantRow> {
        if self.machine.is_some() {
            return Vec::new();
        }
        let Some(folder) = self.panes.get(&pane).and_then(|found| found.terminal.read(cx).cwd.clone()) else { return Vec::new() };
        let look = self.assistants_seen();
        if look.lines.is_empty() {
            return Vec::new();
        }
        let own = self.assistant_of_pane(pane, &look.snapshot, cx);
        let healths = self.assistant_healths(&look.snapshot);
        mentions::choices(&look.snapshot, "", &folder, typed, |one| one.standing(Part::Talks, &Self::assistant_facts(&healths, one)))
            .into_iter()
            .filter(|choice| own.as_ref() != Some(&choice.id))
            .map(|choice| {
                let whose = choice.twin.then(|| whose_words(choice.reach, &choice.place)).filter(|words| !words.is_empty());
                let cannot = choice.unusable.as_ref().map(|why| match why {
                    Unusable::Folder(_) => tr!("Not allowed in this folder").to_string(),
                    Unusable::Agent(blocked) => why_words(&blocked.why, &choice.agent),
                    Unusable::Renamed { now } => tr_f!("It is called {now} now", now = now),
                });
                AssistantRow { destination: Some(choice.destination), id: choice.id.as_str().to_string(), name: choice.name, about: choice.agent, whose, cannot }
            })
            .collect()
    }

    /// Reads what a hand-over to `id` from the Thread in `pane` depends on, NOW (the record as the file has it this moment, the folder the Thread works in, how the agent stands), and asks `then`
    /// with it. What is refused comes back with the refusal and its words.
    pub(super) fn handover_now<T>(
        &self,
        pane: PaneId,
        id: &AssistantId,
        cx: &gpui_kit::App,
        then: impl FnOnce(&Snapshot, &Path, &Facts) -> Result<T, Stop>,
    ) -> Result<T, (Stop, String)> {
        let nowhere = |words: &str| (Stop::Empty, words.to_string());
        if self.machine.is_some() {
            return Err(nowhere(tr!("Not available while this window shows another Computer")));
        }
        let Some(folder) = self.panes.get(&pane).and_then(|found| found.terminal.read(cx).cwd.clone()) else {
            return Err(nowhere(tr!("That Thread is not there any more")));
        };
        let snapshot = self.assistants.store.read();
        let (name, key) = snapshot.get(id).map(|one| (one.name.clone(), one.seat_for(Part::Talks).agent.clone())).unwrap_or_default();
        self.with_agent_facts(&key, |facts| then(&snapshot, &folder, facts)).map_err(|stop| {
            let words = stop_words(&stop, &name, &agent_name(&key));
            (stop, words)
        })
    }

    /// An assistant was chosen in the list of `@` of the Thread in `pane`: the card of what would be handed over, or the reason that nothing can be.
    pub(super) fn show_handover(&mut self, pane: PaneId, handing: Handing, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = AssistantId::parse(&handing.assistant) else { return };
        let parcel = parcel_of(&handing);
        if parcel.is_empty() {
            if let Err((_, words)) = self.handover_now(pane, &id, cx, |snapshot, folder, facts| handover::show(snapshot, &id, "", folder, parcel, facts)) {
                self.say_here(words, true, cx);
                self.focus_current(window, cx);
                return;
            }
            // Only the name was written: `@ada` asks for the conversation with it, and nothing is handed over. It opens as a press on its line opens it
            // after checking the source folder and agent, and the word that named it leaves the field that it was typed in, where that field still says what it said. What else was written there stays.
            if matches!(self.talk_to_assistant(&handing.assistant, window, cx), Said::Opened | Said::Went)
                && let Some(from) = self.panes.get(&pane).and_then(|found| found.chat.clone())
            {
                from.update(cx, |from, cx| from.hand_over_done(&handing, window, cx));
            }
            return;
        }
        match self.handover_now(pane, &id, cx, |snapshot, folder, facts| handover::show(snapshot, &id, "", folder, parcel, facts)) {
            Ok(preview) => self.open_card(ToShow { pane, preview, handing, also: None, rest: Vec::new(), beside: None, changed: false }, window, cx),
            Err((_, words)) => self.say_here(words, true, cx),
        }
    }

    /// Resolve every recipient before asking for consent. Reject duplicate identities and mixed parcels.
    pub(super) fn show_handover_pair(&mut self, pane: PaneId, group: impl IntoIterator<Item = Handing>, window: &mut Window, cx: &mut Context<Self>) {
        let mut shown = Vec::new();
        let mut ids = Vec::new();
        let mut shared: Option<Parcel> = None;
        for handing in group {
            let Some(id) = AssistantId::parse(&handing.assistant) else { return };
            let parcel = parcel_of(&handing);
            if ids.contains(&id) || parcel.is_empty() || shared.as_ref().is_some_and(|first| first != &parcel) {
                return;
            }
            shared.get_or_insert_with(|| parcel.clone());
            match self.handover_now(pane, &id, cx, |snapshot, folder, facts| handover::show(snapshot, &id, "", folder, parcel, facts)) {
                Ok(preview) => shown.push((handing, preview)),
                Err((_, words)) => {
                    self.say_here(spoken(&self.assistant_name(&id), &words), true, cx);
                    return;
                }
            }
            ids.push(id);
        }
        if shown.len() >= 2 {
            self.review_group(pane, shown, Default::default(), false, window, cx);
        }
    }

    fn review_group(&mut self, pane: PaneId, shown: Vec<(Handing, Preview)>, removed: Removed, changed: bool, window: &mut Window, cx: &mut Context<Self>) {
        let mut rows = shown.into_iter();
        let Some((handing, preview)) = rows.next() else { return };
        let mut others = rows.map(|(handing, preview)| Second { handing, preview, changed });
        let also = others.next();
        let rest = others.collect();
        self.open_card(ToShow { pane, preview, handing, also, rest, beside: Some(removed), changed }, window, cx);
    }

    /// The name that an assistant has now, empty where it has none.
    fn assistant_name(&self, id: &AssistantId) -> String {
        self.assistants.store.read().get(id).map(|one| one.name.clone()).unwrap_or_default()
    }

    /// The card comes down over the window, with the ring on Hand over and the keyboard in it.
    fn open_card(&mut self, made: ToShow, window: &mut Window, cx: &mut Context<Self>) {
        let ToShow { pane, preview, handing, also, rest, beside, changed } = made;
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // Tab and Shift-Tab move the ring between the two buttons. The window root binds them to move the keyboard on, and a binding is used before a listener of keys is asked: with the
        // key left to the card's listener the keyboard went to a button of the card and then to the stops behind it, and the Return after one Tab pressed Hand over with the ring drawn
        // on Cancel. So the key is asked for first, as the reply sheet's is (`reply_sheet.rs`): only the card of this window hears it, and only while the keyboard is in the card.
        let (mine, this) = (window.window_handle(), cx.weak_entity());
        let tab = cx.intercept_keystrokes(move |event, window, cx| {
            let key = &event.keystroke;
            if key.key != "tab" || key.modifiers.control || key.modifiers.platform || key.modifiers.alt || window.window_handle() != mine {
                return;
            }
            if this.update(cx, |workspace, cx| workspace.handover_tab(window, cx)).unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        let mut memory = vec![self.handover_memory(&preview, cx)];
        if let Some(second) = &also {
            memory.extend(std::iter::once(second).chain(&rest).map(|row| self.handover_memory(&row.preview, cx)));
        }
        let check_source = self.pending_handover(pane, &handing, &[], cx) || beside.as_ref().is_some_and(|removed| !removed.borrow().is_empty());
        self.assistants.handing = Some(Card { source_folder: self.mention_folder(pane, cx), check_source, memory, pane, preview, handing, also, rest, beside, focus, stand: Stand::Hand, changed, _tab: tab });
        cx.notify();
    }

    /// The card is left: nothing was handed over and nothing of the Thread was touched. The keyboard goes back to where it was.
    pub(super) fn leave_handover_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.assistants.handing.take().is_none() {
            return;
        }
        self.focus_current(window, cx);
        cx.notify();
    }

    /// The press on `Hand over`: everything is read again. Where it is all as the card showed it, the message is put on the line of the assistant's Thread; where the assistant was changed meanwhile
    /// the card is shown again as it is now; where it can receive nothing any more, the corner of the pane says why.
    pub(super) fn confirm_handover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Taken at once: a second press, or a key held down, finds no card.
        let Some(mut card) = self.assistants.handing.take() else { return };
        // Recheck each recipient against its own preview.
        if card.source_folder != self.mention_folder(card.pane, cx) {
            self.say_here(tr!("The Project changed. Choose the assistant again.").to_string(), true, cx);
            self.focus_current(window, cx);
            return;
        }
        if card.check_source && !self.pending_handover(card.pane, &card.handing, &card.beside.as_ref().map(|removed| removed.borrow().clone()).unwrap_or_default(), cx)
        {
            self.say_here(tr!("Review the updated draft and attachments before sending.").to_string(), true, cx);
            self.focus_current(window, cx);
            return;
        }
        if let Some(second) = card.also.take() {
            self.confirm_handover_pair(card, second, window, cx);
            return;
        }
        let id = card.preview.cover.id.clone();
        let current = self.handover_memory(&card.preview, cx);
        match self.handover_now(card.pane, &id, cx, |snapshot, folder, facts| handover::confirm(snapshot, &card.preview, "", folder, facts)) {
            Ok(_) if current != card.memory[0] => {
                card.memory[0] = current;
                card.changed = true;
                window.focus(&card.focus, cx);
                self.assistants.handing = Some(card);
                cx.notify();
            }
            Ok(sendable) => self.hand_over_to(card, sendable, window, cx),
            Err((Stop::Changed, _)) => {
                let again = self.handover_now(card.pane, &id, cx, |snapshot, folder, facts| handover::show(snapshot, &id, "", folder, card.preview.parcel.clone(), facts));
                match again {
                    Ok(preview) => {
                        card.memory[0] = self.handover_memory(&preview, cx);
                        card.preview = preview;
                        card.changed = true;
                        window.focus(&card.focus, cx);
                        self.assistants.handing = Some(card);
                    }
                    Err((_, words)) => {
                        self.say_here(words, true, cx);
                        self.focus_current(window, cx);
                    }
                }
                cx.notify();
            }
            Err((_, words)) => {
                self.say_here(words, true, cx);
                self.focus_current(window, cx);
                cx.notify();
            }
        }
    }

    /// The hand-over was permitted: the assistant's Thread is opened as a press on its line opens it, and the message is put on its line, with the files attached. Nothing is sent.
    fn hand_over_to(&mut self, card: Card, sendable: handover::Sendable, window: &mut Window, cx: &mut Context<Self>) {
        let act = self.assistant_act_in(sendable.to.as_str(), Some(&sendable.cleared.project), cx);
        if let Err(words) = deliverable(&act) {
            self.say_here(words, true, cx);
            self.focus_current(window, cx);
            return;
        }
        let quoted = !card.preview.parcel.selection.is_empty();
        let review = super::at_assistants::HandoverReview {
            folder: card.source_folder, memory: card.memory.into_iter().next().flatten(), preview: card.preview, check_source: card.check_source,
        };
        self.put_handed_message(Delivery { review, act, source: card.pane, quoted, handing: card.handing, beside: card.beside, send: false, sendable }, window, cx);
    }

    /// One message goes to the Thread of its assistant, which `delivery.act` opens, and is put on the line of that Thread once the Thread is up.
    fn put_handed_message(&mut self, delivery: Delivery, window: &mut Window, cx: &mut Context<Self>) {
        let Delivery { review, act, source, quoted, handing, beside, send, sendable } = delivery;
        if matches!(self.assistant_do(act, window, cx), Said::Refused(_)) {
            return;
        }
        // The Thread that holds the assistant's conversation has the keyboard now.
        let Some(target) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        let message = if quoted { format!("{}\n\n", sendable.message) } else { format!("{} ", sendable.message) };
        let files: Vec<PathBuf> = sendable.files.iter().map(|file| PathBuf::from(&file.path)).collect();
        self.when_thread_up(
            target,
            tr!("The Thread did not start, so nothing was handed over"),
            move |this, chat, window, cx| {
                // The person may have gone on to write in another pane while the Thread came up: the words are in its field all the same, and the keyboard stays where it is, for a caret put in a
                // field takes it.
                let keyboard_here = this.panes.get(&target).is_some_and(|found| found.holds_keyboard(window, cx));
                let snapshot = this.assistants.store.read();
                // Opening a sibling can change focus. Navigation would return Back for
                // the foreground Thread, so verify the actual destination binding directly.
                let approved_target = this.tie_of_pane(target, &snapshot, cx).is_some_and(|of| {
                    of.assistant == sendable.to && of.project == sendable.cleared.project
                        && (!send || this.reviewed_memory(&review.preview, &snapshot, &of)
                        .is_some_and(|current| Some(&current) == review.memory.as_ref()))
                });
                if !approved_target
                    || !this.still_approved(source, &review, &handing, beside.as_ref().map(|done| done.borrow().clone()).as_deref().unwrap_or_default(), cx)
                {
                    this.say_for(target, tr!("Review the updated draft and attachments before sending.").to_string(), true, SETTLED, cx);
                    return;
                }
                // Recheck after startup so a draft written while waiting cannot go with the approved message.
                if target == source || !chat.read(cx).handover_clear(cx) {
                    this.say_for(target, tr!("Message skipped: finish the draft in this Thread first").to_string(), true, SETTLED, cx);
                    return;
                }
                this.space_conversation(target, &sendable.to, cx);
                let workspace = cx.weak_entity();
                let accepted = chat.update(cx, |chat, cx| {
                    if keyboard_here {
                        chat.add_text(&message, window, cx);
                    } else {
                        chat.add_text_apart(&message, window, cx);
                    }
                    if !files.is_empty() {
                        let preview = review.preview.clone();
                        chat.handover_check = Some(std::rc::Rc::new(move |cx, paths| {
                            let Some(owner) = workspace.upgrade() else { return false };
                            let ws = owner.read(cx);
                            let mut destination = false;
                            let approved = ws.handover_now(source, &preview.cover.id, cx, |snapshot, folder, facts| {
                                destination = ws.tie_of_pane(target, snapshot, cx).is_some_and(|of| {
                                    of.assistant == preview.cover.id && &of.project == preview.project_id()
                                });
                                handover::verify_draft(snapshot, &preview, folder, facts, paths)
                            });
                            destination && approved.is_ok()
                        }));
                    }
                    chat.attach(&files, cx);
                    if !chat.handover_matches(&message, &handing.files, cx) {
                        chat.draft_save_now(cx);
                        return false;
                    }
                    chat.draft_save_now(cx);
                    if send {
                        chat.send_handover_after(window, cx);
                    }
                    true
                });
                if !accepted {
                    this.say_for(target, tr!("Review the updated draft and attachments before sending.").to_string(), true, SETTLED, cx);
                    return;
                }
                if !send {
                    this.say_for(target, tr!("Handed over: look at it, then send").to_string(), false, SETTLED, cx);
                }
                // The word that named the assistant leaves the field that it was typed in, where that field still says what it said.
                if let Some(from) = this.panes.get(&source).and_then(|pane| pane.chat.clone()) {
                    match &beside {
                        Some(other) => from.update(cx, |from, cx| from.hand_over_group_done(&handing, &mut other.borrow_mut(), window, cx)),
                        None => from.update(cx, |from, cx| from.hand_over_done(&handing, window, cx)),
                    }
                }
            },
            window,
            cx,
        );
    }

    /// The press on `Hand over` of a card for two: each of the two is read again on its own (the assistant, its folder and its agent as they are now), and a refusal of one never stops the other. One that
    /// is as the card showed it is handed its message, once, on the line of its own Thread; one that was changed meanwhile is shown again, alone, as it is now; one that can receive nothing any more is
    /// said so, with its reason, and receives nothing. Both are read before either is handed anything, and the one that was named first is the Thread that is in front when both are there.
    fn confirm_handover_pair(&mut self, card: Card, second: Second, window: &mut Window, cx: &mut Context<Self>) {
        let (pane, quoted) = (card.pane, !card.preview.parcel.selection.is_empty());
        let removed = card.beside.unwrap_or_default();
        let mut recipients = vec![(card.handing, card.preview), (second.handing, second.preview)];
        recipients.extend(card.rest.into_iter().map(|row| (row.handing, row.preview)));
        let group_size = recipients.len();
        let (mut ready, mut again, mut said) = (Vec::new(), Vec::new(), Vec::new());
        for ((handing, shown), reviewed) in recipients.into_iter().zip(card.memory) {
            match self.handover_now(pane, &shown.cover.id, cx, |snapshot, folder, facts| handover::confirm(snapshot, &shown, "", folder, facts)) {
                Ok(_) if self.handover_memory(&shown, cx) != reviewed => again.push((handing, shown)),
                Ok(_) if reviewed.is_none() => said.push(spoken(&shown.cover.name, tr!("Memory preview unavailable"))),
                Ok(sendable) => {
                    let act = self.assistant_act_in(sendable.to.as_str(), Some(&sendable.cleared.project), cx);
                    match deliverable(&act) {
                        Ok(()) => ready.push((handing, act, sendable, shown, reviewed)),
                        Err(words) => said.push(spoken(&shown.cover.name, &words)),
                    }
                }
                Err((Stop::Changed, _)) => again.push((handing, shown)),
                Err((_, words)) => said.push(spoken(&shown.cover.name, &words)),
            }
        }
        let delivered = ready.len();
        // For a pair reduced to one, keep the established draft review. Larger groups deliver independently.
        let send = group_size > 2 || delivered == 2;
        // The Threads are begun or brought forward from the last to the first, so that the Thread of the one named first is the one in front.
        for (handing, act, sendable, preview, memory) in ready.into_iter().rev() {
            let review = super::at_assistants::HandoverReview {
                folder: card.source_folder.clone(), memory, preview, check_source: card.check_source,
            };
            let delivery = Delivery { review, act, source: pane, quoted, send, handing, beside: Some(removed.clone()), sendable };
            self.put_handed_message(delivery, window, cx);
        }
        // What changed is looked at again, and the card opens again for it as it is now, alone where the other went its own way.
        let mut fresh = Vec::new();
        for (handing, shown) in again {
            match self.handover_now(pane, &shown.cover.id, cx, |snapshot, folder, facts| handover::show(snapshot, &shown.cover.id, "", folder, shown.parcel.clone(), facts)) {
                Ok(now) => fresh.push((handing, now)),
                Err((_, words)) => said.push(spoken(&shown.cover.name, &words)),
            }
        }
        if !said.is_empty() {
            self.say_here(said.join(" \u{b7} "), true, cx);
        }
        if !fresh.is_empty() {
            self.review_group(pane, fresh, removed, true, window, cx);
        } else if delivered == 0 {
            self.focus_current(window, cx);
        }
        cx.notify();
    }
    /// Tab or Shift-Tab with the card open: the ring goes to the other button. False where there is no card or the keyboard is not in it, and the key is then the window's own.
    fn handover_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(card) = self.assistants.handing.as_mut() else { return false };
        if !card.focus.contains_focused(window, cx) {
            return false;
        }
        card.step();
        cx.notify();
        true
    }

    /// The keys of the card: Escape leaves, Tab steps between the buttons and Return presses the one that the keyboard is on (not while a key is held down, so that the Return that chose the
    /// assistant, if it is held, does not hand anything over).
    fn handover_card_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.handing.as_mut() else { return };
        match event.keystroke.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                self.leave_handover_card(window, cx);
            }
            "tab" | "left" | "right" => {
                cx.stop_propagation();
                card.step();
                cx.notify();
            }
            "enter" => {
                cx.stop_propagation();
                if event.is_held {
                    return;
                }
                match card.stand {
                    Stand::Hand => self.confirm_handover(window, cx),
                    Stand::Cancel => self.leave_handover_card(window, cx),
                }
            }
            _ => {}
        }
    }

    /// Resolve the destination without opening it. Only the first send can mark decisions as given.
    pub(super) fn handover_memory(&self, preview: &Preview, cx: &gpui_kit::App) -> Option<(String, super::assistant_told::Reviewed)> {
        let cover = &preview.cover;
        let current = self.assistants.store.read();
        let snapshot = &current;
        let one = snapshot.get(&cover.id)?;
        if one.revision != cover.revision {
            return None;
        }
        let of = match self.assistant_act_in(cover.id.as_str(), Some(preview.project_id()), cx) {
            Act::Front(pane) => self.tie_of_pane(pane, snapshot, cx)?,
            Act::Resume { binding, .. } => {
                let tied = one.bindings.iter().find(|tie| tie.id == binding)?;
                super::assistants::Of {
                    assistant: cover.id.clone(),
                    project: tied.project.clone(),
                    host: tied.who.host.clone(),
                    agent: tied.who.agent.clone(),
                    account: tied.who.account.clone(),
                    binding: Some(binding),
                }
            }
            Act::Begin { cleared, talks, .. } => super::assistants::Of {
                assistant: cover.id.clone(),
                project: cleared.project,
                host: String::new(),
                agent: talks.agent,
                account: String::new(),
                binding: None,
            },
            _ => return None,
        };
        self.reviewed_memory(preview, snapshot, &of)
    }

    fn reviewed_memory(
        &self, preview: &Preview, snapshot: &Snapshot, of: &super::assistants::Of,
    ) -> Option<(String, super::assistant_told::Reviewed)> {
        let cover = &preview.cover;
        let one = snapshot.get(&cover.id)?;
        if one.revision != cover.revision || of.assistant != cover.id || of.agent != one.talks.agent
            || !one.allowed.iter().any(|place| place.project == of.project && place.root == cover.project)
        {
            return None;
        }
        let book = self.assistants.notes.memory.read();
        Some((one.conversation_rules.clone(), of.review(snapshot, &book)?))
    }


    pub(super) fn render_handover_card(&self, size: (f32, f32), cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let Some(card) = &self.assistants.handing else {
            probe::forget_named("handover-card");
            return None;
        };
        let theme = self.theme;
        let (width, height) = size;
        let wide = (width - 2.0 * INSET).clamp(0.0, CARD_WIDTH);
        let top = self.bar_height() + design::LG;
        let room = (height - top - INSET).max(180.0);
        let cover = &card.preview.cover;
        let parcel = &card.preview.parcel;
        let fact = |label: &'static str, body: gpui_kit::AnyElement| anatomy::fact(anatomy::label(&theme, label), body).into_any_element();
        let line = |words: String, ink: Hsla| anatomy::sub(ink).child(SharedString::from(words)).into_any_element();
        // What was written or selected, as it stands: each of its lines on a line of its own, in a box that scrolls where it is long.
        let shown = |id: &str, words: &str| {
            let id = SharedString::from(id.to_string());
            let lines: Vec<gpui_kit::AnyElement> =
                words.split('\n').map(|row| div().child(SharedString::from(if row.is_empty() { " ".to_string() } else { row.to_string() })).into_any_element()).collect();
            let body = div()
                .id(id.clone())
                .flex()
                .flex_col()
                .max_h(px(SHOWN_HEIGHT))
                .overflow_y_scroll()
                .px(px(design::SM))
                .py(px(design::XS))
                .bg(design::wash(&theme))
                .shaped(design::Form::Control)
                .text_size(px(12.5))
                .text_color(theme.text)
                .children(lines);
            probe::named(body, move || id.to_string()).into_any_element()
        };

        // Who gets it and where it works, once for each assistant that the card is for. Where there are two, what changed of one stands under it and not at the foot, so that it says whose it is.
        let recipient = |preview: &Preview, changed: bool, index: usize| -> Vec<gpui_kit::AnyElement> {
            let cover = &preview.cover;
            let place = crate::procinfo::home().map_or_else(|| cover.project.clone(), |home| crate::agent_sheet::tilde_in(&home, Path::new(&cover.project)));
            let works = match cover.reach {
                Reach::Personal => format!("{} \u{b7} {place}", tr!("Personal")),
                Reach::Project => place,
            };
            let who = match &cover.model {
                Some(model) => format!("{} \u{b7} {} \u{b7} {model}", cover.name, cover.agent),
                None => format!("{} \u{b7} {}", cover.name, cover.agent),
            };
            let mut facts: Vec<gpui_kit::AnyElement> = vec![fact(tr!("To"), line(who, theme.text)), fact(tr!("Works in"), line(works, theme.text))];
            if let Some((rules, memory)) = &card.memory[index] {
                if !rules.trim().is_empty() {
                    let id = match index { 0 => "handover-rules".into(), 1 => "handover-rules-second".into(), _ => format!("handover-rules-{index}") };
                    facts.push(fact(tr!("Rules"), shown(&id, rules)));
                }
                let id = match index { 0 => "handover-memory".into(), 1 => "handover-memory-second".into(), _ => format!("handover-memory-{index}") };
                let body = if memory.is_empty() {
                    line(tr!("No new decisions for this Thread").to_string(), theme.text_dim)
                } else {
                    shown(&id, memory)
                };
                facts.push(fact(tr!("Memory"), body));
                if !memory.sources.is_empty() {
                    facts.push(fact(tr!("Source"), shown(&format!("handover-sources-{index}"), &memory.sources)));
                }
            } else {
                facts.push(line(tr!("Memory preview unavailable").to_string(), theme.warn));
            }
            if preview.unconfirmed {
                facts.push(line(tr!("Found here. Its sign-in is checked when its Thread starts").to_string(), theme.text_dim));
            }
            if changed {
                facts.push(line(tr!("It was changed since you looked at it: this is how it is now").to_string(), theme.warn));
            }
            facts
        };
        let mut facts = recipient(&card.preview, card.also.is_some() && card.changed, 0);
        if let Some(second) = &card.also {
            for (index, row) in std::iter::once(second).chain(&card.rest).enumerate() {
                facts.extend(recipient(&row.preview, row.changed, index + 1));
            }
        }
        facts.push(line(tr!("Rules and memory are checked again at send time. This review grants no access.").to_string(), theme.text_dim));
        if !parcel.words.trim().is_empty() {
            facts.push(fact(tr!("Message"), shown("handover-words", parcel.words.trim())));
        }
        if !parcel.selection.is_empty() {
            facts.push(fact(tr!("Selection"), shown("handover-selection", &handover::quoted(&parcel.selection))));
        }
        if !parcel.files.is_empty() {
            let rows: Vec<gpui_kit::AnyElement> = parcel
                .files
                .iter()
                .enumerate()
                .map(|(at, file)| {
                    let name = file.path.clone();
                    let id = format!("handover-file-{at}");
                    let row = div()
                        .flex()
                        .items_center()
                        .gap(px(design::SM))
                        .h(px(controls::ROW))
                        .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(name)))
                        .child(div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(crate::figures::size_words(file.bytes))));
                    probe::named(row, move || id).into_any_element()
                })
                .collect();
            let list = div().id("handover-files").flex().flex_col().max_h(px(controls::ROW * FILE_ROWS)).overflow_y_scroll().children(rows);
            facts.push(fact(tr!("Files"), list.into_any_element()));
        }
        if card.changed && card.also.is_none() {
            facts.push(line(tr!("It was changed since you looked at it: this is how it is now").to_string(), theme.warn));
        }

        let (title, said) = match &card.also {
            Some(_) if !card.rest.is_empty() => (
                tr_f!("Send to {count} assistants", count = card.rest.len() + 2),
                tr!("Each available assistant receives one message in its own Thread."),
            ),
            Some(second) => (
                tr_f!("Hand over to {first} and {second}", first = cover.name, second = second.preview.cover.name),
                tr!("Send once to each Thread. If only one assistant is available, review its draft before sending."),
            ),
            None => (tr_f!("Hand over to {name}", name = cover.name), tr!("Only what is listed here goes. Nothing is sent: it waits on the line of its Thread.")),
        };
        let head = anatomy::head(&theme, title, [anatomy::sub(theme.text_dim).child(SharedString::from(said))]);
        let body = div()
            .id("handover-card-body")
            .flex()
            .flex_col()
            .gap(px(controls::MD))
            .overflow_y_scroll()
            .max_h(px((room - 2.0 * anatomy::SHEET_PAD - 96.0).max(120.0)))
            .children(facts);
        let cancel = widgets::button("handover-cancel", tr!("Cancel"), widgets::Kind::Quiet, theme)
            .when(card.stand == Stand::Cancel, |button| button.shadow(design::focus_ring(&theme)))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.leave_handover_card(window, cx);
            }));
        let hand = widgets::button("handover-confirm", if card.also.is_some() { tr!("Send") } else { tr!("Hand over") }, widgets::Kind::Primary, theme)
            .when(card.stand == Stand::Hand, |button| button.shadow(design::focus_ring(&theme)))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.confirm_handover(window, cx);
            }));
        let cancel = probe::named(cancel, || "handover-cancel".to_string());
        let hand = probe::named(hand, || "handover-confirm".to_string());
        let frame = anatomy::sheet_frame(&theme)
            .absolute()
            .top(px(top))
            .left(px(((width - wide) / 2.0).max(0.0)))
            .w(px(wide))
            .p(px(anatomy::SHEET_PAD))
            .gap(px(controls::MD))
            // A press on the card is not a press on the pane under it, nor the click away that leaves.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(head)
            .child(body)
            .child(anatomy::foot([cancel.into_any_element(), hand.into_any_element()]));
        Some(
            div()
                .id("handover-card-layer")
                // Where the keyboard is, a mode's keys are never heard (`keymap::modes::TEXT_PLACES`).
                .key_context(modes::HANDOVER_CARD)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .track_focus(&card.focus)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.handover_card_key(event, window, cx)))
                // A click away is Cancel: nothing was handed over. `prevent_default`, as `tasks/click_away_tests.rs` says: the layer tracks a focus handle, and GPUI gives the focus
                // to such an element after its listeners ran, so the keyboard that `leave_handover_card` puts back would go into the handle of the card that is gone.
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        window.prevent_default();
                        this.leave_handover_card(window, cx);
                    }),
                )
                .child(controls::mount(probe::named(frame, || "handover-card".to_string()), "handover-card"))
                .into_any_element(),
        )
    }
}


#[cfg(test)]
#[path = "handover_memory_tests.rs"]
mod handover_memory_tests;

#[cfg(test)]
#[path = "handover_target_tests.rs"]
mod handover_target_tests;
