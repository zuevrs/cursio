//! Copy, Paste and Move to Trash through the menu of a row of the Files tree, and Copy remote URL (`b3369`, `b3385`): a press on a line of the menu does what it says, through the
//! window's real input path, on the files of a folder made for the test. What the system's Trash does is a stand-in that moves the file into a folder of the test's own (the real
//! Trash is a person's); the git of a project is made for the test and has no network.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, drawn, window};
use super::*;
use crate::testkit::scratch::Scratch;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::process::Command;
use std::time::Duration;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with one tab (its pane is 1, in `root`) and the tree of `root`. A file that is read opens the panel, and the tree of a panel that is open follows the folder of the pane in front, so
/// the pane is in the folder of the test.
fn open(cx: &mut TestAppContext, root: &Path) -> Opened {
    let root = root.to_path_buf();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "one", window, cx);
        ws.active = 0;
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |terminal, _| terminal.cwd = Some(root.clone()));
        }
        ws.files.tree = Some(crate::files::Tree::new(root));
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

/// Time goes by a little, what was asked for out of the way of the window is done, and a frame is drawn.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

fn with(cx: &mut TestAppContext, opened: &Opened, act: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
    let (_, handle, view) = opened;
    cx.update_window(*handle, |_, window, cx| view.update(cx, |ws, cx| act(ws, window, cx))).expect("the window is open");
    settle(cx, *handle);
}

/// The menu of `path` as a right click on its row opens it: the names of its lines.
fn menu_of(cx: &mut TestAppContext, opened: &Opened, path: &Path, dir: bool) -> Vec<String> {
    let path = path.to_path_buf();
    with(cx, opened, |ws, window, cx| ws.open_files_menu(path, dir, gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0)), window, cx));
    drawn(cx, opened.1, "files-menu-")
}

/// A press on the line of the open menu that goes by `key`, and what that asks for out of the way of the window done.
fn press(cx: &mut TestAppContext, opened: &Opened, key: &str) {
    click(cx, opened.1, "files-menu-", &format!("files-menu-{key}"));
    settle(cx, opened.1);
}

/// What the pane in front says in its corner, and whether it is a trouble.
fn note(cx: &mut TestAppContext, opened: &Opened) -> Option<(String, bool)> {
    cx.update(|cx| opened.2.read(cx).panes[&1].note.as_ref().map(|note| (note.text.clone(), note.bad)))
}

fn has(lines: &[String], key: &str) -> bool {
    lines.contains(&format!("files-menu-{key}"))
}

fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

fn on_the_list(cx: &mut TestAppContext, opened: &Opened, path: &Path) -> bool {
    opened.2.read_with(cx, |ws, _| ws.files.tree.as_ref().and_then(|tree| tree.line_of(path)).is_some())
}

#[gpui_kit::test]
fn copy_keeps_a_file_or_a_folder_and_paste_puts_a_copy_in_the_folder_it_is_pressed_on_or_beside_the_file_and_never_over_what_is_there(cx: &mut TestAppContext) {
    let scratch = Scratch::new("ops-window");
    let root = scratch.create().to_path_buf();
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    let opened = open(cx, &root);

    // Nothing is copied yet: a file has Copy and no Paste, and nothing in the menu removes for good.
    let lines = menu_of(cx, &opened, &root.join("a.txt"), false);
    assert!(has(&lines, "copy-file") && !has(&lines, "paste-file"), "{lines:?}");
    assert!(lines.iter().all(|line| !line.contains("delete") && !line.contains("remove")), "{lines:?}");
    press(cx, &opened, "copy-file");
    assert_eq!(note(cx, &opened), Some(("Copied a.txt. Paste it into a folder.".to_string(), false)));

    // A folder row takes the paste into it; a folder has no page on a remote.
    let lines = menu_of(cx, &opened, &root.join("sub"), true);
    assert!(has(&lines, "paste-file") && has(&lines, "copy-file") && !has(&lines, "copy-remote-url"), "{lines:?}");
    press(cx, &opened, "paste-file");
    assert_eq!(std::fs::read_to_string(root.join("sub/a.txt")).unwrap(), "one\n");
    assert_eq!(note(cx, &opened), Some(("Pasted a.txt.".to_string(), false)));
    assert!(on_the_list(cx, &opened, &root.join("sub/a.txt")), "the folder is open and the copy is on the list");
    // The same again is a second file, and the first is as it was.
    std::fs::write(root.join("sub/a.txt"), "changed").unwrap();
    menu_of(cx, &opened, &root.join("sub"), true);
    press(cx, &opened, "paste-file");
    assert_eq!(std::fs::read_to_string(root.join("sub/a copy.txt")).unwrap(), "one\n");
    assert_eq!(std::fs::read_to_string(root.join("sub/a.txt")).unwrap(), "changed");
    assert!(on_the_list(cx, &opened, &root.join("sub/a copy.txt")));

    // A file row takes the paste beside the file.
    menu_of(cx, &opened, &root.join("sub/a.txt"), false);
    press(cx, &opened, "paste-file");
    assert_eq!(std::fs::read_to_string(root.join("sub/a copy 2.txt")).unwrap(), "one\n");

    // A folder is copied whole, and pasted next to itself it is a second folder.
    menu_of(cx, &opened, &root.join("sub"), true);
    press(cx, &opened, "copy-file");
    menu_of(cx, &opened, &root.join("sub"), true);
    press(cx, &opened, "paste-file");
    assert_eq!(note(cx, &opened), Some(("A folder is not copied into itself.".to_string(), true)), "into itself it is refused, and nothing is made");
    assert_eq!(std::fs::read_dir(root.join("sub")).unwrap().count(), 3);
    menu_of(cx, &opened, &root.join("a.txt"), false);
    press(cx, &opened, "paste-file");
    assert_eq!(std::fs::read_to_string(root.join("sub copy/a.txt")).unwrap(), "changed");
    assert_eq!(std::fs::read_dir(root.join("sub copy")).unwrap().count(), 3);
}

#[gpui_kit::test]
fn a_paste_into_a_folder_that_is_gone_or_of_what_is_gone_says_so_in_a_line_and_makes_nothing(cx: &mut TestAppContext) {
    let scratch = Scratch::new("ops-window-gone");
    let root = scratch.create().to_path_buf();
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    let opened = open(cx, &root);
    menu_of(cx, &opened, &root.join("a.txt"), false);
    press(cx, &opened, "copy-file");

    // The folder went after the list was drawn: the row is still there, and the paste is not made beside it instead.
    menu_of(cx, &opened, &root.join("sub"), true);
    std::fs::remove_dir(root.join("sub")).unwrap();
    press(cx, &opened, "paste-file");
    assert_eq!(note(cx, &opened), Some(("The folder to paste into is not there any more.".to_string(), true)));
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1, "only a.txt is in the folder");

    // What was copied went: that is said, and the folder is as it was.
    std::fs::create_dir_all(root.join("other")).unwrap();
    std::fs::remove_file(root.join("a.txt")).unwrap();
    menu_of(cx, &opened, &root.join("other"), true);
    press(cx, &opened, "paste-file");
    assert_eq!(note(cx, &opened), Some(("What was copied is not there any more.".to_string(), true)));
    assert_eq!(std::fs::read_dir(root.join("other")).unwrap().count(), 0);
}

/// Where the stand-in for the system's Trash puts what it is given: a folder of the test that runs. One test uses it.
#[cfg(target_os = "macos")]
static BIN: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

#[cfg(target_os = "macos")]
fn into_the_test_bin(path: &Path) -> Result<(), String> {
    let bin = BIN.lock().unwrap().clone().ok_or_else(|| "there is no bin".to_string())?;
    std::fs::rename(path, bin.join(path.file_name().ok_or("no name")?)).map_err(|error| error.to_string())
}

#[cfg(target_os = "macos")]
fn refusing(_: &Path) -> Result<(), String> {
    Err("permission was denied".to_string())
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn move_to_trash_hands_a_file_or_a_folder_to_the_trash_and_puts_away_what_was_shown_of_it_and_says_when_it_could_not(cx: &mut TestAppContext) {
    let scratch = Scratch::new("ops-window-trash");
    let root = scratch.create().to_path_buf();
    let bin = root.join("the-bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(root.join("dir/inner")).unwrap();
    std::fs::write(root.join("dir/inner/f.txt"), "f\n").unwrap();
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    std::fs::write(root.join("b.txt"), "two\n").unwrap();
    *BIN.lock().unwrap() = Some(bin.clone());
    let opened = open(cx, &root);
    let (a, b) = (root.join("a.txt"), root.join("b.txt"));
    with(cx, &opened, |ws, window, cx| {
        ws.files.trash_with = Some(into_the_test_bin);
        ws.preview_open(&a, window, cx);
        ws.files.card.chosen = vec![a.clone(), b.clone()];
        ws.files.copied = Some(a.clone());
    });
    assert!(opened.2.read_with(cx, |ws, _| ws.previewing()));

    let lines = menu_of(cx, &opened, &a, false);
    assert!(has(&lines, "trash"), "{lines:?}");
    press(cx, &opened, "trash");
    assert!(!a.exists() && bin.join("a.txt").exists(), "the file went to the Trash and is not removed");
    assert_eq!(std::fs::read_to_string(bin.join("a.txt")).unwrap(), "one\n");
    assert_eq!(note(cx, &opened), Some(("Moved a.txt to the Trash.".to_string(), false)));
    assert!(!opened.2.read_with(cx, |ws, _| ws.previewing()), "the file that was read is put away");
    opened.2.read_with(cx, |ws, _| {
        assert_eq!(ws.files.card.chosen, vec![b.clone()], "what was picked of it is not picked any more, and the rest is");
        assert_eq!(ws.files.copied, None, "what was copied is not there to paste");
    });

    // A folder goes whole, and the file of it that is read is put away with it.
    let inner = root.join("dir/inner/f.txt");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&inner, window, cx));
    assert!(opened.2.read_with(cx, |ws, _| ws.previewing()));
    menu_of(cx, &opened, &root.join("dir"), true);
    press(cx, &opened, "trash");
    assert!(!root.join("dir").exists() && bin.join("dir/inner/f.txt").exists());
    assert!(!opened.2.read_with(cx, |ws, _| ws.previewing()));

    // The system says no: the file stays, and the sentence has the cause.
    with(cx, &opened, |ws, _, _| ws.files.trash_with = Some(refusing));
    menu_of(cx, &opened, &b, false);
    press(cx, &opened, "trash");
    assert!(b.exists());
    assert_eq!(note(cx, &opened), Some(("b.txt was not moved to the Trash: permission was denied.".to_string(), true)));

    // What is not there any more is said, not asked of the system.
    with(cx, &opened, |ws, _, _| ws.files.trash_with = Some(into_the_test_bin));
    menu_of(cx, &opened, &b, false);
    std::fs::remove_file(&b).unwrap();
    press(cx, &opened, "trash");
    assert_eq!(note(cx, &opened), Some(("b.txt is not there any more.".to_string(), true)));

    // The folder the list hangs from is not moved from under it.
    with(cx, &opened, |ws, window, cx| ws.files_trash(root.clone(), window, cx));
    assert_eq!(note(cx, &opened), Some(("The project folder is not moved to the Trash from its own list.".to_string(), true)));
    assert!(root.exists());
    *BIN.lock().unwrap() = None;
}

/// What a person's own git says, with an identity and with nothing of their settings.
fn git(dir: &Path, args: &[&str]) {
    let mut command = Command::new(crate::disk::git().expect("git is here"));
    command
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"])
        .args(["-c", "core.hooksPath=/dev/null", "-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    let output = crate::testkit::git::hermetic(&mut command).output().unwrap();
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
}

#[gpui_kit::test]
fn copy_remote_url_puts_the_address_of_the_file_on_its_site_on_the_clipboard_and_says_why_when_there_is_none(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let scratch = Scratch::new("ops-window-url");
    let root = scratch.create().to_path_buf();
    git(&root, &["init", "-q"]);
    git(&root, &["symbolic-ref", "HEAD", "refs/heads/main"]);
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    std::fs::write(root.join("src/b rs.txt"), "two\n").unwrap();
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "first"]);
    std::fs::write(root.join("new.txt"), "not kept\n").unwrap();
    let opened = open(cx, &root);

    // A project with no remote has no address to give; the clipboard is left as it was.
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("kept".to_string())));
    let lines = menu_of(cx, &opened, &root.join("a.txt"), false);
    assert!(has(&lines, "copy-remote-url"), "{lines:?}");
    press(cx, &opened, "copy-remote-url");
    assert_eq!(note(cx, &opened), Some(("This project has no remote yet.".to_string(), true)));
    assert_eq!(clipboard(cx).as_deref(), Some("kept"));

    // The address is the site's, with the branch and the path, and nothing of the user or the password that the remote was written with.
    git(&root, &["remote", "add", "origin", "https://person:secret-word@github.com/acme/widgets.git"]);
    menu_of(cx, &opened, &root.join("a.txt"), false);
    press(cx, &opened, "copy-remote-url");
    assert_eq!(clipboard(cx).as_deref(), Some("https://github.com/acme/widgets/blob/main/a.txt"));
    assert_eq!(note(cx, &opened), Some(("Copied the remote URL of a.txt.".to_string(), false)));
    menu_of(cx, &opened, &root.join("src/b rs.txt"), false);
    press(cx, &opened, "copy-remote-url");
    assert_eq!(clipboard(cx).as_deref(), Some("https://github.com/acme/widgets/blob/main/src/b%20rs.txt"), "a space in a name is written as the web writes it");

    // A file that git does not keep yet has no page on the remote.
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("kept".to_string())));
    menu_of(cx, &opened, &root.join("new.txt"), false);
    press(cx, &opened, "copy-remote-url");
    assert_eq!(note(cx, &opened), Some(("new.txt is not in git yet, so it has no page on the remote.".to_string(), true)));
    assert_eq!(clipboard(cx).as_deref(), Some("kept"));

    // A remote that is not one of the sites whose addresses are known is said, and nothing is guessed.
    git(&root, &["remote", "set-url", "origin", "https://git.example.invalid/acme/widgets.git"]);
    menu_of(cx, &opened, &root.join("a.txt"), false);
    press(cx, &opened, "copy-remote-url");
    assert_eq!(note(cx, &opened).map(|(_, bad)| bad), Some(true));
    assert_eq!(clipboard(cx).as_deref(), Some("kept"));
}
