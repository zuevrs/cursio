//! What a Thread says of its agent's models is kept for the Computer that is asked whether work that names a model fits here (`engine/models_kept.rs`, `models_said`): for the agent and the account that its
//! process runs on, as the last word of the agent, and by a Thread of a window alone. The agent is a stand-in that says its options as Claude Code's adapter does; no agent runs, and what is kept is in the
//! folder that each Thread of a test has of its own.

use super::asleep::claude;
use super::dialect_helpers::say;
use super::*;
use crate::accounts;
use crate::sessions::Product;
use crate::testkit::scratch::Scratch;

const NOW: i64 = 1_760_000_000;

/// The options of a session of the agent: its mode, and its model `current` of the models `values`.
fn options(current: &str, values: &[&str]) -> Value {
    let models: Vec<Value> = values.iter().map(|value| json!({"value": value, "name": value})).collect();
    json!([
        {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "default",
         "options": [{"value": "default", "name": "Default"}, {"value": "plan", "name": "Plan"}]},
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": current, "options": models},
    ])
}

fn said(current: &str, values: &[&str]) -> Value {
    json!({"configOptions": options(current, values)})
}

fn strings(values: &[&str]) -> Option<Vec<String>> {
    Some(values.iter().map(|value| value.to_string()).collect())
}

/// Two accounts of Claude in a folder of the test's own, `alpha` in use and `work` made.
struct Profiles {
    _scratch: Scratch,
    base: PathBuf,
}

impl Profiles {
    fn new(name: &str) -> Profiles {
        let scratch = Scratch::new(name);
        let base = scratch.create().join("accounts");
        accounts::add_in(&base, Product::Claude, "alpha", NOW).unwrap();
        accounts::add_in(&base, Product::Claude, "work", NOW).unwrap();
        Profiles { _scratch: scratch, base }
    }

    fn dir(&self, name: &str) -> PathBuf {
        accounts::profile_dir_in(&self.base, Product::Claude, name)
    }

    fn switch_to(&self, name: &str) {
        accounts::use_profile_in(&self.base, Product::Claude, name, NOW).unwrap();
    }
}

/// A Thread that was begun on the account `on` and said its models.
fn thread_on(profiles: &Profiles, on: &str, said: Value) -> Talk {
    let mut talk = Talk::new(claude());
    talk.engine.watch_account(profiles.base.clone(), Product::Claude, Some(profiles.dir(on)));
    talk.up_saying(said);
    talk.heard();
    talk
}

/// The models that the Computer of this Thread would say for `account`: what a Thread of its own kept, lately.
fn kept(talk: &Talk, account: Option<&str>) -> Option<Vec<String>> {
    let home = talk.engine.queue_folder.clone().expect("a Thread of a test has a folder of its own");
    crate::models_said::offered_in(&home, "claude", account, crate::limits::now())
}

#[test]
fn a_thread_keeps_the_models_that_its_agent_says_for_its_account_and_for_no_other() {
    let profiles = Profiles::new("models-kept-account");
    let talk = thread_on(&profiles, "alpha", said("opus", &["opus", "sonnet", "haiku"]));
    assert_eq!(kept(&talk, Some("alpha")), strings(&["opus", "sonnet", "haiku"]));
    assert_eq!(kept(&talk, Some("work")), None, "another account is another sign-in");
    assert_eq!(kept(&talk, None), None, "and the person's own login is not an account of the store");
}

#[test]
fn discovery_does_not_replace_an_account_catalog_with_the_current_model() {
    let profiles = Profiles::new("models-kept-discovery");
    let mut talk = thread_on(&profiles, "alpha", said("opus", &["opus", "sonnet"]));
    for (session, flag, values) in [
        ("s1", "modelsPending", vec!["opus"]),
        ("old", "modelsListed", vec!["old"]),
        ("s1", "modelsListed", vec!["opus", "new"]),
    ] {
        talk.hears(json!({"jsonrpc":"2.0", "method":"session/update", "params":{"sessionId":session,
            "update":{"sessionUpdate":"config_option_update", (flag):true, "configOptions":options(values[0], &values)}}}));
        let expected = if values.len() == 1 { "sonnet" } else { "new" };
        assert_eq!(kept(&talk, Some("alpha")), strings(&["opus", expected]));
        assert_eq!(kept(&talk, Some("work")), None);
    }
}

#[test]
fn what_the_agent_says_last_replaces_what_it_said_before() {
    let profiles = Profiles::new("models-kept-last");
    let mut talk = thread_on(&profiles, "alpha", said("opus", &["opus", "sonnet", "haiku"]));
    // The plan of the account no longer has one of them, and the agent says its options again.
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": {
        "sessionUpdate": "config_option_update", "configOptions": options("opus", &["opus", "sonnet"]),
    }}}));
    talk.heard();
    assert_eq!(kept(&talk, Some("alpha")), strings(&["opus", "sonnet"]), "a model that the agent stopped listing is gone");
}

#[test]
fn an_agent_begun_again_on_another_account_says_its_models_for_that_account_and_the_first_is_left_as_it_was() {
    let profiles = Profiles::new("models-kept-switch");
    let mut talk = thread_on(&profiles, "alpha", said("opus", &["opus", "sonnet", "haiku"]));
    profiles.switch_to("work");
    say(&mut talk, "and then this");
    assert_eq!(talk.restarts, 1, "the agent is begun again for the account that is in use");
    talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": {
        "protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {}, "authMethods": [],
    }}));
    let mut session = said("sonnet", &["sonnet"]);
    session["sessionId"] = json!("s2");
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": session}));
    talk.heard();
    assert_eq!(kept(&talk, Some("work")), strings(&["sonnet"]), "the plan of the account that is in use now says its own");
    assert_eq!(kept(&talk, Some("alpha")), strings(&["opus", "sonnet", "haiku"]), "what the first account said stands for it, and is not the second's");
}

#[test]
fn a_side_that_reads_for_another_thread_keeps_nothing() {
    let profiles = Profiles::new("models-kept-side");
    let mut talk = Talk::new(Options { side: Some(("mode".into(), "plan".into())), ..claude() });
    talk.engine.watch_account(profiles.base.clone(), Product::Claude, Some(profiles.dir("alpha")));
    talk.up_saying(said("opus", &["opus", "sonnet"]));
    talk.heard();
    assert_eq!(kept(&talk, Some("alpha")), None);
}
