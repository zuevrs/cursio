//! The lock of an install: a start that finds one that is stale takes it away and goes on, and one that cannot be taken away is waited for like any other, up to the
//! end of the wait. To ask for it again at once, for ever, would keep a thread of a window at work for as long as another program has the file open.

#[cfg(windows)]
use super::*;
#[cfg(windows)]
use crate::testkit::scratch::Scratch;

#[cfg(windows)]
#[test]
fn a_stale_lock_that_another_program_has_open_is_waited_for_and_then_given_up_on() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let scratch = Scratch::new("adapters-stale-lock");
    let home = scratch.create().to_path_buf();
    let path = pointer(&home, "claude", "lock");
    // A process that is not there, and a time long gone: the lock is stale.
    fs::write(&path, "2147483647 1").unwrap();
    // Another program has the file open for reading and writing and lets nobody take it away (FILE_SHARE_READ | FILE_SHARE_WRITE).
    let held = OpenOptions::new().read(true).write(true).share_mode(1 | 2).open(&path).unwrap();
    let (told, listen) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let taken = Lock::take_with(&home, "claude", &mut |_| {}, Patience::flat(Duration::from_millis(300)));
        let _ = told.send(taken.map(|_| ()));
    });
    let answer = listen.recv_timeout(crate::testkit::slack_for(Duration::from_secs(10)));
    drop(held);
    assert_eq!(
        answer,
        Ok(Err(Failed::because(Reason::Busy, "another start is still installing it"))),
        "a lock that is stale and cannot be taken away was asked for again at once, and not waited for"
    );
}
