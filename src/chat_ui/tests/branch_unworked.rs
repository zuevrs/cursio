//! What the Thread remembers of the branches that its agent worked on, and the one rule that comes of it (b3382): the folder is on a branch that the agent has not worked on where it worked on
//! another branch of this folder and never on this one. Pure: `Record::see` takes the branch of every frame in which the agent is at work, `Record::unworked` is the rule, and `chain` says it as
//! one more part of the tip, after the rest. The window draws it in `window_tests/branch_unworked.rs`.

use crate::chat_ui::branch_chip::{BranchChip, BranchTone, ChainFacts, UNWORKED, WhereNow, chain};
use crate::chat_ui::branch_notice::Record;

fn on(branch: &str) -> WhereNow {
    WhereNow { branch: Some(branch.to_string()), worktree: false }
}

fn here(path: &str) -> ChainFacts<'static> {
    let path: &'static str = Box::leak(path.to_string().into_boxed_str());
    ChainFacts { path, computer: None, this_mac: "MacBook Roman", now: None, pull_request: None, unworked: false }
}

#[test]
fn a_branch_is_unworked_only_where_the_agent_worked_on_another_of_the_folder_and_never_on_this_one() {
    let (main, feature) = (on("main"), on("feature/x"));
    let mut record = Record::default();
    // Nothing is done yet: no branch is one that the agent has not worked on, as none is one that it has.
    record.see("~/w", Some(&main), false, 0);
    assert!(!record.unworked(Some(&main)));
    assert!(!record.unworked(Some(&feature)), "a Thread whose agent has done nothing has no branch to be unworked on");
    // The agent works on main, in as many frames as it takes.
    for _ in 0..3 {
        record.see("~/w", Some(&main), true, 1);
    }
    assert!(!record.unworked(Some(&main)), "it worked here");
    assert!(record.unworked(Some(&feature)), "and not there");
    // The folder was switched under the Thread: the branch stays unworked frame after frame, the agent at work or not (the line that says the Thread will move is the notice's).
    for _ in 0..3 {
        record.see("~/w", Some(&feature), false, 1);
        assert!(record.unworked(Some(&feature)));
    }
    // A message goes and the agent works on the new branch: it is worked on from then on, and main still is, whichever the folder is on.
    record.see("~/w", Some(&feature), true, 2);
    assert!(!record.unworked(Some(&feature)));
    assert!(!record.unworked(Some(&main)), "what was seen of the work stays, and does not move with the folder");
    // Another folder is the start of another Thread's story: what was seen of the first is forgotten.
    record.see("~/other", Some(&feature), false, 2);
    assert!(!record.unworked(Some(&feature)) && !record.unworked(Some(&main)));
}

#[test]
fn a_worktree_a_folder_that_is_no_repository_and_a_blank_name_are_never_unworked_and_a_frame_that_knows_nothing_forgets_nothing() {
    let mut record = Record::default();
    for _ in 0..2 {
        record.see("~/w", Some(&on("main")), true, 1);
    }
    assert!(!record.unworked(None), "no source says nothing");
    assert!(!record.unworked(Some(&WhereNow::default())), "no repository");
    assert!(!record.unworked(Some(&WhereNow { branch: Some("cursio/t".into()), worktree: true })), "a Worktree has its own branch that nobody switches under it");
    assert!(!record.unworked(Some(&on("  "))), "a blank name is no branch");
    assert!(record.unworked(Some(&on("feature/y"))));
    // The window that does not know where the folder stands for a frame (no source, no repository yet) does not make the Thread forget where its agent worked.
    record.see("~/w", None, false, 1);
    record.see("~/w", Some(&WhereNow::default()), false, 1);
    assert!(record.unworked(Some(&on("feature/y"))), "the same folder: what was seen of it is kept");
    assert!(!record.unworked(Some(&on("main"))));
}

#[test]
fn the_memory_is_a_few_branches_and_not_a_log() {
    let mut record = Record::default();
    for n in 0..40 {
        let branch = on(&format!("branch-{n}"));
        record.see("~/w", Some(&branch), true, 1);
        record.see("~/w", Some(&branch), true, 1);
    }
    assert!(!record.unworked(Some(&on("branch-39"))), "the last is kept");
    assert!(record.unworked(Some(&on("branch-0"))), "the first is long gone");
}

#[test]
fn the_tip_says_it_after_the_rest_as_one_more_quiet_part_and_only_where_it_is_asked() {
    let now = on("feature/chain");
    let pull_request = BranchChip { words: "#13 \u{b7} 2 checks running".into(), tone: Some(BranchTone::Waiting) };
    let said = |unworked: bool| chain(&ChainFacts { now: Some(&now), pull_request: Some(&pull_request), unworked, ..here("~/work/alpha") }).unwrap().more;
    let (quiet, warned) = (said(false), said(true));
    assert_eq!(warned, format!("{quiet} \u{b7} {}", tr!(UNWORKED)), "one part more, after the pull request and the rest");
    // A folder that stands on no branch, and a Worktree, have nothing that it is said of, whatever the facts say.
    let bare = chain(&ChainFacts { unworked: true, ..here("~/notes") }).unwrap().more;
    assert_eq!(bare, chain(&here("~/notes")).unwrap().more);
    let tree = WhereNow { branch: Some("cursio/fix".into()), worktree: true };
    let said_of_tree = chain(&ChainFacts { now: Some(&tree), unworked: true, ..here("~/work/alpha-fix") }).unwrap().more;
    assert_eq!(said_of_tree, chain(&ChainFacts { now: Some(&tree), ..here("~/work/alpha-fix") }).unwrap().more);
}
