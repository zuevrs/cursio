//! What a person leaves out of the preview of a task is left out of that task alone. Put the card away and ask for it again, and the preview is the one it was, with the passage still out, and looking
//! at it makes no new task and no new yes. Another assistant that asks for the very same work in the same Project has a card of its own: it begins with everything, what its person leaves out of it
//! is not what was left out of the first card, and neither card is made again, taken back or said yes to by what is done on the other. What the card says that the work may do (read, not edit) is the
//! same on every preview that is made again.
//!
//! The window is GPUI's test platform; the assistants, the tasks and the yes's are files of the test's own; the agents that do the work are `Wires`, which write down what they were asked. Not run by
//! these: a native pointer, a model, a real agent or account, or the hand-off card of a switch of agents (`handoff_records_window_tests.rs` has that one).

use super::copy_scope::{bring_to_front, card_over};
use super::*;

#[test]
fn reviewing_a_passage_shows_every_line_that_the_worker_can_receive() {
    let passage = format!("{}Confirm with the owner first.\n", "a line from the conversation\n".repeat(30));
    assert_eq!(super::super::lines_of(&passage).join("\n"), passage);
}
use crate::workspace::assistants_tests::changed;

const TITLE: &str = "Check the parser";
/// The words of the passage that goes along with the task unless a person leaves it out.
const PASSAGE: &str = "unexpected token at line 4";

/// What the Thread in `pane` tells the window when a control of its card is pressed.
fn press_in(cx: &mut TestAppContext, world: &World, pane: PaneId, act: DelegateAct) {
    let chat = chat_of(cx, world, pane);
    cx.update(|cx| chat.update(cx, |_, cx| cx.emit(ChatEvent::Delegate(act))));
    settle(cx, world.handle);
    settle(cx, world.handle);
}

/// Bo, another assistant of the same Project, whose Thread is the one in `OTHER`: its agent has said which conversation it is, and the records tie Bo to it.
fn bo_in_other(cx: &mut TestAppContext, world: &World) -> AssistantId {
    let people = world.stores.people.clone();
    let bo = people.create(Draft { talks: seat("claude"), works: Some(seat("codex")), ..of_project("Bo", &world.root.to_string_lossy()) }).expect("Bo is made");
    tie(&people, &bo, &world.root, "claude", &format!("{}-other", world.tag));
    changed(cx, &world.ws);
    bo
}

/// Whether the part `id` of the card is among the parts that are left out of it.
fn is_out(offer: &DelegateOffer, id: &str) -> bool {
    offer.pieces.iter().any(|piece| piece.id == id && piece.out)
}

/// Whether the part `id` of the card goes along with the task.
fn goes(offer: &DelegateOffer, id: &str) -> bool {
    offer.pieces.iter().any(|piece| piece.id == id && !piece.out)
}

/// The tasks for which a yes still stands, waiting or given: a preview that was made again is not among them.
fn standing_yeses(world: &World) -> Vec<String> {
    world.stores.grants.read().grants().iter().filter(|grant| matches!(grant.state, GrantState::Offered | GrantState::Given)).map(|grant| grant.operation.to_string()).collect()
}

#[gpui_kit::test]
fn a_passage_left_out_of_one_task_stays_out_when_the_card_is_put_away_and_asked_for_again(cx: &mut TestAppContext) {
    let world = world(cx, "left-out-away");
    open_mira(cx, &world);
    propose(cx, &world, proposal(TITLE, &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    let first = card(cx, &world).expect("a card stands");
    assert!(goes(&first, "p0") && goes(&first, "f0"), "all that was asked to go along goes, until a person says otherwise: {first:?}");

    // The passage is left out for this task: the preview is made again without it, under the same card, and the yes that waited for the old preview does not stand.
    press(cx, &world, DelegateAct::Choose { key: first.key.clone(), piece: "p0".to_string(), out: true });
    let second = card(cx, &world).expect("the card stands again");
    let prior = crate::assistant_hand::status_of(&world.stores.tasks, &first.op).expect("old status");
    assert_eq!(prior.state, "withdrawn");
    assert_eq!(prior.replaced_by.as_deref(), Some(second.op.as_str()));
    let current = crate::assistant_hand::status_of(&world.stores.tasks, &second.op).expect("new status");
    assert!(current.replaced_by.is_none());
    assert_eq!(second.key, first.key, "it is the same card");
    assert_ne!(second.op, first.op, "the preview was made again, and the old one is taken back");
    assert!(is_out(&second, "p0") && goes(&second, "f0"), "the passage is out and the file still goes: {second:?}");
    assert_eq!(standing_yeses(&world), vec![second.op.clone()], "the one yes that stands is the one for the preview that stands");
    let made = (tasks_kept(&world), world.stores.grants.read().grants().len());

    // Put away, and asked for again from the card of the agents: it is the card it was, and looking made nothing.
    click(cx, world.handle, "chat-delegate", "chat-delegate-later");
    assert!(!drawn(cx, &world).iter().any(|one| one == "chat-delegate"), "the card is put away");
    press_chip(cx, world.handle, "chat-foot-chip-agents");
    click(cx, world.handle, "chat-delegate", "chat-delegate-show-0");
    let third = card(cx, &world).expect("asked for again, the card stands");
    assert_eq!((third.key.as_str(), third.op.as_str(), third.digest.as_str()), (second.key.as_str(), second.op.as_str(), second.digest.as_str()), "the same preview, not one made again");
    assert!(is_out(&third, "p0") && goes(&third, "f0"), "what was left out is still left out, and the rest still goes: {third:?}");
    assert_eq!((tasks_kept(&world), world.stores.grants.read().grants().len()), made, "no task and no yes was made by looking");
    assert!(world.wires.begun().is_empty(), "and nothing was handed over by looking");

    // The yes to what stands hands over what stands: the file, and not the passage, with the right the card named.
    yes(cx, &world);
    let begun = world.wires.begun();
    assert_eq!(begun.len(), 1, "one start, for the one preview that was said yes to");
    assert!(begun[0].first_message.contains("src/parser.rs"), "the file that stayed goes: {}", begun[0].first_message);
    assert!(!begun[0].first_message.contains(PASSAGE), "the passage that was left out does not go: {}", begun[0].first_message);
    assert_eq!(begun[0].access, Access::Read, "a task that was asked to read only still only reads");
    assert_eq!(task_of(&world, &first.op).phase, Phase::Ended, "the preview that was made again is over");
    let given = world.stores.grants.read().grants().iter().find(|grant| grant.operation.to_string() == second.op).cloned().expect("the yes for the preview that stood");
    assert_eq!(given.by, Some(By::Person), "a person gave it");
    assert!(world.stores.grants.read().rules().is_empty(), "and no rule was made of it");
}

#[gpui_kit::test]
fn what_one_assistant_left_out_is_not_left_out_for_another_and_each_card_keeps_its_own(cx: &mut TestAppContext) {
    let world = world(cx, "left-out-bo");
    let bo = bo_in_other(cx, &world);

    // Mira's card: the passage is left out of her task.
    propose(cx, &world, proposal(TITLE, &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    let first = card(cx, &world).expect("Mira's card stands");
    press(cx, &world, DelegateAct::Choose { key: first.key.clone(), piece: "p0".to_string(), out: true });
    let mira = card(cx, &world).expect("Mira's card stands again");
    assert!(is_out(&mira, "p0") && goes(&mira, "f0"), "the passage is out of Mira's task: {mira:?}");

    // Bo asks for the very same work in the same Project: its card asks again, with everything on it, and none of what was left out of Mira's is out of it.
    bring_to_front(cx, &world, OTHER);
    let asked = with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_propose(OTHER, proposal(TITLE, &[]), window, cx)).expect("Bo's proposal is taken");
    let Proposed::Asked { op: bo_op } = asked else { panic!("what was decided on Mira's card is no yes for Bo: {asked:?}") };
    for _ in 0..3 {
        settle(cx, world.handle);
    }
    let theirs = card_over(cx, &world, OTHER).expect("a card stands over the field of Bo's Thread");
    assert_eq!((theirs.recipient.as_str(), theirs.op.as_str()), ("Bo", bo_op.as_str()), "it is Bo's, for Bo's own task");
    assert_ne!(theirs.op, mira.op, "and not Mira's preview");
    assert!(goes(&theirs, "p0") && goes(&theirs, "f0"), "Bo's card begins with everything, as a card that was never changed: {theirs:?}");
    assert!(!theirs.edits && !mira.edits, "both are asked to read only");
    assert_eq!(task_of(&world, &bo_op).owner, bo, "the task is Bo's");
    assert!(world.wires.begun().is_empty(), "nothing was begun by asking");

    // The file is left out of Bo's task from Bo's Thread: Mira's card is neither made again nor changed by it, and Bo's passage still goes.
    press_in(cx, &world, OTHER, DelegateAct::Choose { key: theirs.key.clone(), piece: "f0".to_string(), out: true });
    let bos = card_over(cx, &world, OTHER).expect("Bo's card stands again");
    assert!(is_out(&bos, "f0") && goes(&bos, "p0"), "the file is out of Bo's task and the passage goes: {bos:?}");
    bring_to_front(cx, &world, MINE);
    let hers = card(cx, &world).expect("Mira's card stands");
    assert_eq!((hers.key.as_str(), hers.op.as_str(), hers.digest.as_str()), (mira.key.as_str(), mira.op.as_str(), mira.digest.as_str()), "Mira's preview is the one it was");
    assert!(is_out(&hers, "p0") && goes(&hers, "f0"), "the passage is still out of Mira's task and the file still goes: {hers:?}");

    // Bo's no takes back Bo's task and no other: Mira's card, her preview and her yes stand as they were.
    bring_to_front(cx, &world, OTHER);
    press_in(cx, &world, OTHER, DelegateAct::Decline { key: bos.key.clone(), op: bos.op.clone() });
    assert!(card_over(cx, &world, OTHER).is_none(), "Bo's card is gone");
    assert_eq!(task_of(&world, &bos.op).phase, Phase::Ended, "Bo's task is taken back");
    bring_to_front(cx, &world, MINE);
    let hers = card(cx, &world).expect("Mira's card still stands");
    assert_eq!((hers.op.as_str(), hers.digest.as_str()), (mira.op.as_str(), mira.digest.as_str()), "Mira's preview is still the one it was");
    assert!(is_out(&hers, "p0") && goes(&hers, "f0"), "and the passage is still out of it: {hers:?}");
    assert_eq!(standing_yeses(&world), vec![mira.op.clone()], "the one yes that stands is Mira's, for the preview that stands");

    // Her yes hands over her task, without the passage: Bo's choice and Bo's no are not in it, and the right is the one that she was asked for.
    yes(cx, &world);
    let begun = world.wires.begun();
    assert_eq!(begun.len(), 1, "one start");
    assert!(begun[0].first_message.contains("src/parser.rs") && !begun[0].first_message.contains(PASSAGE), "the file goes and the passage does not: {}", begun[0].first_message);
    assert_eq!(begun[0].access, Access::Read, "still only to read");
    assert_eq!(task_of(&world, &mira.op).phase, Phase::Running, "the task of the preview that stood runs");
    assert_ne!(task_of(&world, &mira.op).owner, bo, "and it is not Bo's");
}
