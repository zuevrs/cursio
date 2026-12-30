//! Request limits supplement the task book's locked start and approval checks.
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_DEPTH: u32 = 3;
pub const MAX_HANDOFFS: usize = 4;
pub const STALL_SECS: u64 = 45 * 60;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Budget(usize);

impl Default for Budget {
    fn default() -> Self { Self(8) }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Limit { Depth, Handoffs, Parallel }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Start { AwaitingStart, Ready }

impl Start {
    pub fn for_permission(ask: bool) -> Self {
        if ask { Self::AwaitingStart } else { Self::Ready }
    }
}

impl Budget {
    pub fn new(parallel: usize) -> Result<Self, Limit> {
        (1..=12).contains(&parallel).then_some(Self(parallel)).ok_or(Limit::Parallel)
    }

    pub fn parallel(self) -> usize { self.0 }

    pub fn permit(self, depth: u32, handed: usize, active: usize, ask: bool) -> Result<Start, Limit> {
        if !(1..=MAX_DEPTH).contains(&depth) { return Err(Limit::Depth) }
        if handed >= MAX_HANDOFFS { return Err(Limit::Handoffs) }
        if active >= self.parallel() { return Err(Limit::Parallel) }
        Ok(Start::for_permission(ask))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorkerHealth {
    WaitingForYou,
    Disconnected,
    NotStarted,
    StalledTool { tool_name: String, elapsed_secs: u64 },
    Working,
    Completed,
    Failed,
    Stopped,
}

impl WorkerHealth {
    pub fn live(started: bool, connected: bool, pending: bool, tool: Option<(&str, u64)>) -> Self {
        if !started { return Self::NotStarted }
        if !connected { return Self::Disconnected }
        if pending { return Self::WaitingForYou }
        if let Some((name, elapsed_secs)) = tool.filter(|(_, elapsed)| *elapsed >= STALL_SECS) {
            return Self::StalledTool { tool_name: name.to_owned(), elapsed_secs };
        }
        Self::Working
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worker {
    /// The operation and round together form the stable worker identity.
    pub key: String,
    pub health: WorkerHealth,
    pub summary: String,
    pub thread: Option<u32>,
    /// An evidence row is addressed by the parent and worker panes.
    pub diff: Option<(u32, u32)>,
    pub verified_paths: Option<Vec<String>>,
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct DelegationRecap {
    pub request: String,
    pub workers: Vec<Worker>,
    pub completed: usize,
    pub failed: usize,
    pub stopped: usize,
    pub waiting: usize,
    pub working: usize,
    /// None means evidence is incomplete. Never infer changes from prose.
    pub changed_files: Option<usize>,
}

impl DelegationRecap {
    pub fn gather(request: &str, rows: impl IntoIterator<Item = (String, Worker)>) -> Self {
        let mut unique = BTreeMap::new();
        for (owner, row) in rows {
            if !request.is_empty() && owner == request { unique.insert(row.key.clone(), row); }
        }
        let mut recap = Self { request: request.into(), ..Self::default() };
        let mut paths = BTreeSet::new();
        let mut complete = !unique.is_empty();
        for row in unique.into_values() {
            match row.health {
                WorkerHealth::Completed => recap.completed += 1,
                WorkerHealth::Failed => recap.failed += 1,
                WorkerHealth::Stopped => recap.stopped += 1,
                WorkerHealth::Working => recap.working += 1,
                _ => recap.waiting += 1,
            }
            if let Some(known) = &row.verified_paths { paths.extend(known.iter().cloned()); } else { complete = false; }
            recap.workers.push(row);
        }
        recap.changed_files = complete.then_some(paths.len());
        recap
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_and_limits_are_independent() {
        let budget = Budget::default();
        assert_eq!(budget.parallel(), 8);
        assert_eq!(budget.permit(3, 3, 7, true), Ok(Start::AwaitingStart));
        assert_eq!(budget.permit(1, 0, 0, false), Ok(Start::Ready));
        assert_eq!(budget.permit(4, 0, 0, false), Err(Limit::Depth));
        assert_eq!(budget.permit(1, 4, 0, true), Err(Limit::Handoffs));
        assert_eq!(budget.permit(1, 1, 8, false), Err(Limit::Parallel));
        assert!(Budget::new(0).is_err() && Budget::new(13).is_err());
        for n in 1..=12 {
            let b = Budget::new(n).unwrap();
            assert!(b.permit(1, 0, n-1, true).is_ok());
            assert_eq!(b.permit(1, 0, n, false), Err(Limit::Parallel));
        }
    }

    #[test]
    fn no_output_alone_is_never_failure() {
        use WorkerHealth::*;
        let stalled = Some(("read", STALL_SECS));
        assert_eq!(WorkerHealth::live(false, false, false, None), NotStarted);
        assert_eq!(WorkerHealth::live(true, false, true, stalled), Disconnected);
        assert_eq!(WorkerHealth::live(true, true, true, stalled), WaitingForYou);
        assert_eq!(WorkerHealth::live(true, true, false, stalled), StalledTool { tool_name: "read".into(), elapsed_secs: STALL_SECS });
        assert_eq!(WorkerHealth::live(true, true, false, Some(("read", STALL_SECS-1))), Working);
        assert_eq!(WorkerHealth::live(true, true, false, None), Working);
    }

    #[test]
    fn request_owns_one_row_per_worker_and_only_verified_files() {
        use WorkerHealth::*;
        let row = |key: &str, health| Worker { key: key.into(), health, summary: key.into(), thread: Some(5),
            diff: Some((2, 5)), verified_paths: Some(vec!["shared".into(), key.into()]) };
        let rows = [("a".into(), row("1", Working)), ("a".into(), row("1", Completed)), ("a".into(), row("2", Failed)),
            ("b".into(), row("x", Completed)), ("a".into(), row("3", Stopped)), ("a".into(), row("4", WaitingForYou))];
        let recap = DelegationRecap::gather("a", rows);
        assert_eq!((recap.completed, recap.failed, recap.stopped, recap.waiting, recap.working), (1, 1, 1, 1, 0));
        assert_eq!(recap.changed_files, Some(5));
        assert_eq!(recap.workers[0].diff, Some((2, 5)));
        let mut unknown = row("other", Completed);
        unknown.verified_paths = None;
        assert_eq!(DelegationRecap::gather("a", [("a".into(), unknown)]).changed_files, None);
    }
}
