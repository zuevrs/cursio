//! The agent is judged as it is in the folder that is chosen. A Computer that holds two projects may run the agent on another account in each, and the account, whether it is spent and the models of the first
//! folder that holds a project are never lent to the one that the work would begin in, whichever of them is listed first. Nothing here reads an account or starts an agent.

use super::super::drive;
use super::super::facts::{AgentFacts, Facts, Folder, Need, Seen};
use super::super::judge::{Allowance, Target, Verdict, Why, judge};
use super::super::ledger::State;
use crate::testkit::dispatch_sim::{FIRST, FOLDER, HEAD, Sim, ask, need, store};

const NOW: u64 = 5_000;

/// The folder of another project, and the folder of the project that the work is in.
const OTHER: &str = "/work/other";
const APP: &str = FOLDER;

fn account_of(path: &str) -> &'static str {
    if path == APP { "acct-app" } else { "acct-other" }
}

fn agent_in(path: &str) -> AgentFacts {
    AgentFacts { found: true, account: Some(account_of(path).to_string()), spent: false, models: Some(vec!["fast".to_string()]) }
}

fn seen_in(path: &str) -> Seen {
    if path == APP {
        Seen::Repo { first: FIRST.to_string(), head: HEAD.to_string(), dirty: false }
    } else {
        Seen::Repo { first: "another-first".to_string(), head: "another-head".to_string(), dirty: false }
    }
}

/// What a Computer says that holds the project of the work in one folder and another project in the other, listed in `order`: the agent in each, changed by `tweak` (the folder and what it said), and as the
/// agent of the Computer what an older Cursio says, which is what it is in the first folder, whichever that is.
fn says(order: [&str; 2], tweak: impl Fn(&str, &mut AgentFacts)) -> (Allowance, Facts) {
    let said: Vec<(String, AgentFacts)> = order
        .iter()
        .map(|&path| {
            let mut agent = agent_in(path);
            tweak(path, &mut agent);
            (path.to_string(), agent)
        })
        .collect();
    let allowance = Allowance { name: "devbox".to_string(), workers: 2, folders: order.iter().map(|&path| path.to_string()).collect() };
    let facts = Facts {
        at: NOW,
        working: Some(0),
        limit: Some(0),
        folders: order.iter().map(|&path| Folder { path: path.to_string(), seen: seen_in(path) }).collect(),
        agent: Some(said[0].1.clone()),
        agent_in_folders: said,
        ..Facts::default()
    };
    (allowance, facts)
}

fn judged(order: [&str; 2], tweak: impl Fn(&str, &mut AgentFacts), wanted: &Need) -> Verdict {
    let (allowance, facts) = says(order, tweak);
    judge(Target::There(&allowance), &facts, wanted, 0, NOW)
}

#[test]
fn the_account_that_is_judged_is_the_one_of_the_folder_that_is_chosen_whichever_folder_is_listed_first() {
    for order in [[OTHER, APP], [APP, OTHER]] {
        // The work asks for the account that its own folder has: it fits, in that folder.
        let own = Need { account: Some("acct-app".to_string()), ..need() };
        assert_eq!(judged(order, |_, _| {}, &own), Verdict::Fits { folder: Some(APP.to_string()) }, "{order:?}");
        // It asks for the account that the other project has: the folder that is chosen does not use it, and no access is given because another folder does.
        let theirs = Need { account: Some("acct-other".to_string()), ..need() };
        let there = Verdict::Not(Why::Account { here: Some("acct-other".to_string()), there: Some("acct-app".to_string()) });
        assert_eq!(judged(order, |_, _| {}, &theirs), there, "{order:?}");
    }
}

#[test]
fn whether_the_account_is_spent_and_which_models_it_offers_are_those_of_the_chosen_folder() {
    let wanted = Need { account: Some("acct-app".to_string()), model: Some("fast".to_string()), ..need() };
    for order in [[OTHER, APP], [APP, OTHER]] {
        assert_eq!(judged(order, |path, agent| agent.spent = path == APP, &wanted), Verdict::Not(Why::Spent), "{order:?}: the account of the chosen folder has nothing left");
        assert_eq!(judged(order, |path, agent| agent.spent = path == OTHER, &wanted), Verdict::Fits { folder: Some(APP.to_string()) }, "{order:?}: only the other folder's account is spent");
        let offers = |chosen: &'static str| move |path: &str, agent: &mut AgentFacts| agent.models = Some(vec![(if path == APP { chosen } else { "other-model" }).to_string()]);
        assert_eq!(judged(order, offers("deep"), &wanted), Verdict::Not(Why::NoModel { model: "fast".to_string() }), "{order:?}: the chosen folder does not offer the model");
        assert_eq!(judged(order, offers("fast"), &wanted), Verdict::Fits { folder: Some(APP.to_string()) }, "{order:?}: only the other folder lacks the model");
    }
}

#[test]
fn an_older_cursio_that_says_the_agent_for_its_first_folder_only_is_never_taken_for_a_later_folder() {
    // An older Cursio says the agent as it is in the first folder that holds a project, and nothing for each folder.
    let older = |order: [&str; 2], tweak: fn(&str, &mut AgentFacts)| {
        let (allowance, mut facts) = says(order, tweak);
        facts.agent_in_folders.clear();
        (allowance, facts)
    };
    let theirs = Need { account: Some("acct-other".to_string()), ..need() };
    let own = Need { account: Some("acct-app".to_string()), ..need() };
    // The work is in the second folder: what was said is the first folder's, so nothing is known of the second, and the work waits for a Cursio that says it.
    let (allowance, facts) = older([OTHER, APP], |_, _| {});
    for wanted in [&theirs, &own] {
        let verdict = judge(Target::There(&allowance), &facts, wanted, 0, NOW);
        assert!(matches!(verdict, Verdict::Not(Why::Unsaid { .. })), "{verdict:?}");
    }
    // The work is in the first folder: what was said is its own, and it is judged by it.
    let (allowance, facts) = older([APP, OTHER], |_, _| {});
    assert_eq!(judge(Target::There(&allowance), &facts, &own, 0, NOW), Verdict::Fits { folder: Some(APP.to_string()) });
    assert_eq!(judge(Target::There(&allowance), &facts, &theirs, 0, NOW), Verdict::Not(Why::Account { here: Some("acct-other".to_string()), there: Some("acct-app".to_string()) }));
    // A program that it says is not installed is not installed in any folder.
    let (allowance, facts) = older([OTHER, APP], |_, agent| agent.found = false);
    assert_eq!(judge(Target::There(&allowance), &facts, &own, 0, NOW), Verdict::Not(Why::NoAgent { agent: "claude".to_string() }));
}

/// A Computer called `devbox` that holds the two projects in the folders in `order`, with the agent on another account in each, and no agent on this one, so that devbox is the only place for the work.
fn devbox(order: [&str; 2]) -> Sim {
    let sim = Sim::new();
    sim.add("devbox", 2);
    sim.with(None, |host| host.agent.as_mut().unwrap().found = false);
    let mut allowed = sim.allowed.lock().unwrap();
    allowed[0].folders = order.iter().map(|&path| path.to_string()).collect();
    drop(allowed);
    sim.with(Some("devbox"), |host| {
        host.folders = order.iter().map(|&path| Folder { path: path.to_string(), seen: seen_in(path) }).collect();
        host.agent = Some(agent_in(order[0]));
        host.agent_in = order.iter().map(|&path| (path.to_string(), agent_in(path))).collect();
    });
    sim
}

#[test]
fn work_begins_in_the_folder_of_its_project_on_its_own_account_and_never_on_the_account_of_another_folder() {
    for order in [[OTHER, APP], [APP, OTHER]] {
        // The account of the work is the one that the folder of its project has: it begins there, once, and in no other folder.
        let sim = devbox(order);
        let ledger = store(&sim, "folder-account-own");
        let mut own = ask("own");
        own.need.account = Some("acct-app".to_string());
        let (placed, _) = drive::request(&ledger, &sim, own).unwrap();
        assert!(matches!(&placed.state, State::Started { computer: Some(name), pane: 10, .. } if name == "devbox"), "{order:?}: {:?}", placed.state);
        assert_eq!(sim.of(Some("devbox"), |host| host.began.clone()), vec![(placed.id.clone(), 10, "claude".to_string(), Some(APP.to_string()))], "{order:?}");

        // The account of the other project is not the one that the folder of the work has: the work is refused with the two accounts named, and nothing is sent.
        let sim = devbox(order);
        let ledger = store(&sim, "folder-account-theirs");
        let mut theirs = ask("theirs");
        theirs.need.account = Some("acct-other".to_string());
        let (placed, _) = drive::request(&ledger, &sim, theirs).unwrap();
        assert!(matches!(&placed.state, State::Refused { .. }), "{order:?}: {:?}", placed.state);
        let named = placed.reasons.iter().any(|(name, why)| name.as_deref() == Some("devbox") && matches!(why, Why::Account { here: Some(here), there: Some(there) } if here == "acct-other" && there == "acct-app"));
        assert!(named, "{order:?}: {:?}", placed.reasons);
        assert_eq!((sim.began(), sim.of(Some("devbox"), |host| host.sent.clone())), (0, Vec::<String>::new()), "{order:?}: nothing was sent");
    }
}

/// The Computer called `devbox` with the one folder of the project that the work is in, and the agent there on `account`; there is no agent on this one.
fn devbox_with_one_folder(account: Option<&str>) -> Sim {
    let sim = Sim::new();
    sim.add("devbox", 2);
    sim.with(None, |host| host.agent.as_mut().unwrap().found = false);
    let there = AgentFacts { account: account.map(str::to_string), ..agent_in(APP) };
    sim.with(Some("devbox"), |host| {
        host.agent = Some(there.clone());
        host.agent_in = [(APP.to_string(), there)].into_iter().collect();
    });
    sim
}

#[test]
fn a_look_of_a_moment_ago_is_kept_for_work_that_names_no_account_and_asked_again_for_work_that_does() {
    // What is pinned is how often devbox is asked for a start on it: once where no account is named, as the look that chose it is a moment old, and again right before the start where one is.
    for (account, asked) in [(None, 1), (Some("acct-app"), 2)] {
        let sim = devbox_with_one_folder(account);
        let ledger = store(&sim, "folder-account-asked");
        let mut own = ask("own");
        own.need.account = account.map(str::to_string);
        let (placed, _) = drive::request(&ledger, &sim, own).unwrap();
        assert!(matches!(&placed.state, State::Started { computer: Some(name), .. } if name == "devbox"), "{account:?}: {:?}", placed.state);
        assert_eq!(sim.of(Some("devbox"), |host| host.looked), asked, "{account:?}: how often devbox was asked");
    }
}

#[test]
fn the_account_of_the_chosen_folder_is_confirmed_right_before_the_start_however_new_the_look_that_chose_it_is() {
    // The look that chooses the folder says the account that the work asks for, and by the look right before the start the account there is another one. It is so for a Computer that lists two project folders,
    // for one that lists one, and for one whose settings list two when the folder is chosen and one when the start is made: the start is sent on the account that the earlier look said in none of them.
    let narrowed = devbox([OTHER, APP]);
    narrowed.with(Some("devbox"), |host| host.narrows_after_looks = Some((1, vec![APP.to_string()])));
    for (what, sim) in [("two folders", devbox([OTHER, APP])), ("one folder", devbox_with_one_folder(Some("acct-app"))), ("two folders, then one", narrowed)] {
        let changed = AgentFacts { account: Some("acct-changed".to_string()), ..agent_in(APP) };
        sim.with(Some("devbox"), |host| host.changes_after_looks = Some((1, APP.to_string(), changed)));
        let ledger = store(&sim, "folder-account-changed");
        let mut own = ask("own");
        own.need.account = Some("acct-app".to_string());
        let (placed, _) = drive::request(&ledger, &sim, own).unwrap();
        assert_eq!(placed.state, State::Waiting, "{what}: {:?}", placed.state);
        let named = placed.reasons.iter().any(|(name, why)| name.as_deref() == Some("devbox") && matches!(why, Why::Account { there: Some(there), .. } if there == "acct-changed"));
        assert!(named, "{what}: {:?}", placed.reasons);
        assert_eq!((sim.began(), sim.of(Some("devbox"), |host| host.sent.clone())), (0, Vec::<String>::new()), "{what}: nothing was sent on the account that the earlier look said");
    }
}
