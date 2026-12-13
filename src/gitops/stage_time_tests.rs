//! How long a stage has before git is ended (`STAGE`): five thousand files took 48 seconds on a machine that was busy, and a call that is ended halfway leaves `index.lock` behind.

use super::*;

#[test]
fn a_stage_has_more_than_twice_what_five_thousand_files_took_and_no_more_than_a_commit() {
    assert!(STAGE >= Duration::from_secs(2 * 48), "{STAGE:?}: ended at the time of a write, a slow disk leaves a lock behind");
    assert!(STAGE > WRITE && STAGE <= HOOKS, "{STAGE:?}");
}
