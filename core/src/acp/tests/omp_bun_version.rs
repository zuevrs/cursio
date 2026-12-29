//! What a Thread says when omp 19.1.0 ends at once because the Bun that runs it is older than the one it needs: the least version, the one that was found, and the way, read out of the one line that omp
//! prints on its error output (`error: Bun runtime must be >= 1.4.4 (found v1.3.14). Please upgrade: bun upgrade`). The line is DATA here: the tests check what is read out of it and what the words of the
//! Thread carry, never the sentence. No omp is run: the line is what the error output of a stand-in says.

use super::start_words_run::red_words;
use super::*;
use crate::acp::omp_bun::{TooOld, too_old};

const LINE: &str = "error: Bun runtime must be >= 1.4.4 (found v1.3.14). Please upgrade: bun upgrade";

fn old(minimum: &str, found: &str, command: &str) -> TooOld {
    TooOld { minimum: minimum.to_string(), found: found.to_string(), command: command.to_string() }
}

#[test]
fn the_line_of_omp_gives_the_two_versions_and_the_command() {
    assert_eq!(too_old(LINE), Some(old("1.4.4", "1.3.14", "bun upgrade")));
}

#[test]
fn other_versions_and_the_line_as_a_log_keeps_it_are_read_the_same() {
    for (line, want) in [
        ("error: Bun runtime must be >= 2.0.0 (found v1.9.12). Please upgrade: bun upgrade", old("2.0.0", "1.9.12", "bun upgrade")),
        ("error: Bun runtime must be >= 1.4.4 (found 1.3.14). Please upgrade: bun upgrade", old("1.4.4", "1.3.14", "bun upgrade")),
        ("  error: Bun runtime must be >= 1.4.4 (found v1.3.14). Please upgrade: bun upgrade  ", old("1.4.4", "1.3.14", "bun upgrade")),
        ("Error: Bun runtime must be >= 1.10.0 (found v1.9.0). Please upgrade: bun upgrade", old("1.10.0", "1.9.0", "bun upgrade")),
        ("error: Bun runtime must be >= 1.4.4 (found v1.3.14). Please upgrade: npm install -g bun", old("1.4.4", "1.3.14", "npm install -g bun")),
        // The way is Bun's own where the line gives none.
        ("error: Bun runtime must be >= 1.4.4 (found v1.3.14).", old("1.4.4", "1.3.14", "bun upgrade")),
    ] {
        assert_eq!(too_old(line), Some(want), "{line:?}");
    }
}

#[test]
fn a_way_that_is_more_than_a_plain_command_is_not_repeated_and_buns_own_stands_in_its_place() {
    let long = "x".repeat(200);
    for way in ["bun upgrade; echo hello", "bun upgrade && echo hello", "`bun upgrade`", "bun upgrade $(echo hello)", "bun upgrade | more", "bun \"upgrade\"", long.as_str()] {
        let line = format!("error: Bun runtime must be >= 1.4.4 (found v1.3.14). Please upgrade: {way}");
        assert_eq!(too_old(&line), Some(old("1.4.4", "1.3.14", "bun upgrade")), "{way:?}");
    }
}

#[test]
fn an_unrelated_line_of_the_error_output_gives_nothing() {
    for line in [
        "",
        "error: Cannot find module 'x'",
        "Bun v1.3.14 (a1b2c3d4)",
        "warning: Bun runtime is older than 1.4.4",
        "Please upgrade: bun upgrade",
        "error: Bun runtime must be >= (found v1.3.14). Please upgrade: bun upgrade",
        "error: Bun runtime must be >= 1.4.4 (found ). Please upgrade: bun upgrade",
        "error: Bun runtime must be >= soon (found v1.3.14). Please upgrade: bun upgrade",
        "error: Session \"019a0000-0000-7000-8000-000000000000\" not found. Run `omp --resume` without an argument to pick from recent sessions, or `omp` to start a new one.",
    ] {
        assert_eq!(too_old(line), None, "{line:?}");
    }
}

fn notes(talk: &Talk) -> Vec<String> {
    talk.chat.iter().filter_map(|event| if let chat::Event::Note { text, .. } = event { Some(text.clone()) } else { None }).collect()
}

#[test]
fn a_thread_whose_omp_ended_for_an_old_bun_says_the_least_version_the_one_found_and_the_way_once() {
    for omp_rpc in [true, false] {
        let mut talk = Talk::new(Options { omp_rpc, ..chatty() });
        talk.ev(Ev::Start);
        talk.ev(Ev::Log(LINE.to_string()));
        assert_eq!(talk.engine.bun_too_old(), Some(old("1.4.4", "1.3.14", "bun upgrade")), "omp_rpc {omp_rpc}: the engine knows before the program is gone");
        talk.ev(Ev::Gone(Some(1)));
        let red = red_words(&talk);
        assert_eq!(red.len(), 1, "omp_rpc {omp_rpc}: one failure: {:?}", talk.chat);
        for fact in ["1.4.4", "1.3.14", "bun upgrade"] {
            assert!(red[0].contains(fact), "omp_rpc {omp_rpc}: the words carry {fact}: {red:?}");
        }
        assert!(!notes(&talk).iter().any(|text| text.contains("Bun runtime must be")), "omp_rpc {omp_rpc}: omp's own line is not shown under the words: {:?}", notes(&talk));
    }
}

#[test]
fn a_line_that_is_not_that_of_an_old_bun_leaves_the_words_of_an_end_as_they_were() {
    let mut talk = Talk::new(Options { omp_rpc: true, ..chatty() });
    talk.ev(Ev::Start);
    talk.ev(Ev::Log("error: Cannot find module 'x'".to_string()));
    assert_eq!(talk.engine.bun_too_old(), None);
    talk.ev(Ev::Gone(Some(1)));
    let red = red_words(&talk);
    assert_eq!(red.len(), 1, "{:?}", talk.chat);
    assert!(red[0].contains("the agent ended (exit code 1)") && red[0].contains("Cannot find module"), "{red:?}");
    for fact in ["1.4.4", "bun upgrade"] {
        assert!(!red[0].contains(fact), "{red:?}");
    }
}

#[test]
fn omp_that_ended_for_an_old_bun_is_not_replaced_by_omp_acp_which_runs_on_the_same_bun() {
    let gone = Ev::Gone(Some(1));
    let mut says_so = Talk::new(Options { omp_rpc: true, ..chatty() });
    says_so.ev(Ev::Start);
    says_so.ev(Ev::Log(LINE.to_string()));
    assert!(!crate::acp::cli::omp_falls_back(true, &gone, &says_so.engine), "no other program is begun for a Bun that is too old");
    // omp that ended with no word, and omp that ended with another line, are replaced by `omp acp` as they were.
    let mut silent = Talk::new(Options { omp_rpc: true, ..chatty() });
    silent.ev(Ev::Start);
    assert!(crate::acp::cli::omp_falls_back(true, &gone, &silent.engine));
    let mut other = Talk::new(Options { omp_rpc: true, ..chatty() });
    other.ev(Ev::Start);
    other.ev(Ev::Log("error: Cannot find module 'x'".to_string()));
    assert!(crate::acp::cli::omp_falls_back(true, &gone, &other.engine));
}
