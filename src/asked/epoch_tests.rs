//! A time that a file of Cursio's own keeps as seconds since 1970 (`Cache::when`, `Said::at`) and that no clock holds: `UNIX_EPOCH +
//! Duration::from_secs(u64::MAX)` panics in the addition, and the Sessions panel drew it on every frame, so a cache that was edited by hand
//! or damaged to such a number would have stopped the window at every start until the file was found and thrown away.

use super::*;
use crate::sessions::Product;

fn a_session(at: Option<u64>) -> Said {
    Said { agent: "Cursor Agent".into(), id: "s1".into(), cwd: "/work/app".into(), title: Some("Fix the parser".into()), at }
}

#[test]
fn a_time_that_no_clock_holds_is_1970_and_not_a_panic() {
    assert_eq!(time_of(0), UNIX_EPOCH);
    assert_eq!(time_of(1_700_000_000), UNIX_EPOCH + Duration::from_secs(1_700_000_000));
    let most = i64::MAX as u64;
    assert_eq!(time_of(most), UNIX_EPOCH + Duration::from_secs(most), "the last second a clock holds is still itself");
    for secs in [most + 1, u64::MAX / 2 + 1, u64::MAX - 1, u64::MAX] {
        assert_eq!(time_of(secs), UNIX_EPOCH, "{secs}");
    }
}

#[test]
fn a_cache_that_was_kept_with_such_a_time_is_read_and_listed_and_does_not_stop_the_window() {
    let dir = std::env::temp_dir().join(format!("cursio-asked-epoch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let root = Path::new("/work/app");
    let kept = Cache { agent: "Cursor Agent".into(), root: "/work/app".into(), machine: None, when: u64::MAX, sessions: vec![a_session(Some(u64::MAX)), a_session(None)] };
    save(&dir, &kept).expect("saved");
    let read = load(&dir, None, "Cursor Agent", root).expect("read back");
    assert_eq!((read.when, read.sessions[0].at), (u64::MAX, Some(u64::MAX)), "the file says what it says");
    // What the panel does with them: the time of a line, and the session as a row of the list.
    assert_eq!(read.sessions[0].when(), Some(UNIX_EPOCH));
    assert_eq!(read.sessions[0].past(Product::Cursor).at, UNIX_EPOCH);
    assert_eq!(time_of(read.when), UNIX_EPOCH);
    assert!(due(Some(&read), unix_now()), "an answer dated in the far future is not believed, and the agent is asked again");
    let _ = std::fs::remove_dir_all(&dir);
}
