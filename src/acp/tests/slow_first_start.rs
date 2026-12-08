//! A first start that takes minutes: dsh in a home that is new (60.7 s to answer `initialize`, then 2.1 s) and Hermes Agent syncing the dependencies of a data root that has none (10.5 minutes of wall time, with two lines on its
//! error output, the header and the step). The card says so (`initialize_within_secs`), and the wait is not ended at the card's number for an agent whose program is still there and shows a sign of life: it said it is getting itself ready, or
//! printed a line within the last minute (`Engine::start_goes_on`), to a quarter of an hour. What it is told when the wait ends is what is true of it, not a question about the protocol (`Engine::slow_start_words`); an agent that ended is told by its end, and an agent
//! whose card says nothing of a long start keeps the question. The clock is the engine's own and is stepped (`Talk::later`), so nothing here waits, and no agent runs: the stand-in is the lines that `Ev::Log` hears.

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::VendorId;

const SYNC_LINE: &str = "hermes: preparing dependencies for this data root...";
const START: &str = "the agent did not answer when Cursio started it";

/// The error output of a real Hermes 0.23.2 started in a new data root with no network (its proxy was dead), as it printed it and in its order: the header of the sync, the step, the failure of the step with the last lines of what
/// the install said, the launcher's own words, and the last line, after which the program ended with exit code 1. The folders in it are made up.
const CUT_SYNC: [&str; 22] = [
    "hermes: preparing dependencies for this data root (the checkout's updates belong to /Users/someone/.hermes)...",
    "  \u{2192} Installing Python dependencies\u{2026}",
    "  \u{2717} Installing Python dependencies failed; last 10 lines of output:",
    "         Building hermes-agent @ file:///private/tmp/probe/home/.hermes/installs/aa/environments/bb/workspace",
    "      error: Failed to download `python-dateutil==2.9.0.post0`",
    "        cause: Request failed after 3 retries in 4.3s",
    "        cause: Failed to fetch: https://files.pythonhosted.org/packages/ec/57/python_dateutil-2.9.0.post0-py2.py3-none-any.whl",
    "        cause: error sending request for url (https://files.pythonhosted.org/packages/ec/57/python_dateutil-2.9.0.post0-py2.py3-none-any.whl)",
    "        cause: client error (Connect)",
    "        cause: tunnel error: failed to create underlying connection",
    "        cause: tcp connect error",
    "        cause: Connection refused (os error 61)",
    "      hint: `python-dateutil` (v2.9.0.post0) was included because `hermes-agent` (v0.0.0) depends on `croniter` (v6.2.4) which depends on `python-dateutil`",
    "hermes: source-update completion failed: venv: uv sync exited 2: python_dateutil-2.9.0.post0-py2.py3-none-any.whl",
    "  cause: error sending request for url (https://files.pythonhosted.org/packages/ec/57/python_dateutil-2.9.0.post0-py2.py3-none-any.whl)",
    "  cause: client error (Connect)",
    "  cause: tunnel error: failed to create underlying connection",
    "  cause: tcp connect error",
    "  cause: Connection refused (os error 61)",
    "",
    "hint: `python-dateutil` (v2.9.0.post0) was included because `hermes-agent` (v0.0.0) depends on `croniter` (v6.2.4) which depends on `python-dateutil` \u{2014} retry, or run `hermes pm doctor`; running with the previous dependencies \u{2014} run `hermes update` to finish it",
    "hermes: no dependency environment is committed for this install; run `hermes pm repair`",
];

fn initialized(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": 1, "agentInfo": {"name": "stand-in"}, "agentCapabilities": {}, "authMethods": []}})
}

/// The red notes of the Thread, in the order they came: what it was told went wrong.
fn red(talk: &Talk) -> Vec<String> {
    talk.chat.iter().filter_map(|event| if let chat::Event::Note { text, bad: true } = event { Some(text.clone()) } else { None }).collect()
}

/// A Thread of `vendor` that was started and has heard `lines` on its error output.
fn started(vendor: VendorId, lines: &[&str]) -> Talk {
    let mut talk = Talk::new(thread_of(vendor));
    talk.ev(Ev::Start);
    for line in lines {
        talk.ev(Ev::Log(line.to_string()));
    }
    talk
}

/// The clock goes on a second at a time, as the program's own ticking moves it while a start is counted, until `to` seconds have gone by or the Thread has ended; the agent prints `line` on its error output every `every` seconds
/// (the first time at once), and none where `every` is 0.
fn go_on(talk: &mut Talk, to: u64, every: u64, line: &str) {
    let mut next = talk.now;
    while talk.exit.is_none() && talk.now < Duration::from_secs(to) {
        if every > 0 && talk.now >= next {
            talk.ev(Ev::Log(line.to_string()));
            next = talk.now + Duration::from_secs(every);
        }
        talk.later(Duration::from_secs(1));
        talk.ev(Ev::Tick);
    }
}

fn up(talk: &mut Talk) {
    talk.hears(initialized(1));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "the answer was heard and the session was asked for: {}", talk.plain());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert!(talk.chat.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "the Thread is up: {:?}", talk.chat);
}

#[test]
fn a_dsh_whose_first_start_in_a_new_home_takes_a_minute_is_waited_for_and_comes_up() {
    let card = VendorId::Dsh.spec();
    assert_eq!(card.typical_start_secs, 60, "the first start answered after 60.7 s on a quiet Mac");
    assert_eq!(card.initialize_within_secs, Some(120), "twice the longest time that was measured quiet");
    let mut talk = started(VendorId::Dsh, &[]);
    go_on(&mut talk, 29, 0, "");
    assert!(!talk.plain().contains("still starting"), "inside the 30 s of every program nothing is said: {}", talk.plain());
    go_on(&mut talk, 61, 0, "");
    assert_eq!(talk.exit, None, "it was not given up on at 30 s, where it was: {}", talk.plain());
    assert!(talk.plain().contains("still starting `dsh`"), "the screen says that it is going on: {}", talk.plain());
    assert!(red(&talk).is_empty(), "{:?}", talk.chat);
    up(&mut talk);
}

#[test]
fn an_agent_that_ended_is_told_by_its_end_and_a_slow_card_asks_no_question() {
    for (vendor, lines) in [(VendorId::Hermes, vec![SYNC_LINE]), (VendorId::Dsh, vec!["error: --profile <name> is required"])] {
        let who = vendor.spec().display_name;
        let mut talk = started(vendor, &lines);
        go_on(&mut talk, 40, 0, "");
        talk.ev(Ev::Gone(Some(1)));
        assert_eq!(talk.exit, Some(1), "{who}");
        let words = red(&talk);
        assert_eq!(words, [format!("the agent ended (exit code 1); the first it printed was: {}", lines[0])], "{who}: what the program did and printed first, as for every agent");
        assert!(!words[0].contains("does it speak") && !words[0].contains("did not answer"), "{who}: it is not asked whether it speaks the protocol, and it answered nothing because it was gone: {words:?}");
    }
}

#[test]
fn an_agent_that_is_still_there_and_has_printed_nothing_is_told_to_be_slow_at_the_number_of_its_card_and_not_asked_about_the_protocol() {
    for (vendor, within) in [(VendorId::Dsh, 120), (VendorId::Hermes, 120)] {
        let who = vendor.spec().display_name;
        assert_eq!(vendor.spec().initialize_within_secs, Some(within), "{who}");
        let mut talk = started(vendor, &[]);
        go_on(&mut talk, within - 2, 0, "");
        assert_eq!(talk.exit, None, "{who}: inside the number of its card: {}", talk.plain());
        go_on(&mut talk, within + 2, 0, "");
        assert_eq!(talk.exit, Some(1), "{who}: past it, and nothing was heard of it: {}", talk.plain());
        let words = red(&talk);
        assert_eq!(words.len(), 1, "{who}: {:?}", talk.chat);
        assert!(words[0].starts_with(&format!("{START}, after ")), "{who}: the words that the Thread reads a start that was given up on by: {words:?}");
        assert!(words[0].ends_with(": its first start can take minutes, a later one is quick, and it had printed nothing"), "{who}: {words:?}");
        assert!(!words[0].contains("does it speak"), "{who}: {words:?}");
        assert!(crate::thread_states::is_start_timeout(&words[0]), "{who}: the Thread says one sentence of its own for it");
        assert_eq!(crate::thread_states::plain_error(&words[0]).line, crate::thread_states::words::DID_NOT_START, "{who}");
    }
    // An agent whose card says nothing of a long start is asked the question that is true of every agent, at its 30 s.
    let mut talk = Talk::new(Options { command: vec!["/opt/fake/agent".into(), "--acp".into()], ..chatty() });
    talk.ev(Ev::Start);
    go_on(&mut talk, 32, 0, "");
    assert_eq!(red(&talk), [format!("{START}: does it speak the Agent Client Protocol?")]);
}

#[test]
fn an_agent_that_keeps_printing_is_waited_for_past_the_number_of_its_card_to_a_quarter_of_an_hour_and_comes_up_when_it_answers() {
    // dsh, with a line every 30 s: alive at 130 s, 5 minutes and 14 minutes, and given up on past 15 with what it last printed.
    let mut talk = started(VendorId::Dsh, &[]);
    go_on(&mut talk, 130, 30, "loading the runtime");
    assert_eq!(talk.exit, None, "past 120 s, with a line a few seconds old: {}", talk.plain());
    go_on(&mut talk, 300, 30, "loading the runtime");
    go_on(&mut talk, 14 * 60, 30, "loading the runtime");
    assert_eq!(talk.exit, None, "{}", talk.plain());
    go_on(&mut talk, 16 * 60, 30, "loading the runtime");
    assert_eq!(talk.exit, Some(1), "the quarter of an hour is the end of it: {}", talk.plain());
    let words = red(&talk);
    assert_eq!(words.len(), 1, "{:?}", talk.chat);
    assert!(words[0].starts_with(&format!("{START}, after 15m: its first start can take minutes, a later one is quick, and it had not finished; the last it printed was: loading")), "{words:?}");
    // Hermes Agent, with a line every 30 s, answers at 400 s, which is past its 120: the Thread is up.
    let mut late = started(VendorId::Hermes, &[]);
    go_on(&mut late, 400, 30, "hermes: still installing");
    assert_eq!(late.exit, None, "{}", late.plain());
    up(&mut late);
}

#[test]
fn a_fresh_data_root_that_answers_after_two_minutes_with_one_line_of_preparing_and_silence_is_waited_for_and_comes_up() {
    // The real run of 2026-12-08 on a busy Mac: the first line, `hermes: preparing dependencies...`, and then nothing, until `initialize` was answered after 126.8 s. The engine gave
    // up on it at 120.4 s then, with the card's number and no word of the line; now the line says what it is doing and the wait goes on to the answer.
    let mut talk = started(VendorId::Hermes, &["hermes: preparing dependencies..."]);
    go_on(&mut talk, 121, 0, "");
    assert_eq!(talk.exit, None, "past 120.4 s with only that line: {}", talk.plain());
    assert!(red(&talk).is_empty(), "nothing is said to have gone wrong: {:?}", talk.chat);
    go_on(&mut talk, 126, 0, "");
    talk.later(Duration::from_millis(800));
    up(&mut talk);
    assert_eq!(talk.exit, None, "{}", talk.plain());
    assert!(red(&talk).is_empty(), "{:?}", talk.chat);
}

#[test]
fn a_line_older_than_a_minute_is_no_sign_of_life_and_one_that_the_agent_said_about_getting_itself_ready_is_one_for_as_long_as_the_wait_goes_on() {
    // dsh printed one line at the start and nothing for two minutes: given up on at the number of its card, with the line.
    let mut talk = started(VendorId::Dsh, &["booting the runtime"]);
    go_on(&mut talk, 125, 0, "");
    assert_eq!(talk.exit, Some(1), "{}", talk.plain());
    let words = red(&talk);
    assert!(words[0].ends_with("and it had not finished; the last it printed was: booting the runtime"), "{words:?}");
    // Hermes Agent says that it is getting itself ready, once, and nothing after it for 14 minutes: still there, as it was in the probes (no answer in 240 s twice, then one after 151 s, and 331 s at a load of 10).
    let mut talk = started(VendorId::Hermes, &[SYNC_LINE]);
    go_on(&mut talk, 14 * 60, 0, "");
    assert_eq!(talk.exit, None, "{}", talk.plain());
    go_on(&mut talk, 16 * 60, 0, "");
    assert_eq!(talk.exit, Some(1), "{}", talk.plain());
    let words = red(&talk);
    assert_eq!(words.len(), 1, "{:?}", talk.chat);
    assert!(
        words[0].starts_with(&format!("{START}, after 15m: it was still getting itself ready, and starting it again picks up where it stopped; the last it printed was: {SYNC_LINE}")),
        "{words:?}"
    );
    assert!(!words[0].contains("does it speak"), "{words:?}");
}

#[test]
fn the_screen_says_once_for_each_minute_that_the_start_goes_on_how_long_it_has_been_and_the_last_line_cut_at_a_whole_character() {
    let mut talk = started(VendorId::Hermes, &[SYNC_LINE]);
    go_on(&mut talk, 125, 0, "");
    let screen = talk.plain();
    assert_eq!(screen.matches("still starting `hermes`: 1m so far").count(), 1, "{screen}");
    assert_eq!(screen.matches("still starting `hermes`: 2m so far").count(), 1, "{screen}");
    assert_eq!(screen.matches(&format!("the last it printed was: {SYNC_LINE}")).count(), 2, "{screen}");
    assert_eq!(screen.matches("a first start can take minutes").count(), 1, "the 30 s line is said once: {screen}");
    // A line that is long and made of flags (two characters each) is cut where a flag ends, never in the middle of one.
    let flags = "\u{1f1f7}\u{1f1fa}".repeat(100);
    let mut talk = started(VendorId::Hermes, &[]);
    talk.ev(Ev::Log(flags));
    go_on(&mut talk, 65, 0, "");
    let screen = talk.plain();
    let said = screen.split_once("the last it printed was: ").map(|(_, rest)| rest.lines().next().unwrap_or_default().to_string()).unwrap_or_default();
    let kept = said.trim_end_matches('\u{2026}');
    assert!(said.ends_with('\u{2026}') && !kept.is_empty(), "{screen}");
    assert_eq!(kept.chars().count() % 2, 0, "whole flags only: {kept:?}");
    assert!(kept.chars().count() <= 120, "{kept:?}");
}

#[test]
fn a_busy_computers_factor_does_not_take_a_slow_start_past_a_quarter_of_an_hour() {
    // Hermes Agent's 120 s times the factor of 4 that a computer at its busiest gives is 8 minutes for a start that is silent; one that goes on (a line every 30 s) is given up on at the quarter of an hour, and the factor does not lengthen that.
    let mut talk = Talk::new(Options { start_factor: 4, ..thread_of(VendorId::Hermes) });
    talk.ev(Ev::Start);
    go_on(&mut talk, 14 * 60, 30, "hermes: still installing");
    assert_eq!(talk.exit, None, "{}", talk.plain());
    go_on(&mut talk, 17 * 60, 30, "hermes: still installing");
    assert_eq!(talk.exit, Some(1), "{}", talk.plain());
    assert!(red(&talk)[0].contains("after 15m"), "{:?}", red(&talk));
}

#[test]
fn the_step_line_of_a_sync_counts_as_getting_ready_and_the_line_of_its_failure_does_not() {
    let card = VendorId::Hermes.spec();
    let says = |line: &str| card.acp_quirks.says_it_is_preparing(line);
    assert!(says(CUT_SYNC[0]), "the line that opens the sync");
    assert!(says(CUT_SYNC[1]), "the step, which says it is installing: {:?}", CUT_SYNC[1]);
    assert!(!says(CUT_SYNC[2]) && !says(CUT_SYNC[21]), "its failure and the last line are the end of the sync and not its progress");
    // A start whose first word is the step alone is counted to the Thread all the same, and waited for past the number of the card.
    let mut talk = started(VendorId::Hermes, &[CUT_SYNC[1]]);
    go_on(&mut talk, 14 * 60, 0, "");
    assert_eq!(talk.exit, None, "{}", talk.plain());
    assert!(talk.chat.iter().any(|event| matches!(event, chat::Event::Preparing { .. })), "the Thread counts the seconds: {:?}", talk.chat);
}

#[test]
fn a_hermes_whose_sync_was_cut_ends_with_the_cause_and_the_line_that_says_what_to_run_and_the_card_of_the_failed_start_shows_both() {
    let mut talk = started(VendorId::Hermes, &CUT_SYNC);
    go_on(&mut talk, 9, 0, "");
    assert_eq!(talk.exit, None, "{}", talk.plain());
    talk.ev(Ev::Gone(Some(1)));
    assert_eq!(talk.exit, Some(1), "{}", talk.plain());
    // What the Thread was told, as it keeps it: the words of the end, and the last lines of the program right after them.
    let mut log = chat::ChatLog::default();
    for event in &talk.chat {
        log.apply(event.clone());
    }
    let (words, printed) = crate::thread_states::failure_of(&log);
    assert!(words.starts_with("the agent ended (exit code 1)"), "{words:?}");
    assert!(!crate::thread_states::is_start_timeout(&words), "it ended, it was not given up on: {words:?}");
    // What the card lists behind `Details`: the cause, as the install said it, and the line that names what to run, last.
    let shown = crate::thread_states::detail_lines(&words, &printed);
    assert!(shown.iter().any(|line| line.contains("Connection refused")), "the cause of it: {shown:?}");
    assert!(shown.last().is_some_and(|line| line.contains("run `hermes pm repair`")), "the line that says what to run is the last: {shown:?}");
    assert!(shown.iter().all(|line| !line.contains("/Users/")), "no folder of the person's is listed: {shown:?}");
    // The screen of the terminal says the same lines under the words, each cut to the room of the screen (the card has them whole).
    let screen = talk.plain();
    assert!(screen.contains("cause: Connection refused (os error 61)") && screen.contains("hermes: no dependency environment is committed"), "{screen}");
}
