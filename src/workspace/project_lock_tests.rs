//! The lock of a project (`b252`, `project_lock.rs`): every tab of a locked project is closed as a pinned tab is, after ONE ask. The tests
//! take each way of closing in turn (the close button, the key on the last pane of a tab, Close Other Tabs, Close Tabs Below, closing the
//! project's group), the lock that is set and taken off, and what is kept of it. No tab here is in a real folder: a tab is of a project
//! when it is kept with it (`Tab::kept_with`), which is also how the sidebar groups it.

use super::*;
use super::tab_ops::{Busy, Held, closing_asks_with_children};
use crate::config::{Config, State};
use crate::palette::{Choice, Command};
use crate::session::Session;
use crate::theme::Appearance;
use crate::testkit::wire::pane_info_for_test;
use crate::workspace::popover_kit;

fn pane_info(id: PaneId) -> PaneInfo {
    PaneInfo { pid: id + 100, process: "zsh".to_string(), cwd: Some("/tmp".to_string()), ..pane_info_for_test(id) }
}

/// A tab of one idle pane that the server of the test never heard of, grouped under `project` (what keeps it with the project), pinned or
/// not. Its id is the answer.
fn attach_tab(ws: &mut Workspace, id: PaneId, project: Option<&Path>, pinned: bool, window: &mut Window, cx: &mut Context<Workspace>) -> u64 {
    let attached = ws.attach_pane(&pane_info(id), window, cx);
    ws.session.unregister(attached);
    let tab = ws.next_tab;
    ws.next_tab += 1;
    ws.tabs.push(Tab { id: tab, root: Node::Leaf(attached), focused: attached, name: None, kept_with: project.map(Path::to_path_buf), pinned, zoomed: None });
    tab
}

/// A window with no pane of its own, made with `state` (what was kept for it).
fn a_workspace(
    cx: &mut gpui_kit::TestAppContext,
    state: State,
) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>) {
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

/// What the window said last on the pane of the tab in front, where an ask is put.
fn said(ws: &Workspace) -> Option<String> {
    let id = ws.tabs.get(ws.active)?.focused;
    ws.panes.get(&id)?.note.as_ref().map(|note| note.text.clone())
}

fn read(ws: &mut Workspace) {
    ws.closing_pinned.age_for_test(Duration::from_secs(1));
    ws.closing_project.age_for_test(Duration::from_secs(1));
}

fn project(name: &str) -> PathBuf {
    PathBuf::from("/tmp").join(format!("lock-{name}"))
}

const LOCKED_TAB: &str = "Close locked tab? Close it again to confirm";
const PINNED_TAB: &str = "Close pinned tab? Close it again to confirm";

// ---- the words, as data -------------------------------------------------------------------------------------------

#[test]
fn what_holds_a_tab_says_why_and_a_busy_agent_is_said_first() {
    // The first argument is what holds the tab; only the last pane of a tab is the tab.
    assert_eq!(closing_asks_with_children(Held::Free, 1, &[], &[]), None);
    assert_eq!(closing_asks_with_children(Held::Pinned, 1, &[], &[]).as_deref(), Some(PINNED_TAB));
    assert_eq!(closing_asks_with_children(Held::Locked, 1, &[], &[]).as_deref(), Some(LOCKED_TAB));
    assert_eq!(closing_asks_with_children(Held::Locked, 2, &[], &[]), None, "one pane of two is not the tab");
    // An agent that works or waits is what the person most needs to hear, whatever holds the tab. MENDED to the new fact: an agent that works is `still working` in the line, as the row of the card says it.
    let working = [(Busy::Working, "Codex")];
    assert_eq!(
        closing_asks_with_children(Held::Locked, 1, &working, &[]).as_deref(),
        Some("Codex is still working. Close it again to confirm")
    );
    assert_eq!(
        closing_asks_with_children(Held::Locked, 1, &[], &[Busy::Waiting]).as_deref(),
        Some("1 agent it started is waiting for your answer. Close it again to confirm")
    );
}

#[test]
fn closing_several_tabs_says_how_many_are_locked() {
    use project_lock::bulk_asks;
    assert_eq!(bulk_asks(0, 0), None);
    assert_eq!(bulk_asks(0, 5), None, "no tab of a locked project: no ask of the lock");
    assert_eq!(bulk_asks(1, 1).as_deref(), Some("Close 1 locked tab? Do it again to confirm"));
    assert_eq!(bulk_asks(3, 3).as_deref(), Some("Close 3 locked tabs? Do it again to confirm"));
    assert_eq!(bulk_asks(2, 5).as_deref(), Some("Close 5 tabs, 2 of them locked? Do it again to confirm"));
    // More locked than there are tabs cannot be, and is not worse than all of them.
    assert_eq!(bulk_asks(9, 4).as_deref(), Some("Close 4 locked tabs? Do it again to confirm"));
}

#[test]
fn closing_the_group_of_a_project_says_how_many_it_holds_and_that_it_is_locked() {
    use project_lock::project_asks;
    assert_eq!(project_asks(3, "app", false), "Close the 3 tabs of app? Do it again to confirm", "the words of before the lock");
    assert_eq!(project_asks(3, "app", true), "Close the 3 tabs of app? They are locked. Do it again to confirm");
    // A project that holds one tab says `tab`: the count is of the group, and a group can be one.
    assert_eq!(project_asks(1, "app", false), "Close the 1 tab of app? Do it again to confirm");
    assert_eq!(project_asks(1, "app", true), "Close the 1 tab of app? They are locked. Do it again to confirm");
}

#[test]
fn closing_the_group_of_a_project_counts_its_tabs_in_the_form_of_the_number_in_russian() {
    use project_lock::project_asks;
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    for (count, said) in [(1, "1 вкладку"), (2, "2 вкладки"), (5, "5 вкладок"), (11, "11 вкладок"), (21, "21 вкладку"), (22, "22 вкладки")] {
        assert_eq!(project_asks(count, "app", false), format!("Закрыть {said} проекта app? Повторите, чтобы подтвердить"), "{count}");
        assert_eq!(project_asks(count, "app", true), format!("Закрыть {said} проекта app? Они заблокированы. Повторите, чтобы подтвердить"), "{count}, locked");
    }
}

#[test]
fn the_row_and_the_line_say_what_was_done() {
    assert_eq!(project_lock::row_words(false), "Lock tabs");
    assert_eq!(project_lock::row_words(true), "Unlock tabs");
    assert_eq!(project_lock::said_when("app", true), "Locked app: its tabs ask before they close");
    assert_eq!(project_lock::said_when("app", false), "Unlocked app: its tabs close as any tab does");
}

#[test]
fn a_lock_is_kept_only_for_a_folder_that_is_there() {
    let (here, gone) = (std::env::temp_dir(), PathBuf::from("/nowhere/at/all/lock-gone"));
    let kept = project_lock::kept(&[here.clone(), gone.clone()], |root| root.is_dir());
    assert_eq!(kept, [here.clone()].into_iter().collect());
    // A Computer's folders cannot be looked at from here: all of them are kept.
    assert_eq!(project_lock::kept(&[here.clone(), gone.clone()], |_| true).len(), 2);
    assert!(project_lock::kept(&[], |root| root.is_dir()).is_empty());
    // The same folder twice is one lock.
    assert_eq!(project_lock::kept(&[here.clone(), here], |_| true).len(), 1);
}

// ---- each way of closing --------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_close_button_of_a_tab_of_a_locked_project_asks_once_and_the_second_press_closes(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx, State::default());
    let (app, other) = (project("app"), project("other"));
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            for (id, project) in [(1, Some(&app)), (2, Some(&app)), (3, Some(&other)), (4, None)] {
                attach_tab(ws, id, project.map(PathBuf::as_path), false, window, cx);
            }
            ws.active = 0;
            // Nothing is locked: a tab of the project closes on one press, as it always did.
            ws.request_close_tab(3, window, cx);
            assert_eq!(ws.tabs.len(), 3, "the tab of no project closed on one press");
            attach_tab(ws, 5, None, false, window, cx);

            assert!(ws.set_project_locked(app.clone(), true, cx));
            ws.request_close_tab(0, window, cx);
            assert_eq!(ws.tabs.len(), 4, "the first press asks and closes nothing");
            assert_eq!(said(ws).as_deref(), Some(LOCKED_TAB));

            // The answer belongs to the tab that asked: the other tab of the project asks for itself.
            ws.request_close_tab(1, window, cx);
            read(ws);
            assert_eq!(ws.tabs.len(), 4, "a press on another tab is not the answer");
            ws.request_close_tab(1, window, cx);
            assert_eq!(ws.tabs.len(), 3, "the second press, after the pause, closes it");
            assert!(ws.tabs.iter().all(|tab| tab.root.leaves() != vec![2]));

            // It is no refusal: the first tab asks again (its ask was let go when the other closed) and closes at the second press.
            ws.request_close_tab(0, window, cx);
            assert_eq!(ws.tabs.len(), 3);
            read(ws);
            ws.request_close_tab(0, window, cx);
            assert_eq!(ws.tabs.len(), 2);

            // The tab of the other project, in front now, never asked.
            assert_eq!(ws.tabs[0].kept_with.as_deref(), Some(other.as_path()));
            ws.request_close_tab(0, window, cx);
            assert_eq!(ws.tabs.len(), 1, "a tab of a project that is not locked closes on one press");
        })
    });
}

#[gpui_kit::test]
fn a_press_on_a_locked_tab_that_comes_too_soon_or_is_a_double_click_is_not_the_answer(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx, State::default());
    let app = project("app");
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            attach_tab(ws, 1, Some(&app), false, window, cx);
            attach_tab(ws, 2, None, false, window, cx);
            ws.active = 0;
            ws.set_project_locked(app.clone(), true, cx);
            ws.request_close_tab(0, window, cx);
            // At once: the ask was not read yet.
            ws.request_close_tab(0, window, cx);
            assert_eq!(ws.tabs.len(), 2, "a second press inside the pause is not the answer");
            read(ws);
            // The second click of a double click, however late, is not an answer either.
            ws.request_close_tab_with(0, true, window, cx);
            assert_eq!(ws.tabs.len(), 2, "a double click is not the answer");
            read(ws);
            ws.request_close_tab(0, window, cx);
            assert_eq!(ws.tabs.len(), 1);
        })
    });
}

#[gpui_kit::test]
fn the_key_on_the_last_pane_of_a_locked_tab_asks_and_on_one_of_two_panes_does_not(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx, State::default());
    let app = project("app");
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            // The pane that a split makes is numbered by the window's own counter, from the low numbers: the other tab's pane has a number
            // of its own so that the two are never the same pane.
            attach_tab(ws, 1, Some(&app), false, window, cx);
            attach_tab(ws, 50, None, false, window, cx);
            ws.active = 0;
            ws.set_project_locked(app.clone(), true, cx);
            ws.split(Axis::Columns, window, cx);
            let leaves = ws.tabs[0].root.leaves();
            for &id in &leaves {
                ws.session.unregister(id);
            }
            assert_eq!(leaves.len(), 2);
            // One pane of two: the tab stays, so nothing is asked.
            ws.request_close_pane(leaves[1], false, window, cx);
            assert_eq!((ws.tabs.len(), ws.tabs[0].root.leaves()), (2, vec![leaves[0]]), "a pane that is not the last closed on one press");
            // The last pane is the tab: it asks, and the second press closes the tab.
            ws.request_close_pane(leaves[0], false, window, cx);
            assert_eq!(ws.tabs.len(), 2);
            assert_eq!(said(ws).as_deref(), Some(LOCKED_TAB));
            read(ws);
            ws.request_close_pane(leaves[0], false, window, cx);
            assert_eq!(ws.tabs.len(), 1);
        })
    });
}

#[gpui_kit::test]
fn close_other_tabs_and_close_tabs_below_ask_for_the_locked_ones_and_the_second_press_closes_them_all(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx, State::default());
    let (app, other) = (project("app"), project("other"));
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            // Close Other Tabs: two tabs of the locked project and one that is not, around the one that stays.
            attach_tab(ws, 1, Some(&app), false, window, cx);
            attach_tab(ws, 2, Some(&other), false, window, cx);
            attach_tab(ws, 3, Some(&app), false, window, cx);
            let keep = attach_tab(ws, 4, None, false, window, cx);
            ws.active = 3;
            ws.set_project_locked(app.clone(), true, cx);
            ws.close_tabs_but(keep, false, window, cx);
            assert_eq!(ws.tabs.len(), 4, "the first press asks");
            assert_eq!(said(ws).as_deref(), Some("Close 3 tabs, 2 of them locked? Do it again to confirm"));
            read(ws);
            ws.close_tabs_but(keep, false, window, cx);
            assert_eq!(ws.tabs.len(), 1, "the second press closes all three");
            assert_eq!(ws.tabs[0].id, keep);

            // Only tabs of the locked project are to close: the count is of all of them.
            attach_tab(ws, 5, Some(&app), false, window, cx);
            attach_tab(ws, 6, Some(&app), false, window, cx);
            ws.close_tabs_but(keep, false, window, cx);
            assert_eq!(said(ws).as_deref(), Some("Close 2 locked tabs? Do it again to confirm"));
            read(ws);
            ws.close_tabs_but(keep, false, window, cx);
            assert_eq!(ws.tabs.len(), 1);

            // No tab of a locked project among them: one press, as it always was.
            attach_tab(ws, 7, Some(&other), false, window, cx);
            attach_tab(ws, 8, None, false, window, cx);
            ws.close_tabs_but(keep, false, window, cx);
            assert_eq!(ws.tabs.len(), 1, "tabs of no locked project close on one press");

            // A pinned tab of the locked project is left, as every pinned tab is, and asks nothing.
            let pinned = attach_tab(ws, 9, Some(&app), true, window, cx);
            attach_tab(ws, 10, None, false, window, cx);
            ws.close_tabs_but(keep, false, window, cx);
            assert_eq!(ws.tabs.iter().map(|tab| tab.id).collect::<Vec<_>>(), vec![keep, pinned]);

            // Close Tabs Below: only the tabs after the one that is kept are asked about.
            let below_free = attach_tab(ws, 11, None, false, window, cx);
            let _below_locked = attach_tab(ws, 12, Some(&app), false, window, cx);
            ws.close_tabs_but(pinned, true, window, cx);
            assert_eq!(ws.tabs.len(), 4);
            assert_eq!(said(ws).as_deref(), Some("Close 2 tabs, 1 of them locked? Do it again to confirm"));
            read(ws);
            ws.close_tabs_but(pinned, true, window, cx);
            assert_eq!(ws.tabs.iter().map(|tab| tab.id).collect::<Vec<_>>(), vec![keep, pinned]);
            assert!(!ws.tabs.iter().any(|tab| tab.id == below_free));
        })
    });
}

#[gpui_kit::test]
fn closing_the_tabs_of_a_locked_project_says_how_many_and_that_they_are_locked(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx, State::default());
    let (app, other) = (project("app"), project("other"));
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            attach_tab(ws, 1, Some(&app), false, window, cx);
            attach_tab(ws, 2, Some(&app), false, window, cx);
            attach_tab(ws, 3, Some(&other), false, window, cx);
            ws.active = 0;
            // Not locked: the words of before.
            ws.close_project_tabs(window, cx);
            assert_eq!(said(ws).as_deref(), Some("Close the 2 tabs of lock-app? Do it again to confirm"));
            assert_eq!(ws.tabs.len(), 3);

            ws.set_project_locked(app.clone(), true, cx);
            ws.close_project_tabs(window, cx);
            assert_eq!(said(ws).as_deref(), Some("Close the 2 tabs of lock-app? They are locked. Do it again to confirm"));
            assert_eq!(ws.tabs.len(), 3, "the first press asks and closes nothing");
            read(ws);
            ws.close_project_tabs(window, cx);
            assert_eq!(ws.tabs.len(), 1, "the second press closes the group");
            assert_eq!(ws.tabs[0].kept_with.as_deref(), Some(other.as_path()));
        })
    });
}

#[gpui_kit::test]
fn a_pinned_tab_of_a_locked_project_asks_in_the_words_of_the_pin(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx, State::default());
    let app = project("app");
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            attach_tab(ws, 1, Some(&app), true, window, cx);
            attach_tab(ws, 2, Some(&app), false, window, cx);
            attach_tab(ws, 3, None, false, window, cx);
            ws.active = 0;
            ws.set_project_locked(app.clone(), true, cx);
            assert_eq!([ws.held_of(&ws.tabs[0]), ws.held_of(&ws.tabs[1]), ws.held_of(&ws.tabs[2])], [Held::Pinned, Held::Locked, Held::Free]);
            ws.request_close_tab(0, window, cx);
            assert_eq!(said(ws).as_deref(), Some(PINNED_TAB), "the pin is what it asks for, the lock adds nothing");
            read(ws);
            ws.request_close_tab(0, window, cx);
            assert_eq!(ws.tabs.len(), 2);
        })
    });
}

// ---- setting the lock, and what is kept of it ----------------------------------------------------------------------

#[gpui_kit::test]
fn locking_and_unlocking_change_what_a_tab_asks_at_once_and_let_go_of_an_ask_that_was_open(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx, State::default());
    let app = project("app");
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            attach_tab(ws, 1, Some(&app), false, window, cx);
            attach_tab(ws, 2, None, false, window, cx);
            ws.active = 0;
            assert!(!ws.is_locked(&ws.tabs[0]));
            assert!(ws.set_project_locked(app.clone(), true, cx));
            assert!(!ws.set_project_locked(app.clone(), true, cx), "locked again is no change");
            assert!(ws.is_locked(&ws.tabs[0]) && !ws.is_locked(&ws.tabs[1]));
            // An ask that is open is not the answer to what the tab is now: the lock came off, and the tab closes as any tab does.
            ws.request_close_tab(0, window, cx);
            assert_eq!(ws.tabs.len(), 2);
            assert!(ws.set_project_locked(app.clone(), false, cx));
            assert!(!ws.set_project_locked(app.clone(), false, cx), "unlocked again is no change");
            assert!(!ws.is_locked(&ws.tabs[0]));
            ws.request_close_tab(0, window, cx);
            assert_eq!(ws.tabs.len(), 1, "with no lock the tab closes on one press");
        })
    });
}

#[gpui_kit::test]
fn the_locks_are_saved_in_order_and_are_the_projects_not_a_tabs(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx, State::default());
    let (app, other) = (project("app"), project("other"));
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            attach_tab(ws, 1, Some(&app), false, window, cx);
            assert_eq!(ws.state(cx).locked, Vec::<PathBuf>::new(), "nothing locked: nothing saved");
            // The lock of a project with no tab open is kept as well: it is the folder's.
            ws.set_project_locked(other.clone(), true, cx);
            ws.set_project_locked(app.clone(), true, cx);
            assert_eq!(ws.state(cx).locked, vec![app.clone(), other.clone()], "in order, so that the same locks are the same file");
            ws.set_project_locked(app.clone(), false, cx);
            assert_eq!(ws.state(cx).locked, vec![other.clone()]);
            // Closing the last tab of a locked project does not unlock it.
            ws.set_project_locked(app.clone(), true, cx);
            attach_tab(ws, 2, None, false, window, cx);
            ws.request_close_tab(0, window, cx);
            read(ws);
            ws.request_close_tab(0, window, cx);
            assert_eq!(ws.tabs.len(), 1);
            assert_eq!(ws.state(cx).locked, vec![app.clone(), other.clone()]);
        })
    });
}

#[gpui_kit::test]
fn a_lock_that_was_saved_is_there_when_the_window_comes_back_and_one_of_a_gone_folder_is_not(cx: &mut gpui_kit::TestAppContext) {
    let here = std::env::temp_dir().join(format!("cursio-lock-window-{}", std::process::id()));
    let gone = here.join("removed-project");
    std::fs::create_dir_all(&here).unwrap();
    let _ = std::fs::remove_dir_all(&gone);
    let state = State { locked: vec![here.clone(), gone.clone()], ..State::default() };
    let (_guard, handle, workspace) = a_workspace(cx, state);
    let _ = handle.update(cx, |_, _, cx| {
        workspace.update(cx, |ws, cx| {
            assert!(ws.is_project_locked(&here), "the folder is there: its lock is");
            assert!(!ws.is_project_locked(&gone), "a removed or renamed project has no lock");
            assert_eq!(ws.locked_saved(), vec![here.clone()]);

            // A folder that goes while the window is open takes its lock at the next save.
            let renamed = here.join("renamed-project");
            std::fs::create_dir_all(&renamed).unwrap();
            ws.set_project_locked(renamed.clone(), true, cx);
            assert!(ws.is_project_locked(&renamed));
            std::fs::remove_dir_all(&renamed).unwrap();
            ws.drop_gone_locks();
            assert!(!ws.is_project_locked(&renamed));
            assert!(ws.is_project_locked(&here));
        })
    });
    let _ = std::fs::remove_dir_all(&here);
}

#[gpui_kit::test]
fn the_lock_row_of_the_menu_and_the_palette_turn_the_lock_the_other_way(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx, State::default());
    let app = project("app");
    let offered = |ws: &Workspace, cx: &gpui_kit::App, command: Command| {
        ws.palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(command))
    };
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            attach_tab(ws, 1, Some(&app), false, window, cx);
            attach_tab(ws, 2, None, false, window, cx);
            ws.active = 0;
            // The palette offers the one that fits the project of the tab in front.
            assert!(offered(ws, cx, Command::LockProjectTabs) && !offered(ws, cx, Command::UnlockProjectTabs));
            ws.run_command(Command::LockProjectTabs, window, cx);
            assert!(ws.is_project_locked(&app));
            assert_eq!(said(ws).as_deref(), Some("Locked lock-app: its tabs ask before they close"));
            assert!(!offered(ws, cx, Command::LockProjectTabs) && offered(ws, cx, Command::UnlockProjectTabs));
            ws.run_command(Command::UnlockProjectTabs, window, cx);
            assert!(!ws.is_project_locked(&app));
            assert_eq!(said(ws).as_deref(), Some("Unlocked lock-app: its tabs close as any tab does"));

            // The row of the project's menu does the same, and closes the menu.
            ws.open_project_menu(app.clone(), gpui_kit::point(px(40.0), px(30.0)), window, cx);
            assert_eq!(ws.sidebar.menu.as_ref().map(|menu| menu.layer), Some("project-menu"));
            ws.project_menu_do(app.clone(), window, cx);
            assert!(ws.is_project_locked(&app) && ws.sidebar.menu.is_none());
            ws.project_menu_do(app.clone(), window, cx);
            assert!(!ws.is_project_locked(&app));

            // A tab in no project has nothing to lock: it says so, and neither command is offered.
            ws.active = 1;
            assert!(!offered(ws, cx, Command::LockProjectTabs) && !offered(ws, cx, Command::UnlockProjectTabs));
            ws.run_command(Command::LockProjectTabs, window, cx);
            assert_eq!(said(ws).as_deref(), Some("This tab is not in a project: there is nothing to lock"));
            assert!(ws.locked.is_empty());
        })
    });
}
