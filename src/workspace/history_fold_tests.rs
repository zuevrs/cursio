//! The fold of a project's past sessions in the list at the side (`card/history_fold.rs`): what the window keeps of it, which is the project's and not a tab's, and what a press does to the
//! ring of the keys. How the line looks is a picture's, not a test's.

use super::*;
use crate::config::{Config, State};
use crate::session::Session;
use crate::theme::Appearance;
use crate::workspace::popover_kit;

/// A window with no pane of its own, made with `state` (what was kept for it).
fn a_workspace(cx: &mut gpui_kit::TestAppContext, state: State) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>) {
    popover_kit::window(cx, move |window, cx| {
        let session = Session::connect(false).expect("test session");
        session.close();
        let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
        let scheme = crate::theme::schemes::default_for(Appearance::Dark);
        let mut ws = Workspace::new(scheme, Config::default(), session, state, None, machines, window, cx);
        ws._scan = None;
        ws._quiet = None;
        ws._news = None;
        ws.files.watch = None;
        ws.projects.watch = None;
        let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
        for id in ids {
            ws.session.unregister(id);
        }
        ws.tabs.clear();
        ws.panes.clear();
        ws
    })
}

fn project(name: &str) -> PathBuf {
    PathBuf::from("/tmp").join(format!("history-{name}"))
}

#[gpui_kit::test]
fn the_folds_are_saved_in_order_and_are_the_projects_not_a_tabs(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx, State::default());
    let (app, other) = (project("app"), project("other"));
    let _ = handle.update(cx, |_, _, cx| {
        workspace.update(cx, |ws, cx| {
            assert_eq!(ws.state(cx).past_folded, Vec::<PathBuf>::new(), "nothing folded: nothing saved");
            // No tab of either project is open: the fold is the folder's.
            ws.toggle_history_fold(&other, cx);
            ws.toggle_history_fold(&app, cx);
            assert_eq!(ws.state(cx).past_folded, vec![app.clone(), other.clone()], "in order, so that the same folds are the same file");
            ws.toggle_history_fold(&app, cx);
            assert_eq!(ws.state(cx).past_folded, vec![other.clone()], "a second press brings the rows back");
        })
    });
}

#[gpui_kit::test]
fn a_fold_that_was_saved_is_there_when_the_window_comes_back(cx: &mut gpui_kit::TestAppContext) {
    let (app, other) = (project("saved-app"), project("saved-other"));
    let (_guard, handle, workspace) = a_workspace(cx, State { past_folded: vec![other.clone(), app.clone()], ..State::default() });
    let _ = handle.update(cx, |_, _, cx| {
        workspace.update(cx, |ws, cx| {
            assert!(ws.past_folded.contains(&app) && ws.past_folded.contains(&other));
            assert!(!ws.past_folded.contains(&project("saved-third")), "another project's rows are not folded");
            assert_eq!(ws.state(cx).past_folded, vec![app.clone(), other.clone()]);
        })
    });
}

#[gpui_kit::test]
fn a_press_on_the_line_takes_the_ring_of_the_keys_back_to_the_first_stop(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx, State::default());
    let app = project("ring");
    let _ = handle.update(cx, |_, _, cx| {
        workspace.update(cx, |ws, cx| {
            ws.files.card.session_pick = 4;
            ws.toggle_history_fold(&app, cx);
            assert_eq!(ws.files.card.session_pick, 0, "the row it stood on may be gone");
        })
    });
}
