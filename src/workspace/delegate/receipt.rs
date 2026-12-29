//! The count is a diff against the task's starting commit. Neither the
//! worker's index nor the Project's current folder is its baseline.
use super::{Access, Operation, Proof};
use crate::assistant_tasks::evidence::{Gap, Standing, Tally, Why};

/// Read-only helpers share a folder. No task baseline exists against
/// which to count files, even if the Project has pending edits.
pub(super) fn shared(task: &Operation) -> bool {
    task.access == Access::Read && task.place.is_none()
}

/// History can arrive before the helper log. A shared folder cannot
/// certify checks, and a mismatched log must not inherit even the tally.
pub(super) fn shared_counts(standing: &Standing, gaps: &[Gap], checks: Tally) -> Option<Tally> {
    if !matches!(standing, Standing::Unavailable { why: Why::NoWorktree })
        || !gaps.contains(&Gap::NoChecks)
        || gaps.iter().any(|gap| matches!(gap, Gap::Withheld | Gap::ThreadMismatch { .. }))
        || checks == Tally::default()
    {
        return None;
    }
    Some(checks.for_files(false))
}

pub(super) fn changes(task: &Operation, proof: &Proof, stale: bool) -> String {
    let summary = change_summary(task, proof, stale);
    match task.delivered_image_digest() {
        Some(digest) => {
            let fingerprint = format!("sha256:{digest}");
            format!("{summary} · {} · {fingerprint}", tr!("Image"))
        }
        None => summary,
    }
}

fn change_summary(task: &Operation, proof: &Proof, stale: bool) -> String {
    if shared(task) {
        return tr!("No separate Worktree").to_string();
    }
    let Some(place) = task.place.as_ref().filter(|_| proof.has_snapshot() && !proof.partial) else {
        return tr!("Changes unverified").to_string();
    };
    let files = proof.files;
    let count = if stale {
        tr_n!(files, "{n} file changed · Stale result", "{n} files changed · Stale result")
    } else {
        tr_n!(files, "{n} file changed", "{n} files changed")
    };
    // Never present a legacy abbreviation as a verified commit.
    let base = &place.commit;
    if matches!(base.len(), 40 | 64) && base.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        tr_f!("Worktree vs. {base} · {count}", base = &base[..9], count = count)
    } else {
        format!("{} · {count}", tr!("Worktree changes since the original commit"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_history_recovers_only_unplaced_counts_and_yields_to_live_evidence() {
        use crate::assistant_tasks::evidence::Mismatch;

        let read = Standing::Unavailable { why: Why::NoWorktree };
        let checks = Tally { passed: 3, failed: 1, stale: 2, ..Tally::default() };
        let missing = [Gap::NoThread, Gap::NoChecks];
        let retry = || shared_counts(&read, &missing, checks).unwrap();
        let old = retry();
        assert_eq!(old.counted(), 0);
        assert_eq!(old.stale, checks.counted() + checks.stale);
        for denied in [Gap::Withheld, Gap::ThreadMismatch { which: Mismatch::Thread }, Gap::ThreadMismatch { which: Mismatch::Task }] {
            assert!(shared_counts(&read, &[Gap::NoChecks, denied], checks).is_none());
        }
        assert!(shared_counts(&Standing::Unavailable { why: Why::Gone }, &missing, checks).is_none());
        assert!(shared_counts(&Standing::Current, &missing, checks).is_none());
        assert!(shared_counts(&read, &missing, Tally::default()).is_none());
        assert_eq!(retry(), old);
        assert!(shared_counts(&read, &[], checks).is_none());
    }
}
