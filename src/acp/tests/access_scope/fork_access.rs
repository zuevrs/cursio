//! A fork of a Thread (`Options::fork`: `Restart from here`, `Fork from here`) is a session of its own, and the Thread it was made from had an access that its agent last said (`engine/scope.rs`). The
//! window asks the fork for the options that the person had chosen as soon as it is up, and gives it the access only as far as the agent of the Thread confirmed it (`workspace::fork_carry`). What the
//! fork came up with, and what it is asked for and refuses, answers late or never answers, is judged against what its Thread had when the person picks an access or the first message is about to begin:
//! a fork that is wider than its Thread was, or not known to be as narrow, holds that message until the person says so, and a narrower one holds nothing. No timer decides, nothing goes on the person's
//! behalf, and the person's word lets one message go once. The agents here are stand-ins that say what Codex's adapter and Claude Code's say; no agent runs, and nothing is kept outside the folders
//! that each test makes.

use super::access_evidence::{AGENTS, Agent};
use super::*;

/// The session that the stand-in makes of the one it was asked to fork (the Thread that it was made from is `s1`).
const MADE: &str = "s2";

/// The name that the engine of a Thread of `options` says its records under: the name that it was given, or the name of its program.
fn who_of(options: &Options) -> String {
    options.name.clone().unwrap_or_else(|| {
        let program = options.command.first().cloned().unwrap_or_default();
        Path::new(&program).file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or(program)
    })
}

/// What a fork's agent says of the session that it made, in the mode `current`.
fn made_in(agent: Agent, current: &str) -> Value {
    let mut said = agent.said(current);
    said["sessionId"] = json!(MADE);
    said
}

/// A Thread of `agent` that came up in `had` as the session `s1`, in the folder `state`, and was closed: it kept what its agent said, and that is what a fork of it is judged by.
fn made_from(state: &Scratch, agent: Agent, had: &str) {
    closed(state, agent.options(), agent.said(had), &[]);
}

/// A fork of the session `s1` that Thread `options` is, in the folder `state`: its agent can fork, and made the session `s2` with `said`. An agent that can load a session is asked to load it, which is how
/// what was said in it is told, and answers with the same. The fork is up.
fn forked_by(state: &Scratch, options: Options, capabilities: Value, said: Value) -> Talk {
    let mut talk = Talk::new(Options { fork: Some("s1".into()), ..options });
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    up_with(&mut talk, capabilities);
    let asked = talk.sent.iter().find(|line| line["method"] == "session/fork").expect("the session is forked").clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"], "result": said.clone()}));
    if let Some(load) = talk.sent.iter().find(|line| line["method"] == "session/load").cloned() {
        talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": said}));
    }
    talk
}

/// A fork of `agent` whose agent cannot load a session: it is up as soon as the fork is made.
fn forked(state: &Scratch, agent: Agent, said: Value) -> Talk {
    forked_by(state, agent.options(), json!({"sessionCapabilities": {"fork": {}}}), said)
}

/// A fork of `agent` that comes up wider than its Thread had (`had`), and that the window asks for what its Thread had, which waits for the answer of the agent. The message that the person types
/// meanwhile waits with it.
fn asked_for_what_its_thread_had(state: &Scratch, agent: Agent) -> (Talk, Value) {
    let [had, wider, _] = agent.ids();
    made_from(state, agent, had);
    let mut talk = forked(state, agent, made_in(agent, wider));
    talk.heard();
    talk.says(chat::Input::Set { id: "mode".into(), value: had.into() });
    let asked = mode_asked(&talk).expect("the access that the window carries is asked of the agent");
    assert_eq!(asked["params"]["value"], had, "{agent:?}: {asked}");
    say(&mut talk, "go");
    assert!(prompts_sent(&talk).is_empty(), "{agent:?}: the message waits for the answer of the agent: {:?}", talk.sent_methods());
    (talk, asked)
}

#[test]
fn a_fork_that_comes_up_wider_than_the_thread_it_was_made_from_had_holds_its_first_message_until_the_person_says_so() {
    for agent in AGENTS {
        let [had, wider, _] = agent.ids();
        let [had_name, now_name] = agent.names();
        let state = Scratch::new("fork-wider");
        made_from(&state, agent, had);
        let mut talk = forked(&state, agent, made_in(agent, wider));
        let told = talk.heard();
        assert!(access_notes(&told).is_empty(), "{agent:?}: nothing is said while there is nothing to begin: {told:?}");
        say(&mut talk, "go");
        let told = talk.heard();
        let said = access_notes(&told);
        assert!(said.len() == 1 && said[0].1 && said[0].0.contains(now_name) && said[0].0.contains(had_name), "{agent:?}: it holds, and says what the fork has and what its Thread had: {said:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, queued: true, .. } if text == "go")), "{agent:?}: the message is shown waiting: {told:?}");
        assert!(prompts_sent(&talk).is_empty(), "{agent:?}: nothing is sent on the person's behalf: {:?}", talk.sent_methods());
        assert_eq!(talk.engine.queued_words(), ["go"], "{agent:?}");
        talk.says(chat::Input::SendNow { at: 0, text: "go".into() });
        assert_eq!(prompts_sent(&talk), ["go"], "{agent:?}: the message that the person pressed goes, once");
        assert!(talk.engine.queued_words().is_empty(), "{agent:?}");
    }
}

#[test]
fn a_fork_that_comes_up_in_the_same_or_a_narrower_access_than_its_thread_had_holds_nothing_and_says_only_what_got_narrower() {
    for agent in AGENTS {
        let ids = agent.ids();
        for (what, now, said_it) in [("the same", ids[1], false), ("narrower", ids[0], true)] {
            let state = Scratch::new("fork-fine");
            made_from(&state, agent, ids[1]);
            let mut talk = forked(&state, agent, made_in(agent, now));
            say(&mut talk, "go");
            let said = access_notes(&talk.heard());
            assert_eq!(said.len(), usize::from(said_it), "{agent:?}, {what}: {said:?}");
            assert!(said.iter().all(|(_, holds)| !holds), "{agent:?}, {what}: it holds nothing: {said:?}");
            assert_eq!(prompts_sent(&talk), ["go"], "{agent:?}, {what}: {:?}", talk.sent_methods());
        }
    }
}

#[test]
fn the_access_that_a_fork_is_asked_for_and_takes_is_the_one_its_thread_had_and_holds_nothing() {
    for agent in AGENTS {
        let [had, ..] = agent.ids();
        let state = Scratch::new("fork-pick-taken");
        let (mut talk, asked) = asked_for_what_its_thread_had(&state, agent);
        agent_takes(&mut talk, &asked, made_in(agent, had));
        let told = talk.heard();
        assert!(access_notes(&told).is_empty(), "{agent:?}: the access that the Thread had is no change: {told:?}");
        assert_eq!(prompts_sent(&talk), ["go"], "{agent:?}: what waited for the answer goes, once");
    }
}

#[test]
fn an_access_that_a_fork_is_asked_for_and_the_agent_refuses_keeps_what_waits_held_until_the_person_says_so() {
    for agent in AGENTS {
        let [had, wider, _] = agent.ids();
        let [had_name, now_name] = agent.names();
        let state = Scratch::new("fork-pick-refused");
        let (mut talk, asked) = asked_for_what_its_thread_had(&state, agent);
        agent_refuses(&mut talk, &asked);
        let said = access_notes(&talk.heard());
        assert!(said.len() == 1 && said[0].1 && said[0].0.contains(now_name) && said[0].0.contains(had_name), "{agent:?}: it holds, and says what the fork has ({wider}) and what its Thread had ({had}): {said:?}");
        assert!(prompts_sent(&talk).is_empty(), "{agent:?}: nothing is sent on the person's behalf: {:?}", talk.sent_methods());
        assert_eq!(talk.engine.queued_words(), ["go"], "{agent:?}");
        talk.says(chat::Input::SendNow { at: 0, text: "go".into() });
        assert_eq!(prompts_sent(&talk), ["go"], "{agent:?}: the message that the person pressed goes, once");
    }
}

/// The time that the engine gives the agent to answer a change has passed (`CHANGE_WITHIN`): the request is taken back, and the fork is judged by what its Thread had, which it is not in. What it said is
/// the Thread's note that holds what waits.
fn unanswered(talk: &mut Talk, agent: Agent) {
    talk.later(CHANGE_WITHIN + Duration::from_secs(1));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.contains("did not change"))), "{agent:?}: {told:?}");
    let said = access_notes(&told);
    assert!(said.len() == 1 && said[0].1, "{agent:?}: it holds what waits: {said:?}");
    assert!(prompts_sent(talk).is_empty(), "{agent:?}: {:?}", talk.sent_methods());
}

/// The agent says its options as they are now, as an update of the session that it made.
fn says_now(talk: &mut Talk, agent: Agent, mode: &str) {
    in_session(talk, MADE, json!({"sessionUpdate": "config_option_update", "configOptions": agent.said(mode)["configOptions"]}));
}

#[test]
fn an_access_that_a_fork_is_asked_for_and_the_agent_does_not_answer_holds_what_waits_until_a_late_answer_says_it_has_it() {
    for agent in AGENTS {
        let [had, ..] = agent.ids();
        let state = Scratch::new("fork-pick-late");
        let (mut talk, asked) = asked_for_what_its_thread_had(&state, agent);
        unanswered(&mut talk, agent);
        // The answer comes late and says that the agent has the access that the Thread had: the fork is in it, and what waits goes, once, with nothing said of it.
        agent_takes(&mut talk, &asked, made_in(agent, had));
        assert_eq!(prompts_sent(&talk), ["go"], "{agent:?}");
        assert!(access_notes(&talk.heard()).is_empty(), "{agent:?}: the access that the Thread had is no change");
        assert!(talk.engine.queued_words().is_empty(), "{agent:?}");
    }
}

#[test]
fn a_late_answer_that_says_a_wider_access_than_the_thread_had_widens_nothing_and_delivers_nothing() {
    for agent in AGENTS {
        let [had, wider, _] = agent.ids();
        let state = Scratch::new("fork-pick-late-wider");
        let (mut talk, asked) = asked_for_what_its_thread_had(&state, agent);
        unanswered(&mut talk, agent);
        agent_takes(&mut talk, &asked, made_in(agent, wider));
        assert!(access_notes(&talk.heard()).is_empty(), "{agent:?}: the hold that was said stands, and is not said again");
        assert!(prompts_sent(&talk).is_empty(), "{agent:?}: a late answer delivers nothing: {:?}", talk.sent_methods());
        assert_eq!(talk.engine.queued_words(), ["go"], "{agent:?}");
        // Only the agent saying that it is in the access that the Thread had lets what waits go, once.
        says_now(&mut talk, agent, had);
        assert_eq!(prompts_sent(&talk), ["go"], "{agent:?}");
        assert!(access_notes(&talk.heard()).is_empty(), "{agent:?}");
    }
}

#[test]
fn a_wider_access_that_the_person_picks_in_the_fork_and_the_agent_takes_is_theirs() {
    for agent in AGENTS {
        let [had, wider, _] = agent.ids();
        let state = Scratch::new("fork-person-picks");
        made_from(&state, agent, had);
        let mut talk = forked(&state, agent, made_in(agent, had));
        talk.heard();
        talk.says(chat::Input::Set { id: "mode".into(), value: wider.into() });
        let asked = mode_asked(&talk).expect("what the person picked is asked of the agent");
        say(&mut talk, "go");
        assert!(prompts_sent(&talk).is_empty(), "{agent:?}: the message waits for the answer of the agent: {:?}", talk.sent_methods());
        agent_takes(&mut talk, &asked, made_in(agent, wider));
        assert!(access_notes(&talk.heard()).is_empty(), "{agent:?}: an access that the person picked and the agent has is no change that the agent made");
        assert_eq!(prompts_sent(&talk), ["go"], "{agent:?}");
    }
}

#[test]
fn a_fork_of_a_session_that_kept_no_record_and_a_fork_in_another_folder_or_of_another_agent_take_what_they_are_given() {
    for agent in AGENTS {
        let [had, wider, _] = agent.ids();
        let (one, two) = (Scratch::new("fork-folder-one"), Scratch::new("fork-folder-two"));
        let in_folder = |folder: &Scratch| Options { cwd: folder.create().to_path_buf(), ..agent.options() };
        let caps = || json!({"sessionCapabilities": {"fork": {}}});
        // Nothing was kept for the session.
        let state = Scratch::new("fork-no-record");
        let mut talk = forked_by(&state, in_folder(&one), caps(), made_in(agent, wider));
        say(&mut talk, "go");
        assert!(access_notes(&talk.heard()).is_empty(), "{agent:?}: nothing to be judged by");
        assert_eq!(prompts_sent(&talk), ["go"], "{agent:?}: {:?}", talk.sent_methods());
        // The session of the same name in another folder is another Thread's.
        let state = Scratch::new("fork-other-folder");
        closed(&state, in_folder(&one), agent.said(had), &[]);
        let mut talk = forked_by(&state, in_folder(&two), caps(), made_in(agent, wider));
        say(&mut talk, "go");
        assert!(access_notes(&talk.heard()).is_empty(), "{agent:?}: the record of another folder is not read");
        assert_eq!(prompts_sent(&talk), ["go"], "{agent:?}");
        // What another agent kept in the same folder and session is no record of this one.
        let other = if matches!(agent, Agent::Codex) { Agent::Claude } else { Agent::Codex };
        let state = Scratch::new("fork-other-agent");
        closed(&state, Options { cwd: one.path().to_path_buf(), ..other.options() }, other.said(other.ids()[0]), &[]);
        let mut talk = forked_by(&state, in_folder(&one), caps(), made_in(agent, wider));
        say(&mut talk, "go");
        assert!(access_notes(&talk.heard()).is_empty(), "{agent:?}: the record of another agent is not read");
        assert_eq!(prompts_sent(&talk), ["go"], "{agent:?}");
    }
}

#[test]
fn a_fork_that_is_let_go_of_before_its_first_message_is_judged_by_what_its_thread_had_when_it_wakes() {
    for agent in AGENTS {
        let [had, wider, _] = agent.ids();
        let state = Scratch::new("fork-asleep");
        made_from(&state, agent, had);
        let mut talk = forked_by(&state, agent.options(), json!({"loadSession": true, "sessionCapabilities": {"fork": {}}}), made_in(agent, wider));
        talk.heard();
        talk.says(chat::Input::Sleep);
        assert_eq!(talk.sleeps, 1, "{agent:?}: the agent is let go of");
        say(&mut talk, "go");
        assert_eq!(talk.wakes, [MADE], "{agent:?}: and begun again for the next message, in the session of the fork");
        answers_load(&mut talk, made_in(agent, wider));
        let said = access_notes(&talk.heard());
        assert!(said.len() == 1 && said[0].1, "{agent:?}: it holds what waits: {said:?}");
        assert!(prompts_sent(&talk).is_empty(), "{agent:?}: nothing is sent on the person's behalf: {:?}", talk.sent_methods());
        assert_eq!(talk.engine.queued_words(), ["go"], "{agent:?}");
        talk.says(chat::Input::SendNow { at: 0, text: "go".into() });
        assert_eq!(prompts_sent(&talk), ["go"], "{agent:?}");
    }
}

#[test]
fn a_fork_keeps_what_its_thread_had_under_its_own_session_until_the_person_lets_it_go_on_in_more() {
    for agent in AGENTS {
        let [had, wider, _] = agent.ids();
        let who = who_of(&agent.options());
        let (state, folder) = (Scratch::new("fork-keeps"), Scratch::new("fork-keeps-folder"));
        let in_folder = || Options { cwd: folder.create().to_path_buf(), ..agent.options() };
        let kept = || crate::acp::engine::kept_access_in(state.path(), folder.path(), MADE, &who);
        closed(&state, in_folder(), agent.said(had), &[]);
        let mut talk = forked_by(&state, in_folder(), json!({"sessionCapabilities": {"fork": {}}}), made_in(agent, wider));
        talk.heard();
        // Nothing was said of the access and no message has begun, so the fork is not judged; it has what its Thread had under its own session already, and a fork of it is judged by that.
        assert_eq!(kept().as_deref(), Some(had), "{agent:?}");
        say(&mut talk, "go");
        talk.heard();
        assert_eq!(kept().as_deref(), Some(had), "{agent:?}: the access that holds the fork is not written over what it had");
        talk.says(chat::Input::SendNow { at: 0, text: "go".into() });
        assert_eq!(kept().as_deref(), Some(wider), "{agent:?}: the access that the person let it go on in is what it has");
    }
}

#[test]
fn what_a_thread_kept_of_its_access_is_read_back_by_the_folder_the_session_and_the_agent_that_kept_it() {
    let (state, folder) = (Scratch::new("fork-kept-read"), Scratch::new("fork-kept-folder"));
    closed(&state, Options { cwd: folder.create().to_path_buf(), ..Agent::Codex.options() }, Agent::Codex.said("read-only"), &[]);
    let read = |cwd: &Path, session: &str, agent: &str| crate::acp::engine::kept_access_in(state.path(), cwd, session, agent);
    let elsewhere = std::env::temp_dir();
    let who = who_of(&Agent::Codex.options());
    assert_eq!(read(folder.path(), "s1", &who).as_deref(), Some("read-only"));
    assert_eq!(read(folder.path(), "s2", &who), None, "another session");
    assert_eq!(read(elsewhere.as_path(), "s1", &who), None, "another folder");
    assert_eq!(read(folder.path(), "s1", &who_of(&Agent::Claude.options())), None, "another agent");
}
