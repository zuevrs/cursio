//! A Hermes Agent that syncs the dependencies of a data root that has none (a new one, the first run after `hermes update`) does it BEFORE it answers `initialize`, and says so on its error output
//! (`hermes: preparing dependencies for this data root...`; SEEN on 0.23.2 as 20 to 82 s with nothing else said, and read in `hermes_cli/venv_sync.py` of 0.23.6). The Thread counts those seconds as it
//! counts the first install of an adapter (`Event::Preparing`, `adapters::preparing_line`), from the first such line to the answer, and the window takes no row for it. A line of another kind, the same
//! words from another agent, and a line that comes after the handshake count nothing. No Hermes runs: the lines are those that its source prints.

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::VendorId;

const SYNC_LINE: &str = "hermes: preparing dependencies for this data root...";

/// What the Thread was told of the seconds that go by while the agent gets itself ready, in the order it was told.
fn preparing_told(talk: &Talk) -> Vec<(String, u32)> {
    talk.chat.iter().filter_map(|event| if let chat::Event::Preparing { who, secs } = event { Some((who.clone(), *secs)) } else { None }).collect()
}

/// A Thread of `vendor` that was started and has heard `lines` on its error output.
fn started_and_told(vendor: VendorId, lines: &[&str]) -> Talk {
    let mut talk = Talk::new(thread_of(vendor));
    talk.ev(Ev::Start);
    for line in lines {
        talk.ev(Ev::Log(line.to_string()));
    }
    talk
}

/// The clock goes on by `by` and the engine is ticked once.
fn tick_after(talk: &mut Talk, by: Duration) {
    talk.later(by);
    talk.ev(Ev::Tick);
}

#[test]
fn a_hermes_that_says_it_is_preparing_is_counted_to_the_thread_once_for_each_second() {
    let name = VendorId::Hermes.spec().display_name.to_string();
    let mut talk = started_and_told(VendorId::Hermes, &[SYNC_LINE]);
    talk.ev(Ev::Tick);
    talk.ev(Ev::Tick);
    assert_eq!(preparing_told(&talk), [(name.clone(), 0)], "told as soon as the agent says it, and once for the second that it is");
    tick_after(&mut talk, Duration::from_secs(1));
    tick_after(&mut talk, Duration::from_secs(4));
    assert_eq!(preparing_told(&talk), [(name.clone(), 0), (name.clone(), 1), (name, 5)], "a second at a time, and a second that no tick came in is not made up");
}

#[test]
fn the_window_holds_the_count_as_the_line_of_an_install_and_takes_no_row_for_it() {
    let name = VendorId::Hermes.spec().display_name.to_string();
    let mut talk = started_and_told(VendorId::Hermes, &[SYNC_LINE]);
    tick_after(&mut talk, Duration::from_secs(7));
    // The window that heard all of it, and the one that heard all but the count: the same rows.
    let (mut with, mut without) = (chat::ChatLog::default(), chat::ChatLog::default());
    for event in &talk.chat {
        with.apply(event.clone());
        if !matches!(event, chat::Event::Preparing { .. }) {
            without.apply(event.clone());
        }
    }
    assert_eq!(with.preparing, Some((name, 7)));
    assert_eq!(with.items.len(), without.items.len(), "the count is no row of the Thread: {:?}", with.items);
}

#[test]
fn nothing_is_counted_for_a_hermes_that_says_nothing_of_the_kind() {
    let mut talk = started_and_told(VendorId::Hermes, &["Loading plugins", "preparing dependencies for something else", "  warning: hermes: preparing dependencies is not at the head"]);
    for _ in 0..6 {
        tick_after(&mut talk, Duration::from_secs(2));
    }
    assert!(preparing_told(&talk).is_empty(), "{:?}", talk.chat);
}

#[test]
fn the_other_lines_of_the_launcher_that_say_a_sync_are_counted_too() {
    for line in ["hermes: completing source-update dependencies...", "hermes: finishing an interrupted source update...", "hermes: preparing dependencies for this update..."] {
        let mut talk = started_and_told(VendorId::Hermes, &[line]);
        tick_after(&mut talk, Duration::from_secs(3));
        assert_eq!(preparing_told(&talk).last().map(|(_, secs)| *secs), Some(3), "{line}");
    }
}

#[test]
fn the_same_words_from_another_agent_are_no_count() {
    for vendor in [VendorId::Claude, VendorId::Codex, VendorId::OpenCode] {
        let mut talk = started_and_told(vendor, &[SYNC_LINE]);
        tick_after(&mut talk, Duration::from_secs(5));
        assert!(preparing_told(&talk).is_empty(), "{}", vendor.spec().display_name);
    }
}

#[test]
fn the_count_ends_when_the_agent_answers_and_a_line_after_the_handshake_starts_none() {
    let mut talk = started_and_told(VendorId::Hermes, &[SYNC_LINE]);
    tick_after(&mut talk, Duration::from_secs(2));
    let told_before = preparing_told(&talk).len();
    assert!(told_before >= 1);
    let answer = json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": {
        "protocolVersion": 1, "agentInfo": {"name": "hermes-agent", "version": "0.23.6"}, "agentCapabilities": {"loadSession": true}, "authMethods": [],
    }});
    talk.hears(answer);
    tick_after(&mut talk, Duration::from_secs(3));
    talk.ev(Ev::Log(SYNC_LINE.to_string()));
    tick_after(&mut talk, Duration::from_secs(3));
    assert_eq!(preparing_told(&talk).len(), told_before, "once `initialize` is answered nothing is counted, and the same line later is not a start");
    // The log that a window keeps drops the count with the answer, as it drops that of an install.
    let mut log = chat::ChatLog::default();
    for event in &talk.chat {
        log.apply(event.clone());
    }
    assert_eq!(log.preparing, None);
}

#[test]
fn a_connection_that_is_made_again_counts_from_its_own_first_line() {
    let name = VendorId::Hermes.spec().display_name.to_string();
    let mut talk = started_and_told(VendorId::Hermes, &[SYNC_LINE]);
    tick_after(&mut talk, Duration::from_secs(20));
    assert_eq!(preparing_told(&talk).last(), Some(&(name.clone(), 20)));
    // The handshake is begun again (as a start that ended before it answered is made again) and the program says its line again.
    talk.ev(Ev::Start);
    talk.ev(Ev::Log(SYNC_LINE.to_string()));
    tick_after(&mut talk, Duration::from_secs(2));
    assert_eq!(preparing_told(&talk).last(), Some(&(name, 2)), "the seconds of the first connection are not carried over to the second");
}
