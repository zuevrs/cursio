//! A Grok that is older than the Thread's line (`--no-leader` joined the line with 1.0.106) ends the start with `error: unexpected argument '--no-leader' found`. The card names that flag as the one an older
//! program lacks (`flags_an_older_program_lacks`), and the program (`cli::run`) asks the engine first (`unknown_flag_falls_back`), starts the line without the flag and tells the engine, which begins the
//! handshake anew: the person who keeps an older version opens the Thread as before, and is asked for nothing. These tests do the same with the words of a parser and no program.

use super::dialect_helpers::thread_of;
use super::*;
use crate::acp::cli::{unknown_flag_falls_back, without_flag};
use crate::vendors::VendorId;

const FLAG: &str = "--no-leader";

/// What clap says of a flag that a program of an earlier day does not have.
const UNEXPECTED: &str = "error: unexpected argument '--no-leader' found";

/// A Thread of `vendor` just begun, and the line that its program is started with.
fn begun(vendor: VendorId) -> (Talk, Vec<String>) {
    let options = thread_of(vendor);
    let started = options.command.clone();
    let mut talk = Talk::new(options);
    talk.ev(Ev::Start);
    (talk, started)
}

fn failures(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Note { bad: true, .. })).count()
}

#[test]
fn a_grok_that_does_not_know_the_flag_is_started_again_without_it_once_and_the_thread_goes_on() {
    let (mut talk, started) = begun(VendorId::Grok);
    assert_eq!(started, ["grok", "--no-auto-update", "agent", "--no-leader", "stdio"], "the card's own line has the flag");
    talk.ev(Ev::Log(UNEXPECTED.to_string()));
    let gone = Ev::Gone(Some(2));
    assert_eq!(unknown_flag_falls_back(&gone, &talk.engine, &started).as_deref(), Some(FLAG), "it ended before its session began, naming the flag");
    let next = without_flag(&started, FLAG);
    assert_eq!(next, ["grok", "--no-auto-update", "agent", "stdio"]);
    // The engine begins the handshake anew and the words of the program that ended are not kept for the one that comes.
    let before = talk.sent.len();
    let outs = talk.engine.restart_without_flag(next.clone());
    talk.absorb(outs);
    assert_eq!(talk.sent.len(), before + 1, "one more line to the program that begins now");
    assert_eq!(talk.sent_methods(), ["initialize", "initialize"]);
    let told = talk.heard();
    assert_eq!(failures(&told), 0, "nothing of the first start is told as a failure: {told:?}");
    // Once: if the program that runs now ends the same way, the line has no such flag, and nothing is begun again.
    talk.ev(Ev::Log(UNEXPECTED.to_string()));
    assert_eq!(unknown_flag_falls_back(&gone, &talk.engine, &next), None, "the line that has no such flag is the last one");
    // The program that was begun without the flag answers, and the Thread is up as for any program.
    let id = talk.sent.last().expect("the handshake")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": []}}));
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/new"), "it goes on to its session: {:?}", talk.sent_methods());
}

#[test]
fn only_a_flag_of_the_card_that_the_program_named_in_a_parsers_words_before_its_session_is_taken_out() {
    // Another word that the program does not know is no flag of the card's: a person's own word is theirs to mend, and the window says that the program is too old.
    let (mut talk, started) = begun(VendorId::Grok);
    talk.ev(Ev::Log("error: unexpected argument '--verbose' found".to_string()));
    assert_eq!(unknown_flag_falls_back(&Ev::Gone(Some(2)), &talk.engine, &started), None);
    // The same flag in words that are no parser's.
    let (mut talk, started) = begun(VendorId::Grok);
    talk.ev(Ev::Log("starting grok agent --no-leader stdio".to_string()));
    assert_eq!(unknown_flag_falls_back(&Ev::Gone(Some(2)), &talk.engine, &started), None);
    // A flag that only begins like it.
    let (mut talk, started) = begun(VendorId::Grok);
    talk.ev(Ev::Log("error: unexpected argument '--no-leader-mode' found".to_string()));
    assert_eq!(unknown_flag_falls_back(&Ev::Gone(Some(2)), &talk.engine, &started), None);
    // What is not the end of the program (a line that is a sign of life, a tick) takes nothing out.
    let (mut talk, started) = begun(VendorId::Grok);
    talk.ev(Ev::Log(UNEXPECTED.to_string()));
    for ev in [Ev::Tick, Ev::Noise("x".to_string())] {
        assert_eq!(unknown_flag_falls_back(&ev, &talk.engine, &started), None);
    }
    // A line of the person's own that has no such flag has none to take out.
    assert_eq!(unknown_flag_falls_back(&Ev::Gone(Some(2)), &talk.engine, &["grok".to_string(), "agent".to_string(), "stdio".to_string()]), None);
    // A program that is up is not started again for words it printed.
    let mut up = Talk::new(thread_of(VendorId::Grok));
    up.up();
    up.ev(Ev::Log(UNEXPECTED.to_string()));
    assert_eq!(unknown_flag_falls_back(&Ev::Gone(Some(2)), &up.engine, &started), None, "its session began");
}

#[test]
fn no_other_card_has_a_flag_taken_out_and_the_one_that_does_names_a_flag_of_its_own_line() {
    for vendor in VendorId::ALL {
        let spec = vendor.spec();
        let flags = spec.acp_quirks.flags_an_older_program_lacks();
        if vendor == VendorId::Grok {
            assert_eq!(flags, [FLAG]);
            let line = spec.default_acp_command.expect("a line for a Thread");
            assert!(flags.iter().all(|flag| line.split_whitespace().any(|word| word == *flag)), "a flag that is not in the card's line is no flag to take out: {line}");
        } else {
            assert!(flags.is_empty(), "{vendor:?}: a card that names none leaves the start as it was");
        }
    }
    // The same words from an agent whose card names none are no reason to change its line.
    let mut cursor = Talk::new(thread_of(VendorId::Cursor));
    cursor.ev(Ev::Start);
    cursor.ev(Ev::Log(UNEXPECTED.to_string()));
    let line: Vec<String> = ["cursor-agent", "acp", FLAG].iter().map(|word| word.to_string()).collect();
    assert_eq!(unknown_flag_falls_back(&Ev::Gone(Some(2)), &cursor.engine, &line), None);
}

#[test]
fn the_line_without_a_flag_loses_that_whole_word_and_no_other() {
    let line: Vec<String> = ["grok", "--no-leader", "stdio", "--no-leader-mode", "--no-leader"].iter().map(|word| word.to_string()).collect();
    assert_eq!(without_flag(&line, FLAG), ["grok", "stdio", "--no-leader-mode"]);
    assert_eq!(without_flag(&line, "--other"), line);
    assert!(without_flag(&[], FLAG).is_empty());
}
