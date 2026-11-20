//! The counts of a turn come over the wire as numbers that a peer wrote: they may be as large as a number can be, and what is said of them is added up and
//! worded with no overflow, and a sum that wraps round to nothing is not read as nothing.

use super::*;

#[test]
fn counts_that_a_peer_wrote_as_large_as_a_number_can_be_are_worded_with_no_overflow() {
    let most = u32::MAX;
    let wild: Tally = serde_json::from_str(&format!(
        r#"{{"read":{most},"searched":{most},"fetched":{most},"ran":{most},"edited":{most},"agents":{most},"other":{most},"added":{most},"removed":{most}}}"#
    ))
    .unwrap();
    assert!(!wild.only_thinking(), "a turn that did all that did more than think");
    let said = wild.words();
    assert!(said.starts_with("Edited ") && said.ends_with(&format!("+{most} -{most}")), "{said}");
    let line = fold_phrase(Some("Worked for 3s".to_string()), &wild, false).plain();
    assert!(line.starts_with("Worked for 3s"), "{line}");
}

#[test]
fn counts_that_add_up_to_more_than_a_number_can_be_are_not_taken_for_none() {
    // The largest count and one more wrap round to nothing where the build does not check an overflow, and panic where it does: a turn that read and
    // searched did not only think, and lines that were added and taken away are an edit.
    let looked = Tally { read: u32::MAX, searched: 1, ..Tally::default() };
    assert!(!looked.only_thinking(), "a turn that read and searched did more than think");
    let written = Tally { added: u32::MAX, removed: 1, ..Tally::default() };
    assert_eq!(written.words(), format!("Edited 1 file +{} -1", u32::MAX));
}

#[test]
fn a_turn_of_a_few_calls_is_worded_as_it_was() {
    let mut tally = Tally::default();
    assert!(tally.only_thinking() && tally.is_empty());
    tally.note(Verb::Think);
    assert!(tally.only_thinking(), "thinking is no work");
    tally.note(Verb::Read);
    assert!(!tally.only_thinking());
    tally.edit(&["src/a.rs"], Some((3, 1)));
    assert_eq!(tally.words(), "Edited 1 file, explored 1 file +3 -1");
}
