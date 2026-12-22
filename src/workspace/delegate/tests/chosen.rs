//! What a person chose of the assistant's decisions for one task, as the window holds it (`carry.rs`): only that, only at the revision that was looked at, and looked at again as late as the work can be
//! begun, so that what was written down and then changed is never what an agent is told. The keeper is a stand-in that the test changes while the card stands, and the agent that does the work is the
//! stand-in of these tests, which writes down what it was asked.

use super::*;
use crate::chat_ui::DelegateStand;
use crate::handoff::recall::{Ask, Keeper, Kind, Reach, Record, Unread};
use std::sync::Arc;

/// What Mira has written down, as the test changes it. Whoever asks, these are hers.
struct Own(Mutex<Vec<Record>>);

impl Own {
    fn change(&self, rows: Vec<Record>) {
        *lock(&self.0) = rows;
    }
}

impl Keeper for Own {
    fn read(&self, _: &Ask) -> Result<Vec<Record>, Unread> {
        Ok(Vec::new())
    }

    fn read_of(&self, _: &AssistantId, _: &Ask) -> Result<Vec<Record>, Unread> {
        Ok(lock(&self.0).clone())
    }
}

fn written(id: &str, kind: Kind, revision: u64, text: &str) -> Record {
    Record { id: id.into(), revision, kind, text: text.into(), reach: Reach::default(), origin: None }
}

/// A window whose assistant has written down `rows`, and a card for a task that it hands over.
fn standing(cx: &mut TestAppContext, tag: &str, rows: Vec<Record>) -> (World, Arc<Own>, DelegateOffer) {
    let world = world(cx, tag);
    let kept = Arc::new(Own(Mutex::new(rows)));
    cx.update(|cx| world.ws.update(cx, |ws, _| ws.assistants.keeper = kept.clone()));
    propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    let offer = card(cx, &world).expect("the card stands");
    (world, kept, offer)
}

fn note_of(offer: &DelegateOffer, id: &str) -> DelegateNote {
    offer.notes.iter().find(|note| note.id == id).cloned().unwrap_or_else(|| panic!("{id} is listed on the card: {:?}", offer.notes))
}

#[gpui_kit::test]
fn a_decision_that_was_added_goes_along_with_the_rules_and_no_other_decision_does(cx: &mut TestAppContext) {
    let rows = vec![written("rule-parser", Kind::Constraint, 1, "Never reformat the parser DELC-RULE."), written("note-parser", Kind::Memory, 1, "The parser is written by hand DELC-NOTE."), written("note-other", Kind::Memory, 1, "Tests live beside the code DELC-OTHER.")];
    let (world, _kept, offer) = standing(cx, "delegate-chosen-sent", rows);
    assert!(offer.notes.iter().all(|note| note.stand == DelegateStand::Out), "none goes along until a person adds it: {:?}", offer.notes);

    let seen = note_of(&offer, "note-parser");
    press(cx, &world, DelegateAct::Note { key: offer.key.clone(), id: seen.id.clone(), revision: seen.revision, add: true });
    let again = card(cx, &world).expect("the card stands again");
    assert_eq!(note_of(&again, "note-parser").stand, DelegateStand::Chosen);
    assert_eq!(note_of(&again, "note-other").stand, DelegateStand::Out, "only the one that was added");

    yes(cx, &world);
    let begun = world.wires.begun();
    assert_eq!(begun.len(), 1, "one start");
    let first = &begun[0].first_message;
    assert!(first.contains("DELC-NOTE") && first.contains("DELC-RULE"), "the decision that was added goes along with the rule that applies: {first}");
    assert!(!first.contains("DELC-OTHER"), "and no other decision does: {first}");
}

#[gpui_kit::test]
fn a_decision_that_was_written_again_after_the_card_was_drawn_is_not_added_by_a_press_on_the_old_words(cx: &mut TestAppContext) {
    let (world, kept, offer) = standing(cx, "delegate-chosen-revision", vec![written("note-parser", Kind::Memory, 1, "The parser is written by hand DELC-OLD.")]);
    let seen = note_of(&offer, "note-parser");
    assert_eq!(seen.stand, DelegateStand::Out);

    kept.change(vec![written("note-parser", Kind::Memory, 2, "The parser is made by a generator DELC-NEW.")]);
    press(cx, &world, DelegateAct::Note { key: offer.key.clone(), id: seen.id.clone(), revision: seen.revision, add: true });

    let again = card(cx, &world).expect("the card stands again, made from what is true now");
    let now = note_of(&again, "note-parser");
    assert_eq!((now.stand, now.revision), (DelegateStand::Out, 2), "the new words are shown and are not chosen: a person looks at them and adds them");
    assert!(now.text.contains("DELC-NEW") && again.notice.is_some(), "and the card says that it changed: {:?}", again.notice);

    yes(cx, &world);
    let begun = world.wires.begun();
    assert_eq!(begun.len(), 1, "one start");
    assert!(!begun[0].first_message.contains("DELC-"), "no decision goes along, old words or new: {}", begun[0].first_message);
}

#[gpui_kit::test]
fn a_decision_that_changes_between_the_yes_and_the_start_is_not_sent_and_the_card_is_made_again(cx: &mut TestAppContext) {
    let (world, kept, offer) = standing(cx, "delegate-chosen-late", vec![written("note-parser", Kind::Memory, 1, "The parser is written by hand DELC-OLD.")]);
    let seen = note_of(&offer, "note-parser");
    press(cx, &world, DelegateAct::Note { key: offer.key.clone(), id: seen.id.clone(), revision: seen.revision, add: true });
    let offer = card(cx, &world).expect("the card stands again, with the decision chosen");
    assert_eq!(note_of(&offer, "note-parser").stand, DelegateStand::Chosen);

    // The yes is given and the work is on its way to be begun; in that moment the assistant writes the decision again.
    let chat = chat_of(cx, &world, MINE);
    cx.update(|cx| chat.update(cx, |_, cx| cx.emit(ChatEvent::Delegate(DelegateAct::Approve { key: offer.key.clone(), op: offer.op.clone(), digest: offer.digest.clone() }))));
    kept.change(vec![written("note-parser", Kind::Memory, 2, "The parser is made by a generator DELC-NEW.")]);
    settle(cx, world.handle);
    settle(cx, world.handle);
    assert!(world.wires.begun().is_empty(), "nothing reached the agent: what it was to be told is not what was shown");

    let again = card(cx, &world).expect("the card stands again, made from what is true now");
    assert_ne!(again.op, offer.op, "a task of its own, to be looked at");
    let now = note_of(&again, "note-parser");
    assert_eq!((now.stand, now.revision), (DelegateStand::Out, 2), "the new words are shown and are not chosen");
    assert!(again.notice.is_some(), "and the card says why");

    // A yes to that card begins the work once, with no decision, for none was chosen.
    yes(cx, &world);
    let begun = world.wires.begun();
    assert_eq!(begun.len(), 1, "one start, and the first try was no start");
    assert!(!begun[0].first_message.contains("DELC-"), "no decision goes along, old words or new: {}", begun[0].first_message);
}
