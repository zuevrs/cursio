//! One reply, written once and sent to several Threads that stay apart.
//!
//! A person who chose some tabs, or the helpers of one Manager, writes one follow-up and sends it to each of them. What is shared is only what the person put in the sheet: the words and
//! the files they added there. Nothing of one Thread (its history, its draft, its queue, what it was told) goes into another, and nothing is added that the sheet does not show.
//!
//! This file is the rule as plain data, with no window and no disk: who is on the list (`gather`: one row for each conversation, never one for each tab that shows it), how each Thread
//! stands as one to be written to (`Stand`), what happened to each (`Delivery`), and what may be tried again (`Group::again`). The Thread's own send book says what became of a message
//! (`send_policy::Standing`), and the Thread's rows say whether a message that it shows waits for its turn or has had it, read by the name that the Thread gave the row of that message (`Seat`); this
//! file only reads the two into the words that the sheet says (`delivery_seen`). The window's side is `workspace/reply_sheet.rs` and `chat_ui/reply_say.rs`; neither holds any of these rules itself.
//!
//! A worker of the Manager that runs on another Computer is a row of the same list (`Far`). It is never ticked until the person ticks it, it is told by its assignment and never by the number of its pane
//! (that number is a pane of this window, and of every other Computer, too), `Group::preview` says where each ticked row goes exactly and which ticked row is left out and why, and `far_refresh` reads how
//! each stands again, without touching a tick, as the ledger of its Manager changes. The words reach it only through `reply_far::pass`, which looks at its Computer once more just before and says the words
//! into no pane but the one that look confirmed. What a pass came to is read by the list that sent it and by no other (`Group::far_answers`): a sheet that was opened again has the same places.
//!
//! A reply that did not reach some Threads is not lost with its sheet. `Group::unreached` names the Threads of this window that it did not reach and of which no book holds a try (a Thread that the line
//! took a try of has its own card over its field for it), and `Group::back_to` lists them again, ticked alone and only where they can take it, when a sheet opens over them anew: the Threads that
//! have the reply are not ticked, so none is told twice. A list that held them and is left lets go of the ones that could take the reply and were not sent it, as any words that are not sent are let
//! go, and keeps the ones that could not (`Group::still_unreached`). The window keeps the words for it (`workspace/reply_sheet.rs`); nothing here is read from, or written into, any Thread.
//!
//! What it never does: it sends nothing, it makes no second way to say a message again (a row that did not leave is tried again by a press of the person on that row, through the same
//! road as the first try, and a row that may have arrived is never offered one), and it never lets text stand for an answer (a Thread that is asked something is not written to).

use crate::chat::filed_rows::RowId;
use crate::dispatch::relay::Bound;
use crate::send_policy::{Moved, Standing, Who};
use crate::session::Attempt;
use std::sync::atomic::{AtomicU64, Ordering};

/// How the Thread takes a message that is said by a road other than its own field: as a turn of its own, behind the turn that is at work, or into it. It is what Return in that Thread's own
/// field would do now, by its own setting and by what its agent takes (`chat_ui::send_ways`); a reply never picks a way that the Thread would not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Turn,
    Queue,
    Steer,
}

/// Why a Thread cannot be written to now. Each is a fact of that Thread that the window reads from the Thread itself, and reads again at the last moment before anything is said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    /// A question or an approval of the agent waits for the person: a message is no answer to it, so none is said.
    Asking,
    /// The agent is not up yet, is being signed in or is loading its earlier rows.
    Starting,
    /// The agent was let go of and wakes only when its own Thread is opened: a reply does not wake it.
    Asleep,
    /// The agent's program has ended.
    Ended,
    /// The line to the computer it runs on is down, or being mended.
    Offline,
    /// The spent budget of its Task stands over its field.
    Budget,
    /// It waits for a first choice of the person's (where its work is to be made).
    Choosing,
    /// Its agent is to be briefed with its own earlier words before the next message; a reply would go without them, or take them along: both are the Thread's to say.
    Brief,
    /// Words of the person's own wait in it for the agent, and a reply does not go before them.
    Waiting,
    /// A turn is at work and the Thread has no way to take a message beside it now.
    Busy,
    /// It is a Thread that takes no text (an agent in a terminal, or none).
    NotThread,
    /// The Thread is not there any more.
    Gone,
    /// A worker on another Computer whose pane nothing confirms as its own (the link did not say which run of the session server answered, or no look has found its process yet): the number may be
    /// another pane's there, and nothing is typed into a pane that may not be the one.
    Unconfirmed,
}

impl Block {
    /// What the sheet says of it, in a few words.
    pub fn words(self) -> &'static str {
        match self {
            Block::Asking => tr!("It asks you something"),
            Block::Starting => tr!("Not ready yet"),
            Block::Asleep => tr!("Asleep: open it to wake it"),
            Block::Ended => tr!("Its agent has ended"),
            Block::Offline => tr!("Its computer is not reached"),
            Block::Budget => tr!("Its budget stops it"),
            Block::Choosing => tr!("It waits for your first choice"),
            Block::Brief => tr!("It starts again with its own brief"),
            Block::Waiting => tr!("Words of yours wait in it"),
            Block::Busy => tr!("It cannot take a message while it works"),
            Block::NotThread => tr!("Not a Thread"),
            Block::Gone => tr!("It was closed"),
            Block::Unconfirmed => tr!("Not confirmed: it may be another agent there"),
        }
    }
}

/// How a Thread stands as one to write to, as the Thread says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    /// It is idle: a reply is a turn of its own.
    Free,
    /// A turn is at work: the reply goes the way that Return in its own field would (`Way`).
    AtWork(Way),
    /// It cannot take a reply now.
    Blocked(Block),
}

impl Stand {
    /// Whether a reply may be tried in it.
    pub fn is_open(self) -> bool {
        !matches!(self, Stand::Blocked(_))
    }

    /// The way that a reply would go, where it can.
    pub fn way(self) -> Option<Way> {
        match self {
            Stand::Free => Some(Way::Turn),
            Stand::AtWork(way) => Some(way),
            Stand::Blocked(_) => None,
        }
    }

    /// What the sheet says of the Thread: that it is free, or what it would do with the reply, or why it cannot take it.
    pub fn words(self) -> &'static str {
        match self {
            Stand::Free => tr!("Free"),
            Stand::AtWork(Way::Steer) => tr!("At work: goes into the turn"),
            Stand::AtWork(_) => tr!("At work: waits for its turn to end"),
            Stand::Blocked(block) => block.words(),
        }
    }
}

/// What a Thread takes besides words, for the files that the person added to the reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Takes {
    /// The Thread is on this computer, where the files are.
    pub here: bool,
    /// Its agent takes pictures.
    pub pictures: bool,
}

/// A file that the person added to the reply: what is needed to tell whether a Thread takes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Added {
    pub name: String,
    pub picture: bool,
}

/// Why a Thread cannot take the files of the reply. The Thread is left out of the send, with this said, and never gets the words without them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The Thread is on another computer, and the file is on this one.
    OtherComputer,
    /// Its agent takes no pictures, and this file is one.
    NoPictures(String),
    /// The file is not what it was when it was added (gone, or changed).
    Changed(String),
    /// The folder of the file did not answer in a moment: the file is neither known to be gone nor known to have changed, so nothing was said in this Thread, and another try asks the disk again.
    NotAnswering(String),
}

impl Trouble {
    pub fn words(&self) -> String {
        match self {
            Trouble::OtherComputer => tr!("Files cannot go to another computer").to_string(),
            Trouble::NoPictures(name) => tr_f!("Its agent takes no pictures: {name}", name = name),
            Trouble::Changed(name) => tr_f!("A file changed or is gone: {name}", name = name),
            Trouble::NotAnswering(name) => tr_f!("{shown} is not answering.", shown = name),
        }
    }
}

/// The first reason that `takes` cannot be given `files`, or none.
pub fn trouble(takes: Takes, files: &[Added]) -> Option<Trouble> {
    if files.is_empty() {
        return None;
    }
    if !takes.here {
        return Some(Trouble::OtherComputer);
    }
    files.iter().find(|file| file.picture && !takes.pictures).map(|file| Trouble::NoPictures(file.name.clone()))
}

/// Why a message of the reply did not leave, or was not tried.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// The Thread cannot take a reply (`Block`), as it said at the last moment.
    Block(Block),
    /// It is not the Thread that was listed: its computer, folder, agent, account or conversation is another since (`Who::moved_to`). Nothing is said into it.
    Moved(Moved),
    /// The files cannot go to this Thread.
    Files(Trouble),
    /// The line did not take it, or it never left the window: the agent cannot have it.
    NeverLeft,
    /// The words are not for a reply (`Problem`).
    Text(Problem),
    /// The Computer of a worker said no, in its own words: nothing was typed there.
    Said(String),
}

impl Why {
    /// What the sheet says.
    pub fn words(&self) -> String {
        match self {
            Why::Block(block) => block.words().to_string(),
            Why::Moved(Moved::Computer) => tr!("It is on another computer now").to_string(),
            Why::Moved(Moved::Folder) => tr!("It works in another folder now").to_string(),
            Why::Moved(Moved::Agent) => tr!("It is another agent now").to_string(),
            Why::Moved(Moved::Account) => tr!("It is on another account now").to_string(),
            Why::Moved(Moved::Conversation) => tr!("It is another conversation now").to_string(),
            Why::Files(trouble) => trouble.words(),
            Why::NeverLeft => tr!("It did not leave: the connection broke first").to_string(),
            Why::Text(problem) => problem.words().to_string(),
            Why::Said(said) => said.clone(),
        }
    }

    /// Whether a press of the person's on this row may try again with the same words. A Thread that is another one now is not tried again from a list that named the old one, and one
    /// that was closed has no one to try; the rest were certain not to have arrived, and the person decides.
    pub fn may_try_again(&self) -> bool {
        !matches!(self, Why::Moved(_) | Why::Block(Block::Gone | Block::NotThread) | Why::Text(_))
    }
}

/// What became of the reply in one Thread: the four things the sheet tells apart, and the one before any of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Delivery {
    /// Not tried: the sheet is still being written, or this row was left out.
    Waiting,
    /// Handed to the line; nothing has been said of it yet.
    Sending,
    /// The Thread has it and it waits for the turn that is at work to end.
    Queued,
    /// The Thread has it as a turn of its own (or as a word into the turn that is at work).
    Acknowledged,
    /// Known not to have arrived, and why.
    Refused(Why),
    /// It may have arrived and may not: the line ended before it was known. Never tried again from here.
    Unknown,
}

impl Delivery {
    /// The word of the row once the reply is sent. A row that was never tried was left out by the person.
    pub fn word(&self) -> &'static str {
        match self {
            Delivery::Waiting => tr!("Left out"),
            Delivery::Sending => tr!("Sending"),
            Delivery::Queued => tr!("Queued"),
            Delivery::Acknowledged => tr!("Received"),
            Delivery::Refused(_) => tr!("Not sent"),
            Delivery::Unknown => tr!("May not have arrived"),
        }
    }
}

/// What a message of `way` that the book has at `standing` is, as the sheet says it, where the Thread's rows are not asked (`delivery_seen`). The server's word (`Accepted`) is all that is known
/// of a message that waits behind a turn, and it is `Queued`. The book lets go of a message (`None`) once the Thread shows it as a row of the person's, but that row is also what the Thread
/// shows for a message that waits for its turn, so the book's letting go says that the Thread has it and not that the agent has begun on it: a message that was to wait stays `Queued`
/// until the rows say otherwise. Only the end of a turn after the row (`Finished`) says that the turn began from it.
pub fn delivery_of(way: Way, standing: Option<Standing>) -> Delivery {
    match standing {
        Some(Standing::Sending) => Delivery::Sending,
        Some(Standing::NotSent) => Delivery::Refused(Why::NeverLeft),
        Some(Standing::Unknown) => Delivery::Unknown,
        Some(Standing::Accepted | Standing::Taken) | None if way == Way::Queue => Delivery::Queued,
        Some(Standing::Accepted | Standing::Taken | Standing::Finished) | None => Delivery::Acknowledged,
    }
}

/// Where the Thread stands the row of one message of a reply (`ChatView::reply_seat`), by the NAME that the Thread gave that row (`Rows::id_of`), and never by how many rows come before or after it:
/// the agent does not take its queue up in the order it was told once the person has taken a message out of it, moved one, or sent one now, and a count of rows then says the turn of another message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    /// Its row has had its turn, or was taken into the one at work.
    Turn,
    /// Its row waits for its turn behind the one at work, wherever it stands in the queue now.
    Waiting,
    /// The Thread has no row that is it: it was taken out of the queue (by the person, by a Stop, or combined with another), the rows were cut or made again (a Thread that begins again), or no row
    /// stands where the book said it would.
    Gone,
}

/// What a message of `way` is, as the sheet says it, from what the book says (`standing`) and, for a message that the book has let go of because the Thread shows it, where the Thread's rows
/// seat it (`seat`; none where the rows cannot be read now). `was` is what the sheet said of it before.
///
/// The row that is the message's is found once, by its place among the messages that the Thread shows, as the book counts them, and from then on it is read by its name (`Row::pin`): what the
/// person does to the queue afterwards (takes a message out, moves one, sends one now) or what the program does (ends, begins again) never makes the turn of another message the reply's. A
/// message that the rows seat in a turn is received. One that waits is queued, even where it was said to be received before (a turn that was thought to be free took it into its queue). One
/// that has no seat has been taken out again, or the rows are cut or made again: it may not have arrived, and the Thread, not the sheet, holds what is left of it, so it is `Unknown`, which is
/// never offered again from here. What was known stays known where the rows cannot be read.
pub fn delivery_seen(way: Way, standing: Option<Standing>, seat: Option<Seat>, was: &Delivery) -> Delivery {
    let shown = matches!(standing, None | Some(Standing::Taken));
    match seat.filter(|_| shown) {
        Some(Seat::Turn) => Delivery::Acknowledged,
        Some(Seat::Waiting) => Delivery::Queued,
        Some(Seat::Gone) if *was == Delivery::Acknowledged => Delivery::Acknowledged,
        Some(Seat::Gone) => Delivery::Unknown,
        None if shown && *was == Delivery::Acknowledged => Delivery::Acknowledged,
        None => delivery_of(way, standing),
    }
}

/// A worker of the Manager that runs on another Computer, as the Manager's ledger holds it. It has no Thread in this window: where it is is told by the assignment that started it, the Computer, its
/// pane there and (once a look found them) the run of that Computer's session server and the process of the pane. A pane number alone is nobody's: the same number is a pane of this window, and of
/// every other Computer, and a reply never goes by it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Far {
    /// The assignment's id: what the row is, whatever number its pane has.
    pub id: String,
    /// What a look bound to the assignment; none while nothing says that the pane is this worker's.
    pub bound: Option<Bound>,
}

/// What became of the words that went to a worker on another Computer, as the pass that made them says it (`reply_far::pass`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FarEnd {
    /// The pane took them, the way `Way` says it would (at work: behind the turn).
    Taken(Way),
    /// Known not to have arrived, and why.
    Refused(Why),
    /// The answer did not come: they may have arrived.
    Lost,
}

/// A Thread offered as an addressee, as the window read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub pane: u32,
    /// What the Thread is, as a message is bound to it: it is read again at the last moment, and a Thread that is not this one any more is not written to.
    pub who: Who,
    /// What the tab is called.
    pub tab: String,
    /// The folder, by its name.
    pub folder: String,
    /// The computer: `This Mac`, or the name of a far one.
    pub computer: String,
    /// The agent, by its name.
    pub agent: String,
    /// What it runs on in the agent's own words, where the Thread knows it (`Sonnet 5.5 \u{b7} high`). Shown, never changed: the reply says nothing of it.
    pub how: String,
    pub stand: Stand,
    pub takes: Takes,
    /// Set for a worker on another Computer (`Far`), none for a Thread of this window. A worker of that kind is never ticked until the person ticks it.
    pub far: Option<Far>,
}

/// Whether two candidates are one conversation: on the same computer and the same pane, or the same conversation of the same agent on the same account. Two tabs that carry one
/// name, or two Threads of one agent in one folder, are two. A Thread that has not yet named its conversation is told by its pane alone. A worker on another Computer is itself by its assignment
/// (`Far::id`) and never by its pane: two with one number there are two, and none is a Thread of this window.
pub fn same_thread(one: &Candidate, other: &Candidate) -> bool {
    if one.far.as_ref().map(|far| &far.id) != other.far.as_ref().map(|far| &far.id) {
        return false;
    }
    if one.who.host != other.who.host {
        return false;
    }
    if one.pane == other.pane {
        return true;
    }
    match (&one.who.session, &other.who.session) {
        (Some(left), Some(right)) => {
            left == right && one.who.agent == other.who.agent && (one.who.account.is_empty() || other.who.account.is_empty() || one.who.account == other.who.account)
        }
        _ => false,
    }
}

/// The names of the rows told apart where two carry one name: first by their folders, then also by their computers, and at last by their panes. A name that is alone stays as it is.
pub fn told_apart(rows: &[&Candidate]) -> Vec<String> {
    let names: Vec<String> = rows
        .iter()
        .map(|one| {
            let name = one.tab.trim();
            if name.is_empty() { one.agent.clone() } else { name.to_string() }
        })
        .collect();
    (0..rows.len())
        .map(|at| {
            let twins: Vec<usize> = (0..rows.len()).filter(|other| *other != at && names[*other].eq_ignore_ascii_case(&names[at])).collect();
            if twins.is_empty() {
                return names[at].clone();
            }
            let me = rows[at];
            let apart = |same: &dyn Fn(&Candidate, &Candidate) -> bool| twins.iter().all(|other| !same(me, rows[*other]));
            if !me.folder.is_empty() && apart(&|one, other| one.folder == other.folder) {
                format!("{} \u{b7} {}", names[at], me.folder)
            } else if apart(&|one, other| one.folder == other.folder && one.computer == other.computer) {
                format!("{} \u{b7} {} \u{b7} {}", names[at], me.folder, me.computer)
            } else {
                format!("{} \u{b7} {} \u{b7} {} \u{b7} #{}", names[at], me.folder, me.computer, me.pane)
            }
        })
        .collect()
}

/// What is wrong with the words of a reply, as a reply is not the place for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// Nothing is written.
    Empty,
    /// It begins as a command of the agent's own screen (`/compact`, `!ls`, `# note`): the agent would run it and not read it, and it may show no row to say so.
    Command,
    /// More than one message can carry.
    TooLong,
}

impl Problem {
    pub fn words(self) -> &'static str {
        match self {
            Problem::Empty => tr!("Write the reply first"),
            Problem::Command => tr!("A line that begins with /, ! or # is a command of the agent's own screen, not a reply"),
            Problem::TooLong => tr!("The words are too long to be sent as one message"),
        }
    }
}

/// What is wrong with `text` as a reply, or none. A path that begins the words is something said (`/Users/me/a.rs is wrong`), as it is for a spoken message.
pub fn problem(text: &str) -> Option<Problem> {
    let words = text.trim();
    if words.is_empty() {
        return Some(Problem::Empty);
    }
    if words.starts_with(['!', '#']) || crate::voice::turns::is_command_like(words) {
        return Some(Problem::Command);
    }
    None
}

/// A row of the sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub cand: Candidate,
    /// What the row is called: the tab's name, told apart from another of the same name.
    pub label: String,
    /// The person's choice: this Thread gets the reply. A Thread that cannot take it is listed all the same, and a press that tries it says why it did not go.
    pub ticked: bool,
    pub delivery: Delivery,
    /// The try that the line follows for it, and the way it went. A row that is refused after a try that never left still names that try, until another is taken in its place.
    pub attempt: Option<Attempt>,
    pub way: Option<Way>,
    /// Where the Thread will show the message of this try among the messages of the person's (`send_policy::Shown`), as its book had it when the message was handed over: it finds the row that is
    /// the message's, once, when the book lets go of it. None where the book did not say.
    pub place: Option<usize>,
    /// The name that the Thread gave the row of this try's message (`Rows::id_of`), once it showed it: the row is read by it from then on, and no other row is taken for it, wherever the person or
    /// the program moves it. None until the book lets go of the message, and again where the Thread is another one or a try is made anew.
    pub pin: Option<RowId>,
    /// The Thread's program ended, or the pane holds another Thread now, while the message waited (`Group::ended`): it is not said to wait again, whatever the book or the rows say afterwards.
    pub ended: bool,
    /// Picked for another try, by the person, on a row that is known not to have arrived.
    pub again: bool,
    /// How many times a message was handed over for this row.
    pub tries: u8,
    /// The row was listed again as a Thread that an earlier reply did not reach (`Group::back_to`). One of them that is not tried this time has still not been reached.
    pub back: bool,
}

/// How a word of the sheet is inked: the sheet maps these to its own colours, and nothing here knows one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Dim,
    Good,
    Warn,
    Faint,
}

/// What a row says of itself: the word at its right, and under its name the line that says more (what is wrong, or what to do). The row stays one thing in both parts of the sheet: before
/// the reply is sent the word is how the Thread stands (and whether it can take the files), and once it is sent it is what became of the reply there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Says {
    pub word: String,
    pub ink: Ink,
    pub detail: Option<(String, Ink)>,
}

impl Row {
    /// Whether another try may be picked for this row: its message is known not to have arrived, and the Thread is still there to be told.
    pub fn may_try_again(&self) -> bool {
        matches!(&self.delivery, Delivery::Refused(why) if why.may_try_again()) && self.cand.stand != Stand::Blocked(Block::Gone)
    }

    /// What the row says, for the part of the sheet that is on and the files that the reply carries.
    pub fn says(&self, phase: Phase, files: &[Added]) -> Says {
        if phase == Phase::Writing {
            if let Some(trouble) = trouble(self.cand.takes, files) {
                return Says { word: tr!("Cannot take the files").to_string(), ink: Ink::Warn, detail: Some((trouble.words(), Ink::Warn)) };
            }
            let ink = if self.cand.stand.is_open() { Ink::Dim } else { Ink::Warn };
            return Says { word: self.cand.stand.words().to_string(), ink, detail: None };
        }
        let word = self.delivery.word().to_string();
        match &self.delivery {
            Delivery::Waiting => Says { word, ink: Ink::Faint, detail: None },
            Delivery::Sending => Says { word, ink: Ink::Dim, detail: None },
            Delivery::Queued | Delivery::Acknowledged => Says { word, ink: Ink::Good, detail: None },
            Delivery::Refused(why) => Says { word, ink: Ink::Warn, detail: Some((why.words(), Ink::Warn)) },
            Delivery::Unknown => Says { word, ink: Ink::Warn, detail: Some((tr!("Look in its Thread before sending this again").to_string(), Ink::Warn)) },
        }
    }
}

/// Which part of the sheet is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The words are being written and the list is being edited.
    Writing,
    /// The reply was sent (or tried): the list says what became of it, and nothing but a pick of the person's tries any again.
    Sent,
}

/// Why a press is not carried out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Declined {
    /// No Thread is ticked, or none is picked for another try.
    Nobody,
    /// It was sent already: a second press of the same key finds nothing to send.
    Sent,
    /// A try is still on its way: the next waits for it.
    Going,
}

impl Declined {
    pub fn words(self) -> &'static str {
        match self {
            Declined::Nobody => tr!("Choose at least one Thread"),
            Declined::Sent => tr!("It was sent already"),
            Declined::Going => tr!("Still sending"),
        }
    }
}

/// How many rows are in each place, for the line that sums the sheet up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub queued: usize,
    pub received: usize,
    pub refused: usize,
    pub unknown: usize,
    pub left_out: usize,
    pub sending: usize,
}

/// The number that the next list gets: no two lists that a process makes have one number, so that what is asked for one list is never taken for another's.
static LISTS: AtomicU64 = AtomicU64::new(1);

/// The reply as the sheet holds it: the list and what became of each.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    rows: Vec<Row>,
    /// How many candidates were the same conversation as another and are not listed twice.
    merged: usize,
    phase: Phase,
    /// Which list this is (`number`).
    number: u64,
}

impl Group {
    /// The list for these candidates, in the order given: one row for each conversation (`same_thread`), the first of its kind kept. A Thread that can take a reply is ticked, and one that
    /// cannot is listed, unticked, with its reason. A worker on another Computer is never ticked here, whatever it can take: it gets the reply only where the person ticked it.
    pub fn gather(candidates: Vec<Candidate>) -> Group {
        let mut kept: Vec<Candidate> = Vec::new();
        let mut merged = 0;
        for candidate in candidates {
            if kept.iter().any(|have| same_thread(have, &candidate)) {
                merged += 1;
            } else {
                kept.push(candidate);
            }
        }
        let labels = told_apart(&kept.iter().collect::<Vec<_>>());
        let rows = kept
            .into_iter()
            .zip(labels)
            .map(|(cand, label)| Row { ticked: cand.far.is_none() && cand.stand.is_open(), cand, label, delivery: Delivery::Waiting, attempt: None, way: None, place: None, pin: None, ended: false, again: false, tries: 0, back: false })
            .collect();
        Group { rows, merged, phase: Phase::Writing, number: LISTS.fetch_add(1, Ordering::Relaxed) }
    }

    /// Which list this is, among all that the process made: what is asked for a list away from the window (`far_answers`) carries it, and comes back to it.
    pub fn number(&self) -> u64 {
        self.number
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn row(&self, at: usize) -> Option<&Row> {
        self.rows.get(at)
    }

    pub fn merged(&self) -> usize {
        self.merged
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// How many rows are ticked.
    pub fn ticked(&self) -> usize {
        self.rows.iter().filter(|row| row.ticked).count()
    }

    /// The person's tick on a row, before the reply is sent. A Thread that cannot take a reply is not ticked by a press: the row says why, and it is ticked again when it can.
    pub fn toggle(&mut self, at: usize) -> bool {
        if self.phase != Phase::Writing {
            return false;
        }
        let Some(row) = self.rows.get_mut(at) else { return false };
        if !row.ticked && !row.cand.stand.is_open() {
            return false;
        }
        row.ticked = !row.ticked;
        true
    }

    /// How a Thread stands now, as it says it: the sheet shows it as it is, and what a press does is asked of the Thread again. Whether anything changed.
    pub fn stands(&mut self, at: usize, stand: Stand) -> bool {
        match self.rows.get_mut(at) {
            Some(row) if row.cand.stand != stand => {
                row.cand.stand = stand;
                true
            }
            _ => false,
        }
    }

    /// The Thread of row `at` is not there any more. A message that was handed to it and not yet told of is one whose fate is not known now (the line that was to say it has gone with the
    /// Thread), and so is one that waited in its queue (nothing can tell the sheet of its turn any more): neither is said to have arrived. One that the Thread had told of as a turn stays as
    /// it was. Whether anything changed.
    pub fn closed(&mut self, at: usize) -> bool {
        let Some(row) = self.rows.get_mut(at) else { return false };
        let was = (row.cand.stand, row.delivery.clone());
        row.cand.stand = Stand::Blocked(Block::Gone);
        if matches!(row.delivery, Delivery::Sending | Delivery::Queued) {
            row.delivery = Delivery::Unknown;
        }
        was != (row.cand.stand, row.delivery.clone())
    }

    /// The program of the Thread of row `at` has ended, or its pane holds another conversation, agent, folder or computer now. A message that waited in it for its turn has none to wait for: nothing
    /// that the Thread shows or its book holds can say that the agent will take it up from here (the program may come back and find what it kept, or not), so it is not said to wait, and not to have
    /// arrived either: it may not have. It stays so (`Row::ended`): the book's old word that the server read it, or the words that a program that begins again finds among its rows, are no word that it
    /// was taken up. One that the Thread told as a turn stays as it was, and so does one that the line has not yet told of (the line's word is the book's). Whether anything changed.
    pub fn ended(&mut self, at: usize) -> bool {
        let Some(row) = self.rows.get_mut(at) else { return false };
        if row.delivery != Delivery::Queued {
            return false;
        }
        row.delivery = Delivery::Unknown;
        row.ended = true;
        true
    }

    /// Whether any row is a worker on another Computer.
    pub fn has_far(&self) -> bool {
        self.rows.iter().any(|row| row.cand.far.is_some())
    }

    /// How the workers on other Computers stand now, as the Manager's ledger holds them (`now`, every worker it holds, each read by `reply_far::candidate_of`). A row is matched to its worker by its
    /// assignment and by nothing else, and the person's ticks stay as they were. A row whose worker is not in the ledger any more, or is in another pane or on another Computer, or is bound to
    /// another process now, is not followed to the new place: it says it was closed, and nothing is told to the one that has the place now. A row that was listed before a look found its process is
    /// bound once one has. A Thread of this window is not read here. Whether anything changed.
    pub fn far_refresh(&mut self, now: &[Candidate]) -> bool {
        let mut changed = false;
        for row in self.rows.iter_mut() {
            let Some(far) = row.cand.far.clone() else { continue };
            let kept = now.iter().find(|cand| cand.far.as_ref().is_some_and(|other| other.id == far.id)).filter(|cand| {
                cand.pane == row.cand.pane
                    && cand.who.host == row.cand.who.host
                    && match (&far.bound, cand.far.as_ref().and_then(|other| other.bound.as_ref())) {
                        (Some(listed), Some(found)) => listed == found,
                        _ => true,
                    }
            });
            let (stand, bound) = match kept {
                Some(cand) => (cand.stand, cand.far.as_ref().and_then(|other| other.bound.clone()).or_else(|| far.bound.clone())),
                None => (Stand::Blocked(Block::Gone), far.bound.clone()),
            };
            if row.cand.stand != stand {
                row.cand.stand = stand;
                changed = true;
            }
            if far.bound != bound {
                if let Some(held) = row.cand.far.as_mut() {
                    held.bound = bound;
                }
                changed = true;
            }
        }
        changed
    }

    /// The reply to the worker of row `at` is on its way (a look at its Computer, and then the words, away from the window): no book of any Thread follows it, and the word starts at `Sending`.
    pub fn far_sending(&mut self, at: usize) {
        if let Some(row) = self.rows.get_mut(at) {
            row.attempt = None;
            row.way = None;
            row.place = None;
            row.pin = None;
            row.ended = false;
            row.again = false;
            row.tries = row.tries.saturating_add(1);
            row.delivery = Delivery::Sending;
        }
    }

    /// What became of the words that were on their way to the worker of row `at`. Only a row that is on its way is moved: an answer that comes for a row that is not (a second answer) says nothing. The
    /// answers of a pass come through `far_answers`, which also says that they are for this list. Whether anything changed.
    pub fn far_ended(&mut self, at: usize, end: FarEnd) -> bool {
        let Some(row) = self.rows.get_mut(at).filter(|row| row.delivery == Delivery::Sending) else { return false };
        row.delivery = match end {
            FarEnd::Taken(Way::Queue) => Delivery::Queued,
            FarEnd::Taken(_) => Delivery::Acknowledged,
            FarEnd::Refused(why) => Delivery::Refused(why),
            FarEnd::Lost => Delivery::Unknown,
        };
        true
    }

    /// What became of the words that one pass of Send told to workers on other Computers (`reply_far::pass`), for the list that sent them: `number` is the one that the pass was asked with (`number`). The
    /// row of an answer is a place in that list, and a list that is made anew (the sheet was left and opened again, and the words were sent again) has the same places. An answer for another list is dropped
    /// whole, so that it cannot say that a worker received, or did not receive, what this list told it at another time, and so that the answer of this list's own pass is not left to find its row answered
    /// already. Whether anything changed.
    pub fn far_answers(&mut self, number: u64, ended: Vec<(usize, FarEnd)>) -> bool {
        if number != self.number {
            return false;
        }
        let mut changed = false;
        for (at, end) in ended {
            changed |= self.far_ended(at, end);
        }
        changed
    }

    /// Where the reply would go as the sheet stands: each row that is ticked by its name and its exact place (the Computer and the pane there), and each ticked row that cannot take it now, with why.
    /// Nothing is sent in the place of a row that cannot: when Send is pressed each ticked row is looked at again, and one that cannot take it then is refused alone, with its reason.
    pub fn preview(&self) -> Preview {
        let mut preview = Preview::default();
        for row in self.rows.iter().filter(|row| row.ticked) {
            let who = format!("{} ({} #{})", row.label, row.cand.computer, row.cand.pane);
            match row.cand.stand {
                Stand::Blocked(block) => preview.left_out.push((who, block.words().to_string())),
                _ => preview.goes.push(who),
            }
        }
        preview
    }

    /// The reply is sent: the rows that are ticked are the ones to try, in the order of the list, and the others are left out. Once only: a second call (a key held down, a double click)
    /// finds the reply sent and tries nothing.
    pub fn begin(&mut self) -> Result<Vec<usize>, Declined> {
        if self.phase != Phase::Writing {
            return Err(Declined::Sent);
        }
        let ticked: Vec<usize> = (0..self.rows.len()).filter(|at| self.rows[*at].ticked).collect();
        if ticked.is_empty() {
            return Err(Declined::Nobody);
        }
        self.phase = Phase::Sent;
        Ok(ticked)
    }

    /// A message was handed to the line for row `at`: it is followed from now on as `attempt`, and it goes the way `way`. What the row knew of an earlier try is not the new try's: its place is
    /// told again (`placed`), the row of the Thread that was the earlier message's is not this one's, and the word starts at `Sending`.
    pub fn handed(&mut self, at: usize, attempt: Attempt, way: Way) {
        if let Some(row) = self.rows.get_mut(at) {
            row.attempt = Some(attempt);
            row.way = Some(way);
            row.place = None;
            row.pin = None;
            row.ended = false;
            row.tries = row.tries.saturating_add(1);
            row.again = false;
            row.delivery = Delivery::Sending;
        }
    }

    /// The book of the Thread says where the Thread will show the message that was just handed over for row `at`, among the messages of the person's (`send_policy::places`).
    pub fn placed(&mut self, at: usize, place: Option<usize>) {
        if let Some(row) = self.rows.get_mut(at) {
            row.place = place;
        }
    }

    /// The Thread of row `at` named the row of the message that was handed over (`Seat`): the row is read by that name from now on. A name is only taken for a try that was handed over, and a try
    /// that has one keeps it: another name for the same try would be another row.
    pub fn pinned(&mut self, at: usize, pin: RowId) {
        if let Some(row) = self.rows.get_mut(at).filter(|row| row.attempt.is_some() && row.pin.is_none()) {
            row.pin = Some(pin);
        }
    }

    /// Row `at` was not tried, or the line refused it: known not to have arrived. A row that was refused before keeps the name of its try that never left: that try is still in the Thread's
    /// book, where its card over the field offers it, and the try that follows takes its place there once the line takes it, whatever refused a try in between.
    pub fn refused(&mut self, at: usize, why: Why) {
        if let Some(row) = self.rows.get_mut(at) {
            if !matches!(row.delivery, Delivery::Refused(_)) {
                row.attempt = None;
            }
            row.place = None;
            row.pin = None;
            row.ended = false;
            row.again = false;
            row.delivery = Delivery::Refused(why);
        }
    }

    /// What the book of the Thread says now of the message of row `at` (`None` for a message that it has let go of), without the Thread's rows (for the tests): see `observe`.
    #[cfg(test)]
    pub fn standing(&mut self, at: usize, standing: Option<Standing>) -> bool {
        self.observe(at, standing, None)
    }

    /// What the book of the Thread says now of the message of row `at` (`None` for a message that it has let go of), and where the Thread's rows seat that message (`seat`, read by the name of its
    /// row: `pinned`; none where they cannot be read now). Only a row that was handed over moves, and one that is refused, or whose program ended while it waited (`ended`), does not move back.
    /// Whether anything changed.
    pub fn observe(&mut self, at: usize, standing: Option<Standing>, seat: Option<Seat>) -> bool {
        let Some(row) = self.rows.get_mut(at) else { return false };
        let (Some(way), true) = (row.way, row.attempt.is_some()) else { return false };
        if row.ended || matches!(row.delivery, Delivery::Waiting | Delivery::Refused(_)) {
            return false;
        }
        // A message that may not have arrived stays that way when its Thread lets go of the record: the person may have put the card away without looking, and nothing here may say
        // `Received` for that. The server's own word later, or the end of a turn that the record names, would be a fact; the end of the record is not.
        if row.delivery == Delivery::Unknown && standing.is_none() {
            return false;
        }
        let now = delivery_seen(way, standing, seat, &row.delivery);
        if now == row.delivery {
            return false;
        }
        row.delivery = now;
        true
    }

    /// The person picks a row that is known not to have arrived for another try, or lets it go.
    pub fn pick_again(&mut self, at: usize, on: bool) -> bool {
        let Some(row) = self.rows.get_mut(at) else { return false };
        if !row.may_try_again() {
            return false;
        }
        row.again = on;
        true
    }

    /// The rows to try again: the ones that the person picked, each one known not to have arrived. Nothing else is ever in it, whatever its place: a row that may have arrived, or that
    /// has it, is not.
    pub fn again(&mut self) -> Result<Vec<usize>, Declined> {
        if self.rows.iter().any(|row| row.delivery == Delivery::Sending) {
            return Err(Declined::Going);
        }
        let picked: Vec<usize> = (0..self.rows.len()).filter(|at| self.rows[*at].again && self.rows[*at].may_try_again()).collect();
        if picked.is_empty() {
            return Err(Declined::Nobody);
        }
        Ok(picked)
    }

    /// How many rows the person has picked for another try.
    pub fn picked(&self) -> usize {
        self.rows.iter().filter(|row| row.again).count()
    }

    /// Whether any row stands where another try may be picked.
    pub fn has_refused(&self) -> bool {
        self.rows.iter().any(Row::may_try_again)
    }

    /// The Threads of this window that the reply has not reached, for the sheet that opens next (`back_to`): a row that is known not to have arrived and of which no book holds a try (it was refused
    /// before the line was asked, or the line took nothing: the words are nowhere else), and a row that came back for such a reply and could not take it, so that it was not tried. A row that came back and
    /// could take it, and that the person left out, is the person's own choice and is not in this. A row whose try the line took stands in its Thread's own book, and its card over the field offers it
    /// from there, so it is not in this; a row that may have arrived never is, because the person looks in its Thread first; and neither is a Thread that is gone or another one now, or a worker on
    /// another Computer. None while the words are still being written.
    pub fn unreached(&self) -> Vec<Candidate> {
        if self.phase != Phase::Sent {
            return Vec::new();
        }
        self.rows
            .iter()
            .filter(|row| row.cand.far.is_none())
            .filter(|row| match &row.delivery {
                Delivery::Refused(_) => row.attempt.is_none() && row.may_try_again(),
                Delivery::Waiting => row.back && !row.cand.stand.is_open(),
                _ => false,
            })
            .map(|row| row.cand.clone())
            .collect()
    }

    /// What stays of `unreached` (the Threads that an earlier reply did not reach) once this list is left, whether it was sent or not: the Threads that it did not hold, and the ones that it held and
    /// that could not take a reply and were not tried. One that it held and that could take it was in the person's hands: it is let go with the words, as every word that is not sent is when its sheet is left.
    pub fn still_unreached(&self, unreached: &[Candidate]) -> Vec<Candidate> {
        unreached
            .iter()
            .filter(|old| {
                let here = self.rows.iter().find(|row| row.cand.far.is_none() && same_thread(old, &row.cand) && old.who.moved_to(&row.cand.who).is_none());
                here.is_none_or(|row| row.delivery == Delivery::Waiting && !row.cand.stand.is_open())
            })
            .cloned()
            .collect()
    }

    /// The list of a sheet that opens after a reply that did not reach `unreached` (`Group::unreached` of that reply): the rows that are those Threads as they were listed (one conversation, nothing of
    /// it moved: `same_thread` and `Who::moved_to`) come back, and only they are ticked, and only where they can take a reply now; every other row is left unticked, since it had the reply or was not meant
    /// to. How many rows came back: none, and nothing changed, where no row is one of them, and for a list that is not being written any more. A worker on another Computer never comes back.
    pub fn back_to(&mut self, unreached: &[Candidate]) -> usize {
        if self.phase != Phase::Writing {
            return 0;
        }
        let back: Vec<bool> = self
            .rows
            .iter()
            .map(|row| row.cand.far.is_none() && unreached.iter().any(|old| old.far.is_none() && same_thread(old, &row.cand) && old.who.moved_to(&row.cand.who).is_none()))
            .collect();
        let found = back.iter().filter(|back| **back).count();
        if found == 0 {
            return 0;
        }
        for (row, back) in self.rows.iter_mut().zip(back) {
            row.back = back;
            row.ticked = back && row.cand.stand.is_open();
        }
        found
    }

    /// How many rows came back for a reply that did not reach them (`back_to`).
    pub fn restored(&self) -> usize {
        self.rows.iter().filter(|row| row.back).count()
    }

    /// Whether every row that was tried has been told what became of it: nothing is on its way (for the tests).
    #[cfg(test)]
    pub fn is_settled(&self) -> bool {
        !self.rows.iter().any(|row| row.delivery == Delivery::Sending)
    }

    /// How many rows are in each place. A row that was not ticked is left out once the reply is sent.
    pub fn counts(&self) -> Counts {
        let mut counts = Counts::default();
        for row in &self.rows {
            match (&row.delivery, row.ticked) {
                (Delivery::Queued, _) => counts.queued += 1,
                (Delivery::Acknowledged, _) => counts.received += 1,
                (Delivery::Refused(_), _) => counts.refused += 1,
                (Delivery::Unknown, _) => counts.unknown += 1,
                (Delivery::Sending, _) => counts.sending += 1,
                (Delivery::Waiting, false) if self.phase == Phase::Sent => counts.left_out += 1,
                (Delivery::Waiting, _) => {}
            }
        }
        counts
    }
}

impl Counts {
    /// What the line over the list says once the reply is sent: each place that has a row, in the order of how good it is, and none that has not.
    pub fn words(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.received > 0 {
            parts.push(tr_f!("{n} received", n = self.received));
        }
        if self.queued > 0 {
            parts.push(tr_f!("{n} queued", n = self.queued));
        }
        if self.sending > 0 {
            parts.push(tr_f!("{n} sending", n = self.sending));
        }
        if self.refused > 0 {
            parts.push(tr_f!("{n} not sent", n = self.refused));
        }
        if self.unknown > 0 {
            parts.push(tr_f!("{n} may not have arrived", n = self.unknown));
        }
        if self.left_out > 0 {
            parts.push(tr_f!("{n} left out", n = self.left_out));
        }
        parts.join(" \u{b7} ")
    }
}

/// Where the reply would go as the sheet stands (`Group::preview`): the rows that are ticked and can take it, each by its name and its exact place, and the rows that are ticked and cannot take it now, with why.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preview {
    pub goes: Vec<String>,
    pub left_out: Vec<(String, String)>,
}

impl Preview {
    /// The line that says who gets the reply; none where nobody does.
    pub fn goes_words(&self) -> Option<String> {
        if self.goes.is_empty() {
            return None;
        }
        let list = self.goes.join("; ");
        Some(tr_f!("Goes to: {list}", list = list))
    }

    /// The line that says who is ticked and cannot take the reply now, and why; none where nobody is.
    pub fn left_words(&self) -> Option<String> {
        if self.left_out.is_empty() {
            return None;
        }
        let list = self.left_out.iter().map(|(who, why)| format!("{who}: {why}")).collect::<Vec<_>>().join("; ");
        Some(tr_f!("Cannot take it now: {list}", list = list))
    }
}

#[cfg(test)]
#[path = "reply_group_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "reply_far_group_tests.rs"]
mod far_group_tests;

#[cfg(test)]
#[path = "reply_group_restore_tests.rs"]
mod restore_tests;
