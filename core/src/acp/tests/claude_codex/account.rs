//! Claude Code and Codex begun again for another account, from what each said at its first start. `account_restart` proves the engine's part with a stand-in that says little; this is
//! the same move with the whole of what the adapters said (their capabilities, the options of their sessions), and what is read in it is the request that the new session is asked
//! with: the folder and the servers are the Thread's own and not the other account's, nothing of the old session is gone back to, the words that were held go once and into the new
//! session, a late word of the old session is nobody's, and what the person had chosen on the chips follows them only where the new session offers it. Stand-ins made of recorded
//! answers, a store of two accounts that this run made: never a real agent and never the person's own accounts.

use super::*;
use crate::accounts;
use crate::sessions::Product;
use crate::testkit::scratch::Scratch;

/// A time to give the store: it keeps names, and no test here reads it back.
const NOW: i64 = 1_760_000_000;

/// Two accounts of one agent in a folder of this run's own, `alpha` in use and `work` made.
struct Store {
    _scratch: Scratch,
    base: PathBuf,
    product: Product,
}

impl Store {
    fn new(name: &str, product: Product) -> Store {
        let scratch = Scratch::new(name);
        let base = scratch.create().join("accounts");
        accounts::add_in(&base, product, "alpha", NOW).expect("an account");
        accounts::add_in(&base, product, "work", NOW).expect("an account");
        Store { _scratch: scratch, base, product }
    }

    fn dir(&self, name: &str) -> PathBuf {
        accounts::profile_dir_in(&self.base, self.product, name)
    }

    /// What `Switch account` does to the store.
    fn switch_to(&self, name: &str) {
        accounts::use_profile_in(&self.base, self.product, name, NOW).expect("a switch");
    }
}

fn say(talk: &mut Talk, words: &str) {
    talk.says(chat::Input::Say { text: words.into(), files: Vec::new() });
}

/// Each prompt that was sent: the session it went to, and its words.
fn prompts(talk: &Talk) -> Vec<(String, String)> {
    talk.sent
        .iter()
        .filter(|sent| sent["method"] == "session/prompt")
        .map(|sent| (sent["params"]["sessionId"].as_str().unwrap_or_default().to_string(), sent["params"]["prompt"][0]["text"].as_str().unwrap_or_default().to_string()))
        .collect()
}

/// What the agent says in a session that is not the first.
fn update_in(talk: &mut Talk, session: &str, update: Value) {
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": update}}));
}

/// The options of a session without the value `value` of the option `id`: an account that has not that model.
fn without(options: &Value, id: &str, value: &str) -> Value {
    let mut options = options.clone();
    for option in options.as_array_mut().expect("options") {
        if option["id"] == id {
            option["options"].as_array_mut().expect("values").retain(|offer| offer["value"] != value);
            if option["currentValue"] == value {
                option["currentValue"] = option["options"][0]["value"].clone();
            }
        }
    }
    options
}

/// A Thread of the agent that the engine watches for its accounts, begun on `alpha` in a folder of its own, with the first request it greeted and began a session with.
fn thread_on(store: &Store, options: Options, heard: &Heard, folder: &str) -> (Talk, Value, Value) {
    let mut talk = Talk::new(Options { cwd: crate::testkit::scratch::fresh(folder), ..options });
    talk.engine.watch_account(store.base.clone(), store.product, Some(store.dir("alpha")));
    talk.begins_with(heard);
    talk.heard();
    let greeted = talk.sent[0]["params"].clone();
    let began = talk.sent.iter().find(|line| line["method"] == "session/new").expect("a session was asked for")["params"].clone();
    (talk, greeted, began)
}

/// The agent that was begun again answers what is asked of the new connection: `initialize` and a session of its own, as the recording had them; `session` is what it says of it.
fn comes_up(talk: &mut Talk, heard: &Heard, session: Value) -> (Value, Value) {
    assert_eq!(talk.sent.last().unwrap()["method"], "initialize", "the new connection is greeted first");
    let greeting = talk.sent.last().unwrap()["params"].clone();
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": heard.init.clone()}));
    let new = talk.sent.last().unwrap().clone();
    assert_eq!(new["method"], "session/new", "{:?}", talk.sent_methods());
    talk.hears(json!({"jsonrpc": "2.0", "id": new["id"].clone(), "result": session}));
    (greeting, new["params"].clone())
}

fn both() -> [(&'static str, Product, fn() -> Options, &'static str); 2] {
    [("claude", Product::Claude, claude_options as fn() -> Options, CLAUDE_WIRE), ("codex", Product::Codex, codex_options as fn() -> Options, CODEX_WIRE)]
}

#[test]
fn the_agent_begun_again_for_another_account_is_greeted_and_given_the_same_folder_and_servers_and_goes_back_to_nothing_of_the_old_session() {
    for (name, product, options, wire) in both() {
        let store = Store::new(&format!("claude-codex-account-{name}"), product);
        let heard = heard_in(wire);
        let (mut talk, greeted, began) = thread_on(&store, options(), &heard, &format!("claude-codex-account-{name}-folder"));
        store.switch_to("work");
        say(&mut talk, "go on");
        assert_eq!(talk.restarts, 1, "{name}: the agent is asked to begin again, once");
        let switching = talk.told.last().cloned().expect("the Thread is told that the account is being switched");
        assert!(switching.activity.is_some(), "{name}: {switching:?}");
        assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "{name}: nothing is said to the one that runs: it is on the old account");
        talk.ev(Ev::Restarted(Ok(Some(store.dir("work")))));
        let mut second = heard.session.clone();
        second["sessionId"] = json!("s2");
        let (greeting, asked) = comes_up(&mut talk, &heard, second);
        assert_eq!(greeting, greeted, "{name}: the new connection is greeted as the first was");
        assert_eq!(asked, began, "{name}: the new session is asked for in the same folder, with the same servers and words");
        assert!(asked["cwd"].as_str().is_some_and(|cwd| cwd.contains(&format!("claude-codex-account-{name}-folder"))), "{name}: the folder is the Thread's own: {}", asked["cwd"]);
        let methods = talk.sent_methods();
        assert_eq!(methods.iter().filter(|method| method.as_str() == "session/prompt").count(), 1, "{name}: the held words go once: {methods:?}");
        assert!(!methods.iter().any(|method| matches!(method.as_str(), "session/load" | "session/resume" | "session/fork")), "{name}: the old session is not gone back to: {methods:?}");
        assert_eq!(prompts(&talk), [("s2".to_string(), "go on".to_string())], "{name}: the words are the first of the new session");
        // The status line of the switch is gone with the switch: the new session is at work on the words that were held.
        let status = talk.told.last().expect("the Thread is told what the agent is doing");
        assert_ne!(status.activity, switching.activity, "{name}: {status:?}");
        // A late word of the old session is nobody's: neither its words nor its figures reach the Thread of the new one, which hears the same of its own session.
        talk.heard();
        update_in(&mut talk, "s1", said("words of the old account"));
        update_in(&mut talk, "s1", json!({"sessionUpdate": "usage_update", "used": 9000, "size": 200000}));
        update_in(&mut talk, "s2", said("words of the new account"));
        update_in(&mut talk, "s2", json!({"sessionUpdate": "usage_update", "used": 4000, "size": 200000}));
        prompt_ends(&mut talk);
        let told = talk.heard();
        let shown = format!("{told:?}");
        assert!(shown.contains("words of the new account"), "{name}: the new session is heard: {told:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::Usage { used: 4000, .. })), "{name}: and its figures: {told:?}");
        assert!(!shown.contains("words of the old account"), "{name}: {told:?}");
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Usage { used: 9000, .. })), "{name}: {told:?}");
    }
}

#[test]
fn what_the_person_chose_follows_them_to_the_new_account_where_it_offers_it_and_a_model_it_has_not_is_not_asked() {
    for (name, product, options, wire, mode, model) in [
        ("claude", Product::Claude, claude_options as fn() -> Options, CLAUDE_WIRE, ("mode", "plan"), "haiku"),
        ("codex", Product::Codex, codex_options as fn() -> Options, CODEX_WIRE, ("collaboration_mode", "plan"), "gpt-6.2-sol"),
    ] {
        let store = Store::new(&format!("claude-codex-account-chips-{name}"), product);
        let heard = heard_in(wire);
        let listed = heard.session["configOptions"].clone();
        let (mut talk, ..) = thread_on(&store, options(), &heard, &format!("claude-codex-account-chips-{name}-folder"));
        // Two choices on the first account, both taken by the agent.
        let from = talk.sent.len();
        set(&mut talk, mode.0, mode.1);
        set(&mut talk, "model", model);
        let calls = asked(&talk, from);
        assert_eq!(calls.len(), 2, "{name}: {:?}", out_since(&talk, from));
        let after_mode = with_current(&listed, mode.0, mode.1);
        answer(&mut talk, calls[0].0, after_mode.clone());
        answer(&mut talk, calls[1].0, with_current(&after_mode, "model", model));
        talk.heard();
        assert_eq!((chip(&mut talk, mode.0).0.as_str(), chip(&mut talk, "model").0.as_str()), (mode.1, model), "{name}");
        // The other account lists the models that it has, and the one that was chosen is not among them.
        store.switch_to("work");
        say(&mut talk, "go on");
        talk.ev(Ev::Restarted(Ok(Some(store.dir("work")))));
        let mut second = heard.session.clone();
        second["sessionId"] = json!("s2");
        second["configOptions"] = without(&listed, "model", model);
        let before = talk.sent.len();
        comes_up(&mut talk, &heard, second);
        let sent: Vec<&Value> = talk.sent[before..].iter().filter(|line| line["method"] == "session/set_config_option").collect();
        let pairs: Vec<(String, Value)> = sent.iter().map(|line| (line["params"]["configId"].as_str().unwrap_or_default().to_string(), line["params"]["value"].clone())).collect();
        assert_eq!(pairs, [(mode.0.to_string(), json!(mode.1))], "{name}: the mode follows the person and the model that the account has not is not asked for");
        assert!(sent.iter().all(|line| line["params"]["sessionId"] == "s2"), "{name}: and it is asked of the new session only: {sent:?}");
        let told = talk.heard();
        assert!(!notes(&told).iter().any(|(_, bad)| *bad), "{name}: no complaint of a choice that is not made now: {told:?}");
        let (current, offered) = chip(&mut talk, "model");
        assert!(!offered.iter().any(|value| value == model) && offered.contains(&current), "{name}: the chip shows the model that the new account holds: {current} of {offered:?}");
    }
}
