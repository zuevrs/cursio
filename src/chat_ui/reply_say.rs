//! What one reply that was written for several Threads (`reply_group`, `workspace/reply_sheet.rs`) asks of this Thread, and the one way it is handed over.
//!
//! A reply is a message of the person like any other, but it does not come from this Thread's field. Its composer, its draft, the files and chips in it, the selection, the queue of what waits,
//! the history of what was sent and the place that the list is read at are never touched, and what the agent has in this Thread's session is never told to another: the words and the files
//! are what the person put in the sheet, and nothing is added to them. The Thread's own checks are made again at the last moment, and the road is the one of a spoken message
//! (`voice_call.rs`, `Origin::Reply` for `Origin::Spoken`): the same book, the same file, the same card over the field for a message that the agent may not have, and no road of its own to say
//! it again (`unsent.rs` is the one).
//!
//! It is not the typed way with other words either: that way lets a question of the agent go, makes a worktree from the first words, holds words for an agent that is not up and runs commands,
//! and a reply does none of those. It goes to an agent that is up, or it does not go. What it shares with the typed way is the place beside a turn at work, and it takes it from the Thread's own
//! keys (`send_ways`): what Return does there while the agent works is what the reply does, so a Thread that queues, queues the reply, and a Thread that is set to steer where its agent takes a
//! message into a turn, steers it. Its model, effort, permissions and mode are not changed, and no word of the sheet is a reply to a question or an approval: a Thread that is asked something is not
//! written to.

use super::send_ways::{ways, SendAs, SendFacts};
use super::*;
use crate::chat::filed_rows::RowId;
use crate::reply_group::{self, Added, Block, Problem, Seat, Stand, Takes, Way, Why};
use crate::send_policy::{self, KeptFile, Origin, Who};
use crate::session::Attempt;
use crate::voice::turns::{verdict_by, Delivery, Refusal};

/// Where the row of a message that a reply put in this Thread stands, read by its name.
mod seat;

/// What the sheet hands to one Thread: who it was told that Thread is, the words and the files, and what the window read of it that the Thread cannot read itself from inside the window's update.
pub(crate) struct Handover<'a> {
    /// The Thread as the list named it: a Thread that is another one now is not written to.
    pub who: &'a Who,
    pub words: &'a str,
    pub files: &'a [KeptFile],
    /// Whether the first message of the Thread waits for a choice of where its work goes (`first_choice_of`).
    pub first_choice: bool,
    /// What the window that looks at the store of accounts says of this Thread's account (`Workspace::account_moved`).
    pub account_moved: bool,
    /// How many times the words went before, for the record that is kept of them.
    pub tries: u8,
    /// The record of an earlier try that the line never took, which this one takes the place of once the line takes it (the person picked the row for another try).
    pub replaces: Option<&'a str>,
}

/// The words of a reply as a Thread is told them: as the typed way says them, less the blank lines and the spaces round them and with the indent of the first line kept (`view_draft::with_indent`). `trim`
/// took that indent off the first line and left it on the others, so an example that was pasted in from the middle of a file (a block of YAML, a function, a diff) reached the Thread with its first line out
/// of line with the rest, which no other way of saying words does. The sheet keeps its words this way, so a try again and a sheet that comes back for the Threads that did not get them say them as they went.
pub(crate) fn reply_as_said(typed: &str) -> String {
    super::view_draft::with_indent(typed)
}

/// The name of a file without the folders before it.
fn name_of(path: &str) -> String {
    std::path::Path::new(path).file_name().map_or_else(|| path.to_string(), |name| name.to_string_lossy().into_owned())
}

/// What a Thread's agent is asked about a file of the reply: its name, and whether it is a picture.
fn added_of(file: &KeptFile) -> Added {
    let path = std::path::Path::new(&file.path);
    Added { name: name_of(&file.path), picture: is_picture(path) || picture_files::sniff(path).is_some() }
}

/// What a file that is to go with a reply is, or why it cannot go with any message: the file as it is now (`KeptFile`) and whether it is a picture. The reasons are the ones that attaching it in
/// a Thread's own field says (`attach_judged`), in the same words; a picture that has to be made before an agent can read it is not made here, and says so.
pub(crate) fn reply_file(path: &std::path::Path) -> Result<(KeptFile, bool), String> {
    let name = called_in_words(path);
    let Some(text) = path.to_str() else { return Err(not_attached_words(&name, tr!("its name is not text"))) };
    // Asked of the disk on a thread of its own and waited for a moment, as the field of a Thread asks it (`attach_judged`): a file in a folder that does not answer is one that `took too long`, and the sheet goes on.
    let meta = metadata_in_time(path).map_err(|error| not_attached_words(&name, &crate::io_words::why_at(path, &error)))?;
    if !meta.is_file() {
        let what = crate::io_words::kind_words(&meta.file_type()).unwrap_or(tr!("it is a folder"));
        return Err(not_attached_words(&name, what));
    }
    let kind = picture_files::sniff(path);
    let picture = is_picture(path) || kind.is_some();
    if let Some(words) = refusal_words(&name, meta.len(), false, "") {
        return Err(words);
    }
    if let Err(error) = std::fs::File::open(path) {
        return Err(not_attached_words(&name, &crate::io_words::why_at(path, &error)));
    }
    if kind.is_some_and(|kind| picture_files::must_be_made(path, kind)) {
        return Err(not_attached_words(&name, tr!("it is a kind of picture that has to be made first")));
    }
    Ok((unsent::file_mark(text), picture))
}

impl ChatView {
    /// The Thread as a message is bound to it (the Computer, Folder, agent, account and conversation): the list is made of it, and the last moment before a word is said is asked against it.
    pub(crate) fn reply_who(&self, cx: &App) -> Who {
        self.who_now(cx)
    }

    /// Where this Thread stands the row of a message that a reply handed to it (`seat::seat_in`): waiting behind the turn at work, having had its turn, or no row that is the message's. The row
    /// is the one that the Thread named when it was asked before (`pin`), or the first time the one at `place` (`reply_place`), which is named now: the second part of the answer is the name that the
    /// sheet keeps for the next ask. None while the rows are not to be read (`readable_log`), and where there is nothing to go by.
    pub(crate) fn reply_seat(&self, place: Option<usize>, pin: Option<RowId>, cx: &App) -> Option<(Seat, Option<RowId>)> {
        seat::seat_in(self.readable_log(cx)?, place, pin)
    }

    /// Where this Thread will show the message of `attempt` among the messages of the person's, as its book counts it (`Sends::place_of`). The sheet asks it right after the hand-over, while the
    /// book still holds the message as open: with `reply_seat` it finds the row that is the message's, once the book has let go of it.
    pub(crate) fn reply_place(&self, attempt: Attempt, cx: &App) -> Option<usize> {
        self.terminal.read(cx).sends().place_of(attempt, &self.who_now(cx))
    }

    /// The agent of the Thread by its name, for the list. A Thread with no agent yet has none to say.
    pub(crate) fn reply_agent(&self, cx: &App) -> String {
        self.terminal.read(cx).chat().filter(|log| !log.agentless).map(|log| log.who.clone()).unwrap_or_default()
    }

    /// How the Thread is set, in the agent's own words, for the list: the model, the effort and the permissions as they stand. A reply changes none of them, and the list only says them.
    pub(crate) fn reply_settings(&self, hide: bool, cx: &App) -> String {
        let Some(log) = self.terminal.read(cx).chat() else { return String::new() };
        ["model", "thought_level", "mode"]
            .iter()
            .filter_map(|category| log.settings.iter().find(|setting| setting.category == *category))
            .map(|setting| {
                let name = setting.current_name();
                if setting.category == "model" { crate::privacy::model_words(hide, &setting.current, name).into_owned() } else { name.to_string() }
            })
            .filter(|name| !name.is_empty())
            .collect::<Vec<_>>()
            .join(" \u{b7} ")
    }

    /// What this Thread takes besides words: the files are on this computer, and its agent takes pictures or does not.
    pub(crate) fn reply_takes(&self, cx: &App) -> Takes {
        Takes { here: self.local, pictures: !self.terminal.read(cx).chat().is_some_and(|log| log.no_images) }
    }

    /// How this Thread stands as one to write a reply to (`Stand`), from the Thread's own state and by the Thread's own checks, in the order that its first reason shows: it is no Thread of an agent,
    /// it ended or sleeps, the line to it is down, a question or an approval waits, it is not ready, the budget stops it, a choice is first, a brief comes first, words wait before the reply.
    /// At work, the reply takes the place that Return takes in its field while the agent works (`ways`), and a Thread that takes it nowhere right now is busy.
    ///
    /// `first_choice` is `first_choice_of` as the window read it, and `with_files` whether the reply carries files (a message with files is taken into a turn only by an agent that takes them there).
    pub(crate) fn reply_stand(&self, first_choice: bool, with_files: bool, cx: &App) -> Stand {
        let terminal = self.terminal.read(cx);
        let Some(log) = terminal.chat().filter(|log| !log.agentless) else { return Stand::Blocked(Block::NotThread) };
        if log.over {
            return Stand::Blocked(Block::Ended);
        }
        if log.asleep {
            return Stand::Blocked(Block::Asleep);
        }
        if !terminal.takes_a_line_now() {
            return Stand::Blocked(if log.ready { Block::Offline } else { Block::Starting });
        }
        // The card of the question, the line of the log and a screen of the agent's own that waits for a pick say the same, and any is enough.
        if terminal.picks_wait || terminal.pointer_waits || log.asked().is_some() || self.ask_now(cx).is_some() {
            return Stand::Blocked(Block::Asking);
        }
        if !log.ready || log.waking || log.login || self.restarting {
            return Stand::Blocked(Block::Starting);
        }
        if self.words_wait() {
            return Stand::Blocked(Block::Budget);
        }
        if first_choice {
            return Stand::Blocked(Block::Choosing);
        }
        if self.restart_prelude.is_some() {
            return Stand::Blocked(Block::Brief);
        }
        if log.working.is_none() {
            // What waits for the agent to be up, or for its first words, is before a reply: it never jumps the line.
            return if waiting_at_end(log) + self.held.len() > 0 { Stand::Blocked(Block::Waiting) } else { Stand::Free };
        }
        // A turn is at work: what is queued already is ahead of the reply, as it is ahead of any message said while the agent works.
        let at_work = self.voice_at_work(false, cx);
        match ways(SendFacts::of(log, with_files, self.stopping(cx), self.send_choice)).plain {
            SendAs::Steer if at_work.steers => Stand::AtWork(Way::Steer),
            SendAs::Steer | SendAs::Queue if at_work.queues => Stand::AtWork(Way::Queue),
            _ => Stand::Blocked(Block::Busy),
        }
    }

    /// Hands the words of the reply to the agent of this Thread as a message of the person, by a way that is not the field's, and says which way it went and what the line is asked to tell of it
    /// (the attempt), or why it did not go. Nothing is ever said again by this: a row that did not leave is tried again by the person's press on it, through this same door, and a message that
    /// may have arrived is not.
    ///
    /// The last moment: it is the Thread that was listed (a Thread that moved to another Computer, Folder, agent, account or conversation since is refused, and nothing of the reply is said in it), the
    /// words are a reply (never empty, never a command of the agent's own screen, never more than one message carries), the files are as they were when they were added and the agent takes them,
    /// the Thread stands as one to write to, the budget is read again from the disk and the session of the Thread is asked again what it takes at this moment.
    pub(crate) fn say_in_reply(&mut self, hand: &Handover<'_>, cx: &mut Context<Self>) -> Result<(Attempt, Way), Why> {
        if let Some(moved) = hand.who.moved_to(&self.who_now(cx)) {
            return Err(Why::Moved(moved));
        }
        if let Some(problem) = reply_group::problem(hand.words) {
            return Err(Why::Text(problem));
        }
        // The files are asked of the disk on threads of their own and waited for a moment, as a press on a card that says a message again asks them (`unsent::Looked`): a file whose folder does not answer is neither
        // gone nor changed, and a reply that cannot tell what its file is does not go. Nothing is said in this Thread, the row says which file is not answering, and the press on it asks the disk again.
        let looked = unsent::Looked::of(hand.files, "reply", crate::stuck_disk::patience_asked());
        if let Some(path) = looked.silent() {
            return Err(Why::Files(reply_group::Trouble::NotAnswering(name_of(path))));
        }
        if let Some(problem) = send_policy::files_problem(hand.files, |path| looked.stat(path)) {
            let (send_policy::FileProblem::Missing(path) | send_policy::FileProblem::Changed(path)) = problem;
            return Err(Why::Files(reply_group::Trouble::Changed(name_of(&path))));
        }
        let added: Vec<Added> = hand.files.iter().map(added_of).collect();
        if let Some(trouble) = reply_group::trouble(self.reply_takes(cx), &added) {
            return Err(Why::Files(trouble));
        }
        // The cost is read again: another Thread of the Task may have spent the budget since this one looked, as it is before a press of Return.
        self.budget_look_again(cx);
        let stand = self.reply_stand(hand.first_choice, !hand.files.is_empty(), cx);
        let Some(way) = stand.way() else {
            let Stand::Blocked(block) = stand else { return Err(Why::Block(Block::Busy)) };
            return Err(Why::Block(block));
        };
        let delivery = match way {
            Way::Turn => Delivery::Turn,
            Way::Queue => Delivery::Queue,
            Way::Steer => Delivery::Steer,
        };
        // The Thread's own verdict and its session's, as a spoken message has them (`voice_call.rs`): what this file did not catch is caught here, and either one refuses the reply.
        let mut facts = self.facts_with(hand.first_choice, cx);
        if facts.working {
            facts.queued = 0;
        }
        let delivery = verdict_by(&facts, hand.words, delivery).map_err(refused)?;
        let delivery = match self.session_actions(hand.account_moved, cx) {
            Some(view) => session_actions::way_of_saying(&view, hand.words, delivery).map_err(refused)?,
            None => delivery,
        };
        let way = match delivery {
            Delivery::Turn => Way::Turn,
            Delivery::Queue => Way::Queue,
            Delivery::Steer => Way::Steer,
        };
        // The gates above read the words alone; what goes on keeps the indent of its first line (`reply_as_said`), and the book, the line and a steer into a turn all hold these same words.
        let words = reply_as_said(hand.words);
        let files: Vec<String> = hand.files.iter().map(|file| file.path.clone()).collect();
        // Into a turn that is at work a message goes as the field's own steer does: told as one that waits at the end of the strip, and then taken in at the place it has there.
        let steer_at = (way == Way::Steer).then(|| (self.terminal.read(cx).chat().map_or(0, waiting_at_end), words.clone()));
        let input = chat::Input::Say { text: words.clone(), files: files.clone() };
        if chat::too_long_to_say(&input) {
            return Err(Why::Text(Problem::TooLong));
        }
        let attempt = Attempt::next();
        #[cfg(all(test, feature = "offscreen"))]
        {
            window_tests::told(&input);
            window_tests::told_by(self.terminal.read(cx).chat().and_then(|log| log.session.clone()), &input);
        }
        // The same book and the same file as a typed message have (`unsent.rs`), written before the line is asked: a reply that the agent may not have is offered over the field with the same ways,
        // and a refused one leaves nothing behind.
        self.keep_request(Origin::Reply, attempt, words, Vec::new(), files, hand.tries, cx);
        if !self.terminal.read(cx).send_chat_marked(&input, attempt) {
            self.let_go_of_request(attempt, cx);
            return Err(Why::NeverLeft);
        }
        if let Some((at, text)) = steer_at {
            self.tell(&chat::Input::SendNow { at, text }, cx);
        }
        // The line took the try that the person picked this row for again: the record of the earlier one, which the line never took, gives way to it.
        if let Some(id) = hand.replaces {
            self.unsent_dismiss(id, cx);
        }
        // What is above in the Thread is not read by a reply, so its mark of what was read stays where it was, and so do its scroll and its field.
        cx.notify();
        Ok((attempt, way))
    }
}

/// What a refusal of the Thread's own verdict is, as the reply says it. A Thread that is another one now (`Target`) is the list's fault and not the Thread's.
fn refused(refusal: Refusal) -> Why {
    match refusal {
        Refusal::Empty => Why::Text(Problem::Empty),
        Refusal::Command => Why::Text(Problem::Command),
        Refusal::Target => Why::Moved(send_policy::Moved::Account),
        Refusal::NoText => Why::Block(Block::NotThread),
        Refusal::LinkDown => Why::Block(Block::Offline),
        Refusal::NotReady => Why::Block(Block::Starting),
        Refusal::Busy => Why::Block(Block::Busy),
        Refusal::QueueWaits => Why::Block(Block::Waiting),
        Refusal::AskWaits => Why::Block(Block::Asking),
        Refusal::Budget => Why::Block(Block::Budget),
        Refusal::FirstChoice => Why::Block(Block::Choosing),
        Refusal::Declined(_) => Why::Block(Block::Busy),
    }
}
