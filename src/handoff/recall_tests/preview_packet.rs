//! What the card of a hand-off lists as going along and what the next agent is given, line by line (`handoff::recall`, `handoff::payload`): the packet has exactly the rules and notes that the card lists as
//! going along, whole and in the card's order, none that it lists as left out and no word of where a record was said, at every level of detail and on every route, whatever was written down and whatever the
//! person left out of this one request. Where nothing goes along the packet carries none, as it always did, and the card has a reason to say so. Every keeper here is a stand-in.

use super::*;
use crate::handoff::recall::{Absent, NONE_RECORDED};

fn rule(id: &str, text: &str) -> Record {
    said_in(record(id, Kind::Constraint, text), "src-session-77", Link::Exact)
}

fn note(id: &str, text: &str) -> Record {
    said_in(record(id, Kind::Memory, text), "src-session-77", Link::Exact)
}

/// The words that a text puts under its decisions, one record each, in the order it says them: what the next agent reads as written down for the work, and nothing else of the text. None where the text
/// has no place for them, or says that nothing was written down.
fn decisions_of(text: &str) -> Vec<String> {
    let Some((_, under)) = text.split_once("## Decisions\n\n") else { return Vec::new() };
    let captions = ["Rules that must be kept:", "Decisions that were written down for this work:"];
    let mut words = Vec::new();
    for line in under.lines() {
        if let Some(item) = line.strip_prefix("- ") {
            words.push(item.to_string());
        } else if !line.is_empty() && !captions.contains(&line) {
            break;
        }
    }
    words
}

/// The card and the packet for one state of what was written down and one choice of what to leave out: the card lists the very records that the packet was made from, the packet says exactly the ones that go
/// along, and where none goes along it carries none and the card has a reason to say so.
fn the_packet_is_what_the_card_lists(records: Vec<Record>, left: &[&str], state: &str) {
    let here = ask("/w/app", "");
    let card = picked(&Everything(records), &here, left);
    let extras = with(card.clone());
    let going: Vec<&str> = card.rows().iter().filter(|row| row.carried).map(|row| row.record.text.as_str()).collect();
    let staying: Vec<&str> = card.rows().iter().filter(|row| !row.carried).map(|row| row.record.text.as_str()).collect();
    let delta = "# Handoff brief: since you were last here\n\nOne file changed.\n";
    for mode in HandoffMode::ALL {
        for plan in [first(), back(Some(delta))] {
            let payload = made(&extras, mode, DEFAULT_LIMIT, &plan);
            assert_eq!(payload.recall, card, "{state}, {mode:?}: the card lists the very records that the packet was made from");
            assert!(payload.is_sendable(), "{state}, {mode:?}: {:?}", payload.blocked);
            let mut sent = vec![("the brief", payload.markdown.as_str())];
            sent.extend(payload.delta.as_deref().map(|told| ("what a returning agent is told", told)));
            for (which, text) in sent {
                let at = format!("{state}, {mode:?}, {:?}, {which}", plan.start);
                assert_eq!(decisions_of(text), going, "{at}: exactly the records that go along, whole and in the card's order:\n{text}");
                for words in &staying {
                    assert!(!text.contains(*words), "{at}: a record that does not go along is in the packet: {words}");
                }
                for source in ["Installer work", "src-session-77"] {
                    assert!(!text.contains(source), "{at}: where a record was said is for the card and is not told to the next agent");
                }
                match card.absent() {
                    Some(_) if matches!(mode, HandoffMode::Full) && which == "the brief" => {
                        assert!(text.contains(&format!("## Decisions\n\n{NONE_RECORDED}")), "{at}: the full brief says that nothing was written down, in the place of its decisions:\n{text}");
                    }
                    Some(_) => assert!(!text.contains("## Decisions"), "{at}: where none goes along this text has no place for decisions:\n{text}"),
                    None => {
                        let section = card.section().expect("a record goes along, so there are words for it");
                        assert!(text.contains(&section), "{at}: the words that the card was made from are in the packet, whole:\n{text}");
                        assert!(!text.contains("None recorded"), "{at}: it does not say that nobody wrote anything down where somebody did");
                    }
                }
            }
        }
    }
}

#[test]
fn the_packet_has_exactly_the_records_that_the_card_lists_as_going_along_in_every_state_of_what_was_written_down() {
    let day = || vec![rule("rule-installer", "Never touch the installer."), note("note-commits", "Prefer small commits."), note("note-tabs", "Use tabs in the Makefile.")];
    let notes_only = || vec![note("note-commits", "Prefer small commits."), note("note-tabs", "Use tabs in the Makefile.")];
    let mut edited = day();
    edited[0].text = "Never publish from this folder.".into();
    edited[0].revision = 2;
    let mut fewer = day();
    fewer.retain(|one| one.id != "note-tabs");
    let mut more = day();
    more.push(rule("rule-tests", "Run the tests first."));

    the_packet_is_what_the_card_lists(day(), &[], "a rule and two notes");
    the_packet_is_what_the_card_lists(day(), &["note-commits"], "one note left out");
    the_packet_is_what_the_card_lists(day(), &["rule-installer", "note-commits"], "a rule named among the records to leave out");
    the_packet_is_what_the_card_lists(day(), &["note-commits", "note-tabs"], "every note left out and the rule kept");
    the_packet_is_what_the_card_lists(edited, &["note-commits"], "the rule edited after the look");
    the_packet_is_what_the_card_lists(fewer, &["note-commits"], "a note taken back after the look");
    the_packet_is_what_the_card_lists(more, &["note-commits"], "a new rule after the look");
    the_packet_is_what_the_card_lists(notes_only(), &[], "notes alone");
    the_packet_is_what_the_card_lists(notes_only(), &["note-commits", "note-tabs"], "notes alone, every one left out");
    the_packet_is_what_the_card_lists(Vec::new(), &[], "nothing written down");
    the_packet_is_what_the_card_lists(Vec::new(), &["note-commits"], "nothing written down, and a note named that is not there");
}

#[test]
fn where_no_rule_and_no_note_goes_along_the_card_has_a_reason_to_say_so_and_only_there() {
    let here = ask("/w/app", "");
    let notes = || vec![note("note-commits", "Prefer small commits."), note("note-tabs", "Use tabs in the Makefile.")];

    assert_eq!(picked(&Silent, &here, &[]).absent(), Some(Absent::NotWritten), "nothing was written down");
    assert_eq!(picked(&Everything(Vec::new()), &here, &["note-commits"]).absent(), Some(Absent::NotWritten), "a choice about a note that is not there leaves nothing out");
    let elsewhere = Everything(vec![on_account(note("note-commits", "Prefer small commits."), "someone-else")]);
    assert_eq!(picked(&elsewhere, &here, &[]).absent(), Some(Absent::NotWritten), "what was written for another account is not what was written for this work");

    assert_eq!(picked(&Everything(notes()), &here, &["note-commits", "note-tabs"]).absent(), Some(Absent::LeftOut), "notes were written and every one is left out");
    assert_eq!(picked(&Everything(notes()), &here, &["note-commits"]).absent(), None, "one note goes along");
    assert_eq!(picked(&Everything(notes()), &here, &[]).absent(), None, "every note goes along");

    let mut with_a_rule = notes();
    with_a_rule.push(rule("rule-installer", "Never touch the installer."));
    let everything_named = ["rule-installer", "note-commits", "note-tabs"];
    assert_eq!(picked(&Everything(with_a_rule), &here, &everything_named).absent(), None, "a rule is never left out, so a card with one always has something that goes along");

    assert_eq!(picked(&Locked, &here, &[]).absent(), None, "where the records could not be read nothing is said of them: the switch is held back and the card says why");
}
