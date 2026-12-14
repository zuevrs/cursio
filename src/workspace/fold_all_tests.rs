//! Fold other projects (`build96`, t4, called Fold all projects until the palette's pack of 2026-12-03): one palette command folds the tabs of every project but the one in front into their chips, the old
//! `Unfold the projects' tabs` opens them all again, and a window that is opened again has the folds it was closed with (`State::folded`).
//! The command is run the way a person runs it, by typing its name in the palette; the windows are of GPUI's test platform with stand-in
//! panes, a tab for each name given, kept with the project of that name (a tab is of a project when it is kept with it).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit as kit;
use super::*;
use crate::config::{Config, State};
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use crate::testkit::steps::settle;

/// A window with a tab for each of `projects` (its name; an empty one is a tab in no project), the first in front, with the app's keys.
fn open(cx: &mut TestAppContext, projects: &[&str]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let projects: Vec<String> = projects.iter().map(|name| name.to_string()).collect();
    let (guard, handle, view) = kit::window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for (ix, name) in projects.iter().enumerate() {
            tab_of(&mut ws, &[ix as u32 + 1], &format!("tab {ix}"), window, cx);
            if !name.is_empty() {
                ws.tabs[ix].kept_with = Some(root(name));
            }
        }
        ws.active = 0;
        ws
    });
    // The keys are heard where the keyboard is: in the pane of the tab in front.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

fn root(name: &str) -> PathBuf {
    PathBuf::from("/tmp").join(format!("fold-all-{name}"))
}

/// The command is typed in the palette and chosen with Return.
fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, words: &str) {
    cx.simulate_keystrokes(handle, "cmd-shift-p");
    settle(cx, handle);
    let typed: Vec<String> = words.chars().map(|letter| if letter == ' ' { "space".to_string() } else { letter.to_string() }).collect();
    cx.simulate_keystrokes(handle, &typed.join(" "));
    settle(cx, handle);
    cx.simulate_keystrokes(handle, "enter");
    settle(cx, handle);
}

fn folded(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<PathBuf> {
    cx.update(|cx| {
        let mut roots: Vec<PathBuf> = view.read(cx).folded.iter().cloned().collect();
        roots.sort();
        roots
    })
}

/// The project that the tab at `ix` is in, as the window reads it.
fn root_of(cx: &mut TestAppContext, view: &Entity<Workspace>, ix: usize) -> PathBuf {
    cx.update(|cx| view.read(cx).tab_root_at(ix).expect("the tab is in a project"))
}

fn said(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| {
        let ws = view.read(cx);
        let id = ws.tabs.get(ws.active)?.focused;
        ws.panes.get(&id)?.note.as_ref().map(|note| note.text.clone())
    })
}

#[gpui_kit::test]
fn the_palette_folds_every_project_but_the_one_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &["a", "b", "a", "c", ""]);
    run(cx, handle, "fold other projects");
    let (b, c) = (root_of(cx, &view, 1), root_of(cx, &view, 3));
    let mut wanted = vec![b, c];
    wanted.sort();
    assert_eq!(folded(cx, &view), wanted, "the projects b and c are folded; a, which has the tab in front, is not, and a tab in no project has none");
    assert_eq!(cx.update(|cx| view.read(cx).active), 0, "the tab in front is where it was");
}

#[gpui_kit::test]
fn the_project_of_the_tab_in_front_is_left_open_wherever_that_tab_stands(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &["a", "b", "a", "c"]);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.select_tab_at(3, window, cx))).expect("the window is open");
    run(cx, handle, "fold other projects");
    let (a, b) = (root_of(cx, &view, 0), root_of(cx, &view, 1));
    let mut wanted = vec![a, b];
    wanted.sort();
    assert_eq!(folded(cx, &view), wanted, "now c has the tab in front, and a and b are folded");
}

// Mended to the new fact: the row is left out of the palette where there is no other project to fold (a press of it went nowhere), so typing its name finds nothing to pick. The command
// itself still says so where it is run another way, and folds nothing.
#[gpui_kit::test]
fn with_no_other_project_the_row_is_not_listed_and_the_command_says_so_where_it_is_run_another_way(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &["a", "a", ""]);
    let listed = cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == crate::palette::Choice::Command(Command::FoldAllProjects)));
    assert!(!listed, "there is no other project to fold, so the row is not there");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(Command::FoldAllProjects, window, cx))).expect("the window is open");
    assert_eq!(folded(cx, &view), Vec::<PathBuf>::new());
    assert_eq!(said(cx, &view).as_deref(), Some("There is no other project to fold"));
}

#[gpui_kit::test]
fn the_palette_unfolds_all_of_them_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &["a", "b", "c"]);
    run(cx, handle, "fold other projects");
    assert_eq!(folded(cx, &view).len(), 2);
    run(cx, handle, "unfold the projects");
    assert_eq!(folded(cx, &view), Vec::<PathBuf>::new(), "the old command opens every project's tabs");
}

#[gpui_kit::test]
fn the_folds_are_written_with_the_layout_and_a_window_that_is_opened_again_has_them(cx: &mut TestAppContext) {
    let (guard, handle, view) = open(cx, &["a", "b", "c"]);
    // Two projects are folded by the command of the project itself, which is there today: what the restart keeps does not depend on how it was folded.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let (b, c) = (ws.tab_root_at(1).expect("tab 1 is in a project"), ws.tab_root_at(2).expect("tab 2 is in a project"));
            assert!(ws.fold_project(&b, window, cx) && ws.fold_project(&c, window, cx));
        })
    })
    .expect("the window is open");
    let saved = cx.update(|cx| view.read(cx).state(cx));
    let (b, c) = (root_of(cx, &view, 1), root_of(cx, &view, 2));
    let mut wanted = vec![b, c];
    wanted.sort();
    let mut written = saved.folded.clone();
    written.sort();
    assert_eq!(written, wanted, "the layout names the folded projects");
    drop(guard);
    // The next run reads what was written: the folds are there before any tab is.
    let (_second, _handle, again) = kit::window(cx, |window, cx| {
        let session = Session::connect(false).expect("test session");
        session.close();
        let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
        let scheme = crate::theme::schemes::default_for(Appearance::Dark);
        let state = State { folded: saved.folded.clone(), ..State::default() };
        Workspace::new(scheme, Config::default(), session, state, None, machines, window, cx)
    });
    assert_eq!(folded(cx, &again), wanted);
}
