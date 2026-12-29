//! What a Thread does with a message of the person's that may not have reached its agent: ONE policy for every road a request takes (typed, spoken, and what an assistant makes for the
//! person later), with no window and no disk in it.
//!
//! Three witnesses say something about a message, and none of them says all of it:
//!
//! - the line to the session server (`session_sends::Outcome`) says whether the SERVER read the frame. That is the transport's word and an acknowledgement, nothing more: a server that read a
//!   message may still lose it before the agent has it (the agent's program ended, the computer went down), and an agent that has it is not done with it;
//! - the rows of the Thread say whether the agent TOOK IT UP: a message of the person's that stands in the rows was told by the agent's own program. The rows are COUNTED, never read: what a
//!   message says is no witness, because two messages of the same words are two, and a row that looks like it may be another message;
//! - the end of a turn after such a row says that the turn is OVER.
//!
//! So a message stands in one of six places (`Standing`) and the places are never mixed: `Accepted` is not `Taken`, and `Taken` is not `Finished`. What a Thread offers the person follows from
//! the place alone (`offer`), and is the same for every road. Nothing in here says a message again: what is offered is a press of the person's, once for each attempt, and it is asked again of
//! the Thread as it is THEN (`Who::moved_to`, `may_say_again`), so that no history, file or question of one Thread, account, folder, computer or agent is said into another.
//!
//! A message is named by an id that is made when it is handed to the line (`new_id`) and never by its words. The file that keeps what is open across a window that ends is `sends_kept`; the
//! window's side (`terminal::sends`, `chat_ui::unsent`) calls the functions here and holds none of these rules itself. This is the hook that a voice call or an assistant uses to hand a
//! request over: it makes a `Kept` for it with its own `Origin` and asks nothing else of the Thread.

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// Which road a request took to the agent. The road decides what is said of it and nothing else: whether the window may say it again by itself is never, for any of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// Written in the field of the Thread and sent with Return.
    Typed,
    /// Said into a call and handed to the Thread by the call (`voice`): never written in the field.
    Spoken,
    /// Made by an assistant for the person (`assistants`). No road makes one yet; it is here so that the day one does, it stands under the same policy and the same file.
    Assistant,
    /// One follow-up that the person wrote once for several Threads (`reply_group`): written in a sheet of its own, never in a Thread's field, and handed to each Thread by the road
    /// a spoken message takes. It stands under the same policy, so a Thread that does not know whether it has it offers the same card for it, and the Up arrow does not bring it back.
    Reply,
}

impl Origin {
    /// Whether the Up arrow of an empty field brings the message back by itself: only what the person wrote in that field does. A spoken or an assistant's request has no place in the history of
    /// the field, and what the person writes next is not to find it there.
    pub fn is_in_the_arrow(self) -> bool {
        self == Origin::Typed
    }
}

/// Where a message stands between the field and the end of the turn it began.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    /// Handed to the line, and the line has said nothing of it yet.
    Sending,
    /// It never left the window: the server cannot have it, and nor can the agent.
    NotSent,
    /// The server read it (the line's proof). The agent has not been seen to take it up.
    Accepted,
    /// The Thread shows it as a row of the person's: the agent took it up, as far as the rows say. A row is a word of the window's own program and not of the agent's disk, so the words stay in
    /// the file until the turn is over (`terminal::sends`), and a window that comes up without that row offers them as ones that may not have arrived.
    Taken,
    /// The Thread shows the turn that began from it as over: the agent has it for good, and nothing of it is kept.
    Finished,
    /// It may have gone and may not: the line ended before it was known, or the window ended while it was on its way and the Thread shows nothing that settles it.
    Unknown,
}

impl Standing {
    /// What the line's `Heard` makes of it: only a message that was on its way is read; one that stands somewhere else stays where it stands.
    pub fn heard(self) -> Standing {
        if self == Standing::Sending { Standing::Accepted } else { self }
    }

    /// What the line's `NotSent` makes of it.
    pub fn never_left(self) -> Standing {
        if self == Standing::Sending { Standing::NotSent } else { self }
    }

    /// What the line's `Unsure` makes of it.
    pub fn unsure(self) -> Standing {
        if self == Standing::Sending { Standing::Unknown } else { self }
    }

    /// What a message that was open when the window ended is, once the Thread that it was said in has been looked at and does not show it: nothing that was certain becomes uncertain, and
    /// nothing that was only on its way stays on its way, for nobody is following it any more.
    pub fn after_a_restart(self) -> Standing {
        match self {
            Standing::Sending | Standing::Accepted => Standing::Unknown,
            other => other,
        }
    }

    /// Whether the Thread may yet show it: the places where the rows are asked.
    pub fn is_open(self) -> bool {
        matches!(self, Standing::Sending | Standing::Accepted | Standing::Unknown)
    }

    /// Whether the agent has it, as far as the rows say.
    pub fn is_taken(self) -> bool {
        matches!(self, Standing::Taken | Standing::Finished)
    }
}

/// What the Thread shows, as two numbers that say nothing of any words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    /// How many messages of the person's the agent has taken up: the ones that have had their turn and the ones that wait for it.
    pub users: usize,
    /// How many of those come before the end of a turn: the first `ended` messages have a turn that is over after them.
    pub ended: usize,
}

/// What the book knows of one open message, for `settled`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pending {
    pub standing: Standing,
    /// How many messages of the person's the Thread showed when this one was handed to the line.
    pub rows_before: usize,
}

/// The row that each of `pending` (oldest first) brings to the Thread, counted among the messages of the person's that it shows (`Shown::users`): none for a message that has no row to come (it
/// never left, or the Thread shows it already). The agent takes messages up in the order that the line carried them, so the row of a message is the one after what the Thread showed when the
/// message was handed over, and after the row of the open message before it. A message that waits for its turn has its row all the same: this says where a message stands among the rows, and
/// the Thread's count of the rows that have had their turn says whether that row is one of them.
pub fn places(pending: &[Pending]) -> Vec<Option<usize>> {
    let mut last = 0usize;
    pending
        .iter()
        .map(|each| {
            each.standing.is_open().then(|| {
                last = each.rows_before.max(last) + 1;
                last
            })
        })
        .collect()
}

/// Whether the Thread shows the turn that began from the message at row `row` of the person's as over: the end of a turn after that row.
pub fn turn_is_over(row: usize, shown: Shown) -> bool {
    shown.ended >= row
}

/// The standing of each of `pending` (oldest first) once the Thread shows `shown`.
///
/// The agent takes messages up in the order that the line carried them, so the open messages, oldest first, each have a row to come (`places`). A message whose row is shown is `Taken` (or
/// `Finished` where a turn ended after the row). Where the Thread shows the rows of all the open messages, all of them have arrived. Where it shows only some, the first ones are taken up IF
/// none of those is `Unknown`: an `Unknown` message and one that came after it are told apart by no count (the line broke between them, and either may be the one that arrived), so nothing is
/// settled past it and what is left stays open, which is the side that loses no message. A message that never left (`NotSent`) has no row to come and is left as it is.
pub fn settled(pending: &[Pending], shown: Shown) -> Vec<Standing> {
    let mut now: Vec<Standing> = pending.iter().map(|each| each.standing).collect();
    let open: Vec<usize> = (0..pending.len()).filter(|at| pending[*at].standing.is_open()).collect();
    // The row that each open message brings, one after the other.
    let rows: Vec<usize> = places(pending).into_iter().flatten().collect();
    let arrived = rows.iter().take_while(|row| shown.users >= **row).count();
    let found = if arrived == open.len() {
        arrived
    } else {
        open.iter().take(arrived).take_while(|at| pending[**at].standing != Standing::Unknown).count()
    };
    for (nth, at) in open.iter().take(found).enumerate() {
        now[*at] = if turn_is_over(rows[nth], shown) { Standing::Finished } else { Standing::Taken };
    }
    now
}

/// How the person is warned before a message goes again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Again {
    /// The message never left: saying it again cannot say it twice.
    Plain,
    /// The agent may have it already: saying it again may ask for the same work twice.
    Warned,
}

/// What a Thread offers the person for a message that stands where it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub again: Again,
}

/// What is offered for a message of `origin` that stands at `standing`: nothing for a message that is on its way, read by the server and not yet seen, or taken up; for one that never left, to
/// bring its words back or to say it again; for one that may or may not have gone, the same with the warning. The road is a parameter so that the one policy is plain to see: it answers the
/// same for every road, and a test holds it so.
pub fn offer(origin: Origin, standing: Standing) -> Option<Offer> {
    let _ = origin;
    match standing {
        Standing::NotSent => Some(Offer { again: Again::Plain }),
        Standing::Unknown => Some(Offer { again: Again::Warned }),
        Standing::Sending | Standing::Accepted | Standing::Taken | Standing::Finished => None,
    }
}

/// What a message was said in: the six things that tell one Thread from another, as far as the person would call them different. The account is the NAME of its folder and never anything inside
/// it (`vendors::session_actions::Target` says the same of the same facts; the start of the agent's program is not one of them, because an agent that was started again and went back to the same
/// conversation is the Thread that the message was said in).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Who {
    /// The computer the agent runs on; empty for this one.
    pub host: String,
    /// The folder the Thread works in.
    pub project: String,
    /// The key of the agent's card.
    pub agent: String,
    /// The account the agent runs on.
    pub account: String,
    /// The agent's own name for the conversation, once it had said it.
    #[serde(default)]
    pub session: Option<String>,
}

/// What of a Thread is not what a message was said in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moved {
    Computer,
    Folder,
    Agent,
    Account,
    /// The agent's conversation is another one, or is not known now: what was written for the one before is not in it.
    Conversation,
}

impl Who {
    /// What of `now` is not what this was said in, the first that is, the hardest first. A message said before the agent had named its conversation belongs to the Thread whatever it names
    /// later; one said in a named conversation does not belong to a Thread that names another, or none.
    pub fn moved_to(&self, now: &Who) -> Option<Moved> {
        if self.host != now.host {
            return Some(Moved::Computer);
        }
        if self.project != now.project {
            return Some(Moved::Folder);
        }
        if self.agent != now.agent {
            return Some(Moved::Agent);
        }
        // An agent that tells no account has none to tell apart: an empty name on either side is no other account, and a name on both sides must be the same.
        if !self.account.is_empty() && !now.account.is_empty() && self.account != now.account {
            return Some(Moved::Account);
        }
        match (&self.session, &now.session) {
            (Some(was), Some(is)) if was != is => Some(Moved::Conversation),
            (Some(_), None) => Some(Moved::Conversation),
            _ => None,
        }
    }
}

/// A file that went with a message, as it was when the message was handed over: its path and what tells one file at that path from another.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptFile {
    pub path: String,
    /// Its size in bytes; 0 where it was not known.
    #[serde(default)]
    pub size: u64,
    /// When it was last changed, in seconds since 1970; 0 where it was not known.
    #[serde(default)]
    pub modified: u64,
}

/// What is wrong with a file that a message carried.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileProblem {
    /// There is no file at the path now.
    Missing(String),
    /// There is a file at the path, and it is not the one that went with the message.
    Changed(String),
}

/// The first of `files` that is not what it was, where `stat` says what is at a path now: its size and the time it changed, or none where there is no file.
pub fn files_problem(files: &[KeptFile], stat: impl Fn(&str) -> Option<(u64, u64)>) -> Option<FileProblem> {
    for file in files {
        match stat(&file.path) {
            None => return Some(FileProblem::Missing(file.path.clone())),
            Some(now) if (file.size, file.modified) != (0, 0) && now != (file.size, file.modified) => return Some(FileProblem::Changed(file.path.clone())),
            Some(_) => {}
        }
    }
    None
}

/// What the Thread is as a press of `Send again` finds it, apart from who it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The agent is up and takes words now (not starting, asleep, ended or being signed in).
    pub up: bool,
    /// A question of the agent's waits for the person.
    pub asking: bool,
    /// The spent budget of the Task stands over the field.
    pub budget_stops: bool,
}

/// Why a message is not said again now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Moved(Moved),
    File(FileProblem),
    Asking,
    Budget,
    NotUp,
}

/// Whether a message said in `was` may be said again in the Thread that is `now` as `facts` find it, with the files that went with it. The Thread that it is said in is the first thing asked: what
/// crosses from one Thread into another is the fault that no other fact mends. The files are asked last, with the disk.
pub fn may_say_again(was: &Who, now: &Who, facts: Facts, files: &[KeptFile], stat: impl Fn(&str) -> Option<(u64, u64)>) -> Result<(), Refusal> {
    if let Some(moved) = was.moved_to(now) {
        return Err(Refusal::Moved(moved));
    }
    if facts.asking {
        return Err(Refusal::Asking);
    }
    if facts.budget_stops {
        return Err(Refusal::Budget);
    }
    if !facts.up {
        return Err(Refusal::NotUp);
    }
    match files_problem(files, stat) {
        Some(problem) => Err(Refusal::File(problem)),
        None => Ok(()),
    }
}

/// Whether the agent may show no row of the person's for these words: a command of its own, a shell line, a note for its memory. A row that may never come is no proof that the words did not arrive, so such a message is followed until the server has read it and no longer.
pub fn may_show_no_row(words: &str) -> bool {
    words.trim_start().starts_with(['/', '!', '#'])
}

/// Whether the words of a message may be put back into the field of the Thread that is `now`: they are the person's own, so they come back to the Thread they were written in, whatever became of
/// its conversation since (the words are there to be written to the new one if the person wants), and to no other.
pub fn may_put_back(was: &Who, now: &Who) -> Result<(), Moved> {
    match was.moved_to(now) {
        None | Some(Moved::Conversation) => Ok(()),
        Some(moved) => Err(moved),
    }
}

/// A name for one attempt to say something, made when the words are handed to the line and kept with the record in the file: never made of the words, so that two messages of the same words,
/// with the same files or none, are two. It is unique among the ids of every run of the window: the first part is the run's own (the time it began, mixed with the process), the second counts.
pub fn new_id() -> String {
    static COUNT: AtomicU64 = AtomicU64::new(1);
    static RUN: OnceLock<u64> = OnceLock::new();
    let run = *RUN.get_or_init(|| {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|since| since.as_nanos() as u64).unwrap_or(0);
        (nanos ^ (u64::from(std::process::id()) << 40)).wrapping_mul(0x9e37_79b9_7f4a_7c15)
    });
    format!("{run:016x}-{:x}", COUNT.fetch_add(1, Ordering::Relaxed))
}

#[cfg(test)]
#[path = "send_policy_tests.rs"]
mod tests;
