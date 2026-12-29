//! The git of a checkpoint forgets the variables that every place that starts git forgets (`gitops::forget_repository`): it takes the list from there, and has none of its own that a variable
//! would have to be added to twice.

use super::*;
use std::ffi::OsStr;

#[test]
fn git_started_by_a_checkpoint_forgets_what_every_place_that_starts_git_forgets() {
    let git = Git::new(Path::new("."), Duration::from_secs(5));
    let cmd = git.command(Path::new("git"), &["status"], false);
    for name in ["GIT_DIR", "GIT_QUARANTINE_PATH", "GIT_DIFF_OPTS", "GIT_EXTERNAL_DIFF"] {
        assert!(cmd.get_envs().any(|(key, value)| key == OsStr::new(name) && value.is_none()), "{name} is taken from what the checkpoint's git is given");
    }
}
