//! The ways a switch can fail that nobody named (`build221`, question 4).
//!
//! A program that is not on the computer, a Thread that is refused its session, an agent that ends in its first second and one that never says it is up are pinned
//! (`switch_failed_tests`, `chat_states`: the words of each failure and the way out that goes with it). Two were not: a folder that is deleted while a Thread or a screen
//! stands in it, where the form that opens starts "somewhere else" (the server starts a pane whose folder is gone where it is itself) and the agent looks for its session
//! in a folder that has none, so the person saw an agent's error and no word of why; and an agent whose list of models is empty (a start that failed to read it), where
//! what the Thread was to be asked for has nothing to be asked of. The panes are stand-ins (`switch_unwritten_tests`): nothing is spawned.

use super::switch_back_tests::scene;
use super::switch_picks_tests::{option, there_and_back_after};
use super::switch_unwritten_tests::{folder, homes_in, let_card_in, scene as thread_scene, screen_is_up, session_of, stand_in_wrote, with};
use super::*;
use crate::sessions::Product;
use gpui_kit::TestAppContext;

/// What the pane that took the place of a switched one will say once its form is up.
fn then_says(ws: &Workspace, pane: PaneId) -> Option<String> {
    ws.panes[&pane].switching.as_ref().and_then(|held| held.then_says.clone())
}

#[gpui_kit::test]
fn a_switch_in_a_folder_that_is_gone_says_so_once_the_form_is_up_in_each_direction(cx: &mut TestAppContext) {
    let dir = folder("gone-folder");
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    stand_in_wrote(&homes_in(&dir), &root, Product::Claude, &session, 1);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = thread_scene(cx, 150, Product::Claude, &session, &root);
    // The folder that the Thread works in is deleted while it is open, and the person presses Show Terminal.
    std::fs::remove_dir_all(&root).unwrap();
    let screen = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(150, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(screen, 150, "the press switched");
    let said = with(cx, handle, &workspace, |ws, _, _| then_says(ws, screen)).expect("the pane says why it started somewhere else");
    assert!(said.contains("not there any more") && said.contains("project"), "it names the folder and says it is gone: {said}");
    assert_eq!(said.lines().count(), 1, "one quiet line");
    // The screen comes up, and Show Thread goes back: the folder is still gone, and the Thread says so as well.
    with(cx, handle, &workspace, |ws, _, cx| {
        screen_is_up(ws, screen, "claude", &root, cx);
        let_card_in(ws, screen, Duration::from_millis(400));
        ws.watch_switch(screen, cx);
        ws.panes.get_mut(&screen).expect("the pane").switching = None;
    });
    let thread = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(screen, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(thread, screen, "the press switched back");
    let said = with(cx, handle, &workspace, |ws, _, _| then_says(ws, thread)).expect("and so does the Thread");
    assert!(said.contains("not there any more") && said.contains("project"), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_folder_that_is_there_has_nothing_said_of_it(cx: &mut TestAppContext) {
    let dir = folder("folder-there");
    let (root, session) = (dir.join("project"), session_of(Product::Claude));
    stand_in_wrote(&homes_in(&dir), &root, Product::Claude, &session, 1);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = thread_scene(cx, 151, Product::Claude, &session, &root);
    let screen = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(151, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(screen, 151);
    assert_eq!(with(cx, handle, &workspace, |ws, _, _| then_says(ws, screen)), None, "the folder is there: there is nothing to say");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_folder_on_another_computer_is_not_looked_for_here(cx: &mut TestAppContext) {
    // The folder of a pane on another computer is a path there: a Mac that has no such folder says nothing of it.
    let (_guard, handle, workspace) = scene(cx, 152, Form::Terminal, "folder-elsewhere", false);
    let thread = with(cx, handle, &workspace, |ws, window, cx| {
        ws.panes[&152].terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/nonexistent/devbox/project")));
        ws.machine = Some("devbox".to_string());
        ws.switch_form_with(152, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(thread, 152, "the press switched");
    let said = with(cx, handle, &workspace, |ws, _, _| then_says(ws, thread)).unwrap_or_default();
    assert!(!said.contains("not there any more"), "{said}");
}

#[gpui_kit::test]
fn an_agent_with_no_models_to_offer_still_has_the_thread_that_comes_back_and_nothing_is_asked_of_it(cx: &mut TestAppContext) {
    // The Thread had picked the second model at a high level, went to its screen, and the Thread that comes back is told an empty list: nothing it has can take what was
    // held, so it is asked for nothing and it is the Thread of the session all the same (a panic or a stuck loop of looks is what this would show).
    let picks = vec![option("model", "model", "opus", &["sonnet", "opus"]), option("effort", "thought_level", "xhigh", &["default", "low", "medium", "high", "xhigh", "max"])];
    let trip = there_and_back_after(cx, "empty-list", Product::Claude, 1, picks, Vec::new(), None, &[]);
    assert!(trip.asked.is_empty(), "nothing to ask of a Thread that has no options: {:?}", trip.asked);
    assert!(trip.screen.contains("--model opus"), "the screen was started with what the Thread had picked: {}", trip.screen);
}
