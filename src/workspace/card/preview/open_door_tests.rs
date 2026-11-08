//! The head's Open of the viewer never starts a file that runs (`fix120`, b361). The Files menu's Open held such a file back as text and the
//! viewer's went to the Mac's own `open` with the file, so a script of a clone ran from the one door and not from the other. Both now go
//! through `files::open_arguments`; the menu's own test and picture are `workspace::menus`'s and stand as they were.
//!
//! The head is pressed as `Editing::Default` through `preview_edit_as`, because which editors the computer that runs the tests has decides
//! which way `preview_edit` takes. An offscreen build opens nothing and records the arguments (`files::opened`).

use super::table_tests::{Folder, Opened, ask, open};
use super::*;
use gpui_kit::TestAppContext;

/// The head's Open pressed with the editing the test names.
fn press(cx: &mut TestAppContext, opened: &Opened, editing: Editing) {
    let (_, handle, view) = opened;
    cx.update_window(*handle, |_, window, cx| view.update(cx, |ws, cx| ws.preview_edit_as(false, editing, window, cx))).unwrap();
    cx.run_until_parked();
}

/// What `open` was asked for this path, in the order it was asked.
fn asked_for(path: &Path) -> Vec<String> {
    let tail = path.display().to_string();
    crate::files::opened().into_iter().filter(|line| line.ends_with(&tail)).collect()
}

#[gpui_kit::test]
fn the_open_button_of_the_viewer_holds_back_a_file_that_runs_and_leaves_the_rest_to_the_mac(cx: &mut TestAppContext) {
    let folder = Folder::new("open-door-runs");
    let opened = open(cx, (1000.0, 700.0), &folder.0);
    for name in ["run.command", "RUN.TOOL", "a.terminal", "a.workflow", "a.scpt", "a.pkg", "a.Dmg", "b c.jar", "Some.app"] {
        let path = folder.write(name, "echo hi\n");
        ask(cx, &opened, path.clone());
        press(cx, &opened, Editing::Default);
        assert_eq!(asked_for(&path), vec![format!("-t {}", path.display())], "{name}: the Mac's own way would run it, so it is opened as text");
    }
    for name in ["notes.md", "a.commands", "command", "a.jarx"] {
        let path = folder.write(name, "text\n");
        ask(cx, &opened, path.clone());
        press(cx, &opened, Editing::Default);
        assert_eq!(asked_for(&path), vec![path.display().to_string()], "{name}: the Mac shows it, so the Mac is left to choose");
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_link_with_a_quiet_name_to_a_script_is_not_started_by_the_open_button_either(cx: &mut TestAppContext) {
    let folder = Folder::new("open-door-links");
    let script = folder.write("setup.command", "echo hi\n");
    let link = folder.0.join("readme.txt");
    std::os::unix::fs::symlink(&script, &link).unwrap();
    let opened = open(cx, (1000.0, 700.0), &folder.0);
    ask(cx, &opened, link.clone());
    press(cx, &opened, Editing::Default);
    assert_eq!(asked_for(&link), vec![format!("-t {}", link.display())], "the link's name says text and what it leads to runs");
}

#[gpui_kit::test]
fn an_app_that_the_person_named_is_asked_as_they_named_it(cx: &mut TestAppContext) {
    let folder = Folder::new("open-door-named");
    let script = folder.write("go.command", "echo hi\n");
    let opened = open(cx, (1000.0, 700.0), &folder.0);
    ask(cx, &opened, script.clone());
    press(cx, &opened, Editing::App("Zed".to_string()));
    assert_eq!(
        asked_for(&script),
        vec![format!("-a Zed {}", script.display())],
        "an app that is named in the config is a choice of the person's, and the file is its document (the census says so)"
    );
}
