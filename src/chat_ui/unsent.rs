//! A message of the person's that the agent may not have, as the Thread keeps it, says so over the field and gives it back.
//!
//! The pane's book (`terminal::sends`) follows every message that the Thread said (typed, spoken, or put there by the assistant: ONE policy, `send_policy`) from the moment that it is handed to the
//! line until the Thread's rows show it, and this file is the view's half: it writes the book into a file of its own under each key that the Thread's draft is kept by (`sends_kept`), BEFORE the
//! line is asked (a window that ends between the hand-over and the server's answer leaves the record, and the field, emptied by the send, is not the only trace), reads it back in the next window,
//! asks the Thread's rows (counted, never read) what became of the messages that the file held, and puts ONE card over the field for the first that the agent may not have.
//!
//! The card is the family's (`foot_card.rs`, `Over::Unsent`): a warning, the sentence that says what is known, the first words of the message, and what can be done, each a press of the
//! person's: `Dismiss` lets it go; `Put in field` puts the words, the chips and the files at the END of the field (a blank line stands between them and what is written there, and the caret, the
//! selection and the draft stay where they were); `Send again` says the same words again, once: the record is replaced by the new attempt's (it carries how many times the words went), so a
//! second press finds nothing. A message that the line never took says so and is sent again plainly; one that may have arrived is warned of, and `Put in field` is its main way, so that the person reads it first.
//! The window sends nothing by itself, ever.
//!
//! What is checked at the card and again at the press (`send_policy::may_say_again`): it was said in THIS Thread (the same Computer, Folder, agent, account and conversation: a record that another Thread
//! left under the number of a pane is not counted against these rows, not shown and not touched), the agent is up, nothing waits to be answered, no budget stops the words, and every file that went with
//! it is still there and as it was (`Put in field` attaches the files that are, and the Thread says what attaching a file that is gone says). Where a check fails the card says why and does not offer the
//! press.
//!
//! THE HOOK for any road that says words to the agent for the person (the typed send, a spoken conversation, a request that the assistant makes for them, a future menu): it calls `keep_request`
//! with its `Origin` and the attempt that it is about to ask the line for BEFORE the line is asked (`Session::input_marked` with `Attempt::next()`), and `let_go_of_request` when the line refuses.
//! Nothing else: the file, the check of the rows after a restart, the card, the three presses and every check of identity are shared, and a road never offers its own retry.
//!
//! What this does not do, by design: it does not read the words of the Thread to guess (the rows are counted); it does not ask the agent's own history; it does not carry the brief that a restart
//! puts before the first message (`restart_prelude`: it went with the first try, and the words go again without it); and a message that begins with `/`, `!` or `#` is kept until the server read it and no
//! longer (the agent may show no row for it, and a row that never comes would be taken for a message that never arrived).

mod recovery;

use super::foot_card::{FootCard, Sign, Way};
use super::thread_card::Row;
use super::view_draft::with_indent;
use super::*;
use crate::scrollsave::SavedChip;
use crate::send_policy::{self, Facts, FileProblem, KeptFile, Origin, Refusal, Shown, Standing, Who};
use crate::sends_kept::{self, Kept};
use crate::session::Attempt;
use crate::stuck_disk::Seen;
use crate::terminal::{Sent, Trace};

/// How many letters of the message the card shows: the first line of it.
const PREVIEW: usize = 100;

/// The card's sentence for a message that never left the window.
const NOT_SENT: &str = tr_const!("Message not sent");
/// The card's sentence for a message that may not have reached the agent.
const MAY_NOT_HAVE_ARRIVED: &str = tr_const!("Message may not have arrived");
/// Under it, for a message that never left.
const NEVER_LEFT: &str = tr_const!("The connection broke before it left.");
/// Under it, for one that left and was not heard to have arrived.
const NOT_HEARD: &str = tr_const!("The connection broke before the agent was heard to have it. Sending it again could do the work twice.");
/// Under it, for one that a window before this one sent.
const WINDOW_CLOSED: &str = tr_const!("The window closed before it was known to have arrived. Sending it again could do the work twice.");
/// Added when the Thread was gone back to and the agent could not tell what was said in it before: the rows cannot say whether this one is among them.
const NOT_LOADED: &str = tr_const!("The earlier messages of this Thread could not be loaded, so this cannot be checked.");
/// Added when the agent is not up.
const AGENT_NOT_UP: &str = tr_const!("The agent is not running.");
/// Added when the budget of the Task stops what is said.
const BUDGET_STOPS: &str = tr_const!("The budget of the Task stops what is said.");
/// The three presses.
const DISMISS: &str = tr_const!("Dismiss");
const PUT_IN_FIELD: &str = tr_const!("Put in field");
const SEND_AGAIN: &str = tr_const!("Send again");

/// What the view keeps of the book's file.
#[derive(Default)]
pub(super) struct Unsent {
    /// How often the book had changed when the file was last written.
    saved: u64,
    /// The keys whose files were read for this Thread.
    read: Vec<String>,
    /// A pane can keep its number and session while its project or account changes.
    keyed: Option<(u32, String, Option<String>, Who)>,
    /// What the Thread's rows and the book were at the last look: the rows are asked again only when one of them moved.
    looked: recovery::LastLook,
}

/// What the file of a message says about a file that went with it, from the disk as it is now: its size and its time, or none where it is not there.
pub(super) fn file_now(path: &str) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(path).ok().filter(std::fs::Metadata::is_file)?;
    let modified = meta.modified().ok().and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |since| since.as_secs());
    Some((meta.len(), modified))
}

/// `file_now`, asked of the disk on a thread of its own and waited for `patience` (`stuck_disk::seen_in`): a file in a folder that does not answer is `Silent`, which is no file that is gone and none that has changed.
/// `kind` says who asks: a frame that draws the card, a send, or a press each has a place of its own, so that a question that a frame left out for a slow folder does not turn the press away.
fn file_seen(kind: &str, path: &str, patience: std::time::Duration) -> Seen {
    let asked = path.to_string();
    crate::stuck_disk::seen_in(kind, std::path::Path::new(path), patience, move || file_now(&asked))
}

/// What a file is, to tell it from another file at the same path later. A file whose folder did not answer in a blink is marked as one that was not known (`KeptFile`: no size and no time): the message goes
/// out all the same, and only the place of the file is asked of it later.
pub(super) fn file_mark(path: &str) -> KeptFile {
    let (size, modified) = match file_seen("mark", path, crate::stuck_disk::patience()) {
        Seen::There { size, modified } => (size, modified),
        Seen::Gone | Seen::Silent => (0, 0),
    };
    KeptFile { path: path.to_string(), size, modified }
}

/// What the disk says now of each file that went with a message, asked one by one, each under the folder that holds it: a folder that does not answer holds back its own files for a blink and not the files of another.
pub(super) struct Looked<'a> {
    marks: &'a [KeptFile],
    /// The answer for each of `marks`, in their order.
    seen: Vec<Seen>,
}

impl<'a> Looked<'a> {
    /// Each of `marks` asked of the disk for a look of `kind` (`file_seen`), waiting `patience` for it.
    pub(super) fn of(marks: &'a [KeptFile], kind: &str, patience: std::time::Duration) -> Self {
        Looked { marks, seen: marks.iter().map(|mark| file_seen(kind, &mark.path, patience)).collect() }
    }

    /// What `send_policy::files_problem` asks of the disk: the size and the time of the file at `path`, or none where the disk said that no file lies there. A file whose folder did not answer stands as it was marked:
    /// a folder that is silent is no reason to say that a file is gone or has changed (`silent` says which did not answer).
    pub(super) fn stat(&self, path: &str) -> Option<(u64, u64)> {
        let (mark, seen) = self.marks.iter().zip(&self.seen).find(|(mark, _)| mark.path == path)?;
        match *seen {
            Seen::There { size, modified } => Some((size, modified)),
            Seen::Gone => None,
            Seen::Silent => Some((mark.size, mark.modified)),
        }
    }

    /// The first file whose folder did not answer.
    pub(super) fn silent(&self) -> Option<&str> {
        self.marks.iter().zip(&self.seen).find(|(_, seen)| **seen == Seen::Silent).map(|(mark, _)| mark.path.as_str())
    }
}

/// How many messages of the person's the Thread shows that the agent has been told. The row that the window put for what was said before the agent was up is the window's own until the
/// agent tells it (and the agent's telling of it makes no second row): it says nothing of what the agent has, so it is no row of this count, for a message that waited is not taken up
/// because the window drew it.
fn told_users(log: &chat::ChatLog) -> usize {
    (log.items.sent_users() + log.items.queued_users()).saturating_sub(usize::from(log.early_row().is_some()))
}

/// The name of a file without the folders before it, for a card that says which file is meant.
fn file_name(path: &str) -> &str {
    std::path::Path::new(path).file_name().and_then(|name| name.to_str()).unwrap_or(path)
}

/// The first line of the words, cut at `PREVIEW` letters (a cut shows).
pub(super) fn preview(words: &str) -> String {
    let line = words.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    let head = crate::graphemes::head(line, PREVIEW);
    if head.len() < line.len() { format!("{head}\u{2026}") } else { head.to_string() }
}

/// The words of `more` after those of `text`, in the field's own way (`added`: a blank line between them where there are words), with the chips of both where they stand.
fn put_after(text: &str, chips: &[SavedChip], more: &str, more_chips: &[SavedChip]) -> (String, Vec<SavedChip>) {
    let tail = added(text, more);
    let offset = text.len() + (tail.len() - more.len());
    let mut chips = chips.to_vec();
    chips.extend(more_chips.iter().map(|chip| SavedChip { start: chip.start + offset, end: chip.end + offset, id: chip.id.clone(), label: chip.label.clone() }));
    (format!("{text}{tail}"), chips)
}

// A retry goes last because its row will follow any intervening messages.
fn replace_attempt<T>(records: &mut Vec<T>, id: &str, retry: T, key: fn(&T) -> &str) -> bool {
    let Some(index) = records.iter().position(|record| key(record) == id) else { return false };
    records.remove(index);
    records.push(retry);
    true
}

/// What the card says for one message: its sentence, the line under it and whether the plain press (`Send again`) stands.
struct Words {
    title: &'static str,
    under: String,
    again: bool,
    /// What the person is to read first: `Put in field` is the main way where the message may have arrived.
    warned: bool,
}

impl ChatView {
    /// The Thread that a message is said in, as the book and the file name it.
    pub(super) fn who_now(&self, cx: &App) -> Who {
        let host = self.draft_machine(cx);
        let terminal = self.terminal.read(cx);
        match terminal.chat() {
            Some(log) => {
                let target = log.target(&host, terminal.restarts());
                Who { host: target.host, project: target.project, agent: target.agent, account: target.account, session: target.session }
            }
            None => Who { host, ..Who::default() },
        }
    }

    /// The Thread's log where its rows are to be read, or none: the agent is not up (nor has it ended), the session is being replayed, or a sign-in goes on.
    pub(super) fn readable_log<'a>(&self, cx: &'a App) -> Option<&'a chat::ChatLog> {
        let log = self.terminal.read(cx).chat()?;
        if !(log.ready || log.over) || log.asleep || log.waking || log.login || self.states.read(cx).hides_the_list(cx) {
            return None;
        }
        Some(log)
    }

    /// What the Thread's rows show now, or none while they are not to be read (`readable_log`).
    fn shown_now(&self, cx: &App) -> Option<Shown> {
        let log = self.readable_log(cx)?;
        Some(Shown { users: told_users(log), ended: log.items.ended_users() })
    }

    /// A message is handed to the line (`attempt`): the book follows it and the file has it BEFORE the line is asked, so that a window that ends in between still has the words. The caller
    /// asks the line next, and takes the record back (`let_go_of_request`) when the line refuses.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn keep_request(&mut self, origin: Origin, attempt: Attempt, words: String, chips: Vec<SavedChip>, files: Vec<String>, again: u8, cx: &mut Context<Self>) {
        // What the file holds is read first: a file that was not read is never written over.
        self.sends_adopt(cx);
        let sent = self.request_record(origin, attempt, words, chips, files, again, cx);
        self.terminal.update(cx, |terminal, _| terminal.follow_send(sent));
        self.follow_standing(attempt, cx);
        self.sends_save_now(cx);
    }

    #[allow(clippy::too_many_arguments)]
    fn request_record(&self, origin: Origin, attempt: Attempt, words: String, chips: Vec<SavedChip>, files: Vec<String>, again: u8, cx: &App) -> Sent {
        let rows_before = self.terminal.read(cx).chat().map_or(0, told_users);
        let trace = Trace {
            id: send_policy::new_id(),
            origin,
            standing: Standing::Sending,
            rows_before,
            at: crate::scrollsave::now(),
            who: self.who_now(cx),
            again,
            marks: files.iter().map(|path| file_mark(path)).collect(),
            earlier: false,
            unchecked: false,
            call: None,
        };
        Sent::said(attempt, words, chips, files, trace)
    }

    /// The line refused the message of `attempt`: it never left, and its words are where they were (in the field, or in the card).
    pub(super) fn let_go_of_request(&mut self, attempt: Attempt, cx: &mut Context<Self>) {
        if self.terminal.update(cx, |terminal, _| terminal.unfollow_send(attempt)) {
            self.sends_save_now(cx);
        }
    }

    // A reconnect keeps the old rows while the new agent and account are
    // being declared. Neither those rows nor a stale card may claim a send.
    pub(super) fn send_owner_pending(&self, cx: &App) -> bool {
        self.terminal.read(cx).chat().is_some_and(|log| log.awaiting_declaration && !log.over) || self.awaiting_remote_account(cx)
    }

    /// The book is written under every key that the Thread's draft is, and the file of a key that holds nothing of the book's is let go of.
    pub(super) fn sends_save_now(&mut self, cx: &mut Context<Self>) {
        let _ = self.save_sends_checked(cx);
    }

    pub(crate) fn save_sends_checked(&mut self, cx: &mut Context<Self>) -> std::io::Result<()> {
        if self.send_owner_pending(cx) {
            // A pending owner must never write under the previous account's keys.
            return if self.terminal.read(cx).sends().rev() == self.unsent.saved {
                Ok(())
            } else {
                Err(std::io::ErrorKind::NotConnected.into())
            };
        }
        self.sends_adopt(cx);
        let Some(state) = crate::scrollsave::draft_state_dir() else { return Ok(()) };
        let mut keys = self.draft_keys_all(cx);
        let terminal = self.terminal.read(cx);
        let (rev, records) = {
            let sends = self.terminal.read(cx).sends();
            (sends.rev(), sends.records())
        };
        draft_owner::message_keys(&state, &mut keys, terminal.session(), terminal.draft_scope().is_some(), !records.is_empty());
        if keys.iter().any(|key| !key.is_empty()) {
            sends_kept::write_in(&state, &keys, &records)?;
            self.unsent.saved = rev;
        } else if !records.is_empty() {
            return Err(std::io::ErrorKind::NotConnected.into());
        }
        Ok(())
    }

    /// Writes the book when it has changed since it was last written.
    fn sends_keep(&mut self, cx: &mut Context<Self>) {
        if self.terminal.read(cx).sends().rev() != self.unsent.saved {
            self.sends_save_now(cx);
        }
    }

    /// What the file of a window before this one left under this Thread's keys is taken into the book, once for each key. Done when the keys are first known and when the pane or the
    /// session changes (the session's key is known a little after the pane's), and not otherwise.
    pub(super) fn sends_adopt(&mut self, cx: &mut Context<Self>) {
        let owner = self.who_now(cx);
        let stale = {
            let terminal = self.terminal.read(cx);
            let session = terminal.session().unwrap_or_default();
            self.unsent.keyed.as_ref().is_none_or(|(pane, was, scope, previous)| {
                previous != &owner || *pane != terminal.pane_id() || was != session || scope.as_deref() != terminal.draft_scope()
            })
        };
        if !stale || self.send_owner_pending(cx) {
            return;
        }
        let (pane, session, scope) = {
            let terminal = self.terminal.read(cx);
            (terminal.pane_id(), terminal.session().unwrap_or_default().to_string(), terminal.draft_scope().map(str::to_owned))
        };
        let Some(state) = crate::scrollsave::draft_state_dir() else { return };
        let keys = self.draft_keys_all(cx);
        if keys.is_empty() {
            return;
        }
        self.unsent.keyed = Some((pane, session.clone(), scope, owner));
        let fresh: Vec<String> = keys.into_iter().filter(|key| !self.unsent.read.contains(key)).collect();
        let mut records: Vec<Kept> = Vec::new();
        for key in &fresh {
            records.extend(sends_kept::read_in(&state, std::slice::from_ref(key)));
        }
        self.unsent.read.extend(fresh);
        // What was said in another conversation of this pane is that conversation's: it stays in its own file and is not taken here.
        records.retain(|record| session.is_empty() || record.who.session.as_deref().is_none_or(|said| said == session));
        records.sort_by_key(|record| record.at);
        if !records.is_empty() {
            self.terminal.update(cx, |terminal, _| terminal.sends_mut().adopt(records));
        }
    }

    /// What was written before is asked of the Thread's rows once they are to be read, and the file is written when the book changed. Asked from `sync`, where what the log is told lands.
    pub(super) fn sends_follow(&mut self, cx: &mut Context<Self>) {
        self.sends_adopt(cx);
        if self.terminal.read(cx).sends().needs_a_look() {
            self.sends_look(cx);
        }
        self.sends_keep(cx);
    }

    /// The rows are counted against the open messages of this Thread, when they are to be read and something moved since the last look.
    pub(super) fn sends_look(&mut self, cx: &mut Context<Self>) {
        if self.send_owner_pending(cx) {
            return;
        }
        let Some(shown) = self.shown_now(cx) else { return };
        let now = self.who_now(cx);
        if self.unsent.looked.unchanged(&now, shown, self.terminal.read(cx).sends().rev()) {
            return;
        }
        // What was said into a call is noted in the Thread, by the names of the rows that show it, before the book lets those messages go: the book has nothing of one afterwards, and a call that
        // ends before an agent's tool asks for something has no say in what the Thread was asked for (`ChatLog::spoken_turn`).
        let spoken = self.terminal.read(cx).sends().spoken_shown(shown, &now);
        if !spoken.is_empty() {
            self.terminal.update(cx, |terminal, _| terminal.keep_spoken_rows(&spoken));
            // And by which call said it, where the book knows: a call that is on takes its first words from its own, and the agent may tell the words of an earlier call after it began.
            let calls = self.terminal.read(cx).sends().spoken_calls_shown(shown, &now);
            self.terminal.update(cx, |terminal, _| terminal.keep_spoken_calls(&calls));
        }
        let changed = self.terminal.update(cx, |terminal, _| terminal.sends_mut().reconcile(shown, &now));
        self.unsent.looked.remember(now, shown, self.terminal.read(cx).sends().rev());
        if changed {
            cx.notify();
        }
    }

    /// What the card says of a message at this moment, and whether the plain press stands: every check of `may_say_again` is made, and what fails is said.
    fn unsent_said(&self, sent: &Sent, now: &Who, cx: &App) -> Words {
        let (title, mut under, warned) = match sent.trace.standing {
            Standing::NotSent => (tr!(NOT_SENT), tr!(NEVER_LEFT).to_string(), false),
            _ if sent.trace.earlier => (tr!(MAY_NOT_HAVE_ARRIVED), tr!(WINDOW_CLOSED).to_string(), true),
            _ => (tr!(MAY_NOT_HAVE_ARRIVED), tr!(NOT_HEARD).to_string(), true),
        };
        // A Thread that was gone back to without its earlier rows has none to count: what the card says is all that the window can say.
        if sent.trace.earlier && self.terminal.read(cx).chat().is_some_and(|log| log.resumed.is_some_and(|(loaded, _)| !loaded)) {
            under = format!("{under} {}", tr!(NOT_LOADED));
        }
        let facts = self.send_facts_of(cx);
        let mut again = !warned && self.retry_link_ready(false, cx);
        // The files that went with it are asked of the disk on threads of their own and waited for a blink, at every frame that draws the card: a folder that does not answer holds no frame. A file that it keeps
        // stands as it was marked, and the press asks again and says so where the folder still does not answer (`unsent_say_again`).
        let looked = Looked::of(&sent.trace.marks, "unsent", crate::stuck_disk::patience());
        match send_policy::may_say_again(&sent.trace.who, now, facts, &sent.trace.marks, |path| looked.stat(path)) {
            Ok(()) => {}
            Err(Refusal::File(FileProblem::Missing(path))) => {
                again = false;
                under = format!("{under} {}", tr_f!("A file that went with it is gone: {name}", name = file_name(&path)));
            }
            Err(Refusal::File(FileProblem::Changed(path))) => {
                again = false;
                under = format!("{under} {}", tr_f!("A file that went with it has changed: {name}", name = file_name(&path)));
            }
            Err(Refusal::NotUp) => {
                again = false;
                under = format!("{under} {}", tr!(AGENT_NOT_UP));
            }
            Err(Refusal::Budget) => {
                again = false;
                under = format!("{under} {}", tr!(BUDGET_STOPS));
            }
            // A question has the place over the field and the card is not drawn; and a record of another Thread is not offered at all.
            Err(Refusal::Asking | Refusal::Moved(_)) => again = false,
        }
        Words { title, under, again, warned }
    }

    // The last ready event can outlive the connection. Keep the draft available while
    // the server is away, but do not offer a second delivery before it comes back.
    fn retry_link_ready(&self, fresh: bool, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        let declared = terminal.chat().is_some_and(|log| !log.asleep && !log.waking && !log.login);
        recovery::retry_ready(!terminal.lost && !terminal.reconnecting, declared && !self.send_owner_pending(cx), || {
            self.local && self.draft_machine(cx).is_empty() && crate::workspace::Workspace::account_moved_for_send(terminal, fresh)
        })
    }

    /// What the Thread says now of whether it can be spoken to.
    pub(super) fn send_facts_of(&self, cx: &App) -> Facts {
        let log = self.terminal.read(cx).chat();
        Facts {
            up: log.is_some_and(|log| log.ready && !log.over),
            asking: log.is_some_and(|log| log.asked().is_some()),
            budget_stops: self.words_wait(),
        }
    }

    /// The card over the field: the first message that the agent may not have, with the ways to deal with it. Nothing where a question stands, or nothing is offered.
    pub(super) fn unsent_strip(&mut self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named("chat-unsent");
        if asking || !self.terminal.read(cx).sends().is_offering() || self.recovery_pending(cx) {
            return None;
        }
        let now = self.who_now(cx);
        let (id, words, count, said) = {
            let sends = self.terminal.read(cx).sends();
            let offered = sends.offered(&now);
            let first = offered.first()?;
            (first.trace.id.clone(), first.words.clone(), offered.len(), self.unsent_said(first, &now, cx))
        };
        let theme = self.theme;
        let dismiss = id.clone();
        let back = id.clone();
        let again = id;
        // The main way, the last, is the one that cannot do harm: a message that never left is said again at once, and one that may have arrived is read again before it is.
        let dismiss_way = Way::new("chat-unsent-dismiss", tr!(DISMISS), cx.listener(move |this, _: &ClickEvent, _, cx| this.unsent_dismiss(&dismiss, cx)));
        let back_way = Way::new("chat-unsent-back", tr!(PUT_IN_FIELD), cx.listener(move |this, _: &ClickEvent, window, cx| this.unsent_put_back(&back, window, cx)));
        let again_way = said
            .again
            .then(|| Way::new("chat-unsent-again", tr!(SEND_AGAIN), cx.listener(move |this, _: &ClickEvent, window, cx| this.unsent_say_again(&again, window, cx))));
        let ways = match again_way {
            Some(again_way) if !said.warned => vec![dismiss_way, back_way, again_way.main()],
            Some(again_way) => vec![dismiss_way, again_way, back_way.main()],
            None => vec![dismiss_way, back_way.main()],
        };
        // The person's own words are what the message is known by: they stand on a row of their own, in the text's ink, and the sentence about it is under them in the quiet one.
        let words_row = Row::new(("chat-unsent-words", 0)).sign(div()).name(preview(&words)).wraps().mark("chat-unsent-words");
        let said_row = Row::new(("chat-unsent-said", 0)).sign(div()).quiet().name(said.under).wraps().mark("chat-unsent-body");
        let mut card = FootCard::new(theme, "chat-unsent", Sign::Warn, said.title).rows([words_row, said_row]).frame_named("chat-unsent-card").ways(ways).width(self.foot_width());
        if count > 1 {
            card = card.note(tr_f!("More after this one: {n}", n = count - 1));
        }
        Some(card.element())
    }

    /// `Dismiss`: the message is let go of.
    pub(super) fn unsent_dismiss(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.recovery_pending(cx) {
            return;
        }
        let now = self.who_now(cx);
        if !self.terminal.read(cx).sends().offered(&now).first().is_some_and(|sent| sent.trace.id == id) {
            return;
        }
        if self.terminal.update(cx, |terminal, _| terminal.sends_mut().take_by_id(id)).is_some() {
            self.sends_save_now(cx);
            cx.notify();
        }
    }

    /// `Put in field`: the message goes at the END of the field, after what is written there (a blank line between), with its chips; the caret, the selection and the files of the draft stay as they
    /// were; the files that went with the message are attached again as a person attaches them, and what is gone is told in the words that attaching a file that is gone has. Nothing is sent. The record is
    /// let go of once the field has the message: where a file's folder does not answer, or the files of the field leave no room for the message's, the field is not touched and the card stays, to be pressed
    /// again when the folder is back or room is made.
    pub(super) fn unsent_put_back(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.recovery_pending(cx) {
            return;
        }
        let now = self.who_now(cx);
        let Some(sent) = self.terminal.read(cx).sends().offered(&now).into_iter().next().filter(|sent| sent.trace.id == id).cloned() else { return };
        // Only a message of this Thread comes into its field: the same check as the card's.
        if send_policy::may_put_back(&sent.trace.who, &now).is_err() {
            return;
        }
        if !self.put_words_in_field(&sent.words, &sent.chips, &sent.files, window, cx) {
            return;
        }
        self.terminal.update(cx, |terminal, _| terminal.sends_mut().take_by_id(id));
        self.sends_save_now(cx);
    }

    /// Words, their chips and the paths of their files are put at the END of the field, after what is written there (a blank line between): the caret, the selection and the files of the draft stay as
    /// they were, and the files are attached again as a person attaches them (what is gone is told in the words that attaching a file that is gone has). Nothing is sent. A message that was
    /// let go of comes back this way (`Put in field`, `Edit` of a message that waits for a later moment, and the Up arrow of an empty field that brings a lost message back: there is nothing
    /// to put it after).
    ///
    /// Whether it was done. Attaching leaves a file out with a note where its folder does not answer (it is neither known to be there nor known to be gone) and where the field has no room for it, while
    /// the caller lets go of the only record that holds the file: so the files that the field does not hold yet are asked first (`why_the_files_cannot_come`), and where one cannot come the Thread says
    /// why, nothing is changed (not the field, the files, the draft or the caret) and the answer is no. The caller keeps what it holds and the person presses again when the folder is back, or has
    /// made room. What attaching refuses for good (a file that is gone, one that is too large, a picture that the agent does not take) is not waited for: it is told as attaching tells it and the rest comes.
    pub(super) fn put_words_in_field(&mut self, words: &str, chips: &[SavedChip], files: &[String], window: &mut Window, cx: &mut Context<Self>) -> bool {
        // Sending an active edit replaces its queued row. Never fold a
        // separately recovered request into that replacement.
        if self.edit_session.is_some() {
            self.terminal.update(cx, |terminal, cx| terminal.note(tr!("Finish editing before restoring another message."), cx));
            cx.notify();
            return false;
        }
        let fresh = self.fresh_files(files);
        if self.files_turned_away(&fresh, cx) {
            return false;
        }
        let (text, field_chips, selected) = {
            let field = self.composer.read(cx);
            (field.value().to_string(), prompt_chips::kept(field.tokens(), 0), field.selected_range())
        };
        let free = text.is_empty();
        let (text, chips) = if free { (words.to_string(), chips.to_vec()) } else { put_after(&text, &field_chips, words, chips) };
        self.composer.update(cx, |input, cx| {
            input.set_value(prompt_chips::restored(&text, &chips), window, cx);
            if free {
                input.set_cursor_position(end_of(&text), window, cx);
            } else {
                input.set_selected_range(selected, cx);
            }
        });
        if self.edit_session.is_none() && free {
            // What is in the field is no message of the history, and the offers that the field had are not for these words.
            self.recall.let_go();
        }
        self.empty = text.trim().is_empty();
        self.offering = None;
        self.draft_edited = true;
        let paths: Vec<PathBuf> = fresh.into_iter().map(PathBuf::from).collect();
        let existing = self.files.len();
        if !paths.is_empty() {
            self.attach(&paths, cx);
        }
        // A recovered message may be the only copy of a path. Keep a
        // removable card for each failed attachment before retiring it.
        for path in &paths {
            self.keep_missing(path.to_string_lossy().into_owned());
        }
        self.files[existing..].sort_by_key(|file| paths.iter().position(|path| path.as_path() == std::path::Path::new(&file.path)));
        self.draft_save_now(cx);
        self.focus.focus(window, cx);
        cx.notify();
        true
    }

    /// The paths among `files` that attaching would take: a file that the field holds is the field's own, and attaching skips it; the card of a file that was not there is no file, and the file is attached over it.
    pub(super) fn fresh_files<'a>(&self, files: &'a [String]) -> Vec<&'a String> {
        files.iter().filter(|path| !self.files.iter().any(|file| &file.path == *path && !self.is_missing(&file.path))).collect()
    }

    /// Whether a handoff of files (`fresh_files`) is turned away: one of them cannot come now (`why_the_files_cannot_come`), so the Thread says why and the answer is yes. The caller then changes nothing and
    /// keeps what it holds, as `put_words_in_field` does; the lost answer that its line keeps (`lost_restore`) asks the same before it lets go of the files.
    pub(super) fn files_turned_away(&mut self, fresh: &[&String], cx: &mut Context<Self>) -> bool {
        let Some(said) = self.why_the_files_cannot_come(fresh, cx) else { return false };
        self.terminal.update(cx, |terminal, cx| terminal.note(&said, cx));
        cx.notify();
        true
    }

    /// Why the files of a message cannot be attached now, when they cannot, in the Thread's words; none when attaching would leave out nothing that the person can mend. The first file whose folder does not
    /// answer is named (`metadata_in_time`); and where the files that attaching would take a place for are more than the field has room for (`MOST_FILES`), the ones past it are counted as attaching counts them.
    /// A file that is gone, one that is refused (too large, a picture that the agent does not take) and an element, which has a limit of its own, take no place here: attaching tells them in its own words.
    fn why_the_files_cannot_come(&self, fresh: &[&String], cx: &App) -> Option<String> {
        let (who, no_images) = self.terminal.read(cx).chat().map_or((String::new(), false), |log| (log.who.clone(), log.no_images));
        let dir = context_dir();
        let mut coming: usize = 0;
        for path in fresh {
            let file = Path::new(path.as_str());
            let meta = match metadata_in_time(file) {
                Ok(meta) => meta,
                Err(error) if error.kind() == std::io::ErrorKind::TimedOut => return Some(tr_f!("{shown} is not answering.", shown = file_name(path))),
                Err(_) => continue,
            };
            let takes_a_place = meta.is_file() && refusal_words("", meta.len(), no_images && is_picture(file), &who).is_none();
            if takes_a_place && !crate::browser::annotate::is_file(path, &dir) && !self.is_missing(path) {
                coming += 1;
            }
        }
        let over = coming.saturating_sub(MOST_FILES.saturating_sub(self.plain_files()));
        (over > 0).then(|| {
            tr_n!(
                over,
                "{shown} file was not attached: a message can carry up to {most} files",
                "{shown} files were not attached: a message can carry up to {most} files",
                shown = crate::diff::thousands(over),
                most = MOST_FILES
            )
        })
    }

    /// `Send again`: the same words, chips and files go to the agent as a message of the person's, once. Every check is made again here, at the press: the Thread may have become another since the card
    /// was drawn. The new attempt is written down before the line is asked and takes the place of the old record only when the line took it; a line that refuses leaves the record where it was.
    pub(super) fn unsent_say_again(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.recovery_pending(cx) || !self.retry_link_ready(true, cx) {
            cx.notify();
            return;
        }
        // A replay can land between drawing the card and the press.
        // Settle it before replacing the attempt, even at the same revision.
        self.sends_look(cx);
        let now = self.who_now(cx);
        let book = self.terminal.read(cx).sends();
        let offered = book.offered(&now);
        let Some(sent) = offered.first() else { return };
        if !draft_waiting::retry_allowed(sent.trace.standing == Standing::NotSent, Some(sent.trace.id.as_str()), id) {
            return;
        }
        let sent = (**sent).clone();
        let facts = self.send_facts_of(cx);
        // The files are asked again at the press, and a press waits longer than a frame does (`stuck_disk::patience_asked`). A file whose folder does not answer then is not known to be there as it was, so the words
        // are not said again (they would not be known to be the message): the Thread says which file is not answering, and the card stays.
        let looked = Looked::of(&sent.trace.marks, "unsent-asked", crate::stuck_disk::patience_asked());
        if let Some(path) = looked.silent() {
            let words = tr_f!("{shown} is not answering.", shown = file_name(path));
            self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
            cx.notify();
            return;
        }
        if send_policy::may_say_again(&sent.trace.who, &now, facts, &sent.trace.marks, |path| looked.stat(path)).is_err() {
            // The card is drawn again and says why it does not offer the press.
            cx.notify();
            return;
        }
        let attempt = Attempt::next();
        let again = sent.trace.again.saturating_add(1);
        let (words, chips, files) = (sent.words.clone(), sent.chips.clone(), sent.files.clone());
        let items_before = self.terminal.read(cx).chat().map_or(0, |log| log.items.len());
        // The pictures that stood in the words go in their places again: the labels and the order of the files are told from the chips that were kept (`placing.rs`).
        let told = placing::said_by_chips(&words, &chips, &files);
        // Publish one replacement before dispatch. A crash inside tell_followed must
        // never leave two independently actionable copies of the same request.
        self.sends_adopt(cx);
        let retry = self.request_record(sent.trace.origin, attempt, words, chips, files, again, cx);
        let mut records = self.terminal.read(cx).sends().records();
        if !replace_attempt(&mut records, id, retry.kept(), |record| record.id.as_str()) {
            return;
        }
        let mut keys = self.draft_keys_all(cx);
        let saved = crate::scrollsave::draft_state_dir().is_some_and(|state| {
            let terminal = self.terminal.read(cx);
            draft_owner::message_keys(&state, &mut keys, terminal.session(), terminal.draft_scope().is_some(), true);
            keys.iter().any(|key| !key.is_empty()) && sends_kept::write_in(&state, &keys, &records).is_ok()
        });
        if !saved {
            self.sends_save_now(cx);
            self.terminal.update(cx, |terminal, cx| terminal.note(tr!("The retry was not saved. Check storage and try again."), cx));
            cx.notify();
            return;
        }
        // The retry record contains only the person's own words.
        self.take_up_the_pointer(cx);
        let saved = self.restart_prelude.clone();
        let text = crate::chat_restart::take_prelude(&mut self.restart_prelude, &with_indent(&told.text));
        let taken = self.tell_followed(&chat::Input::Say { text, files: told.files }, attempt, cx);
        if !taken {
            self.restart_prelude = saved;
            // The line did not take it (the Thread says why, in its own note): the old record is still the only one, and the card stays.
            self.sends_save_now(cx);
            cx.notify();
            return;
        }
        self.terminal.update(cx, |terminal, _| {
            terminal.sends_mut().take_by_id(id);
            terminal.follow_send(retry);
        });
        self.sends_save_now(cx);
        self.follow_standing(attempt, cx);
        self.recall.push(&sent.words, &sent.files);
        let waits = self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || waiting_at_end(log) > 0);
        let from_end = !self.list.read(cx).is_scrolled_up();
        self.rest.latest.sent(from_end, waits, items_before);
        self.rest.top.sent(waits, items_before);
        self.sync(cx);
        self.focus.focus(window, cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chip(start: usize, end: usize) -> SavedChip {
        SavedChip { start, end, id: "id".into(), label: "label".into() }
    }

    #[test]
    fn a_message_goes_after_the_words_of_the_field_with_a_blank_line_and_its_chips_move_with_it() {
        let (text, chips) = put_after("draft", &[chip(0, 5)], "words", &[chip(0, 5)]);
        assert_eq!(text, "draft\n\nwords");
        assert_eq!((chips[0].start, chips[0].end), (0, 5), "the chip of the draft stays where it was");
        assert_eq!((chips[1].start, chips[1].end), (7, 12), "and the chip of the message is where its words are now");
        let (text, chips) = put_after("", &[], "words", &[chip(1, 3)]);
        assert_eq!(text, "words", "a field with nothing in it takes the words as they are");
        assert_eq!((chips[0].start, chips[0].end), (1, 3));
        let (text, _) = put_after("draft\n", &[], "words", &[]);
        assert_eq!(text, "draft\n\nwords", "as much of the blank line as the draft ends with is not made again");
    }

    #[test]
    fn the_preview_is_the_first_line_and_a_cut_shows() {
        assert_eq!(preview("\n  first line\nsecond"), "first line");
        let long = "x".repeat(PREVIEW + 10);
        let shown = preview(&long);
        assert!(shown.ends_with('\u{2026}') && shown.chars().count() == PREVIEW + 1, "{shown}");
        assert_eq!(preview(""), "");
    }
}

#[cfg(test)]
mod retry_tests {
    use super::replace_attempt;

    #[test]
    fn only_the_selected_attempt_is_replaced_even_with_identical_payloads() {
        let mut records = vec![("a", "same"), ("b", "same")];
        let key = |record: &(&'static str, &'static str)| record.0;
        assert!(replace_attempt(&mut records, "a", ("c", "same"), key));
        assert!(!replace_attempt(&mut records, "a", ("d", "same"), key));
        assert_eq!(records, [("b", "same"), ("c", "same")]);
    }
}
