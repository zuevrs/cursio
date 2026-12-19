//! Following a worker that began on another Computer, so that what it asks and how it ends come back to the Manager that handed it out, without the Manager looking for its pane (`cursio ps
//! --machine NAME`) and without starting the work a second time.
//!
//! A worker that began on this Computer wakes its Manager by itself (`--notify`): the session server knows which pane started it. The server of another Computer does not (it is sent no parent,
//! `real::start_args`), and nothing is given to it to find the Manager with: no login, no way back to this Computer, no right. The Computer that handed the work out does the looking instead, over
//! the same link that placed it, and tells its own Manager what it saw:
//! - It looks at the worker's pane when the steps of a placement go through the ledger (`drive::tick`, which the window's timer and `agent dispatch run` call), in the same look that frees the places of
//!   workers that are over. A look is one list of the far session server's panes: a request that any link of Cursio makes.
//! - It looks only over a link that is confirmed: the list must say which run of the far session server gave it (`Welcome::server_id`), and the first look binds that run and the process of the pane to
//!   the assignment. A pane number means one pane only within one run of one server, so a later look that finds another run, or another process in that pane, is not of the worker: the Manager is told
//!   once that it cannot be followed any more, and nothing that pane says is ever told as the worker's. A first look that comes too late after the start (`BIND_WITHIN`) cannot tell either, and says so.
//! - What the Manager is told is decided from the ledger and is written down BEFORE it is handed over (a claim, as a start is written down as sent), so that two programs that look at the same end tell
//!   it once. Unlike a start, a notice is harmless to repeat and costly to lose: a claim that nobody answered for `CLAIM_STALE` seconds is taken again, and a notice that the Manager's pane did not take
//!   (it waits for its user, its inbox is full) is handed over again every half minute for an hour, then let go of and counted.
//! - Nothing is started, stopped or typed to the worker. The words that tell the Manager how to answer a worker are the commands it already has, with `--machine NAME`.
//!
//! A worker of an older ledger has no relay (`Assignment::relay` is none), and so has a start that no Manager asked for and one that said `--notify off`.

use super::drive::Told;
use super::facts::{Doing, Facts};
use super::ledger::{Assignment, Ledger, State};
use serde::{Deserialize, Serialize};

/// How long after a worker began its pane may be looked at for the first time and still be taken for the worker's, in seconds. The answer of the start names a pane number, which is the worker's only
/// until the session server there is started again; a first look that comes later cannot tell whether it is.
pub const BIND_WITHIN: u64 = 600;

/// How long a worker is followed from its start, in seconds: as long as an assignment that is over is kept.
pub const FOLLOW_MOST: u64 = 24 * 3600;

/// How long a notice that the Manager's pane does not take is handed over again, in seconds from when it was decided, before it is let go of and counted: a Manager that waits for its person may
/// be away for a good while, and what its worker asked is still wanted when it is back.
pub const NOTICE_MOST: u64 = 3600;

/// How long a notice that a program claimed may stand with no answer written before another program takes it, in seconds: more than a hand-over is given, so that what is left is a program that
/// ended between the claim and the answer.
pub const CLAIM_STALE: u64 = 120;

/// How long a notice that was not taken waits before it is handed over again, in seconds.
const RETRY_AFTER: u64 = 30;

/// What a Manager is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The worker stopped for an answer or a permission.
    Asks,
    /// It did what it was asked.
    Finished,
    /// It stopped because something went wrong.
    Failed,
    /// Its program ended or its pane is gone.
    Gone,
    /// The pane is not known to be the worker's any more: its session server was started again, or another program runs in it.
    Moved,
    /// The first look at it came too late to tell that the pane is the worker's.
    Unconfirmed,
}

/// The run of the far session server and the process of the pane, as the first look at the worker found them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bound {
    pub server: u64,
    pub pid: u32,
}

/// Something that the Manager is to be told, and how far the telling has come.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notice {
    pub kind: Kind,
    /// What the worker said with it (what it asks, or why it failed), in one line with secrets taken out.
    pub said: Option<String>,
    /// When it was decided.
    pub made: u64,
    /// When a program claimed it to hand it over; none while it waits for a try.
    pub claimed: Option<u64>,
    /// How many hand-overs were not taken, and the earliest moment for the next.
    pub tries: u32,
    pub retry_at: u64,
    /// Why the last one was not taken.
    pub why: Option<String>,
}

/// What is followed of one worker, and what its Manager has been told of it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Relay {
    /// When the start was answered, in seconds since 1970.
    pub since: u64,
    /// The run of the far session server and the process of the pane, once a look has found them.
    pub bound: Option<Bound>,
    /// What the agent was doing when it was last told of or let pass, and the count that its server gave it: what was told is not told again, and a second end is news.
    pub handled: Option<(Doing, u64)>,
    /// What is to be told and is not told yet.
    pub notice: Option<Notice>,
    /// Why following has ended; none while the worker is followed. Nothing more is looked at once it has.
    pub ended: Option<String>,
    /// How many notices the Manager's pane took, and how many were let go of for want of a taker.
    pub told: u32,
    pub lost: u32,
}

/// The relay of a worker that began: none for work that no Manager asked for (nobody to tell) and for `--notify off` (the Manager said it wants nothing).
pub fn begin(manager: u32, notify: Option<&str>, now: u64) -> Option<Relay> {
    (manager != 0 && notify != Some("off")).then(|| Relay { since: now, ..Relay::default() })
}

/// A notice that a program holds to hand over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub id: String,
    pub manager: u32,
    /// The run of the session server that the Manager was a pane of when it asked, where that is known (`Assignment::manager_server`): the number is another pane's in a later run, so the notice
    /// is handed over only into a session of this one (`Computers::tell`).
    pub server: Option<u64>,
    pub kind: Kind,
    /// Which notice it is, and which claim of it: the answer is written down only for this one.
    pub made: u64,
    pub claimed: u64,
    /// The line that is typed to the Manager (`words::notice`).
    pub text: String,
}

impl Assignment {
    /// The Computer and the pane that are followed for it, while they are.
    pub fn followed(&self) -> Option<(&str, u32)> {
        self.relay.as_ref().filter(|relay| relay.ended.is_none())?;
        match &self.state {
            State::Started { computer: Some(name), pane, .. } | State::Over { computer: Some(name), pane, .. } => Some((name.as_str(), *pane)),
            _ => None,
        }
    }

    /// Whether something is still to be done for its Manager: the worker is followed, or a notice waits to be handed over.
    pub fn relaying(&self) -> bool {
        self.followed().is_some() || self.relay.as_ref().is_some_and(|relay| relay.notice.is_some())
    }
}

/// What one look at the worker's pane makes of it: what to tell (the kind and what the worker said), if anything. It binds the pane at the first look, and ends the following where there is no
/// more to follow.
fn decide(relay: &mut Relay, tells_ends: bool, facts: &Facts, pane: u32, now: u64) -> Option<(Kind, Option<String>)> {
    let end = |relay: &mut Relay, kind: Kind, why: &str, said: Option<String>| {
        relay.ended = Some(why.to_string());
        Some((kind, said))
    };
    if now.saturating_sub(relay.since) > FOLLOW_MOST {
        relay.ended = Some("it was followed for as long as it is kept".to_string());
        return None;
    }
    // Only a link that said which run of the far server answered, and how its panes stand, is a link that is confirmed. Anything less is not seen, and the next look tries again.
    let (Some(server), Some(workers)) = (facts.server, facts.workers.as_ref()) else { return None };
    let found = workers.iter().find(|worker| worker.pane == pane);
    let worker = match (relay.bound.clone(), found) {
        (None, Some(worker)) => {
            if now.saturating_sub(relay.since) > BIND_WITHIN {
                return end(relay, Kind::Unconfirmed, "its pane was first looked at too late to be known for the worker's", None);
            }
            relay.bound = Some(Bound { server, pid: worker.pid });
            worker
        }
        (None, None) => return end(relay, Kind::Gone, "its pane was gone at the first look", None),
        (Some(bound), Some(worker)) if bound.server == server && bound.pid == worker.pid => worker,
        (Some(_), Some(_)) => return end(relay, Kind::Moved, "its pane is not known to be the worker's any more", None),
        (Some(bound), None) if bound.server == server => return end(relay, Kind::Gone, "its pane is gone", None),
        // Another run of the far server: that it has no such pane says nothing of the worker's.
        (Some(_), None) => return end(relay, Kind::Moved, "its session server was started again", None),
    };
    if let Some(code) = worker.ended {
        let said = format!("its program ended with {code}");
        let told = (code != 0 || tells_ends).then(|| said.clone());
        relay.ended = Some(said);
        return told.map(|said| (Kind::Gone, Some(said)));
    }
    let doing = worker.doing?;
    let news = relay.handled.is_none_or(|(was, serial)| was != doing || (doing == Doing::Finished && worker.serial > serial));
    if news {
        relay.handled = Some((doing, worker.serial));
    }
    let kind = match doing {
        Doing::Working => return None,
        Doing::Asking => Kind::Asks,
        Doing::Finished if tells_ends => Kind::Finished,
        Doing::Finished => return None,
        Doing::Failed => Kind::Failed,
    };
    news.then(|| (kind, worker.said.clone()))
}

/// Whether the notice that `relay` holds is the one that `claim` was taken for, and the claim is the one that is held (`Notice::claimed`).
fn holds(relay: &Relay, claim: &Claim) -> bool {
    relay.notice.as_ref().is_some_and(|notice| notice.made == claim.made && notice.claimed == Some(claim.claimed))
}

impl Ledger {
    /// The Computers and panes that are followed.
    pub fn followed(&self) -> Vec<(String, u32)> {
        self.items.iter().filter_map(|item| item.followed().map(|(computer, pane)| (computer.to_string(), pane))).collect()
    }

    /// Holds what `computer` said of the panes in `asked` against the workers that are followed there, and decides what their Managers are to be told. Nothing is handed over here: a notice is
    /// written down as waiting. A worker that `facts` say nothing confirmed of is left as it is, and so is every one when the Computer could not be reached. Returns the assignments that have a
    /// notice now.
    pub fn relay_decide(&mut self, computer: &str, asked: &[u32], facts: &Facts, now: u64) -> Vec<String> {
        let mut decided = Vec::new();
        if facts.down.is_some() {
            return decided;
        }
        for item in &mut self.items {
            let Some((there, pane)) = item.followed().map(|(there, pane)| (there.to_string(), pane)) else { continue };
            if there != computer || !asked.contains(&pane) {
                continue;
            }
            let tells_ends = item.order.notify.as_deref() != Some("stuck");
            let Some(relay) = item.relay.as_mut() else { continue };
            let Some((kind, said)) = decide(relay, tells_ends, facts, pane, now) else { continue };
            relay.notice = Some(Notice { kind, said, made: now, claimed: None, tries: 0, retry_at: 0, why: None });
            decided.push(item.id.clone());
            // A pane that is not known to be the worker's is not one that is known to work: its place is free.
            if kind == Kind::Moved
                && let State::Started { computer, pane, .. } = item.state.clone()
            {
                item.state = State::Over { computer, pane, at: now };
                item.updated = now;
            }
        }
        decided
    }

    /// Claims every notice that is due to be handed to its Manager's pane: one that waits and whose time has come, and one whose claim nobody answered for `CLAIM_STALE` seconds. A program that
    /// gets a claim is the only one that hands that notice over; the others find it claimed.
    pub fn relay_take(&mut self, now: u64) -> Vec<Claim> {
        let mut due = Vec::new();
        for (at, item) in self.items.iter_mut().enumerate() {
            let Some(notice) = item.relay.as_mut().and_then(|relay| relay.notice.as_mut()) else { continue };
            let ready = match notice.claimed {
                None => now >= notice.retry_at,
                Some(claimed) => now.saturating_sub(claimed) > CLAIM_STALE,
            };
            if ready {
                notice.claimed = Some(now);
                due.push(at);
            }
        }
        due.into_iter()
            .filter_map(|at| {
                let item = &self.items[at];
                let notice = item.relay.as_ref()?.notice.as_ref()?;
                Some(Claim {
                    id: item.id.clone(),
                    manager: item.manager,
                    server: item.manager_server,
                    kind: notice.kind,
                    made: notice.made,
                    claimed: now,
                    text: super::words::notice(item, notice),
                })
            })
            .collect()
    }

    /// Whether `claim` is still the claim that the ledger holds for its notice, as it is right before the notice is handed over: not answered, not replaced by a newer notice, not let go of since (its
    /// Manager was closed, or its session ended) and not taken again by another program after `CLAIM_STALE`. Of the claims that one pass takes together, the later ones wait for the hand-overs before
    /// them, and what another program let go of in the meantime is not handed to anyone.
    pub fn relay_holds(&self, claim: &Claim) -> bool {
        self.get(&claim.id).and_then(|item| item.relay.as_ref()).is_some_and(|relay| holds(relay, claim))
    }

    /// Writes down what came of handing a claimed notice over. An answer for a notice that was replaced by a newer one is dropped. A notice that was taken is done; one that the Manager's pane did
    /// not take is handed over again later, and let go of (and counted) once it has had its tries; one for a Manager whose pane is gone ends the following.
    pub fn relay_told(&mut self, claim: &Claim, told: &Told, now: u64) {
        let Some(relay) = self.items.iter_mut().find(|item| item.id == claim.id).and_then(|item| item.relay.as_mut()) else { return };
        if !holds(relay, claim) {
            return;
        }
        match told {
            Told::Delivered => {
                relay.notice = None;
                relay.told += 1;
            }
            Told::Gone(why) => {
                relay.notice = None;
                relay.ended.get_or_insert_with(|| why.clone());
            }
            Told::Refused(why) => {
                let Some(notice) = relay.notice.as_mut() else { return };
                notice.tries += 1;
                notice.why = Some(why.clone());
                if now.saturating_sub(notice.made) > NOTICE_MOST {
                    relay.notice = None;
                    relay.lost += 1;
                } else {
                    notice.claimed = None;
                    notice.retry_at = now + RETRY_AFTER;
                }
            }
        }
    }

    /// Ends the following of the workers of Managers whose panes were closed, and lets go of what was to be told them: nobody is left to tell.
    pub fn relay_close(&mut self, closed: &[u32]) {
        for item in &mut self.items {
            let Some(relay) = item.relay.as_mut().filter(|_| item.manager != 0 && closed.contains(&item.manager)) else { continue };
            relay.notice = None;
            relay.ended.get_or_insert_with(|| "the Manager that asked for it was closed".to_string());
        }
    }
}
