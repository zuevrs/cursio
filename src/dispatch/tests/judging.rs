//! What `judge` says of one Computer, one reason at a time: its room (the person's cap and what it reports), whether it holds the same project at the same commit, and whether the agent can
//! run there under the same account and model. Each test changes one thing about a Computer that fits, and says what that one thing costs.

use super::super::facts::{AgentFacts, Facts, Folder, Need, Seen};
use super::super::judge::{Allowance, Target, Verdict, Why, judge};
use crate::testkit::dispatch_sim::{FIRST, FOLDER, HEAD, need};

const NOW: u64 = 5_000;

fn allowance(workers: u32) -> Allowance {
    Allowance { name: "devbox".to_string(), workers, folders: vec![FOLDER.to_string()] }
}

fn repo(first: &str, head: &str, dirty: bool) -> Seen {
    Seen::Repo { first: first.to_string(), head: head.to_string(), dirty }
}

/// What a Computer that fits says.
fn fits() -> Facts {
    Facts {
        at: NOW,
        working: Some(0),
        limit: Some(0),
        folders: vec![Folder { path: FOLDER.to_string(), seen: repo(FIRST, HEAD, false) }],
        agent: Some(AgentFacts { found: true, account: None, spent: false, models: Some(vec!["fast".to_string()]) }),
        ..Facts::default()
    }
}

fn there(allowance: &Allowance, facts: &Facts, need: &Need, ours: u32) -> Verdict {
    judge(Target::There(allowance), facts, need, ours, NOW)
}

fn not(verdict: Verdict) -> Why {
    match verdict {
        Verdict::Not(why) => why,
        Verdict::Fits { folder } => panic!("it fits, in {folder:?}"),
    }
}

#[test]
fn a_computer_that_has_everything_fits_and_names_the_folder_to_start_in() {
    assert_eq!(there(&allowance(2), &fits(), &need(), 0), Verdict::Fits { folder: Some(FOLDER.to_string()) });
}

#[test]
fn a_computer_that_did_not_say_how_many_threads_work_is_not_free() {
    let mut facts = fits();
    facts.working = None;
    assert!(matches!(not(there(&allowance(2), &facts, &need(), 0)), Why::Unsaid { .. }));
    let mut facts = fits();
    facts.limit = None;
    assert!(matches!(not(there(&allowance(2), &facts, &need(), 0)), Why::Unsaid { .. }));
}

#[test]
fn a_computer_that_could_not_be_reached_says_why_and_is_not_chosen() {
    let facts = Facts::down("ssh: connection refused", NOW);
    assert_eq!(not(there(&allowance(2), &facts, &need(), 0)), Why::Offline { said: "ssh: connection refused".to_string() });
}

#[test]
fn what_a_computer_said_a_while_ago_is_not_trusted() {
    let mut facts = fits();
    facts.at = NOW - 60;
    assert_eq!(not(there(&allowance(2), &facts, &need(), 0)), Why::Stale { seconds: 60 });
}

#[test]
fn a_limit_that_is_reached_is_full_and_no_limit_is_zero() {
    let mut facts = fits();
    facts.working = Some(3);
    facts.limit = Some(3);
    assert_eq!(not(there(&allowance(2), &facts, &need(), 0)), Why::HostFull { working: 3, limit: 3 });
    facts.limit = Some(0);
    facts.working = Some(40);
    assert!(there(&allowance(2), &facts, &need(), 0).fits(), "0 is the settings' word for no limit");
}

#[test]
fn the_persons_cap_counts_the_workers_of_cursio_even_when_the_computer_says_it_is_free() {
    // The Computer reports nothing at work (those workers have not taken a turn yet): the cap is the person's, and it is counted here.
    assert_eq!(not(there(&allowance(2), &fits(), &need(), 2)), Why::OwnerFull { ours: 2, workers: 2 });
    assert!(there(&allowance(2), &fits(), &need(), 1).fits());
}

#[test]
fn a_computer_with_no_workers_allowed_is_not_allowed() {
    assert_eq!(not(there(&allowance(0), &fits(), &need(), 0)), Why::NotAllowed);
}

#[test]
fn a_folder_of_the_same_name_with_another_history_is_not_the_project() {
    let mut facts = fits();
    facts.folders = vec![Folder { path: FOLDER.to_string(), seen: repo("someone-elses-first-commit", HEAD, false) }];
    assert_eq!(not(there(&allowance(2), &facts, &need(), 0)), Why::ProjectMissing { named: Some(FOLDER.to_string()) });
}

#[test]
fn the_same_project_at_another_commit_is_refused_with_both_commits() {
    let mut facts = fits();
    facts.folders = vec![Folder { path: FOLDER.to_string(), seen: repo(FIRST, "9999999ccc", false) }];
    assert_eq!(not(there(&allowance(2), &facts, &need(), 0)), Why::Revision { folder: FOLDER.to_string(), there: "9999999ccc".to_string(), here: HEAD.to_string() });
}

#[test]
fn changes_there_that_are_not_committed_are_refused() {
    let mut facts = fits();
    facts.folders = vec![Folder { path: FOLDER.to_string(), seen: repo(FIRST, HEAD, true) }];
    assert_eq!(not(there(&allowance(2), &facts, &need(), 0)), Why::DirtyThere { folder: FOLDER.to_string() });
}

#[test]
fn changes_here_that_are_not_committed_keep_the_work_on_this_computer() {
    let mut dirty = need();
    dirty.project.as_mut().unwrap().dirty = true;
    assert_eq!(not(there(&allowance(2), &fits(), &dirty, 0)), Why::DirtyHere);
    assert!(judge(Target::Here, &fits(), &dirty, 0, NOW).fits(), "this Computer sees what the Manager sees");
}

#[test]
fn a_folder_that_is_no_git_project_has_no_other_computer_to_be_shown_on() {
    let mut loose = need();
    loose.project = None;
    assert_eq!(not(there(&allowance(2), &fits(), &loose, 0)), Why::NoProject);
}

#[test]
fn a_folder_that_is_missing_or_no_repository_is_no_project_and_one_that_cannot_be_read_is_not_said() {
    let mut facts = fits();
    facts.folders = vec![Folder { path: FOLDER.to_string(), seen: Seen::Missing }];
    assert_eq!(not(there(&allowance(2), &facts, &need(), 0)), Why::ProjectMissing { named: None });
    facts.folders = vec![Folder { path: FOLDER.to_string(), seen: Seen::NotRepo }];
    assert_eq!(not(there(&allowance(2), &facts, &need(), 0)), Why::ProjectMissing { named: None });
    facts.folders = vec![Folder { path: FOLDER.to_string(), seen: Seen::Unreadable { why: "permission denied".to_string() } }];
    assert!(matches!(not(there(&allowance(2), &facts, &need(), 0)), Why::Unsaid { .. }));
    facts.folders.clear();
    assert!(matches!(not(there(&allowance(2), &facts, &need(), 0)), Why::Unsaid { .. }), "a folder that it was not asked about, or did not answer for");
}

#[test]
fn a_computer_with_no_folder_listed_has_no_project_to_use() {
    let listed_none = Allowance { name: "devbox".to_string(), workers: 2, folders: Vec::new() };
    assert_eq!(not(there(&listed_none, &fits(), &need(), 0)), Why::NoFolderListed);
}

#[test]
fn the_clone_at_the_right_commit_is_found_among_several_folders() {
    let both = Allowance { name: "devbox".to_string(), workers: 2, folders: vec!["/old/app".to_string(), "/new/app".to_string()] };
    let mut facts = fits();
    facts.folders = vec![
        Folder { path: "/old/app".to_string(), seen: repo(FIRST, "0000000old", false) },
        Folder { path: "/new/app".to_string(), seen: repo(FIRST, HEAD, false) },
    ];
    // Mended to the new fact: the agent is judged as it is in the folder that is chosen, so a Computer with two folders says it for each (`Facts::agent_in`); the one that is chosen is not the first.
    let agent = facts.agent.clone().unwrap();
    facts.agent_in_folders = vec![("/old/app".to_string(), agent.clone()), ("/new/app".to_string(), agent)];
    assert_eq!(there(&both, &facts, &need(), 0), Verdict::Fits { folder: Some("/new/app".to_string()) });
}

#[test]
fn an_agent_that_is_not_installed_there_is_no_fit_and_one_not_said_is_not_free() {
    let mut facts = fits();
    facts.agent = Some(AgentFacts { found: false, ..AgentFacts::default() });
    assert_eq!(not(there(&allowance(2), &facts, &need(), 0)), Why::NoAgent { agent: "claude".to_string() });
    facts.agent = None;
    assert!(matches!(not(there(&allowance(2), &facts, &need(), 0)), Why::Unsaid { .. }));
}

#[test]
fn the_account_there_must_be_the_one_used_here_and_the_agents_own_login_matches_its_own() {
    let mut facts = fits();
    facts.agent.as_mut().unwrap().account = Some("personal".to_string());
    assert_eq!(not(there(&allowance(2), &facts, &need(), 0)), Why::Account { here: None, there: Some("personal".to_string()) });
    let mut named = need();
    named.account = Some("work".to_string());
    assert_eq!(not(there(&allowance(2), &facts, &named, 0)), Why::Account { here: Some("work".to_string()), there: Some("personal".to_string()) });
    facts.agent.as_mut().unwrap().account = Some("work".to_string());
    assert!(there(&allowance(2), &facts, &named, 0).fits());
}

#[test]
fn an_account_with_nothing_left_is_no_fit() {
    let mut facts = fits();
    facts.agent.as_mut().unwrap().spent = true;
    assert_eq!(not(there(&allowance(2), &facts, &need(), 0)), Why::Spent);
}

#[test]
fn a_model_must_be_one_that_the_computer_offers_and_a_list_not_said_is_not_a_yes() {
    let mut chosen = need();
    chosen.model = Some("fast".to_string());
    assert!(there(&allowance(2), &fits(), &chosen, 0).fits());
    chosen.model = Some("huge".to_string());
    assert_eq!(not(there(&allowance(2), &fits(), &chosen, 0)), Why::NoModel { model: "huge".to_string() });
    let mut facts = fits();
    facts.agent.as_mut().unwrap().models = None;
    assert!(matches!(not(there(&allowance(2), &facts, &chosen, 0)), Why::ModelUnlisted { .. }));
    assert!(there(&allowance(2), &facts, &need(), 0).fits(), "no model chosen needs no list");
}

#[test]
fn the_reason_that_waiting_cannot_change_is_said_before_the_one_that_it_can() {
    let mut facts = fits();
    facts.working = Some(3);
    facts.limit = Some(3);
    facts.folders = vec![Folder { path: FOLDER.to_string(), seen: repo(FIRST, "9999999ccc", false) }];
    assert!(matches!(not(there(&allowance(1), &facts, &need(), 1)), Why::Revision { .. }), "a full Computer at another commit is at another commit");
}

#[test]
fn this_computer_needs_no_listing_of_its_account_folder_or_models() {
    let mut chosen = need();
    chosen.model = Some("whatever".to_string());
    chosen.account = Some("work".to_string());
    let mut facts = fits();
    facts.folders.clear();
    facts.agent = Some(AgentFacts { found: true, account: None, spent: false, models: None });
    assert_eq!(judge(Target::Here, &facts, &chosen, 0, NOW), Verdict::Fits { folder: None }, "the start itself judges a model, and the Manager's account is this one");
    facts.agent = Some(AgentFacts { found: false, ..AgentFacts::default() });
    assert!(matches!(judge(Target::Here, &facts, &chosen, 0, NOW), Verdict::Not(Why::NoAgent { .. })), "but the program must be there");
}

#[test]
fn only_what_can_pass_by_itself_is_waited_for() {
    let passing = [
        Why::Offline { said: String::new() },
        Why::Stale { seconds: 1 },
        Why::Unsaid { what: String::new() },
        Why::Spent,
        Why::OwnerFull { ours: 1, workers: 1 },
        Why::HostFull { working: 1, limit: 1 },
        Why::ManagerFull { at_work: 1, cap: 1 },
    ];
    let standing = [
        Why::NotAllowed,
        Why::NoProject,
        Why::NoFolderListed,
        Why::ProjectMissing { named: None },
        Why::Revision { folder: String::new(), there: String::new(), here: String::new() },
        Why::DirtyThere { folder: String::new() },
        Why::DirtyHere,
        Why::NoAgent { agent: String::new() },
        Why::Account { here: None, there: None },
        Why::NoModel { model: String::new() },
        Why::ModelUnlisted { model: String::new() },
    ];
    assert!(passing.iter().all(Why::may_pass));
    assert!(standing.iter().all(|why| !why.may_pass()));
}
