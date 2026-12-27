//! The count is a diff against the task's starting commit. Neither the
//! worker's index nor the Project's current folder is its baseline.
use super::{Operation, Proof};

pub(super) fn changes(task: &Operation, proof: &Proof, stale: bool) -> String {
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
