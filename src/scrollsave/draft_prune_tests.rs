//! The drafts of Threads that are gone are not kept for ever: one stays a month after it was last written, no more than `DRAFT_MAX_FILES` of them stay at all (the oldest go first), a file that was being
//! written goes after a minute, and the draft that was written just now is never the one that goes. It is the pause of the typing that tidies, as it writes.

use super::*;
use crate::atomic_file::kit;

/// `path` made to have been written `by` ago.
fn aged(path: &Path, by: Duration) {
    fs::File::options().write(true).open(path).unwrap().set_modified(SystemTime::now() - by).unwrap();
}

#[test]
fn a_draft_goes_a_month_after_it_was_last_written_and_the_others_are_not_touched() {
    let state = kit::folder("draft-prune-age");
    let key = |n: usize| vec![format!("chat-session::s-{n}")];
    for n in 0..3 {
        write_draft_in(&state, &key(n), &format!("words {n}")).unwrap();
    }
    aged(&draft_path(&state, &key(0)[0]), MAX_AGE + Duration::from_secs(3_600));
    aged(&draft_path(&state, &key(1)[0]), MAX_AGE - Duration::from_secs(3_600));
    write_draft_in(&state, &key(3), "words 3").unwrap();
    assert_eq!(read_draft_in(&state, &key(0)), None, "a draft of more than a month ago is gone");
    assert_eq!(read_draft_in(&state, &key(1)).as_deref(), Some("words 1"), "an hour short of a month it is not");
    assert_eq!(read_draft_in(&state, &key(2)).as_deref(), Some("words 2"));
    assert_eq!(read_draft_in(&state, &key(3)).as_deref(), Some("words 3"));
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn no_more_than_the_most_drafts_stay_and_the_oldest_are_the_ones_that_go() {
    let state = kit::folder("draft-prune-count");
    let folder = drafts_folder(&state);
    fs::create_dir_all(&folder).unwrap();
    let name = |n: usize| folder.join(format!("{n:016x}.draft"));
    let made = DRAFT_MAX_FILES + 20;
    // Each an hour older than the one after it, and the oldest under a month, so that it is the number that tidies and not the age.
    for n in 0..made {
        fs::write(name(n), format!("words {n}")).unwrap();
        aged(&name(n), Duration::from_secs(3_600 * (made - n) as u64));
    }
    let now = vec!["chat-session::just-now".to_string()];
    write_draft_in(&state, &now, "just now").unwrap();
    let left = fs::read_dir(&folder).unwrap().flatten().filter(|entry| entry.file_name().to_string_lossy().ends_with(".draft")).count();
    assert_eq!(left, DRAFT_MAX_FILES);
    assert_eq!(read_draft_in(&state, &now).as_deref(), Some("just now"), "what was just written is not among those that go");
    // One more than the room, and the 21 oldest are the ones that went.
    assert!(!name(20).exists() && name(21).exists());
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn a_file_that_was_being_written_goes_after_a_minute_and_not_before() {
    let state = kit::folder("draft-prune-part");
    let folder = drafts_folder(&state);
    fs::create_dir_all(&folder).unwrap();
    let (stale, fresh) = (folder.join(".a.part"), folder.join(".b.part"));
    fs::write(&stale, "half of a draft").unwrap();
    fs::write(&fresh, "half of a draft").unwrap();
    aged(&stale, Duration::from_secs(120));
    write_draft_in(&state, &["chat-session::s".to_string()], "words").unwrap();
    assert!(!stale.exists(), "a half of a draft that nobody is writing any more is tidied away");
    assert!(fresh.exists(), "and one that is being written at this moment is not");
    let _ = fs::remove_dir_all(&state);
}
