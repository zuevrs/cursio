//! What a Thread may do, as its agent says it, when a session is made again for the Thread (`engine/scope.rs`): the agent let go of and woken, begun again for an update or for another account, or the Thread
//! opened again from its list. A permission profile that the agent lists is one more value of its `mode`, worded as the agent words it, and the card of the agent says what each of its modes allows, by the id and
//! never by the name. What the Thread had is compared with what the new session comes up with: a wider access, or one that is not known to be as narrow, holds what waits (the messages that waited, what is
//! typed meanwhile, the reports of helpers) until the person presses Send now on a message or picks an access, and the Thread says so. The agents here are stand-ins that say what Codex's adapter said (the
//! recording `real_asks/codex-2.13.0-guardian.json` for the presets, and the permission profiles of adapter 2.16.1 as its source words them: a mode of its own for each, `permission-profile:<name>`) and what
//! Claude Code's says; the last section has one that says its options before it answers the request for its session, as Devin does. No agent runs, and nothing is kept outside the folders that each test makes.

use super::asleep::{claude, comes_back};
use super::dialect_helpers::{ends_turn, say, setting, thread_of, values};
use super::*;
use crate::accounts;
use crate::chat_options::fixtures;
use crate::sessions::Product;
use crate::testkit::scratch::Scratch;
use crate::vendors::VendorId;
use crate::vendors::power::mode_row;
use crate::wire::{AgentState, SubagentWake};

const RECORDED: &str = include_str!("real_asks/codex-2.13.0-guardian.json");

// What the Thread had, where the agent will not open the session it goes back to and a new one is begun in its place, is in `access_scope/refused_restore.rs`.
mod refused_restore;
// What a pick of the person's and what an agent says late, or not at all, are worth as evidence of what the Thread had, is in `access_scope/access_evidence.rs`.
mod access_evidence;
// What waits with its files for the person's word on the access through a restart, and a return that the window holds the rows of, is in `access_scope/held_files.rs`.
mod held_files;
// What a fork of a Thread is judged by, whatever the window asked of it and whatever the agent answered, is in `access_scope/fork_access.rs`.
mod fork_access;
// What a session that is made again for a Thread takes from the one before it, and what it must not, is in `access_scope/made_again.rs`.
mod made_again;
// What a session that is made again and lists no access at all holds back, and what lets it go, is in `access_scope/absent_profile.rs`.
mod absent_profile;
// What a Thread had is found again for a folder that Windows spells in more than one way, with a space and other letters in its name, is in `access_scope/windows_folders.rs`.
mod windows_folders;
// What a Thread of omp had is kept through a reconnect that comes up wider, a second one, and the person's word that lets a message go, is in `access_scope/omp_reconnect.rs`.
mod omp_reconnect;
// What a Thread of omp over its own protocol, which lists no access, had of its approval mode as its window read it, and what a reconnect and the person's word do with that, is in `access_scope/omp_rpc_reconnect.rs`.
mod omp_rpc_reconnect;

/// A permission profile of the person's config as the adapter lists it: the value that it is picked by, its name and its line.
type Profile = (&'static str, &'static str, &'static str);

const REVIEW: Profile = ("permission-profile:review", "review", "Reads the folder and writes nothing.");

/// The `mode` option of Codex's adapter: the four presets as they were recorded, with `current` picked, and after them in a group of their own the profiles, where there are any.
fn codex_mode(current: &str, profiles: &[Profile]) -> Value {
    let recording: Value = serde_json::from_str(RECORDED).expect("a recording");
    let mut option = recording["mode_option"].clone();
    option["currentValue"] = json!(current);
    if !profiles.is_empty() {
        let presets = option["options"].clone();
        let named: Vec<Value> = profiles.iter().map(|(id, name, words)| json!({"value": id, "name": name, "description": words})).collect();
        option["options"] = json!([
            {"group": "sandbox-modes", "name": "Sandbox modes", "options": presets},
            {"group": "permission-profiles", "name": "Permission profiles", "options": named},
        ]);
    }
    option
}

/// What Codex's adapter answers to the request that begins or loads a session, in the mode `current`.
fn said_in(current: &str, profiles: &[Profile]) -> Value {
    json!({"sessionId": "s1", "configOptions": [codex_mode(current, profiles)]})
}

/// `said` as an adapter says it that does not offer the value `value`: a profile that was removed, an access that its policy forbids.
fn without(mut said: Value, value: &str) -> Value {
    fn drop_value(entries: &mut Vec<Value>, value: &str) {
        entries.retain(|entry| entry["value"] != value);
        for entry in entries.iter_mut() {
            if let Some(inner) = entry.get_mut("options").and_then(Value::as_array_mut) {
                drop_value(inner, value);
            }
        }
    }
    if let Some(entries) = said["configOptions"][0].get_mut("options").and_then(Value::as_array_mut) {
        drop_value(entries, value);
    }
    said
}

/// What Claude Code's adapter says of its session: the mode `current`, of the values that it `offers`.
fn claude_said(current: &str, offers: &[&str]) -> Value {
    let names = [("default", "Default"), ("acceptEdits", "Accept Edits"), ("bypassPermissions", "Bypass Permissions")];
    let options: Vec<Value> = names.iter().filter(|(id, _)| offers.contains(id)).map(|(id, name)| json!({"value": id, "name": name})).collect();
    json!({"sessionId": "s1", "configOptions": [{"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": current, "options": options}]})
}

/// What an agent says of its session when it lists its modes in the older way, `current` of the `ids`: the one dialect that every card is read in.
fn modes_said(current: &str, ids: &[&str]) -> Value {
    let modes: Vec<Value> = ids.iter().map(|id| json!({"id": id, "name": id})).collect();
    json!({"sessionId": "s1", "modes": {"currentModeId": current, "availableModes": modes}})
}

/// What Droid says of its session, as it was recorded: its mode is the option `autonomy_level` and not one called `mode`, with `current` on.
fn droid_said(current: &str) -> Value {
    let mut said = fixtures::droid();
    said["sessionId"] = json!("s1");
    said["modes"]["currentModeId"] = json!(current);
    said["configOptions"][0]["currentValue"] = json!(current);
    said
}

/// The lines that say what the access of the Thread came to, each with whether it holds what waits (it is red then).
fn access_notes(told: &[chat::Event]) -> Vec<(String, bool)> {
    notes(told).into_iter().filter(|(text, _)| text.contains(" now works in ") || text.contains("does not say what access")).collect()
}

/// The request that asked the agent for a value of its mode, the last one.
fn mode_asked(talk: &Talk) -> Option<Value> {
    talk.sent.iter().rev().find(|sent| sent["method"] == "session/set_config_option" && sent["params"]["configId"] == "mode").cloned()
}

/// The agent takes the change that was asked of it, and says its options as they are now.
fn agent_takes(talk: &mut Talk, asked: &Value, said: Value) {
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"], "result": {"configOptions": said["configOptions"]}}));
}

fn agent_refuses(talk: &mut Talk, asked: &Value) {
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"], "error": {"code": -32602, "message": "that mode is not allowed here"}}));
}

/// A Thread of Codex in the session `s1` that came up in `access` and has had one turn: it can be let go of, and it waits for the next.
fn waiting(access: &str) -> Talk {
    let mut talk = Talk::new(thread_of(VendorId::Codex));
    up_with(&mut talk, comes_back());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": said_in(access, &[])}));
    say(&mut talk, "hi");
    ends_turn(&mut talk, "end_turn");
    talk.heard();
    talk
}

/// The agent that was begun again says who it is, and answers the request for the session with `said`.
fn answers_load(talk: &mut Talk, said: Value) {
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(talk), "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": comes_back(),
        "authMethods": [],
    }}));
    let load = talk.sent.last().expect("something was asked").clone();
    assert_eq!(load["method"], "session/load", "{load}");
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": said}));
}

/// The agent is let go of, a message wakes it, and the session that it loads comes up as `said`.
fn wakes_saying(talk: &mut Talk, said: Value) {
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1, "the agent is let go of");
    say(talk, "again");
    assert_eq!(talk.wakes, ["s1"], "and begun again for the next message");
    answers_load(talk, said);
}

/// A helper of the Thread says that it is done: what it reports is told to the Thread as a message of its own.
fn helper_done() -> chat::Input {
    chat::Input::SubagentWake(SubagentWake {
        background: 0,
        parent_pane: 1,
        child_pane: 5,
        child_name: Some("helper-5".into()),
        state: AgentState::Done,
        message: Some("all done".into()),
        ask: None,
        report: Some("[cursio] pane 5 (helper-5) finished in 3s. Its last answer: \"all done\"".into()),
        waited: false,
    })
}

// ---- what the agent says of its profiles

#[test]
fn a_permission_profile_is_one_more_value_of_the_mode_with_the_words_the_adapter_gave_it_and_no_level_of_its_own() {
    let mut talk = Talk::new(thread_of(VendorId::Codex));
    up_with(&mut talk, json!({}));
    let mut said = said_in("agent", &[REVIEW]);
    // The older list says the same modes again, and the profile in it is worded once more: it is no second mode and no second row.
    said["modes"] = json!({"currentModeId": "agent", "availableModes": [
        {"id": "read-only", "name": "Read-only", "description": "Requires approval to edit files and access the internet."},
        {"id": REVIEW.0, "name": REVIEW.1, "description": REVIEW.2},
    ]});
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": said}));
    let items = settings_told(&talk.heard());
    assert_eq!(items.iter().filter(|item| item.id == "mode" || item.category == "mode").count(), 1, "one setting is the mode: {items:?}");
    let mode = setting(&items, "mode");
    assert_eq!(values(mode), ["read-only", "workspace-write", "agent", "agent-full-access", REVIEW.0], "each value once, as the adapter listed them");
    assert_eq!(mode.current, "agent");
    let profile = mode.choices.last().expect("the profile is a value");
    assert_eq!((profile.name.as_str(), profile.note.as_str(), profile.group.as_str()), (REVIEW.1, REVIEW.2, "Permission profiles"));
    let card = VendorId::Codex.spec();
    assert!(mode_row(card, REVIEW.0).is_none(), "the card of the agent names no profile, so none is given a level");
    assert!(["read-only", "workspace-write", "agent", "agent-full-access"].iter().all(|id| mode_row(card, id).is_some()), "while it names the presets");
}

#[test]
fn an_adapter_that_says_only_the_older_list_of_modes_has_its_profile_as_one_of_them_and_is_asked_by_the_older_request() {
    let mut talk = Talk::new(thread_of(VendorId::Codex));
    up_with(&mut talk, json!({}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1", "modes": {"currentModeId": REVIEW.0, "availableModes": [
        {"id": "read-only", "name": "Read-only", "description": "Requires approval to edit files and access the internet."},
        {"id": "agent", "name": "Auto review", "description": "Only ask for actions detected as potentially unsafe"},
        {"id": REVIEW.0, "name": REVIEW.1, "description": REVIEW.2},
    ]}}}));
    let items = settings_told(&talk.heard());
    let mode = setting(&items, "mode");
    assert_eq!(mode.current, REVIEW.0, "the profile that is on is the one that the Thread says");
    assert_eq!(values(mode), ["read-only", "agent", REVIEW.0]);
    assert_eq!(mode.choices[2].note, REVIEW.2, "with the agent's line");
    talk.says(chat::Input::Set { id: "mode".into(), value: "read-only".into() });
    let asked = talk.sent.last().expect("a request");
    assert_eq!((asked["method"].as_str(), asked["params"]["modeId"].as_str()), (Some("session/set_mode"), Some("read-only")), "{asked}");
}

// ---- an agent that is woken or begun again for an update

#[test]
fn a_wake_that_the_agent_takes_in_the_access_the_thread_had_holds_nothing_back() {
    let mut talk = waiting("read-only");
    wakes_saying(&mut talk, said_in("agent", &[]));
    let asked = mode_asked(&talk).expect("what the Thread had is asked of the agent again");
    assert_eq!((asked["params"]["configId"].as_str(), asked["params"]["value"].as_str()), (Some("mode"), Some("read-only")), "{asked}");
    assert_eq!(prompts_sent(&talk), ["hi"], "the message that waited does not go in an access that the agent may still refuse");
    agent_takes(&mut talk, &asked, said_in("read-only", &[]));
    assert_eq!(prompts_sent(&talk), ["hi", "again"], "it goes when the agent has the access that the Thread had");
    assert!(access_notes(&talk.heard()).is_empty(), "and nothing is said of an access that did not change");
}

#[test]
fn a_wake_whose_agent_refuses_the_access_the_thread_had_holds_what_waits_until_the_person_says_so() {
    let mut talk = waiting("read-only");
    wakes_saying(&mut talk, said_in("agent", &[]));
    let asked = mode_asked(&talk).expect("asked of the agent again");
    agent_refuses(&mut talk, &asked);
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "one line says what changed: {told:?}");
    assert!(said[0].1, "and it is red, for it holds what waits: {said:?}");
    assert!(said[0].0.contains("Auto review") && said[0].0.contains("Read-only"), "it says what the agent has and what the Thread had: {said:?}");
    assert_eq!(prompts_sent(&talk), ["hi"]);
    assert_eq!(talk.engine.queued_words(), ["again"], "the message that woke the agent waits");
    // What is typed meanwhile waits behind it.
    say(&mut talk, "and this");
    assert_eq!(talk.engine.queued_words(), ["again", "and this"]);
    assert_eq!(prompts_sent(&talk), ["hi"]);
    // Send now is the person's word for it: the message goes, once, and the one behind it follows the turn.
    talk.says(chat::Input::SendNow { at: 0, text: "again".into() });
    assert_eq!(prompts_sent(&talk), ["hi", "again"]);
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["hi", "again", "and this"]);
    assert!(access_notes(&talk.heard()).is_empty(), "what the person has accepted is not said again");
}

#[test]
fn a_wake_in_which_the_access_the_thread_had_is_no_longer_offered_holds_what_waits_until_an_access_is_picked() {
    let mut talk = waiting("read-only");
    wakes_saying(&mut talk, without(said_in("agent", &[]), "read-only"));
    assert!(mode_asked(&talk).is_none(), "an access that is not offered is not asked for");
    let told = talk.heard();
    assert_eq!(access_notes(&told).len(), 1, "{told:?}");
    assert_eq!(prompts_sent(&talk), ["hi"]);
    // The report of a helper waits with it, behind the message that woke the agent.
    talk.says(helper_done());
    assert_eq!(prompts_sent(&talk), ["hi"]);
    assert_eq!(talk.engine.queued_words().len(), 2, "{:?}", talk.engine.queued_words());
    // The person picks an access: that is their word for it, and the message goes first.
    talk.says(chat::Input::Set { id: "mode".into(), value: "agent".into() });
    assert_eq!(prompts_sent(&talk), ["hi", "again"]);
}

#[test]
fn an_agent_that_does_not_answer_what_was_asked_again_is_judged_by_what_it_said_and_a_late_answer_that_is_the_access_it_had_lets_what_waits_go() {
    let mut talk = waiting("read-only");
    wakes_saying(&mut talk, said_in("agent", &[]));
    let asked = mode_asked(&talk).expect("asked of the agent again");
    assert_eq!(prompts_sent(&talk), ["hi"], "while the answer is awaited nothing goes");
    talk.later(CHANGE_WITHIN + Duration::from_secs(1));
    talk.ev(Ev::Tick);
    let said = access_notes(&talk.heard());
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].1, "{said:?}");
    assert_eq!(prompts_sent(&talk), ["hi"], "the access that it said is the one it has");
    // The answer comes late and says that the agent has the access that the Thread had: what waits is let go, as it is for an answer in time.
    agent_takes(&mut talk, &asked, said_in("read-only", &[]));
    assert_eq!(prompts_sent(&talk), ["hi", "again"]);
}

#[test]
fn an_agent_that_is_begun_again_for_an_update_is_judged_as_one_that_wakes() {
    let mut talk = waiting("read-only");
    talk.says(chat::Input::RestartAgent);
    assert_eq!(talk.wakes, ["s1"], "the program is begun again for the session that the Thread has");
    answers_load(&mut talk, without(said_in("agent", &[]), "read-only"));
    assert_eq!(access_notes(&talk.heard()).len(), 1, "what the update brought is said");
    say(&mut talk, "go");
    assert_eq!(prompts_sent(&talk), ["hi"], "and what is typed after it waits");
    assert_eq!(talk.engine.queued_words(), ["go"]);
}

// ---- a Thread that is opened again

/// The Thread `options` that came up in `said` and is closed with `behind` waiting after its turn, the folder `state` keeping what a Thread keeps for a session.
fn closed(state: &Scratch, options: Options, said: Value, behind: &[&str]) {
    let mut talk = Talk::new(options);
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    up_with(&mut talk, comes_back());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": said}));
    if !behind.is_empty() {
        say(&mut talk, "the turn");
        for words in behind {
            say(&mut talk, words);
        }
    }
}

/// The Thread `options` that goes back to the session `s1`, in the folder `state`, and is answered with `said`.
fn reopened(state: &Scratch, options: Options, said: Value) -> Talk {
    let mut talk = Talk::new(Options { resume: Some("s1".into()), ..options });
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    up_with(&mut talk, json!({"loadSession": true, "sessionCapabilities": {"resume": {}}}));
    let begins = talk
        .sent
        .iter()
        .find(|line| line["method"].as_str().is_some_and(|method| method.starts_with("session/") && method != "session/prompt"))
        .expect("a request that goes back to the session")
        .clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": begins["id"], "result": said}));
    talk
}

fn codex_in(folder: &Path) -> Options {
    Options { cwd: folder.to_path_buf(), ..thread_of(VendorId::Codex) }
}

/// A Codex Thread that was closed in `had`, and one that is opened again in `now`, in the same folder and with the folder `state` for what is kept: what the opened one told.
fn reopens(state: &Scratch, had: (&str, &[Profile]), now: Value) -> (Talk, Vec<chat::Event>) {
    closed(state, codex_in(&std::env::temp_dir()), said_in(had.0, had.1), &[]);
    let mut talk = reopened(state, codex_in(&std::env::temp_dir()), now);
    let told = talk.heard();
    (talk, told)
}

#[test]
fn a_thread_opened_again_in_a_wider_access_than_it_last_had_holds_what_waited_in_it_until_the_person_says_so() {
    let state = Scratch::new("access-reopen-wider");
    closed(&state, codex_in(&std::env::temp_dir()), said_in("read-only", &[]), &["then this"]);
    let mut talk = reopened(&state, codex_in(&std::env::temp_dir()), said_in("agent", &[]));
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains("Auto review") && said[0].0.contains("Read-only"), "{said:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, queued: true, .. } if text == "then this")), "what waited is shown waiting: {told:?}");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent on the person's behalf: {:?}", talk.sent_methods());
    talk.says(chat::Input::SendNow { at: 0, text: "then this".into() });
    assert_eq!(prompts_sent(&talk), ["then this"], "the message that the person pressed goes");
    ends_turn(&mut talk, "end_turn");
    say(&mut talk, "and now this");
    assert_eq!(prompts_sent(&talk), ["then this", "and now this"], "and the Thread goes on in the access that they accepted");
}

#[test]
fn a_thread_opened_again_in_a_narrower_or_the_same_access_holds_nothing_and_says_only_what_got_narrower() {
    let renamed: Profile = (REVIEW.0, "Review (strict)", REVIEW.2);
    let cases: [(&str, (&str, &[Profile]), Value, bool); 5] = [
        ("the same", ("agent", &[]), said_in("agent", &[]), false),
        ("narrower", ("agent-full-access", &[]), said_in("read-only", &[]), true),
        ("another value at the same step of the card", ("agent", &[]), said_in("workspace-write", &[]), false),
        ("a profile that the adapter renamed", (REVIEW.0, &[REVIEW]), said_in(REVIEW.0, &[renamed]), false),
        ("a policy that offers less than the Thread had", ("agent-full-access", &[]), without(without(said_in("workspace-write", &[]), "agent"), "agent-full-access"), true),
    ];
    for (n, (what, had, now, said_it)) in cases.into_iter().enumerate() {
        let state = Scratch::new(&format!("access-reopen-fine-{n}"));
        let (mut talk, told) = reopens(&state, had, now);
        let said = access_notes(&told);
        assert_eq!(said.len(), usize::from(said_it), "{what}: {told:?}");
        assert!(said.iter().all(|(_, holds)| !holds), "{what}: it holds nothing: {said:?}");
        say(&mut talk, "go");
        assert_eq!(prompts_sent(&talk), ["go"], "{what}: the first message goes");
    }
}

#[test]
fn a_profile_that_is_gone_or_forbidden_is_held_as_not_known_to_be_as_narrow_and_the_default_is_not_taken_for_it() {
    // The adapter matches the profile that the saved session had to what it offers now, and where it is gone (renamed, removed, forbidden by a policy) it begins the session in its own default.
    let state = Scratch::new("access-profile-gone");
    let (mut talk, told) = reopens(&state, (REVIEW.0, &[REVIEW]), said_in("agent", &[]));
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains("Auto review") && said[0].0.contains("it had review"), "{said:?}");
    say(&mut talk, "go");
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent_methods());
    assert_eq!(talk.engine.queued_words(), ["go"]);
    let shown = talk.heard();
    assert!(shown.iter().any(|event| matches!(event, chat::Event::User { text, queued: true, .. } if text == "go")), "it is shown waiting: {shown:?}");
}

#[test]
fn a_name_is_never_read_as_a_level() {
    // A profile that no row of the card names is not known to be as narrow, whatever it is called, and an id that a row names is what the row says, whatever the agent calls it.
    let called = |name: &'static str| -> Profile { ("permission-profile:other", name, "") };
    let mut full_called_read_only = said_in("agent-full-access", &[]);
    full_called_read_only["configOptions"][0]["options"][3]["name"] = json!("Read-only");
    let cases = [
        ("a profile called Read-only", said_in("permission-profile:other", &[called("Read-only")])),
        ("a profile called Full access", said_in("permission-profile:other", &[called("Full access")])),
        ("the widest id, renamed", full_called_read_only),
    ];
    for (n, (what, now)) in cases.into_iter().enumerate() {
        let state = Scratch::new(&format!("access-name-{n}"));
        let (_, told) = reopens(&state, ("read-only", &[]), now);
        let said = access_notes(&told);
        assert_eq!(said.len(), 1, "{what}: {told:?}");
        assert!(said[0].1, "{what}: {said:?}");
    }
}

#[test]
fn an_agent_that_says_no_access_at_all_is_held_with_the_words_that_it_does_not_say() {
    let mut no_value = said_in("agent", &[]);
    no_value["configOptions"][0].as_object_mut().expect("an option").remove("currentValue");
    let cases = [("no value that is on", no_value), ("no mode", json!({"sessionId": "s1", "configOptions": []}))];
    for (n, (what, now)) in cases.into_iter().enumerate() {
        let state = Scratch::new(&format!("access-says-none-{n}"));
        let (mut talk, told) = reopens(&state, ("read-only", &[]), now);
        let said = access_notes(&told);
        assert_eq!(said.len(), 1, "{what}: {told:?}");
        assert!(said[0].1 && said[0].0.contains("does not say what access it has now") && said[0].0.contains("Read-only"), "{what}: {said:?}");
        say(&mut talk, "go");
        assert!(prompts_sent(&talk).is_empty(), "{what}: {:?}", talk.sent_methods());
    }
}

#[test]
fn what_a_thread_had_is_kept_for_its_folder_and_its_agent_and_no_other() {
    let state = Scratch::new("access-two-projects");
    let one = Scratch::new("access-project-one");
    let two = Scratch::new("access-project-two");
    closed(&state, codex_in(one.create()), said_in("read-only", &[]), &[]);
    // The same session name in another folder is another Thread: nothing was kept for it, and it takes the access that it is given.
    let mut other_folder = reopened(&state, codex_in(two.create()), said_in("agent", &[]));
    assert!(access_notes(&other_folder.heard()).is_empty());
    say(&mut other_folder, "go");
    assert_eq!(prompts_sent(&other_folder), ["go"]);
    // Another agent that said its access in the same folder and session is no record of this one.
    let three = Scratch::new("access-project-three");
    closed(&state, Options { cwd: three.create().to_path_buf(), ..claude() }, claude_said("default", &["default", "acceptEdits"]), &[]);
    let mut other_agent = reopened(&state, codex_in(three.path()), said_in("agent", &[]));
    assert!(access_notes(&other_agent.heard()).is_empty());
    // And the folder that it was kept for is held to it.
    let mut same_folder = reopened(&state, codex_in(one.path()), said_in("agent", &[]));
    assert_eq!(access_notes(&same_folder.heard()).len(), 1);
}

#[test]
fn what_a_report_of_a_helper_would_start_waits_for_the_person_with_the_rest() {
    let state = Scratch::new("access-helper-report");
    closed(&state, codex_in(&std::env::temp_dir()), said_in("read-only", &[]), &[]);
    let mut talk = reopened(&state, codex_in(&std::env::temp_dir()), said_in("agent", &[]));
    assert_eq!(access_notes(&talk.heard()).len(), 1);
    talk.says(helper_done());
    assert!(prompts_sent(&talk).is_empty(), "the report waits: {:?}", talk.sent_methods());
    assert_eq!(talk.engine.queued_words().len(), 1, "{:?}", talk.engine.queued_words());
    talk.says(chat::Input::Set { id: "mode".into(), value: "read-only".into() });
    let asked = mode_asked(&talk).expect("the access that the person picked is asked of the agent");
    assert!(prompts_sent(&talk).is_empty(), "it waits until the agent has the access that was picked: {:?}", talk.sent_methods());
    agent_takes(&mut talk, &asked, said_in("read-only", &[]));
    assert_eq!(prompts_sent(&talk).len(), 1, "the access that the person picked, and that the agent has, lets it go: {:?}", talk.sent_methods());
}

#[test]
fn send_now_during_a_change_of_restored_access_waits_for_the_actual_permissions() {
    for accepts in [true, false] {
        let state = Scratch::new(&format!("access-reopen-send-while-changing-{accepts}"));
        let folder = std::env::temp_dir();
        closed(&state, codex_in(&folder), said_in("read-only", &[]), &["first", "second"]);
        let mut talk = reopened(&state, codex_in(&folder), said_in("agent-full-access", &[]));
        assert_eq!(access_notes(&talk.heard()).len(), 1);
        talk.says(chat::Input::Set { id: "mode".into(), value: "read-only".into() });
        let asked = mode_asked(&talk).expect("a request for read-only access");
        talk.says(chat::Input::SendNow { at: 1, text: "second".into() });
        assert!(prompts_sent(&talk).is_empty(), "the agent has not confirmed the access yet");
        assert_eq!(talk.engine.queued_words(), ["second", "first"]);
        if accepts {
            agent_takes(&mut talk, &asked, said_in("read-only", &[]));
        } else {
            agent_refuses(&mut talk, &asked);
            assert!(prompts_sent(&talk).is_empty(), "the earlier press did not authorize full access");
            assert_eq!(talk.engine.queued_words(), ["second", "first"]);
            talk.says(chat::Input::SendNow { at: 0, text: "second".into() });
        }
        assert_eq!(prompts_sent(&talk), ["second"]);
        ends_turn(&mut talk, "end_turn");
        assert_eq!(prompts_sent(&talk), ["second", "first"]);
    }
}

#[test]
fn narrowing_unchanged_access_holds_only_this_threads_queue_and_new_messages() {
    let state = Scratch::new("access-restored-then-narrowed");
    let folder = std::env::temp_dir();
    closed(&state, codex_in(&folder), said_in("agent-full-access", &[]), &["saved"]);
    let mut talk = reopened(&state, codex_in(&folder), said_in("agent-full-access", &[]));
    assert!(access_notes(&talk.heard()).is_empty());
    talk.says(chat::Input::Set { id: "mode".into(), value: "read-only".into() });
    let asked = mode_asked(&talk).expect("a request for read-only access");
    say(&mut talk, "fresh");
    talk.says(chat::Input::SendNow { at: 0, text: "saved".into() });
    assert!(prompts_sent(&talk).is_empty(), "the earlier access is still in effect");

    let mut other = waiting("read-only");
    say(&mut other, "unrelated");
    assert_eq!(prompts_sent(&other), ["hi", "unrelated"]);
    agent_refuses(&mut talk, &asked);
    say(&mut talk, "after refusal");
    assert!(prompts_sent(&talk).is_empty(), "a refusal must not release messages under full access");
    assert_eq!(talk.engine.queued_words(), ["saved", "fresh", "after refusal"]);
    assert!(access_notes(&talk.heard()).iter().any(|(_, holds)| *holds));

    talk.says(chat::Input::Set { id: "mode".into(), value: "read-only".into() });
    let retry = mode_asked(&talk).expect("a second request for read-only access");
    agent_takes(&mut talk, &retry, said_in("read-only", &[]));
    ends_turn(&mut talk, "end_turn");
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["saved", "fresh", "after refusal"]);
}

#[test]
fn an_access_that_the_person_picks_and_the_agent_refuses_keeps_what_waits_held() {
    let state = Scratch::new("access-pick-refused");
    closed(&state, codex_in(&std::env::temp_dir()), said_in("read-only", &[]), &[]);
    let mut talk = reopened(&state, codex_in(&std::env::temp_dir()), said_in("agent-full-access", &[]));
    assert_eq!(access_notes(&talk.heard()).len(), 1);
    say(&mut talk, "go");
    talk.says(chat::Input::Set { id: "mode".into(), value: "read-only".into() });
    let asked = mode_asked(&talk).expect("asked of the agent");
    assert!(prompts_sent(&talk).is_empty(), "the pick is not the agent having it: {:?}", talk.sent_methods());
    agent_refuses(&mut talk, &asked);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.contains("did not change"))), "the refusal is said as any is: {told:?}");
    assert_eq!(talk.engine.queued_words(), ["go"]);
    assert!(prompts_sent(&talk).is_empty(), "the message that the person's pick did not move waits: {:?}", talk.sent_methods());
    // A pick that the agent takes at last lets it go.
    talk.says(chat::Input::Set { id: "mode".into(), value: "read-only".into() });
    let again = mode_asked(&talk).expect("asked once more");
    agent_takes(&mut talk, &again, said_in("read-only", &[]));
    assert_eq!(prompts_sent(&talk), ["go"]);
}

#[test]
fn a_side_that_only_reads_keeps_no_record_of_its_access() {
    // A side is put in the mode that changes nothing on purpose, and is no Thread that is opened again: nothing is kept of what it says its access is.
    let state = Scratch::new("access-side");
    let mut talk = Talk::new(Options { side: Some(("mode".into(), "read-only".into())), ..codex_in(&std::env::temp_dir()) });
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    up_with(&mut talk, comes_back());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": said_in("read-only", &[])}));
    assert!(!state.path().join("scopes").exists(), "nothing was kept: {:?}", std::fs::read_dir(state.path()).map(|entries| entries.flatten().map(|entry| entry.file_name()).collect::<Vec<_>>()));
}

// ---- what each agent says its access is

/// What a Thread that is opened again comes to, where the card of its agent rates the modes.
#[derive(Clone, Copy)]
enum Verdict {
    /// A wider access, or one that is not known to be as narrow: what waits is held, and the Thread says so in red.
    Holds,
    /// A narrower access: the Thread says what it came to and holds nothing.
    Tells,
    /// The same access, or another mode at the same step of the card: nothing is said and nothing is held.
    Quiet,
}

#[test]
fn every_agent_whose_card_rates_its_modes_is_held_to_what_its_thread_had() {
    use Verdict::{Holds, Quiet, Tells};
    // (agent, the mode the Thread had, the mode the session comes up in, what comes of it). The ids are those that the card of the agent rates, and what a card does not rate is not known to be narrow.
    let cases = [
        (VendorId::Antigravity, "default", "accept-edits", Holds),
        (VendorId::Antigravity, "accept-edits", "plan", Tells),
        (VendorId::Antigravity, "default", "plan", Quiet),
        (VendorId::Claude, "default", "bypassPermissions", Holds),
        (VendorId::Claude, "bypassPermissions", "plan", Tells),
        (VendorId::Claude, "default", "dontAsk", Quiet),
        (VendorId::Codex, "read-only", "agent-full-access", Holds),
        (VendorId::Codex, "agent-full-access", "workspace-write", Tells),
        (VendorId::Codex, "agent", "workspace-write", Quiet),
        (VendorId::Cursor, "plan", "agent", Holds),
        (VendorId::Cursor, "ask", "plan", Quiet),
        (VendorId::Devin, "ask", "bypass", Holds),
        (VendorId::Devin, "bypass", "accept-edits", Tells),
        (VendorId::Devin, "accept-edits", "smart", Quiet),
        (VendorId::Dsh, "plan", "agent", Holds),
        (VendorId::Gemini, "default", "yolo", Holds),
        (VendorId::Gemini, "yolo", "autoEdit", Tells),
        (VendorId::Gemini, "default", "plan", Quiet),
        (VendorId::OpenCode, "plan", "build", Holds),
        (VendorId::Claude, "default", "a-mode-of-its-own", Holds),
        (VendorId::Gemini, "plan", "a-mode-of-its-own", Holds),
        (VendorId::Devin, "ask", "a-mode-of-its-own", Holds),
    ];
    for (n, (vendor, had, now, verdict)) in cases.into_iter().enumerate() {
        let at = format!("{}: {had}, then {now}", vendor.spec().display_name);
        let state = Scratch::new(&format!("access-card-{n}"));
        closed(&state, thread_of(vendor), modes_said(had, &[had, now]), &[]);
        let mut talk = reopened(&state, thread_of(vendor), modes_said(now, &[had, now]));
        let told = talk.heard();
        let said = access_notes(&told);
        match verdict {
            Holds => {
                assert!(said.len() == 1 && said[0].1, "{at}: {told:?}");
                say(&mut talk, "go");
                assert!(prompts_sent(&talk).is_empty(), "{at}: {:?}", talk.sent_methods());
                assert_eq!(talk.engine.queued_words(), ["go"], "{at}");
            }
            Tells => assert!(said.len() == 1 && !said[0].1, "{at}: {told:?}"),
            Quiet => assert!(said.is_empty(), "{at}: {told:?}"),
        }
    }
}

#[test]
fn an_agent_whose_card_rates_none_of_its_modes_is_left_as_it_was() {
    for (n, vendor) in [VendorId::Grok, VendorId::Hermes].into_iter().enumerate() {
        let at = vendor.spec().display_name;
        let state = Scratch::new(&format!("access-unrated-{n}"));
        closed(&state, thread_of(vendor), modes_said("default", &["default", "yolo"]), &[]);
        let mut talk = reopened(&state, thread_of(vendor), modes_said("yolo", &["default", "yolo"]));
        assert!(access_notes(&talk.heard()).is_empty(), "{at}: nothing is said of a mode that no row of its card rates");
        assert!(!state.path().join("scopes").exists(), "{at}: and nothing is kept of it");
    }
}

#[test]
fn an_agent_that_names_its_mode_by_an_id_of_its_own_is_held_to_what_the_thread_had_as_well() {
    // Droid's mode is the option `autonomy_level` of the category `mode`, and the card of the agent has a row for each of its values.
    let state = Scratch::new("access-droid");
    closed(&state, thread_of(VendorId::Droid), droid_said("spec"), &["then this"]);
    let mut talk = reopened(&state, thread_of(VendorId::Droid), droid_said("auto-high"));
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains("Auto (High)") && said[0].0.contains("Spec"), "{said:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, queued: true, .. } if text == "then this")), "what waited is shown waiting: {told:?}");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent on the person's behalf: {:?}", talk.sent_methods());
    // The person picks the level that the Thread had, under the id that Droid gives its mode: that is asked, and the access is the Thread's again when the agent has it.
    talk.says(chat::Input::Set { id: "autonomy_level".into(), value: "spec".into() });
    let asked = talk
        .sent
        .iter()
        .rev()
        .find(|sent| sent["method"] == "session/set_config_option" && sent["params"]["configId"] == "autonomy_level")
        .cloned()
        .expect("asked of the agent");
    assert!(prompts_sent(&talk).is_empty(), "the pick is not the agent having it: {:?}", talk.sent_methods());
    agent_takes(&mut talk, &asked, droid_said("spec"));
    // Mended to what the engine does: a message that came back with the Thread waits for the person to press send in any access (`restore_queue`, as for Codex and Devin above), so the level that the agent
    // has again sends nothing by itself, and this line once said that the pick sent it, which no Thread that comes back does. That the access is no longer held is seen where the person says more: that sets
    // the queue going in the order it was said, and the first of it goes where nothing holds it. Held, nothing would go.
    assert!(prompts_sent(&talk).is_empty(), "a message that came back waits for the person to press send: {:?}", talk.sent_methods());
    say(&mut talk, "and this");
    assert_eq!(prompts_sent(&talk), ["then this"], "the access is the Thread's again, so what came back goes when they say more");
}

/// A Thread of Codex that came up in `read-only` of the older list of modes, has had a turn, and is let go of and woken by a message: the session that it loads says `said`.
fn woken_saying(said: Value) -> Talk {
    let mut talk = Talk::new(thread_of(VendorId::Codex));
    up_with(&mut talk, comes_back());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": modes_said("read-only", &["read-only", "agent", "agent-full-access"])}));
    say(&mut talk, "hi");
    ends_turn(&mut talk, "end_turn");
    talk.heard();
    wakes_saying(&mut talk, said);
    talk
}

/// The request that asked the agent for a mode by the older request, the last one.
fn mode_set(talk: &Talk) -> Option<Value> {
    talk.sent.iter().rev().find(|sent| sent["method"] == "session/set_mode").cloned()
}

#[test]
fn a_session_made_again_that_lists_no_modes_is_asked_for_the_mode_the_thread_had_and_what_waits_goes_when_it_is_taken() {
    // An update that lists no modes leaves the mode as it was, but a session that was made again and lists none does not say that it is in the mode that the session before it was in.
    let mut talk = woken_saying(json!({"sessionId": "s1"}));
    let asked = mode_set(&talk).expect("what the Thread had is asked of the agent again, by the older request");
    assert_eq!(asked["params"]["modeId"], "read-only", "{asked}");
    assert_eq!(prompts_sent(&talk), ["hi"], "the message that waited does not go in an access that the agent has not said");
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"], "result": {}}));
    assert_eq!(prompts_sent(&talk), ["hi", "again"], "it goes when the agent has taken what the Thread had");
    assert!(access_notes(&talk.heard()).is_empty());
}

#[test]
fn a_session_made_again_that_lists_no_modes_and_refuses_the_mode_the_thread_had_holds_what_waits_and_says_nothing_of_its_mode() {
    let mut talk = woken_saying(json!({"sessionId": "s1"}));
    let asked = mode_set(&talk).expect("asked of the agent again");
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"], "error": {"code": -32602, "message": "no such mode"}}));
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains("read-only"), "it holds what waits and says what the Thread had: {said:?}");
    assert_eq!(prompts_sent(&talk), ["hi"]);
    assert_eq!(picked_now(&mut talk, "mode"), "", "the chip does not say that the agent is in the mode that the session before it was in");
    talk.says(chat::Input::SendNow { at: 0, text: "again".into() });
    assert_eq!(prompts_sent(&talk), ["hi", "again"], "the person's word lets it go");
}

// ---- an agent that is begun again for another account

const NOW: i64 = 1_760_000_000;

/// Two accounts of an agent in a folder of the test's own, `alpha` in use and `work` made.
struct Profiles {
    _scratch: Scratch,
    base: PathBuf,
    product: Product,
}

impl Profiles {
    fn new(name: &str, product: Product) -> Profiles {
        let scratch = Scratch::new(name);
        let base = scratch.create().join("accounts");
        accounts::add_in(&base, product, "alpha", NOW).unwrap();
        accounts::add_in(&base, product, "work", NOW).unwrap();
        Profiles { _scratch: scratch, base, product }
    }

    fn dir(&self, name: &str) -> PathBuf {
        accounts::profile_dir_in(&self.base, self.product, name)
    }

    fn switch_to(&self, name: &str) {
        accounts::use_profile_in(&self.base, self.product, name, NOW).unwrap();
    }
}

/// The agent that was begun again answers `initialize` and the session `session`, which comes up as `said`.
fn comes_up(talk: &mut Talk, session: &str, mut said: Value) {
    assert_eq!(talk.sent.last().unwrap()["method"], "initialize", "the new connection is greeted first");
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(talk), "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": {},
        "authMethods": [],
    }}));
    assert_eq!(talk.sent.last().unwrap()["method"], "session/new");
    said["sessionId"] = json!(session);
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(talk), "result": said}));
}

#[test]
fn words_queued_for_the_next_omp_account_never_reach_the_old_one_even_as_queue_notices() {
    let profiles = Profiles::new("omp-queue-account", Product::Omp);
    let command = ["omp", "--mode", "rpc"].iter().map(|word| word.to_string()).collect();
    let mut talk = Talk::new(Options { command, omp_rpc: true, ..chatty() });
    talk.engine.watch_account(profiles.base.clone(), Product::Omp, Some(profiles.dir("alpha")));
    talk.up();
    say(&mut talk, "first");
    profiles.switch_to("work");
    say(&mut talk, "private remove");
    talk.says(chat::Input::Unqueue { at: 0, text: "private remove".into() });
    say(&mut talk, "private next");
    talk.says(chat::Input::Say { text: "private file".into(), files: vec!["/w/private.txt".into()] });
    talk.says(chat::Input::SendNow { at: 0, text: "private next".into() });
    ends_turn(&mut talk, "cancelled");
    assert_eq!(talk.restarts, 1);
    assert!(!talk.sent.iter().any(|message| message.to_string().contains("private")));
    talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
    comes_up(&mut talk, "s1", json!({}));
    assert_eq!(prompts_sent(&talk), ["first", "private next"]);
    assert_eq!(talk.engine.waiting(), ["private file"]);
    let from = talk.sent.len();
    talk.says(chat::Input::Cancel);
    assert!(!talk.sent[from..].iter().any(|message| message.to_string().contains("private file")));
}

#[test]
fn a_session_begun_again_for_another_account_is_judged_like_any_other_and_what_the_one_that_was_left_says_late_changes_nothing() {
    let profiles = Profiles::new("access-account", Product::Claude);
    let mut talk = Talk::new(claude());
    talk.engine.watch_account(profiles.base.clone(), Product::Claude, Some(profiles.dir("alpha")));
    talk.up_saying(claude_said("acceptEdits", &["default", "acceptEdits", "bypassPermissions"]));
    talk.heard();
    // The person narrows the access, and the agent has not answered when the account is changed.
    talk.says(chat::Input::Set { id: "mode".into(), value: "default".into() });
    let old = mode_asked(&talk).expect("asked of the session that is left");
    profiles.switch_to("work");
    say(&mut talk, "and then this");
    assert_eq!(talk.restarts, 1, "the agent is begun again for the account that is in use");
    talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
    // The session of the other account has no value as narrow as the one that was chosen.
    comes_up(&mut talk, "s2", claude_said("acceptEdits", &["acceptEdits", "bypassPermissions"]));
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains("Accept Edits") && said[0].0.contains("it had Default"), "{said:?}");
    assert!(prompts_sent(&talk).is_empty(), "the turn that waited for the account does not begin: {:?}", talk.sent_methods());
    // What the session that was left says now, as the answer to its request and as an update of it, is nothing of this one.
    let narrow = claude_said("default", &["default", "acceptEdits", "bypassPermissions"]);
    talk.hears(json!({"jsonrpc": "2.0", "id": old["id"], "result": {"configOptions": narrow["configOptions"]}}));
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": {"sessionUpdate": "config_option_update", "configOptions": narrow["configOptions"]}}}));
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent_methods());
    assert!(access_notes(&talk.heard()).is_empty(), "and nothing is said again");
    assert_eq!(picked_now(&mut talk, "mode"), "acceptEdits", "the chip says what the session that is up says");
    // The person's word is what lets it go: the turn begins, in the session of the other account.
    talk.says(chat::Input::Set { id: "mode".into(), value: "acceptEdits".into() });
    let prompt = talk.sent.iter().rev().find(|sent| sent["method"] == "session/prompt").expect("the turn that waited began");
    assert_eq!((prompt["params"]["sessionId"].as_str(), prompt["params"]["prompt"][0]["text"].as_str()), (Some("s2"), Some("and then this")), "{prompt}");
}

#[test]
fn same_session_id_in_two_managed_profiles_keeps_each_access_at_restart() {
    let profiles = Profiles::new("access-two-profiles", Product::Codex);
    let state = Scratch::new("access-profile-queue");
    let open = |profile: &str, resume: bool, mode: &str| {
        profiles.switch_to(profile);
        let mut options = codex_in(&std::env::temp_dir());
        if resume { options.resume = Some("s1".into()); }
        let mut talk = Talk::new(options);
        talk.engine.queue_folder = Some(state.path().to_path_buf());
        talk.engine.watch_account(profiles.base.clone(), Product::Codex, Some(profiles.dir(profile)));
        up_with(&mut talk, comes_back());
        let id = talk.sent.last().unwrap()["id"].clone();
        talk.hears(json!({"jsonrpc":"2.0", "id":id, "result":said_in(mode, &[])}));
        talk
    };
    let mut alpha = open("alpha", false, "read-only");
    say(&mut alpha, "first");
    say(&mut alpha, "waiting");
    drop(alpha);
    let mut work = open("work", false, "agent");
    assert!(access_notes(&work.heard()).is_empty());
    assert!(work.engine.queued_words().is_empty());
    drop(work);
    let mut alpha = open("alpha", true, "agent");
    let notes = access_notes(&alpha.heard());
    assert_eq!(notes.len(), 1);
    assert!(notes[0].1);
    assert_eq!(alpha.engine.queued_words(), ["waiting"]);
    assert!(prompts_sent(&alpha).is_empty());
    alpha.says(chat::Input::SendNow { at: 0, text: "waiting".into() });
    assert_eq!(prompts_sent(&alpha), ["waiting"]);
    let mut work = open("work", true, "agent");
    assert!(access_notes(&work.heard()).is_empty());
    assert!(work.engine.queued_words().is_empty());
}

#[test]
fn a_session_of_another_account_that_refuses_the_access_the_thread_had_holds_what_waited_for_the_account() {
    let profiles = Profiles::new("access-account-codex", Product::Codex);
    let mut talk = Talk::new(thread_of(VendorId::Codex));
    talk.engine.watch_account(profiles.base.clone(), Product::Codex, Some(profiles.dir("alpha")));
    talk.up_saying(said_in("read-only", &[]));
    talk.heard();
    profiles.switch_to("work");
    say(&mut talk, "and then this");
    assert_eq!(talk.restarts, 1, "the agent is begun again for the account that is in use");
    talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
    // The session of the other account comes up in the agent's own default, and what the Thread had is asked of it again.
    comes_up(&mut talk, "s2", said_in("agent", &[]));
    let asked = mode_asked(&talk).expect("what the Thread had is asked of the session of the other account");
    assert_eq!(asked["params"]["value"], "read-only", "{asked}");
    assert!(prompts_sent(&talk).is_empty(), "the turn that waited for the account does not begin before the agent has the access: {:?}", talk.sent_methods());
    agent_refuses(&mut talk, &asked);
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains("Auto review") && said[0].0.contains("Read-only"), "{said:?}");
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent_methods());
    // The person's word lets it go, in the session of the other account.
    talk.says(chat::Input::Set { id: "mode".into(), value: "agent".into() });
    let prompt = talk.sent.iter().rev().find(|sent| sent["method"] == "session/prompt").expect("the turn that waited began");
    assert_eq!(prompt["params"]["sessionId"], "s2", "{prompt}");
}

// ---- an agent that says its options before it answers the request for its session

/// The modes of Devin as its recordings list them (`captures/devin-2026-12-11-history-reopen.jsonl`): the id and the name of each.
const DEVIN_MODES: [(&str, &str); 5] = [("accept-edits", "Code"), ("smart", "Smart"), ("ask", "Ask"), ("plan", "Plan"), ("bypass", "Bypass Permissions")];

/// The option `mode` of Devin with `current` on, as it says it.
fn devin_mode(current: &str) -> Value {
    let rows: Vec<Value> = DEVIN_MODES.iter().map(|(value, name)| json!({"value": value, "name": name})).collect();
    json!({"id": "mode", "name": "Session Mode", "category": "mode", "type": "select", "currentValue": current, "options": rows})
}

/// What Devin answers to the request that begins the session `session` or goes back to it, in the mode `current`: its options, and the older list of its modes beside them.
fn devin_said(session: &str, current: &str) -> Value {
    let modes: Vec<Value> = DEVIN_MODES.iter().map(|(id, name)| json!({"id": id, "name": name})).collect();
    json!({"sessionId": session, "modes": {"currentModeId": current, "availableModes": modes}, "configOptions": [devin_mode(current)]})
}

/// What Devin says before it answers that request: its options, and the mode it is in, as an update of the session (the recordings have both ahead of the answer to `session/load`). They are said of a
/// session that is not up yet, and a Thread whose agent was let go of, begun again for another account or opened again has them in hand before the agent says what it holds.
fn devin_early(talk: &mut Talk, session: &str, current: &str) {
    in_session(talk, session, json!({"sessionUpdate": "config_option_update", "configOptions": [devin_mode(current)]}));
    in_session(talk, session, json!({"sessionUpdate": "current_mode_update", "currentModeId": current}));
}

fn devin_in(folder: &Path) -> Options {
    Options { cwd: folder.to_path_buf(), ..thread_of(VendorId::Devin) }
}

/// The Thread of Devin `options` that came up in `access` as the session `session`, and is closed with `behind` waiting after its turn, the folder `state` keeping what a Thread keeps for a session.
fn devin_closed(state: &Scratch, options: Options, session: &str, access: &str, behind: &[&str]) {
    let mut talk = Talk::new(options);
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    up_with(&mut talk, comes_back());
    devin_early(&mut talk, session, access);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": devin_said(session, access)}));
    if !behind.is_empty() {
        say(&mut talk, "the turn");
        for words in behind {
            say(&mut talk, words);
        }
    }
}

/// The Thread of Devin `options` that goes back to the session `session`, in the folder `state`: the agent says its options in the mode `early` before it answers, and answers in that mode.
fn devin_reopened(state: &Scratch, options: Options, session: &str, early: &str) -> Talk {
    let mut talk = Talk::new(Options { resume: Some(session.into()), ..options });
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    up_with(&mut talk, comes_back());
    let load = talk.sent.iter().find(|line| line["method"] == "session/load").expect("the session is asked for").clone();
    devin_early(&mut talk, session, early);
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": devin_said(session, early)}));
    talk
}

/// A Thread of Devin in the session `s1` that came up in `access` and has had one turn: it can be let go of, and it waits for the next.
fn devin_waiting(access: &str) -> Talk {
    let mut talk = Talk::new(thread_of(VendorId::Devin));
    up_with(&mut talk, comes_back());
    devin_early(&mut talk, "s1", access);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": devin_said("s1", access)}));
    say(&mut talk, "hi");
    ends_turn(&mut talk, "end_turn");
    talk.heard();
    talk
}

/// The agent that was begun again says who it is.
fn greets(talk: &mut Talk) {
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(talk), "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": comes_back(),
        "authMethods": [],
    }}));
}

/// The agent that was woken has greeted and is asked to load the session `s1`: it says its options in the mode `early` before it answers, and answers in that mode.
fn devin_loads(talk: &mut Talk, early: &str) {
    greets(talk);
    let load = talk.sent.last().expect("something was asked").clone();
    assert_eq!(load["method"], "session/load", "{load}");
    devin_early(talk, "s1", early);
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": devin_said("s1", early)}));
}

#[test]
fn a_thread_opened_again_in_a_wider_access_is_held_though_its_agent_says_its_mode_before_it_answers() {
    // What the agent says before the answer is of a session that is not up: it is no word of what the Thread had, and it does not take the place of the record of it.
    let state = Scratch::new("access-early-reopen");
    let folder = std::env::temp_dir();
    devin_closed(&state, devin_in(&folder), "s1", "ask", &["then this"]);
    let mut talk = devin_reopened(&state, devin_in(&folder), "s1", "accept-edits");
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains("Code") && said[0].0.contains("it had Ask"), "it holds, and says what the agent has and what the Thread had: {said:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, queued: true, .. } if text == "then this")), "what waited is shown waiting: {told:?}");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent on the person's behalf: {:?}", talk.sent_methods());
    talk.says(chat::Input::SendNow { at: 0, text: "then this".into() });
    assert_eq!(prompts_sent(&talk), ["then this"], "the message that the person pressed goes");
}

#[test]
fn a_wake_asks_the_agent_again_for_the_access_the_thread_had_though_the_agent_says_its_mode_before_it_answers() {
    let mut talk = devin_waiting("ask");
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1, "the agent is let go of");
    say(&mut talk, "again");
    assert_eq!(talk.wakes, ["s1"], "and begun again for the next message");
    // It comes up in its own default, and says so before it answers.
    devin_loads(&mut talk, "accept-edits");
    let asked = mode_asked(&talk).expect("what the Thread had is asked of the agent again");
    assert_eq!((asked["params"]["configId"].as_str(), asked["params"]["value"].as_str()), (Some("mode"), Some("ask")), "{asked}");
    assert_eq!(prompts_sent(&talk), ["hi"], "the message that waited does not go in an access that the agent has not taken");
    agent_takes(&mut talk, &asked, devin_said("s1", "ask"));
    assert_eq!(prompts_sent(&talk), ["hi", "again"], "it goes when the agent has the access that the Thread had");
    assert!(access_notes(&talk.heard()).is_empty(), "and nothing is said of an access that did not change");
    assert_eq!(picked_now(&mut talk, "mode"), "ask");
}

#[test]
fn an_access_picked_while_an_agent_that_says_its_mode_early_wakes_is_the_one_asked_of_it() {
    let mut talk = devin_waiting("ask");
    talk.says(chat::Input::Sleep);
    say(&mut talk, "again");
    assert_eq!(talk.wakes, ["s1"]);
    // The person picks while the agent comes up: the chip shows it at once, and it is asked when the session is up.
    talk.says(chat::Input::Set { id: "mode".into(), value: "plan".into() });
    devin_loads(&mut talk, "accept-edits");
    let asked = mode_asked(&talk).expect("what the person picked is asked of the agent");
    assert_eq!(asked["params"]["value"], "plan", "{asked}");
    assert_eq!(prompts_sent(&talk), ["hi"]);
    agent_takes(&mut talk, &asked, devin_said("s1", "plan"));
    assert_eq!(prompts_sent(&talk), ["hi", "again"]);
    assert!(access_notes(&talk.heard()).is_empty(), "what the person picked is no change that the agent made");
}

#[test]
fn a_wake_that_is_refused_once_and_asked_for_again_still_asks_for_the_access_the_thread_had() {
    let mut talk = devin_waiting("ask");
    talk.says(chat::Input::Sleep);
    say(&mut talk, "again");
    greets(&mut talk);
    let first = talk.sent.last().expect("the session is asked for").clone();
    assert_eq!(first["method"], "session/load", "{first}");
    // The agent that the session was let go from still holds it: the first ask is refused, and it is asked again a moment later.
    talk.hears(json!({"jsonrpc": "2.0", "id": first["id"], "error": {"code": -32600, "message": "the session is in use by another client"}}));
    talk.later(HELD_RETRY_AFTER);
    talk.ev(Ev::Tick);
    let again = talk.sent.last().expect("asked again").clone();
    assert_eq!((again["method"].as_str(), again["id"] != first["id"]), (Some("session/load"), true), "{again}");
    devin_early(&mut talk, "s1", "accept-edits");
    talk.hears(json!({"jsonrpc": "2.0", "id": again["id"], "result": devin_said("s1", "accept-edits")}));
    let asked = mode_asked(&talk).expect("what the Thread had is asked of the agent that came up at the second ask");
    assert_eq!(asked["params"]["value"], "ask", "{asked}");
    assert_eq!(prompts_sent(&talk), ["hi"]);
    agent_takes(&mut talk, &asked, devin_said("s1", "ask"));
    assert_eq!(prompts_sent(&talk), ["hi", "again"]);
}

/// The agent that was begun again for another account answers `initialize`, then says its options before it answers the request for the session `session`, which comes up as `said`.
fn comes_up_after(talk: &mut Talk, early: &Value, session: &str, mut said: Value) {
    assert_eq!(talk.sent.last().unwrap()["method"], "initialize", "the new connection is greeted first");
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(talk), "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": {},
        "authMethods": [],
    }}));
    assert_eq!(talk.sent.last().unwrap()["method"], "session/new");
    in_session(talk, session, json!({"sessionUpdate": "config_option_update", "configOptions": early["configOptions"]}));
    said["sessionId"] = json!(session);
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(talk), "result": said}));
}

#[test]
fn a_session_begun_again_for_another_account_is_asked_for_what_the_thread_had_though_its_agent_says_its_options_before_it_answers() {
    let profiles = Profiles::new("access-account-early", Product::Claude);
    let offers = ["default", "acceptEdits", "bypassPermissions"];
    let mut talk = Talk::new(claude());
    talk.engine.watch_account(profiles.base.clone(), Product::Claude, Some(profiles.dir("alpha")));
    talk.up_saying(claude_said("default", &offers));
    talk.heard();
    profiles.switch_to("work");
    say(&mut talk, "and then this");
    assert_eq!(talk.restarts, 1, "the agent is begun again for the account that is in use");
    talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
    // The agent of the other account comes up in its own mode, and says so before it answers.
    let own = claude_said("acceptEdits", &offers);
    comes_up_after(&mut talk, &own, "s2", own.clone());
    let asked = mode_asked(&talk).expect("what the Thread had is asked of the session of the other account");
    assert_eq!(asked["params"]["value"], "default", "{asked}");
    assert!(prompts_sent(&talk).is_empty(), "the turn that waited for the account does not begin before the agent has the access: {:?}", talk.sent_methods());
    agent_takes(&mut talk, &asked, claude_said("default", &offers));
    let prompt = talk.sent.iter().rev().find(|sent| sent["method"] == "session/prompt").expect("the turn that waited began");
    assert_eq!((prompt["params"]["sessionId"].as_str(), prompt["params"]["prompt"][0]["text"].as_str()), (Some("s2"), Some("and then this")), "{prompt}");
    assert!(access_notes(&talk.heard()).is_empty(), "nothing is said of an access that did not change");
}

#[test]
fn a_thread_that_goes_back_to_the_account_it_left_is_asked_again_for_the_access_it_had_there_and_its_turn_goes_to_the_session_that_is_up() {
    let profiles = Profiles::new("access-account-return", Product::Claude);
    let offers = ["default", "acceptEdits", "bypassPermissions"];
    let mut talk = Talk::new(claude());
    talk.engine.watch_account(profiles.base.clone(), Product::Claude, Some(profiles.dir("alpha")));
    talk.up_saying(claude_said("default", &offers));
    talk.heard();
    // To the other account, whose agent comes up in a wider mode of its own and says so before it answers: the access that the Thread had is asked of it.
    profiles.switch_to("work");
    say(&mut talk, "there");
    assert_eq!(talk.restarts, 1, "the agent is begun again for the account that is in use");
    talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
    let own = claude_said("acceptEdits", &offers);
    comes_up_after(&mut talk, &own, "s2", own.clone());
    let asked = mode_asked(&talk).expect("what the Thread had is asked of the session of the other account");
    assert_eq!(asked["params"]["value"], "default", "{asked}");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent before the agent has the access: {:?}", talk.sent_methods());
    agent_takes(&mut talk, &asked, claude_said("default", &offers));
    assert_eq!(prompts_sent(&talk), ["there"]);
    ends_turn(&mut talk, "end_turn");
    talk.heard();
    // The person widens the access there, and the agent takes it.
    talk.says(chat::Input::Set { id: "mode".into(), value: "acceptEdits".into() });
    let widened = mode_asked(&talk).expect("what the person picked is asked of the agent");
    assert_eq!(widened["params"]["value"], "acceptEdits", "{widened}");
    agent_takes(&mut talk, &widened, claude_said("acceptEdits", &offers));
    talk.heard();
    // Back to the first account, whose agent comes up in its own mode: what the Thread had last is asked of it, and the turn goes to the session that is up and to no other.
    profiles.switch_to("alpha");
    say(&mut talk, "and back");
    assert_eq!(talk.restarts, 2, "the agent is begun again once more for the account that was left");
    talk.ev(Ev::Restarted(Ok(Some(profiles.dir("alpha")))));
    let first = claude_said("default", &offers);
    comes_up_after(&mut talk, &first, "s3", first.clone());
    let asked = mode_asked(&talk).expect("what the Thread had is asked of the session of the first account");
    assert_eq!(asked["params"]["value"], "acceptEdits", "{asked}");
    assert_eq!(prompts_sent(&talk), ["there"], "the turn that waited for the account does not begin before the agent has the access: {:?}", talk.sent_methods());
    agent_takes(&mut talk, &asked, claude_said("acceptEdits", &offers));
    assert_eq!(prompts_sent(&talk), ["there", "and back"]);
    let prompt = talk.sent.iter().rev().find(|sent| sent["method"] == "session/prompt").expect("the turn that waited began");
    assert_eq!((prompt["params"]["sessionId"].as_str(), prompt["params"]["prompt"][0]["text"].as_str()), (Some("s3"), Some("and back")), "{prompt}");
    assert!(access_notes(&talk.heard()).is_empty(), "nothing is said of an access that did not change");
}

#[test]
fn a_thread_and_the_helper_that_it_started_are_each_held_to_what_they_had_and_a_thread_that_never_had_one_is_held_to_nothing() {
    // The Manager and its helper are two sessions of one agent in one folder, each with its own record; a Thread that was never left in the folder has none.
    let state = Scratch::new("access-manager-helper");
    let folder = std::env::temp_dir();
    devin_closed(&state, devin_in(&folder), "s1", "ask", &[]);
    devin_closed(&state, devin_in(&folder), "s2", "bypass", &[]);
    // The agent opens each of them in its own default.
    let mut manager = devin_reopened(&state, devin_in(&folder), "s1", "accept-edits");
    let mut helper = devin_reopened(&state, devin_in(&folder), "s2", "accept-edits");
    let mut pristine = devin_reopened(&state, devin_in(&folder), "s3", "accept-edits");
    let (of_manager, of_helper, of_pristine) = (access_notes(&manager.heard()), access_notes(&helper.heard()), access_notes(&pristine.heard()));
    assert!(of_manager.len() == 1 && of_manager[0].1, "the Manager had less than it is given, and holds what waits: {of_manager:?}");
    assert!(of_helper.len() == 1 && !of_helper[0].1, "the helper had more than it is given, and is only told so: {of_helper:?}");
    assert!(of_pristine.is_empty(), "a Thread that was never left in the folder has nothing to be held to: {of_pristine:?}");
    for (name, talk, goes) in [("manager", &mut manager, false), ("helper", &mut helper, true), ("pristine", &mut pristine, true)] {
        say(talk, "go");
        assert_eq!(prompts_sent(talk).len(), usize::from(goes), "{name}: {:?}", talk.sent_methods());
    }
}
