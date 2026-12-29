//! The fourth pass of the audit `night_hostile_sessions`: the list of what the agents answered is made by looking through each cache once. A cache is no more than `MOST_KEPT` bytes
//! and sessions of a letter for a title fit in that by the thousand (17,000 of them), so the caches of two agents are twice that. A list that looked through the rows it had made for each
//! session that it added took the square of their number in time: six seconds of CPU for the 17,000 of one agent, and 25 for the 34,000 of two.

use super::*;
use crate::testkit::mutate::thread_cpu_time;
use crate::testkit::scratch::Scratch;

/// The cache of `agent` for `root`, with `count` sessions in it, each in the folder and with a time of its own.
fn thousands(agent: &str, root: &Path, count: usize) -> Cache {
    let sessions = (0..count)
        .map(|n| Said { agent: String::new(), id: format!("s-{n}"), cwd: root.to_string_lossy().into_owned(), title: Some("t".into()), at: Some(1_700_000_000 + n as u64) })
        .collect();
    Cache { agent: agent.into(), root: root.to_string_lossy().into_owned(), machine: None, when: 1_700_000_000, sessions }
}

#[test]
fn the_caches_of_two_agents_of_17000_sessions_each_are_made_into_one_list_in_a_few_seconds() {
    let scratch = Scratch::new("asked-many");
    let root = scratch.create().to_path_buf();
    let caches = [thousands("Droid", &root, 17_000), thousands("Devin", &root, 17_000)];
    let began = thread_cpu_time();
    let rows = shown(&caches, std::slice::from_ref(&root), &HashSet::new(), 100_000).rows;
    let took = thread_cpu_time().saturating_sub(began);
    assert_eq!(rows.len(), 34_000, "every session of both is a row: the ids are the same and the agents are two");
    assert!(took < Duration::from_secs(6), "34,000 sessions were made into a list in {took:?} of CPU");
    // The newest is first, and of two that came with one time the agent says which.
    assert_eq!(rows[0].id, "s-16999");
    assert_eq!((rows[0].agent.as_str(), rows[1].agent.as_str()), ("Devin", "Droid"));
}
