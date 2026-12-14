//! What a download that failed says and whether the page of the release is a second way after it: each failure has its own sentence, which reads back as that failure, and only a failure of the way to
//! the file leaves a download by hand something to get round.

use super::download::{Failure, Standing, by_hand_page, stopped_shown, words_by_hand_helps, words_shown};
use super::now;
use super::signed::Trust;
use std::path::PathBuf;

/// Every failure of a download, once, with the words of the system where it carries them, and whether the page of the release helps after it.
fn every_failure() -> Vec<(Failure, bool)> {
    vec![
        (Failure::Refused, false),
        (Failure::Gone, false),
        (Failure::Foreign, true),
        (Failure::BadSum, false),
        (Failure::Sum, false),
        (Failure::TooBig, false),
        (Failure::Short, true),
        (Failure::Net("no answer in time (direct)".to_string()), true),
        (Failure::Net("the certificate was not accepted (direct)".to_string()), true),
        (Failure::Disk("the disk is full".to_string()), false),
        (Failure::Unchecked("shasum was not found".to_string()), false),
        (Failure::Signature, false),
        (Failure::NotListed, false),
        (Failure::NotTheSigned, false),
        (Failure::NoSignature, false),
    ]
}

#[test]
fn each_failure_has_its_own_sentence_and_the_sentence_reads_back_as_the_failure() {
    let all = every_failure();
    for (failure, _) in &all {
        let words = failure.words();
        assert!(!words.is_empty() && !words.ends_with('.'), "{failure:?}: {words:?} has no full stop, as the lines of the page have none");
        assert_eq!(Failure::of_words(&words).as_ref(), Some(failure), "{words:?} is the sentence of {failure:?}");
    }
    let mut sentences: Vec<String> = all.iter().map(|(failure, _)| failure.words()).collect();
    sentences.sort();
    sentences.dedup();
    assert_eq!(sentences.len(), all.len(), "two failures say the same thing: {sentences:?}");
    assert_eq!(Failure::of_words("The update stopped"), None, "a sentence that is no failure's is none");
    assert_eq!(Failure::of_words(""), None);
}

#[test]
fn the_page_of_the_release_is_a_second_way_only_where_a_download_by_hand_can_help() {
    for (failure, helps) in every_failure() {
        assert_eq!(failure.by_hand_helps(), helps, "{failure:?}");
        // The card knows the failure only by the sentence that the record keeps, and decides by it.
        assert_eq!(words_by_hand_helps(&failure.words()), helps, "{:?}", failure.words());
    }
    assert!(!words_by_hand_helps("the download could not be started"), "a stop that is no failure of a download has no second way");
    assert!(!words_by_hand_helps(""));
}

#[test]
fn the_page_of_the_release_is_made_only_of_a_repository_and_a_version_that_read_as_such() {
    assert_eq!(by_hand_page("zuevrs/cursio", "0.1.0-alpha.13").as_deref(), Some("https://github.com/zuevrs/cursio/releases/tag/v0.1.0-alpha.13"));
    for version in ["", "v", "0.1.0/../../x", "0.1.0 alpha", "0.1.0\n1", "..", "not a version"] {
        assert_eq!(by_hand_page("zuevrs/cursio", version), None, "{version:?} is no tag");
    }
    for repo in ["", "cursio", "a b/c", "../x/y", "zuevrs/cursio/extra", "zuevrs/"] {
        assert_eq!(by_hand_page(repo, "0.1.0-alpha.13"), None, "{repo:?} is no repository");
    }
}

#[test]
fn a_failure_of_the_road_is_said_once_after_the_update_stopped_and_every_other_failure_as_it_is() {
    for (failure, _) in every_failure() {
        let words = failure.words();
        let after_the_stop = stopped_shown(&words);
        match &failure {
            // The stop has said that the download did not finish: what is left is what went wrong and which way.
            Failure::Net(why) => assert_eq!(after_the_stop, now::reason_shown(why), "{words:?}"),
            _ => assert_eq!(after_the_stop, words_shown(&words), "{words:?}"),
        }
        assert!(!after_the_stop.starts_with("The download did not finish"), "{after_the_stop:?} says again what the stop said");
    }
}

#[test]
fn what_a_person_is_shown_of_each_failure_is_one_plain_sentence_that_the_records_words_lead_to() {
    for (failure, _) in every_failure() {
        let shown = failure.shown();
        assert!(!shown.is_empty() && !shown.ends_with('.'), "{failure:?}: {shown:?} has no full stop, as the lines of the page have none");
        // The record keeps the English sentence as its key; every place that shows it goes through `words_shown` and arrives at what the failure itself shows.
        assert_eq!(words_shown(&failure.words()), shown, "{failure:?}");
    }
    assert_eq!(words_shown("a sentence that is no failure's"), "a sentence that is no failure's", "words that are none of the failures are shown as they are");
}

#[test]
fn the_card_and_the_page_are_given_one_sentence_of_how_a_download_stands() {
    let version = "0.1.0-alpha.9";
    assert_eq!(Standing::Nothing.said(Trust::Unchecked, version), None);
    assert_eq!(Standing::Waiting.said(Trust::Unchecked, version), None, "a download that waits is said by the page in its own place");
    let whole = Standing::Whole(PathBuf::from("/stand-in/updates/file.dmg"));
    for standing in [Standing::Going, whole.clone(), Standing::Failed(Failure::Sum.words())] {
        assert!(standing.said(Trust::Unchecked, version).is_some_and(|said| !said.is_empty()), "{standing:?}");
    }
    assert!(Standing::Going.said(Trust::Unchecked, version).is_some_and(|said| said.contains(version)), "a download that goes says which version");
    assert_eq!(Standing::Failed(Failure::Sum.words()).said(Trust::Unchecked, version), Some(Failure::Sum.shown()), "a failure is said as the failure shows itself");
    assert_ne!(whole.said(Trust::Signed, version), whole.said(Trust::Unsigned, version), "what the signature said is part of what a whole file says");
}
