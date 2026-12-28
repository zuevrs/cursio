//! Recaps belong to a parent message and a set of task rounds. Only receipts
//! go on disk. A request to stop and a visible reply both retire the batch.

use super::phase::{Outcome, Phase, Reason};
use super::record::Operation;
use crate::atomic_file;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::Path;

const MAX_AGE: u64 = 3600;
const ATTEMPTS: u8 = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecapBatch {
    pub request: String,
    key: String,
    latest: u64,
    lines: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecapAttempt {
    Wait,
    Wake { key: String, number: u8 },
    Publish { key: String, text: String },
    Fallback { key: String, text: String },
    Closed,
}

pub enum RecapOutcome<'a> {
    Poll,
    Reply(&'a str, &'a str),
    Silent(&'a str),
    Failed(&'a str),
    Delivered(&'a str),
    Stop,
}

#[derive(Default, Serialize, Deserialize)]
struct Receipt {
    sent: u8,
    pending: bool,
    fallback: bool,
    closed: bool,
}

impl RecapBatch {
    /// Supply every sibling, including open ones. Request ids must be scoped
    /// to their parent Thread. A stopped sibling never enters the wake input.
    pub fn gather<'a>(tasks: impl IntoIterator<Item = (&'a str, &'a Operation)>) -> Vec<Self> {
        let mut groups = BTreeMap::<&str, Vec<&Operation>>::new();
        for (request, task) in tasks {
            if request.is_empty() || task.stopping.is_some() || matches!(task.reason, Some(Reason::Stopped | Reason::StopUnproven))
                || matches!(task.outcome, Some(Outcome::Stopped | Outcome::Dropped | Outcome::Withdrawn)) {
                continue;
            }
            groups.entry(request).or_default().push(task);
        }
        groups.into_iter().filter_map(|(request, mut siblings)| {
            if siblings.iter().any(|task| task.phase != Phase::Ended || task.outcome.is_none()) {
                return None;
            }
            siblings.sort_by_key(|task| &task.id);
            siblings.dedup_by_key(|task| &task.id);
            let mut identity = request.to_owned();
            let mut latest = 0;
            let mut lines = Vec::new();
            for task in siblings {
                identity.push('/');
                identity.push_str(&task.id.report_key(task.round));
                latest = latest.max(task.report.as_ref().map_or(task.changed, |report| report.at));
                let title = super::one_line(&task.title);
                let title = crate::graphemes::head(&title, 80);
                lines.push(format!("{} — {}", title, task.outcome?.words()));
            }
            Some(Self { request: request.to_owned(), key: crate::sha256::hex(identity.as_bytes()), latest, lines })
        }).collect()
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn summary(&self) -> String {
        self.lines.join("\n")
    }

    /// Claim before waking. After a restart reconcile a pending key with the
    /// Thread before declaring silence. Fallback delivery is an upsert by key.
    pub fn advance(&self, folder: &Path, now: u64, busy: bool, event: RecapOutcome<'_>) -> io::Result<RecapAttempt> {
        atomic_file::make_private_folders(folder)?;
        let file = folder.join(format!("{}.json", self.key));
        let turn = crate::install::hold(&file);
        if turn.gave_up() {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let mut state: Receipt = match std::fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::other)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Receipt::default(),
            Err(error) => return Err(error),
        };
        if state.closed {
            return Ok(RecapAttempt::Closed);
        }
        let wake = format!("{}-{}", self.key, state.sent);
        let mut changed = true;
        match event {
            RecapOutcome::Stop => state.closed = true,
            RecapOutcome::Delivered(key) if key == self.key || (state.pending && key == wake) => state.closed = true,
            RecapOutcome::Reply(key, text) if state.pending && key == wake && !text.trim().is_empty() => {
                return Ok(RecapAttempt::Publish { key: self.key.clone(), text: text.to_owned() });
            }
            RecapOutcome::Reply(key, _) | RecapOutcome::Silent(key) | RecapOutcome::Failed(key) if state.pending && key == wake => state.pending = false,
            RecapOutcome::Poll => changed = false,
            _ => return Ok(RecapAttempt::Wait),
        }
        let action = if state.closed {
            RecapAttempt::Closed
        } else if busy || now < self.latest {
            RecapAttempt::Wait
        } else if state.fallback || now - self.latest >= MAX_AGE || (!state.pending && state.sent >= ATTEMPTS) {
            changed |= !state.fallback;
            state.fallback = true;
            state.pending = false;
            RecapAttempt::Fallback { key: self.key.clone(), text: self.summary() }
        } else if state.pending {
            RecapAttempt::Wait
        } else {
            state.sent += 1;
            state.pending = true;
            changed = true;
            RecapAttempt::Wake { key: format!("{}-{}", self.key, state.sent), number: state.sent }
        };
        if changed {
            let bytes = serde_json::to_vec(&state).map_err(io::Error::other)?;
            atomic_file::write(&file, &bytes, atomic_file::PRIVATE)?;
        }
        Ok(action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::fakes::Rig;

    fn ended(rig: &Rig, press: &str) -> Operation {
        let mut task = rig.op(&rig.running(press).0);
        task.phase = Phase::Ended;
        task.outcome = Some(Outcome::Done);
        task.changed = 10;
        task
    }

    #[test]
    fn siblings_settle_together_and_stopped_work_never_counts() {
        let rig = Rig::new("recap-group");
        let a = ended(&rig, "a");
        let mut b = ended(&rig, "b");
        let pair = RecapBatch::gather([("p", &b), ("p", &a)]);
        assert_eq!(pair.len(), 1);
        assert_eq!(pair, RecapBatch::gather([("p", &a), ("p", &b), ("p", &a)]));
        assert_eq!(RecapBatch::gather([("q", &a), ("p", &b)]).len(), 2);
        b.round += 1;
        assert_ne!(pair, RecapBatch::gather([("p", &a), ("p", &b)]));
        b.phase = Phase::Running;
        assert!(RecapBatch::gather([("p", &a), ("p", &b)]).is_empty());
        b.phase = Phase::Interrupted;
        b.reason = Some(Reason::Stopped);
        assert_eq!(RecapBatch::gather([("p", &a), ("p", &b)]), RecapBatch::gather([("p", &a)]));
        b.phase = Phase::Ended;
        b.reason = None;
        b.outcome = Some(Outcome::Stopped);
        assert!(RecapBatch::gather([("p", &b)]).is_empty());
    }

    #[test]
    fn retries_survive_restart_and_fallback_has_one_receipt() {
        let task = ended(&Rig::new("recap-retry"), "a");
        let batch = RecapBatch::gather([("p", &task)]).remove(0);
        let dir = crate::testkit::scratch::fresh("recap-receipts");
        let step = |event| batch.advance(&dir, 11, false, event).unwrap();
        assert_eq!(batch.advance(&dir, 11, true, RecapOutcome::Poll).unwrap(), RecapAttempt::Wait);
        let RecapAttempt::Wake { key: first, number: 1 } = step(RecapOutcome::Poll) else { panic!() };
        assert_eq!(step(RecapOutcome::Poll), RecapAttempt::Wait);
        let RecapAttempt::Wake { key: second, number: 2 } = step(RecapOutcome::Silent(&first)) else { panic!() };
        assert_eq!(step(RecapOutcome::Silent(&first)), RecapAttempt::Wait);
        let fallback = step(RecapOutcome::Failed(&second));
        assert!(matches!(fallback, RecapAttempt::Fallback { .. }));
        assert_eq!(fallback, step(RecapOutcome::Poll));
        assert_eq!(step(RecapOutcome::Delivered(batch.key())), RecapAttempt::Closed);
        assert_eq!(step(RecapOutcome::Poll), RecapAttempt::Closed);
    }

    #[test]
    fn only_a_current_visible_reply_can_be_published() {
        let task = ended(&Rig::new("recap-visible"), "a");
        let batch = RecapBatch::gather([("p", &task)]).remove(0);
        let dir = crate::testkit::scratch::fresh("recap-visible");
        let RecapAttempt::Wake { key, .. } = batch.advance(&dir, 10, false, RecapOutcome::Poll).unwrap() else { panic!() };
        let reply = RecapOutcome::Reply("stale", "result");
        assert_eq!(batch.advance(&dir, 11, false, reply).unwrap(), RecapAttempt::Wait);
        let reply = RecapOutcome::Reply(&key, "result");
        assert!(matches!(batch.advance(&dir, 11, false, reply).unwrap(), RecapAttempt::Publish { .. }));
        batch.advance(&dir, 11, false, RecapOutcome::Delivered(batch.key())).unwrap();
        let reply = RecapOutcome::Reply(&key, "late");
        assert_eq!(batch.advance(&dir, 12, false, reply).unwrap(), RecapAttempt::Closed);
    }

    #[test]
    fn expired_work_cannot_wake_and_stop_retires_pending_wakes() {
        let task = ended(&Rig::new("recap-age"), "a");
        let batch = RecapBatch::gather([("p", &task)]).remove(0);
        let dir = crate::testkit::scratch::fresh("recap-expiry");
        let RecapAttempt::Wake { key, .. } = batch.advance(&dir, 10, false, RecapOutcome::Poll).unwrap() else { panic!() };
        assert!(matches!(batch.advance(&dir, 10 + MAX_AGE, false, RecapOutcome::Poll).unwrap(), RecapAttempt::Fallback { .. }));
        assert_eq!(batch.advance(&dir, 12, false, RecapOutcome::Stop).unwrap(), RecapAttempt::Closed);
        assert_eq!(batch.advance(&dir, 13, false, RecapOutcome::Silent(&key)).unwrap(), RecapAttempt::Closed);
    }
}
