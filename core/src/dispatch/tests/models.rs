//! Where the models of a Computer come from: only what a Thread of that Computer said that its agent offers on the account in use, lately. Each Computer here is a folder that its Threads keep what
//! they said in and a store of accounts of its own; nothing starts an agent, reads the person's accounts or reaches a Computer, and `judge` is given what each Computer says as it is.

use super::super::drive::{request, tick};
use super::super::facts::AgentFacts;
use super::super::judge::Why;
use super::super::ledger::State;
use super::super::real;
use crate::accounts;
use crate::sessions::Product;
use crate::testkit::dispatch_sim::{Sim, ask, store};
use std::path::PathBuf;

/// When the Threads of these tests said their models, in seconds since 1970.
const NOW: i64 = 1_800_000_000;

fn models(values: &[&str]) -> Option<Vec<String>> {
    Some(values.iter().map(|value| value.to_string()).collect())
}

/// A Computer: the folder that its Threads keep their lists in, and the accounts of Claude that it has, one of them in use.
struct Computer {
    home: PathBuf,
    accounts: PathBuf,
}

impl Computer {
    fn new(name: &str, profiles: &[&str], in_use: &str) -> Computer {
        let folder = crate::testkit::scratch::fresh(&format!("dispatch-models-{name}"));
        let accounts = folder.join("accounts");
        for profile in profiles {
            accounts::add_in(&accounts, Product::Claude, profile, 1_000).unwrap();
        }
        accounts::use_profile_in(&accounts, Product::Claude, in_use, 1_000).unwrap();
        Computer { home: folder.join("state"), accounts }
    }

    /// A Thread of this Computer says that its agent, on `account`, offers `values`.
    fn thread_says(&self, account: Option<&str>, values: &[&str], at: i64) {
        let values: Vec<String> = values.iter().map(|value| value.to_string()).collect();
        crate::models_said::keep_in(&self.home, "claude", account, &values, at);
    }

    /// The person moves the account in use to `profile`.
    fn switch_to(&self, profile: &str) {
        accounts::use_profile_in(&self.accounts, Product::Claude, profile, 1_000).unwrap();
    }

    /// What this Computer says of its agent at `now`, as `fit_here` says it.
    fn says(&self, now: i64) -> AgentFacts {
        let _accounts = accounts::accounts_dir_for_test(&self.accounts);
        real::agent_facts_in("claude", None, &|_| true, &self.home, now)
    }
}

#[test]
fn a_computer_gives_what_a_thread_of_its_own_said_for_the_account_in_use_and_nothing_else() {
    let devbox = Computer::new("account", &["work", "home"], "work");
    assert_eq!(devbox.says(NOW).models, None, "no Thread has run there: nothing is listed, and the agent is not asked");
    devbox.thread_says(Some("work"), &["opus", "sonnet"], NOW);
    let facts = devbox.says(NOW + 60);
    assert_eq!((facts.account.as_deref(), facts.models), (Some("work"), models(&["opus", "sonnet"])));
    devbox.switch_to("home");
    assert_eq!(devbox.says(NOW + 60).models, None, "the other account is another sign-in: what `work` said is not its list");
    devbox.thread_says(Some("home"), &["haiku"], NOW + 90);
    assert_eq!(devbox.says(NOW + 100).models, models(&["haiku"]));
    devbox.switch_to("work");
    assert_eq!(devbox.says(NOW + 100).models, models(&["opus", "sonnet"]), "and back again: each account says its own");
}

#[test]
fn a_list_is_replaced_by_the_next_word_of_a_thread_and_goes_when_it_is_a_day_old() {
    let devbox = Computer::new("age", &["work"], "work");
    devbox.thread_says(Some("work"), &["opus", "sonnet"], NOW);
    devbox.thread_says(Some("work"), &["sonnet"], NOW + 3_600);
    assert_eq!(devbox.says(NOW + 3_600).models, models(&["sonnet"]), "a model that the agent stopped listing is gone");
    let last = NOW + 3_600 + crate::models_said::GOOD_FOR;
    assert_eq!(devbox.says(last).models, models(&["sonnet"]), "to the last second of its day");
    assert_eq!(devbox.says(last + 1).models, None, "a list that is older is stale and is not given");
    assert_eq!(devbox.says(NOW).models, None, "and one that is from after now is from a clock that was set back");
}

#[test]
fn an_agent_that_is_not_there_says_no_models_whatever_a_thread_once_said() {
    let devbox = Computer::new("gone", &["work"], "work");
    devbox.thread_says(Some("work"), &["opus"], NOW);
    let _accounts = accounts::accounts_dir_for_test(&devbox.accounts);
    let gone = real::agent_facts_in("claude", None, &|_| false, &devbox.home, NOW);
    assert_eq!(gone, AgentFacts { found: false, account: None, spent: false, models: None });
}

#[test]
fn a_computer_never_gives_what_another_computer_said() {
    let here = Computer::new("here", &["work"], "work");
    let devbox = Computer::new("devbox", &["work"], "work");
    here.thread_says(Some("work"), &["opus"], NOW);
    assert_eq!(here.says(NOW).models, models(&["opus"]));
    assert_eq!(devbox.says(NOW).models, None, "the same agent on the same account name, on a Computer where no Thread said it");
}

#[test]
fn work_that_names_a_model_waits_for_a_computer_whose_thread_said_it_and_goes_to_none_that_did_not() {
    let others = Computer::new("others", &["work"], "work");
    let none = Computer::new("none", &["work"], "work");
    let said = Computer::new("said", &["work"], "work");
    others.thread_says(Some("work"), &["haiku"], NOW);
    said.thread_says(Some("work"), &["haiku", "opus"], NOW);
    let sim = Sim::new();
    sim.add("others", 1).add("none", 1);
    // This Computer is full, so that the work is for another.
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    sim.with(Some("others"), |host| host.agent = Some(others.says(NOW)));
    sim.with(Some("none"), |host| host.agent = Some(none.says(NOW)));
    let store = store(&sim, "models-chain");
    let mut asking = ask("a");
    asking.need.model = Some("opus".to_string());
    asking.need.account = Some("work".to_string());
    asking.order.model = Some("opus".to_string());
    let placed = request(&store, &sim, asking).unwrap().0;
    assert_eq!(placed.state, State::Waiting, "this Computer is full, and neither of the others is shown to offer the model");
    let why = |name: &str| placed.reasons.iter().find(|(computer, _)| computer.as_deref() == Some(name)).map(|(_, why)| why.clone()).unwrap();
    assert_eq!(why("others"), Why::NoModel { model: "opus".to_string() }, "its own Thread said what it offers, and that is not this");
    assert_eq!(why("none"), Why::ModelUnlisted { model: "opus".to_string() }, "no Thread there said anything, and that is not a yes");
    assert_eq!(sim.began(), 0);
    // A Computer whose own Thread said the model is the one that takes it.
    sim.add("said", 1);
    sim.with(Some("said"), |host| host.agent = Some(said.says(NOW)));
    sim.tick(30);
    tick(&store, &sim).unwrap();
    let now = store.read().unwrap().get(&placed.id).unwrap().state.clone();
    assert!(matches!(&now, State::Started { computer: Some(name), .. } if name == "said"), "{now:?}");
    assert_eq!(sim.began(), 1);
}
