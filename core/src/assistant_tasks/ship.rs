//! An offer can survive a restart. Permission to act on it cannot.
use super::id::OperationId;
use super::merge_proof::MergeProof;
use crate::atomic_file;
use serde::{Deserialize, Serialize};
use std::{io, path::Path};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskHead {
    pub operation_id: OperationId,
    pub revision: u64,
    pub head_sha: String,
    pub branch: String,
    pub base: String,
    /// Canonical host/owner/repository, never a URL containing credentials.
    pub repository: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    OpenPr,
    UpdateBranch(u64),
    MergePr(u64),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verification {
    pub repository: String,
    pub number: u64,
    pub base_sha: String,
    pub head_sha: String,
    pub diff_digest: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrOfferState {
    pub task: TaskHead,
    pub action: Action,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification: Option<Verification>,
}

impl PrOfferState {
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let bytes = serde_json::to_vec(self).map_err(io::Error::other)?;
        atomic_file::write(path, &bytes, atomic_file::PRIVATE)
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        serde_json::from_slice(&std::fs::read(path)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    /// The button owns the snapshot it displayed, even if the task changes before dispatch.
    pub fn press_from_button(&self) -> Press {
        Press(self.clone())
    }
}

/// Single use, deliberately neither serializable nor cloneable.
pub struct Press(PrOfferState);

impl Press {
    pub fn expected_head(&self) -> &str { &self.0.task.head_sha }
}

/// Read again after the press. A failed probe must abort the read, never imply a clean tree.
pub struct Checkout<'a> {
    pub task: &'a TaskHead,
    pub branch: Option<&'a str>,
    pub default_branch: &'a str,
    pub dirty: bool,
    pub remote: &'a str,
    pub push_repository: &'a str,
    /// Short remote-tracking name, e.g. origin/topic.
    pub upstream: Option<&'a str>,
    pub authenticated: bool,
    pub ahead_of_base: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShipRefusal {
    Detached, WrongBranch, DefaultBranch, Dirty, ForeignUpstream, MissingRemote,
    WrongRepository, NoAuth, NoChanges, StaleHead, StaleRevision, WrongTask,
    WrongAction, MissingPress, InvalidProof, StaleDiff, Diverged, IncompleteDiff, Unavailable, UncertainMerge, ReportChanged,
}

pub(crate) fn full_sha(sha: &str) -> bool {
    matches!(sha.len(), 40 | 64) && sha.bytes().all(|b| b.is_ascii_hexdigit()) && sha.bytes().any(|b| b != b'0')
}

#[derive(Debug, PartialEq, Eq)]
pub struct ShipPlan {
    offer: PrOfferState,
    remote: String,
}

impl ShipPlan {
    /// None means the lookup confirmed there is no PR. A failed lookup is not absence.
    pub fn prepare(now: &Checkout<'_>, proof: Option<&MergeProof>) -> Result<Self, ShipRefusal> {
        use ShipRefusal::*;
        let task = now.task;
        let branch = now.branch.filter(|b| !b.is_empty()).ok_or(Detached)?;
        if branch != task.branch { return Err(WrongBranch); }
        if matches!(branch, "main" | "master") || branch == now.default_branch || branch == task.base
            || now.default_branch.is_empty() || task.base.is_empty() {
            return Err(DefaultBranch);
        }
        if !full_sha(&task.head_sha) { return Err(StaleHead); }
        if now.dirty { return Err(Dirty); }
        if now.remote.trim().is_empty() || now.remote.starts_with('-') || now.push_repository.is_empty() {
            return Err(MissingRemote);
        }
        if task.repository != now.push_repository { return Err(WrongRepository); }
        if now.upstream.is_some_and(|name| name != format!("{}/{branch}", now.remote)) { return Err(ForeignUpstream); }
        if !now.authenticated { return Err(NoAuth); }
        if now.ahead_of_base == 0 { return Err(NoChanges); }
        let action = match proof {
            None => Action::OpenPr,
            Some(proof) => proof.action_for(task).ok_or(InvalidProof)?,
        };
        let verification = proof.and_then(MergeProof::verification).cloned();
        Ok(Self { offer: PrOfferState { task: task.clone(), action, verification }, remote: now.remote.to_owned() })
    }

    pub fn offer(&self) -> &PrOfferState { &self.offer }

    /// Consume both the fresh plan and the button event before handing anything to a writer.
    pub fn authorize(self, press: Option<Press>) -> Result<Authorized, ShipRefusal> {
        use ShipRefusal::*;
        let Press(seen) = press.ok_or(MissingPress)?;
        let task = &self.offer.task;
        if seen.task.operation_id != task.operation_id { return Err(WrongTask); }
        if seen.task.revision != task.revision { return Err(StaleRevision); }
        if seen.task.head_sha != task.head_sha { return Err(StaleHead); }
        if seen.task.repository != task.repository { return Err(WrongRepository); }
        if seen.task != *task { return Err(WrongBranch); }
        if seen.action != self.offer.action { return Err(WrongAction); }
        if seen.verification != self.offer.verification { return Err(StaleDiff); }
        Ok(Authorized(self))
    }
}

#[derive(Debug)]
pub struct Authorized(ShipPlan);

impl Authorized {
    /// Push the approved object, never whatever HEAD happens to be when git starts.
    pub fn into_request(self) -> (PrOfferState, String) { (self.0.offer, self.0.remote) }
}

#[cfg(test)]
pub(super) fn example() -> TaskHead {
    TaskHead {
        operation_id: OperationId::parse(&format!("task-{}", "a".repeat(32))).unwrap(),
        revision: 4, head_sha: "a".repeat(40), branch: "task/one".into(),
        base: "main".into(), repository: "github.com/team/project".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ShipRefusal::*;

    fn clean(task: &TaskHead) -> Checkout<'_> {
        Checkout { task, branch: Some(&task.branch), default_branch: "stable", dirty: false,
            remote: "origin", push_repository: &task.repository, upstream: Some("origin/task/one"),
            authenticated: true, ahead_of_base: 1 }
    }

    #[test]
    fn unsafe_checkouts_never_offer_a_push() {
        let task = example();
        let refuses = |now, why| assert_eq!(ShipPlan::prepare(&now, None), Err(why));
        refuses(Checkout { branch: None, ..clean(&task) }, Detached);
        refuses(Checkout { branch: Some("other"), ..clean(&task) }, WrongBranch);
        refuses(Checkout { dirty: true, ..clean(&task) }, Dirty);
        refuses(Checkout { remote: "", ..clean(&task) }, MissingRemote);
        refuses(Checkout { push_repository: "another", ..clean(&task) }, WrongRepository);
        refuses(Checkout { authenticated: false, ..clean(&task) }, NoAuth);
        refuses(Checkout { ahead_of_base: 0, ..clean(&task) }, NoChanges);
        for upstream in ["origin/main", "fork/task/one", "task/one"] {
            refuses(Checkout { upstream: Some(upstream), ..clean(&task) }, ForeignUpstream);
        }
        for branch in ["main", "master", "stable"] {
            let other = TaskHead { branch: branch.into(), ..example() };
            assert_eq!(ShipPlan::prepare(&clean(&other), None), Err(DefaultBranch));
        }
        let short = TaskHead { head_sha: "abc".into(), ..example() };
        assert_eq!(ShipPlan::prepare(&clean(&short), None), Err(StaleHead));
        assert!(ShipPlan::prepare(&Checkout { upstream: None, ..clean(&task) }, None).is_ok());
    }

    #[test]
    fn restored_offers_have_no_authority_and_a_press_cannot_follow_a_change() {
        let task = example();
        let plan = || ShipPlan::prepare(&clean(&task), None).unwrap();
        let offer = plan().offer().clone();
        let restored: PrOfferState = serde_json::from_slice(&serde_json::to_vec(&offer).unwrap()).unwrap();
        assert_eq!(plan().authorize(None).unwrap_err(), MissingPress);
        let refuses = |old, why| assert_eq!(plan().authorize(Some(Press(old))).unwrap_err(), why);
        let mut old = offer.clone();
        old.task.revision -= 1;
        refuses(old, StaleRevision);
        let mut old = offer.clone();
        old.task.head_sha = "b".repeat(40);
        refuses(old, StaleHead);
        let mut old = offer.clone();
        old.task.operation_id = OperationId::parse(&format!("task-{}", "b".repeat(32))).unwrap();
        refuses(old, WrongTask);
        refuses(PrOfferState { action: Action::MergePr(7), ..offer.clone() }, WrongAction);
        let (approved, remote) = plan().authorize(Some(Press(restored))).unwrap().into_request();
        assert_eq!(approved, offer);
        assert_eq!(remote, "origin");
    }
}
