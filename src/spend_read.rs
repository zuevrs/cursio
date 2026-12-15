//! What the agents used lately, read out of the way of the window: the days, the projects and the models of the Subscriptions page of the settings. It was the Usage foot's data
//! of the Sessions panel until `build280_subscriptions_place` took the foot out; the reading is the same, and it stands here because the page that shows it is no part of a workspace.
//!
//! One read of the files gives the last 7 days and the last 30 (`spends`), of the projects that were worked in last, on this computer or on the one that a window is the way to (`spend_in`:
//! the other computer is asked, and tells how long ago each of its sessions was at work). A day is one on the clock of THIS computer, for it is what the person reads the days by.

use crate::far::{self, Far, Question};
use crate::sessions;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// What the agents used is told for this many days (and for `MONTH`, which the switch of the page has as its other choice: one read of the files gives both), of this many projects
/// (the ones worked in last), and is read again when it is this old.
pub const DAYS: usize = 7;
pub const MONTH: usize = 30;
pub const PROJECTS: usize = 12;
/// The newest so many sessions of a project are read for it: a busy month of one project is a few hundred, and a session that is not one of these is not counted. A file that has not
/// changed since it was read is not read again, so this is not what a refresh costs.
pub const SESSIONS: usize = 600;
pub const FOR: Duration = Duration::from_secs(60);

/// Where the page reads from: the projects that were worked in last, the way to the computer they are on where it is not this one, and that computer's name.
#[derive(Clone, Default)]
pub struct Source {
    pub far: Option<Arc<Far>>,
    pub roots: Vec<PathBuf>,
    pub place: Option<String>,
    /// The window is on a computer that is not reached just now: nothing is read, and the page says so.
    pub away: bool,
}

/// What the agents used in the last 7 days and in the last 30, in that order, from the rows of the sessions that were read. A day is
/// one on the clock of this computer.
pub fn spends(rows: &[sessions::Used], now: SystemTime) -> (sessions::Spend, sessions::Spend) {
    let offset = sessions::utc_offset(now);
    (sessions::spend(rows, now, offset, DAYS), sessions::spend(rows, now, offset, MONTH))
}

/// What the agents used in the last days in these projects, from the sessions that are over: their files
/// are read (a file that has not changed since it was is not read again), and only those written to in the
/// days that are told of. For a thread that is not the window's.
fn read_here(roots: &[PathBuf]) -> (sessions::Spend, sessions::Spend) {
    let now = sessions::wall_now();
    let Some(homes) = sessions::Homes::here() else {
        return spends(&[], now);
    };
    // A day more than are told of: where the day ends depends on the clock. The month is read, and the week is the first days of it.
    let window = Duration::from_secs((MONTH as u64 + 1) * 86_400);
    let mut rows = Vec::new();
    let mut disk_ids = std::collections::HashSet::new();
    for root in roots {
        for past in sessions::earlier(root, &homes, SESSIONS, now) {
            if now.duration_since(past.at).is_ok_and(|age| age > window) {
                continue;
            }
            let Some(digest) = sessions::digest(&past) else { continue };
            let Some(usage) = digest.usage else { continue };
            disk_ids.insert((past.product, past.id));
            let models = digest.models;
            rows.push(sessions::Used { product: past.product, root: root.clone(), at: past.at, usage, models, cost_nanos: digest.cost_nanos });
        }
    }
    sessions::keep_digests();
    rows.extend(crate::thread_usage::used_for(roots, &disk_ids, now));
    spends_whole_from(&rows, now, crate::thread_usage::counted_from(now))
}

/// `spends`, told from which day the record of the Threads is whole (`thread_usage::counted_from`): what Cursio keeps of the Threads of agents that keep no record of their own is cut at a number of
/// records, the oldest first, and a week or a month that reaches back past the cut says from which day it is whole.
fn spends_whole_from(rows: &[sessions::Used], now: SystemTime, whole_from: Option<i64>) -> (sessions::Spend, sessions::Spend) {
    let (mut week, mut month) = spends(rows, now);
    week.counted_from(whole_from);
    month.counted_from(whole_from);
    (week, month)
}

#[cfg(test)]
mod cut_tests;

/// What the agents used in the last days in these projects, where the projects are: on this
/// computer, or on the one that `far` is the way to. The days are those of this computer's clock, for it is what the
/// user reads the days by: the other computer tells how long ago each session was at work.
pub fn spend_in(far: Option<&Arc<Far>>, roots: &[PathBuf]) -> Result<(sessions::Spend, sessions::Spend), String> {
    match far {
        None => Ok(read_here(roots)),
        Some(far) => {
            let told = far
                .ask(Question::Used {
                    roots: roots.iter().map(|root| far::text_of(root)).collect(),
                    most: SESSIONS,
                    // A day more than are told of: where the day ends depends on the clock.
                    days: MONTH as u32 + 1,
                })
                .map_err(|why| far::explained(&why, far.host()))?;
            let now = sessions::wall_now();
            let rows: Vec<sessions::Used> = told.used.iter().filter_map(|row| row.used(now)).collect();
            Ok(spends(&rows, now))
        }
    }
}
