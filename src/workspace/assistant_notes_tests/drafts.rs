//! What is typed for a new decision on the card of an assistant and not saved (`Unsaved`), and what becomes of it when another Project is shown, when the card gives way to the Thread that a decision came
//! from, and when a person ends the card: it waits for the assistant and the Project it was typed for, is given back to those once and to nothing else, and a press on `Save` keeps in a Project only what
//! was typed for that Project. Two Projects that are called alike are told apart on the card by where they are. The assistants and the decisions are files of the test's own; no agent is started.

use super::*;
use crate::workspace::assistant_notes::Unsaved;

fn assistant() -> AssistantId {
    AssistantId::fresh(|_| false).expect("an id")
}

fn project(root: &str) -> ProjectId {
    ProjectId::of("", std::path::Path::new(root))
}

#[gpui_kit::test]
fn scripted_typing_reaches_the_decision_field_before_the_pane(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "notes-script", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made(cx, &ws, &store, "script", None);
    open_card(cx, handle, &ws, &who.id, View::Decisions);
    press(cx, handle, "assistant-notes-draft");
    with(cx, handle, &ws, |ws, window, cx| ws.type_text("Prefer short answers", window, cx));
    cx.run_until_parked();
    assert_eq!(draft_text(cx, &ws), "Prefer short answers");
    press(cx, handle, "assistant-notes-save");
    assert_eq!(told(&store, &who, "claude", "new-talk"), 1);
}

#[test]
fn words_come_back_once_for_the_same_assistant_and_project_and_for_nothing_else() {
    let (mira, nora) = (assistant(), assistant());
    let (one, two) = (project("/projects/one"), project("/projects/two"));
    let mut unsaved = Unsaved::default();
    unsaved.set_aside(&mira, &one, "Keep the ZIP");

    assert_eq!(unsaved.take(&nora, &one), None, "not given to another assistant");
    assert_eq!(unsaved.take(&mira, &two), None, "and not to another Project");
    assert_eq!(unsaved.take(&mira, &one), Some("Keep the ZIP".to_string()), "what they were typed for has them, as they were typed");
    assert_eq!(unsaved.take(&mira, &one), None, "and only once");
}

#[test]
fn words_that_say_nothing_keep_nothing_and_let_go_of_what_was_kept() {
    let (mira, one) = (assistant(), project("/projects/one"));
    let mut unsaved = Unsaved::default();

    unsaved.set_aside(&mira, &one, "Keep the ZIP");
    unsaved.set_aside(&mira, &one, "   ");
    assert_eq!(unsaved.take(&mira, &one), None, "a line that was emptied is not brought back as it was");
    unsaved.set_aside(&mira, &one, "Keep the ZIP");
    unsaved.set_aside(&mira, &one, "Keep the zip, and say so");
    assert_eq!(unsaved.take(&mira, &one), Some("Keep the zip, and say so".to_string()), "later words take the place of earlier ones");
}

#[test]
fn an_assistant_that_is_left_keeps_none_and_a_project_that_was_taken_back_takes_its_words_along() {
    let (mira, nora) = (assistant(), assistant());
    let (one, two) = (project("/projects/one"), project("/projects/two"));
    let mut unsaved = Unsaved::default();
    unsaved.set_aside(&mira, &one, "Keep the ZIP");
    unsaved.set_aside(&mira, &two, "Use the staging bucket");
    unsaved.set_aside(&nora, &two, "Run the linter first");

    unsaved.keep_in(&mira, &[&one]);
    assert_eq!(unsaved.take(&mira, &two), None, "what was typed for a Project that she may not work in any more is gone");
    assert_eq!(unsaved.take(&nora, &two), Some("Run the linter first".to_string()), "and what was typed for another assistant in it is not");
    assert_eq!(unsaved.take(&mira, &one), Some("Keep the ZIP".to_string()), "the Project that she keeps has its words");

    unsaved.set_aside(&mira, &one, "Keep the ZIP");
    unsaved.set_aside(&mira, &two, "Use the staging bucket");
    unsaved.forget(&mira);
    assert_eq!((unsaved.take(&mira, &one), unsaved.take(&mira, &two)), (None, None), "a person who ends the card leaves none for her");
}

#[test]
fn only_a_few_sets_of_words_are_kept_and_the_oldest_goes_first() {
    let mira = assistant();
    let mut unsaved = Unsaved::default();
    for number in 0..12 {
        unsaved.set_aside(&mira, &project(&format!("/projects/{number}")), "Keep the ZIP");
    }
    assert_eq!(unsaved.take(&mira, &project("/projects/0")), None, "the oldest was let go of");
    assert_eq!(unsaved.take(&mira, &project("/projects/11")), Some("Keep the ZIP".to_string()), "the newest is kept");
}

/// The personal assistant that `made_personal` gives is allowed in a second Project of this test's own as well. Says that Project.
fn allowed_again(store: &Store, who: &Made, tag: &str) -> ProjectId {
    let second = project_folder(&format!("notes-{tag}"));
    let revision = store.read().get(&who.id).map(|one| one.revision).expect("kept");
    store.allow_folder(&who.id, revision, &second).expect("allowed in a second Project").project
}

/// What the file of the decisions keeps: the words of each decision and the Project it is kept in.
fn kept_words(who: &Made) -> Vec<(String, ProjectId)> {
    who.memory.read().all().iter().map(|one| (one.text.clone(), one.project.clone())).collect()
}

#[gpui_kit::test]
fn words_typed_for_one_project_are_not_in_the_line_of_another_and_save_keeps_them_only_where_they_were_typed(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-unsaved-places", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    tall(cx, handle);
    let who = made_personal(cx, &ws, &store, "unsaved-places");
    let second = allowed_again(&store, &who, "unsaved-places-second");
    open_card(cx, handle, &ws, &who.id, View::Decisions);
    press(cx, handle, "assistant-notes-place-0");
    type_in(cx, handle, &ws, "Keep the ZIP");

    // The second Project is shown: its line is its own, and a press on Save there has nothing to keep, so that what was typed for the first is not written in the second.
    press(cx, handle, "assistant-notes-place-1");
    assert_eq!(draft_text(cx, &ws), "", "the line of the second Project is not given what was typed for the first");
    press(cx, handle, "assistant-notes-save");
    assert!(who.memory.read().all().is_empty(), "nothing is kept in either Project");
    type_in(cx, handle, &ws, "Use the staging bucket");

    // Back to the first: its own words are in the line, as they were typed, and are kept there.
    press(cx, handle, "assistant-notes-place-0");
    assert_eq!(draft_text(cx, &ws), "Keep the ZIP", "back in the first Project its own words are in the line");
    press(cx, handle, "assistant-notes-save");
    assert_eq!(kept_words(&who), [("Keep the ZIP".to_string(), who.project.clone())], "kept in the first Project and in no other");
    assert_eq!(draft_text(cx, &ws), "", "and the line of the first is empty for the next one");

    // The second still has what was typed for it, and keeps it in itself alone.
    press(cx, handle, "assistant-notes-place-1");
    assert_eq!(draft_text(cx, &ws), "Use the staging bucket", "the second Project has the words that were typed for it");
    press(cx, handle, "assistant-notes-save");
    let kept = kept_words(&who);
    assert_eq!(kept.len(), 2, "two decisions are kept: {kept:?}");
    assert!(kept.contains(&("Keep the ZIP".to_string(), who.project.clone())), "the first is still in the first Project: {kept:?}");
    assert!(kept.contains(&("Use the staging bucket".to_string(), second)), "and the second in the second: {kept:?}");
}

#[gpui_kit::test]
fn a_refused_save_leaves_the_words_in_the_project_they_were_typed_for_and_in_no_other(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-unsaved-fail", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    tall(cx, handle);
    let who = made_personal(cx, &ws, &store, "unsaved-fail");
    allowed_again(&store, &who, "unsaved-fail-second");
    // The decisions are to be kept under a file, where no folder can be made.
    let dir = crate::testkit::scratch::fresh("notes-unsaved-blocked");
    std::fs::create_dir_all(&dir).expect("a folder");
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, "a file").expect("a file");
    let broken = Memory::at(blocker.join("decisions.json")).with_clock(|| 1_000);
    cx.update(|cx| ws.update(cx, |ws, _| ws.assistants.notes.memory = broken.clone()));

    open_card(cx, handle, &ws, &who.id, View::Decisions);
    press(cx, handle, "assistant-notes-place-0");
    type_in(cx, handle, &ws, "Keep the ZIP");
    press(cx, handle, "assistant-notes-save");
    assert!(fault_of(cx, &ws).is_some(), "the refusal is said in words");
    assert_eq!(draft_text(cx, &ws), "Keep the ZIP", "what was typed is still in the line of the first Project, for another try");

    // The second Project is not given the words and is not told of a refusal that was not its own; a press there keeps and writes nothing.
    press(cx, handle, "assistant-notes-place-1");
    assert_eq!(draft_text(cx, &ws), "", "the second Project is not given them");
    assert_eq!(fault_of(cx, &ws), None, "and is not told of a refusal that was not its own");
    press(cx, handle, "assistant-notes-save");
    assert!(broken.read().all().is_empty() && !who.file.exists(), "nothing was kept and no file was written");
    press(cx, handle, "assistant-notes-place-0");
    assert_eq!(draft_text(cx, &ws), "Keep the ZIP", "the words are in the first Project, where they were typed");
}

#[gpui_kit::test]
fn words_typed_for_each_project_wait_through_a_trip_to_the_thread_a_decision_came_from_and_go_to_that_project_alone(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "notes-unsaved-source", &[(MAIN, "one"), (HELD, "two")]);
    let (_guard, handle, ws, _clock) = opened;
    tall(cx, handle);
    found_agents(cx, &ws, &["claude"]);
    let who = made_personal(cx, &ws, &store, "unsaved-source");
    allowed_again(&store, &who, "unsaved-source-second");
    tie(&store, &who.id, &who.root, "claude", "conversation-1");
    pane_says(cx, &ws, HELD, "conversation-1", AgentState::Done);
    changed(cx, &ws);
    let from = Source { host: String::new(), agent: "claude".into(), thread: "conversation-1".into(), message: Some(2), task: None, title: "Plan the release".into(), at: 900 };
    keep(&store, &who, "Keep the ZIP", Some(from));
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx);

    // Words are typed for the second Project and then for the first, and the first has a decision that came from a Thread.
    open_card(cx, handle, &ws, &who.id, View::Decisions);
    press(cx, handle, "assistant-notes-place-1");
    type_in(cx, handle, &ws, "Use the staging bucket");
    press(cx, handle, "assistant-notes-place-0");
    type_in(cx, handle, &ws, "half typed");
    let before = counts(cx, &ws);
    press(cx, handle, "assistant-notes-source-0");
    assert!(!card_is_open(cx, &ws), "the card gave way to the Thread");
    assert_eq!(counts(cx, &ws), before, "no second Thread was made and no agent was started");

    // Back in the card, each Project has the words that were typed for it, and neither has the other's.
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx);
    open_card(cx, handle, &ws, &who.id, View::Decisions);
    press(cx, handle, "assistant-notes-place-1");
    assert_eq!(draft_text(cx, &ws), "Use the staging bucket", "the second Project has what was typed for it, and not what was typed for the first");
    press(cx, handle, "assistant-notes-place-0");
    assert_eq!(draft_text(cx, &ws), "half typed", "and the first has its own");

    // A person who ends the card keeps neither.
    press(cx, handle, "assistant-notes-close");
    open_card(cx, handle, &ws, &who.id, View::Decisions);
    press(cx, handle, "assistant-notes-place-1");
    assert_eq!(draft_text(cx, &ws), "", "Close dropped what was typed for the second");
    press(cx, handle, "assistant-notes-place-0");
    assert_eq!(draft_text(cx, &ws), "", "and for the first");
}

#[gpui_kit::test]
fn two_projects_of_one_name_are_told_apart_on_the_chips_and_each_decision_is_kept_in_the_one_that_is_shown(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-twins", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    tall(cx, handle);
    let base = crate::testkit::scratch::fresh("notes-twins-folders");
    let (first, second) = (base.join("one").join("repo"), base.join("two").join("repo"));
    for folder in [&first, &second] {
        std::fs::create_dir_all(folder).expect("made");
    }
    let (first, second) = (std::fs::canonicalize(first).expect("there"), std::fs::canonicalize(second).expect("there"));
    let id = store.create(personal("Mira")).expect("made");
    for folder in [&first, &second] {
        let revision = store.read().get(&id).map(|one| one.revision).expect("kept");
        store.allow_folder(&id, revision, folder).expect("allowed in both");
    }
    let who = kept_in(cx, &ws, "notes-twins", id, first.clone());
    let projects: Vec<ProjectId> = store.read().get(&who.id).map(|one| one.allowed.iter().map(|allowed| allowed.project.clone()).collect()).unwrap_or_default();
    assert_eq!(projects.len(), 2, "the premise: it is allowed in both folders");

    // The two chips do not read the same: each says where its folder is, so that a decision is never kept somewhere that a person cannot tell.
    open_card(cx, handle, &ws, &who.id, View::Decisions);
    let names = ws.read_with(cx, |ws, _| ws.assistants.notes.card.as_ref().map(|card| card.place_names())).expect("the card is open");
    assert_eq!(names.len(), 2);
    assert_ne!(names[0], names[1], "two chips that read the same would leave a person to guess: {names:?}");
    assert!(names[0].contains("one") && names[1].contains("two"), "each says where its folder is: {names:?}");

    // The conversation belongs to the second repo even while the first folder is current.
    with(cx, handle, &ws, |ws, window, cx| {
        ws.leave_assistant_notes(window, cx);
        ws.open_assistant_notes_in(who.id.clone(), View::Decisions, Some(&project("/unrelated")), window, cx);
        assert!(ws.assistants.notes.card.is_none(), "a missing Project must not fall back to the first folder");
        ws.open_assistant_notes_in(who.id.clone(), View::Decisions, Some(&projects[1]), window, cx);
    });
    let selected = ws.read_with(cx, |ws, _| ws.assistants.notes.card.as_ref().and_then(|card| card.project().cloned()));
    assert_eq!(selected.as_ref(), Some(&projects[1]));

    // A different decision is saved in each, and each is kept in the Project that was shown when it was saved.
    press(cx, handle, "assistant-notes-place-0");
    type_in(cx, handle, &ws, "Keep the ZIP");
    press(cx, handle, "assistant-notes-save");
    press(cx, handle, "assistant-notes-place-1");
    let work = ws.read_with(cx, |ws, _| ws.assistants.notes.card.as_ref().and_then(|card| card.work_place().map(|(_, name)| name.to_string())));
    assert_eq!(work, Some(names[1].clone()), "the place that new work is made in is named as its chip is");
    type_in(cx, handle, &ws, "Use the staging bucket");
    press(cx, handle, "assistant-notes-save");
    let kept = kept_words(&who);
    assert_eq!(kept.len(), 2, "two decisions are kept: {kept:?}");
    assert!(kept.contains(&("Keep the ZIP".to_string(), projects[0].clone())), "the first in the first folder: {kept:?}");
    assert!(kept.contains(&("Use the staging bucket".to_string(), projects[1].clone())), "and the second in the second folder, though both are called repo: {kept:?}");
}

#[gpui_kit::test]
fn switching_projects_cannot_discard_or_redirect_an_edit(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-edit-place", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    tall(cx, handle);
    let who = made_personal(cx, &ws, &store, "edit-place");
    allowed_again(&store, &who, "edit-place-second");
    keep(&store, &who, "Keep the ZIP", None);
    open_card(cx, handle, &ws, &who.id, View::Decisions);
    press(cx, handle, "assistant-notes-place-0");
    type_in(cx, handle, &ws, "Draft");
    press(cx, handle, "assistant-notes-edit-0");
    retype(cx, handle, &ws, "Keep the archive");
    press(cx, handle, "assistant-notes-place-1");
    assert!(fault_of(cx, &ws).is_some());
    press(cx, handle, "assistant-notes-edit-save-0");
    assert_eq!(kept_words(&who), [("Keep the archive".to_string(), who.project.clone())]);
    assert_eq!(draft_text(cx, &ws), "Draft");
}
