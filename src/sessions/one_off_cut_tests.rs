//! The cut of the card's list of earlier sessions to the newest ones is made after what the card does not list (the one-off sessions of
//! "Write for me", dsh's logs) has been left out, not before (build164 s5).

use super::project_bound_tests::{claude_file, folder, homes_in};
use super::*;

#[test]
fn a_project_of_150_one_offs_and_100_sessions_lists_the_100() {
    let dir = folder("one-offs");
    let (now, root) = (SystemTime::now(), dir.join("proj"));
    std::fs::create_dir_all(&root).unwrap();
    let homes = homes_in(&dir);
    // The newest 150 are the one-off sessions of "Write for me" (their first words are the mark), written 100 seconds ago or more so that none
    // of them is taken for one that goes on; the 100 under them are the person's own.
    for n in 0..150u64 {
        claude_file(&homes.claude, &root, &format!("off-{n}"), "[Cursio one-off] write the message", 100 + n, now);
    }
    for n in 0..100u64 {
        claude_file(&homes.claude, &root, &format!("own-{n}"), "a question of mine", 1_000 + n, now);
    }
    // What the card is given is cut to 200 after the 150 are left out: all 100 are there. (Cut before, it had 50 of them.)
    let listed = earlier_listed(&root, &homes, 200, now);
    assert_eq!(listed.len(), 100, "the card lists the person's 100 sessions, not what is left of the newest 200 after the one-offs went");
    assert!(listed.iter().all(|past| past.id.starts_with("own-")), "{:?}", listed.iter().map(|past| past.id.as_str()).collect::<Vec<_>>());
    // `earlier` keeps the one-offs for `Spend` and is cut as it was: the newest 200 of all 250.
    let all = earlier(&root, &homes, 200, now);
    assert_eq!((all.len(), all.iter().filter(|past| past.id.starts_with("off-")).count()), (200, 150));
    let _ = std::fs::remove_dir_all(&dir);
}
