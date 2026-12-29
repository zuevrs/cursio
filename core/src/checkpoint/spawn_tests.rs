//! b2669: git is started by the start that tries again (`catalogue::spawn_until`), as every other program of the crate is. A start that fails for a moment
//! (`EAGAIN`, `EMFILE`, `ETXTBSY` while another thread forks, which a shard of thirteen thousand tests at a load of twenty makes now and then) made the
//! snapshot of a turn's start an error, "git did not start", and a turn with no start has no end made for it, so a window was told "Undo off" for a turn that
//! had nothing wrong with its folder. What is pinned is the place: a test cannot make a fork fail for a moment, but `refuse_programs` counts each start that goes
//! through the one that tries again.

#[cfg(all(unix, feature = "offscreen"))]
use super::*;

#[cfg(all(unix, feature = "offscreen"))]
#[test]
fn each_start_of_git_is_made_by_the_start_that_tries_again() {
    if crate::disk::git().is_none() {
        return println!("SKIPPED: git is not here");
    }
    let git = Git::new(&std::env::temp_dir(), Duration::from_secs(5));
    crate::catalogue::refuse_programs(true);
    let said = git.say(&["--version"], None).err();
    let listed = git.listing(&["--version"], |_| false).err();
    let refused = crate::catalogue::programs_refused();
    crate::catalogue::refuse_programs(false);
    assert_eq!(refused, 2, "the starts that the one that tries again was asked for: say {said:?}, listing {listed:?}");
    for error in [said, listed] {
        assert!(matches!(&error, Some(Error::Git(words)) if words.starts_with("git did not start: ")), "a start that fails says so: {error:?}");
    }
}
