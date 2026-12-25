//! What a person chose of the assistant's decisions for one task, as the window holds it (`carry.rs`): only that, only at the revision that was looked at, and looked at again as late as the work can be
//! begun, so that what was written down and then changed is never what an agent is told. The keeper is a stand-in that the test changes while the card stands, and the agent that does the work is the
//! stand-in of these tests, which writes down what it was asked.

use super::*;
use crate::assistant_space::{Need, Space, Stand};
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
fn removing_the_last_note_after_restart_still_sends_the_rules_picked_for_this_task(cx: &mut TestAppContext) {
    let rows = vec![written("rule-parser", Kind::Constraint, 1, "Keep the parser local DELC-RULE."), written("note-parser", Kind::Memory, 1, "Use a small example DELC-NOTE.")];
    let (world, _, first) = standing(cx, "delegate-rule-restore", rows);
    assert!(first.notes.iter().all(|one| one.stand == DelegateStand::Out));
    for id in ["rule-parser", "note-parser"] {
        let offer = card(cx, &world).expect("a preview");
        let row = note_of(&offer, id);
        press(cx, &world, DelegateAct::Note { key: offer.key, id: row.id, revision: row.revision, add: true });
    }
    let both = card(cx, &world).expect("the rule and note are on the card");
    assert_eq!(note_of(&both, "rule-parser").stand, DelegateStand::Rule);
    let note = note_of(&both, "note-parser");
    assert_eq!(note.stand, DelegateStand::Chosen);
    cx.update(|cx| world.ws.update(cx, |ws, _| ws.delegate.extras.clear()));
    press(cx, &world, DelegateAct::Note { key: both.op, id: note.id, revision: note.revision, add: false });
    let rules = card(cx, &world).expect("the rules remain on the restored card");
    assert_eq!(note_of(&rules, "note-parser").stand, DelegateStand::Out);
    assert_eq!(note_of(&rules, "rule-parser").stand, DelegateStand::Rule);
    assert!(world.wires.begun().is_empty());
    yes(cx, &world);
    let begun = world.wires.begun();
    assert_eq!(begun.len(), 1);
    assert!(begun[0].first_message.contains("DELC-RULE") && !begun[0].first_message.contains("DELC-NOTE"));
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

/// Time goes by for the looks that the window makes at the Threads of its tasks and at the records that its page is made from.
fn looks(cx: &mut TestAppContext, world: &World) {
    for _ in 0..4 {
        settle(cx, world.handle);
    }
}

/// The page of Mira's Thread, as the window gives it from the records now.
fn page_now(cx: &mut TestAppContext, world: &World) -> Rc<Space> {
    looks(cx, world);
    cx.update(|cx| world.ws.read(cx).space_of(MINE, true, cx)).and_then(|given| given.space).expect("the Thread of Mira has a page")
}

#[gpui_kit::test]
fn a_preview_made_again_twice_after_a_restart_is_one_task_on_the_page_and_every_record_stays(cx: &mut TestAppContext) {
    let (world, kept, first) = standing(cx, "delegate-chosen-page", vec![written("note-parser", Kind::Memory, 1, "The parser is written by hand DELC-OLD.")]);
    let seen = note_of(&first, "note-parser");

    // The window is opened again over the same files and a decision is added. Nothing of the card is held in memory, so the preview is made again from the records, under the key that the card of a
    // task has then (its own), and the first is taken back.
    cx.update(|cx| world.ws.update(cx, |ws, _| ws.delegate.extras.clear()));
    press(cx, &world, DelegateAct::Note { key: first.op.clone(), id: seen.id.clone(), revision: seen.revision, add: true });
    let second = card(cx, &world).expect("the card stands again, with the decision chosen");
    assert_ne!(second.op, first.op, "a preview of its own");
    assert_eq!(note_of(&second, "note-parser").stand, DelegateStand::Chosen, "with the decision that was added");
    let space = page_now(cx, &world);
    assert_eq!(space.tasks.iter().map(|task| (task.key.clone(), task.stand)).collect::<Vec<_>>(), vec![(second.op.clone(), Stand::NeedsYou(Need::Yes))], "one line for the work, and it is the preview that stands");

    // The yes is given and the decision is written again in that moment: the card is made again, and the second is taken back too.
    let chat = chat_of(cx, &world, MINE);
    cx.update(|cx| chat.update(cx, |_, cx| cx.emit(ChatEvent::Delegate(DelegateAct::Approve { key: second.key.clone(), op: second.op.clone(), digest: second.digest.clone() }))));
    kept.change(vec![written("note-parser", Kind::Memory, 2, "The parser is made by a generator DELC-NEW.")]);
    settle(cx, world.handle);
    settle(cx, world.handle);
    let third = card(cx, &world).expect("the card stands again, made from what is true now");
    assert!(third.op != second.op && third.op != first.op, "a preview of its own again");

    // A yes to what stands begins the work once, and it comes to an end.
    yes(cx, &world);
    assert_eq!(world.wires.begun().len(), 1, "the work was begun once, for the preview that stood");
    hears(cx, &world, CHILD, &[Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started]);
    looks(cx, &world);
    hears(cx, &world, CHILD, &[Event::Said { text: "Three inputs fail.".into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 2 }]);
    looks(cx, &world);
    let told = with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_row_for_test(&third.op, cx));
    assert!(told.is_ok(), "the result is told in the Thread that handed the task out");

    // The page has one task, finished, where the records have three.
    let space = page_now(cx, &world);
    assert_eq!(space.tasks.iter().map(|task| (task.key.clone(), task.stand)).collect::<Vec<_>>(), vec![(third.op.clone(), Stand::Done)], "the work is one line, and no stopped line stands beside it");
    assert_eq!(space.task_count(), 1, "the Tasks tab counts the work once");
    assert_eq!(space.today.items.iter().map(|item| item.key.clone()).collect::<Vec<_>>(), vec![third.op.clone()], "and so does Today");
    assert!(space.events.iter().all(|event| !event.key.contains(&first.op) && !event.key.contains(&second.op)), "the history has no line for a preview that was changed before it began");
    assert_eq!(tasks_kept(&world), 3, "no record was taken out");

    // What a program is told stays what the records say: the first two were taken back, each says what replaced it, and the last is complete.
    let status = |op: &str| crate::assistant_hand::status_of(&world.stores.tasks, op).expect("a status");
    let (one, two, last) = (status(&first.op), status(&second.op), status(&third.op));
    assert_eq!((one.state, one.replaced_by.as_deref()), ("withdrawn", Some(second.op.as_str())));
    assert_eq!((two.state, two.replaced_by.as_deref()), ("withdrawn", Some(third.op.as_str())));
    assert_eq!((last.state, last.replaced_by), ("complete", None));
}

#[gpui_kit::test]
fn a_forged_removal_after_restore_cannot_strip_the_last_rule(cx: &mut TestAppContext) {
    let (world, kept, first) = standing(cx, "delegate-required-only", vec![written("rule-parser", Kind::Constraint, 1, "Use local files only.")]);
    let row = note_of(&first, "rule-parser");
    press(cx, &world, DelegateAct::Note { key: first.key, id: row.id.clone(), revision: row.revision, add: true });
    let saved = card(cx, &world).expect("a preview with a rule");
    cx.update(|cx| world.ws.update(cx, |ws, _| ws.delegate.extras.clear()));
    press(cx, &world, DelegateAct::Note { key: saved.op.clone(), id: row.id.clone(), revision: row.revision, add: false });
    let restored = card(cx, &world).expect("the saved preview");
    assert_eq!(restored.digest, saved.digest);
    assert_eq!(note_of(&restored, "rule-parser").stand, DelegateStand::Rule);
    kept.change(Vec::new());
    yes(cx, &world);
    assert!(world.wires.begun().is_empty());
    let fresh = card(cx, &world).expect("review the task without the deleted rule");
    assert!(fresh.notice.is_some() && fresh.notes.is_empty());
    assert_ne!(fresh.digest, restored.digest);
}
