//! The Files panel of a window and the key `show_ignored_files` (pack_wv_set_links, item 8): the tree that the window makes for the folder of a pane lists what git leaves out only when the config
//! says so, and a window that is given the key while its panel is open (`apply_config`) has the same tree list the other way once the open folders are read again. What the tree and a listing do
//! with the choice is in `files::ignored_tests` and `disk_ignored_tests`; the switch that sets it is in `settings_ui`.

use super::*;
use crate::config::Config;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;
use std::fs;

/// A folder with a `.gitignore` that leaves out a folder `target` and the files `*.log`, and the files and the folder that stay.
fn a_project_folder(name: &str) -> PathBuf {
    let dir = crate::testkit::atomic_file::kit::folder(name);
    fs::write(dir.join(".gitignore"), "target/\n*.log\n").unwrap();
    for folder in ["src", "target"] {
        fs::create_dir_all(dir.join(folder)).unwrap();
    }
    for file in ["a.rs", "build.log"] {
        fs::write(dir.join(file), "x").unwrap();
    }
    dir
}

/// The names that the tree of the panel lists in the folder it is made for, in order.
fn listed(ws: &Workspace) -> Vec<String> {
    ws.files
        .tree
        .as_ref()
        .map(|tree| {
            tree.rows()
                .into_iter()
                .filter_map(|row| match row {
                    files::Row::Item { entry, .. } => Some(entry.name),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A window with the Files panel open on the folder of its one pane, and the config that says `show` for the key. The tree is made by the window, as every frame makes it.
fn with_the_panel_open(cx: &mut TestAppContext, dir: &Path, show: bool) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>) {
    let folder = dir.to_path_buf();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |t, _| t.cwd = Some(folder.clone()));
        }
        ws.config.show_ignored_files = show;
        ws.files.open = true;
        ws.files.card.view = card::View::Files;
        ws
    });
    cx.update_window(handle, |_, _, cx| view.update(cx, |ws, cx| ws.follow_files_tree(cx))).expect("the window is open");
    cx.executor().run_until_parked();
    (guard, handle, view)
}

#[gpui_kit::test]
fn the_tree_of_a_window_lists_what_git_leaves_out_only_when_the_config_says_so(cx: &mut TestAppContext) {
    let dir = a_project_folder("ws-ignored-made");
    {
        let (_guard, _handle, view) = with_the_panel_open(cx, &dir, false);
        let names = view.read_with(cx, |ws, _| listed(ws));
        assert!(names.contains(&"a.rs".to_string()), "the files that stay are listed: {names:?}");
        assert!(!names.contains(&"target".to_string()) && !names.contains(&"build.log".to_string()), "what git leaves out is not: {names:?}");
    }
    {
        let (_guard, _handle, view) = with_the_panel_open(cx, &dir, true);
        let names = view.read_with(cx, |ws, _| listed(ws));
        assert!(names.contains(&"a.rs".to_string()), "{names:?}");
        assert!(names.contains(&"target".to_string()) && names.contains(&"build.log".to_string()), "what git leaves out is listed when the key is on: {names:?}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_window_that_is_given_the_key_while_its_panel_is_open_lists_the_other_way_and_back(cx: &mut TestAppContext) {
    let dir = a_project_folder("ws-ignored-applied");
    let (_guard, handle, view) = with_the_panel_open(cx, &dir, false);
    let apply = |cx: &mut TestAppContext, show: bool| {
        let config = Config { show_ignored_files: show, ..Config::default() };
        cx.update_window(handle, |_, _, cx| view.update(cx, |ws, cx| ws.apply_config(&config, cx))).expect("the window is open");
        cx.executor().run_until_parked();
        view.read_with(cx, |ws, _| listed(ws))
    };
    let on = apply(cx, true);
    assert!(on.contains(&"target".to_string()) && on.contains(&"build.log".to_string()), "the key turned on lists what git leaves out: {on:?}");
    let off = apply(cx, false);
    assert!(!off.contains(&"target".to_string()) && !off.contains(&"build.log".to_string()), "and turned off stops: {off:?}");
    assert!(off.contains(&"a.rs".to_string()), "{off:?}");
    let _ = fs::remove_dir_all(&dir);
}
