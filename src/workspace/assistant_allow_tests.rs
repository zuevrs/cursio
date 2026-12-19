//! The card that asks which Project an assistant may work in, where a person presses one that is allowed in none (`assistant_allow.rs`): two folders of one name are told apart, nothing is allowed
//! until `Allow & open` is pressed, leaving the card allows nothing, a folder that is gone is said in one line, and what the person had in the window stays. A real window of GPUI's test platform
//! with stand-in panes; the assistants are kept in a file of the test's own and no agent is started.

use super::assistants_tests::{changed, counts, found_agents, scene, with};
use super::popover_kit::{arrived, click, spots};
use super::profile_tab::NoProgramsOnPath;
use super::*;
use crate::assistants::id::AssistantId;
use crate::assistants::store::Store;
use crate::projects::Recents;
use crate::testkit::assistants::personal;
use gpui_kit::TestAppContext;

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const TAB: PaneId = 9781;
const OTHER: PaneId = 9782;

/// Two folders with one name in two places, which the window lists as Projects, and a personal assistant that is allowed in none.
fn twins(cx: &mut TestAppContext, tag: &str, store: &Store, ws: &Entity<Workspace>) -> (PathBuf, PathBuf, AssistantId) {
    let base = crate::testkit::scratch::fresh(tag);
    let (one, two) = (base.join("one").join("cursio"), base.join("two").join("cursio"));
    std::fs::create_dir_all(&one).expect("made");
    std::fs::create_dir_all(&two).expect("made");
    let (one, two) = (std::fs::canonicalize(one).expect("there"), std::fs::canonicalize(two).expect("there"));
    let listed = [one.clone(), two.clone()];
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&listed)));
    let id = store.create(personal("Wren")).expect("made");
    changed(cx, ws);
    (one, two, id)
}

/// What the card holds: the Projects it lists, the one that is picked, and the line it says where it refused.
fn card(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<(Vec<PathBuf>, Option<usize>, Option<String>)> {
    ws.read_with(cx, |ws, _| ws.assistants.allow.as_ref().map(|card| (card.folders.clone(), card.picked_at(), card.fault.clone())))
}

/// The folders that the assistant is allowed in, as the file has them.
fn allowed_in(store: &Store, id: &AssistantId) -> Vec<String> {
    store.read().get(id).map(|one| one.allowed.iter().map(|allowed| allowed.root.clone()).collect()).unwrap_or_default()
}

#[gpui_kit::test]
fn a_press_on_an_assistant_allowed_nowhere_asks_which_project_and_allows_nothing_until_allow_and_open(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "allow-card", &[(TAB, "one"), (OTHER, "two")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (one, two, wren) = twins(cx, "allow-card-twins", &store, &ws);
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    let before = counts(cx, &ws);
    let revision = store.read().get(&wren).map(|one| one.revision);

    // The press asks: the card lists both folders, begins at neither (two of one name, and the person has not said), and nothing is allowed or opened.
    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(wren.as_str(), window, cx);
    });
    let (listed, picked, fault) = card(cx, &ws).expect("the card is open");
    assert!(listed.contains(&one) && listed.contains(&two), "both folders are listed: {listed:?}");
    assert_eq!((picked, fault), (None, None), "no Project is picked for the person, and nothing is wrong yet");
    assert!(allowed_in(&store, &wren).is_empty() && store.read().get(&wren).map(|one| one.revision) == revision, "nothing was allowed by asking");
    assert_eq!(counts(cx, &ws), before, "and no Thread was opened");
    arrived(cx, handle, "assistant-allow");
    let seen = spots(cx, handle, "assistant-allow");
    for name in ["assistant-allow", "assistant-allow-folder-0", "assistant-allow-folder-1", "assistant-allow-go", "assistant-allow-cancel"] {
        assert!(seen.contains_key(name), "{name} is drawn: {:?}", seen.keys().collect::<Vec<_>>());
    }

    // `Allow & open` with none picked says what is missing, in one line, and the card stays.
    click(cx, handle, "assistant-allow", "assistant-allow-go");
    let (_, picked, fault) = card(cx, &ws).expect("the card stays");
    assert!(picked.is_none() && fault.is_some(), "it says that a Project is to be chosen");
    assert!(allowed_in(&store, &wren).is_empty() && counts(cx, &ws) == before, "and still nothing is allowed or opened");

    // The second of the two is chosen and allowed: that folder and no other, and the Thread opens.
    let which = ws.read_with(cx, |ws, _| ws.assistants.allow.as_ref().map(|card| card.folders.iter().position(|folder| *folder == two)));
    let at = which.flatten().expect("the second folder is listed");
    click(cx, handle, "assistant-allow", &format!("assistant-allow-folder-{at}"));
    click(cx, handle, "assistant-allow", "assistant-allow-go");
    assert!(card(cx, &ws).is_none(), "the card is gone");
    assert_eq!(allowed_in(&store, &wren), [two.to_string_lossy().to_string()], "only the Project that was chosen is allowed, not its namesake");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "and the assistant's Thread is opened");
    assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(wren.clone()), "in front");

    // A press on it from another tab brings the conversation back and asks nothing again.
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    let after = counts(cx, &ws);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(wren.as_str(), window, cx);
    });
    assert!(card(cx, &ws).is_none(), "the Project is allowed: no card");
    assert_eq!(counts(cx, &ws), after, "the Thread that is open is brought to the front, and none is made");
    assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(wren), "it is in front again");
}

#[gpui_kit::test]
fn leaving_the_card_allows_nothing_and_a_folder_that_is_gone_is_said_in_one_line_and_the_card_stays(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "allow-leave", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (one, two, wren) = twins(cx, "allow-leave-twins", &store, &ws);
    let before = counts(cx, &ws);

    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(wren.as_str(), window, cx);
    });
    assert!(card(cx, &ws).is_some());
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_allow(window, cx));
    assert!(card(cx, &ws).is_none(), "Esc: the card is gone");
    assert!(allowed_in(&store, &wren).is_empty() && counts(cx, &ws) == before, "and nothing was allowed or opened");

    // The folder that is picked is gone by the time the button is pressed: one line, the card stays, and nothing is allowed.
    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(wren.as_str(), window, cx);
    });
    let at = ws.read_with(cx, |ws, _| ws.assistants.allow.as_ref().and_then(|card| card.folders.iter().position(|folder| *folder == one))).expect("listed");
    click(cx, handle, "assistant-allow", &format!("assistant-allow-folder-{at}"));
    std::fs::remove_dir_all(&one).expect("gone");
    click(cx, handle, "assistant-allow", "assistant-allow-go");
    let (_, picked, fault) = card(cx, &ws).expect("the card stays, so that another Project is chosen and nothing is typed again");
    assert_eq!(picked, Some(at), "the choice is kept");
    assert!(fault.is_some_and(|words| !words.contains('\n')), "said in one line");
    assert!(allowed_in(&store, &wren).is_empty() && counts(cx, &ws) == before, "nothing is allowed and no Thread is opened");

    // Another one is chosen: it goes through, with no second form.
    let other = ws.read_with(cx, |ws, _| ws.assistants.allow.as_ref().and_then(|card| card.folders.iter().position(|folder| *folder == two))).expect("listed");
    click(cx, handle, "assistant-allow", &format!("assistant-allow-folder-{other}"));
    assert_eq!(card(cx, &ws).and_then(|(_, _, fault)| fault), None, "a new pick clears the line");
    click(cx, handle, "assistant-allow", "assistant-allow-go");
    assert_eq!(allowed_in(&store, &wren), [two.to_string_lossy().to_string()]);
}

// MENDED TO THE NEW FACT: with no Project to offer the press used to say so and open nothing, so that an assistant that was allowed nowhere could not be talked to at all. It works in a folder of its own
// now, as one that is made with no Project does: no card is opened, it is allowed in that folder and in no Project, and its Thread opens there.
#[gpui_kit::test]
fn with_no_project_to_offer_the_press_opens_no_card_and_the_assistant_works_in_a_folder_of_its_own(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "allow-none", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[])));
    let wren = store.create(personal("Wren")).expect("made");
    changed(cx, &ws);
    let before = counts(cx, &ws);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(wren.as_str(), window, cx);
    });
    assert!(card(cx, &ws).is_none(), "a card with nothing to choose from is no card");
    let own = allowed_in(&store, &wren);
    assert!(own.len() == 1 && crate::assistants::store::is_home(&own[0]), "it is allowed in a folder of its own and in no Project: {own:?}");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "and its Thread is opened there");
    assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(wren), "in front");
}
