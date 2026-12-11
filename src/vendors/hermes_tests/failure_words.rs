//! A turn of Hermes Agent that failed: its failure copy as the end of an answer (`failure_in_answer`).
//! The sentences are the ones that another client of Hermes quotes from its failure copy; no recording of ours holds them, so a test says what the card does with them and nothing of what Hermes says on a real day.

use super::hermes;
use crate::vendors::{VendorId, by_key};

const NOTICES: [&str; 3] = [
    "Your request was not processed. Send it again if you still want me to carry it out.",
    "This turn did not complete. Some actions may already have run; verify their effects before resending.",
    "An automated delivery was interrupted and was not run again. Some actions may already have run; verify their effects.",
];

#[test]
fn each_sentence_of_the_failure_copy_that_is_the_whole_answer_is_a_failed_turn_with_no_cause() {
    let card = hermes().acp_quirks;
    for notice in NOTICES {
        for answer in [notice.to_string(), format!("\n  {notice}  \n"), format!("{notice}\r\n")] {
            let said = card.failure_in_answer(&answer).unwrap_or_else(|| panic!("a failure: {answer:?}"));
            assert_eq!((said.cause, said.said.as_str()), (None, notice), "{answer:?}");
        }
    }
}

#[test]
fn a_sentence_that_ends_an_answer_as_a_line_of_its_own_is_the_failure_and_the_words_before_it_stay_the_agents() {
    let card = hermes().acp_quirks;
    for notice in NOTICES {
        for before in ["I began on the build.\n", "I began on the build.\n\n", "I read the file.\nThen I ran the tests.\n\n"] {
            let said = card.failure_in_answer(&format!("{before}{notice}")).unwrap_or_else(|| panic!("a failure after {before:?}"));
            assert_eq!(said.said, notice, "only the sentence is the failure's words, not what came before it");
        }
    }
}

#[test]
fn a_sentence_on_the_line_of_other_words_or_followed_by_more_is_an_answer() {
    let card = hermes().acp_quirks;
    let notice = NOTICES[0];
    for answer in [
        format!("I said: {notice}"),
        format!("Done. {notice}"),
        format!("{notice} And then I carried on with the build."),
        format!("{notice}\n\nHere is what I did instead."),
        "Your request was not processed.".to_string(),
        "This turn did not complete.".to_string(),
        String::new(),
        "   ".to_string(),
    ] {
        assert_eq!(card.failure_in_answer(&answer), None, "{answer:?}");
    }
}

#[test]
fn no_other_card_reads_the_failure_copy() {
    for id in [VendorId::Claude, VendorId::Codex, VendorId::Droid, VendorId::Gemini, VendorId::Grok, VendorId::OpenCode, VendorId::Dsh] {
        let card = id.spec().acp_quirks;
        for notice in NOTICES {
            assert_eq!(card.failure_in_answer(notice), None, "{id:?} {notice}");
        }
    }
    assert!(by_key("hermes").is_some());
}
