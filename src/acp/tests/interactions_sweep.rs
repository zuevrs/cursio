//! Every state of the engine against every event that can reach it, once (`night_thread_interactions`). A cell is built as a person meets it:
//! the Thread is brought to the state, the event happens, and what the engine said and did is written down (`--nocapture` prints one line a
//! cell, which is the matrix of the audit). What the window was told is put in a `ChatLog` as the window puts it, so that what the window
//! would DRAW can be read too. Then the Thread is asked to go on the way a person goes on from anywhere: Stop (unless one is on its way:
//! a second one ends the program), whatever the agent still owes is answered, time passes, and a message is sent. Asserted for every cell:
//! - the Thread is never stuck: the message goes to the agent (or the program has ended, which the window answers with its own band);
//! - nothing is said twice: no message goes to the agent more than once;
//! - nothing stale is drawn: no question that nothing holds, no countdown that nothing counts, no work or question in a Thread whose program
//!   is gone, and once the Thread has gone on, nothing waits, works or queues.
//!
//! No agent runs; `Talk` speaks for it, and the stand-in answers each request by its method.

use super::*;
use crate::accounts;
use crate::chat::{ChatLog, Item};
use crate::sessions::Product;
use crate::testkit::scratch::Scratch;
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};

const NOW: i64 = 1_760_000_000;
/// A program that `accounts::product_for_command` takes for Claude and that no vendor card knows (as `account_restart.rs` has it).
const PROGRAM: &str = "/opt/fake/fake_claude_acp";
const OVERLOADED: &str = "529 overloaded_error: Overloaded";

fn on() -> bool {
    true
}

/// Two accounts of Claude in a folder of this test's own, `alpha` in use.
struct Profiles {
    _scratch: Scratch,
    base: PathBuf,
}

impl Profiles {
    fn new() -> Profiles {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let scratch = Scratch::new(&format!("interactions-sweep-{}", MADE.fetch_add(1, Ordering::Relaxed)));
        let base = scratch.create().join("accounts");
        accounts::add_in(&base, Product::Claude, "alpha", NOW).unwrap();
        accounts::add_in(&base, Product::Claude, "work", NOW).unwrap();
        Profiles { _scratch: scratch, base }
    }

    fn dir(&self, name: &str) -> PathBuf {
        accounts::profile_dir_in(&self.base, Product::Claude, name)
    }
}

/// A Thread in a state, what the window has made of what it was told, and what must stay alive (the folder of the accounts).
struct Rig {
    talk: Talk,
    log: ChatLog,
    profiles: Option<Profiles>,
    /// The requests that the builder answered by hand: the stand-in does not answer them again when the Thread goes on.
    answered: HashSet<u64>,
}

impl Rig {
    fn new(talk: Talk) -> Rig {
        Rig::with(talk, None)
    }

    fn with(talk: Talk, profiles: Option<Profiles>) -> Rig {
        let mut rig = Rig { talk, log: ChatLog::default(), profiles, answered: HashSet::new() };
        rig.listen();
        rig
    }

    /// What the window was told since it last looked, put in its log in the order it came: the names of the events.
    fn listen(&mut self) -> Vec<String> {
        let mut told = Vec::new();
        for event in self.talk.heard() {
            told.push(variant(&event));
            self.log.apply(event);
        }
        told
    }
}

fn claude() -> Options {
    Options { command: vec!["/opt/fake/claude".into(), "--acp".into()], ..chatty() }
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
}

fn last_prompt(talk: &Talk) -> Option<u64> {
    talk.sent.iter().rev().find(|value| value["method"] == "session/prompt").and_then(|value| value["id"].as_u64())
}

fn session_result() -> Value {
    let mut session = json!({"sessionId": "s1"});
    for (key, value) in omps_options().as_object().expect("an object") {
        session[key] = value.clone();
    }
    session
}

fn begun(options: Options) -> Talk {
    let mut talk = Talk::new(options);
    talk.engine.tries_again_by(on, None);
    talk
}

/// A Thread that can be let go of, up, with the settings of a session, and no turn yet.
fn up(options: Options) -> Talk {
    let mut talk = begun(options);
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session_result()}));
    talk
}

fn at_work() -> Talk {
    let mut talk = up(claude());
    say(&mut talk, "work");
    talk
}

// ---- the states

fn starting() -> Rig {
    let mut talk = begun(claude());
    talk.ev(Ev::Start);
    Rig::new(talk)
}

fn opening() -> Rig {
    let mut talk = begun(claude());
    up_with(&mut talk, json!({"loadSession": true}));
    Rig::new(talk)
}

fn waiting() -> Rig {
    Rig::new(up(claude()))
}

fn working() -> Rig {
    Rig::new(at_work())
}

fn with_a_message_waiting() -> Rig {
    let mut talk = at_work();
    say(&mut talk, "second");
    Rig::new(talk)
}

fn stopping() -> Rig {
    let mut talk = at_work();
    talk.says(chat::Input::Cancel);
    Rig::new(talk)
}

fn asked_leave() -> Rig {
    let mut talk = at_work();
    talk.update(call("t1", "Run the tests", "execute", "in_progress"));
    talk.hears(permission_request(70, "t1", &ALLOW_OR_NOT));
    Rig::new(talk)
}

fn asked_questions() -> Rig {
    let mut talk = at_work();
    talk.hears(cursor_asks(71, two_questions()));
    Rig::new(talk)
}

fn waiting_to_send_again() -> Rig {
    let mut talk = at_work();
    let id = last_prompt(&talk).expect("a prompt");
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": OVERLOADED}}));
    assert!(talk.engine.waits_to_retry(), "the turn waits to be sent again");
    Rig::new(talk)
}

fn asleep() -> Rig {
    let mut talk = up(claude());
    say(&mut talk, "hi");
    let id = last_prompt(&talk).expect("a prompt");
    talk.update(said("hello"));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1, "it sleeps");
    Rig::new(talk)
}

fn waking() -> Rig {
    let mut it = asleep();
    it.talk.says(chat::Input::Wake);
    assert_eq!(it.talk.wakes.len(), 1, "it wakes");
    it.listen();
    it
}

fn restarting_for_an_account() -> Rig {
    let profiles = Profiles::new();
    let mut talk = Talk::new(Options { command: vec![PROGRAM.into()], ..chatty() });
    talk.engine.tries_again_by(on, None);
    talk.engine.watch_account(profiles.base.clone(), Product::Claude, Some(profiles.dir("alpha")));
    talk.up();
    accounts::use_profile_in(&profiles.base, Product::Claude, "work", NOW).unwrap();
    say(&mut talk, "go");
    assert_eq!(talk.restarts, 1, "the agent is asked to begin again");
    Rig::with(talk, Some(profiles))
}

/// How a state is brought about, and what happens to the Thread in a cell.
type Built = fn() -> Rig;
type Happens = fn(&mut Talk);

/// The session was refused for want of a sign-in and the ways to sign in are asked of the person (`What::SignIn`, in the engine's `asks`).
fn asked_how_to_sign_in() -> Rig {
    let mut talk = Talk::new(chatty());
    talk.engine.tries_again_by(on, None);
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "gemini", "title": "Gemini CLI"},
        "authMethods": [{"id": "oauth", "name": "Log in with Google"}, {"id": "key", "name": "API key"}],
    }}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": "API key is missing"}}));
    assert!(!talk.asks_is_empty(), "the ways to sign in are asked");
    let mut rig = Rig::new(talk);
    rig.answered.extend([1, 2]);
    rig
}

const STATES: &[(&str, Built)] = &[
    ("starting", starting),
    ("opening the session", opening),
    ("waiting for a message", waiting),
    ("a turn at work", working),
    ("a turn at work, a message waits", with_a_message_waiting),
    ("a turn being stopped", stopping),
    ("a command asks leave", asked_leave),
    ("questions ask the person", asked_questions),
    ("a failed turn waits to be sent again", waiting_to_send_again),
    ("asleep", asleep),
    ("waking", waking),
    ("the agent is begun again for another account", restarting_for_an_account),
    ("asked how to sign in", asked_how_to_sign_in),
];

// ---- the events

fn stop(talk: &mut Talk) {
    talk.says(chat::Input::Cancel);
}

fn send(talk: &mut Talk) {
    say(talk, "new words");
}

fn send_now(talk: &mut Talk) {
    talk.says(chat::Input::SendNow { at: 0, text: "second".into() });
}

fn take_back(talk: &mut Talk) {
    talk.says(chat::Input::Unqueue { at: 0, text: "second".into() });
}

fn answer(talk: &mut Talk) {
    talk.says(chat::Input::Answer { ask: 1, choice: Some(0) });
}

fn choose_a_setting(talk: &mut Talk) {
    talk.says(chat::Input::Set { id: "mode".into(), value: "plan".into() });
}

fn sleep(talk: &mut Talk) {
    talk.says(chat::Input::Sleep);
}

fn wake(talk: &mut Talk) {
    talk.says(chat::Input::Wake);
}

fn rewind(talk: &mut Talk) {
    talk.says(chat::Input::Truncate { keep: 0 });
}

fn tell_again(talk: &mut Talk) {
    talk.says(chat::Input::Resend);
}

fn a_helper_reports(talk: &mut Talk) {
    talk.says(chat::Input::SubagentWake(crate::wire::SubagentWake {
        parent_pane: 1,
        child_pane: 5,
        child_name: Some("helper-5".into()),
        state: AgentState::Done,
        message: Some("answer 5".into()),
        ask: None,
        report: Some("[cursio] pane 5 (helper-5) finished in 3s. Its last answer: \"answer 5\"".into()),
        waited: false,
    }));
}

fn the_agent_asks(talk: &mut Talk) {
    talk.update(call("t9", "Run the build", "execute", "in_progress"));
    talk.hears(permission_request(90, "t9", &ALLOW_OR_NOT));
}

fn the_agent_says(talk: &mut Talk) {
    talk.update(said("more words"));
}

fn the_turn_ends(talk: &mut Talk) {
    if let Some(id) = last_prompt(talk) {
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    }
}

fn the_turn_fails(talk: &mut Talk) {
    if let Some(id) = last_prompt(talk) {
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": OVERLOADED}}));
    }
}

fn the_agent_exits(talk: &mut Talk) {
    talk.ev(Ev::Gone(Some(1)));
}

fn the_keys_end(talk: &mut Talk) {
    talk.ev(Ev::InputEnd);
}

fn time_passes(talk: &mut Talk) {
    talk.later(Duration::from_secs(61));
    talk.ev(Ev::Tick);
}

/// The message that a person sends to go on from wherever the Thread is.
fn probe(talk: &mut Talk) {
    say(talk, "probe");
}

const EVENTS: &[(&str, Happens)] = &[
    ("Stop", stop),
    ("Send", send),
    ("Send now", send_now),
    ("Take back", take_back),
    ("Answer", answer),
    ("Choose a setting", choose_a_setting),
    ("Sleep", sleep),
    ("Wake", wake),
    ("Go back to a message", rewind),
    ("Tell it all again", tell_again),
    ("A helper reports", a_helper_reports),
    ("The agent asks", the_agent_asks),
    ("The agent says something", the_agent_says),
    ("The turn ends", the_turn_ends),
    ("The turn fails", the_turn_fails),
    ("The agent exits", the_agent_exits),
    ("The keys end", the_keys_end),
    ("Time passes", time_passes),
];

// ---- what a cell says

/// The name of what an event of the window is: the word of its variant.
fn variant(event: &chat::Event) -> String {
    let text = format!("{event:?}");
    text.split(|ch: char| !ch.is_alphanumeric()).next().unwrap_or_default().to_string()
}

fn methods_since(talk: &Talk, from: usize) -> Vec<String> {
    let mut methods: Vec<String> = talk.sent[from..].iter().map(|value| value["method"].as_str().unwrap_or("(answer)").to_string()).collect();
    methods.dedup();
    methods
}

fn queued_rows(log: &ChatLog) -> usize {
    log.items.iter().filter(|item| matches!(item, Item::User { queued: true, .. })).count()
}

/// What the engine said and did because of the event, in a line.
fn outcome(rig: &mut Rig, sent: usize, (sleeps, wakes, restarts): (usize, usize, usize)) -> String {
    let mut told = rig.listen();
    told.retain(|word| word != "Beat");
    told.dedup();
    let talk = &rig.talk;
    let mut parts = Vec::new();
    let methods = methods_since(talk, sent);
    if !methods.is_empty() {
        parts.push(format!("agent<-[{}]", methods.join(",")));
    }
    if !told.is_empty() {
        parts.push(format!("window<-[{}]", told.join(",")));
    }
    for (what, now, before) in [("sleeps", talk.sleeps, sleeps), ("wakes", talk.wakes.len(), wakes), ("restarts", talk.restarts, restarts)] {
        if now > before {
            parts.push(what.to_string());
        }
    }
    if let Some(code) = talk.exit {
        parts.push(format!("exit {code}"));
    }
    if rig.log.over && queued_rows(&rig.log) > 0 {
        parts.push("[a message stays drawn as waiting]".to_string());
    }
    if parts.is_empty() { "inert".to_string() } else { parts.join(" ") }
}

/// What is drawn that nothing stands behind, in words; nothing when the window would draw what is so.
fn stale(rig: &Rig) -> Vec<String> {
    let (log, talk) = (&rig.log, &rig.talk);
    let mut found = Vec::new();
    if log.over && log.asked().is_some() {
        found.push("a question waits in a Thread whose program is gone");
    }
    if log.over && log.working.is_some() {
        found.push("work is shown in a Thread whose program is gone");
    }
    if log.over && log.retrying.is_some() {
        found.push("a countdown to send again is shown in a Thread whose program is gone");
    }
    if !log.over && log.asked().is_some() && talk.asks_is_empty() {
        found.push("a question is drawn that the engine does not hold");
    }
    // `left: None` is the line of a try that has gone and is waited for, which is no countdown.
    if log.retrying.is_some_and(|retrying| retrying.left.is_some()) && !talk.engine.waits_to_retry() {
        found.push("a countdown to send again is drawn that nothing counts");
    }
    found.into_iter().map(String::from).collect()
}

/// The Thread has ended for the window: the program has left, or `Over` was told. The band and the ways out of an ended Thread are the
/// window's (`chat_states`: Resume, or the card of a session that did not open, for which the program stays), a message is none of them,
/// and a program that has left hears nothing more.
fn ended(rig: &mut Rig) -> bool {
    rig.listen();
    rig.talk.exit.is_some() || rig.log.over
}

// ---- going on from anywhere

fn answer_to(method: &str) -> Value {
    match method {
        "initialize" => json!({"protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {"loadSession": true}, "authMethods": []}),
        "session/new" => json!({"sessionId": "s2"}),
        "session/prompt" => json!({"stopReason": "end_turn"}),
        _ => json!({}),
    }
}

/// The stand-in answers every request that it has not answered, and the program is begun again where it was asked to be.
fn serve(rig: &mut Rig, answered: &mut HashSet<u64>, restarted: &mut usize) {
    for _ in 0..40 {
        if ended(rig) {
            return;
        }
        if rig.talk.restarts > *restarted {
            *restarted += 1;
            let dir = rig.profiles.as_ref().map(|profiles| profiles.dir("work"));
            rig.talk.ev(Ev::Restarted(Ok(dir)));
            continue;
        }
        let pending: Vec<(u64, String)> = rig
            .talk
            .sent
            .iter()
            .filter_map(|value| Some((value["id"].as_u64()?, value["method"].as_str()?.to_string())))
            .filter(|(id, _)| !answered.contains(id))
            .collect();
        if pending.is_empty() {
            return;
        }
        for (id, method) in pending {
            answered.insert(id);
            rig.talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": answer_to(&method)}));
        }
    }
}

/// A Stop is on its way to the agent: of its last two kinds of message, the cancel is the later (a second one ends the program, which the
/// window's button never allows).
fn stop_is_on_its_way(talk: &Talk) -> bool {
    let last = talk.sent.iter().rev().find(|value| matches!(value["method"].as_str(), Some("session/cancel" | "session/prompt")));
    last.is_some_and(|value| value["method"] == "session/cancel")
}

/// What a person does to go on from where the Thread is: Stop, the agent finishes what it owes, a while goes by, and a message is sent.
/// What went wrong with that, if anything.
fn goes_on(rig: &mut Rig, said: &str) -> Vec<String> {
    let mut answered = std::mem::take(&mut rig.answered);
    let mut restarted = 0;
    if ended(rig) {
        return stale(rig);
    }
    if !stop_is_on_its_way(&rig.talk) {
        stop(&mut rig.talk);
    }
    for step in [time_passes, probe, time_passes] {
        serve(rig, &mut answered, &mut restarted);
        if ended(rig) {
            return stale(rig);
        }
        step(&mut rig.talk);
    }
    serve(rig, &mut answered, &mut restarted);
    if ended(rig) {
        return stale(rig);
    }
    let mut found = stale(rig);
    let sent = prompts_sent(&rig.talk);
    let times = |words: &str| sent.iter().filter(|prompt| prompt.as_str() == words).count();
    if times("probe") == 0 {
        found.push(format!("STUCK: the message that was sent after Stop never reached the agent: {sent:?}"));
    }
    for words in ["probe", said] {
        if !words.is_empty() && times(words) > 1 {
            found.push(format!("TWICE: {words:?} went to the agent {} times: {sent:?}", times(words)));
        }
    }
    let log = &rig.log;
    if log.asked().is_some() {
        found.push("a question waits after the Thread has gone on".into());
    }
    if log.working.is_some() {
        found.push("work is shown after the Thread has gone on and its turn ended".into());
    }
    if log.retrying.is_some() {
        found.push("a countdown is shown after the Thread has gone on".into());
    }
    if queued_rows(log) > 0 {
        found.push(format!("{} message(s) are drawn as waiting after the Thread has gone on", queued_rows(log)));
    }
    found
}

#[test]
fn every_state_against_every_event_leaves_a_thread_that_can_go_on_and_says_nothing_twice() {
    let mut problems = Vec::new();
    for (state, build) in STATES {
        for (event, happen) in EVENTS {
            let cell = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut rig = build();
                let (sent, counts) = (rig.talk.sent.len(), (rig.talk.sleeps, rig.talk.wakes.len(), rig.talk.restarts));
                happen(&mut rig.talk);
                let line = outcome(&mut rig, sent, counts);
                let mut found = stale(&rig).into_iter().map(|what| format!("right after: {what}")).collect::<Vec<_>>();
                let said = if *event == "Send" { "new words" } else { "" };
                found.extend(goes_on(&mut rig, said));
                (line, found)
            }));
            match cell {
                Ok((line, found)) => {
                    println!("CELL | {state} | {event} | {line}");
                    problems.extend(found.into_iter().map(|why| format!("{state} / {event}: {why}")));
                }
                Err(_) => problems.push(format!("{state} / {event}: the engine panicked")),
            }
        }
    }
    assert!(problems.is_empty(), "{} findings:\n{}", problems.len(), problems.join("\n"));
}

/// Whether the agent has been told of the report that `a_helper_reports` makes.
fn report_told(talk: &Talk) -> bool {
    talk.sent.iter().any(|value| value["method"] == "session/prompt" && value.to_string().contains("pane 5"))
}

/// What the report of a helper does in each state, once with the person going on as they would (answering what waits for them, a while
/// passing) and once with a Stop: whether the agent is told of it, by itself (`told`), when the first turn ends (`told after a message`: a
/// report that was held for a question that is gone waits for the end of a turn) or never (`NOT TOLD`). `REPORT` lines are the audit's list;
/// only the first way is asserted, for what a Stop gives up is the person's word (`Stop`: what waited for its turn is not wanted after it).
#[test]
fn the_report_of_a_helper_reaches_the_agent_from_every_state_when_the_thread_goes_on() {
    let mut lost = Vec::new();
    for (state, build) in STATES {
        let mut results = Vec::new();
        for stops in [false, true] {
            let mut rig = build();
            a_helper_reports(&mut rig.talk);
            let (mut answered, mut restarted) = (std::mem::take(&mut rig.answered), 0);
            if stops && !ended(&mut rig) && !stop_is_on_its_way(&rig.talk) {
                stop(&mut rig.talk);
            }
            let goes: &[fn(&mut Talk)] = if stops { &[time_passes, time_passes] } else { &[answer, answer, time_passes, time_passes] };
            for step in goes {
                serve(&mut rig, &mut answered, &mut restarted);
                if ended(&mut rig) {
                    break;
                }
                step(&mut rig.talk);
            }
            serve(&mut rig, &mut answered, &mut restarted);
            let mut how = if report_told(&rig.talk) { "told" } else if ended(&mut rig) { "ended" } else { "" };
            if how.is_empty() {
                // A message and the end of its turn: where a report is held, that is when it is let go.
                for step in [probe, time_passes, time_passes] {
                    step(&mut rig.talk);
                    serve(&mut rig, &mut answered, &mut restarted);
                }
                how = if report_told(&rig.talk) { "told after a message" } else if ended(&mut rig) { "ended" } else { "NOT TOLD" };
            }
            results.push(how);
        }
        println!("REPORT | {state} | goes on: {} | after Stop: {}", results[0], results[1]);
        if results[0] == "NOT TOLD" {
            lost.push(*state);
        }
    }
    assert!(lost.is_empty(), "a report of a helper that nothing delivers, from: {lost:?}");
}
