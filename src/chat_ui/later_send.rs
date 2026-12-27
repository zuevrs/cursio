//! A message that is set to go to this Thread at a moment the person chose (`send_later.rs` is the rules of it, `later_kept.rs` its file).
//!
//! The Thread keeps ONE such message in a book of its own, outside the agent's queue: nothing that is typed afterwards waits behind it, and nothing of it reaches the agent before its moment. The
//! words, their chips and the paths of the files are written under the Thread's keys when it is set, and with them what the Thread was then (the computer, the folder, the agent, the account, the
//! conversation, the model and what the agent may do without asking): names, never a secret.
//!
//! At the moment it is asked again whether anything changed. If nothing did it goes as a message that is typed does, behind a turn that is at work (it never interrupts one), and from there the
//! book of the messages that were said follows it (`unsent.rs`): one that may not have arrived is a card and is never said again by itself. If something did change, or the window was not looking at
//! the moment (the computer slept, the window was closed), the message is HELD: a card over the field says why and what can be done (`Send now` where that is safe, `Edit`, `Cancel`). Nothing here
//! says anything late by itself.
//!
//! What stands over the field is the family's (`foot_card.rs`): the line that says when it goes, with `Cancel` and `Edit`, and the card of a held message in the place of the ones that ask the person
//! (`Over::Later`). The line that asks for the moment is the palette's one line (`workspace/send_later.rs`).

use super::foot_card::{FootCard, Sign, Way};
use super::thread_card::Row;
use super::unsent::{Looked, file_mark, preview};
use super::view_draft::with_indent;
use super::*;
use crate::later_kept::{self, Claim};
use crate::send_later::{self, Basis, Book, Fault, Held, Later, Look, Place, Rights, State, TooLate, Which};
use crate::send_policy::{self, Facts, Origin, Who};
use crate::session::Attempt;
use crate::vendors::power::{self, Level};
use crate::zone::Zone;
use gpui_kit::component::menu::ContextMenuExt as _;

/// The line of the menu of the Send button.
const SEND_LATER: &str = tr_const!("Send later\u{2026}");
const HELD: &str = tr_const!("Message for later was held");
const MAY_HAVE_GONE: &str = tr_const!("Message for later may have been sent");
const CANCEL: &str = tr_const!("Cancel");
const EDIT: &str = tr_const!("Edit");
const SEND_NOW: &str = tr_const!("Send now");
const ONE_ONLY: &str = tr_const!("This Thread has a message for later already: edit or cancel it first.");
const NO_CONVERSATION: &str = tr_const!("A message for later goes to a Thread that has begun: send its first message now.");
const WRITE_FIRST: &str = tr_const!("Write the message first, then choose when it goes.");
const COMMAND: &str = tr_const!("A command is run now. Only a message can be set for later.");
const CHANGING: &str = tr_const!("Finish changing the message first.");
const TOO_LATE: &str = tr_const!("It was being sent at that moment.");

/// The model and the mode that a Thread says, by the ids the agent gave them (the settings that are the model and the mode, as the server reads them).
const MODE_ID: usize = 64;

/// What the view keeps of the message that waits.
#[derive(Default)]
pub(super) struct Kept {
    book: Book,
    /// How often the book had changed when the file was last written.
    saved: u64,
    /// Storage belongs to the message even if a restart changes the folder's draft owner.
    message_keys: Vec<String>,
    /// The keys whose files were read for this Thread.
    read: Vec<String>,
    /// The pane and the session that the keys were last made for: they are asked for again only when one changed.
    keyed: Option<(u32, String)>,
    /// What tells, from one look to the next, that the computer slept or came back (`send_later::Wakes`).
    wakes: send_later::Wakes,
}

/// What the Thread is at a look, as the rules ask it (`send_later::Look`).
struct Now {
    who: Who,
    model: String,
    rights: Rights,
    facts: Facts,
    plan: Option<crate::limits::Limits>,
}

/// The id of the mode that the Thread says it is in, by its id or its category, as the server reads it for the cap on a helper's power.
fn mode_of(log: &chat::ChatLog) -> Option<&str> {
    log.settings.iter().find(|item| item.id == "mode" || item.category == "mode").map(|item| item.current.as_str()).filter(|id| !id.is_empty() && id.len() <= MODE_ID)
}

/// The id of the model that the Thread says it runs.
fn model_of(log: &chat::ChatLog) -> String {
    log.settings.iter().find(|item| item.id == "model" || item.category == "model").map(|item| item.current.clone()).unwrap_or_default()
}

/// The word that a reading of what the agent may do without asking is kept by.
fn level_word(level: Level) -> &'static str {
    match level {
        Level::Unknown => "unknown",
        Level::Safe => "safe",
        Level::Edits => "edits",
        Level::Full => "full",
    }
}

/// The name of a file without the folders before it, for the line that says which file is meant.
fn file_name(path: &str) -> &str {
    std::path::Path::new(path).file_name().and_then(|name| name.to_str()).unwrap_or(path)
}

/// The name of a window of the plan, in the words the person reads.
fn window_words(which: Which) -> String {
    match which {
        Which::Five => tr!("5-hour"),
        Which::Week => tr!("weekly"),
        Which::Month => tr!("monthly"),
    }
    .to_string()
}

/// A moment, in the clock of this computer, with its zone.
fn when_words(at: i64) -> String {
    Zone::local().show(at)
}

/// What a reason that a message was held says, as a sentence.
fn held_words(why: &Held) -> String {
    match why {
        Held::Overdue => tr!("Its moment came while this window was not looking: the computer slept or the window was closed.").to_string(),
        Held::Moved { place } => match place {
            Place::Computer => tr!("This Thread runs on another computer now."),
            Place::Folder => tr!("This Thread works in another folder now."),
            Place::Agent => tr!("This Thread has another agent now."),
            Place::Account => tr!("This Thread is signed in to another account now."),
            Place::Conversation => tr!("This Thread has begun again, with a new session."),
        }
        .to_string(),
        Held::Model => tr!("The model is not the one it was written for.").to_string(),
        Held::Rights => tr!("What the agent may do without asking has changed.").to_string(),
        Held::File { path, gone: true } => tr_f!("A file that went with it is gone: {name}", name = file_name(path)),
        Held::File { path, gone: false } => tr_f!("A file that went with it has changed: {name}", name = file_name(path)),
        Held::Limit { until: Some(at) } => tr_f!("The plan is full until {when}.", when = when_words(*at)),
        Held::Limit { until: None } => tr!("The plan is full.").to_string(),
        Held::Reset { now: Some(at) } => tr_f!("The limit now resets at {when}, not when this was set.", when = when_words(*at)),
        Held::Reset { now: None } => tr!("The agent does not say when its limit resets any more.").to_string(),
        Held::NotUp => tr!("The agent is not running.").to_string(),
        Held::Asking => tr!("The agent is waiting for an answer.").to_string(),
        Held::Budget => tr!("The budget of the Task stops what is said.").to_string(),
        Held::NotTaken => tr!("The connection broke before it left.").to_string(),
        Held::Unknown => tr!("The window closed while it was being sent. Sending it again could do the work twice.").to_string(),
    }
}

/// What a moment that could not be taken says, as a sentence to ask for it again.
pub(crate) fn fault_words(fault: &Fault) -> String {
    match fault {
        Fault::Empty | Fault::Unreadable => tr!("That is not a time I can read").to_string(),
        Fault::NotAhead => tr!("That moment has passed or is too close").to_string(),
        Fault::TooFar => tr!("That is more than two weeks ahead").to_string(),
        Fault::NoReset => tr!("The agent has not said when its limit resets").to_string(),
        Fault::AlreadyOne => tr!(ONE_ONLY).to_string(),
    }
}

impl ChatView {
    // ---- the file --------------------------------------------------------------------------------------------------------

    /// The message is written under every key that the Thread's draft is, and the file of a key that holds nothing of the book's is let go of.
    pub(super) fn later_save_now(&mut self, cx: &mut Context<Self>) {
        self.later_adopt(cx);
        let Some(state) = crate::scrollsave::draft_state_dir() else { return };
        if self.at_time.message_keys.is_empty() {
            self.at_time.message_keys = self.draft_keys_all(cx);
        }
        if self.at_time.message_keys.is_empty() {
            return;
        }
        let terminal = self.terminal.read(cx);
        draft_owner::message_keys(
            &state, &mut self.at_time.message_keys, terminal.session(), terminal.draft_scope().is_some(), !self.at_time.book.is_empty(),
        );
        if self.at_time.message_keys.is_empty() { return }
        if later_kept::write_in(&state, &self.at_time.message_keys, self.at_time.book.item()).is_ok() {
            if self.at_time.book.is_empty() {
                self.at_time.message_keys.clear();
            }
            self.at_time.saved = self.at_time.book.rev();
        }
    }

    /// Writes the book when it has changed since it was last written.
    fn later_keep(&mut self, cx: &mut Context<Self>) {
        if self.at_time.book.rev() != self.at_time.saved {
            self.later_save_now(cx);
        }
    }

    /// What the file of a window before this one left under this Thread's keys is taken into the book, once for each key: when the keys are first known and when the pane or the session changes
    /// (the session's key is known a little after the pane's). A Thread that does not know its conversation yet takes nothing and marks no key as read: a restart gives the panes their numbers again, so the key of
    /// its pane may still hold what another Thread left (`carry_drafts_of_a_restart` moves the files, whole or not at all, so where the system refused it they are where they were), and nothing yet says whose a message is. What is under its
    /// keys is looked at when the conversation is said, with the key of the session among them, and a message that was set in another conversation is not taken.
    pub(super) fn later_adopt(&mut self, cx: &mut Context<Self>) {
        let stale = {
            let terminal = self.terminal.read(cx);
            let session = terminal.session().unwrap_or_default();
            self.at_time.keyed.as_ref().is_none_or(|(pane, was)| *pane != terminal.pane_id() || was != session)
        };
        if !stale || self.awaiting_remote_account(cx) {
            return;
        }
        let (pane, session) = {
            let terminal = self.terminal.read(cx);
            (terminal.pane_id(), terminal.session().unwrap_or_default().to_string())
        };
        self.at_time.keyed = Some((pane, session.clone()));
        if session.is_empty() {
            return;
        }
        let Some(state) = crate::scrollsave::draft_state_dir() else { return };
        let keys = self.draft_keys_all(cx);
        let fresh: Vec<String> = keys.iter().filter(|key| !self.at_time.read.contains(key)).cloned().collect();
        let mut found: Vec<Later> = Vec::new();
        for key in &fresh {
            found.extend(later_kept::read_in(&state, std::slice::from_ref(key)));
        }
        self.at_time.read.extend(fresh);
        // What was set in another conversation of this pane is that conversation's: it stays in its own file and is not taken here.
        found.retain(|later| later.who.session.as_deref().is_none_or(|set| set == session));
        if !found.is_empty() && self.at_time.book.is_empty() {
            self.at_time.message_keys = keys;
            self.at_time.book.adopt(found);
            cx.notify();
        }
    }

    /// What was left by an earlier window is taken in and the file is written when the book changed. Asked from `sync`, where what the log is told lands.
    pub(super) fn later_follow(&mut self, cx: &mut Context<Self>) {
        self.later_adopt(cx);
        self.later_keep(cx);
    }

    // ---- what the Thread is ----------------------------------------------------------------------------------------------

    /// What the Thread says now of whether it can be spoken to: the facts of `send_policy`, and that the agent is not being started again, woken or still to be given the options that were picked
    /// (what is said waits for those as it waits for an agent that is not up).
    fn later_facts(&self, cx: &App) -> Facts {
        let mut facts = self.send_facts_of(cx);
        let terminal = self.terminal.read(cx);
        facts.up = facts.up && !self.restarting && !terminal.picks_wait && !terminal.pointer_waits && !terminal.chat().is_some_and(|log| log.waking);
        facts
    }

    /// The Thread as the rules read it at a look.
    fn later_now(&self, cx: &App) -> Now {
        let who = self.who_now(cx);
        let facts = self.later_facts(cx);
        let terminal = self.terminal.read(cx);
        let log = terminal.chat();
        let level = match (terminal.chat_command(), log) {
            (Some(line), Some(log)) => power::level_now_by(line, mode_of(log)),
            _ => Level::Unknown,
        };
        // Native omp does not report a session mode. Its effective config can change without a new session.
        let rights = if self.approval_is_ours(cx) {
            match self.confirmed_approval(cx) {
                Some(value) => Rights {
                    mode: format!("{}={value}", omp_approval::ID),
                    level: level_word(level.join(crate::vendors::omp::approval_level(value))).to_string(),
                },
                None => Rights::unconfirmed(),
            }
        } else {
            Rights { mode: log.and_then(mode_of).unwrap_or_default().to_string(), level: level_word(level).to_string() }
        };
        // What the agent told is of the account in use: a Thread that runs on another has no plan of its own told, so no reset is offered, set for or waited on from the other's (`limits::shown_on`).
        let plan = log.and_then(|log| crate::limits::shown_on(&log.who, log.account_told()));
        Now { who, model: log.map(model_of).unwrap_or_default(), rights, facts, plan }
    }

    /// The reset of a window of the plan that the agent told for the account that the Thread runs on, which a message may be set for: none where it tells none, where the Thread is not one that has a plan
    /// told, or where it runs on another account than the one in use.
    pub(crate) fn later_reset(&self, now: i64, cx: &App) -> Option<(Which, i64)> {
        let plan = self.later_now(cx).plan?;
        send_later::reset_offer(&plan, now)
    }

    // ---- setting, editing, cancelling ------------------------------------------------------------------------------------

    /// What stops the words of the field from being set for a later moment, in words, or none: the Thread has one already, the field holds nothing, a command is no message, or the Thread has no
    /// conversation yet for the message to go to.
    pub(crate) fn later_refusal(&self, cx: &App) -> Option<String> {
        if !self.at_time.book.is_empty() {
            return Some(tr!(ONE_ONLY).to_string());
        }
        if self.edit_session.is_some() {
            return Some(tr!(CHANGING).to_string());
        }
        let value = self.composer.read(cx).value();
        let text = value.trim();
        if text.is_empty() && self.files.is_empty() {
            return Some(tr!(WRITE_FIRST).to_string());
        }
        if text.starts_with(['/', '!', '#']) {
            return Some(tr!(COMMAND).to_string());
        }
        let has_conversation = self.terminal.read(cx).chat().is_some_and(|log| !log.agentless && log.session.is_some());
        if !has_conversation {
            return Some(tr!(NO_CONVERSATION).to_string());
        }
        // A file that was not there when the draft came back is in the field still: a message that is set for later does not go without it either (`draft_missing`).
        self.first_refusal()
    }

    /// The line under the palette's question for the moment: the zone the time is read in, a few ways to say it, and the reset that the agent told where it told one.
    pub(crate) fn later_hint(&self, now: i64, cx: &App) -> String {
        let zone = Zone::local();
        let way = tr_f!("Time in {zone}: 18:40, tomorrow 09:00, 2026-12-18 09:00 or in 2h", zone = zone.name());
        match self.later_reset(now, cx) {
            Some((which, at)) => format!("{way}. {}", tr_f!("reset: the {window} limit resets {when}", window = window_words(which), when = zone.show(at))),
            None => way,
        }
    }

    /// The words of the field (and its files) are set to go at the moment that `words` says: read in the zone of this computer, as the clock or as the reset that the agent told. The field is emptied as
    /// it is by a send, and the draft that was put aside comes back. What cannot be set is told in words to ask again with.
    pub(crate) fn later_choose(&mut self, words: &str, now: i64, window: &mut Window, cx: &mut Context<Self>) -> Result<Option<send_later::Note>, String> {
        if let Some(why) = self.later_refusal(cx) {
            return Err(why);
        }
        let zone = Zone::local();
        let thread = self.later_now(cx);
        let chosen = send_later::choose(words, now, &zone, thread.plan.as_ref(), &thread.who.account).map_err(|fault| fault_words(&fault))?;
        let (text, chips) = {
            let field = self.composer.read(cx);
            (field.value().to_string(), prompt_chips::kept(field.tokens(), 0))
        };
        let files: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
        let (words, chips) = scheduled_prompt(&text, chips);
        let later = Later {
            id: send_policy::new_id(),
            due: chosen.due,
            basis: chosen.basis,
            words,
            chips,
            files: files.iter().map(|path| file_mark(path)).collect(),
            who: thread.who,
            model: thread.model,
            rights: thread.rights,
            made: now,
            state: State::Waiting,
        };
        self.at_time.book.set(later).map_err(|fault| fault_words(&fault))?;
        self.at_time.message_keys = self.draft_keys_all(cx);
        // The words stay for the arrow of the field, as those of a message that was said do, so that what is cancelled is never lost.
        self.files.clear();
        self.detached.clear();
        self.pasted = None;
        self.taken_paste = None;
        self.path_offers.clear();
        self.recall.push(text.trim(), &files);
        let field = self.composer.read(cx);
        self.recall.keep(field.value().as_ref(), prompt_chips::kept(field.tokens(), 0));
        self.clear_field(window, cx);
        self.sync(cx);
        self.empty = true;
        self.stash_bring(window, cx);
        self.later_save_now(cx);
        cx.notify();
        Ok(chosen.note)
    }

    /// The other window can replace a message even while its card is held here. Check before changing
    /// the field, clearing the file or releasing a claim, just as the clock does before a scheduled send.
    fn later_current(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        if self.at_time.book.item().is_none_or(|later| later.id != id) {
            return false;
        }
        if self.later_overtaken() {
            self.later_let_go_of_copy(cx);
            return false;
        }
        true
    }

    /// `Cancel`: the message is let go of (its words stay in the arrow's history). Where it was being handed to the line a moment before, it is too late, and the Thread says so.
    pub(super) fn later_cancel(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.later_current(id, cx) {
            return;
        }
        match self.at_time.book.cancel(id) {
            Ok(_) => {
                self.later_save_now(cx);
                cx.notify();
            }
            Err(TooLate::Sending) => self.terminal.update(cx, |terminal, cx| terminal.note(tr!(TOO_LATE), cx)),
            Err(TooLate::Gone) => {}
        }
    }

    /// `Edit`: the message goes at the END of the field, after what is written there, with its chips and files, and is no longer set. Nothing is sent. The book and its file let go of the message only
    /// once the field has it (`put_words_in_field`): where a file's folder does not answer, or the files of the field leave no room for the message's, the Thread says so, the field is not touched, and the
    /// message stays as it was with every file, to be edited again when the folder is back or room is made.
    pub(super) fn later_edit(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.later_current(id, cx) {
            return;
        }
        let Some(later) = self.at_time.book.item().filter(|later| later.id == id).cloned() else { return };
        if later.is_sending() {
            self.terminal.update(cx, |terminal, cx| terminal.note(tr!(TOO_LATE), cx));
            return;
        }
        let files: Vec<String> = later.files.iter().map(|file| file.path.clone()).collect();
        if !self.put_words_in_field(&later.words, &later.chips, &files, window, cx) {
            return;
        }
        if self.at_time.book.take(id).is_ok() {
            self.later_save_now(cx);
        }
    }

    /// Never compare a remote agent with the account store on this machine.
    fn later_account_moved(&self, fresh: bool, cx: &App) -> bool {
        self.local && self.draft_machine(cx).is_empty() && crate::workspace::Workspace::account_moved_for_send(self.terminal.read(cx), fresh)
    }

    /// Whether the card of a held message offers `Send now`: every check of `send_policy::may_say_again` is made again, against the Thread as it is. This is asked at every frame, so the files are asked of the
    /// disk on threads of their own and waited for a blink (`unsent::Looked`): a folder that does not answer holds back its own files for that blink and never the frame, and a file in it stands as it was
    /// written, which is no word against the message. The press on `Send now` asks again, and waits longer (`later_say_now`).
    pub(super) fn later_may_say(&self, later: &Later, cx: &App) -> bool {
        if self.later_account_moved(false, cx) {
            return false;
        }
        let looked = Looked::of(&later.files, "later", crate::stuck_disk::patience());
        send_policy::may_say_again(&later.who, &self.who_now(cx), self.later_facts(cx), &later.files, |path| looked.stat(path)).is_ok()
    }

    /// `Send now` on a held message: it goes if the Thread is the one it was written for and can be spoken to, as the person's own press, and not otherwise. What an earlier run left of its claim is the
    /// person's to settle, and this press settles it.
    pub(super) fn later_say_now(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.later_current(id, cx) {
            return;
        }
        let now = crate::limits::now();
        let Some(later) = self.at_time.book.item().filter(|later| later.id == id).cloned() else { return };
        // The files are asked again at the press, and a press waits longer than a frame does (`stuck_disk::patience_asked`). A file whose folder does not answer then is not known to be there as it was, so the
        // message is not said (it would not be known to be the message): the Thread says which file is not answering, and the card stays with the message in it.
        let looked = Looked::of(&later.files, "later-asked", crate::stuck_disk::patience_asked());
        if let Some(path) = looked.silent() {
            let words = tr_f!("{shown} is not answering.", shown = file_name(path));
            self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
            cx.notify();
            return;
        }
        if self.later_account_moved(true, cx)
            || send_policy::may_say_again(&later.who, &self.who_now(cx), self.later_facts(cx), &later.files, |path| looked.stat(path)).is_err()
        {
            cx.notify();
            return;
        }
        if let Some(later) = self.at_time.book.say_now(id, now) {
            if let Some(state) = crate::scrollsave::draft_state_dir() {
                later_kept::release(&state, id);
            }
            self.later_dispatch(later, now, cx);
        }
    }

    // ---- the moment ------------------------------------------------------------------------------------------------------

    /// A look at the message that waits, from the window's tick. `now` is the clock of the limits (`limits::now`), which a script holds still. A message whose moment has not come is left alone (the look
    /// is remembered: the next one tells whether the window went quiet across the moment); one whose moment has come is asked again and goes, or is held. A computer that slept, or came back after its link
    /// was lost, between this look and the one before is told to the book at every look (`send_later::Wakes`): a sleep that was too short for the look to show it holds a message that came due across it too.
    /// Only the returns of the Thread's own Computer count (`returns::back_for`): this Mac's wake and the coming back of that Computer's own link. Another Computer's link that came back was no sleep of this one, so
    /// the message of a Thread that never lost its line goes once, on time, whoever rejoined around its moment, and the Thread of the Computer that did rejoin asks for the person's word first.
    pub(crate) fn later_look(&mut self, now: i64, cx: &mut Context<Self>) {
        self.later_adopt(cx);
        if self.at_time.book.is_empty() {
            return;
        }
        let whose = self.draft_machine(cx);
        let returns = crate::returns::back_for(&whose).map_or(0, |back| back.number);
        if self.at_time.wakes.look(std::time::SystemTime::now(), std::time::Instant::now(), returns) {
            self.at_time.book.woke();
        }
        let due = self.at_time.book.item().is_some_and(|later| later.is_waiting() && now >= later.due);
        if !due {
            self.at_time.book.saw(now);
            return;
        }
        if self.later_overtaken() {
            self.later_let_go_of_copy(cx);
            return;
        }
        let thread = self.later_now(cx);
        let rev = self.at_time.book.rev();
        // The tick of the window asks the files as a frame does: on threads of their own, a blink for each folder (`unsent::Looked`). A folder that does not answer holds back its own files for that blink and not the
        // window, and a file in it stands as it was written: it is neither gone nor changed, so the message is neither held for it nor dropped, and what the others say still decides.
        let files = self.at_time.book.item().map(|later| later.files.clone()).unwrap_or_default();
        let looked = Looked::of(&files, "later-due", crate::stuck_disk::patience());
        let account_moved = self.later_account_moved(true, cx);
        let look = Look { now, who: &thread.who, model: &thread.model, rights: &thread.rights, facts: thread.facts, plan: thread.plan.as_ref(), account_moved };
        match self.at_time.book.look(&look, |path| looked.stat(path)) {
            Some(later) => self.later_dispatch(later, now, cx),
            None if self.at_time.book.rev() != rev => {
                self.later_save_now(cx);
                cx.notify();
            }
            None => {}
        }
    }

    /// Whether another window has dealt with the message that waits here since this one wrote it: the file under every key of this Thread held it, and holds nothing of it now, so it was cancelled, taken back to
    /// be changed or said there. Where this window's own last write did not reach the disk (`later_save_now`) there is no file to look for, and the message is this window's alone.
    fn later_overtaken(&self) -> bool {
        let (Some(state), Some(later)) = (crate::scrollsave::draft_state_dir(), self.at_time.book.item()) else { return false };
        if self.at_time.saved != self.at_time.book.rev() {
            return false;
        }
        self.at_time.message_keys.iter().all(|key| !later_kept::read_in(&state, std::slice::from_ref(key)).iter().any(|found| found.id == later.id))
    }

    /// The copy of a message that another window dealt with (`later_overtaken`) goes without a word, and nothing is said from it. Nothing is written either: the file is that window's, and what it holds now (a
    /// message that was set after the cancel) is taken in as a window that has just begun takes it.
    fn later_let_go_of_copy(&mut self, cx: &mut Context<Self>) {
        self.at_time.book.overtaken();
        self.at_time.message_keys.clear();
        self.at_time.saved = self.at_time.book.rev();
        self.at_time.read.clear();
        self.at_time.keyed = None;
        self.later_adopt(cx);
        // A replacement still waiting on disk is already saved. A second press must check it too.
        if self.at_time.book.item().is_some_and(Later::is_waiting) {
            self.at_time.saved = self.at_time.book.rev();
        }
        cx.notify();
    }

    /// The message is handed to the line. Two windows may hold the same message: the one that makes its claim first says it, and the other finds it taken and holds it. The file has `Sending` BEFORE the
    /// line is asked, so a window that ends in between leaves a message that is held as one that may have gone, and is never said again by itself. A claim stays once the line took the message (a window
    /// that holds a copy finds it taken); where the line refused, the message never left and its claim is let go of.
    fn later_dispatch(&mut self, later: Later, now: i64, cx: &mut Context<Self>) {
        let state = crate::scrollsave::draft_state_dir();
        if let Some(state) = &state
            && later_kept::claim(state, &later.id) == Claim::Lost
        {
            self.at_time.book.taken_elsewhere(&later.id, now);
            self.later_save_now(cx);
            cx.notify();
            return;
        }
        self.later_save_now(cx);
        let said = self.later_hand_over(&later, cx);
        if said {
            self.at_time.book.said(&later.id);
        } else {
            self.at_time.book.refused(&later.id, now);
            if let Some(state) = &state {
                later_kept::release(state, &later.id);
            }
        }
        self.later_save_now(cx);
        cx.notify();
    }

    /// The message goes to the agent as one that was typed does: after the words that wait for the agent to be up, behind a turn that is at work (a message that comes in the middle of one waits in the
    /// queue; it never steers), and the book of the messages that were said follows it from here (`keep_request`). Whether the line took it; where it did not, nothing of it was left behind.
    fn later_hand_over(&mut self, later: &Later, cx: &mut Context<Self>) -> bool {
        let files: Vec<String> = later.files.iter().map(|file| file.path.clone()).collect();
        self.take_up_the_pointer(cx);
        let saved_prelude = self.restart_prelude.clone();
        let outbound = crate::chat_restart::take_prelude(&mut self.restart_prelude, &later.words);
        let attempt = Attempt::next();
        let items_before = self.terminal.read(cx).chat().map_or(0, |log| log.items.len());
        let waits = self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || waiting_at_end(log) > 0);
        self.keep_request(Origin::Typed, attempt, later.words.clone(), later.chips.clone(), files.clone(), 0, cx);
        if !self.tell_followed(&chat::Input::Say { text: outbound, files }, attempt, cx) {
            self.let_go_of_request(attempt, cx);
            self.restart_prelude = saved_prelude;
            return false;
        }
        let from_end = !self.list.read(cx).is_scrolled_up();
        self.rest.latest.sent(from_end, waits, items_before);
        self.rest.top.sent(waits, items_before);
        self.sync(cx);
        true
    }

    // ---- what stands over the field --------------------------------------------------------------------------------------

    /// The first line of the message that waits and, where it was set for a reset, which one: the words of the card's rows, which the two cards name apart (a name stands for the controls whose names begin with it).
    fn later_rows(later: &Later, words: &'static str, reset: &'static str) -> Vec<Row> {
        let mut rows = vec![Row::new((words, 0)).sign(div()).name(preview(&later.words)).wraps().mark(words)];
        if let Basis::Reset { which, .. } = &later.basis {
            let said = tr_f!("Set for the reset of the {window} limit", window = window_words(*which));
            rows.push(Row::new((reset, 0)).sign(div()).quiet().name(said).wraps().mark(reset));
        }
        rows
    }

    /// The line over the field that says when the message goes, with `Cancel` and `Edit`. It TELLS and asks nothing, and stands nearest the field with what the person started and keeps; where a question
    /// stands, or nothing waits, it is not drawn.
    pub(super) fn later_waiting_strip(&mut self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named("chat-later-wait");
        let later = self.at_time.book.item().filter(|later| later.is_waiting())?.clone();
        if asking {
            return None;
        }
        let (cancel, edit) = (later.id.clone(), later.id.clone());
        let cancel_way = Way::new("chat-later-wait-cancel", tr!(CANCEL), cx.listener(move |this, _: &ClickEvent, _, cx| this.later_cancel(&cancel, cx)));
        let edit_way = Way::new("chat-later-wait-edit", tr!(EDIT), cx.listener(move |this, _: &ClickEvent, window, cx| this.later_edit(&edit, window, cx)));
        let title = tr_f!("Sends {when}", when = when_words(later.due));
        let rows = Self::later_rows(&later, "chat-later-wait-words", "chat-later-wait-reset");
        Some(FootCard::new(self.theme, "chat-later-wait", Sign::Info, title).rows(rows).frame_named("chat-later-wait-card").ways([cancel_way, edit_way.main()]).width(self.foot_width()).element())
    }

    /// The card over the field of a held message, in the place of the ones that ask the person: the sentence that says it was held, the first words of it, why, and what can be done. The main way is
    /// the one that does no harm: `Send now` where the message did not change what it was written for, and `Edit` where it may have been sent already.
    pub(super) fn later_strip(&mut self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named("chat-later-held");
        if asking {
            return None;
        }
        let (later, why) = {
            let later = self.at_time.book.item()?;
            (later.clone(), later.held()?.clone())
        };
        let may = self.later_may_say(&later, cx);
        let (cancel, edit, now) = (later.id.clone(), later.id.clone(), later.id.clone());
        let cancel_way = Way::new("chat-later-held-cancel", tr!(CANCEL), cx.listener(move |this, _: &ClickEvent, _, cx| this.later_cancel(&cancel, cx)));
        let edit_way = Way::new("chat-later-held-edit", tr!(EDIT), cx.listener(move |this, _: &ClickEvent, window, cx| this.later_edit(&edit, window, cx)));
        let say_way = may.then(|| Way::new("chat-later-held-now", tr!(SEND_NOW), cx.listener(move |this, _: &ClickEvent, _, cx| this.later_say_now(&now, cx))));
        let warned = why.may_have_gone();
        let ways = match say_way {
            Some(say_way) if !warned => vec![cancel_way, edit_way, say_way.main()],
            Some(say_way) => vec![cancel_way, say_way, edit_way.main()],
            None => vec![cancel_way, edit_way.main()],
        };
        let mut rows = Self::later_rows(&later, "chat-later-held-words", "chat-later-held-reset");
        rows.push(Row::new(("chat-later-held-said", 0)).sign(div()).quiet().name(held_words(&why)).wraps().mark("chat-later-held-body"));
        let title = if warned { tr!(MAY_HAVE_GONE) } else { tr!(HELD) };
        Some(FootCard::new(self.theme, "chat-later-held", Sign::Warn, title).rows(rows).frame_named("chat-later-held-card").ways(ways).width(self.foot_width()).element())
    }

    // ---- the way in ------------------------------------------------------------------------------------------------------

    /// `Send later…` was chosen on the Send button: the window asks for the moment.
    fn later_wanted(&mut self, cx: &mut Context<Self>) {
        cx.emit(ChatEvent::SendLater);
    }

    /// The Send button, with the menu of its right button: the one line `Send later…`, which asks the window for the moment and sends nothing (where the words cannot be set, the window says why).
    pub(super) fn send_with_menu(&self, send: impl IntoElement, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity().downgrade();
        div()
            .id("chat-send-menu")
            .flex_none()
            .context_menu(move |menu, _, _| {
                let view = view.clone();
                let row = crate::controls::menu_item(move |_, _| {
                    let words = div().id("chat-send-later").w_full().text_size(px(MENU_WORDS)).child(SharedString::from(tr!(SEND_LATER)));
                    named(words, || "chat-send-later".to_string())
                })
                .on_click(move |_, _, cx| {
                    view.update(cx, |this, cx| this.later_wanted(cx)).ok();
                });
                menu.item(row)
            })
            .child(send)
            .into_any_element()
    }

    /// The message that waits, for a test's look at it.
    #[cfg(test)]
    pub(crate) fn later_item(&self) -> Option<&Later> {
        self.at_time.book.item()
    }
}

/// Keep the byte ranges used by Edit and disconnect recovery relative to the stored message.
fn scheduled_prompt(text: &str, mut chips: Vec<crate::scrollsave::SavedChip>) -> (String, Vec<crate::scrollsave::SavedChip>) {
    let words = with_indent(text);
    let removed = text.trim_end().len() - words.len();
    chips.retain_mut(|chip| {
        if chip.start < removed || chip.end > removed + words.len() {
            return false;
        }
        chip.start -= removed;
        chip.end -= removed;
        true
    });
    (words, chips)
}

#[cfg(test)]
mod recovery_tests {
    use super::scheduled_prompt;
    use crate::scrollsave::SavedChip;

    #[test]
    fn scheduled_attachment_survives_leading_blank_lines_and_command_indent() {
        for text in ["\u{2003}\n  読む [file]  ", "  /ask [file]\n"] {
            let start = text.find("[file]").unwrap();
            let chip = SavedChip { start, end: start + 6, id: "attach:/a".into(), label: "a".into() };
            let (words, chips) = scheduled_prompt(text, vec![chip]);
            assert_eq!(&words[chips[0].start..chips[0].end], "[file]");
            assert_eq!(chips[0].id, "attach:/a");
        }
    }
}
