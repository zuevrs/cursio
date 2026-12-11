//! The keyboard handle of the Changes panel always has an element that holds it (fix140, the window monkey, seed 1010; mended again in r130).
//!
//! `FocusChanges` (⌥⌘C, "Show what changed") puts the keyboard on the handle of the changes list of the right panel. The list is drawn only
//! where git has been read; in a folder that is no repository, where git is not installed, where it failed with nothing read, and while git is
//! still being asked, the panel says one sentence in its place. A handle that no element holds is no keyboard at all: the window had no key
//! context, every shortcut of it was dead, and only a click gave the keys back. The first mend of the monkey's finding kept the keyboard with the
//! pane wherever the list was not drawn at the moment of the key; that broke the key pressed at once on a panel that has not read git yet
//! (`keys_panels_gui.sh` and `files_keys_gui.sh`: the list comes a moment later and the keyboard was not in it). So the key takes the handle
//! always, and the body of the card holds it where the list does not (`files_view`), with Escape as the way back to the pane.

use super::*;
use crate::gitops;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// The window of one pane whose folder is not a repository: git said so, and the panel has a sentence where the list would be.
fn window_of_a_folder_without_git(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let dir = std::env::temp_dir().join(format!("cursio-changes-keyboard-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
        }
        ws.files.following = Some(dir.clone());
        ws.files.tree = Some(files::Tree::new(dir));
        ws.files.card.ship.trouble = Some(gitops::Error::NotARepo);
        ws.files.card.ship.read = None;
        ws.files.card.ship.reading = None;
        ws.focus_current(window, cx);
        ws
    })
}

/// What the window says about its keyboard after the key: whether the handle of the changes list has it, whether the pane has it, and the
/// contexts of the keys (a window with no key context has none of "Workspace").
fn keyboard_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> (bool, bool, String) {
    cx.update_window(handle, |_, window, cx| {
        let ws = view.read(cx);
        (
            ws.card_stop_handle("changes-list", cx).is_focused(window),
            ws.panes.get(&1).unwrap().view.read(cx).focus.is_focused(window),
            window.context_stack().iter().map(|context| format!("{context:?}")).collect::<Vec<_>>().join(" "),
        )
    })
    .unwrap()
}

fn press_and_draw(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &'static str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(key, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn show_what_changed_in_a_folder_with_no_repository_puts_the_keyboard_where_an_element_holds_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of_a_folder_without_git(cx);
    press_and_draw(cx, handle, "cmd-alt-c");
    let panel_shows_changes = view.read_with(cx, |ws, _| ws.files.open && ws.files.card.view == card::View::Changes);
    let (on_the_handle, on_the_pane, contexts) = keyboard_of(cx, handle, &view);
    assert!(panel_shows_changes, "the panel opens on the changes, as the key says");
    assert!(on_the_handle, "the key takes the handle of the list, as it always did, and the body of the card holds it where the sentence is");
    assert!(!on_the_pane, "the keyboard is in the panel and not in the pane");
    assert!(contexts.contains("Workspace"), "and the keys of the window still have a place to go to (a handle that nothing holds has none): {contexts:?}");
}

#[gpui_kit::test]
fn escape_from_the_sentence_of_the_changes_panel_gives_the_keyboard_back_to_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of_a_folder_without_git(cx);
    press_and_draw(cx, handle, "cmd-alt-c");
    press_and_draw(cx, handle, "escape");
    let (on_the_handle, on_the_pane, contexts) = keyboard_of(cx, handle, &view);
    assert!(!on_the_handle, "Escape leaves the panel");
    assert!(on_the_pane, "and the pane has the keyboard again");
    assert!(contexts.contains("Workspace"), "{contexts:?}");
}

/// The key pressed at once, before git has answered (`keys_panels_gui.sh`: the first press of the key on a panel that has not read git yet): the
/// panel says it reads, the handle is taken and held, and the list that comes with the answer finds the keyboard on its handle.
#[gpui_kit::test]
fn show_what_changed_before_git_has_answered_takes_the_handle_and_the_list_that_comes_holds_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of_a_folder_without_git(cx);
    view.update(cx, |ws, _| {
        ws.files.card.ship.trouble = None;
        ws.files.card.ship.read = None;
    });
    press_and_draw(cx, handle, "cmd-alt-c");
    let (on_the_handle, on_the_pane, contexts) = keyboard_of(cx, handle, &view);
    assert!(on_the_handle && !on_the_pane, "the handle has the keyboard while git is still being asked");
    assert!(contexts.contains("Workspace"), "{contexts:?}");
    view.update(cx, |ws, _| {
        let root = ws.files.tree.as_ref().unwrap().root().to_path_buf();
        ws.files.card.ship.read = Some(ship::Read {
            root,
            status: gitops::Status {
                branch: gitops::Branch { name: Some("main".to_string()), oid: None, upstream: None, ahead: 0, behind: 0 },
                files: Vec::new(),
                more: 0,
            },
            branch_changes: None,
            // A read is believed for six seconds of the wall clock and then git is asked again; this folder is no repository, so the answer would put
            // the sentence in place of the list. A test that is held up for longer than that (a loaded machine) would find it so, hence the read is
            // dated ahead and is fresh for as long as the test runs.
            at: std::time::Instant::now() + std::time::Duration::from_secs(3600),
            of: Vec::new(),
            settled: Vec::new(),
        });
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    let (on_the_handle, _, contexts) = keyboard_of(cx, handle, &view);
    assert!(view.read_with(cx, |ws, _| ws.changes_list_is_drawn()), "git answered: the list is drawn");
    assert!(on_the_handle, "the list holds the handle that the key took before it came");
    assert!(contexts.contains("Workspace"), "{contexts:?}");
}

/// What `card_changes` draws, as the body of the card has to know it: the list holds the handle only where git has been read; every sentence (no
/// folder, no repository, no git, git still being asked, a failure with nothing read) leaves it to the body of the card.
#[gpui_kit::test]
fn the_changes_list_holds_the_handle_only_where_git_has_been_read(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = window_of_a_folder_without_git(cx);
    let failed = || Some(gitops::Error::Failed { code: Some(1), output: "boom".into() });
    let mut drawn = |tree: bool, trouble: Option<gitops::Error>, read: bool| {
        view.update(cx, |ws, _| {
            let root = std::env::temp_dir().join(format!("cursio-changes-keyboard-{}", std::process::id()));
            ws.files.tree = tree.then(|| files::Tree::new(root.clone()));
            ws.files.card.ship.trouble = trouble;
            ws.files.card.ship.read = read.then(|| ship::Read {
                root,
                status: gitops::Status {
                    branch: gitops::Branch { name: Some("main".to_string()), oid: None, upstream: None, ahead: 0, behind: 0 },
                    files: Vec::new(),
                    more: 0,
                },
                branch_changes: None,
                // Dated ahead like the read above: no frame is drawn after it today, and one that a later step adds would otherwise ask git on the clock's word.
                at: std::time::Instant::now() + std::time::Duration::from_secs(3600),
                of: Vec::new(),
                settled: Vec::new(),
            });
            ws.changes_list_is_drawn()
        })
    };
    assert!(!drawn(false, None, false), "no folder: one sentence says to open one");
    assert!(!drawn(true, Some(gitops::Error::NotARepo), false), "not a repository: one sentence says so");
    assert!(!drawn(true, Some(gitops::Error::NotARepo), true), "not a repository, whatever was read before: `card_changes` returns the sentence first");
    assert!(!drawn(true, Some(gitops::Error::NoGit), false), "no git on the computer: one sentence says so");
    let damaged = || Some(gitops::Error::Damaged { part: gitops::Damage::Index, said: "an entry of it has no name".to_string() });
    assert!(!drawn(true, damaged(), true), "a damaged index, whatever was read before: `card_changes` returns the sentence first and keeps no list beside it");
    assert!(!drawn(true, failed(), false), "git failed and nothing was read: the sentence with the button to try again");
    assert!(drawn(true, failed(), true), "git failed after an earlier read: the list of that read is still drawn");
    assert!(!drawn(true, None, false), "git is still being asked: the panel says it reads, and the body of the card holds the handle until the list comes");
    assert!(drawn(true, None, true), "git has been read: the list is drawn");
}
