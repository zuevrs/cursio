//! The first start of an adapter that `npx` fetches (build226): the wait that nobody saw. A card's adapter is put on the computer by Cursio itself and the Thread
//! says its seconds while that goes on (`direct::prepare`); but where the line goes through `npx` as it was given (Cursio has no folder of its own to start it from)
//! the first start fetches the package inside the wait for `initialize`, which can take a minute on a slow link, and the Thread said `Starting NAME...` and nothing
//! else. From the third second the Thread now says what it waits for, in the words of the install (`adapters::preparing_line`, one place for them), and the line is
//! gone when the agent answers. The clock is `Talk::later`: nothing here waits, except the one test that runs a stand-in that is slow to answer.

use super::drive::{Drive, drive, script};
use super::warm::ANSWER;
use super::*;
use crate::adapters;

/// The Thread of the agent whose adapter is `adapter`, as the window starts it: the card's own line, named as the card names it.
fn thread_of(adapter: &adapters::Adapter) -> Options {
    let line = crate::vendors::VendorId::ALL
        .iter()
        .map(|id| id.spec())
        .find(|spec| spec.key == adapter.name)
        .and_then(|spec| spec.default_acp_command)
        .expect("a card that has a line");
    let command = line.split_whitespace().map(str::to_string).collect();
    // A folder that is there, for the one test that starts a process in it.
    Options { command, name: Some(adapter.display.to_string()), cwd: std::env::temp_dir(), ..chatty() }
}

/// The adapter of the card of Claude Code, whose line pins a version.
fn claude() -> adapters::Adapter {
    adapters::known().into_iter().find(|adapter| adapter.name == "claude").expect("the card of Claude Code")
}

/// What the Thread was told of the seconds that go by while the agent is got ready, in the order it was told.
fn preparing_told(talk: &Talk) -> Vec<(String, u32)> {
    talk.chat.iter().filter_map(|event| if let chat::Event::Preparing { who, secs } = event { Some((who.clone(), *secs)) } else { None }).collect()
}

/// What a window that heard all of it holds: the log that the Thread is drawn from.
fn window_of(talk: &Talk) -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    for event in &talk.chat {
        log.apply(event.clone());
    }
    log
}

/// A start in which the agent has said nothing for `secs` whole seconds and a half, looked at once: the engine is told, or not, that the line goes through `npx`.
fn silent_for(options: Options, by_npx: bool, secs: u64) -> Talk {
    let mut talk = Talk::new(options);
    if by_npx {
        talk.engine.starts_by_npx();
    }
    talk.ev(Ev::Start);
    talk.later(Duration::from_millis(secs * 1000 + 500));
    talk.ev(Ev::Tick);
    talk
}

#[test]
fn every_agent_that_npx_fetches_is_told_to_the_thread_in_the_words_of_its_install_from_the_third_second() {
    let all = adapters::known();
    assert!(all.len() >= 3, "the cards that start through a package: {:?}", all.iter().map(|adapter| adapter.name).collect::<Vec<_>>());
    let mut told_for = 0;
    for adapter in all {
        // Inside the first two seconds, which `npx` takes when it has the package already: nothing.
        let early = silent_for(thread_of(&adapter), true, 2);
        assert!(preparing_told(&early).is_empty(), "{}: {:?}", adapter.name, early.chat);
        let talk = silent_for(thread_of(&adapter), true, 3);
        let told = preparing_told(&talk);
        if adapter.pin.is_none() {
            // A line that follows the newest asks the registry at every start: `first time only` is not true of it.
            assert!(told.is_empty(), "{}: {:?}", adapter.name, talk.chat);
            continue;
        }
        assert_eq!(told, [(adapter.display.to_string(), 3)], "{}: {:?}", adapter.name, talk.chat);
        // The window draws the install's own line for the agent by its own name, and takes no row for it.
        let log = window_of(&talk);
        assert_eq!(log.preparing, Some((adapter.display.to_string(), 3)), "{}", adapter.name);
        let line = adapters::preparing_line(&log.preparing.expect("the count").0, 3);
        assert_eq!(line, format!("Getting {} ready (first time only)\u{2026} 3s", adapter.display), "{}", adapter.name);
        assert!(!talk.chat.iter().any(|event| matches!(event, chat::Event::Note { .. } | chat::Event::Over)), "{}: {:?}", adapter.name, talk.chat);
        told_for += 1;
    }
    assert!(told_for >= 2, "at least Claude Code and Codex are pinned and are told");
}

#[test]
fn an_adapter_that_cursio_put_on_the_computer_is_told_by_its_own_install_and_never_by_the_wait_for_the_first_answer() {
    for adapter in adapters::known() {
        let mut talk = Talk::new(thread_of(&adapter));
        talk.ev(Ev::Start);
        for _ in 0..8 {
            talk.later(Duration::from_secs(1));
            talk.ev(Ev::Tick);
        }
        assert!(preparing_told(&talk).is_empty(), "{}: {:?}", adapter.name, talk.chat);
    }
}

#[test]
fn the_line_counts_the_seconds_once_each_and_is_gone_when_the_agent_answers() {
    let adapter = claude();
    let mut talk = silent_for(thread_of(&adapter), true, 3);
    talk.ev(Ev::Tick);
    talk.later(Duration::from_secs(1));
    talk.ev(Ev::Tick);
    let who = adapter.display.to_string();
    assert_eq!(preparing_told(&talk), [(who.clone(), 3), (who.clone(), 4)], "{:?}", talk.chat);
    assert_eq!(window_of(&talk).preparing, Some((who.clone(), 4)));
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "claude"}, "agentCapabilities": {}, "authMethods": []}}));
    assert_eq!(window_of(&talk).preparing, None, "the answer takes the line away: {:?}", talk.chat);
    let told = preparing_told(&talk).len();
    talk.later(Duration::from_secs(30));
    talk.ev(Ev::Tick);
    assert_eq!(preparing_told(&talk).len(), told, "{:?}", talk.chat);
}

/// An agent that takes four seconds to answer `initialize`, as a package that `npx` has to fetch does, and then answers it.
fn slow_to_answer() -> String {
    format!("IFS= read -r first || exit 1\nsleep 4\nprintf '%s\\n' '{ANSWER}'\nwhile IFS= read -r line; do :; done\n")
}

/// The same with a real process that answers after four seconds, through a real engine given a tick every quarter of a second, as the program of a Thread gives it: the
/// third second is told, nothing is told before it, and nothing once the agent has answered (the line that asks for a session comes after the answer).
#[test]
fn a_stand_in_that_answers_after_four_seconds_has_the_wait_said_from_the_third_and_not_after_the_answer() {
    let adapter = claude();
    let run = script("fetches", &slow_to_answer());
    let said = drive(thread_of(&adapter), Drive { run: Some(run.clone()), ticks: true, quiet: Some(Duration::from_secs(8)), by_npx: true, until: Some("session/new"), ..Drive::default() });
    let told = |line: &String| line.contains("Preparing");
    let who = format!("who: {:?}", adapter.display);
    assert!(said.iter().any(|line| told(line) && line.contains(&who) && line.contains("secs: 3")), "the third second is told: {said:?}");
    assert!(!said.iter().any(|line| told(line) && ["secs: 0", "secs: 1", "secs: 2"].iter().any(|early| line.contains(early))), "{said:?}");
    let asked_for_a_session = said.iter().position(|line| line.starts_with("to the agent:") && line.contains("session/new")).expect("the agent answered and a session was asked for");
    assert!(said.iter().rposition(told) < Some(asked_for_a_session), "nothing is told of the wait once the agent has answered: {said:?}");
    let _ = std::fs::remove_file(&run[1]);
}
