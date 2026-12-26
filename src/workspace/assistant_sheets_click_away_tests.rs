//! A click beside a sheet of the assistants puts the sheet away and leaves the keyboard in the window, not in the sheet that is gone: the card of a hand-over, the sheet that makes or changes an
//! assistant, and the card that asks which Project one may work in. The layer of each tracks a focus handle, and GPUI gives the focus to such an element at every press on it, in a step that comes
//! AFTER the layer's own listener. So the click that put the sheet away first gave the keyboard back to the Thread and then took it into the handle of the sheet that was gone, and no key reached the
//! field or the terminal until the next click on it (the same fault, and the same remedy, as `tasks/click_away_tests.rs`). The test reads the key contexts along the path of the keyboard, as the
//! `keyboard` step of a script does: where the keyboard is in no element of the window the path is empty.

use super::assistants_tests::{changed, found_agents, project_folder, scene, with};
use super::popover_kit::{arrived, click_at};
use super::profile_tab::NoProgramsOnPath;
use super::*;
use crate::assistants::record::Draft;
use crate::chat_ui::Handing;
use crate::projects::Recents;
use crate::testkit::assistants::{of_project, personal, seat};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const TAB: PaneId = 9791;
const OTHER: PaneId = 9792;

/// The key contexts along the path of the keyboard, from the window down, after the window is drawn twice (so that what was left by what the test did is what the next frame meets).
pub(super) fn keyboard_path(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        window.context_stack().iter().map(|context| format!("{context:?}")).collect()
    })
    .expect("the window is open")
}

/// Whether the sheet's own key context is on the path of the keyboard.
pub(super) fn sheet_has_the_keyboard(path: &[String], context: &str) -> bool {
    path.iter().any(|one| one.contains(context))
}

/// The click is beside the card, at the left edge of the window: the card stands at the top in the middle, and nothing of it is there.
fn click_beside_the_card(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    click_at(cx, handle, 4.0, 300.0);
}

/// After the click the keyboard is in the window (the path has the window's own context on it) and not in the sheet (it is none of the path).
fn assert_keyboard_is_back(path: &[String], context: &str, what: &str) {
    assert!(
        path.iter().any(|one| one.contains("Workspace")) && !sheet_has_the_keyboard(path, context),
        "{what}: after the click beside it the keyboard is not back in the window (path {path:?}): no key reaches the Thread or the terminal until the next click on it"
    );
}

#[gpui_kit::test]
fn a_click_beside_the_card_of_a_hand_over_leaves_the_keyboard_in_the_window(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "click-away-card", &[(TAB, "one"), (OTHER, "two")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("click-away-card");
    for pane in [TAB, OTHER] {
        let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(root.clone())));
    }
    let mira = store.create(Draft { talks: seat("claude"), ..of_project("Mira", &root.to_string_lossy()) }).expect("made");
    changed(cx, &ws);
    let said = Handing { assistant: mira.as_str().to_string(), words: "check this".to_string(), selection: String::new(), files: Vec::new(), repeats: Vec::new(), typed: "@Mira".to_string(), at: 0, draft: "@Mira check this".to_string() };

    with(cx, handle, &ws, |ws, window, cx| ws.show_handover(TAB, said.clone(), window, cx));
    arrived(cx, handle, "handover-card");
    assert!(ws.read_with(cx, |ws, _| ws.assistants.handing.is_some()), "the card is open");
    assert!(sheet_has_the_keyboard(&keyboard_path(cx, handle), "handover-card"), "while it is open the card has the keyboard");

    click_beside_the_card(cx, handle);
    assert!(ws.read_with(cx, |ws, _| ws.assistants.handing.is_none()), "the click beside the card puts it away");
    assert_keyboard_is_back(&keyboard_path(cx, handle), "handover-card", "the card of a hand-over");
}

#[gpui_kit::test]
fn a_click_beside_the_sheet_of_a_new_assistant_leaves_the_keyboard_in_the_window(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, _store) = scene(cx, "click-away-sheet", &[(TAB, "one"), (OTHER, "two")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);

    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    arrived(cx, handle, "assistant-sheet");
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_some()), "the sheet is open");
    assert!(sheet_has_the_keyboard(&keyboard_path(cx, handle), "assistant-sheet"), "while it is open the sheet has the keyboard");

    click_beside_the_card(cx, handle);
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_none()), "the click beside the sheet puts it away");
    assert_keyboard_is_back(&keyboard_path(cx, handle), "assistant-sheet", "the sheet of a new assistant");
}

#[gpui_kit::test]
fn a_click_beside_the_card_that_asks_which_project_leaves_the_keyboard_in_the_window(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "click-away-allow", &[(TAB, "one"), (OTHER, "two")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let listed = [project_folder("click-away-allow")];
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&listed)));
    let wren = store.create(personal("Wren")).expect("made");
    changed(cx, &ws);

    let asked = with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_allow(wren.clone(), None, window, cx));
    assert!(asked, "the card asks which Project");
    arrived(cx, handle, "assistant-allow");
    assert!(sheet_has_the_keyboard(&keyboard_path(cx, handle), "assistant-sheet"), "while it is open the card has the keyboard");

    click_beside_the_card(cx, handle);
    assert!(ws.read_with(cx, |ws, _| ws.assistants.allow.is_none()), "the click beside the card puts it away");
    assert_keyboard_is_back(&keyboard_path(cx, handle), "assistant-sheet", "the card that asks which Project");
}
