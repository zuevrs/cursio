//! What is typed in the two lines of new background work on the card of an assistant, and what becomes of it when the card gives way for a moment, as a real window carries it: the lines are put aside for
//! the assistant and the binding they were typed for, are there again when the card is opened for those and for no one else, show another Project its own, and are gone when a person ends the card.
//! The assistants and the decisions are files of the test's own, and what wakes an assistant is a stand-in that cannot add work, which is all that a refused `Add` is here. No agent is started.

use super::*;
use crate::assistants::agent::Part;
use crate::assistants::id::BindingId;
use crate::assistants::opening::start_over;

/// What is typed in the two lines of the card: when it wakes, and what it should do.
fn type_lines(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, when: &str, what: &str) {
    with(cx, handle, ws, |ws, window, cx| {
        let card = ws.assistants.notes.card.as_ref().expect("the card is open");
        let (line_when, line_what) = (card.when.clone(), card.what.clone());
        line_when.update(cx, |field, cx| field.type_text(when, window, cx));
        line_what.update(cx, |field, cx| field.type_text(what, window, cx));
    });
    cx.run_until_parked();
}

/// What stands in the two lines of the card now.
fn lines_now(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (String, String) {
    ws.read_with(cx, |ws, cx| {
        let card = ws.assistants.notes.card.as_ref().expect("the card is open");
        (card.when.read(cx).text().to_string(), card.what.read(cx).text().to_string())
    })
}

fn typed(when: &str, what: &str) -> (String, String) {
    (when.to_string(), what.to_string())
}

fn nothing() -> (String, String) {
    (String::new(), String::new())
}

/// The Project that new background work would be made in, as the card shows it now.
fn work_in(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<ProjectId> {
    ws.read_with(cx, |ws, _| ws.assistants.notes.card.as_ref().and_then(|card| card.work_place().map(|(project, _)| project.clone())))
}

/// What wakes an assistant is a stand-in that starts nothing and cannot add work: a press on `Add` is refused in words and makes nothing.
fn stand_in(cx: &mut TestAppContext, ws: &Entity<Workspace>) {
    cx.update(|cx| ws.update(cx, |ws, _| ws.assistants.notes.wake = Rc::new(Fake::new(First::Trial, Vec::new()))));
}

/// The binding of the own Thread that the assistant has in its Project.
fn binding_of(store: &Store, who: &Made) -> BindingId {
    store.read().binding_of(&who.id, Part::Talks, &who.project).map(|one| one.id.clone()).expect("the assistant has its own Thread there")
}

/// Mira of a Project of her own, tied to a Thread that a pane holds, with one decision that came from that Thread: the card has a way out to it, and her Background view has its lines.
fn with_a_way_out(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, store: &Store, tag: &str) -> Made {
    tall(cx, handle);
    found_agents(cx, ws, &["claude"]);
    let who = made(cx, ws, store, tag, None);
    tie(store, &who.id, &who.root, "claude", "conversation-1");
    pane_says(cx, ws, HELD, "conversation-1", AgentState::Done);
    changed(cx, ws);
    let from = Source { host: String::new(), agent: "claude".into(), thread: "conversation-1".into(), message: Some(2), task: None, title: "Plan the release".into(), at: 900 };
    keep(store, &who, "Keep the ZIP", Some(from));
    stand_in(cx, ws);
    with(cx, handle, ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx);
    who
}

#[gpui_kit::test]
fn lines_typed_for_new_work_wait_through_a_refused_add_a_look_again_and_a_trip_to_a_thread_and_are_there_again(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "notes-unsent-way", &[(MAIN, "one"), (HELD, "two")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = with_a_way_out(cx, handle, &ws, &store, "unsent-way");
    open_card(cx, handle, &ws, &who.id, View::Background);
    assert_eq!(drawn(cx, handle, &ws, "assistant-notes-wake-add"), ["assistant-notes-wake-add"], "the lines stand where she has had her own Thread");
    type_lines(cx, handle, &ws, "weekdays 09:00", "Look at what changed");

    // A refused `Add` says why and keeps what was typed, and so does a look again at what wakes her.
    press(cx, handle, "assistant-notes-wake-add");
    assert!(fault_of(cx, &ws).is_some(), "the stand-in cannot add work: it is refused in words");
    assert_eq!(lines_now(cx, &ws), typed("weekdays 09:00", "Look at what changed"), "and the lines keep what was typed");
    with(cx, handle, &ws, |ws, _, _| ws.notes_reload());
    assert_eq!(lines_now(cx, &ws), typed("weekdays 09:00", "Look at what changed"), "a look again leaves them alone");

    // The card gives way to the Thread that a decision came from, and the lines wait for her.
    press(cx, handle, "assistant-notes-decisions");
    assert_eq!(drawn(cx, handle, &ws, "assistant-notes-source-"), ["assistant-notes-source-0"], "the decision came from her own Thread, which can be gone to");
    let before = counts(cx, &ws);
    press(cx, handle, "assistant-notes-source-0");
    assert_eq!(ws.read_with(cx, |ws, _| ws.active), 1, "the Thread is in front");
    assert!(!card_is_open(cx, &ws), "and the card gave way to it");
    assert_eq!(counts(cx, &ws), before, "no second Thread was made and no agent was started");

    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx);
    open_card(cx, handle, &ws, &who.id, View::Background);
    assert_eq!(lines_now(cx, &ws), typed("weekdays 09:00", "Look at what changed"), "back in the card, the same words stand in the same lines");
    assert_eq!(fault_of(cx, &ws), None, "the refusal belonged to the card that gave way, and is not told again");
}

#[gpui_kit::test]
fn what_a_person_ends_is_not_kept_not_by_close_not_by_escape_and_not_by_a_click_away(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-unsent-leave", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    tall(cx, handle);
    found_agents(cx, &ws, &["claude"]);
    let who = made(cx, &ws, &store, "unsent-leave", None);
    tie(&store, &who.id, &who.root, "claude", "conversation-1");
    changed(cx, &ws);
    stand_in(cx, &ws);

    open_card(cx, handle, &ws, &who.id, View::Background);
    type_lines(cx, handle, &ws, "every 2h", "Look at the build");
    // A card that is made over again, as the menu of her row makes it, has the lines as they were.
    open_card(cx, handle, &ws, &who.id, View::Background);
    assert_eq!(lines_now(cx, &ws), typed("every 2h", "Look at the build"), "made over again, the lines are what they were");

    // Close ends it, and what was typed does not come back.
    press(cx, handle, "assistant-notes-close");
    assert!(!card_is_open(cx, &ws), "closed");
    open_card(cx, handle, &ws, &who.id, View::Background);
    assert_eq!(lines_now(cx, &ws), nothing(), "Close dropped what was typed");

    // Escape ends it the same way, though the card was made over again with the lines in it.
    type_lines(cx, handle, &ws, "every 3h", "Check the queue");
    open_card(cx, handle, &ws, &who.id, View::Background);
    press(cx, handle, "assistant-notes-background");
    assert_eq!(lines_now(cx, &ws), typed("every 3h", "Check the queue"), "the lines are as they were typed");
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    assert!(!card_is_open(cx, &ws), "Escape leaves");
    open_card(cx, handle, &ws, &who.id, View::Background);
    assert_eq!(lines_now(cx, &ws), nothing(), "and drops what was typed");

    // A click away is the same ending as the others: it goes through the one way that leaves.
    type_lines(cx, handle, &ws, "every 4h", "Read the log");
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_notes(window, cx));
    open_card(cx, handle, &ws, &who.id, View::Background);
    assert_eq!(lines_now(cx, &ws), nothing(), "a click away drops it too");
}

#[gpui_kit::test]
fn each_project_has_its_own_lines_and_what_was_typed_for_one_is_never_added_in_another(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-unsent-places", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    tall(cx, handle);
    found_agents(cx, &ws, &["claude"]);
    let who = made_personal(cx, &ws, &store, "unsent-places");
    let second = project_folder("notes-unsent-places-second");
    let second_project = ProjectId::of("", &second);
    let revision = store.read().get(&who.id).map(|one| one.revision).expect("kept");
    store.allow_folder(&who.id, revision, &second).expect("allowed in a second Project");
    tie(&store, &who.id, &who.root, "claude", "conversation-1");
    tie(&store, &who.id, &second, "claude", "conversation-2");
    changed(cx, &ws);
    stand_in(cx, &ws);

    open_card(cx, handle, &ws, &who.id, View::Background);
    assert_eq!(work_in(cx, &ws), Some(who.project.clone()), "the first Project is the one that work is made in");
    type_lines(cx, handle, &ws, "every 2h", "Look at the first Project");

    // Another Project is picked: its lines are its own, and what was typed is not in them.
    press(cx, handle, "assistant-notes-decisions");
    press(cx, handle, "assistant-notes-place-1");
    press(cx, handle, "assistant-notes-background");
    assert_eq!(work_in(cx, &ws), Some(second_project.clone()), "the second Project is the one that work would be made in now");
    assert_eq!(lines_now(cx, &ws), nothing(), "what was typed for the first Project is not in the lines of the second");
    type_lines(cx, handle, &ws, "weekdays 09:00", "Look at the second Project");
    press(cx, handle, "assistant-notes-wake-add");
    assert!(fault_of(cx, &ws).is_some(), "an Add is refused here, in words");
    assert_eq!(lines_now(cx, &ws), typed("weekdays 09:00", "Look at the second Project"), "and keeps what was typed for the second Project, in the second");

    // Back to the first: its words are there again, and the second's wait.
    press(cx, handle, "assistant-notes-decisions");
    press(cx, handle, "assistant-notes-place-0");
    press(cx, handle, "assistant-notes-background");
    assert_eq!(work_in(cx, &ws), Some(who.project.clone()));
    assert_eq!(lines_now(cx, &ws), typed("every 2h", "Look at the first Project"), "the first Project has the words that were typed for it");

    // A person ends the card: nothing waits for either Project any more.
    press(cx, handle, "assistant-notes-close");
    open_card(cx, handle, &ws, &who.id, View::Background);
    assert_eq!((work_in(cx, &ws), lines_now(cx, &ws)), (Some(who.project.clone()), nothing()), "the first Project has nothing");
    with(cx, handle, &ws, |ws, window, cx| ws.notes_pick_place(1, window, cx));
    assert_eq!((work_in(cx, &ws), lines_now(cx, &ws)), (Some(second_project), nothing()), "and the second has nothing either");
}

#[gpui_kit::test]
fn another_assistant_of_the_same_project_is_never_given_the_lines_and_the_first_has_them_when_it_is_opened_again(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-unsent-other", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    tall(cx, handle);
    found_agents(cx, &ws, &["claude"]);
    let mira = made(cx, &ws, &store, "unsent-other", None);
    let nora = store.create(of_project("Nora", &mira.root.to_string_lossy())).expect("Nora is made");
    tie(&store, &mira.id, &mira.root, "claude", "conversation-1");
    tie(&store, &nora, &mira.root, "claude", "conversation-2");
    changed(cx, &ws);
    stand_in(cx, &ws);

    open_card(cx, handle, &ws, &mira.id, View::Background);
    type_lines(cx, handle, &ws, "every 2h", "Look at the build");
    open_card(cx, handle, &ws, &nora, View::Background);
    assert_eq!(lines_now(cx, &ws), nothing(), "the card of Nora is not given what was typed for Mira");
    type_lines(cx, handle, &ws, "weekdays 09:00", "Check the queue");
    open_card(cx, handle, &ws, &mira.id, View::Background);
    assert_eq!(lines_now(cx, &ws), typed("every 2h", "Look at the build"), "Mira has hers, and not Nora's");
    open_card(cx, handle, &ws, &nora, View::Background);
    assert_eq!(lines_now(cx, &ws), typed("weekdays 09:00", "Check the queue"), "and Nora has hers");
}

#[gpui_kit::test]
fn lines_wait_only_for_the_thread_they_were_typed_over_and_a_thread_begun_over_again_has_lines_of_its_own(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "notes-unsent-thread", &[(MAIN, "one"), (HELD, "two")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = with_a_way_out(cx, handle, &ws, &store, "unsent-thread");
    open_card(cx, handle, &ws, &who.id, View::Background);
    type_lines(cx, handle, &ws, "every 2h", "Look at the build");
    press(cx, handle, "assistant-notes-decisions");
    press(cx, handle, "assistant-notes-source-0");
    assert!(!card_is_open(cx, &ws), "the card gave way to the Thread");

    // Her Thread is begun over again meanwhile: the one that the lines were typed over is closed, and the new one is another binding.
    let first = binding_of(&store, &who);
    start_over(&store, &who.id, &first).expect("the Thread is closed");
    tie(&store, &who.id, &who.root, "claude", "conversation-2");
    changed(cx, &ws);
    assert_ne!(binding_of(&store, &who), first, "it is another binding");
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx);
    open_card(cx, handle, &ws, &who.id, View::Background);
    assert_eq!(lines_now(cx, &ws), nothing(), "what was typed over the Thread before is not put in the lines of the new one");
}
