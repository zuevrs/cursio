//! What the cache says of a shell whose file has not been read yet: the first look is answered at once and the file is read on a thread, so until that is over an empty list says nothing of the
//! shell (`Past::read`). The thread that reads is held by the test, so that the time before the read is a state that the test is in and not a race.

use super::*;
use crate::testkit::scratch::Scratch;
use std::sync::mpsc;

/// Waits for what a thread of the cache does, for as long as a slow machine may take.
fn wait_for(mut done: impl FnMut() -> bool) -> bool {
    for _ in 0..300 * crate::testkit::slack() {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    done()
}

#[test]
fn a_list_that_nothing_was_read_for_says_so_until_the_file_has_been_read() {
    let scratch = Scratch::new("history-read-once");
    let dir = scratch.create().to_path_buf();
    let path = dir.join("history");
    std::fs::write(&path, "one\ntwo\n").unwrap();
    // The place of the file is asked for on the thread that reads, which waits here until the test lets it go on.
    let (go, held) = mpsc::channel::<()>();
    let held = Mutex::new(held);
    let find: Find = Box::new(move |_, named| {
        let _ = held.lock().unwrap().recv();
        Some(PathBuf::from(named))
    });
    let cache = Cache::finding_with(Place::Here(path.to_str().unwrap().to_string()), Duration::ZERO, find);

    let before = cache.past(Kind::Bash);
    assert!(before.commands.is_empty() && !before.read, "the first look is answered at once, with nothing that was read");
    assert!(!cache.past(Kind::Bash).read, "and so is every look while the file is being read");

    go.send(()).unwrap();
    assert!(wait_for(|| cache.past(Kind::Bash).read), "the read comes to its end");
    let after = cache.past(Kind::Bash);
    assert_eq!(*after.commands, strings(&["two", "one"]), "and what it read is listed, the latest first");
}

#[test]
fn a_shell_that_has_no_file_is_read_too_and_has_no_commands() {
    let find: Find = Box::new(|_, _| None);
    let cache = Cache::finding_with(Place::Here(String::new()), Duration::ZERO, find);
    assert!(!cache.past(Kind::Zsh).read, "the first look has read nothing");
    assert!(wait_for(|| cache.past(Kind::Zsh).read), "finding that there is no file is the end of the look");
    assert!(cache.past(Kind::Zsh).commands.is_empty());
}

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}
