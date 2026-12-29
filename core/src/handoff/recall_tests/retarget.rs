//! A card that is pointed at another agent is the same request for the same work (`Choices::for_another_switch`): what the person pinned or left out of it makes the same parts for whoever receives them, every
//! rule is told to every one of them whatever was chosen, a note that was left out is told to none, and what was approved for one of them is no approval for another. Every keeper here is a stand-in.

use super::*;
use crate::handoff::payload::{Part, Standing, carries};

/// What the person chose on a card: the later messages pinned, where it stopped left out, and one note left out.
fn chosen_on_the_card() -> Choices {
    let mut chosen = Choices::default();
    chosen.toggle_pin(Part::Asked);
    chosen.toggle_removal(Part::Last);
    chosen.toggle_record("note-commits");
    chosen
}

/// What the window makes for `to` at `mode`, from the `choices` of the card and from what the keeper says for the work now: the keeper is asked again for each agent, and the choices are the card's.
fn made_for(to: &str, choices: &Choices, mode: HandoffMode) -> Payload {
    let here = ask("/w/app", "");
    let recall = pick_from(&a_day_of_notes(), &here, &choices.left);
    let extras = Extras { diff: Some(PATCH.into()), recall, choices: choices.clone(), ..Extras::default() };
    let context = [format!("agent:{to}")];
    prepare(&Basis { brief: &brief(), mode, extras: &extras, limit: DEFAULT_LIMIT, to, trip: &first(), context: &context })
}

#[test]
fn the_same_choices_make_the_same_parts_for_every_agent_and_what_was_approved_for_one_is_none_for_another() {
    let chosen = chosen_on_the_card();
    let next = chosen.for_another_switch();
    assert_eq!(next.for_another_switch(), chosen, "pointed at the other agent and back again, the choices are the very ones that were made");

    for mode in HandoffMode::ALL {
        let (one, other) = (made_for("Codex", &chosen, mode), made_for("Gemini CLI", &next, mode));
        assert_eq!(one.rows, other.rows, "{mode:?}: each part stands the same for the agent that the card is pointed at");
        assert_eq!(one.markdown, other.markdown, "{mode:?}: and so do the words");
        assert_eq!(one.recall.key(), other.recall.key(), "{mode:?}: the same note is left out and the same rule goes along");
        assert_ne!(one.fingerprint, other.fingerprint, "{mode:?}: what was approved for one agent is no approval for the other");
        assert!(one.is_sendable() && other.is_sendable(), "{mode:?}: nothing holds either back: {:?} {:?}", one.blocked, other.blocked);
        for payload in [&one, &other] {
            assert!(payload.markdown.contains("- Never touch the installer.") && payload.markdown.contains("- Use tabs in the Makefile."), "{mode:?}: the rule and the note that stayed are told");
            assert!(!payload.markdown.contains("small commits"), "{mode:?}: the note that was left out is told to neither");
            // Only a part that the level carries is a choice that shows: the others stand as they did.
            for (part, pinned, left_out) in [(Part::Asked, true, false), (Part::Last, false, true)] {
                if !carries(mode, part) {
                    continue;
                }
                let row = payload.rows.iter().find(|row| row.part == part).expect("every part is a row");
                assert_eq!((row.pinned, row.standing == Standing::Removed), (pinned, left_out), "{mode:?}: {part:?}");
            }
        }
    }

    // Pointed at the other agent and back, the card is the very one that stood, so what was approved on it still holds.
    let there = made_for("Codex", &chosen, HandoffMode::Full);
    let again = made_for("Codex", &next.for_another_switch(), HandoffMode::Full);
    assert_eq!(there, again, "the same agent with the same choices makes the same payload");
}

#[test]
fn a_rule_is_told_to_whoever_receives_it_whatever_was_pinned_or_left_out_on_the_card_before_it_was_pointed_there() {
    for part in Part::ALL {
        for pin in [false, true] {
            let mut chosen = Choices::default();
            if pin {
                chosen.toggle_pin(part);
            } else {
                chosen.toggle_removal(part);
            }
            // Even a choice that names the rule itself leaves it where it was.
            chosen.toggle_record("rule-installer");
            let next = chosen.for_another_switch();
            for mode in HandoffMode::ALL {
                let payload = made_for("Gemini CLI", &next, mode);
                assert!(payload.markdown.contains("- Never touch the installer."), "{mode:?}, {part:?}, pinned: {pin}: the rule is in the words");
                assert!(carried(&payload.recall, "rule-installer"), "{mode:?}, {part:?}, pinned: {pin}: and the card lists it as going along");
            }
        }
    }
}
