//! The tool of the head that shuts every folder of the tree (b5191, Cursor's "Collapse all folders"), as the window draws it and as a press on it works.

use super::panel_window_tests::{Project, files_window};
use super::*;
use crate::config::InterfaceStyle;
use crate::workspace::popover_kit::{click, spots};
use gpui_kit::TestAppContext;

/// How many rows the tree has, and how many the list of the window was made of.
fn rows(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (usize, usize) {
    view.read_with(cx, |ws, _| (ws.files.tree.as_ref().map_or(0, |tree| tree.rows().len()), ws.files.list_rows))
}

#[gpui_kit::test]
fn the_tool_of_the_head_shuts_every_open_folder_and_leaves_the_rows_of_the_first_level(cx: &mut TestAppContext) {
    let project = Project::make("collapse-all");
    for (dir, file) in [("src/ui", "view.rs"), ("src/ui", "more.rs"), ("src", "lib.rs"), ("docs", "a.md")] {
        std::fs::create_dir_all(project.0.join(dir)).expect("the folder is made");
        std::fs::write(project.0.join(dir).join(file), "x\n").expect("the file is written");
    }
    let (_guard, handle, view) = files_window(cx, InterfaceStyle::Classic, false, 400.0, &project);
    view.update(cx, |ws, cx| {
        let tree = ws.files.tree.as_mut().expect("the tree is made");
        for dir in ["src", "src/ui", "docs"] {
            tree.toggle(&project.0.join(dir));
        }
        ws.sync_files_list(cx);
    });
    // docs a.md src ui more.rs view.rs lib.rs Cargo.toml README.md
    assert_eq!(rows(cx, &view), (9, 9));
    click(cx, handle, "", "files-collapse");
    assert_eq!(rows(cx, &view), (4, 4), "docs, src, Cargo.toml and README.md: the root stays open and everything in it is shut");
    view.read_with(cx, |ws, _| {
        let tree = ws.files.tree.as_ref().expect("the tree is made");
        assert!(tree.is_open(tree.root()) && !tree.is_open(&project.0.join("src")) && !tree.is_open(&project.0.join("src/ui")));
    });
    // A folder that is opened again is as it was when it was shut.
    view.update(cx, |ws, cx| {
        ws.files.tree.as_mut().expect("the tree is made").toggle(&project.0.join("src"));
        ws.sync_files_list(cx);
    });
    assert_eq!(rows(cx, &view), (6, 6), "src with its folder and its file shows again at once");
    // A press when no folder is open leaves it as it is.
    click(cx, handle, "", "files-collapse");
    click(cx, handle, "", "files-collapse");
    assert_eq!(rows(cx, &view), (4, 4));
}

#[gpui_kit::test]
fn the_tool_stands_between_the_find_sign_and_the_dots_and_is_the_tree_s_own_so_the_changes_page_has_none(cx: &mut TestAppContext) {
    let project = Project::make("collapse-where");
    let (_guard, handle, view) = files_window(cx, InterfaceStyle::Classic, false, 400.0, &project);
    let seen = spots(cx, handle, "files-");
    let (find, collapse, more) = (seen["files-search"], seen["files-collapse"], seen["files-more"]);
    assert!(find[0] + find[2] <= collapse[0] + 0.5 && collapse[0] + collapse[2] <= more[0] + 0.5, "find, then the one that shuts the folders, then the dots: {find:?} {collapse:?} {more:?}");
    view.update(cx, |ws, cx| {
        ws.files.card.view = View::Changes;
        cx.notify();
    });
    let seen = spots(cx, handle, "files-");
    assert!(seen.contains_key("files-search") && seen.contains_key("files-more"), "the other tools stay on the Changes page: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(!seen.contains_key("files-collapse"), "there are no folders to shut on the Changes page");
}
