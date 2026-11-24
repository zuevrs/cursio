//! Command-A in the change that is looked at (`select_all.rs`): every line of the change is picked, in the usual view and in the kit's viewer, and what is picked is
//! what Command-L hands the agent. The keys go through the window's real input path with the app's own keys bound; the project is a folder of the test's own with real git.

use super::add_key_tests::{frame, open, press, project, scene, told};
use super::*;
use gpui_kit::TestAppContext;

/// How many lines the window says are picked in the change, by the lines it would hand an agent.
fn picked(cx: &mut TestAppContext, scene: &super::add_key_tests::Scene) -> usize {
    scene.workspace.read_with(cx, |ws, _| ws.kit_selection().len())
}

#[gpui_kit::test]
fn command_a_in_the_usual_view_picks_every_line_and_command_l_hands_them_to_the_agent(cx: &mut TestAppContext) {
    let folder = project("select-all-usual");
    let scene = scene(cx, &folder.0, false);
    open(cx, &scene);
    assert_eq!(picked(cx, &scene), 0, "nothing is picked until the key is pressed");

    press(cx, &scene, "cmd-a");
    let every = scene.workspace.read_with(cx, |ws, _| match ws.files.card.peek.as_ref().map(|peek| &peek.state) {
        Some(Looked::Shown(shown)) => select_all::every_line(shown).len(),
        _ => 0,
    });
    assert!(every >= 7, "the piece has its changed lines and the lines around them: {every}");
    assert_eq!(picked(cx, &scene), every, "every line of the change is picked");
    let drawn = crate::workspace::popover_kit::drawn(cx, scene.handle, "peek-");
    assert!(drawn.contains(&"peek-selection-clear".to_string()) && drawn.contains(&"peek-send-selection".to_string()), "the bar that says how many are picked is there: {drawn:?}");

    press(cx, &scene, "cmd-l");
    let said = told(cx, &scene);
    assert!(said.contains("changed 5") && said.contains("line 2") && said.contains("line 8"), "the agent is told of the whole change, the lines round the changed one too: {said:?}");
}

#[gpui_kit::test]
fn escape_lets_the_picked_lines_go_before_it_puts_the_change_away(cx: &mut TestAppContext) {
    let folder = project("select-all-escape");
    let scene = scene(cx, &folder.0, false);
    open(cx, &scene);
    press(cx, &scene, "cmd-a");
    assert!(picked(cx, &scene) > 0);

    press(cx, &scene, "escape");
    assert_eq!(picked(cx, &scene), 0, "the first Escape lets the lines go");
    assert!(scene.workspace.read_with(cx, |ws, _| ws.files.card.peek.is_some()), "and the change is still there");
    press(cx, &scene, "escape");
    assert!(scene.workspace.read_with(cx, |ws, _| ws.files.card.peek.is_none()), "the next one puts it away, as it did before");
}

#[gpui_kit::test]
fn the_clear_button_of_the_bar_lets_every_line_go(cx: &mut TestAppContext) {
    let folder = project("select-all-clear");
    let scene = scene(cx, &folder.0, false);
    open(cx, &scene);
    press(cx, &scene, "cmd-a");
    assert!(picked(cx, &scene) > 0);
    crate::workspace::popover_kit::click(cx, scene.handle, "peek-", "peek-selection-clear");
    frame(cx, &scene);
    assert_eq!(picked(cx, &scene), 0);
}

#[gpui_kit::test]
fn command_a_in_the_kits_viewer_picks_the_whole_change_in_the_viewer_and_keeps_its_lines(cx: &mut TestAppContext) {
    let folder = project("select-all-kit");
    let scene = scene(cx, &folder.0, true);
    open(cx, &scene);
    assert_eq!(picked(cx, &scene), 0);

    // The command, and not the key: the viewer takes the keyboard once it is drawn, and it has a Command-A of its own that picks one side of the change, so which of the two hears the key
    // depends on the frame that it is pressed in. The command is what the key of the overlay runs.
    scene.workspace.update(cx, |ws, cx| ws.peek_select_all(cx));
    frame(cx, &scene);
    let every = scene.workspace.read_with(cx, |ws, _| match ws.files.card.peek.as_ref().map(|peek| &peek.state) {
        Some(Looked::Shown(shown)) => select_all::every_line(shown).len(),
        _ => 0,
    });
    assert_eq!(picked(cx, &scene), every, "what the kit's viewer keeps is every line of the change");
    let in_viewer = scene.workspace.read_with(cx, |ws, cx| {
        ws.files.card.peek.as_ref().and_then(|peek| peek.kit.as_ref()).and_then(|kit| kit.state.read(cx).selected_lines()).is_some()
    });
    assert!(in_viewer, "and the viewer shows them picked");

    press(cx, &scene, "cmd-l");
    assert!(told(cx, &scene).contains("changed 5"), "{:?}", told(cx, &scene));
}

#[gpui_kit::test]
fn command_a_where_the_change_has_no_lines_picks_nothing(cx: &mut TestAppContext) {
    let folder = project("select-all-nothing");
    let scene = scene(cx, &folder.0, false);
    open(cx, &scene);
    // The change says why it has nothing to show, as it does when the file does not differ any more.
    scene.workspace.update(cx, |ws, _| {
        ws.files.card.peek.as_mut().expect("a change is looked at").state = Looked::Said("It does not differ from the last commit any more.".to_string());
    });
    frame(cx, &scene);
    press(cx, &scene, "cmd-a");
    assert_eq!(picked(cx, &scene), 0);
    assert!(scene.workspace.read_with(cx, |ws, _| ws.files.card.peek.as_ref().is_some_and(|peek| !peek.all)), "nothing is marked as picked either");
}
