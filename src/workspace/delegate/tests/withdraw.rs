//! What stands for a handoff when a person takes an assistant's access back while a preview waits for a yes (`delegate.rs`, `assistant_sheet.rs`, `assistants.rs`): the card goes with the access, the
//! task that was written for it is withdrawn, and a yes that still arrives for it starts nothing. Only what the sheet and the list of the assistants already do is used; the doors of the work are
//! stand-ins that write down what they were asked, so that no agent is started and no permission is changed.

use super::*;
use crate::assistants::record::Scope;

/// The assistant of this name as the list keeps it now, one that was put away included: what a change of it is asked with.
fn assistant_named(world: &World, name: &str) -> (AssistantId, u64) {
    let people = world.stores.people.read();
    let one = people.all().iter().find(|one| one.name == name).expect("the assistant is kept");
    (one.id.clone(), one.revision)
}

/// The tasks that the cards over the field of the Thread of `pane` stand for.
fn offers_in(cx: &mut TestAppContext, world: &World, pane: PaneId) -> Vec<String> {
    cx.update(|cx| world.ws.read(cx).delegation_of(pane, cx).offers.iter().map(|offer| offer.op.clone()).collect())
}

fn sheet_is_shut(cx: &mut TestAppContext, world: &World) -> bool {
    cx.update(|cx| world.ws.read(cx).assistants.sheet.is_none())
}

#[gpui_kit::test]
fn putting_an_assistant_away_takes_back_what_waited_for_its_yes_and_a_late_yes_starts_nothing(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-away");
    let Proposed::Asked { op } = propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken") else { panic!("a card waits for a person") };
    settle(cx, world.handle);
    let offer = card(cx, &world).expect("the card stands over the field");

    let (mira, seen) = assistant_named(&world, "Mira");
    with(cx, world.handle, &world.ws, |ws, _, cx| ws.archive_assistant(&mira, seen, cx));
    settle(cx, world.handle);
    assert!(card(cx, &world).is_none(), "no card stands for an assistant that was put away");
    let task = task_of(&world, &op);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "the task is withdrawn, as it is when a person says not to hand it over");
    assert_eq!(crate::assistant_hand::standing(task.phase, task.outcome), "withdrawn", "and the tool that asked reads so");
    assert!(world.stores.grants.read().grants().iter().all(|grant| matches!(grant.state, GrantState::Revoked { .. })), "no yes stands for it");

    // The press of a card that was drawn before is no yes.
    press(cx, &world, DelegateAct::Approve { key: offer.key.clone(), op: offer.op.clone(), digest: offer.digest.clone() });
    assert!(world.wires.begun().is_empty(), "nothing was handed over");
    assert_eq!(task_of(&world, &op).phase, Phase::Ended);

    // Bringing the assistant back brings back its name and nothing that was asked of it.
    let (_, revision) = assistant_named(&world, "Mira");
    with(cx, world.handle, &world.ws, |ws, _, cx| ws.restore_assistant(&mira, revision, cx));
    settle(cx, world.handle);
    assert!(card(cx, &world).is_none(), "the old card does not come back with the assistant");
    assert!(world.wires.begun().is_empty());
}

#[gpui_kit::test]
fn taking_a_project_back_in_the_sheet_takes_back_what_waited_for_a_yes_in_it_and_nothing_else(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-sheet");
    let there = std::fs::canonicalize(crate::testkit::scratch::fresh("delegate-sheet-there")).expect("a folder");
    let (here_text, there_text) = (world.root.to_string_lossy().into_owned(), there.to_string_lossy().into_owned());
    let allowed = |root: &str| of_project("Wren", root).allowed.remove(0);
    let wren = world
        .stores
        .people
        .create(Draft { scope: Scope::Personal, allowed: vec![allowed(&here_text), allowed(&there_text)], talks: seat("claude"), works: Some(seat("codex")), ..of_project("Wren", &here_text) })
        .expect("Wren is made");
    tie(&world.stores.people, &wren, &world.root, "claude", &format!("{}-other", world.tag));
    // What Mira asked waits too: the sheet of Wren is not for it.
    let Proposed::Asked { op: mira_op } = propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken") else { panic!("a card waits for a person") };
    let asked = with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_propose(OTHER, proposal("Read the log", &[]), window, cx)).expect("the proposal is taken");
    let Proposed::Asked { op } = asked else { panic!("a card waits for a person: {asked:?}") };
    settle(cx, world.handle);
    assert_eq!(offers_in(cx, &world, OTHER).len(), 1, "the card stands in the Thread of the assistant that asked");

    // The Project is unticked in the sheet and the sheet is saved: nothing else of the sheet is changed.
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.open_assistant_sheet(Some(wren.clone()), window, cx));
    with(cx, world.handle, &world.ws, |ws, _, _| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        sheet.fields.folders.retain(|folder| folder.to_string_lossy() != here_text);
    });
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.save_assistant_sheet(window, cx));
    settle(cx, world.handle);
    assert!(sheet_is_shut(cx, &world), "the change was saved");
    assert!(world.stores.people.read().get(&wren).is_some_and(|one| one.allowed.iter().all(|allowed| allowed.root != here_text)), "the Project was taken back");

    assert!(offers_in(cx, &world, OTHER).is_empty(), "no card stands for the Project that was taken back");
    let task = task_of(&world, &op);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)));
    assert!(world.wires.begun().is_empty(), "nothing was handed over");
    assert_eq!(task_of(&world, &mira_op).phase, Phase::Proposed, "what another assistant asked is left as it was");
    assert!(card(cx, &world).is_some(), "and its card stands");
}

#[gpui_kit::test]
fn a_save_that_takes_nothing_back_leaves_what_waits_and_its_yes_still_hands_over_once(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-keep");
    let Proposed::Asked { op } = propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken") else { panic!("a card waits for a person") };
    settle(cx, world.handle);

    let (mira, _) = assistant_named(&world, "Mira");
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.open_assistant_sheet(Some(mira.clone()), window, cx));
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.save_assistant_sheet(window, cx));
    settle(cx, world.handle);
    assert!(sheet_is_shut(cx, &world), "the change was saved");
    let offer = card(cx, &world).expect("what waited for a yes still waits");
    assert_eq!(offer.op, op, "it is the same preview");
    assert_eq!(task_of(&world, &op).phase, Phase::Proposed);
    assert!(world.wires.begun().is_empty(), "saving a sheet hands nothing over");

    yes(cx, &world);
    assert_eq!(world.wires.begun().len(), 1, "a person who says yes to it hands it over, once");
}
