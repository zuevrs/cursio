//! A reply to the workers of a Manager that run on other Computers: which of them the sheet lists (`candidate_of`, `stand_of`) and what its Send does for the ones that the person ticked (`pass`).
//!
//! The sheet's rule is `reply_group`; this file is what is particular to a worker that is not a Thread of the window. Such a worker is known to the Manager's ledger (`dispatch::shown::Helper`):
//! the assignment that started it, the Computer and the pane there, and, once a look at that Computer found them, the run of its session server and the process of the pane. Everything here follows
//! from one fact: a pane's number means one pane only within one run of one session server, so a reply is never aimed by a number but by all of those together.
//!
//! - It is listed, never ticked for the person. How it stands is what the ledger last saw (`stand_of`): a worker that asks, is over, or that nothing confirms as the one that began is listed with its
//!   reason and cannot be ticked; one that works takes the words behind its turn.
//! - Just before the words go, the Computer is looked at again (`Computers::look`, the panes of that one worker) and the worker is judged on that answer alone (`judge`): the sheet's old word that it
//!   was free is never what decides. A Computer that does not answer, a link that does not say which run of the session server it spoke to, another run, another process in the pane, a pane that is
//!   not there, a program that has ended, an agent that asks: each is a refusal of that one worker, with its reason, and nothing is typed in its place into any other pane or Computer.
//! - A row that the sheet already knows to be closed (the ledger holds no such worker any more, or holds it in another place) is refused with that reason and is not looked for (`Job::of`): a worker that
//!   nothing holds is not searched for in a pane that has its number.
//! - The words are typed by `Computers::reply`, which confirms the aim again on the conversation that carries them. One worker is told at a time, in the order of the list, and a refusal of one never
//!   stops the others. A try that ends with no answer is `FarEnd::Lost` and is never made again from here.
//!
//! What it never does: type into a pane of this window, retarget a worker that moved, try a Computer other than the worker's, or choose a recipient.

use crate::dispatch::drive::{Aim, Ask, Computers, Replied};
use crate::dispatch::facts::{Doing, Facts};
use crate::dispatch::relay::Bound;
use crate::dispatch::shown::Helper;
use crate::reply_group::{Block, Candidate, Far, FarEnd, Row, Stand, Takes, Way, Why};
use crate::send_policy::{Moved, Who};

/// A worker on another Computer as a row of the sheet: where it is is the Computer and the pane that the ledger holds, tied to its assignment (`Far`), and no file goes to it (nothing of this
/// Computer's disk is there).
pub fn candidate_of(helper: &Helper) -> Candidate {
    Candidate {
        pane: helper.pane,
        who: Who { host: helper.computer.clone(), project: helper.project.clone(), agent: helper.agent.clone(), account: String::new(), session: None },
        tab: helper.name.clone(),
        folder: helper.project.clone(),
        computer: helper.computer.clone(),
        agent: helper.agent.clone(),
        how: String::new(),
        stand: stand_of(helper),
        takes: Takes { here: false, pictures: false },
        far: Some(Far { id: helper.id.clone(), bound: helper.bound.clone() }),
    }
}

/// How the worker stands as one to reply to, as the ledger last saw it. A worker in the screen of its agent takes no text as a Thread does, one that is over takes none, and one that no look has
/// bound to its pane (or whose link never said which run of the session server it spoke to) is not known to be at that number at all. A worker at work takes the words behind its turn.
pub fn stand_of(helper: &Helper) -> Stand {
    if helper.terminal {
        return Stand::Blocked(Block::NotThread);
    }
    if helper.ended {
        return Stand::Blocked(Block::Ended);
    }
    if helper.bound.is_none() {
        return Stand::Blocked(if helper.followed { Block::Starting } else { Block::Unconfirmed });
    }
    match helper.doing {
        Some(Doing::Asking) => Stand::Blocked(Block::Asking),
        Some(Doing::Working) => Stand::AtWork(Way::Queue),
        Some(Doing::Finished | Doing::Failed) | None => Stand::Free,
    }
}

/// One worker that the words are to be typed to, as its row held it when the person pressed Send: the row, the Computer and the pane there, and what the ledger bound to it. The job is the row's own
/// aim and nothing is looked up by the pane's number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    pub at: usize,
    pub computer: String,
    pub pane: u32,
    pub bound: Option<Bound>,
}

impl Job {
    /// The job of row `at`, or why the row is not told at all: the sheet already knows that the ledger holds no such worker any more (or holds it in another place), or that it has no Thread to write to,
    /// and a worker that nothing holds is not looked for in a pane that has its number. A row that is no worker on another Computer is no job of this file.
    pub fn of(at: usize, row: &Row) -> Result<Job, Why> {
        let Some(far) = row.cand.far.as_ref() else { return Err(Why::Block(Block::NotThread)) };
        match row.cand.stand {
            Stand::Blocked(block @ (Block::Gone | Block::NotThread)) => Err(Why::Block(block)),
            _ => Ok(Job { at, computer: row.cand.who.host.clone(), pane: row.cand.pane, bound: far.bound.clone() }),
        }
    }
}

/// Whether the worker of `job` may be told now, from what its Computer said just now (`facts`, asked for the panes of that worker alone), and the aim that the words are typed with when it may. Each
/// refusal says why in the sheet's own words, and the person may pick it for another try (`Why::may_try_again`), except one that says the worker moved: that one is never told again from a list that named
/// the old one.
pub fn judge(job: &Job, facts: &Facts) -> Result<(Way, Aim), Why> {
    if facts.down.is_some() {
        return Err(Why::Block(Block::Offline));
    }
    let Some(bound) = &job.bound else { return Err(Why::Block(Block::Unconfirmed)) };
    // A link that does not say which run of the session server answered cannot say that the number is the worker's.
    let (Some(server), Some(workers)) = (facts.server, facts.workers.as_ref()) else { return Err(Why::Block(Block::Unconfirmed)) };
    if server != bound.server {
        return Err(Why::Moved(Moved::Conversation));
    }
    let Some(worker) = workers.iter().find(|worker| worker.pane == job.pane) else { return Err(Why::Block(Block::Gone)) };
    if worker.pid != bound.pid {
        return Err(Why::Moved(Moved::Conversation));
    }
    if worker.ended.is_some() {
        return Err(Why::Block(Block::Ended));
    }
    let way = match worker.doing {
        Some(Doing::Asking) => return Err(Why::Block(Block::Asking)),
        Some(Doing::Working) => Way::Queue,
        Some(Doing::Finished | Doing::Failed) | None => Way::Turn,
    };
    Ok((way, Aim { computer: job.computer.clone(), pane: job.pane, server: bound.server, pid: bound.pid }))
}

/// What Send does for the workers on other Computers, away from the window's thread: for each job, in order, one look at its Computer (the panes of that one worker), a judgement on that answer, and
/// the words typed into the pane that the look confirmed, once. What each came to is `(row, FarEnd)`. A worker that cannot be told now is refused alone, and the next is tried all the same.
pub fn pass(world: &dyn Computers, jobs: &[Job], words: &str) -> Vec<(usize, FarEnd)> {
    jobs.iter()
        .map(|job| {
            let facts = world.look(Some(job.computer.as_str()), &Ask { folders: &[], agent: "", panes: &[job.pane] });
            let end = match judge(job, &facts) {
                Err(why) => FarEnd::Refused(why),
                Ok((way, aim)) => match world.reply(&aim, words) {
                    Replied::Taken => FarEnd::Taken(way),
                    Replied::Refused(why) => FarEnd::Refused(Why::Said(why)),
                    Replied::Lost(_) => FarEnd::Lost,
                },
            };
            (job.at, end)
        })
        .collect()
}

#[cfg(test)]
#[path = "reply_far_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "reply_far_retry_tests.rs"]
mod retry_tests;
