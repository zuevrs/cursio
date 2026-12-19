//! A new assistant that begins from another one (`Make another like it`) or from picked messages (`Make an assistant` on the card of a range): the sheet opens with those words and nothing else,
//! says where they came from, and makes nothing until it is saved; leaving it writes nothing. A real window of GPUI's test platform with stand-in panes and assistants kept in a file of the test's own;
//! no agent is started and no model is asked.

use super::assistant_sheet::Began;
use super::assistants_tests::{counts, project_folder, scene, with};
use super::*;
use crate::assistants::record::Draft;
use crate::assistants::sheet::Reach;
use crate::testkit::assistants::{of_project, seat};
use gpui_kit::TestAppContext;

// A number that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const TAB: PaneId = 9765;

/// What the open sheet holds: its fields and where its words came from.
fn held(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<(crate::assistants::sheet::Fields, Option<Began>)> {
    ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().map(|sheet| (sheet.fields.clone(), sheet.began.clone())))
}

#[gpui_kit::test]
fn a_sheet_made_like_an_assistant_has_its_role_and_agent_and_none_of_its_ties_and_makes_nothing_until_create(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "like", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let root = project_folder("assistants-like");
    let root_text = root.to_string_lossy().to_string();
    let source = store.create(Draft { talks: seat("claude"), role: "reviews diffs".into(), ..of_project("Mira", &root_text) }).expect("made");
    super::assistants_tests::tie(&store, &source, &root, "claude", "conv-1");
    super::assistants_tests::changed(cx, &ws);
    let before = store.read();
    let panes = counts(cx, &ws);

    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet_like(source.clone(), window, cx));
    let (fields, began) = held(cx, &ws).expect("the sheet is open");
    assert_eq!((fields.role.as_str(), fields.agent.as_str()), ("reviews diffs", "claude"), "its role and its agent are the words it starts with");
    assert!(fields.name.is_empty(), "a name is given by the person");
    assert!(!fields.folders.contains(&root), "the Project that the source is allowed in is not handed over");
    assert_eq!(began, Some(Began::Like { name: "Mira".into() }), "and the sheet says whose words they are");
    assert_eq!(store.read().all().len(), 1, "opening it made nothing");

    // Left: nothing was written, and the source is as it was.
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));
    assert!(held(cx, &ws).is_none());
    assert_eq!(store.read().get(&source), before.get(&source));
    assert_eq!(store.read().all().len(), 1);

    // Opened again and made: a Project's assistant needs its Project, so the person chooses what it is, and then it is made, with an identity of its own.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet_like(source.clone(), window, cx));
    with(cx, handle, &ws, |ws, window, cx| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        // Whatever Project the window itself would offer, the person has not chosen one yet.
        sheet.fields.folders.clear();
        let name = sheet.name.clone();
        name.update(cx, |field, cx| field.type_text("Wren", window, cx));
    });
    cx.run_until_parked();
    with(cx, handle, &ws, |ws, window, cx| ws.save_assistant_sheet(window, cx));
    assert!(held(cx, &ws).is_some(), "a Project's assistant with no Project is refused, and the sheet stays");
    assert_eq!(store.read().all().len(), 1, "nothing was made by the refusal");
    // MENDED TO THE NEW FACT: a personal assistant with no Project used to be refused as well, because it could not be opened anywhere. It needs none now (it works in a folder of its own that is none
    // of the person's), so a Project's own assistant is the only one that is refused for lacking one; the test goes on with a personal one that the person gives the one Project.
    with(cx, handle, &ws, |ws, _, _| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        sheet.fields.reach = Reach::Personal;
        assert!(sheet.fields.missing().is_none(), "a personal assistant with no Project is not refused for that");
    });
    assert!(held(cx, &ws).is_some() && store.read().all().len() == 1, "and asking made nothing: the sheet stays");
    with(cx, handle, &ws, |ws, window, cx| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        sheet.fields.folders = vec![root.clone()];
        ws.save_assistant_sheet(window, cx);
    });
    assert!(held(cx, &ws).is_none(), "made: the sheet is gone");
    let after = store.read();
    assert_eq!(after.all().len(), 2);
    let wren = after.active().find(|one| one.name == "Wren").expect("Wren is kept");
    assert_ne!(wren.id, source, "an identity of its own");
    assert_eq!((wren.role.as_str(), wren.talks.agent.as_str()), ("reviews diffs", "claude"));
    assert!(wren.bindings.is_empty(), "no conversation of the source's: nothing was given to it that the person did not give");
    assert_eq!(wren.allowed.iter().map(|allowed| allowed.root.clone()).collect::<Vec<_>>(), [root_text], "and the one Project that the person chose");
    assert_eq!(after.get(&source), before.get(&source), "the source is as it was");
    // MENDED TO THE NEW FACT: Create & open opens the Thread of what it made where its agent can start on the Mac that runs this test: one tab and one pane, or none where it cannot. The test does not
    // decide which Mac that is, and in neither case is anything sent.
    let (tabs, here) = counts(cx, &ws);
    assert!((tabs, here) == panes || (tabs, here) == (panes.0 + 1, panes.1 + 1), "at most the one Thread of what was made: {:?} from {panes:?}", (tabs, here));
}

#[gpui_kit::test]
fn a_sheet_from_picked_messages_has_the_proposed_role_and_chooses_nothing_else_and_leaving_it_writes_nothing(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "messages", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let panes = counts(cx, &ws);

    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet_from_messages("triages bug reports".into(), 2, window, cx));
    let (fields, began) = held(cx, &ws).expect("the sheet is open");
    assert_eq!(fields.role, "triages bug reports");
    // MENDED TO THE NEW FACT: the sheet used to choose no agent at all. Where an agent is ready here the sheet now starts with it chosen (the one of the Thread in front, else the first that is ready),
    // so that Create has nothing to ask but a name; what the person did not choose is still the name, the model and the agent that does the work.
    assert!(fields.name.is_empty() && fields.model.is_empty() && fields.works_agent.is_empty(), "no name and no model are chosen for the person");
    assert_eq!(began, Some(Began::Messages { picked: 2 }));

    // Create without a name or an agent says what is missing and makes nothing.
    with(cx, handle, &ws, |ws, window, cx| ws.save_assistant_sheet(window, cx));
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().and_then(|sheet| sheet.fault.clone())).is_some());
    assert!(store.read().all().is_empty());

    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));
    assert!(held(cx, &ws).is_none() && store.read().all().is_empty(), "Esc: nothing was made");
    assert_eq!(counts(cx, &ws), panes);
}

#[gpui_kit::test]
fn a_source_that_was_put_away_or_is_not_there_opens_no_sheet_and_makes_nothing(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "gone", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let id = store.create(crate::testkit::assistants::personal("Wren")).expect("made");
    super::assistants_tests::changed(cx, &ws);
    let seen = store.read().get(&id).map(|one| one.revision).expect("kept");
    store.archive(&id, seen).expect("put away from another window");

    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet_like(id.clone(), window, cx));
    assert!(held(cx, &ws).is_none(), "an assistant that is put away is not one to make another like");
    assert_eq!(store.read().all().len(), 1);
}
