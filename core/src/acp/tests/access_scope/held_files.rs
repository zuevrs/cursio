//! What waits with its files for the person's word on the access, through a restart (`engine/restart.rs`, `engine/scope.rs`, `engine/session.rs`). A wider access that the person picked and the agent would not
//! keep (or never answered) is no access that the Thread has, and what waits stays held to the one it had; the agent is then begun again, and an answer that was on its way from the program that was let
//! go of must let nothing go. Only the person's word does that, once: the message that they press goes, and the ones behind it follow, each with its own files in the order it was said and none of them twice.
//! A return to an agent that was in the Thread (`--held`) that the agent opens is given nothing of what waited in it: the window put that back in the field when it let the Thread go. The agents here are
//! stand-ins that say what Codex's adapter and Claude Code's say; no agent runs, and nothing is kept outside the folders that each test makes.

use super::*;
use crate::acp::parse_args;
use crate::scrollsave::read_queue_in;

/// What a message that waits is: its words and the files that went along with it.
type Waiting = Vec<(String, Vec<String>)>;

/// The three modes that the stand-in of each agent has, narrowest first: what the Thread had, what a session that is made again comes up in, and what the person picks over both.
struct Who {
    name: &'static str,
    agent: &'static str,
    options: fn() -> Options,
    ids: [&'static str; 3],
    said: fn(&str) -> Value,
}

fn codex_says(mode: &str) -> Value {
    said_in(mode, &[])
}

fn claude_says(mode: &str) -> Value {
    claude_said(mode, &["default", "acceptEdits", "bypassPermissions"])
}

fn codex_thread() -> Options {
    codex_in(&std::env::temp_dir())
}

fn claude_thread() -> Options {
    Options { cwd: std::env::temp_dir(), ..claude() }
}

const AGENTS: [Who; 2] = [
    Who { name: "Codex", agent: "codex", options: codex_thread, ids: ["read-only", "agent", "agent-full-access"], said: codex_says },
    Who { name: "Claude Code", agent: "claude", options: claude_thread, ids: ["default", "acceptEdits", "bypassPermissions"], said: claude_says },
];

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

/// The files `names` made in `folder`, each with words of its own, as the full paths that a window names them by.
fn made(folder: &Scratch, names: &[&str]) -> Vec<String> {
    let folder = folder.create();
    names
        .iter()
        .map(|name| {
            let path = folder.join(name);
            std::fs::write(&path, format!("the words of {name}\n")).expect("a file");
            path.to_string_lossy().into_owned()
        })
        .collect()
}

fn say_with(talk: &mut Talk, words: &str, files: &[String]) {
    talk.says(chat::Input::Say { text: words.into(), files: files.to_vec() });
}

/// What the Thread told its window waits, in the order of the strip, with the files of each.
fn told_waiting(told: &[chat::Event]) -> Waiting {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::User { text, queued: true, files } => Some((text.clone(), files.clone())),
            _ => None,
        })
        .collect()
}

/// What is kept in the folder `state` for the session `session` of the project folder `folder`, with the files of each.
fn kept(state: &Scratch, folder: &Path, session: &str, agent: &str) -> Waiting {
    read_queue_in(state.path(), &[Engine::queue_key_for(folder, session, agent, None)]).into_iter().map(|line| (line.text, line.files)).collect()
}

fn waiting(messages: &[(&str, &[String])]) -> Waiting {
    messages.iter().map(|(words, files)| (words.to_string(), files.to_vec())).collect()
}

/// The names of the files that each prompt that went to the agent carried, in the order they stood in it: a name is looked for in what each block holds, whichever way the block holds it.
fn files_sent(talk: &Talk, names: &[&str]) -> Vec<Vec<String>> {
    talk.sent
        .iter()
        .filter(|sent| sent["method"] == "session/prompt")
        .map(|sent| {
            let blocks = sent["params"]["prompt"].as_array().cloned().unwrap_or_default();
            blocks.iter().filter_map(|block| names.iter().find(|name| block.to_string().contains(*name)).map(|name| name.to_string())).collect()
        })
        .collect()
}

/// The sessions that the prompts that went to the agent were said to.
fn sessions_told(talk: &Talk) -> Vec<String> {
    talk.sent.iter().filter(|sent| sent["method"] == "session/prompt").map(|sent| sent["params"]["sessionId"].as_str().unwrap_or_default().to_string()).collect()
}

/// A Thread of `who` in the session `s1`, in the access `had`, that has had one turn, with the folder `state` for what it keeps.
fn thread_in(who: &Who, state: &Scratch, had: &str) -> Talk {
    let mut talk = Talk::new((who.options)());
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    up_with(&mut talk, comes_back());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": (who.said)(had)}));
    say(&mut talk, "hi");
    ends_turn(&mut talk, "end_turn");
    talk.heard();
    talk
}

/// The Thread is let go of and a message with files wakes it; the agent comes up in `now`, and refuses to be put back in what the Thread had, so that what waits is held.
fn held_by_a_wake(who: &Who, talk: &mut Talk, files: &[String]) {
    let [had, now, _] = who.ids;
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1, "{}: the agent is let go of", who.name);
    say_with(talk, "again", files);
    answers_load(talk, (who.said)(now));
    let asked = mode_asked(talk).expect("what the Thread had is asked of the agent again");
    assert_eq!(asked["params"]["value"], had, "{}: {asked}", who.name);
    agent_refuses(talk, &asked);
    let said = access_notes(&talk.heard());
    assert!(said.len() == 1 && said[0].1, "{}: it holds, and says so once: {said:?}", who.name);
}

/// The Thread of each agent is held at the access that it had, with two messages that wait with their files, and the person picks a wider one that the agent does not answer; the agent is begun again, `after_the_wait`
/// when the time that a change waits for its answer has gone by (the engine took the pick back itself), or else while the pick still waits.
fn restart_after_a_pick_that_nobody_answered(after_the_wait: bool) {
    for who in AGENTS {
        let [_, now, wider] = who.ids;
        let state = Scratch::new("held-files-restart");
        let folder = std::env::temp_dir();
        let files = Scratch::new("held-files-names");
        let [a, b, c] = <[String; 3]>::try_from(made(&files, &["a-first.txt", "b-second.txt", "c-third.txt"])).expect("three files");
        let at = format!("{}, after the wait: {after_the_wait}", who.name);
        let mut talk = thread_in(&who, &state, who.ids[0]);
        held_by_a_wake(&who, &mut talk, &[a.clone(), b.clone()]);
        say_with(&mut talk, "and this", &[c.clone()]);
        let both = waiting(&[("again", &[a.clone(), b.clone()]), ("and this", &[c.clone()])]);
        assert_eq!(talk.engine.queued_words(), ["again", "and this"], "{at}");
        assert_eq!(kept(&state, &folder, "s1", who.agent), both, "{at}: each is kept with its own files, in the order it was said");
        // The person picks an access wider than both, and the agent does not answer: what it was asked is what it was, and nothing goes.
        talk.says(chat::Input::Set { id: "mode".into(), value: wider.into() });
        let asked = mode_asked(&talk).expect("what the person picked is asked of the agent");
        assert_eq!(asked["params"]["value"], wider, "{at}: {asked}");
        let mut told = talk.heard();
        if after_the_wait {
            talk.later(CHANGE_WITHIN + Duration::from_secs(1));
            talk.ev(Ev::Tick);
            told.extend(talk.heard());
        }
        assert_eq!(prompts_sent(&talk), ["hi"], "{at}: {:?}", talk.sent_methods());
        // The agent is begun again, and the answer that was on its way from the program that was let go of comes after it: it is nobody's word now.
        talk.says(chat::Input::RestartAgent);
        told.extend(talk.heard());
        assert_eq!(talk.wakes.len(), 2, "{at}: the agent is begun again for the session");
        // The pick that no answer came for is said once, and the chip shows what the agent has: the Thread does not have the pick.
        let unanswered = notes(&told).into_iter().filter(|(text, _)| text.contains("did not change") && text.contains("no answer")).collect::<Vec<_>>();
        assert!(unanswered.len() == 1 && unanswered[0].1, "{at}: {told:?}");
        let chip = settings_told(&told).into_iter().find(|setting| setting.id == "mode").map(|setting| setting.current);
        assert_eq!(chip.as_deref(), Some(now), "{at}");
        agent_takes(&mut talk, &asked, (who.said)(wider));
        assert_eq!(prompts_sent(&talk), ["hi"], "{at}: an answer of the program that was let go of lets nothing go: {:?}", talk.sent_methods());
        answers_load(&mut talk, (who.said)(now));
        let told = talk.heard();
        assert!(told_waiting(&told).is_empty(), "{at}: what waits is not told again, so no row is shown twice: {told:?}");
        assert!(access_notes(&told).is_empty(), "{at}: the hold that was said stands, and is not said again: {told:?}");
        assert_eq!(prompts_sent(&talk), ["hi"], "{at}: the access that the Thread did not have is not given by a restart: {:?}", talk.sent_methods());
        let last = mode_asked(&talk).expect("the pick was asked");
        assert_eq!(last["id"], asked["id"], "{at}: the session that came is not asked for a pick that nobody answered: {:?}", talk.sent_methods());
        assert_eq!(talk.engine.queued_words(), ["again", "and this"], "{at}");
        assert_eq!(kept(&state, &folder, "s1", who.agent), both, "{at}: nothing of what waits was lost, reordered or changed in its files");
        // The person picks it again: that is the word, the agent has it, and what waited goes once, each message with its files, in the order it was said.
        talk.says(chat::Input::Set { id: "mode".into(), value: wider.into() });
        let again = mode_asked(&talk).expect("the pick is asked again");
        assert!(again["id"].as_u64() > asked["id"].as_u64(), "{at}: it is a request of its own: {again} after {asked}");
        assert_eq!(prompts_sent(&talk), ["hi"], "{at}: the pick is not the agent having it");
        agent_takes(&mut talk, &again, (who.said)(wider));
        assert_eq!(prompts_sent(&talk), ["hi", "again"], "{at}");
        ends_turn(&mut talk, "end_turn");
        assert_eq!(prompts_sent(&talk), ["hi", "again", "and this"], "{at}");
        // The answer of the program that was let go of comes once more, and so does the one to the pick: nothing is said a second time.
        agent_takes(&mut talk, &asked, (who.said)(wider));
        agent_takes(&mut talk, &again, (who.said)(wider));
        ends_turn(&mut talk, "end_turn");
        assert_eq!(prompts_sent(&talk), ["hi", "again", "and this"], "{at}: each went once: {:?}", talk.sent_methods());
        let names = ["a-first.txt", "b-second.txt", "c-third.txt"];
        assert_eq!(files_sent(&talk, &names), [vec![], vec!["a-first.txt".to_string(), "b-second.txt".to_string()], vec!["c-third.txt".to_string()]], "{at}: each with its own files, in order");
        assert_eq!(sessions_told(&talk), ["s1", "s1", "s1"], "{at}: all to the session that the Thread is in");
        assert!(talk.engine.queued_words().is_empty(), "{at}");
        assert!(kept(&state, &folder, "s1", who.agent).is_empty(), "{at}: nothing is kept to be given again");
    }
}

#[test]
fn a_restart_while_a_wider_pick_waits_for_its_answer_takes_the_pick_back_and_asks_the_new_session_for_none_of_it() {
    restart_after_a_pick_that_nobody_answered(false);
}

#[test]
fn a_restart_after_a_wider_pick_that_the_agent_never_answered_holds_what_waits_and_a_late_answer_lets_none_of_it_go() {
    restart_after_a_pick_that_nobody_answered(true);
}

#[test]
fn a_restart_while_a_wider_pick_waits_asks_the_new_session_for_what_the_thread_had_and_holds_what_is_said_after_it() {
    for who in AGENTS {
        let [had, now, wider] = who.ids;
        let state = Scratch::new("held-files-plain-restart");
        let folder = std::env::temp_dir();
        let files = Scratch::new("held-files-plain-restart-names");
        let [a] = <[String; 1]>::try_from(made(&files, &["a-first.txt"])).expect("a file");
        let at = who.name;
        let mut talk = thread_in(&who, &state, had);
        // The person widens the access of a Thread that has nothing waiting, and the agent has not answered when it is begun again.
        talk.says(chat::Input::Set { id: "mode".into(), value: wider.into() });
        let picked = mode_asked(&talk).expect("what the person picked is asked of the agent");
        assert_eq!(picked["params"]["value"], wider, "{at}: {picked}");
        talk.says(chat::Input::RestartAgent);
        let told = talk.heard();
        assert!(notes(&told).iter().any(|(text, bad)| *bad && text.contains("did not change") && text.contains("no answer")), "{at}: the pick is said not to have changed: {told:?}");
        // The session that comes is asked for what the Thread had, which is all that anybody confirmed, and not for the pick.
        answers_load(&mut talk, (who.said)(now));
        let again = mode_asked(&talk).expect("the new session is asked for an access");
        assert!(again["id"].as_u64() > picked["id"].as_u64(), "{at}: it is a request of its own: {again} after {picked}");
        assert_eq!(again["params"]["value"], had, "{at}: {again}");
        // The program that was let go of answers late: it is nobody's word, and no row, note or prompt comes of it.
        agent_takes(&mut talk, &picked, (who.said)(wider));
        let told = talk.heard();
        assert!(access_notes(&told).is_empty() && told_waiting(&told).is_empty(), "{at}: {told:?}");
        // The new session will not have what the Thread had: what is said next waits for the person, with its file, and nothing is sent in the access that the agent came up with.
        agent_refuses(&mut talk, &again);
        let said = access_notes(&talk.heard());
        assert!(said.len() == 1 && said[0].1, "{at}: it holds, and says so once: {said:?}");
        say_with(&mut talk, "next", &[a.clone()]);
        assert_eq!(prompts_sent(&talk), ["hi"], "{at}: {:?}", talk.sent_methods());
        assert_eq!(talk.engine.queued_words(), ["next"], "{at}");
        assert_eq!(kept(&state, &folder, "s1", who.agent), waiting(&[("next", &[a.clone()])]), "{at}");
    }
}

#[test]
fn a_restart_while_the_access_holds_what_waits_keeps_it_with_its_files_and_the_message_that_is_pressed_goes_once() {
    for who in AGENTS {
        let [_, now, _] = who.ids;
        let state = Scratch::new("held-files-send-now");
        let folder = std::env::temp_dir();
        let files = Scratch::new("held-files-send-now-names");
        let [a, b, c] = <[String; 3]>::try_from(made(&files, &["a-first.txt", "b-second.txt", "c-third.txt"])).expect("three files");
        let at = who.name;
        let mut talk = thread_in(&who, &state, who.ids[0]);
        held_by_a_wake(&who, &mut talk, &[a.clone(), b.clone()]);
        say_with(&mut talk, "and this", &[c.clone()]);
        // The row of that message is told when it is said, once, with its own file. What each begin again of the agent is held to below is that it tells no row of what waits a second time, and the first telling is not that.
        assert_eq!(told_waiting(&talk.heard()), waiting(&[("and this", &[c.clone()])]), "{at}: it is shown waiting once, as it was said");
        let both = waiting(&[("again", &[a.clone(), b.clone()]), ("and this", &[c.clone()])]);
        // The agent is begun again twice while the access holds: the second press is the person's retry, and each brings the agent up in the wider access again, with the hold standing.
        for round in 1..=2usize {
            talk.says(chat::Input::RestartAgent);
            assert_eq!(talk.wakes.len(), round + 1, "{at}, round {round}: the agent is begun again");
            answers_load(&mut talk, (who.said)(now));
            let told = talk.heard();
            assert!(told_waiting(&told).is_empty() && access_notes(&told).is_empty(), "{at}, round {round}: nothing is told again: {told:?}");
            assert_eq!(prompts_sent(&talk), ["hi"], "{at}, round {round}: nothing is sent on the person's behalf: {:?}", talk.sent_methods());
            assert_eq!(talk.engine.queued_words(), ["again", "and this"], "{at}, round {round}");
            assert_eq!(kept(&state, &folder, "s1", who.agent), both, "{at}, round {round}");
        }
        // Send now on the second message is the person's word for the access and for that message: it goes first, once, and the one in front of it follows the turn.
        talk.says(chat::Input::SendNow { at: 1, text: "and this".into() });
        assert_eq!(prompts_sent(&talk), ["hi", "and this"], "{at}: {:?}", talk.sent_methods());
        ends_turn(&mut talk, "end_turn");
        assert_eq!(prompts_sent(&talk), ["hi", "and this", "again"], "{at}");
        ends_turn(&mut talk, "end_turn");
        assert_eq!(prompts_sent(&talk), ["hi", "and this", "again"], "{at}: each went once");
        let names = ["a-first.txt", "b-second.txt", "c-third.txt"];
        assert_eq!(files_sent(&talk, &names), [vec![], vec!["c-third.txt".to_string()], vec!["a-first.txt".to_string(), "b-second.txt".to_string()]], "{at}: each with its own files, in order");
        assert_eq!(sessions_told(&talk), ["s1", "s1", "s1"], "{at}");
        assert!(kept(&state, &folder, "s1", who.agent).is_empty(), "{at}");
    }
}

/// The Thread `options` goes back to the session `s1` as a return to an agent that was in it (`--held`): the agent opens it with the capabilities `capabilities`, and answers with `said`.
fn held_return(state: &Scratch, capabilities: Value, said: Value) -> Talk {
    // The word that says it is read by the engine that is made next: nothing is parsed between this and `Talk::new`.
    let line = parse_args(&words("--resume s1 --held -- /opt/fake/agent --acp"), true, false, 80).expect("the line of a return");
    let mut talk = Talk::new(Options { resume: line.resume, ..codex_in(&std::env::temp_dir()) });
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    up_with(&mut talk, capabilities);
    let asked = talk.sent.last().expect("the session is asked for").clone();
    assert!(matches!(asked["method"].as_str(), Some("session/load" | "session/resume")), "the session that the Thread had is asked for: {asked}");
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"], "result": said}));
    talk
}

#[test]
fn a_return_that_the_window_holds_every_row_of_and_that_the_agent_opens_is_given_nothing_of_what_waited() {
    let ways = [("loads it", comes_back()), ("goes on from it", json!({"loadSession": true, "sessionCapabilities": {"resume": {}}}))];
    for (how, capabilities) in ways {
        // The Thread had the access that the agent has now, and then a narrower one, which holds what waits until the person has said so.
        for (had, holds) in [("agent", false), ("read-only", true)] {
            let at = format!("{how}, held: {holds}");
            let state = Scratch::new("held-opens");
            let folder = std::env::temp_dir();
            let files = Scratch::new("held-opens-names");
            let [a, b] = <[String; 2]>::try_from(made(&files, &["a-first.txt", "b-second.txt"])).expect("two files");
            // What waited in the session when the Thread was let go of is in the field of the Thread that took its place, and the list that the old agent kept stays as it was.
            let mut before = Talk::new(codex_in(&folder));
            before.engine.queue_folder = Some(state.path().to_path_buf());
            up_with(&mut before, comes_back());
            before.hears(json!({"jsonrpc": "2.0", "id": 2, "result": said_in(had, &[])}));
            say(&mut before, "the turn");
            say_with(&mut before, "first", &[a.clone()]);
            say_with(&mut before, "second", &[b.clone()]);
            drop(before);
            let left = waiting(&[("first", &[a.clone()]), ("second", &[b.clone()])]);
            assert_eq!(kept(&state, &folder, "s1", "codex"), left, "{at}");
            let mut talk = held_return(&state, capabilities.clone(), said_in("agent", &[]));
            let told = talk.heard();
            assert!(told_waiting(&told).is_empty(), "{at}: what waited was put back in the field, and is not told again: {told:?}");
            assert!(talk.engine.queued_words().is_empty(), "{at}: {:?}", talk.engine.queued_words());
            assert_eq!(access_notes(&told).len(), usize::from(holds), "{at}: {told:?}");
            // What the window says first to the session, to tell it what was said before, is the only thing that goes, and only by the person's word where the access holds.
            say(&mut talk, "what was said before");
            if holds {
                assert!(prompts_sent(&talk).is_empty(), "{at}: {:?}", talk.sent_methods());
                assert_eq!(talk.engine.queued_words(), ["what was said before"], "{at}");
                talk.says(chat::Input::SendNow { at: 0, text: "what was said before".into() });
            }
            assert_eq!(prompts_sent(&talk), ["what was said before"], "{at}: nothing that the field has is said twice: {:?}", talk.sent_methods());
            ends_turn(&mut talk, "end_turn");
            assert_eq!(prompts_sent(&talk), ["what was said before"], "{at}");
            assert!(talk.engine.queued_words().is_empty(), "{at}");
        }
    }
}
