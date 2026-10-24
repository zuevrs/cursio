//! Which writers wait for the disk (b38): the asked cache does, once for each answer that is kept, and it is written seldom enough to.

use super::*;
use crate::atomic_file::kit;

fn kept(when: u64) -> Cache {
    Cache { agent: "Cursor Agent".into(), root: "/work/app".into(), machine: None, when, sessions: Vec::new() }
}

#[test]
fn an_answer_that_is_kept_is_on_the_disk_once_each_time_it_is_kept() {
    let dir = kit::folder("asked-sync");
    let before = kit::synced_here();
    save(&dir, &kept(1)).unwrap();
    assert_eq!(kit::synced_here() - before, 1);
    save(&dir, &kept(2)).unwrap();
    save(&dir, &Cache { machine: Some("macbox".into()), ..kept(3) }).unwrap();
    assert_eq!(kit::synced_here() - before, 3, "one wait for each answer, and none for what is not written");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_cache_waits_for_the_disk_only_because_an_agent_is_asked_this_seldom() {
    // The reason is in the doc of `save`: once in `EVERY` for an agent and a project (and for a click or a switch of a pane), from the
    // background executor. Where an agent is asked more often than this the wait is a cost again, and the decision is to be made anew.
    assert!(EVERY >= Duration::from_secs(600), "{EVERY:?}");
    assert!(!due(Some(&kept(1_000)), 1_000 + EVERY.as_secs() - 1), "an answer that is younger than EVERY is not asked for again");
}
