//! What the window asks of a person's folder to show the files of a pane: where the project's files are rooted is asked of the disk on a thread of its own and waited for a blink (`files_rooted`), so a pane in a
//! folder on a mount that does not answer holds no window: the files stay as they were, the folder is said once and quietly to be not answering, and the next look asks it again. The stand-in for the mount is a
//! question that is out for the folder and does not come back; the folder is a real one that the test could read at once, so a window that read it all the same (as it did) is the one that fails.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

/// What the window said to nobody in particular (`Tell`) while a test ran.
type Told = Rc<RefCell<Vec<String>>>;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Told);

/// A window with the Files panel open on the folder of its one pane, `dir`; the panel has not looked at the folder yet unless a frame of the window has.
fn with_the_panel_open(cx: &mut TestAppContext, dir: &Path) -> Scene {
    let folder = dir.to_path_buf();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |t, _| t.cwd = Some(folder.clone()));
        }
        ws.files.open = true;
        ws.files.card.view = card::View::Files;
        ws
    });
    let told: Told = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                log.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    (guard, handle, view, told)
}

/// One look of the panel at the folder of the pane, as every frame makes it.
fn look(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |ws, cx| ws.follow_files_tree(cx))).expect("the window is open");
    cx.executor().run_until_parked();
}

#[gpui_kit::test]
fn a_pane_in_a_folder_that_does_not_answer_makes_no_tree_and_the_folder_is_said_once_to_be_not_answering(cx: &mut TestAppContext) {
    let dir = crate::testkit::atomic_file::kit::folder("ws-files-stuck");
    std::fs::write(dir.join("a.rs"), "x").unwrap();
    let (release, held) = mpsc::channel::<()>();
    assert_eq!(crate::stuck_disk::within(&dir, crate::testkit::slack_for(Duration::from_millis(20)), move || held.recv().is_ok()), None, "a question stands out for the folder");
    // A question is said to be out for so long that the folder does not answer at once, with no wait for the clock.
    crate::stuck_disk::SAID_AFTER_HERE.with(|after| after.set(Duration::ZERO));
    let (_guard, handle, view, told) = with_the_panel_open(cx, &dir);
    look(cx, handle, &view);
    let said = told.borrow().len();
    look(cx, handle, &view);
    look(cx, handle, &view);
    view.read_with(cx, |ws, _| {
        assert!(ws.files.tree.is_none(), "no tree was made: the folder was not read by the thread that draws the window");
        assert_eq!(ws.files.following, None, "and the folder is not taken as the one that is followed, so that the next look asks it again");
        assert!(ws.files.silent.contains(&dir), "the folder is said to be not answering");
    });
    // A frame of the window that came before the first look may have said it first: what is pinned is that it is said once, and in these words.
    assert_eq!(told.borrow().len(), said, "and not said again by the looks that came after: {:?}", told.borrow());
    assert!(said <= 1, "{:?}", told.borrow());
    assert!(told.borrow().iter().all(|words| words.ends_with("is not answering.")), "{:?}", told.borrow());
    // It comes back: the next look makes the tree, and nothing more is said.
    release.send(()).unwrap();
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while crate::stuck_disk::within(&dir, crate::testkit::slack_for(Duration::from_millis(200)), || ()).is_none() && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    look(cx, handle, &view);
    view.read_with(cx, |ws, _| {
        assert_eq!(ws.files.following.as_deref(), Some(dir.as_path()), "the folder is followed once it has answered");
        assert!(ws.files.tree.is_some(), "and its tree is made");
    });
    view.read_with(cx, |ws, _| assert!(!ws.files.silent.contains(&dir), "a folder that has answered is said again when it stops answering"));
    assert_eq!(told.borrow().len(), said, "and nothing more is said: {:?}", told.borrow());
    crate::stuck_disk::SAID_AFTER_HERE.with(|after| after.set(Duration::from_secs(3)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_pane_that_goes_to_a_folder_that_does_not_answer_gets_a_panel_that_waits_for_it_and_not_the_files_of_the_folder_before(cx: &mut TestAppContext) {
    let before = crate::testkit::atomic_file::kit::folder("ws-files-before");
    std::fs::write(before.join("a.rs"), "x").unwrap();
    let stuck = crate::testkit::atomic_file::kit::folder("ws-files-stuck-next");
    crate::stuck_disk::SAID_AFTER_HERE.with(|after| after.set(Duration::ZERO));
    let (_guard, handle, view, _told) = with_the_panel_open(cx, &before);
    look(cx, handle, &view);
    view.read_with(cx, |ws, _| {
        assert!(ws.files.tree.is_some(), "the folder that answers has its tree");
        assert_eq!(ws.files.unanswered, None, "and the panel waits for nothing");
    });
    // How much of the panel is in the window depends on the size of the window: what is asked of the drawing is asked only where the panel was drawn with its files before.
    let draw = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(1400.0), px(900.0)));
            window.bounds_changed(cx);
            for _ in 0..4 {
                window.render_frame(cx);
            }
            crate::probe::forget();
            window.render_frame(cx);
        })
        .expect("the window is open");
    };
    draw(cx);
    let room = crate::probe::drawn_of("files-root").is_some();
    // The pane in front goes to a folder on a mount that does not answer.
    let release = crate::testkit::stuck_disk::hold_out(&stuck);
    view.update(cx, |ws, cx| {
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |terminal, _| terminal.cwd = Some(stuck.clone()));
        }
    });
    look(cx, handle, &view);
    view.read_with(cx, |ws, _| {
        assert_eq!(ws.files.unanswered.as_deref(), Some(stuck.as_path()), "the panel waits for the folder of the pane in front");
        assert_eq!(ws.files_waiting_for().as_deref(), Some(stuck.as_path()));
    });
    // What it draws is its own words for that folder, and not the files of the folder that was before.
    draw(cx);
    if room {
        assert!(crate::probe::drawn_of("state-files-unanswered").is_some(), "the panel says that it waits for the folder");
        assert!(crate::probe::drawn_of("files-root").is_none(), "and shows no file of the folder before");
    }
    // The folder answers: the panel follows it, and waits for nothing.
    release.send(()).unwrap();
    crate::testkit::stuck_disk::until_back(&stuck);
    look(cx, handle, &view);
    view.read_with(cx, |ws, _| {
        assert_eq!(ws.files.unanswered, None, "the folder answered: nothing is waited for");
        assert_eq!(ws.files.following.as_deref(), Some(stuck.as_path()), "and its files are the panel's");
    });
    crate::stuck_disk::SAID_AFTER_HERE.with(|after| after.set(Duration::from_secs(3)));
    let _ = std::fs::remove_dir_all(&before);
    let _ = std::fs::remove_dir_all(&stuck);
}

#[gpui_kit::test]
fn which_of_the_usual_folders_for_code_are_there_is_asked_by_the_thread_that_scans_and_not_by_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.config.project_roots = Vec::new();
        ws
    });
    // A scan that the first frames began is let to end.
    cx.executor().run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |ws, cx| {
            ws.scan_projects(cx);
            // The home of a window test is an empty one: no usual folder is in it, and that is for the scan to find out, not for the thread that asked it to.
            assert!(ws.projects.scanning.is_some(), "the scan was made, and nothing was decided before it ran");
        })
    })
    .expect("the window is open");
    cx.executor().run_until_parked();
    view.read_with(cx, |ws, _| {
        assert!(ws.projects.scanning.is_none(), "the scan ended");
        assert!(ws.projects.scanned.is_empty(), "and found no project in a home that has none");
    });
}
