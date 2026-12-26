//! What the lines and lists of the assistant sheet do, in a real window of GPUI's test platform with stand-in tabs, an agent that the test says is on the path and assistants kept in a file of the
//! test's own: a list of Projects that are ticked is put away by `Done`, by a press beside it and by Esc, and only the next Esc, press away or X leaves the sheet, and writes nothing; no Project
//! is a choice, and an assistant made with none works in a folder of its own that none of the person's Projects is, is talked to there, and is tied at its first reply like any other; a folder that
//! no Project is comes from the system's dialog as a step of its own (a stand-in answers it); another agent for the work is a setting that a person switches on, and what an assistant has is shown
//! and kept; a Project's own assistant still needs its Project and its line names the one it holds. No agent is started and no real folder of the person's is touched.

use super::*;
use crate::assistants::record::Draft;
use crate::assistants::store::is_home;
use crate::testkit::assistants::personal;
use crate::workspace::assistants_tests::changed;
use crate::workspace::popover_kit::click_at;
use std::path::Path;

/// Whether the rows of the list of Projects are drawn: the list is open.
fn projects_open(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    !drawn(cx, handle, "assistant-sheet-folder-").is_empty()
}

/// A press on the card of the sheet where nothing of it is: its padding, at the top left. It is a press on the sheet and on none of its lines.
fn press_on_the_card_itself(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let [x, y, _, _] = spots(cx, handle, "assistant-sheet").get("assistant-sheet").copied().expect("the card is drawn");
    click_at(cx, handle, x + 3.0, y + 3.0);
    cx.run_until_parked();
}

/// A press beside the card, at the left edge of the window, where nothing of the sheet is: the click away.
fn press_beside_the_card(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    click_at(cx, handle, 4.0, 300.0);
    cx.run_until_parked();
}

/// Whether two paths are one folder, as the disk has it (a temporary folder of a Mac has two spellings).
fn same(a: &Path, b: &Path) -> bool {
    a.canonicalize().unwrap_or_else(|_| a.to_path_buf()) == b.canonicalize().unwrap_or_else(|_| b.to_path_buf())
}

/// The folder that the Thread in front runs in.
fn thread_folder(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> PathBuf {
    let thread = front(cx, ws);
    cx.update(|cx| ws.read(cx).panes[&thread].terminal.read(cx).cwd.clone()).expect("the Thread has a folder")
}

/// The window in one of two layouts, with the Projects that it lists said by the test (none, one or more), a new tab that is the page of tiles, and the sheet of a new assistant open over it.
fn sheet_of_a_new_assistant(cx: &mut TestAppContext, layout: TabsLayout, tag: &str, projects: usize) -> (Scene, Vec<PathBuf>) {
    let scene = here(cx, layout, NewTabOpens::Thread, tag);
    let listed = if projects == 0 {
        cx.update(|cx| scene.2.update(cx, |ws, _| ws.projects.recents = Recents::new(&[])));
        Vec::new()
    } else {
        projects_listed(cx, &scene.2, tag, projects)
    };
    click(cx, scene.1, "", "new-tab");
    cx.run_until_parked();
    press_the_tile(cx, scene.1);
    (scene, listed)
}

// The list that was seen to be stuck: two Projects ticked in the sheet that changes an assistant, and the list stayed over the sheet with nothing to put it away but a key.
#[gpui_kit::test]
fn a_list_of_ticked_projects_is_put_away_by_done_by_a_press_beside_it_and_by_esc_and_every_tick_stays(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, ws, store) = here(cx, TabsLayout::Horizontal, NewTabOpens::Thread, "ticks");
    let projects = projects_listed(cx, &ws, "ticks", 2);
    let dfdf = store.create(personal("Dfdf")).expect("made");
    changed(cx, &ws);
    let kept = store.read().get(&dfdf).cloned();
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(dfdf.clone()), window, cx));
    arrived(cx, handle, "assistant-sheet");
    let ticked = |cx: &mut TestAppContext| sheet_fields(cx, &ws).map(|fields| fields.folders);

    // Two Projects are ticked, and the list stays open for the second: the Projects of a change are a set.
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    assert!(projects_open(cx, handle), "a press on the line opens the list");
    click(cx, handle, "assistant-sheet", "assistant-sheet-folder-0");
    click(cx, handle, "assistant-sheet", "assistant-sheet-folder-1");
    assert_eq!(ticked(cx), Some(projects.clone()), "both are ticked");
    assert!(projects_open(cx, handle), "and the list is open still, as a set of ticks is");

    // Done puts it away, and the sheet is still there with both ticks.
    click(cx, handle, "assistant-sheet", "assistant-sheet-folders-done");
    assert!(!projects_open(cx, handle) && sheet_is_open(cx, &ws), "Done puts the list away and leaves the sheet");
    assert_eq!(ticked(cx), Some(projects.clone()), "with both ticks kept");

    // A press on the sheet beside the list does the same, and ticks nothing.
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    assert!(projects_open(cx, handle), "the line opens the list again");
    press_on_the_card_itself(cx, handle);
    assert!(!projects_open(cx, handle) && sheet_is_open(cx, &ws), "a press on the sheet beside the list puts the list away and leaves the sheet");
    assert_eq!(ticked(cx), Some(projects.clone()), "and ticks nothing and unticks nothing");

    // Space reopens the picker without silently removing the last tick.
    press_key(cx, handle, "space");
    assert!(projects_open(cx, handle));
    assert_eq!(ticked(cx), Some(projects.clone()));
    press_key(cx, handle, "enter");
    assert!(!projects_open(cx, handle) && sheet_is_open(cx, &ws));

    // Esc puts the list away and no more; the next Esc leaves the sheet, and nothing was written.
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    assert!(projects_open(cx, handle));
    press_key(cx, handle, "escape");
    assert!(!projects_open(cx, handle) && sheet_is_open(cx, &ws), "Esc puts the list away and no more");
    assert_eq!(ticked(cx), Some(projects.clone()), "with both ticks kept");
    press_key(cx, handle, "escape");
    assert!(!sheet_is_open(cx, &ws), "the next Esc leaves the sheet");
    assert_eq!(store.read().get(&dfdf), kept.as_ref(), "and nothing of what was ticked was written");
}

#[gpui_kit::test]
fn x_and_a_press_away_leave_the_sheet_without_a_write_and_a_list_that_is_open_goes_first_for_a_press_away(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, ws, store) = here(cx, TabsLayout::Horizontal, NewTabOpens::Thread, "away");
    projects_listed(cx, &ws, "away", 2);
    let dfdf = store.create(personal("Dfdf")).expect("made");
    changed(cx, &ws);
    let kept = store.read().get(&dfdf).cloned();

    // X, with the list open and two Projects ticked: the sheet is left, and what was ticked is not kept.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(dfdf.clone()), window, cx));
    arrived(cx, handle, "assistant-sheet");
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    click(cx, handle, "assistant-sheet", "assistant-sheet-folder-0");
    click(cx, handle, "assistant-sheet", "assistant-sheet-folder-1");
    assert!(projects_open(cx, handle), "the list is open with two ticks");
    click(cx, handle, "assistant-sheet", "assistant-sheet-cancel");
    cx.run_until_parked();
    assert!(!sheet_is_open(cx, &ws), "X leaves the sheet");
    assert_eq!(store.read().get(&dfdf), kept.as_ref(), "and nothing was written");

    // A press beside the sheet, with the list open: the first press puts the list away, the next leaves the sheet. What was typed is lost only by the second.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(dfdf.clone()), window, cx));
    arrived(cx, handle, "assistant-sheet");
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    click(cx, handle, "assistant-sheet", "assistant-sheet-folder-0");
    assert!(projects_open(cx, handle));
    press_beside_the_card(cx, handle);
    assert!(sheet_is_open(cx, &ws) && !projects_open(cx, handle), "the first press away is for the list");
    assert_eq!(sheet_fields(cx, &ws).map(|fields| fields.folders.len()), Some(1), "and the tick is still there");
    press_beside_the_card(cx, handle);
    assert!(!sheet_is_open(cx, &ws), "the next one leaves the sheet");
    assert_eq!(store.read().get(&dfdf), kept.as_ref(), "and nothing was written");
}

#[gpui_kit::test]
fn a_press_on_the_sheet_puts_away_the_list_of_a_new_assistant_which_is_a_choice_of_one_and_chooses_nothing(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let ((_guard, handle, ws, store), _) = sheet_of_a_new_assistant(cx, TabsLayout::Vertical, "away-new", 2);
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    assert!(projects_open(cx, handle), "the line opens the list");
    press_on_the_card_itself(cx, handle);
    assert!(sheet_is_open(cx, &ws) && !projects_open(cx, handle), "a press on the sheet puts the list of a new assistant away");
    assert_eq!(sheet_fields(cx, &ws).map(|fields| fields.folders), Some(Vec::new()), "and chooses none");
    press_key(cx, handle, "escape");
    assert!(!sheet_is_open(cx, &ws) && store.read().all().is_empty(), "Esc leaves the sheet and nothing was made");
}

// What was asked for in the frames: creating and talking to an assistant needs no Project. It works in a folder of its own, away from the Projects of the person, that no Project of the window is.
#[gpui_kit::test]
fn an_assistant_made_with_no_project_works_in_a_folder_of_its_own_is_tied_at_its_first_reply_and_is_changed_without_losing_either(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    claude_lists_two_models();
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        let tag = format!("home-{layout:?}");
        // A person who has opened no folder yet: the window lists no Project, so there is none to choose.
        let ((_guard, handle, ws, store), _) = sheet_of_a_new_assistant(cx, layout, &tag, 0);
        let made = counts(cx, &ws);
        assert_eq!(sheet_fields(cx, &ws).map(|fields| fields.folders), Some(Vec::new()), "none is chosen ({layout:?})");
        type_in_sheet(cx, handle, &ws, "Ada");
        click(cx, handle, "assistant-sheet", "assistant-sheet-save");
        cx.run_until_parked();
        frames(cx, handle);

        // Made, with no Project asked for: one folder of its own, and nothing else, is what it may work in.
        let kept = store.read();
        let ada = kept.active().find(|one| one.name == "Ada").expect("Ada is made with no Project");
        let id = ada.id.clone();
        assert!(matches!(ada.scope, Scope::Personal), "a personal one ({layout:?})");
        let roots: Vec<String> = ada.allowed.iter().map(|allowed| allowed.root.clone()).collect();
        assert!(roots.len() == 1 && is_home(&roots[0]), "allowed in one folder, the folder of its own: {roots:?} ({layout:?})");
        assert!(!sheet_is_open(cx, &ws), "the sheet is gone ({layout:?})");

        // Its Thread opened in that folder, in the place of the page, and the folder is no Project of the window's.
        assert_eq!(counts(cx, &ws), made, "one Thread in the place of the page ({layout:?})");
        assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(id.clone()), "and it is the assistant's own ({layout:?})");
        let folder = thread_folder(cx, &ws);
        assert!(same(&folder, Path::new(&roots[0])), "it runs in the folder of its own ({layout:?}): {folder:?}");
        assert!(ws.read_with(cx, |ws, _| ws.known_projects()).iter().all(|project| !same(project, &folder)), "which is no Project of the window ({layout:?})");

        // The first reply names its conversation: it is tied once, and a press on it goes back to that Thread and opens no second.
        let thread = front(cx, &ws);
        let session = format!("home-reply-{layout:?}");
        hear(cx, &ws, thread, &[crate::chat::Event::Reset, crate::chat::Event::Hello { who: "Claude Code".into(), cwd: roots[0].clone(), ready: true, session: Some(session.clone()) }]);
        let kept = store.read();
        let tied: Vec<_> = kept.get(&id).expect("kept").bindings.iter().filter(|binding| binding.is_active()).collect();
        assert!(tied.len() == 1 && tied[0].conversation.as_deref() == Some(session.as_str()), "tied to the conversation that its agent named, once ({layout:?}): {tied:?}");
        for _ in 0..2 {
            with(cx, handle, &ws, |ws, window, cx| ws.talk_to_assistant(id.as_str(), window, cx));
            assert_eq!(counts(cx, &ws), made, "a press on it begins no second Thread ({layout:?})");
        }

        // Changed with nothing changed: the sheet names no Project (the folder of its own is none of the person's), and saving keeps the folder and the tie.
        with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(id.clone()), window, cx));
        let held = sheet_fields(cx, &ws).expect("the sheet of a change is open");
        assert!(held.folders.is_empty() && held.reach == Reach::Personal, "the sheet lists no Project for it ({layout:?}): {held:?}");
        with(cx, handle, &ws, |ws, window, cx| ws.save_assistant_sheet(window, cx));
        assert!(!sheet_is_open(cx, &ws), "saving with nothing changed goes through ({layout:?})");
        let kept = store.read();
        let ada = kept.get(&id).expect("kept");
        let roots_after: Vec<String> = ada.allowed.iter().map(|allowed| allowed.root.clone()).collect();
        assert_eq!(roots_after, roots, "the folder of its own is as it was ({layout:?})");
        assert_eq!(ada.bindings.iter().filter(|binding| binding.is_active()).count(), 1, "and so is the tie to its conversation ({layout:?})");
    }
}

#[gpui_kit::test]
fn no_project_is_a_choice_of_the_list_and_a_project_that_is_chosen_is_the_one_it_works_in(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    // The window knows one Project, as before it is chosen already: a person who wants none says so with the first row of the list.
    let ((_guard, handle, ws, store), _) = sheet_of_a_new_assistant(cx, TabsLayout::Horizontal, "choice", 1);
    let root = ws.read_with(cx, |ws, _| ws.known_projects()).first().cloned().expect("the window lists one Project");
    assert_eq!(sheet_fields(cx, &ws).map(|fields| fields.folders), Some(vec![root.clone()]), "the one Project that the window knows is chosen already");
    type_in_sheet(cx, handle, &ws, "Kit");
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    click(cx, handle, "assistant-sheet", "assistant-sheet-folder-none");
    assert!(!projects_open(cx, handle), "the pick is the choice, and the list goes away with it");
    assert_eq!(sheet_fields(cx, &ws).map(|fields| (fields.name, fields.folders)), Some(("Kit".to_string(), Vec::new())), "no Project is chosen, and the name stays");
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    cx.run_until_parked();
    frames(cx, handle);
    let own = allowed_in(&store, "Kit");
    assert!(own.len() == 1 && is_home(&own[0]) && !same(Path::new(&own[0]), &root), "allowed in a folder of its own and not in the Project that was chosen first: {own:?}");
    assert!(!thread_folder(cx, &ws).starts_with(&root), "and its Thread is not in that Project");

    // The control: the same sheet with the Project chosen is allowed in that Project, and makes no folder of its own.
    click(cx, handle, "", "new-tab");
    cx.run_until_parked();
    press_the_tile(cx, handle);
    type_in_sheet(cx, handle, &ws, "Wren");
    pick_project(cx, handle, 0);
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    cx.run_until_parked();
    assert_eq!(allowed_in(&store, "Wren"), text_of(&[&root]), "allowed in the Project that was chosen, and in no other");
}

#[gpui_kit::test]
fn another_folder_comes_from_the_system_dialog_as_a_step_of_its_own_and_a_dialog_that_is_closed_changes_nothing(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let ((_guard, handle, ws, store), _) = sheet_of_a_new_assistant(cx, TabsLayout::Horizontal, "dialog", 2);
    let elsewhere = project_folder("dialog-elsewhere");
    type_in_sheet(cx, handle, &ws, "Mira");

    // The row asks the dialog for one folder, and the dialog is closed with none: nothing changes.
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    press_key(cx, handle, "end");
    press_key(cx, handle, "enter");
    assert!(cx.did_prompt_for_paths(), "the system's dialog was asked for");
    cx.simulate_path_prompt_response(|options| {
        assert!(options.directories && !options.files && !options.multiple, "one folder: {options:?}");
        None
    });
    cx.run_until_parked();
    assert_eq!(sheet_fields(cx, &ws).map(|fields| (fields.name, fields.folders)), Some(("Mira".to_string(), Vec::new())), "a dialog that is closed changes nothing");
    assert!(sheet_is_open(cx, &ws) && store.read().all().is_empty(), "the sheet is open and nothing was made");

    // It answers with a folder that no Project is: it is the choice, and it is listed from then on. The answer allows nothing and makes nothing by itself.
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    click(cx, handle, "assistant-sheet", "assistant-sheet-folder-other");
    assert!(cx.did_prompt_for_paths(), "the dialog was asked for again");
    let given = elsewhere.clone();
    cx.simulate_path_prompt_response(move |_| Some(vec![given.clone()]));
    cx.run_until_parked();
    assert_eq!(sheet_fields(cx, &ws).map(|fields| fields.folders), Some(vec![elsewhere.clone()]), "the folder that the dialog gave is the one chosen");
    assert!(sheet_is_open(cx, &ws) && store.read().all().is_empty(), "and the answer allowed and made nothing");
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    assert!(drawn(cx, handle, "assistant-sheet-folder-").contains(&"assistant-sheet-folder-2".to_string()), "it is a row of the list now, after the two Projects: {:?}", drawn(cx, handle, "assistant-sheet-folder-"));
    press_key(cx, handle, "escape");

    // Saved, it is the one folder that the assistant is allowed in.
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    cx.run_until_parked();
    assert_eq!(allowed_in(&store, "Mira"), text_of(&[&elsewhere]), "allowed in the folder that the dialog gave, and in no other");
}

#[gpui_kit::test]
fn another_agent_for_the_work_is_a_setting_that_a_person_switches_on_and_what_an_assistant_has_is_shown_and_kept(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    claude_lists_two_models();
    let ((_guard, handle, ws, store), _) = sheet_of_a_new_assistant(cx, TabsLayout::Horizontal, "executor", 1);
    type_in_sheet(cx, handle, &ws, "Ada");
    click(cx, handle, "assistant-sheet", "assistant-sheet-more");

    // One pair of agent and model is what it has: the switch is there, and the lines of another agent are not.
    assert!(!drawn(cx, handle, "assistant-sheet-executor").is_empty(), "the setting is on the sheet");
    assert!(drawn(cx, handle, "assistant-sheet-works-").is_empty(), "and the lines for another agent are not, until it is asked for");
    click(cx, handle, "assistant-sheet", "assistant-sheet-executor");
    assert!(!drawn(cx, handle, "assistant-sheet-works-model").is_empty() && !drawn(cx, handle, "assistant-sheet-works-same").is_empty(), "switched on, the agent and the model of its work are asked for");
    // What was set is gone with the switch: nothing but a person's own word sets another agent up.
    with(cx, handle, &ws, |ws, _, _| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        sheet.fields.works_agent = "claude".to_string();
        sheet.fields.works_model = "sonnet".to_string();
    });
    click(cx, handle, "assistant-sheet", "assistant-sheet-executor");
    let held = sheet_fields(cx, &ws).expect("the sheet is open");
    assert!(held.works_agent.is_empty() && held.works_model.is_empty(), "switched off, what was set for it is gone");
    assert!(drawn(cx, handle, "assistant-sheet-works-").is_empty(), "and so are its lines");
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    cx.run_until_parked();
    assert_eq!(store.read().active().find(|one| one.name == "Ada").map(|one| one.works.clone()), Some(None), "an assistant made with one pair has no other agent for its work");

    // One that has another agent for its work shows it as it is and keeps it through a change that does not touch it; one that has none is not given one by the sheet.
    let (with_two, with_one) = {
        let two = store.create(Draft { talks: seat_with("claude", "opus"), works: Some(seat_with("claude", "sonnet")), ..personal("Kit") }).expect("made");
        let one = store.create(Draft { talks: seat_with("claude", "opus"), ..personal("Wren") }).expect("made");
        (two, one)
    };
    changed(cx, &ws);
    for (id, shown) in [(with_two, true), (with_one, false)] {
        // A conversation model is on the main form. Only a separate worker opens More automatically.
        with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(id.clone()), window, cx));
        arrived(cx, handle, "assistant-sheet");
        if !shown {
            assert!(drawn(cx, handle, "assistant-sheet-executor").is_empty());
            click(cx, handle, "assistant-sheet", "assistant-sheet-more");
        }
        assert!(!drawn(cx, handle, "assistant-sheet-executor").is_empty(), "the setting is on the sheet");
        assert_eq!(!drawn(cx, handle, "assistant-sheet-works-model").is_empty(), shown, "the model for its work is on the sheet only where it has one");
        let before = store.read().get(&id).map(|one| (one.talks.clone(), one.works.clone()));
        click(cx, handle, "assistant-sheet", "assistant-sheet-save");
        cx.run_until_parked();
        assert_eq!(store.read().get(&id).map(|one| (one.talks.clone(), one.works.clone())), before, "a change that does not touch them keeps both the agents and the models as they were");
    }
}

#[gpui_kit::test]
fn a_projects_own_assistant_still_needs_its_project_and_its_line_names_the_one_it_holds(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let ((_guard, handle, ws, store), projects) = sheet_of_a_new_assistant(cx, TabsLayout::Horizontal, "own", 2);
    type_in_sheet(cx, handle, &ws, "Wren");
    click(cx, handle, "assistant-sheet", "assistant-sheet-more");
    click(cx, handle, "assistant-sheet", "assistant-sheet-project");

    // One Project's own with none chosen is refused as it was, and nothing is made: no folder of its own stands in for the Project.
    assert_eq!(sheet_fields(cx, &ws).map(|fields| fields.folders), Some(Vec::new()), "no Project is chosen");
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    assert!(sheet_is_open(cx, &ws) && sheet_fault(cx, &ws).is_some(), "the save is refused, in words, and the sheet stays");
    assert!(store.read().all().is_empty(), "and nothing was made");

    // The Project is chosen, and the save goes through.
    pick_project(cx, handle, 1);
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    cx.run_until_parked();
    assert_eq!(allowed_in(&store, "Wren"), text_of(&[&projects[1]]), "allowed in the Project that was chosen, and in no other");

    // The sheet that changes it names that Project, the second of the two that the window lists, and not the first.
    let id = store.read().active().find(|one| one.name == "Wren").map(|one| one.id.clone()).expect("Wren is kept");
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(id.clone()), window, cx));
    let (named, other) = ws.read_with(cx, |ws, _| (ws.assistant_own_project_words(None).map(|words| words.0), ws.config.project_label(&projects[0])));
    let own = ws.read_with(cx, |ws, _| ws.config.project_label(&projects[1]));
    assert_ne!(own, other, "the two Projects have names that differ");
    assert_eq!(named, Some(own), "the line says the Project that the assistant holds");
}
