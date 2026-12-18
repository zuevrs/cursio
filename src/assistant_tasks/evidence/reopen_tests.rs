//! What a result makes of a task whose words were cut, as it is looked at again later: the end of a sentence that was not finished says what the piece says and not what the helper meant, so it is no claim of
//! the helper. No test here pins a word that a person reads.

use super::scene::{Open, started};
use super::*;
use crate::assistant_tasks::record::{Kind, Link as ThreadLink, Report};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// What the Thread said when it was cut in the middle of a sentence: a whole claim, and then the first words of one that may have gone on to take it back.
const CUT: &str = "Changed the parser. All tests pass. The unit suite passed on linux but the integration tests […]";

fn said(text: &str, cut: bool) -> Vec<Said> {
    statements(claim::complete(text, cut)).into_iter().map(|statement| statement.said).collect()
}

fn clock() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

/// A task that has started and reported `words`, which were cut where `cut` says.
fn reporting(press: &str, words: &str, cut: bool) -> Operation {
    let mut task = started(press, Path::new("/tmp/wt-reopen"), "base");
    task.report = Some(Report { kind: Kind::Result, cut, text: words.into(), at: clock(), link: ThreadLink { host: String::new(), agent: "codex".into(), thread: format!("thread-{press}") } });
    task
}

#[test]
fn the_end_of_a_cut_report_is_not_read_for_claims_and_the_end_of_one_that_was_not_cut_is() {
    assert_eq!(said(CUT, true), [Said::Passed], "the whole sentence is a claim and the piece of the next is none");
    assert_eq!(said(CUT, false), [Said::Passed, Said::Passed], "the same words that were not cut are read to their end");
    assert_eq!(said("Changed it, all tests pass", false), [Said::Passed], "a last sentence with no full stop is one when the words were not cut");
}

#[test]
fn a_cut_report_is_read_to_its_last_mark_of_an_end_whichever_the_mark_is() {
    assert!(said("All tests pass on linux but […]", true).is_empty(), "no sentence was finished");
    assert_eq!(said("All tests pass. […]", true), [Said::Passed], "a cut just after a full stop loses nothing");
    assert_eq!(said("Changed it\nAll tests pass\nThe suite passed on linux but the […]", true), [Said::Passed], "the end of a line ends a sentence");
    assert_eq!(said("The tests pass! The build is green on linux but […]", true), [Said::Passed]);
    assert_eq!(claim::complete("", true), "");
}

#[test]
fn a_result_has_the_claims_of_the_whole_sentences_of_a_cut_report_and_no_more() {
    let (whole, cut) = (reporting("c1", CUT, false), reporting("c2", CUT, true));
    let claims_of = |task: &Operation| assess(task, clock(), &Open::default(), &NoWitness, &Facts::default()).details.claims.len();
    assert_eq!((claims_of(&whole), claims_of(&cut)), (2, 1));
}
