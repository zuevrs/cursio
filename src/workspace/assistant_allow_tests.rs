//! The card that asks which Project an assistant may work in, where a person presses one that is allowed in none (`assistant_allow.rs`): two folders of one name are told apart, nothing is allowed
//! until `Allow & open` is pressed, leaving the card allows nothing, a folder that is gone is said in one line, and what the person had in the window stays. A personal assistant is also offered a
//! folder of its own beside the Projects: it is made only by `Allow & open`, brings back no Project that was taken back, and opens the Thread at once with no sheet. A real window of GPUI's test
//! platform with stand-in panes; the assistants are kept in a file of the test's own and no agent is started.

use super::assistants_tests::{changed, counts, found_agents, scene, tie, with};
use super::popover_kit::{arrived, click, spots};
use super::profile_tab::NoProgramsOnPath;
use super::*;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::store::{Store, is_home};
use crate::projects::Recents;
use crate::testkit::assistants::personal;
use gpui_kit::{AnyWindowHandle, Keystroke, TestAppContext};
use std::path::Path;

mod dialog;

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
fn adding_a_project_requires_a_new_pick_and_rejects_a_stale_assistant(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "access-add", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let (one, two, id) = twins(cx, "access-add-twins", &store, &ws);
    let other = store.create(personal("Robin")).unwrap();
    crate::assistants::sheet::allow(&store, &id, &one).unwrap();
    // Only the assistant’s own local Thread can add another Project.
    let revision = store.read().get(&id).unwrap().revision;
    with(cx, handle, &ws, |ws, window, cx| {
        assert!(!ws.add_access_project(id.clone(), TAB, revision, window.mouse_position(), window, cx));
    });
    tie(&store, &id, &one, "claude", "access-add");
    super::assistants_tests::claude_thread(cx, &ws, TAB, &one, "access-add", crate::wire::AgentState::Done);
    changed(cx, &ws);
    let seen = store.read().get(&id).unwrap().revision;
    let before = allowed_in(&store, &id);
    with(cx, handle, &ws, |ws, window, cx| {
        let pane = ws.tabs[ws.active].focused;
        let at = window.mouse_position();
        assert!(!ws.add_access_project(id.clone(), pane, seen + 1, at, window, cx));
        assert!(ws.add_access_project(id.clone(), pane, seen, at, window, cx));
    });
    let (folders, pick, _) = card(cx, &ws).unwrap();
    assert!(folders.contains(&two) && !folders.contains(&one));
    assert!(pick.is_none());
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_allow(window, cx));
    assert_eq!(allowed_in(&store, &id), before);
    assert!(allowed_in(&store, &other).is_empty());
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

/// What the card holds of the folder of its own: whether it is offered, whether it is the pick, and the Project that is picked (never both).
fn picks(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<(bool, bool, Option<usize>)> {
    ws.read_with(cx, |ws, _| ws.assistants.allow.as_ref().map(|card| (card.own, card.own_picked, card.picked_at())))
}

/// Whether the keys rest on the way to another folder, and whether the card has the keyboard.
fn keys(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> Option<(bool, bool)> {
    with(cx, handle, ws, |ws, window, _| ws.assistants.allow.as_ref().map(|card| (card.rests_on_another(), card.has_the_keys(window))))
}

/// The Project at `folder` was allowed to the assistant once, a conversation was tied to it, and the Project was taken back since: the assistant is allowed nowhere and the conversation is no tie of
/// it any more, as an older assistant is that its person took its Project from. Says that Project.
fn taken_back_once(store: &Store, id: &AssistantId, folder: &Path) -> ProjectId {
    crate::assistants::sheet::allow(store, id, folder).expect("allowed once");
    tie(store, id, folder, "claude", "conv-before");
    let project = store.read().get(id).and_then(|one| one.allowed.first().map(|have| have.project.clone())).expect("it is allowed now");
    store
        .change(|snapshot, now| {
            let seen = snapshot.get(id).map(|one| one.revision).expect("it is kept");
            snapshot.revoke(id, seen, &project, now)
        })
        .expect("taken back");
    project
}

/// One key where the keyboard is: the card has it from the moment that it opens.
fn press_key(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &'static str) {
    handle.update(cx, |_, window, cx| window.dispatch_keystroke(Keystroke::parse(key).expect("a key"), cx)).expect("the window is open");
    cx.run_until_parked();
}

// The dead end that an older assistant had: it was allowed nowhere, the window listed Projects, and the card asked for one of them, so that a person who allowed none could not talk to it without
// going by the sheet. The card offers its folder of its own beside the Projects now, and that way on is the same card and the same button.
#[gpui_kit::test]
fn an_older_assistant_allowed_nowhere_works_in_a_folder_of_its_own_from_the_card_with_no_sheet_and_no_taken_back_project_returning(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "allow-own", &[(TAB, "one"), (OTHER, "two")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (one, two, wren) = twins(cx, "allow-own-twins", &store, &ws);
    let taken = taken_back_once(&store, &wren, &one);
    changed(cx, &ws);
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    let before = counts(cx, &ws);
    let home = store.home_of(&wren, "Wren");
    assert!(allowed_in(&store, &wren).is_empty(), "it is allowed nowhere, though the window still lists the Project that it had");

    // The press asks: the folder of its own is offered beside both Projects, none of the three is picked for the person, and nothing is made, allowed or opened by asking.
    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(wren.as_str(), window, cx);
    });
    arrived(cx, handle, "assistant-allow");
    let seen = spots(cx, handle, "assistant-allow");
    for name in ["assistant-allow-own", "assistant-allow-folder-0", "assistant-allow-folder-1", "assistant-allow-go"] {
        assert!(seen.contains_key(name), "{name} is drawn: {:?}", seen.keys().collect::<Vec<_>>());
    }
    assert_eq!(picks(cx, &ws), Some((true, false, None)), "offered, and not the pick");
    assert!(allowed_in(&store, &wren).is_empty() && !home.exists() && counts(cx, &ws) == before, "nothing was made, allowed or opened by asking");

    // It is picked, and that allows nothing yet: the button is the approval, as it is for a Project.
    click(cx, handle, "assistant-allow", "assistant-allow-own");
    assert_eq!(picks(cx, &ws), Some((true, true, None)), "the folder of its own is the pick, and no Project is");
    assert!(allowed_in(&store, &wren).is_empty() && !home.exists() && counts(cx, &ws) == before, "a pick makes and allows nothing");

    // `Allow & open`: the folder is made and is the one place it is allowed, the card is gone, and its Thread opens there at once, with no sheet opened on the way.
    click(cx, handle, "assistant-allow", "assistant-allow-go");
    assert!(card(cx, &ws).is_none(), "the card is gone");
    let roots = allowed_in(&store, &wren);
    assert!(roots.len() == 1 && is_home(&roots[0]), "allowed in the folder of its own and nowhere else: {roots:?}");
    assert!(home.is_dir(), "and the folder is there");
    let kept = store.read().get(&wren).cloned().expect("kept");
    assert!(!kept.allowed.iter().any(|have| have.project == taken), "the Project that was taken back is not allowed again");
    assert!(!kept.bindings.iter().any(|binding| binding.is_active() && binding.project == taken), "and the conversation that was tied to it stays ended");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "its Thread is opened");
    assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(wren.clone()), "in front");
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_none()), "with no sheet opened to get there");
    let listed = ws.read_with(cx, |ws, _| ws.known_projects());
    assert!(listed.contains(&one) && listed.contains(&two), "the Projects of the person are listed as they were: {listed:?}");
    assert!(!listed.iter().any(|folder| is_home(&folder.to_string_lossy())), "and the folder of its own is none of them: {listed:?}");

    // A press on it from another tab brings the conversation back, and asks nothing again.
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    let after = counts(cx, &ws);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(wren.as_str(), window, cx);
    });
    assert!(card(cx, &ws).is_none() && counts(cx, &ws) == after, "no card, and no second Thread");
    assert_eq!(allowed_in(&store, &wren).len(), 1, "and nothing more is allowed");
}

// Approval: leaving the card after the pick makes nothing, and a folder that cannot be made is said in one line while the card and the pick stay, so that the next press of the button goes through
// when the place is clear.
#[gpui_kit::test]
fn the_folder_of_its_own_is_made_only_by_allow_and_open_and_one_that_cannot_be_made_is_said_in_one_line(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "allow-own-leave", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (_one, _two, wren) = twins(cx, "allow-own-leave-twins", &store, &ws);
    let before = counts(cx, &ws);
    let home = store.home_of(&wren, "Wren");

    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(wren.as_str(), window, cx);
    });
    click(cx, handle, "assistant-allow", "assistant-allow-own");
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_allow(window, cx));
    assert!(card(cx, &ws).is_none(), "Esc: the card is gone");
    assert!(allowed_in(&store, &wren).is_empty() && !home.exists() && counts(cx, &ws) == before, "and the pick made, allowed and opened nothing");

    // A file stands where the folders of the assistants' own places are made: the folder cannot be made, and that is said in one line over the card, which stays with its pick.
    let homes = home.parent().and_then(Path::parent).expect("the folder that holds every home").to_path_buf();
    std::fs::write(&homes, b"not a folder").expect("a file stands there");
    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(wren.as_str(), window, cx);
    });
    click(cx, handle, "assistant-allow", "assistant-allow-own");
    click(cx, handle, "assistant-allow", "assistant-allow-go");
    let (_, picked, fault) = card(cx, &ws).expect("the card stays, so that nothing is typed again");
    assert_eq!((picked, picks(cx, &ws).map(|(_, own, _)| own)), (None, Some(true)), "the pick is kept");
    assert!(fault.is_some_and(|words| !words.contains('\n')), "said in one line");
    assert!(allowed_in(&store, &wren).is_empty() && counts(cx, &ws) == before, "nothing is allowed and no Thread is opened");

    // The place is clear again: the same button goes through, with no second form.
    std::fs::remove_file(&homes).expect("cleared");
    click(cx, handle, "assistant-allow", "assistant-allow-go");
    assert!(card(cx, &ws).is_none(), "the card is gone");
    let roots = allowed_in(&store, &wren);
    assert!(roots.len() == 1 && is_home(&roots[0]), "allowed in the folder of its own: {roots:?}");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "and its Thread is opened");
}

// The keys walk the rows as they stand: the folder of its own, then the Projects as the window lists them, then the way to another folder, and Return is the button.
// MENDED TO THE NEW FACT: the walk used to stop at the last Project. The way to another folder is the last stop now: Down from the last Project rests the keys on it, with the Project that was picked still
// picked, and Up goes back to that Project. What comes before it is as it was.
#[gpui_kit::test]
fn the_arrows_walk_the_folder_of_its_own_first_and_then_the_projects_and_return_allows_the_pick(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "allow-own-keys", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (_one, _two, wren) = twins(cx, "allow-own-keys-twins", &store, &ws);
    let before = counts(cx, &ws);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(wren.as_str(), window, cx);
    });
    arrived(cx, handle, "assistant-allow");
    assert_eq!(picks(cx, &ws), Some((true, false, None)), "none is picked for the person");

    let walk = [
        ("down", (true, None, false), "the first Down is the first row there is: the folder of its own"),
        ("down", (false, Some(0), false), "then the first Project"),
        ("down", (false, Some(1), false), "then the second"),
        ("down", (false, Some(1), true), "then the way to another folder, and the Project that was picked is still the pick"),
        ("down", (false, Some(1), true), "and it stops at the last stop"),
        ("up", (false, Some(1), false), "Up goes back to the last Project"),
        ("up", (false, Some(0), false), "to the first Project"),
        ("up", (true, None, false), "and to the folder of its own"),
        ("up", (true, None, false), "where it stops"),
    ];
    for (key, (own, project, on_another), why) in walk {
        press_key(cx, handle, key);
        assert_eq!(picks(cx, &ws), Some((true, own, project)), "{key}: {why}");
        assert_eq!(keys(cx, handle, &ws).map(|(on, _)| on), Some(on_another), "{key}: {why}");
    }
    assert!(allowed_in(&store, &wren).is_empty() && counts(cx, &ws) == before, "walking allows and opens nothing");

    press_key(cx, handle, "enter");
    assert!(card(cx, &ws).is_none(), "Return is the button: the card is gone");
    let roots = allowed_in(&store, &wren);
    assert!(roots.len() == 1 && is_home(&roots[0]), "the pick was the folder of its own, and that is what is allowed: {roots:?}");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "and its Thread is opened");
}
