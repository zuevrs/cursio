//! A pull's live patch compares two immutable commits, never the index or working files.
use super::*;
use crate::assistant_tasks::{merge_proof::LiveDiff, ship::full_sha};
use gitops::look::{Looked, Part};

impl GitWitness {
    pub fn committed(&self, root: &Path, base: &str, head: &str) -> Option<LiveDiff> {
        if !full_sha(base) || !full_sha(head) || base.len() != head.len() { return None }
        let git = crate::disk::git()?;
        let began = Instant::now();
        let read = |format: &[&str], bound: usize| {
            let time = self.bounds.time.checked_sub(began.elapsed())?;
            let mut args = vec!["--no-optional-locks", "--no-replace-objects", "-c", "core.fsmonitor=false",
                "-c", "core.quotepath=false", "diff", "--no-relative", "--no-color", "--no-ext-diff",
                "--no-textconv", "--ignore-submodules=none", "-M"];
            args.extend_from_slice(format);
            args.extend([base, head, "--"]);
            let ran = gitops::run_ending(&git, root, &args, &[("GIT_NO_LAZY_FETCH", "1")], None, time, true).ok()?;
            if !ran.ok() || ran.cut || ran.stdout.len() > bound { return None }
            Some(Part { bytes: ran.stdout, read: true, cut: false })
        };
        let against = read(&["--raw", "-z", "--no-abbrev"], self.bounds.listed)?;
        let counts = read(&["--numstat", "-z"], self.bounds.listed)?;
        let patch = read(&["-U0", "--full-index", "--src-prefix=a/", "--dst-prefix=b/"], self.bounds.patch)?;
        // Both sides are commits. There can be no untracked or uncommitted entries in these lists.
        let empty = Part { read: true, ..Part::default() };
        let looked = Looked { head: head.to_owned(), committed: against.clone(), against, counts, patch,
            uncommitted: empty.clone(), fresh: empty, ran_out: false };
        let changes = changes::read(&looked);
        let patch = tracked_patch(&looked, &changes);
        if !patch.whole || changes.partly { return None }
        Some(LiveDiff { base_sha: base.to_owned(), head_sha: head.to_owned(),
            digest: crate::sha256::hex(&looked.patch.bytes), changes, patch })
    }
}
