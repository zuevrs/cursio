//! The agent is begun again when the account in use is not the one it was begun with (`build79_switch_account_restart`).
//!
//! `Switch account` on a Thread that hit a rate limit, `cursio account use` and the rotation of `accounts::on_rate_limit_in` all do one thing: they
//! write the store of the account profiles. What account an agent works on is in its environment, which is fixed when its process starts, so the
//! words that were said again ran on the old account. The engine looks at the store when a turn is about to begin; where the account in use is
//! another it asks for the program to be run again (`Out::Restart`), in a new session, and the turn is the first of it.
//!
//! Two kinds of test. The engine alone (`Talk`: the test counts the asks for a restart and answers them with `Ev::Restarted`), and the engine with a
//! real program of ours on the other side (`Live`: what `cli::run` does with `Out::Restart`, with a stand-in written in shell that says what its
//! environment is). Never a real agent, and never the person's own accounts folder: each test makes its own.

use super::*;
use crate::accounts;
use crate::sessions::Product;
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(unix)]
use std::sync::Arc;

/// A time to give the store: it keeps names, and no test here reads it back.
const NOW: i64 = 1_760_000_000;

/// What the Thread says where the account changed, whole: a window shows these words as they are.
const SWITCHED_TO_WORK: &str = "Switched to the account work. The agent starts a new session here: it does not remember the turns above.";

/// A program that `accounts::product_for_command` takes for Claude (whose folder for an account is `CLAUDE_CONFIG_DIR`) and that no vendor card
/// knows: the engine is given nothing of Claude's own, and nothing of this machine is read for it.
const PROGRAM: &str = "/opt/fake/fake_claude_acp";

/// Two accounts of Claude in a folder of the test's own, `alpha` in use and `work` made.
struct Profiles {
    // The folder goes when this does; the tests that are for a Unix say where it is.
    #[cfg(unix)]
    scratch: Scratch,
    #[cfg(not(unix))]
    _scratch: Scratch,
    base: PathBuf,
}

impl Profiles {
    fn new(name: &str) -> Profiles {
        let scratch = Scratch::new(name);
        let base = scratch.create().join("accounts");
        accounts::add_in(&base, Product::Claude, "alpha", NOW).unwrap();
        accounts::add_in(&base, Product::Claude, "work", NOW).unwrap();
        Profiles { #[cfg(unix)] scratch, #[cfg(not(unix))] _scratch: scratch, base }
    }

    /// The folder of an account, which is what the agent is given in its environment.
    fn dir(&self, name: &str) -> PathBuf {
        accounts::profile_dir_in(&self.base, Product::Claude, name)
    }

    /// What `Switch account` does to the store: `view_draft::switch_account_and_retry` calls `accounts::use_profile`, which is this on the person's folder.
    fn switch_to(&self, name: &str) {
        accounts::use_profile_in(&self.base, Product::Claude, name, NOW).unwrap();
    }

    /// The folder of the account that the store says is in use.
    fn in_use(&self) -> PathBuf {
        accounts::active_env_in(&self.base, Product::Claude, NOW).expect("an account is in use").1
    }
}

// ---- the engine alone

/// A Thread of Claude that was begun on the account `on` and is ready: the engine looks at `profiles`.
fn thread_on(profiles: &Profiles, on: &str) -> Talk {
    let mut talk = Talk::new(Options { command: vec![PROGRAM.into()], ..chatty() });
    talk.engine.watch_account(profiles.base.clone(), Product::Claude, Some(profiles.dir(on)));
    talk.up();
    talk
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
}

/// The agent that was begun again answers what is asked of each connection: `initialize`, and a session of its own.
fn comes_up(talk: &mut Talk, session: &str) {
    comes_up_saying(talk, session, json!({}));
}

/// `comes_up` for an agent that says the settings of its session (`omps_options`) in its answer to `session/new`.
fn comes_up_saying(talk: &mut Talk, session: &str, said: Value) {
    assert_eq!(talk.sent.last().unwrap()["method"], "initialize", "the new connection is greeted first");
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": {},
        "authMethods": [],
    }}));
    assert_eq!(talk.sent.last().unwrap()["method"], "session/new");
    let id = last_id(talk);
    let mut result = json!({"sessionId": session});
    for (key, value) in said.as_object().expect("an object") {
        result[key] = value.clone();
    }
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": result}));
}

/// What the agent says in a session that is not the first.
fn update_in(talk: &mut Talk, session: &str, update: Value) {
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": update}}));
}

/// Each prompt that was sent: the session it went to, and its words.
fn prompts(talk: &Talk) -> Vec<(String, String)> {
    talk.sent
        .iter()
        .filter(|sent| sent["method"] == "session/prompt")
        .map(|sent| {
            let said = |value: &Value| value.as_str().expect("words").to_string();
            (said(&sent["params"]["sessionId"]), said(&sent["params"]["prompt"][0]["text"]))
        })
        .collect()
}

/// The turn that is on fails the way a rate limit says it.
fn hits_the_limit(talk: &mut Talk) {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "rate_limit_error: 5-hour limit reached"}}));
}

fn pair(session: &str, words: &str) -> (String, String) {
    (session.to_string(), words.to_string())
}

/// The rows of a Thread that are words (the person's, the agent's, a note), each with who said it, in full: `ChatLog::describe` cuts a long line.
fn rows_of(log: &chat::ChatLog) -> Vec<String> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { text, queued, .. } => Some(format!("user{}: {text}", if *queued { " (queued)" } else { "" })),
            chat::Item::Said(text) => Some(format!("said: {text}")),
            chat::Item::Note { text, bad } => Some(format!("note{}: {text}", if *bad { " (bad)" } else { "" })),
            _ => None,
        })
        .collect()
}

#[test]
fn a_turn_that_begins_on_another_account_asks_for_the_agent_to_begin_again_and_is_the_first_of_a_new_session() {
    let profiles = Profiles::new("acct-first");
    let mut talk = thread_on(&profiles, "alpha");
    talk.heard();
    profiles.switch_to("work");
    say(&mut talk, "say it again");
    assert_eq!(talk.restarts, 1, "the agent is asked to begin again");
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "nothing is said to the one that runs: it is on the old account");
    let told = talk.heard();
    assert!(
        matches!(told.first(), Some(chat::Event::User { text, queued: true, .. }) if text == "say it again"),
        "the words are shown waiting, in their place: {told:?}"
    );
    let taken_back = |event: &chat::Event| matches!(event, chat::Event::Reset | chat::Event::Over | chat::Event::Hello { ready: false, .. });
    assert!(!told.iter().any(taken_back), "the Thread is not told it starts again: that would take back its quiet notes: {told:?}");
    // The program is begun on the account in use: it is greeted as each connection is, a session of its own is asked for, and the words go in it.
    talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
    comes_up(&mut talk, "s2");
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "initialize", "session/new", "session/prompt"]);
    assert_eq!(prompts(&talk), [pair("s2", "say it again")]);
    assert_eq!(talk.restarts, 1, "once");
}

#[test]
fn the_note_of_the_switch_comes_once_after_the_new_session_is_up_between_the_old_turns_and_the_new_one_and_stays() {
    let profiles = Profiles::new("acct-note");
    let mut talk = thread_on(&profiles, "alpha");
    say(&mut talk, "first");
    talk.update(said("one"));
    prompt_ends(&mut talk);
    profiles.switch_to("work");
    say(&mut talk, "second");
    talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
    comes_up(&mut talk, "s2");
    update_in(&mut talk, "s2", said("two"));
    prompt_ends(&mut talk);
    // More words on the new session say it no more.
    say(&mut talk, "third");
    update_in(&mut talk, "s2", said("three"));
    prompt_ends(&mut talk);
    let told = talk.heard();
    let notes: Vec<&chat::Event> = told.iter().filter(|event| matches!(event, chat::Event::Note { text, .. } if text == SWITCHED_TO_WORK)).collect();
    assert_eq!(notes.len(), 1, "said once: {told:?}");
    assert!(matches!(notes[0], chat::Event::Note { bad: false, .. }), "a quiet note, not an error");
    let hello = told
        .iter()
        .position(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(session), .. } if session == "s2"))
        .expect("the Thread is told that the new session is up");
    let note = told.iter().position(|event| matches!(event, chat::Event::Note { text, .. } if text == SWITCHED_TO_WORK)).expect("the note");
    assert!(note > hello, "after the Hello of the new session, which would take back the quiet notes told before it: {told:?}");
    // What the Thread shows: the note stands where the account changed, above the first words of the new session.
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    let words = format!("note: {SWITCHED_TO_WORK}");
    assert_eq!(rows_of(&log), ["user: first", "said: one", words.as_str(), "user: second", "said: two", "user: third", "said: three"]);
    // A window that comes later is told the note again, with the rows.
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert!(again.iter().any(|event| matches!(event, chat::Event::Note { text, bad: false } if text == SWITCHED_TO_WORK)), "{again:?}");
}

#[test]
fn a_turn_on_the_account_the_agent_was_begun_with_begins_at_once_and_a_switch_that_was_taken_back_begins_nothing_again() {
    let profiles = Profiles::new("acct-same");
    let mut talk = thread_on(&profiles, "alpha");
    say(&mut talk, "one");
    assert_eq!((talk.restarts, prompts(&talk)), (0, vec![pair("s1", "one")]), "the account did not change");
    prompt_ends(&mut talk);
    // To `work` and back before a turn begins: the account in use is the one the agent runs on.
    profiles.switch_to("work");
    profiles.switch_to("alpha");
    say(&mut talk, "two");
    assert_eq!((talk.restarts, prompts(&talk)), (0, vec![pair("s1", "one"), pair("s1", "two")]));
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Note { .. })), "nothing to say");
}

#[test]
fn a_turn_that_runs_is_not_cut_and_the_one_that_waits_begins_the_agent_again_when_it_ends() {
    let profiles = Profiles::new("acct-running");
    let mut talk = thread_on(&profiles, "alpha");
    say(&mut talk, "a long job");
    talk.update(said("on it"));
    // The person switches (or a rotation of another Thread does) while this turn runs.
    profiles.switch_to("work");
    say(&mut talk, "and then this");
    assert_eq!(talk.restarts, 0, "the turn that runs is not cut for it");
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/prompt"], "no stop, and no second prompt, was said");
    prompt_ends(&mut talk);
    assert_eq!(talk.restarts, 1, "the turn that waited is the one that begins the agent again");
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/prompt"], "and nothing goes to the old one");
    talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
    comes_up(&mut talk, "s2");
    assert_eq!(prompts(&talk), [pair("s1", "a long job"), pair("s2", "and then this")]);
}

#[test]
fn an_agent_that_is_not_looked_at_is_never_begun_again_whatever_the_store_says() {
    let profiles = Profiles::new("acct-unwatched");
    // `cursio acp` looks at the store only for an agent that has a folder for its account and whose variable the person did not set (`cli::run`).
    let mut talk = Talk::new(Options { command: vec![PROGRAM.into()], ..chatty() });
    talk.up();
    profiles.switch_to("work");
    say(&mut talk, "one");
    prompt_ends(&mut talk);
    say(&mut talk, "two");
    assert_eq!((talk.restarts, prompts(&talk)), (0, vec![pair("s1", "one"), pair("s1", "two")]));
    // And the rule that decides who is looked at.
    let command = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<String>>();
    let (none, claude_is_set) = (|_: &str| false, |name: &str| name == "CLAUDE_CONFIG_DIR");
    assert_eq!(cli::account_product(&command(&[PROGRAM]), &none), Some(Product::Claude));
    assert_eq!(cli::account_product(&command(&[PROGRAM]), &claude_is_set), None, "what the person set is theirs, and a profile never replaces it");
    assert_eq!(cli::account_product(&command(&["gemini", "--experimental-acp"]), &none), Some(Product::Gemini));
    // Mended to the new fact (S09): pi's card names the variable of an account's folder now, so a Thread of pi looks at the store like the others; the store holds no pi account until the person makes one
    // (`vendors::pi_account_tests`), and with none in use nothing is begun again.
    assert_eq!(cli::account_product(&command(&["pi"]), &none), Some(Product::Pi));
    assert_eq!(cli::account_product(&command(&["pi"]), &|name: &str| name == "PI_CODING_AGENT_DIR"), None, "what the person set is theirs, pi's too");
    assert_eq!(cli::account_product(&command(&["dsh", "--profile", "acp"]), &none), None, "an agent with no folder for an account has none to look at");
    assert_eq!(cli::account_product(&command(&["/opt/fake/agent", "--acp"]), &none), None, "nor one that is not known");
}

#[test]
fn a_store_with_nobody_in_use_leaves_the_agent_as_it_is() {
    let scratch = Scratch::new("acct-nobody");
    let base = scratch.create().join("accounts");
    let mut talk = Talk::new(Options { command: vec![PROGRAM.into()], ..chatty() });
    // It was begun with no account in use (the person's own login), and none is in use now.
    talk.engine.watch_account(base.clone(), Product::Claude, None);
    talk.up();
    say(&mut talk, "one");
    prompt_ends(&mut talk);
    say(&mut talk, "two");
    assert_eq!((talk.restarts, prompts(&talk)), (0, vec![pair("s1", "one"), pair("s1", "two")]));
    // An account that is put in use later is another account than the login the agent has: the next turn is the first of a new session.
    prompt_ends(&mut talk);
    accounts::add_in(&base, Product::Claude, "work", NOW).unwrap();
    say(&mut talk, "three");
    assert_eq!(talk.restarts, 1);
}

#[test]
fn a_replacement_on_an_unexpected_profile_gets_no_words_or_files_even_if_the_name_matches() {
    let profiles = Profiles::new("acct-changed-again");
    for began in [None, Some(profiles.dir("alpha")), Some(profiles.base.join("other").join("work"))] {
        profiles.switch_to("alpha");
        let mut talk = thread_on(&profiles, "alpha");
        talk.heard();
        profiles.switch_to("work");
        talk.says(chat::Input::Say { text: "private".into(), files: vec!["/w/private.txt".into()] });
        assert_eq!(talk.restarts, 1);
        say(&mut talk, "more words");
        talk.ev(Ev::Restarted(Ok(began)));
        assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
        assert_eq!(talk.exit, Some(1));
        assert!(talk.engine.waiting().is_empty());
        let given: Vec<_> = talk.heard().into_iter().filter_map(|event| match event {
            chat::Event::QueueDropped { texts, files, .. } => Some((texts, files)),
            _ => None,
        }).collect();
        assert_eq!(given, [(vec!["private".to_string(), "more words".to_string()], vec![vec!["/w/private.txt".to_string()], Vec::new()])]);
    }
}

#[test]
fn an_agent_that_cannot_be_begun_again_ends_the_thread_with_the_reason_and_the_turn_does_not_run_on_the_old_account() {
    let profiles = Profiles::new("acct-failed");
    let mut talk = thread_on(&profiles, "alpha");
    talk.heard();
    profiles.switch_to("work");
    say(&mut talk, "say it again");
    assert_eq!(talk.restarts, 1);
    talk.ev(Ev::Restarted(Err("cannot run /opt/fake/fake_claude_acp: no such file or directory".into())));
    let told = talk.heard();
    let words = "switching to the account work failed: cannot run /opt/fake/fake_claude_acp: no such file or directory";
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text == words)), "an error row in the usual words: {told:?}");
    assert!(matches!(told.last(), Some(chat::Event::Over)), "the Thread is over, and says so last: {told:?}");
    assert_eq!(talk.exit, Some(1));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "the old account is not used in its place: nothing was said to the agent that runs");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { text, .. } if text == SWITCHED_TO_WORK)), "and it is not said that it switched");
}

#[test]
fn a_turn_that_waited_for_an_agent_that_could_not_be_begun_again_is_not_held_for_it_any_more() {
    let profiles = Profiles::new("acct-failed-stop");
    let mut talk = thread_on(&profiles, "alpha");
    talk.heard();
    profiles.switch_to("work");
    say(&mut talk, "say it again");
    assert_eq!((talk.restarts, talk.engine.waiting()), (1, vec!["say it again".to_string()]), "the turn waits for the new account, first in the queue");
    talk.ev(Ev::Restarted(Err("cannot run /opt/fake/fake_claude_acp: no such file or directory".into())));
    assert_eq!(talk.exit, Some(1), "the Thread is over");
    talk.heard();
    // The new session that the turn waited for is not coming: a Stop now meets no turn that is held for it, so it does not give the turn up as the Stop of the test below does
    // (`QueueDropped`: the words back to the field, and a note of it) for an agent that is on its way. Nothing is at work here and nothing is held: it says nothing.
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    assert!(told.is_empty(), "a Stop after the failure gives nothing up and says nothing: {told:?}");
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "and nothing is said to the agent");
}

#[test]
fn a_profile_change_during_a_turn_keeps_each_queue_private_until_the_next_hello() {
    let profiles = Profiles::new("acct-interrupted");
    let mut talk = thread_on(&profiles, "alpha");
    let home = profiles.base.join("saved");
    talk.engine.queue_folder = Some(home.clone());
    let old = talk.engine.queue_keys();
    let target = thread_on(&profiles, "work").engine.queue_keys();
    let disk = |keys: &[String]| crate::scrollsave::read_queue_in(&home, keys);
    say(&mut talk, "running");
    profiles.switch_to("work");
    talk.says(chat::Input::Say { text: "private".into(), files: vec!["/w/private.txt".into()] });
    assert!(disk(&old).is_empty());
    let pending = disk(&target);
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].text, "private");
    assert_eq!(pending[0].files, ["/w/private.txt"]);
    // A second switch before the first turn ends must not run those words on alpha.
    profiles.switch_to("alpha");
    prompt_ends(&mut talk);
    assert_eq!(prompts(&talk), [pair("s1", "running")]);
    assert_eq!(talk.engine.waiting(), ["private"]);
    assert!(disk(&old).is_empty());
    assert_eq!(disk(&target), pending);
    // A new process that has not read the waiting list cannot replace it.
    drop(talk);
    let mut fresh = thread_on(&profiles, "alpha");
    fresh.engine.queue_folder = Some(home.clone());
    profiles.switch_to("work");
    say(&mut fresh, "another");
    assert!(fresh.heard().iter().any(|e| matches!(e, chat::Event::QueueDropped { texts, .. } if texts == &["another"])));
    assert_eq!(disk(&target), pending);
    assert!(disk(&old).is_empty());
}

#[test]
fn a_replacement_does_not_overwrite_an_unread_queue_when_it_names_its_session() {
    use crate::scrollsave::{QueuedLine, read_queue_in, write_queue_in};

    for (session, occupied) in [("s2", true), ("s1", true), ("s1", false)] {
        let profiles = Profiles::new("acct-overlap");
        let mut talk = thread_on(&profiles, "alpha");
        let home = talk.engine.queue_folder.clone().unwrap();
        let other = thread_on(&profiles, "work");
        let held = [other.engine.queue_key("s1")];
        let destination = [other.engine.queue_key(session)];
        profiles.switch_to("work");
        say(&mut talk, "new words");
        talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
        let pending = read_queue_in(&home, &held);
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].text, "new words");
        let earlier = [QueuedLine { text: "earlier words".into(), files: vec!["/w/earlier.txt".into()], ..Default::default() }];
        if occupied {
            write_queue_in(&home, &destination, &earlier).unwrap();
        }
        talk.heard();
        comes_up(&mut talk, session);
        if occupied {
            assert_eq!(talk.exit, Some(1));
            assert!(prompts(&talk).is_empty());
            assert_eq!(read_queue_in(&home, &destination), earlier);
            let events = talk.heard();
            if destination != held {
                assert_eq!(talk.engine.waiting(), ["new words"]);
                assert_eq!(read_queue_in(&home, &held), pending);
            } else {
                assert!(talk.engine.waiting().is_empty());
                assert!(events.iter().any(|e| matches!(e, chat::Event::QueueDropped { texts, .. } if texts == &["new words"])));
            }
            assert!(!events.iter().any(|e| matches!(e, chat::Event::Hello { ready: true, .. })));
        } else {
            assert_eq!(prompts(&talk), [pair("s1", "new words")]);
            assert!(read_queue_in(&home, &destination).is_empty());
        }
    }
}

#[test]
fn what_waits_in_the_queue_and_what_the_thread_shows_survive_the_restart() {
    let profiles = Profiles::new("acct-queue");
    let mut talk = thread_on(&profiles, "alpha");
    let home = talk.engine.queue_folder.clone().unwrap();
    let old = talk.engine.queue_keys();
    let disk = |keys: &[String]| crate::scrollsave::read_queue_in(&home, keys).into_iter().map(|line| line.text).collect::<Vec<_>>();
    say(&mut talk, "one");
    talk.update(said("a"));
    say(&mut talk, "two");
    say(&mut talk, "three");
    profiles.switch_to("work");
    prompt_ends(&mut talk);
    assert_eq!(talk.restarts, 1, "`two` is the turn that begins the agent again");
    assert_eq!(disk(&old), ["two", "three"]);
    // Words that are typed while the agent is begun again wait with the rest, behind them.
    say(&mut talk, "four");
    // Until the replacement confirms its session, new words belong only to that profile.
    let transfer = thread_on(&profiles, "work").engine.queue_keys();
    assert_eq!(disk(&old), ["two", "three"]);
    assert_eq!(disk(&transfer), ["four"]);
    assert_eq!(talk.restarts, 1);
    talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
    comes_up(&mut talk, "s2");
    let new = talk.engine.queue_keys();
    assert_ne!(old, new);
    assert!(disk(&old).is_empty());
    assert!(disk(&transfer).is_empty());
    assert_eq!(disk(&new), ["three", "four"]);
    update_in(&mut talk, "s2", said("b"));
    prompt_ends(&mut talk);
    update_in(&mut talk, "s2", said("c"));
    prompt_ends(&mut talk);
    update_in(&mut talk, "s2", said("d"));
    prompt_ends(&mut talk);
    assert!(disk(&new).is_empty());
    assert_eq!(talk.restarts, 1, "the ones that waited go on the new session, with no second restart");
    assert_eq!(prompts(&talk), [pair("s1", "one"), pair("s2", "two"), pair("s2", "three"), pair("s2", "four")], "in the order they were said");
    let told = talk.heard();
    assert!(
        !told.iter().any(|event| matches!(event, chat::Event::Reset | chat::Event::Over | chat::Event::Unqueued { .. })),
        "nothing was taken away: {told:?}"
    );
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    let words = format!("note: {SWITCHED_TO_WORK}");
    assert_eq!(
        rows_of(&log),
        ["user: one", "said: a", words.as_str(), "user: two", "said: b", "user: three", "said: c", "user: four", "said: d"],
        "every row stays, the note once between the turns, and nothing waits any more"
    );
}

#[test]
fn the_rotation_of_a_turn_that_hit_the_limit_is_read_when_the_next_turn_begins() {
    let profiles = Profiles::new("acct-rotation");
    accounts::set_auto_rotate_in(&profiles.base, Some(Product::Claude), true).unwrap();
    let mut talk = thread_on(&profiles, "alpha");
    say(&mut talk, "work on it");
    hits_the_limit(&mut talk);
    assert_eq!(profiles.in_use(), profiles.dir("work"), "the rotation switched the store when the turn failed");
    assert_eq!(talk.restarts, 0, "and begins nothing: no turn begins");
    // What the Thread's Retry says: the same words again. It is the first turn on the account the rotation chose.
    say(&mut talk, "work on it");
    assert_eq!(talk.restarts, 1);
    talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
    comes_up(&mut talk, "s2");
    assert_eq!(prompts(&talk), [pair("s1", "work on it"), pair("s2", "work on it")]);
}

#[test]
fn a_follow_up_that_waited_for_a_turn_that_hit_the_limit_runs_on_the_account_the_rotation_chose() {
    let profiles = Profiles::new("acct-follow-up");
    accounts::set_auto_rotate_in(&profiles.base, Some(Product::Claude), true).unwrap();
    let mut talk = thread_on(&profiles, "alpha");
    say(&mut talk, "work on it");
    say(&mut talk, "and then this");
    assert_eq!(talk.restarts, 0);
    hits_the_limit(&mut talk);
    assert_eq!(talk.restarts, 1, "the turn that was running was not cut (it failed on its own); the one that waited begins the agent again");
    talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
    comes_up(&mut talk, "s2");
    assert_eq!(prompts(&talk), [pair("s1", "work on it"), pair("s2", "and then this")]);
}

#[test]
fn the_threads_own_retry_on_the_same_account_begins_nothing_again() {
    let profiles = Profiles::new("acct-retry");
    // The limit is noted against the account in use; with no rotation nothing is switched, so there is nothing to begin again for.
    let mut talk = thread_on(&profiles, "alpha");
    say(&mut talk, "work on it");
    hits_the_limit(&mut talk);
    assert_eq!(profiles.in_use(), profiles.dir("alpha"), "no rotation was asked for");
    say(&mut talk, "work on it");
    assert_eq!((talk.restarts, prompts(&talk)), (0, vec![pair("s1", "work on it"), pair("s1", "work on it")]));
}

#[test]
fn the_ring_of_the_context_is_of_nothing_used_when_the_session_is_a_new_one() {
    let profiles = Profiles::new("acct-ring");
    let mut talk = thread_on(&profiles, "alpha");
    say(&mut talk, "one");
    talk.update(json!({"sessionUpdate": "usage_update", "used": 150_000, "size": 200_000}));
    prompt_ends(&mut talk);
    let mut log = chat::ChatLog::default();
    talk.heard().into_iter().for_each(|event| log.apply(event));
    assert_eq!(log.usage.as_ref().map(|usage| usage.used), Some(150_000));
    profiles.switch_to("work");
    say(&mut talk, "two");
    let told = talk.heard();
    // Mended to the new fact: the old reading is told away as a report of nothing at all, and not as a count of nothing under the old window, which a window now holds as the request that
    // begins (`chat::readout`) and so would go on saying 150,000 until the new session spoke.
    assert!(told.contains(&chat::Event::Usage { used: 0, size: 0, cost: None }), "the old session's context is not the new one's: {told:?}");
    told.into_iter().for_each(|event| log.apply(event));
    assert_eq!(log.usage, None, "the ring says nothing until the new session says its own");
}

#[test]
fn a_stop_while_the_agent_is_begun_again_gives_back_the_words_that_wait_and_the_new_session_has_nothing_to_do() {
    let profiles = Profiles::new("acct-stop");
    let mut talk = thread_on(&profiles, "alpha");
    say(&mut talk, "one");
    prompt_ends(&mut talk);
    profiles.switch_to("work");
    say(&mut talk, "two");
    say(&mut talk, "three");
    assert_eq!(talk.restarts, 1);
    talk.heard();
    // The turn that waits for the new account is the first of what waits: a Stop gives it up with the rest, as a Stop does, and says so.
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    let gave = |event: &chat::Event| matches!(event, chat::Event::QueueDropped { texts, .. } if texts == &["two".to_string(), "three".to_string()]);
    assert!(told.iter().any(gave), "both come back to the field, in the order they were said: {told:?}");
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::Unqueued { at: 0 })).count(), 2, "and neither waits in the Thread: {told:?}");
    // The agent comes up on the new account all the same, and the words that are said after that are the first of it.
    talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
    comes_up(&mut talk, "s2");
    assert_eq!(prompts(&talk), [pair("s1", "one")], "no turn began for what was given up");
    say(&mut talk, "four");
    assert_eq!((talk.restarts, prompts(&talk)), (1, vec![pair("s1", "one"), pair("s2", "four")]), "once, and on the new session");
    let told = talk.heard();
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::Note { text, .. } if text == SWITCHED_TO_WORK)).count(), 1, "the note stays: {told:?}");
}

#[test]
fn the_turn_that_waits_for_the_restart_waits_in_the_queue_in_its_place_and_can_be_taken_back_like_any() {
    let profiles = Profiles::new("acct-remove");
    let mut talk = thread_on(&profiles, "alpha");
    say(&mut talk, "one");
    prompt_ends(&mut talk);
    profiles.switch_to("work");
    say(&mut talk, "two");
    say(&mut talk, "three");
    assert_eq!((talk.restarts, talk.engine.waiting()), (1, vec!["two".to_string(), "three".to_string()]), "what the window shows waiting is what the queue has");
    talk.heard();
    // The cross of the second row, then of the first: the places are the ones the window counts.
    talk.says(chat::Input::Unqueue { at: 1, text: "three".into() });
    // MENDED to the new fact: after a change of its queue the program also names its lines (`QueueFacts`), so that a window can pick them by name.
    assert_eq!(talk.heard(), [chat::Event::Unqueued { at: 1 }, chat::queue_join::names_of(&[(1, "two")])]);
    talk.says(chat::Input::Unqueue { at: 0, text: "two".into() });
    assert_eq!(talk.heard(), [chat::Event::Unqueued { at: 0 }, chat::queue_join::names_of(&[])]);
    // The agent comes up on the new account with nothing to do, and the next words are the first of it.
    talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
    comes_up(&mut talk, "s2");
    assert_eq!(prompts(&talk), [pair("s1", "one")], "what was taken back does not begin");
    say(&mut talk, "four");
    assert_eq!((talk.restarts, prompts(&talk)), (1, vec![pair("s1", "one"), pair("s2", "four")]));
}

#[test]
fn a_switch_while_a_command_asks_leave_or_a_question_waits_cuts_neither_and_the_answer_goes_to_the_agent_that_asked_before_the_turn_that_waits_begins_the_agent_again() {
    let question = json!([{"id": "which", "prompt": "And now?", "options": [{"id": "a", "label": "Left"}]}]);
    for (n, what) in ["a command asks leave", "a question asks"].into_iter().enumerate() {
        let profiles = Profiles::new(&format!("acct-ask-{n}"));
        let mut talk = thread_on(&profiles, "alpha");
        say(&mut talk, "a long job");
        talk.update(call("t1", "Run the tests", "execute", "in_progress"));
        talk.hears(if n == 0 { permission_request(70, "t1", &ALLOW_OR_NOT) } else { cursor_asks(71, question.clone()) });
        let (ask, ..) = ask_of(&talk.heard());
        // The person switches (or a rotation of another Thread does) while the card waits, and says what is to come after the turn.
        profiles.switch_to("work");
        say(&mut talk, "and then this");
        assert_eq!(talk.restarts, 0, "{what}: the turn that waits for a person is not cut for the account");
        assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/prompt"], "{what}: nothing more is said to the agent");
        talk.says(if n == 0 { chat::Input::Answer { ask, choice: Some(0) } } else { chat::Input::Pick { ask, chosen: vec![0], text: None } });
        assert_eq!(talk.sent_methods().last().map(String::as_str), Some("(answer)"), "{what}: the answer goes to the agent that asked");
        assert_eq!(talk.restarts, 0, "{what}: and the turn is still the old agent's");
        prompt_ends(&mut talk);
        assert_eq!(talk.restarts, 1, "{what}: the turn that waited is the one that begins the agent again, once");
        talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
        comes_up(&mut talk, "s2");
        assert_eq!(prompts(&talk), [pair("s1", "a long job"), pair("s2", "and then this")], "{what}");
    }
}

/// What a person chose on the chips of the Thread (the model, here) is the Thread's and not the session's that is left: the agent that is begun again for another account is asked for
/// it in the new session, as a Thread that wakes is asked for what it was (`woke`), and a choice made while the agent comes up is kept the same. A new session says its own settings, and
/// a chip fell back to the model the agent begins with, with no note, for the turn that waited.
#[test]
fn what_the_person_chose_on_the_chips_is_asked_of_the_agent_that_is_begun_again_for_another_account_also_what_was_chosen_while_it_comes_up() {
    for (n, when) in ["before the switch", "while the agent comes up"].into_iter().enumerate() {
        let profiles = Profiles::new(&format!("acct-chips-{n}"));
        let mut talk = Talk::new(Options { command: vec![PROGRAM.into()], ..chatty() });
        talk.engine.watch_account(profiles.base.clone(), Product::Claude, Some(profiles.dir("alpha")));
        talk.up_saying(omps_options());
        talk.heard();
        let choose = |talk: &mut Talk| talk.says(chat::Input::Set { id: "model".into(), value: "m2".into() });
        if n == 0 {
            choose(&mut talk);
            let id = last_id(&talk);
            talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {}}));
        }
        profiles.switch_to("work");
        say(&mut talk, "and then this");
        assert_eq!(talk.restarts, 1, "{when}: the agent is begun again for the turn");
        if n == 1 {
            choose(&mut talk);
        }
        talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
        comes_up_saying(&mut talk, "s2", omps_options());
        let asked: Vec<(String, String)> = talk
            .sent
            .iter()
            .filter(|sent| sent["method"] == "session/set_config_option" && sent["params"]["sessionId"] == "s2")
            .map(|sent| (sent["params"]["configId"].as_str().unwrap_or_default().to_string(), sent["params"]["value"].as_str().unwrap_or_default().to_string()))
            .collect();
        assert_eq!(asked, [("model".to_string(), "m2".to_string())], "{when}: the model that was chosen is asked of the new session, and nothing else");
        let methods = talk.sent_methods();
        assert_eq!(methods[methods.len() - 2..], ["session/set_config_option", "session/prompt"], "{when}: and it is asked before the turn that waited begins");
        let model = settings_told(&talk.heard()).into_iter().find(|setting| setting.id == "model").expect("the model is a setting");
        assert_eq!(model.current, "m2", "{when}: the chip says what was chosen");
    }
}

// ---- the engine with a program that runs

/// A program that stands in for Claude's adapter: it answers `initialize`, opens a session of its own for each `session/new` (named by its own
/// process number, so that a process that is new has sessions that are new), and says to each prompt the account folder that its environment has.
/// Words that hold `ratelimit` are answered with the error a rate limit gives. It is shell and nothing else, so that no program is started for a line.
#[cfg(unix)]
fn stand_in(folder: &Path, name: &str) -> PathBuf {
    let text = r#"#!/bin/sh
n=0
while IFS= read -r line; do
  rest=${line#*\"id\":}
  id=${rest%%[!0-9]*}
  case $line in
    *'"method":"initialize"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":1,"agentInfo":{"name":"stand-in","title":"Stand-in"},"agentCapabilities":{},"authMethods":[]}}\n' "$id" ;;
    *'"method":"session/new"'*)
      n=$((n + 1))
      sid="sess-$$-$n"
      printf '{"jsonrpc":"2.0","id":%s,"result":{"sessionId":"%s"}}\n' "$id" "$sid" ;;
    *'"method":"session/prompt"'*)
      case $line in
        *ratelimit*)
          printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32603,"message":"rate_limit_error: 5-hour limit reached"}}\n' "$id" ;;
        *)
          printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"%s","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"config dir: %s session: %s"}}}}\n' "$sid" "$CLAUDE_CONFIG_DIR" "$sid"
          printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"end_turn"}}\n' "$id" ;;
      esac ;;
  esac
done
"#;
    let program = stage::executable(&folder.join(name), text);
    // The system looks at a program the first time it is run, which takes a moment of its own: it is paid here and not by the first answer.
    stage::first_run(&program);
    program
}

/// The engine and a real program on the other side of it, as `cli::run` has them: what the engine says goes to the program, what the program says
/// goes to the engine, and `Out::Restart` runs the program again with `cli::restart_agent`.
#[cfg(unix)]
struct Live {
    engine: Engine,
    agent: Option<cli::Agent>,
    tx: mpsc::Sender<Ev>,
    rx: mpsc::Receiver<Ev>,
    backlog: Arc<cli::Backlog>,
    command: Vec<String>,
    cwd: PathBuf,
    accounts: PathBuf,
    began: Instant,
    chat: Vec<chat::Event>,
    exit: Option<i32>,
    /// How long each run of the program again took, from the ask to the program being there.
    restarts: Vec<Duration>,
}

#[cfg(unix)]
impl Live {
    /// The program that runs (the harness never lets one go: that is `cli::run`'s, when a Thread sleeps).
    fn agent(&self) -> &cli::Agent {
        self.agent.as_ref().expect("the stand-in runs")
    }

    fn new(profiles: &Profiles, program: &Path) -> Live {
        let command = vec![program.display().to_string()];
        let cwd = std::env::temp_dir();
        let (tx, rx) = mpsc::channel::<Ev>();
        let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
        let own = |_: &str| false;
        let start = cli::Start { command: &command, cwd: &cwd, omp_rpc: false, accounts: &profiles.base, own: &own, direct: false };
        let agent = cli::start_agent_in(&start, &tx, &backlog).expect("the stand-in runs");
        let mut engine = Engine::new(Options { command: command.clone(), cwd: cwd.clone(), ..chatty() });
        let product = cli::account_product(&command, &own).expect("the stand-in is named for Claude");
        engine.watch_account(profiles.base.clone(), product, agent.account.clone());
        let mut live = Live {
            engine,
            agent: Some(agent),
            tx,
            rx,
            backlog,
            command,
            cwd,
            accounts: profiles.base.clone(),
            began: Instant::now(),
            chat: Vec::new(),
            exit: None,
            restarts: Vec::new(),
        };
        live.feed(Ev::Start);
        live.until("the agent to be ready", |live| live.ups() == 1);
        live
    }

    /// Gives the engine what happened, does what it says, and when it asks for the program to be run again runs it and tells how it went.
    fn feed(&mut self, ev: Ev) {
        let mut outs = self.engine.on(ev, self.began.elapsed());
        loop {
            let mut restart = false;
            for out in outs.drain(..) {
                match out {
                    Out::Agent(line) => cli::say(&self.agent().to, line, &self.tx),
                    Out::Chat(event) => self.chat.push(event),
                    Out::Exit(code) => self.exit = Some(code),
                    Out::Restart => restart = true,
                    Out::Screen(_) | Out::Told(_) | Out::Login { .. } | Out::Sleep | Out::Wake { .. } | Out::Stop(_) | Out::TurnBegins | Out::EndCommands | Out::Answer { .. } => {}
                }
            }
            if !restart {
                return;
            }
            let own = |_: &str| false;
            let start = cli::Start { command: &self.command, cwd: &self.cwd, omp_rpc: false, accounts: &self.accounts, own: &own, direct: false };
            let asked = Instant::now();
            let told = cli::restart_agent(&mut self.agent, &start, &self.tx, &self.rx, &self.backlog);
            self.restarts.push(asked.elapsed());
            outs = self.engine.on(told, self.began.elapsed());
        }
    }

    /// Hears the program until `done`, as the loop of `cli::run` does.
    fn until(&mut self, what: &str, done: impl Fn(&Live) -> bool) {
        let deadline = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
        while !done(self) {
            assert!(Instant::now() < deadline, "gave up waiting for {what}; the Thread is\n{:#?}", self.log().describe());
            if let Ok(ev) = self.rx.recv_timeout(Duration::from_millis(25)) {
                self.backlog.taken(&ev);
                self.feed(ev);
            }
        }
    }

    fn say(&mut self, text: &str) {
        let input = chat::Input::Say { text: text.into(), files: Vec::new() };
        self.feed(Ev::Key(Key::Chat(serde_json::to_string(&input).expect("JSON"))));
    }

    /// How many times the Thread was told that an agent is up.
    fn ups(&self) -> usize {
        self.chat.iter().filter(|event| matches!(event, chat::Event::Hello { ready: true, .. })).count()
    }

    fn log(&self) -> chat::ChatLog {
        let mut log = chat::ChatLog::default();
        for event in &self.chat {
            log.apply(event.clone());
        }
        log
    }

    /// What the stand-in said to each prompt: the account folder of its environment, and the session it said it in.
    fn answers(&self) -> Vec<(String, String)> {
        self.log()
            .items
            .iter()
            .filter_map(|item| {
                let chat::Item::Said(said) = item else { return None };
                let (folder, session) = said.strip_prefix("config dir: ")?.split_once(" session: ")?;
                Some((folder.to_string(), session.to_string()))
            })
            .collect()
    }

    fn rows(&self) -> Vec<String> {
        rows_of(&self.log())
    }
}

#[cfg(unix)]
impl Drop for Live {
    fn drop(&mut self) {
        // SAFETY: signals the group of the stand-in, which this test started and owns.
        unsafe {
            libc::kill(-self.agent().pid, libc::SIGKILL);
        }
    }
}

/// Whether the process with this number is still there.
#[cfg(unix)]
fn is_there(pid: i32) -> bool {
    // SAFETY: signal 0 only asks whether the process is there.
    unsafe { libc::kill(pid, 0) == 0 }
}

#[cfg(unix)]
#[test]
fn a_program_that_runs_is_begun_again_on_the_account_in_use_and_its_environment_names_the_new_folder() {
    let profiles = Profiles::new("acct-live");
    let program = stand_in(profiles.scratch.path(), "fake_claude_acp_live");
    let mut live = Live::new(&profiles, &program);
    let first = live.agent().pid;
    live.say("first");
    live.until("the first answer", |live| live.answers().len() == 1);
    assert_eq!(live.answers(), [(profiles.dir("alpha").display().to_string(), format!("sess-{first}-1"))], "it was begun on the account that was in use");
    // Switch account: the store says `work`, and the words are said again.
    profiles.switch_to("work");
    let pressed = Instant::now();
    live.say("second");
    live.until("the answer on the new account", |live| live.answers().len() == 2);
    let cost = pressed.elapsed();
    let second = live.agent().pid;
    assert_ne!(second, first, "the program was begun again");
    assert_eq!(
        live.answers()[1],
        (profiles.dir("work").display().to_string(), format!("sess-{second}-1")),
        "the new process has the new folder in its environment, and a session of its own"
    );
    assert_eq!(live.restarts.len(), 1);
    eprintln!(
        "restart cost (stand-in): {cost:?} from the words said again to the first word of the new session, of which {:?} to run the program again",
        live.restarts[0]
    );
    // The old process is let go of, and a turn after that stays on the new one.
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while is_there(first) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!is_there(first), "the old agent is not left running");
    live.say("third");
    live.until("the third answer", |live| live.answers().len() == 3);
    assert_eq!(live.answers()[2], (profiles.dir("work").display().to_string(), format!("sess-{second}-1")));
    assert_eq!((live.restarts.len(), live.agent().pid), (1, second), "no second restart");
    let (rows, words) = (live.rows(), format!("note: {SWITCHED_TO_WORK}"));
    assert_eq!(rows.iter().filter(|row| **row == words).count(), 1, "the note is said once: {rows:?}");
    let at = |text: &str| rows.iter().position(|row| row == text).unwrap_or_else(|| panic!("no row `{text}` in {rows:?}"));
    assert!(at("user: first") < at(&words) && at(&words) < at("user: second"), "in its place: {rows:?}");
}

#[cfg(unix)]
#[test]
fn a_rotation_that_a_failed_turn_made_is_read_by_the_next_turn_of_a_program_that_runs() {
    let profiles = Profiles::new("acct-live-rotation");
    accounts::set_auto_rotate_in(&profiles.base, Some(Product::Claude), true).unwrap();
    let program = stand_in(profiles.scratch.path(), "fake_claude_acp_rotation");
    let mut live = Live::new(&profiles, &program);
    live.say("ratelimit please");
    live.until("the failed turn to end", |live| live.log().describe().iter().any(|row| row.starts_with("footer failed")));
    assert_eq!(profiles.in_use(), profiles.dir("work"), "the engine rotated the store at the end of the turn");
    assert!(live.restarts.is_empty(), "and begins nothing before a turn does");
    live.say("again");
    live.until("the answer on the account the rotation chose", |live| live.answers().len() == 1);
    assert_eq!(live.answers()[0].0, profiles.dir("work").display().to_string());
    assert_eq!(live.restarts.len(), 1);
}

#[cfg(unix)]
#[test]
fn a_program_that_cannot_be_run_again_is_an_error_row_and_the_turn_does_not_go_to_the_old_one() {
    let profiles = Profiles::new("acct-live-gone");
    let program = stand_in(profiles.scratch.path(), "fake_claude_acp_gone");
    let mut live = Live::new(&profiles, &program);
    live.say("first");
    live.until("the first answer", |live| live.answers().len() == 1);
    // The program is gone, so that it cannot be run again; the one that runs goes on running.
    std::fs::remove_file(&program).unwrap();
    profiles.switch_to("work");
    live.say("second");
    live.until("the end of the Thread", |live| live.exit.is_some());
    assert_eq!(live.exit, Some(1));
    let rows = live.rows();
    let errors: Vec<&String> = rows.iter().filter(|row| row.starts_with("note (bad)")).collect();
    assert_eq!(errors.len(), 1, "{rows:?}");
    assert!(
        errors[0].starts_with("note (bad): switching to the account work failed: cannot run ") && errors[0].ends_with(": it is not there"),
        "in the words of `io_words`, lower case and no full stop: {}",
        errors[0]
    );
    assert_eq!(live.answers().len(), 1, "the second turn did not go to the old account in its place");
}

#[test]
fn a_codex_check_belongs_to_one_request_one_thread_and_the_profile_that_is_still_selected() {
    let scratch = Scratch::new("codex-owner");
    let base = scratch.create().join("accounts");
    let broken = scratch.create().join("broken");
    std::fs::create_dir_all(broken.join("accounts.json")).unwrap();
    assert!(!accounts::codex_profile_matches(&broken, None, None), "an unreadable selection is not the default");
    let command = vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()];
    let mut talk = Talk::new(Options { command, ..chatty() });
    talk.engine.watch_account(base.clone(), Product::Codex, None);
    talk.up();
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    let request = crate::codex_bridge::thread_request().unwrap();
    let before = talk.sent.len();
    talk.says(chat::Input::ReadCodexThread { request: request.clone() });
    assert_eq!(talk.sent.len(), before, "the adapter never hears the question");
    let mut said = talk.heard().into_iter().find_map(|event| match event {
        chat::Event::Declared { said } if said.codex_thread.is_some() => Some(said),
        _ => None,
    }).expect("one direct answer");
    let (asked, answer) = said.codex_thread.as_mut().unwrap();
    assert_eq!(asked.as_str(), request);
    assert!(answer.is_none());
    let owner = |id: &str| Some(crate::codex_bridge::ConfirmedThread { thread_id: id.into(), generation: "test".into(), history: true });
    let run = said.run;
    assert!(talk.engine.codex_thread_for(run, None, || owner("another")).is_none());
    assert!(talk.engine.codex_thread_for(run + 1, None, || owner("s1")).is_none());
    *answer = talk.engine.codex_thread_for(run, None, || owner("s1"));
    let wire = serde_json::to_string(&chat::Event::Declared { said }).unwrap();
    assert!(!wire.contains(base.to_str().unwrap()));
    log.apply(serde_json::from_str(&wire).unwrap());
    assert_eq!(log.confirmed_codex_thread(&request).unwrap().thread_id, "s1");
    assert!(log.confirmed_codex_thread(&crate::codex_bridge::thread_request().unwrap()).is_none());
    log.apply(chat::Event::Reset);
    assert!(log.confirmed_codex_thread(&request).is_none());
    talk.says(chat::Input::Resend);
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Declared { said } if said.codex_thread.is_some())));
    let changed = talk.engine.codex_thread_for(run, None, || {
        accounts::add_in(&base, Product::Codex, "other", NOW).unwrap();
        owner("s1")
    });
    assert!(changed.is_none(), "the profile changed during the read");
    let other = accounts::profile_dir_in(&base, Product::Codex, "other");
    assert!(talk.engine.codex_thread_for(run, Some(&other), || owner("s1")).is_none());
    talk.engine.watch_account(base.clone(), Product::Codex, Some(other.clone()));
    assert!(talk.engine.codex_thread_for(run, Some(&other), || owner("s1")).is_some());
}
