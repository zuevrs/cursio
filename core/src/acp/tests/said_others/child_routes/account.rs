//! The helpers that OpenCode 2 runs apart from a turn, when the person moves the Thread to another account of the agent. The agent is begun again in a new session (`restart_for_account`) and the
//! process that ran the helpers is let go of: they ended with it, and no frame will say so, so the roster must not go on saying that they are at work. The frames of a helper are the ones of a real
//! run (`opencode_helpers`); the accounts are two folders in a place of the test's own. No agent is started and no account of the person is read.

use super::*;
use crate::accounts;
use crate::acp::plan::AgentStatus;
use crate::acp::tests::helper_words_cursor::ends_the_turn;
use crate::acp::tests::opencode_helpers::{HELPER, at_work, starts_a_helper};
use crate::sessions::Product;
use crate::testkit::scratch::Scratch;

/// A time to give the store: it keeps names, and nothing here reads it back.
const NOW: i64 = 1_760_000_000;

/// The session and the call of a helper that the new session begins.
const HELPER_2: &str = "ses_dbed3a5d0ffe9Qk2LmN7vXr4Tz";
const CALL_2: &str = "call_0f3a9c71d2b84e5f9a6c1b70";

/// The profiles of two accounts of OpenCode in a folder of the test's own, `alpha` in use and `work` made.
struct Accounts {
    base: PathBuf,
}

impl Accounts {
    fn new(scratch: &Scratch) -> Accounts {
        let base = scratch.create().join("accounts");
        accounts::add_in(&base, Product::OpenCode, "alpha", NOW).unwrap();
        accounts::add_in(&base, Product::OpenCode, "work", NOW).unwrap();
        Accounts { base }
    }

    fn dir(&self, name: &str) -> PathBuf {
        accounts::profile_dir_in(&self.base, Product::OpenCode, name)
    }

    /// What `Switch account` does to the store.
    fn switch_to(&self, name: &str) {
        accounts::use_profile_in(&self.base, Product::OpenCode, name, NOW).unwrap();
    }
}

/// A Thread of OpenCode that was begun on `alpha`, whose first turn launched a helper and ended: the helper goes on, and the Manager was told that one task is left.
fn with_a_helper_at_work(accounts: &Accounts) -> Talk {
    let mut talk = at_work();
    talk.engine.watch_account(accounts.base.clone(), Product::OpenCode, Some(accounts.dir("alpha")));
    starts_a_helper(&mut talk);
    ends_the_turn(&mut talk);
    talk.heard();
    assert_eq!(background(&talk), Some(1), "one task is left: {:?}", talk.told);
    talk
}

/// What the window was last told of the helper `session` in the roster: its status, and whether it runs apart from its turn.
fn roster_of(told: &[chat::Event], session: &str) -> Option<(AgentStatus, bool)> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Subagents { items } => items.iter().find(|item| item.id == session).map(|item| (item.status, item.detached)),
        _ => None,
    })
}

/// How many background tasks the Manager was last told were left when the agent was done for now.
fn background(talk: &Talk) -> Option<u32> {
    talk.told.iter().rev().find(|told| told.state == Some(crate::wire::AgentState::Done)).and_then(|told| told.background)
}

/// A word of the person's, which begins a turn.
fn says(talk: &mut Talk, words: &str) {
    talk.says(chat::Input::Say { text: words.into(), files: Vec::new() });
}

/// The program was begun again on the account `on` and answers what is asked of each connection, as the one before it did: `initialize`, and a session of its own.
fn comes_up(talk: &mut Talk, accounts: &Accounts, on: &str, session: &str) {
    talk.ev(Ev::Restarted(Ok(Some(accounts.dir(on)))));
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
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": session}}));
}

/// What the agent says in the session `session`.
fn update_in(talk: &mut Talk, session: &str, update: Value) {
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": update}}));
}

/// The three updates that launch a helper, as the real run said them (`opencode_helpers::starts_a_helper`), in the session `session`, and what the window was told of them.
fn launches_in(talk: &mut Talk, session: &str, call: &str, helper: &str) -> Vec<chat::Event> {
    update_in(talk, session, json!({"sessionUpdate": "tool_call", "toolCallId": call, "name": "subagent", "title": "subagent", "kind": "think", "status": "pending", "locations": [], "rawInput": {}}));
    update_in(talk, session, json!({
        "sessionUpdate": "tool_call_update", "toolCallId": call, "status": "in_progress", "kind": "think", "title": "subagent", "locations": [],
        "rawInput": {"agent": "explore", "description": "Count the lines of notes.txt", "prompt": "Count the lines of the file notes.txt in the directory /work."},
    }));
    update_in(talk, session, json!({
        "sessionUpdate": "tool_call_update", "toolCallId": call, "status": "completed", "locations": [],
        "content": [{"type": "content", "content": {"type": "text", "text": "The subagent is working in the background."}}],
        "rawOutput": {"metadata": {"sessionID": helper, "status": "running", "truncated": false}},
    }));
    talk.heard()
}

fn prompt_session(talk: &Talk) -> Option<String> {
    talk.sent.iter().rev().find(|sent| sent["method"] == "session/prompt").and_then(|sent| sent["params"]["sessionId"].as_str()).map(str::to_string)
}

#[test]
fn a_helper_that_ran_apart_in_the_process_that_is_left_is_stopped_when_the_agent_is_begun_again_on_another_account() {
    let scratch = Scratch::new("child-routes-account");
    let accounts = Accounts::new(&scratch);
    let mut talk = with_a_helper_at_work(&accounts);

    // The person moves to the other account and speaks: the program that ran the helper is let go of, so the helper is over, as stopped (nobody said that it ended), before the new program is even up.
    accounts.switch_to("work");
    says(&mut talk, "and now?");
    assert_eq!(talk.restarts, 1, "the agent is begun again on the account in use");
    let told = talk.heard();
    assert_eq!(roster_of(&told, HELPER), Some((AgentStatus::Aborted, true)), "the helper went with the program that ran it: {told:?}");

    // The turn that waited is the first of the new session, and the roster does not turn for a helper that the new program knows nothing of.
    comes_up(&mut talk, &accounts, "work", "s2");
    assert_eq!(prompt_session(&talk).as_deref(), Some("s2"), "the words go in the new session: {:?}", talk.sent_methods());
    let told = talk.heard();
    assert_eq!(roster_of(&told, HELPER), None, "nothing tells the helper as at work again: {told:?}");
    ends_the_turn(&mut talk);
    let told = talk.heard();
    assert_eq!(roster_of(&told, HELPER), None, "the end of the turn has nothing left to close: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })), "{told:?}");
    assert_eq!(background(&talk), None, "the Manager does not wait for a report that cannot come: {:?}", talk.told);
}

#[test]
fn a_question_that_the_process_that_is_left_asked_is_given_up_with_it_and_a_late_press_of_its_card_reaches_nobody_in_the_new_one() {
    let scratch = Scratch::new("child-routes-account-ask");
    let accounts = Accounts::new(&scratch);
    let mut talk = with_a_helper_at_work(&accounts);

    // The helper, apart from any turn, asks leave for a call (the request 40) and its card is drawn. The person does not answer it: they move to the other account and speak.
    talk.hears(asks_leave(40, HELPER, "call_edit_1", &OPENCODE_OFFERS));
    let (old, ..) = ask_of(&talk.heard());
    accounts.switch_to("work");
    says(&mut talk, "and now?");
    assert_eq!(talk.restarts, 1, "the agent is begun again on the account in use");
    // What the program that is left asked is given up with it, before the new one is up: its request is answered as a question that is let go of is, and its card is taken away.
    assert_eq!(answers_to(&talk, 40), [cancelled()], "the request of the old program is answered once, as given up");
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id, ok: false, .. } if *id == old)), "the card is over: {told:?}");
    assert!(talk.asks_is_empty(), "nothing of the old program is asked any more");

    // The new program counts its requests from the first, so a request of its own can have the number 40 again. It is asked at once, the late press of the old card answers neither, and the person's
    // choice of the new card is the one answer that the new program hears.
    comes_up(&mut talk, &accounts, "work", "s2");
    talk.heard();
    talk.says(chat::Input::Answer { ask: old, choice: Some(0) });
    assert_eq!(answers_to(&talk, 40), [cancelled()], "a late press of the old card is sent to nobody");
    talk.hears(asks_leave(40, "s2", "call_edit_2", &OPENCODE_OFFERS));
    let (new, ..) = ask_of(&talk.heard());
    assert_ne!(new, old, "the question of the new program is a card of its own");
    talk.says(chat::Input::Answer { ask: new, choice: Some(0) });
    assert_eq!(answers_to(&talk, 40), [cancelled(), selected("once")], "the new request is answered by the person's choice, once");
}

#[test]
fn a_helper_that_the_new_session_launches_runs_apart_as_any_and_is_kept_through_the_end_of_its_turn() {
    let scratch = Scratch::new("child-routes-account-new-helper");
    let accounts = Accounts::new(&scratch);
    let mut talk = with_a_helper_at_work(&accounts);
    accounts.switch_to("work");
    says(&mut talk, "and now?");
    comes_up(&mut talk, &accounts, "work", "s2");
    talk.heard();

    // What the restart closed is the old program's: a helper that the new one launches is at work through the turn that began it, as it would have been with no switch.
    let told = launches_in(&mut talk, "s2", CALL_2, HELPER_2);
    assert_eq!(roster_of(&told, HELPER_2), Some((AgentStatus::Running, true)), "{told:?}");
    ends_the_turn(&mut talk);
    let told = talk.heard();
    assert_eq!(roster_of(&told, HELPER_2), None, "the end of its own turn leaves it at work: {told:?}");
    assert_eq!(background(&talk), Some(1), "{:?}", talk.told);
}

#[test]
fn a_switch_of_account_with_no_helper_at_work_tells_the_roster_nothing() {
    let scratch = Scratch::new("child-routes-account-none");
    let accounts = Accounts::new(&scratch);
    let mut talk = at_work();
    talk.engine.watch_account(accounts.base.clone(), Product::OpenCode, Some(accounts.dir("alpha")));
    ends_the_turn(&mut talk);
    talk.heard();
    accounts.switch_to("work");
    says(&mut talk, "and now?");
    comes_up(&mut talk, &accounts, "work", "s2");
    ends_the_turn(&mut talk);
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Subagents { .. })), "there was no helper to close: {told:?}");
}
