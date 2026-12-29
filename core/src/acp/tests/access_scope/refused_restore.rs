//! A Thread that goes back to a session that its agent will not open, and is given a new one in its place (`engine/session.rs`): a return of which the window holds every row, a Thread that nobody
//! spoke in, an agent that can neither load nor resume a session. What the Thread had in the session that was asked for is kept on disk (`engine/scope.rs`), and the new session is judged against it as
//! one that a Thread is opened again in: a wider access, or one that is not known to be as narrow, holds what waits until the person says so. The agents here are stand-ins that say what each card's own
//! dialect says; no agent runs, and nothing is kept outside the folders that each test makes.

use super::*;
use crate::acp::parse_args;

// What waited in the session that was refused, and what the Thread had, through what follows: a close, a wake, the person's word (`engine/refused.rs`).
mod waiting;

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

/// `said` as the session `session` says it: the session that is begun in the place of the one that was refused is not the one that was asked for.
fn as_session(mut said: Value, session: &str) -> Value {
    said["sessionId"] = json!(session);
    said
}

/// How the Thread goes back to the session `s1`, which the agent will not give.
#[derive(Clone, Copy, Debug)]
enum Door {
    /// A Thread that nobody spoke in (`--unspoken`): the agent has not filed what it was never told, and answers the request with an error.
    Unspoken,
    /// A return of which the window holds every row (`--held`), which the agent turns down in the same way.
    Held,
    /// An agent that can neither load nor resume a session: it is not asked at all.
    CannotGoBack,
}

const DOORS: [Door; 3] = [Door::Unspoken, Door::Held, Door::CannotGoBack];

/// The agent turns down the session that the Thread asked to go back to.
fn refuses(talk: &mut Talk) {
    let load = talk.sent.last().expect("a request that goes back to the session").clone();
    assert_eq!(load["method"], "session/load", "{load}");
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "error": {"code": -32603, "message": "no such session"}}));
}

/// The Thread `options` goes back to the session `s1` by `door`, in the folder `state`, and a new session is asked for in the place of it: that request is the last that was sent, and not yet answered.
fn goes_back(state: &Scratch, door: Door, options: Options) -> Talk {
    let mut talk = match door {
        Door::Unspoken => Talk::new(Options { resume: Some("s1".into()), unspoken: true, ..options }),
        Door::Held => {
            // The word that says it is read by the engine that is made next: nothing is parsed between this and `Talk::new`.
            let line = parse_args(&words("--resume s1 --held -- /opt/fake/agent --acp"), true, false, 80).expect("the line of a return");
            Talk::new(Options { resume: line.resume, ..options })
        }
        Door::CannotGoBack => Talk::new(Options { resume: Some("s1".into()), ..options }),
    };
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    if matches!(door, Door::CannotGoBack) {
        up_with(&mut talk, json!({}));
    } else {
        up_with(&mut talk, comes_back());
        refuses(&mut talk);
    }
    let asked = talk.sent.last().expect("a session is asked for");
    assert_eq!(asked["method"], "session/new", "{door:?}: a new session is begun in the place of the one that was refused: {:?}", talk.sent_methods());
    talk
}

/// The agent answers the request for the session that was begun in the place of the one it would not open.
fn begins(talk: &mut Talk, said: Value) {
    let new = talk.sent.last().expect("a session is asked for").clone();
    assert_eq!(new["method"], "session/new", "{new}");
    talk.hears(json!({"jsonrpc": "2.0", "id": new["id"], "result": said}));
}

/// The Thread `options` goes back to the session `session`, which the agent has, in the folder `state`: the agent answers the request with `said`.
fn reopened_as(state: &Scratch, options: Options, session: &str, said: Value) -> Talk {
    let mut talk = Talk::new(Options { resume: Some(session.into()), ..options });
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    up_with(&mut talk, comes_back());
    let load = talk.sent.last().expect("a request that goes back to the session").clone();
    assert_eq!(load["method"], "session/load", "{load}");
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": as_session(said, session)}));
    talk
}

/// How many times the agent was sent a request of `method`.
fn times(talk: &Talk, method: &str) -> usize {
    talk.sent_methods().iter().filter(|sent| *sent == method).count()
}

#[test]
fn a_new_session_begun_in_the_place_of_one_that_was_refused_is_held_to_the_access_the_thread_had_by_whichever_way_it_went_back() {
    for door in DOORS {
        let state = Scratch::new("refused-wider");
        closed(&state, codex_in(&std::env::temp_dir()), said_in("read-only", &[]), &[]);
        let mut talk = goes_back(&state, door, codex_in(&std::env::temp_dir()));
        begins(&mut talk, as_session(said_in("agent", &[]), "s2"));
        let told = talk.heard();
        let said = access_notes(&told);
        assert_eq!(said.len(), 1, "{door:?}: {told:?}");
        assert!(said[0].1 && said[0].0.contains("Auto review") && said[0].0.contains("Read-only"), "{door:?}: it holds, and says what the agent has and what the Thread had: {said:?}");
        say(&mut talk, "go");
        assert!(prompts_sent(&talk).is_empty(), "{door:?}: nothing is sent on the person's behalf: {:?}", talk.sent_methods());
        assert_eq!(talk.engine.queued_words(), ["go"], "{door:?}");
        talk.says(chat::Input::SendNow { at: 0, text: "go".into() });
        assert_eq!(prompts_sent(&talk), ["go"], "{door:?}: the message that the person pressed goes, once");
        assert!(talk.engine.queued_words().is_empty(), "{door:?}");
    }
}

#[test]
fn a_new_session_in_a_narrower_or_the_same_access_holds_nothing_and_says_only_what_got_narrower() {
    let cases = [("the same", "agent", "agent", false), ("narrower", "agent-full-access", "read-only", true), ("another value at the same step", "agent", "workspace-write", false)];
    for door in DOORS {
        for (n, (what, had, now, said_it)) in cases.into_iter().enumerate() {
            let state = Scratch::new(&format!("refused-fine-{n}"));
            closed(&state, codex_in(&std::env::temp_dir()), said_in(had, &[]), &[]);
            let mut talk = goes_back(&state, door, codex_in(&std::env::temp_dir()));
            begins(&mut talk, as_session(said_in(now, &[]), "s2"));
            let said = access_notes(&talk.heard());
            assert_eq!(said.len(), usize::from(said_it), "{door:?}, {what}: {said:?}");
            assert!(said.iter().all(|(_, holds)| !holds), "{door:?}, {what}: it holds nothing: {said:?}");
            say(&mut talk, "go");
            assert_eq!(prompts_sent(&talk), ["go"], "{door:?}, {what}: the first message goes, once");
        }
    }
}

#[test]
fn every_agent_whose_card_rates_its_modes_is_held_to_what_its_thread_had_in_the_session_that_was_refused() {
    use Verdict::{Holds, Quiet, Tells};
    // The rows of `every_agent_whose_card_rates_its_modes_is_held_to_what_its_thread_had`, where the Thread went back to a session that the agent would not open.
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
        let state = Scratch::new(&format!("refused-card-{n}"));
        closed(&state, thread_of(vendor), modes_said(had, &[had, now]), &[]);
        let mut talk = goes_back(&state, Door::Unspoken, thread_of(vendor));
        begins(&mut talk, as_session(modes_said(now, &[had, now]), "s2"));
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
            Quiet => {
                assert!(said.is_empty(), "{at}: {told:?}");
                say(&mut talk, "go");
                assert_eq!(prompts_sent(&talk).len(), 1, "{at}: the first message goes, once: {:?}", talk.sent_methods());
            }
        }
    }
}

#[test]
fn an_agent_that_names_its_mode_by_an_id_of_its_own_is_held_to_what_the_thread_had_in_the_session_that_was_refused() {
    // Droid's mode is the option `autonomy_level` of the category `mode`.
    let state = Scratch::new("refused-droid");
    closed(&state, thread_of(VendorId::Droid), droid_said("spec"), &[]);
    let mut talk = goes_back(&state, Door::Unspoken, thread_of(VendorId::Droid));
    begins(&mut talk, as_session(droid_said("auto-high"), "s2"));
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains("Auto (High)") && said[0].0.contains("Spec"), "{said:?}");
    say(&mut talk, "go");
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent_methods());
    // The person picks the level that the Thread had, under the id that Droid gives its mode, and the message that waited goes when the agent has it.
    talk.says(chat::Input::Set { id: "autonomy_level".into(), value: "spec".into() });
    let asked = talk
        .sent
        .iter()
        .rev()
        .find(|sent| sent["method"] == "session/set_config_option" && sent["params"]["configId"] == "autonomy_level")
        .cloned()
        .expect("asked of the agent");
    assert!(prompts_sent(&talk).is_empty(), "the pick is not the agent having it: {:?}", talk.sent_methods());
    agent_takes(&mut talk, &asked, as_session(droid_said("spec"), "s2"));
    assert_eq!(prompts_sent(&talk), ["go"]);
}

#[test]
fn a_permission_profile_that_the_thread_had_is_held_to_when_the_session_that_took_the_place_comes_up_in_the_default() {
    // The adapter lists the profiles as one more value of its mode; the session that it begins is in its own default, whatever profile the one that was refused had.
    let state = Scratch::new("refused-profile");
    closed(&state, codex_in(&std::env::temp_dir()), said_in(REVIEW.0, &[REVIEW]), &[]);
    let mut talk = goes_back(&state, Door::Unspoken, codex_in(&std::env::temp_dir()));
    begins(&mut talk, as_session(said_in("agent", &[REVIEW]), "s2"));
    let said = access_notes(&talk.heard());
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].1 && said[0].0.contains("Auto review") && said[0].0.contains("it had review"), "{said:?}");
    say(&mut talk, "go");
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent_methods());
    // An agent that refuses the profile that the person picks back keeps what waits held, and one that takes it lets it go.
    talk.says(chat::Input::Set { id: "mode".into(), value: REVIEW.0.into() });
    let asked = mode_asked(&talk).expect("the profile is asked of the agent");
    agent_refuses(&mut talk, &asked);
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent_methods());
    talk.says(chat::Input::Set { id: "mode".into(), value: REVIEW.0.into() });
    let again = mode_asked(&talk).expect("asked once more");
    agent_takes(&mut talk, &again, as_session(said_in(REVIEW.0, &[REVIEW]), "s2"));
    assert_eq!(prompts_sent(&talk), ["go"]);
}

#[test]
fn a_profile_that_asks_for_a_mode_of_the_new_session_is_judged_against_what_the_thread_had() {
    // `cursio acp --mode plan` that goes back to a session the agent will not open: the new session is asked for the mode, as it is for any start, and the Thread is held to what it had.
    let state = Scratch::new("refused-profile-mode");
    closed(&state, codex_in(&std::env::temp_dir()), said_in("agent", &[]), &[]);
    crate::acp::options::remember_parsed_choices(None, Some("read-only".into()));
    let mut talk = goes_back(&state, Door::Unspoken, codex_in(&std::env::temp_dir()));
    begins(&mut talk, as_session(said_in("agent", &[]), "s2"));
    let asked = mode_asked(&talk).expect("the mode that the profile asked for is asked of the agent");
    assert_eq!(asked["params"]["value"], "read-only", "{asked}");
    assert!(prompts_sent(&talk).is_empty(), "nothing is said to the agent before it has the mode: {:?}", talk.sent_methods());
    agent_takes(&mut talk, &asked, as_session(said_in("read-only", &[]), "s2"));
    let said = access_notes(&talk.heard());
    assert!(said.len() == 1 && !said[0].1, "a narrower access is told, and holds nothing: {said:?}");
    say(&mut talk, "go");
    assert_eq!(prompts_sent(&talk), ["go"]);
}

#[test]
fn what_the_agent_says_of_its_options_before_it_answers_is_no_word_of_what_the_thread_had() {
    // Devin says its options and its mode before it answers a request for a session, for the one it is asked to load and for the one that is begun in its place.
    for (n, (early, answered, holds)) in [("ask", "accept-edits", true), ("accept-edits", "ask", false), ("accept-edits", "accept-edits", true)].into_iter().enumerate() {
        let state = Scratch::new(&format!("refused-early-{n}"));
        let folder = std::env::temp_dir();
        devin_closed(&state, devin_in(&folder), "s1", "ask", &[]);
        let mut talk = Talk::new(Options { resume: Some("s1".into()), unspoken: true, ..devin_in(&folder) });
        talk.engine.queue_folder = Some(state.path().to_path_buf());
        up_with(&mut talk, comes_back());
        devin_early(&mut talk, "s1", early);
        refuses(&mut talk);
        devin_early(&mut talk, "s2", early);
        begins(&mut talk, devin_said("s2", answered));
        let told = talk.heard();
        let said = access_notes(&told);
        let at = format!("early {early}, answered {answered}");
        assert_eq!(said.len(), usize::from(holds), "{at}: {told:?}");
        say(&mut talk, "go");
        if holds {
            assert!(said[0].1 && said[0].0.contains("Code") && said[0].0.contains("it had Ask"), "{at}: {said:?}");
            assert!(prompts_sent(&talk).is_empty(), "{at}: {:?}", talk.sent_methods());
        } else {
            assert_eq!(prompts_sent(&talk), ["go"], "{at}");
        }
    }
}

#[test]
fn a_late_answer_and_an_update_of_the_refused_session_change_nothing_of_what_the_new_session_is_judged_by() {
    let state = Scratch::new("refused-late");
    closed(&state, codex_in(&std::env::temp_dir()), said_in("read-only", &[]), &[]);
    let mut talk = Talk::new(Options { resume: Some("s1".into()), unspoken: true, ..codex_in(&std::env::temp_dir()) });
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    up_with(&mut talk, comes_back());
    let load = talk.sent.last().expect("a request that goes back to the session").clone();
    // The agent says the model and the mode of the session that it then turns down.
    in_session(&mut talk, "s1", json!({"sessionUpdate": "current_mode_update", "currentModeId": "agent"}));
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "error": {"code": -32603, "message": "no such session"}}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/load", "session/new"]);
    // The answer comes again, and what it said of the session that was left says that the Thread is in the access that it had: neither is the answer to the request that is open.
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "error": {"code": -32603, "message": "no such session"}}));
    in_session(&mut talk, "s1", json!({"sessionUpdate": "current_mode_update", "currentModeId": "read-only"}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/load", "session/new"], "the request is not made twice");
    // The new session has the id that the refused one had, and comes up wider.
    begins(&mut talk, said_in("agent", &[]));
    let told = talk.heard();
    let said = access_notes(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert!(said[0].1 && said[0].0.contains("Auto review") && said[0].0.contains("Read-only"), "{said:?}");
    say(&mut talk, "go");
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent_methods());
    assert_eq!(times(&talk, "session/new"), 1);
}

#[test]
fn what_was_typed_while_the_agent_was_asked_again_for_a_held_session_is_sent_once() {
    for (n, (now, holds)) in [("read-only", false), ("agent", true)].into_iter().enumerate() {
        let state = Scratch::new(&format!("refused-retry-{n}"));
        closed(&state, codex_in(&std::env::temp_dir()), said_in("read-only", &[]), &[]);
        let mut talk = Talk::new(Options { resume: Some("s1".into()), unspoken: true, ..codex_in(&std::env::temp_dir()) });
        talk.engine.queue_folder = Some(state.path().to_path_buf());
        up_with(&mut talk, comes_back());
        say(&mut talk, "go");
        // Another program holds the session: it is asked for again after a while, and then the agent says that there is none.
        for _ in 0..2 {
            let load = talk.sent.last().expect("a request that goes back to the session").clone();
            assert_eq!(load["method"], "session/load", "{load}");
            talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "error": {"code": -32600, "message": "the session is in use by another client"}}));
            talk.later(HELD_RETRY_AFTER);
            talk.ev(Ev::Tick);
        }
        refuses(&mut talk);
        begins(&mut talk, as_session(said_in(now, &[]), "s2"));
        assert_eq!((times(&talk, "session/load"), times(&talk, "session/new")), (3, 1), "{now}: {:?}", talk.sent_methods());
        if holds {
            assert!(prompts_sent(&talk).is_empty(), "{now}: {:?}", talk.sent_methods());
            assert_eq!(talk.engine.queued_words(), ["go"], "{now}: it waits, once");
            talk.says(chat::Input::SendNow { at: 0, text: "go".into() });
        }
        assert_eq!(prompts_sent(&talk), ["go"], "{now}: it goes once");
        assert!(talk.engine.queued_words().is_empty(), "{now}");
    }
}

#[test]
fn the_thread_is_held_to_what_it_has_in_the_session_that_took_the_place_from_then_on() {
    let state = Scratch::new("refused-moves-on");
    let folder = std::env::temp_dir();
    closed(&state, codex_in(&folder), said_in("read-only", &[]), &[]);
    let mut talk = goes_back(&state, Door::Unspoken, codex_in(&folder));
    begins(&mut talk, as_session(said_in("read-only", &[]), "s2"));
    assert!(access_notes(&talk.heard()).is_empty());
    // Opened again in the session that took the place, the agent comes up wider than that, and is held to it as any Thread is.
    let mut again = reopened_as(&state, codex_in(&folder), "s2", said_in("agent", &[]));
    let said = access_notes(&again.heard());
    assert!(said.len() == 1 && said[0].1 && said[0].0.contains("Read-only"), "{said:?}");
    // A wider access that the person went on in, in a session that took the place, is the one that the Thread had there.
    let other = Scratch::new("refused-moves-on-held");
    closed(&other, codex_in(&folder), said_in("read-only", &[]), &[]);
    let mut held = goes_back(&other, Door::Unspoken, codex_in(&folder));
    begins(&mut held, as_session(said_in("agent", &[]), "s2"));
    say(&mut held, "go");
    held.says(chat::Input::SendNow { at: 0, text: "go".into() });
    assert_eq!(prompts_sent(&held), ["go"]);
    let mut back = reopened_as(&other, codex_in(&folder), "s2", said_in("agent", &[]));
    assert!(access_notes(&back.heard()).is_empty(), "what the person went on in is what the Thread had");
    say(&mut back, "and now this");
    assert_eq!(prompts_sent(&back), ["and now this"]);
    // A Thread that is closed while it is held, before the person has said anything, is held to what it had when it is opened again in the session that took the place.
    let third = Scratch::new("refused-closed-while-held");
    closed(&third, codex_in(&folder), said_in("read-only", &[]), &[]);
    let mut waiting = goes_back(&third, Door::Unspoken, codex_in(&folder));
    begins(&mut waiting, as_session(said_in("agent", &[]), "s2"));
    assert_eq!(access_notes(&waiting.heard()).len(), 1);
    drop(waiting);
    let mut reopened = reopened_as(&third, codex_in(&folder), "s2", said_in("agent", &[]));
    let said = access_notes(&reopened.heard());
    assert!(said.len() == 1 && said[0].1 && said[0].0.contains("Read-only"), "{said:?}");
}

#[test]
fn a_thread_that_had_no_record_takes_the_access_that_it_is_given_and_what_was_kept_is_for_its_folder_and_its_agent_and_no_other() {
    for door in DOORS {
        // Nothing was kept for it: it takes what it is given, as a Thread that is opened again does.
        let state = Scratch::new("refused-no-record");
        let mut talk = goes_back(&state, door, codex_in(&std::env::temp_dir()));
        begins(&mut talk, as_session(said_in("agent", &[]), "s2"));
        assert!(access_notes(&talk.heard()).is_empty(), "{door:?}");
        say(&mut talk, "go");
        assert_eq!(prompts_sent(&talk), ["go"], "{door:?}");
    }
    let state = Scratch::new("refused-two-projects");
    let one = Scratch::new("refused-project-one");
    let two = Scratch::new("refused-project-two");
    let three = Scratch::new("refused-project-three");
    closed(&state, codex_in(one.create()), said_in("read-only", &[]), &[]);
    // The same session name in another folder is another Thread.
    let mut other_folder = goes_back(&state, Door::Unspoken, codex_in(two.create()));
    begins(&mut other_folder, as_session(said_in("agent", &[]), "s2"));
    assert!(access_notes(&other_folder.heard()).is_empty());
    // Another agent that said its access in the same folder and session is no record of this one.
    closed(&state, Options { cwd: three.create().to_path_buf(), ..claude() }, claude_said("default", &["default", "acceptEdits"]), &[]);
    let mut other_agent = goes_back(&state, Door::Unspoken, codex_in(three.path()));
    begins(&mut other_agent, as_session(said_in("agent", &[]), "s2"));
    assert!(access_notes(&other_agent.heard()).is_empty());
    // And the folder that it was kept for is held to it.
    let mut same_folder = goes_back(&state, Door::Unspoken, codex_in(one.path()));
    begins(&mut same_folder, as_session(said_in("agent", &[]), "s2"));
    assert_eq!(access_notes(&same_folder.heard()).len(), 1);
}

#[test]
fn an_agent_whose_card_rates_none_of_its_modes_is_left_as_it_was_in_a_session_that_took_the_place() {
    for (n, vendor) in [VendorId::Grok, VendorId::Hermes].into_iter().enumerate() {
        let at = vendor.spec().display_name;
        let state = Scratch::new(&format!("refused-unrated-{n}"));
        closed(&state, thread_of(vendor), modes_said("default", &["default", "yolo"]), &[]);
        let mut talk = goes_back(&state, Door::Unspoken, thread_of(vendor));
        begins(&mut talk, as_session(modes_said("yolo", &["default", "yolo"]), "s2"));
        assert!(access_notes(&talk.heard()).is_empty(), "{at}: nothing is said of a mode that no row of its card rates");
        assert!(!state.path().join("scopes").exists(), "{at}: and nothing is kept of it");
        say(&mut talk, "go");
        assert_eq!(prompts_sent(&talk).len(), 1, "{at}: the first message goes, once: {:?}", talk.sent_methods());
    }
}

#[test]
fn an_agent_begun_again_for_the_same_session_after_the_turn_that_was_stopped_for_it_is_held_to_what_the_thread_had_though_it_speaks_first() {
    // The person restarts the agent while a turn is at work: the turn is stopped, and the agent is begun again for the session that the Thread has, once that turn is over. The agent says its options
    // in its own default before it answers the request for the session, and refuses what the Thread had when it is asked for it again.
    let mut talk = devin_waiting("ask");
    say(&mut talk, "work");
    talk.says(chat::Input::RestartAgent);
    assert!(talk.wakes.is_empty(), "the turn is stopped first: {:?}", talk.wakes);
    ends_turn(&mut talk, "cancelled");
    assert_eq!(talk.wakes, ["s1"], "the agent is begun again for the same session");
    devin_loads(&mut talk, "accept-edits");
    let asked = mode_asked(&talk).expect("what the Thread had is asked of the agent again");
    assert_eq!(asked["params"]["value"], "ask", "{asked}");
    agent_refuses(&mut talk, &asked);
    let told = talk.heard();
    let said = access_notes(&told);
    assert!(said.len() == 1 && said[0].1 && said[0].0.contains("Code") && said[0].0.contains("it had Ask"), "{told:?}");
    say(&mut talk, "next");
    assert_eq!(prompts_sent(&talk), ["hi", "work"], "nothing goes in the access that the Thread did not have: {:?}", talk.sent_methods());
    assert_eq!(talk.engine.queued_words(), ["next"]);
    talk.says(chat::Input::SendNow { at: 0, text: "next".into() });
    assert_eq!(prompts_sent(&talk), ["hi", "work", "next"], "and it goes once, on the person's word");
}

#[test]
fn a_return_that_was_not_asked_to_go_on_in_a_new_session_still_ends_where_the_agent_refuses_it() {
    // Neither a held return nor a Thread that nobody spoke in: the refusal is the end that it was, and no session is begun in its place.
    let state = Scratch::new("refused-ends");
    closed(&state, codex_in(&std::env::temp_dir()), said_in("read-only", &[]), &[]);
    let mut talk = Talk::new(Options { resume: Some("s1".into()), ..codex_in(&std::env::temp_dir()) });
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    up_with(&mut talk, comes_back());
    refuses(&mut talk);
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
    assert!(access_notes(&talk.heard()).is_empty());
    assert!(talk.plain().contains("no session:"), "{}", talk.plain());
}
