//! The Services card of a pane's head with the commands that a person keeps in the config (`[[service]]`, build145, t5 and t6, R17), in a window of GPUI's test platform:
//! his stand first and what the folder's own files give after them, a name that is in both lists is his once, a project that has only his own has the card, and a change of
//! the config is in the card at the next draw (the list is kept by the folder and by his entries, so no timer of its own is needed). No row is pressed: what a press types is
//! what it was (`launch_pane_service`) and the command of a row is only listed.

use super::door_tests::{quiet_workspace, tab_of};
use super::panes::resolve_services_for_dir;
use super::popover_kit::{spots, window};
use super::*;
use crate::config::Services;
use crate::project::ServiceSource;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const A: PaneId = 71;

fn services(text: &str) -> Services {
    let read = Config::parse(text).expect("a config").services;
    assert!(read.problems.is_empty(), "{:?}", read.problems);
    read
}

/// A folder whose package.json gives `dev` and `build`, which is what the folder's own files say in these tests.
fn a_folder(tag: &str, manifest: bool) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("cursio-own-svc-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    if manifest {
        std::fs::write(folder.join("package.json"), r#"{"scripts": {"dev": "vite", "build": "vite build"}}"#).expect("a manifest");
    }
    let real = crate::os_fs::canonical(&folder).unwrap_or(folder);
    // The path is written into the text of a TOML file (`project = "…"`), where the `\` of a Windows path would start an escape: there it is told with `/`, which the system takes as well.
    if cfg!(windows) { PathBuf::from(real.to_string_lossy().replace('\\', "/")) } else { real }
}

/// A window of one tab with one pane in `folder`, and the config's services as `text` says them.
fn a_window(cx: &mut TestAppContext, folder: &Path, text: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (folder, own) = (folder.to_path_buf(), services(text));
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[A], "own", window, cx);
        ws.panes[&A].terminal.update(cx, |terminal, _| terminal.cwd = Some(folder.clone()));
        ws.config.services = own;
        ws.focus_current(window, cx);
        ws
    })
}

fn open_services(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_pane_services_popover(A, cx)));
}

/// The names on the rows of the card, from the top: what each row is called by the controls that a frame drew.
fn rows(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    let mut rows: Vec<(f32, String)> = spots(cx, handle, "pane-service-run-").into_iter().map(|(name, [_, y, _, _])| (y, name)).collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, name)| name.trim_start_matches("pane-service-run-71-").to_string()).collect()
}

fn entries(project: &Path, pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(name, command)| format!("[[service]]\nname = \"{name}\"\ncommand = \"{command}\"\nproject = \"{}\"\n", project.display()))
        .collect()
}

#[gpui_kit::test]
fn his_commands_stand_first_and_a_name_in_both_lists_is_his_once(cx: &mut TestAppContext) {
    let folder = a_folder("first", true);
    let text = entries(&folder, &[("deploy", "make deploy ENV=staging"), ("dev", "npm run dev -- --port 4000")]);
    let (_guard, handle, workspace) = a_window(cx, &folder, &text);
    open_services(cx, &workspace);
    assert_eq!(rows(cx, handle), ["deploy", "dev", "build"], "his two, in the order he wrote them, then what the folder gives that he did not name");
    // What the rows say: the command of `dev` is his, and the folder's `dev` is not listed beside it.
    let own = cx.update(|cx| workspace.read(cx).config.services.list.clone());
    let list = resolve_services_for_dir(Some(&folder), None, &own);
    let said: Vec<(&str, &str, ServiceSource)> = list.iter().map(|svc| (svc.name.as_str(), svc.command.as_str(), svc.source)).collect();
    assert_eq!(
        said,
        [
            ("deploy", "make deploy ENV=staging", ServiceSource::Config),
            ("dev", "npm run dev -- --port 4000", ServiceSource::Config),
            ("build", "npm run build", ServiceSource::PackageJson),
        ]
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui_kit::test]
fn a_project_that_has_only_his_own_commands_has_the_card(cx: &mut TestAppContext) {
    let folder = a_folder("only", false);
    let (_guard, handle, workspace) = a_window(cx, &folder, &entries(&folder, &[("deploy", "make deploy")]));
    assert!(cx.update(|cx| workspace.read(cx).pane_has_services(A, false, false, cx)), "his command is a service of the pane's folder");
    open_services(cx, &workspace);
    assert_eq!(rows(cx, handle), ["deploy"]);
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui_kit::test]
fn a_folder_with_no_manifest_and_no_entry_has_no_card_as_before(cx: &mut TestAppContext) {
    // One window for each test: the window of a test holds the lock that every window test of the process takes.
    let folder = a_folder("none", false);
    let (_guard, _handle, workspace) = a_window(cx, &folder, "");
    assert!(!cx.update(|cx| workspace.read(cx).pane_has_services(A, false, false, cx)), "nothing to list");
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui_kit::test]
fn an_entry_of_another_project_is_not_in_this_panes_card(cx: &mut TestAppContext) {
    let folder = a_folder("mine", true);
    let other = a_folder("other", true);
    let text = entries(&other, &[("deploy", "make deploy")]);
    let (_guard, handle, workspace) = a_window(cx, &folder, &text);
    open_services(cx, &workspace);
    let names = rows(cx, handle);
    assert!(!names.contains(&"deploy".to_string()), "{names:?}");
    assert_eq!(names.len(), 2, "what the folder gives is as it was: {names:?}");
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::fs::remove_dir_all(&other);
}

#[gpui_kit::test]
fn a_change_of_the_config_is_in_the_card_at_the_next_draw_and_needs_no_timer(cx: &mut TestAppContext) {
    let folder = a_folder("change", true);
    let (_guard, handle, workspace) = a_window(cx, &folder, "");
    open_services(cx, &workspace);
    assert_eq!(rows(cx, handle), ["dev", "build"], "what the folder gives, as it was");
    // The config is read again with a command of his (what `apply_config` puts into the window), and no time has gone by.
    let again = services(&entries(&folder, &[("deploy", "make deploy")]));
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.config.services = again.clone();
        cx.notify();
    }));
    assert_eq!(rows(cx, handle), ["deploy", "dev", "build"]);
    // And taken away again, it is gone at once.
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.config.services = Services::default();
        cx.notify();
    }));
    assert_eq!(rows(cx, handle), ["dev", "build"]);
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui_kit::test]
fn a_thread_and_a_pane_that_is_gone_have_no_list_of_his_commands(cx: &mut TestAppContext) {
    // The doors that were shut stay shut: a Thread has no prompt to type a command at, and a pane that has ended has no shell.
    let folder = a_folder("remote", true);
    let (_guard, _handle, workspace) = a_window(cx, &folder, &entries(&folder, &[("deploy", "make deploy")]));
    assert!(!cx.update(|cx| workspace.read(cx).pane_has_services(A, true, false, cx)));
    assert!(!cx.update(|cx| workspace.read(cx).pane_has_services(A, false, true, cx)));
    let _ = std::fs::remove_dir_all(&folder);
}
