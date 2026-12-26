//! Handing something to an assistant from the Thread that it was named in (`handover_card.rs`): the rows that the list of `@` is given, the card that says what would go, and that an assistant that
//! was put away, taken out of the Project or whose agent is gone between the choice and the press receives nothing. A real window of GPUI's test platform with stand-in panes; the assistants are
//! kept in a file of the test's own and the agents are the ones the test says are on the path. No agent is started: the press that would begin a Thread is not made here, and the one that goes to a Thread
//! that is open is (it makes none). What the field of a Thread does with a choice is `chat_ui/window_tests/at_assistants.rs`.

use super::assistants_tests::{changed, counts, found_agents, pane_says, project_folder, scene, three_agents, tie, with};
use super::popover_kit::{arrived, click, spots};
use super::profile_tab::NoProgramsOnPath;
use super::sidebar_hide_tests::settle;
use super::*;
use crate::testkit::assistants::{of_project, personal, seat};
use crate::assistants::id::AssistantId;
use crate::assistants::record::Draft;
use crate::assistants::sheet::Reach;
use crate::assistants::store::Store;
use crate::chat_offer::AssistantRow;
use crate::chat_ui::Handing;
use crate::wire::AgentState;
use gpui_kit::TestAppContext;
use std::path::{Path, PathBuf};

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const SOURCE: PaneId = 9771;
const HELD: PaneId = 9772;
const THIRD: PaneId = 9773;
const FOURTH: PaneId = 9774;

/// What a Thread holds when an assistant is named in it.
fn handing(id: &AssistantId, words: &str, selection: &str, files: &[String]) -> Handing {
    Handing {
        assistant: id.as_str().to_string(),
        words: words.to_string(),
        selection: selection.to_string(),
        files: files.to_vec(),
        repeats: Vec::new(),
        typed: "@Mira".to_string(),
        at: 0,
        draft: format!("@Mira {words}"),
    }
}

/// The Thread in `pane` works in `root`.
fn works_in(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId, root: &Path) {
    let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(root.to_path_buf())));
}

fn conversation(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId, root: &Path, agent: &str, session: &str) {
    pane_says(cx, ws, pane, session, AgentState::Done);
    let terminal = ws.read_with(cx, |ws, _| ws.panes[&pane].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, cx| {
        terminal.status.as_mut().expect("the pane reported its session").agent = Some(agent.to_string());
        // A ready Hello is a replay. Without Reset the receiver must wait for the full
        // history and cannot yet verify which folder would receive the draft.
        terminal.hears(&[crate::chat::Event::Reset, crate::chat::Event::Hello {
            who: agent.to_string(),
            cwd: root.to_string_lossy().into_owned(),
            ready: true,
            session: Some(session.to_string()),
        }], cx);
    }));
}

/// A window with a Thread (`SOURCE`) and another (`HELD`) in a Project of this test's own, the agent claude on the path, and Mira, a Project assistant of that Project that talks with it.
fn world(cx: &mut TestAppContext, tag: &str) -> (super::tab_list_rows_tests::Opened, Store, PathBuf, AssistantId) {
    let (opened, store) = scene(cx, tag, &[(SOURCE, "one"), (HELD, "two")]);
    found_agents(cx, &opened.2, &["claude", "codex"]);
    let root = project_folder(&format!("handover-{tag}"));
    works_in(cx, &opened.2, SOURCE, &root);
    works_in(cx, &opened.2, HELD, &root);
    let id = store.create(Draft { talks: seat("claude"), ..of_project("Mira", &root.to_string_lossy()) }).expect("made");
    changed(cx, &opened.2);
    (opened, store, root, id)
}

/// The card is open, or it is not.
fn card_is_open(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    ws.read_with(cx, |ws, _| ws.assistants.handing.is_some())
}

#[gpui_kit::test]
fn choosing_an_assistant_shows_a_card_of_what_would_go_and_nothing_is_started_or_changed(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, _root, id) = world(cx, "show");
    let (_guard, handle, ws, _clock) = opened;
    let file = crate::testkit::scratch::fresh("handover-show-file").join("notes.txt");
    std::fs::write(&file, "twelve bytes").unwrap();
    let path = file.to_string_lossy().to_string();
    let before = (counts(cx, &ws), store.read().get(&id).map(|one| one.revision));

    let said = handing(&id, "check this", "fn main() {}\n\nlet x = 1;", std::slice::from_ref(&path));
    with(cx, handle, &ws, |ws, window, cx| ws.show_handover(SOURCE, said.clone(), window, cx));
    let shown = ws.read_with(cx, |ws, _| ws.assistants.handing.as_ref().map(|card| card.preview.clone())).expect("the card is open");
    assert_eq!(shown.cover.name, "Mira", "who gets it");
    assert_eq!((shown.parcel.words.as_str(), shown.parcel.selection.as_str()), ("check this", "fn main() {}\n\nlet x = 1;"), "exactly what the Thread held, to the letter");
    assert_eq!(shown.parcel.files.iter().map(|file| (file.path.clone(), file.bytes)).collect::<Vec<_>>(), [(path.clone(), 12)], "and the files that were attached, no other");

    arrived(cx, handle, "handover-card");
    let seen = spots(cx, handle, "handover");
    for name in ["handover-card", "handover-words", "handover-selection", "handover-file-0", "handover-cancel", "handover-confirm"] {
        assert!(seen.contains_key(name), "{name} is drawn: {:?}", seen.keys().collect::<Vec<_>>());
    }
    assert_eq!(counts(cx, &ws), before.0, "no Thread was opened and no agent was started to show it");
    assert_eq!(store.read().get(&id).map(|one| one.revision), before.1, "the assistant was not touched");
    assert!(store.read().get(&id).is_some_and(|one| one.bindings.is_empty()), "no conversation was tied to it");
}

// MENDED TO THE NEW FACT: `@Mira` with nothing else written used to be refused with `There is nothing to hand over`. It asks for the conversation with her now: no card, nothing handed over, and her
// Thread is opened as a press on her line opens it.
#[gpui_kit::test]
fn naming_an_assistant_with_nothing_else_written_goes_to_its_conversation_and_hands_nothing_over(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, _root, id) = world(cx, "empty");
    let (_guard, handle, ws, _clock) = opened;
    let before = counts(cx, &ws);
    let said = handing(&id, "  ", "", &[]);
    with(cx, handle, &ws, |ws, window, cx| ws.show_handover(SOURCE, said.clone(), window, cx));
    assert!(!card_is_open(cx, &ws), "an empty message has nothing to show");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "her conversation is opened");
    assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(id.clone()), "and it is in front");
    assert!(store.read().get(&id).is_some_and(|one| one.bindings.is_empty()), "nothing was tied to her by that");
}

#[gpui_kit::test]
fn cancelling_the_card_or_leaving_it_changes_nothing_and_gives_the_window_back(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, _root, id) = world(cx, "cancel");
    let (_guard, handle, ws, _clock) = opened;
    let before = (counts(cx, &ws), ws.read_with(cx, |ws, _| ws.active), store.read().get(&id).map(|one| one.revision));
    let said = handing(&id, "check this", "", &[]);
    for by_the_button in [true, false] {
        with(cx, handle, &ws, |ws, window, cx| ws.show_handover(SOURCE, said.clone(), window, cx));
        assert!(card_is_open(cx, &ws));
        if by_the_button {
            arrived(cx, handle, "handover-card");
            click(cx, handle, "handover-card", "handover-cancel");
        } else {
            with(cx, handle, &ws, |ws, window, cx| ws.leave_handover_card(window, cx));
        }
        assert!(!card_is_open(cx, &ws), "the card is gone");
        assert_eq!((counts(cx, &ws), ws.read_with(cx, |ws, _| ws.active), store.read().get(&id).map(|one| one.revision)), before, "and nothing else moved");
    }
}

#[gpui_kit::test]
fn an_assistant_put_away_or_taken_out_of_the_project_or_whose_agent_is_gone_receives_nothing(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, root, mira) = world(cx, "revalidate");
    let (_guard, handle, ws, _clock) = opened;
    // Wren is the person's own: she may be taken out of a Project, where a Project's assistant keeps its Project (and is put away instead).
    let wren = store.create(Draft { talks: seat("claude"), ..personal("Wren") }).expect("made");
    store.allow_folder(&wren, 1, &root).expect("allowed");
    let kit = store.create(Draft { talks: seat("codex"), ..of_project("Kit", &root.to_string_lossy()) }).expect("made");
    changed(cx, &ws);
    let before = (counts(cx, &ws), ws.read_with(cx, |ws, _| ws.active));
    let show = |cx: &mut TestAppContext, id: &AssistantId| {
        let said = handing(id, "check this", "", &[]);
        with(cx, handle, &ws, |ws, window, cx| ws.show_handover(SOURCE, said.clone(), window, cx));
        assert!(card_is_open(cx, &ws), "the card is open");
    };
    let press = |cx: &mut TestAppContext| {
        with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
        assert!(!card_is_open(cx, &ws), "the card is gone: a second press finds none");
        assert_eq!((counts(cx, &ws), ws.read_with(cx, |ws, _| ws.active)), before, "no Thread came to the front, none was begun, no agent was started");
    };

    // Put away between the choice and the press.
    show(cx, &mira);
    store.archive(&mira, store.read().get(&mira).unwrap().revision).unwrap();
    press(cx);

    // Taken out of the Project.
    show(cx, &wren);
    let project = store.read().get(&wren).unwrap().allowed[0].project.clone();
    store.revoke_project(&wren, store.read().get(&wren).unwrap().revision, &project).unwrap();
    press(cx);

    // Its agent is not there any more: the program that it talks with was taken off the path.
    show(cx, &kit);
    found_agents(cx, &ws, &["claude"]);
    press(cx);
    assert!(store.read().get(&kit).is_some_and(|one| one.bindings.is_empty()), "and none of it tied a conversation to anyone");
}

#[gpui_kit::test]
fn an_assistant_that_was_changed_meanwhile_is_shown_again_as_it_is_and_receives_nothing(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, _root, id) = world(cx, "changed");
    let (_guard, handle, ws, _clock) = opened;
    let before = (counts(cx, &ws), ws.read_with(cx, |ws, _| ws.active));
    let said = handing(&id, "check this", "", &[]);
    with(cx, handle, &ws, |ws, window, cx| ws.show_handover(SOURCE, said.clone(), window, cx));
    store.rename(&id, "Mara", store.read().get(&id).unwrap().revision).unwrap();
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    let now = ws.read_with(cx, |ws, _| ws.assistants.handing.as_ref().map(|card| (card.changed, card.preview.cover.name.clone())));
    assert_eq!(now, Some((true, "Mara".to_string())), "the card is back, as the assistant is now, and says that it changed");
    assert_eq!((counts(cx, &ws), ws.read_with(cx, |ws, _| ws.active)), before, "nothing was handed over");
    // Looked at again, a press hands it over.
    with(cx, handle, &ws, |ws, window, cx| ws.leave_handover_card(window, cx));
    assert!(!card_is_open(cx, &ws));
}

#[gpui_kit::test]
fn the_same_session_in_another_folder_cannot_receive_the_draft(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, root, id) = world(cx, "wrong-folder");
    let (_guard, handle, ws, _clock) = opened;
    tie(&store, &id, &root, "claude", "conv-away");
    conversation(cx, &ws, HELD, &project_folder("handover-away"), "claude", "conv-away");
    changed(cx, &ws);
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx);
    let before = counts(cx, &ws);
    let said = handing(&id, "check this", "", &[]);
    with(cx, handle, &ws, |ws, window, cx| ws.show_handover(SOURCE, said.clone(), window, cx));
    assert!(card_is_open(cx, &ws));
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    settle(cx);
    assert_eq!(ws.read_with(cx, |ws, _| ws.active), 0);
    assert_eq!(counts(cx, &ws), before);
}

#[gpui_kit::test]
fn a_hand_over_to_an_assistant_whose_thread_is_open_goes_to_that_thread_and_begins_no_second_agent(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, root, id) = world(cx, "front");
    let (_guard, handle, ws, _clock) = opened;
    tie(&store, &id, &root, "claude", "conv-1");
    conversation(cx, &ws, HELD, &root, "claude", "conv-1");
    changed(cx, &ws);
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx);
    assert_eq!(ws.read_with(cx, |ws, _| ws.active), 0, "the person is in the Thread that the words are in");
    let before = counts(cx, &ws);

    let said = handing(&id, "check this", "", &[]);
    with(cx, handle, &ws, |ws, window, cx| ws.show_handover(SOURCE, said.clone(), window, cx));
    assert_eq!(ws.read_with(cx, |ws, _| ws.active), 0, "looking at the card goes nowhere");
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    assert!(!card_is_open(cx, &ws), "the card is done with");
    assert_eq!(ws.read_with(cx, |ws, _| ws.active), 1, "the Thread of the assistant is in front");
    assert_eq!(counts(cx, &ws), before, "no second Thread and no agent was started");
}

#[gpui_kit::test]
fn the_list_of_at_has_the_assistants_of_this_folder_by_name_and_tells_twins_and_old_names_apart(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, root, mira) = world(cx, "rows");
    let (_guard, _handle, ws, _clock) = opened;
    let elsewhere = project_folder("handover-rows-elsewhere");
    let kit = store.create(Draft { talks: seat("codex"), ..of_project("Kit", &elsewhere.to_string_lossy()) }).expect("made");
    let wren = store.create(Draft { talks: seat("claude"), ..personal("Wren") }).expect("made");
    store.allow_folder(&wren, 1, &root).expect("allowed");
    changed(cx, &ws);
    let rows = |cx: &mut TestAppContext, pane: PaneId, typed: &str| -> Vec<AssistantRow> { ws.read_with(cx, |ws, cx| ws.assistant_mentions(pane, typed, cx)) };
    let names = |rows: &[AssistantRow]| rows.iter().map(|row| row.name.clone()).collect::<Vec<_>>();

    assert_eq!(names(&rows(cx, SOURCE, "")), ["Mira", "Wren"], "the ones that may be used in this folder, by their names; Kit is another Project's and is not listed");
    assert_eq!(names(&rows(cx, SOURCE, "mi")), ["Mira"], "a word narrows them");
    assert!(rows(cx, SOURCE, "").iter().all(|row| row.cannot.is_none()), "and each of them can be chosen");
    assert!(rows(cx, SOURCE, "").iter().all(|row| row.whose.is_none()), "a name that is one assistant's alone says nothing of whose it is");
    let named = rows(cx, SOURCE, "kit");
    assert_eq!(names(&named), ["Kit"], "named in full, the one that cannot be used here is listed");
    assert!(named[0].cannot.is_some(), "with the reason, so that choosing it says why");

    // Two that share a name are told apart by whose they are.
    let twin = store.create(Draft { talks: seat("claude"), ..personal("Mira") }).expect("made");
    store.allow_folder(&twin, 1, &root).expect("allowed");
    changed(cx, &ws);
    let twins = rows(cx, SOURCE, "mira");
    assert_eq!(names(&twins), ["Mira", "Mira"]);
    // MENDED TO THE NEW FACT: whose each is was a part of the line after the name (`about`); it has a part of its own now (`whose`), which the row keeps where a long name is cut.
    let mut whose: Vec<String> = twins.iter().filter_map(|row| row.whose.clone()).collect();
    whose.sort();
    let mut want = vec!["Personal".to_string(), root.file_name().map(|name| name.to_string_lossy().into_owned()).expect("the Project has a folder")];
    want.sort();
    assert_eq!(whose, want, "the rows say whose each is: the person's own, and the folder of the Project's");
    assert!(twins.iter().all(|row| row.about == twins[0].about), "and the line after the name is the agent, as it is for any row");
    assert_ne!(twins[0].id, twins[1].id);

    // The Thread of an assistant is never offered itself: what is said there is said to it.
    tie(&store, &mira, &root, "claude", "conv-own");
    conversation(cx, &ws, HELD, &root, "claude", "conv-own");
    changed(cx, &ws);
    let own = rows(cx, HELD, "");
    assert!(own.iter().all(|row| row.id != mira.as_str()) && names(&own).contains(&"Wren".to_string()), "{:?}", names(&own));

    // A name that it had is answered with its name now, and nothing is handed to it by the old one.
    let revision = store.read().get(&kit).unwrap().revision;
    store.rename(&kit, "Quill", revision).expect("renamed");
    changed(cx, &ws);
    let old = rows(cx, SOURCE, "kit");
    assert_eq!(names(&old), ["kit"], "the row says the word that was typed, and not the name that nobody has now");
    assert!(old[0].cannot.as_deref().is_some_and(|why| why.contains("Quill")), "{:?}", old[0].cannot);

    // Another Computer's window has no assistants to name.
    cx.update(|cx| ws.update(cx, |ws, _| ws.machine = Some("far".to_string())));
    assert!(rows(cx, SOURCE, "").is_empty());
}

#[gpui_kit::test]
fn the_card_of_one_of_two_assistants_of_one_name_is_that_ones_and_keeps_the_attached_file(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, root, mira) = world(cx, "twin-card");
    let (_guard, handle, ws, _clock) = opened;
    let own = store.create(Draft { talks: seat("claude"), ..personal("Mira") }).expect("made");
    store.allow_folder(&own, 1, &root).expect("allowed");
    changed(cx, &ws);
    let file = crate::testkit::scratch::fresh("handover-twin-file").join("notes.txt");
    std::fs::write(&file, "twelve bytes").unwrap();
    let path = file.to_string_lossy().to_string();

    // Each of the two is chosen as its row says it, and the card is of that one, whichever is chosen first: who it is, whose it is, and the one file that was attached.
    for (chosen, reach) in [(&own, Reach::Personal), (&mira, Reach::Project), (&own, Reach::Personal)] {
        let said = handing(chosen, "check the build", "", std::slice::from_ref(&path));
        with(cx, handle, &ws, |ws, window, cx| ws.show_handover(SOURCE, said.clone(), window, cx));
        let shown = ws.read_with(cx, |ws, _| ws.assistants.handing.as_ref().map(|card| card.preview.clone())).expect("the card is open");
        assert_eq!((shown.cover.id.as_str(), shown.cover.reach), (chosen.as_str(), reach), "the card is of the one that was chosen, and not of the other that has its name");
        assert_eq!(shown.parcel.files.iter().map(|file| file.path.clone()).collect::<Vec<_>>(), [path.clone()], "and the attached file goes with it");
        with(cx, handle, &ws, |ws, window, cx| ws.leave_handover_card(window, cx));
        assert!(!card_is_open(cx, &ws));
    }
}

#[gpui_kit::test]
fn the_list_the_card_and_the_hand_over_are_alike_for_three_agents_and_each_goes_to_its_own_thread(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "three", &[(SOURCE, "one"), (HELD, "two"), (THIRD, "three"), (FOURTH, "four")]);
    let (_guard, handle, ws, _clock) = opened;
    let keys = ws.read_with(cx, |ws, _| three_agents(ws));
    assert_eq!(keys.len(), 3, "the catalogue has three agents that a Thread can be started with: {keys:?}");
    found_agents(cx, &ws, &keys);
    let root = project_folder("handover-three");
    for pane in [SOURCE, HELD, THIRD, FOURTH] {
        works_in(cx, &ws, pane, &root);
    }
    // One assistant for each agent, each with the Thread that holds its conversation open in the window.
    let mut ids = Vec::new();
    for (key, pane) in keys.iter().zip([HELD, THIRD, FOURTH]) {
        let id = store.create(Draft { talks: seat(key), ..of_project(&format!("Helper {key}"), &root.to_string_lossy()) }).expect("made");
        tie(&store, &id, &root, key, &format!("conv-{key}"));
        conversation(cx, &ws, pane, &root, key, &format!("conv-{key}"));
        ids.push(id);
    }
    changed(cx, &ws);
    let before = counts(cx, &ws);

    // The list has the three, each says its own agent, and every one can be chosen.
    let listed = ws.read_with(cx, |ws, cx| ws.assistant_mentions(SOURCE, "", cx));
    assert_eq!(listed.len(), 3, "{:?}", listed.iter().map(|row| row.name.clone()).collect::<Vec<_>>());
    let mut agents: Vec<String> = listed.iter().map(|row| row.about.clone()).collect();
    agents.sort();
    agents.dedup();
    assert_eq!(agents.len(), 3, "each row says the agent it talks with: {agents:?}");
    assert!(listed.iter().all(|row| row.cannot.is_none()), "and none is kept from being chosen");

    // Each card names its recipient, and a press goes to the Thread that holds that conversation: no second Thread and no agent is begun.
    for (at, (key, id)) in keys.iter().zip(&ids).enumerate() {
        with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
        settle(cx);
        let said = handing(id, &format!("look at this, {key}"), "", &[]);
        with(cx, handle, &ws, |ws, window, cx| ws.show_handover(SOURCE, said.clone(), window, cx));
        let recipient = ws.read_with(cx, |ws, _| ws.assistants.handing.as_ref().map(|card| card.preview.cover.name.clone()));
        assert_eq!(recipient, Some(format!("Helper {key}")), "the card says who gets it");
        with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
        assert!(!card_is_open(cx, &ws), "the card is done with");
        assert_eq!(ws.read_with(cx, |ws, _| ws.active), at + 1, "the Thread of {key} is in front");
        assert_eq!(counts(cx, &ws), before, "and none was begun for it");
    }
}
