//! The rows under an open line of the list of projects that say where the project is set up (`project_setup_lines`): its folder, the config file that its table (`[projects."/folder"]`) is written in and
//! read from, and where its Worktrees are made. They are said from what the window knows and nothing is read from the disk, so a folder that is gone is told as well as one that is there.
//! Nothing here pins a size, a colour or a word: the rows are read for the places they name.

use super::*;
use crate::testkit::atomic_file::kit;
use std::path::Path;

fn lines_of(cx: &mut TestAppContext, view: &Entity<SettingsView>, root: &Path) -> Vec<String> {
    cx.update(|cx| view.read(cx).project_setup_lines(root))
}

#[gpui_kit::test]
fn a_project_says_where_it_is_set_up_by_its_folder_then_the_config_file_its_table_is_kept_in_and_then_where_its_worktrees_are_made(cx: &mut TestAppContext) {
    let alpha = kit::folder("setup-rows-alpha");
    let (_guard, _handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let lines = lines_of(cx, &view, &alpha);
    let (folder, holder) = cx.update(|cx| view.read(cx).project_places(&alpha));
    let file = crate::projects::shown(&crate::config::config_path(), crate::settings_ui::roots::home().as_deref());
    assert!(lines[0].contains(&folder), "the folder comes first: {lines:?}");
    assert!(lines[1].contains(&file), "the config file that the project's table is kept in comes second: {lines:?}");
    assert_eq!(lines.len(), 2 + usize::from(holder.is_some()), "and the Worktrees' folder only where it is known: {lines:?}");
    if let Some(holder) = holder {
        assert!(lines[2].contains(&holder), "{lines:?}");
    }
}

#[gpui_kit::test]
fn the_config_file_is_the_one_file_of_the_window_for_every_project_and_a_folder_that_is_gone_is_told_as_well_as_one_that_is_there(cx: &mut TestAppContext) {
    let (alpha, beta) = (kit::folder("setup-rows-one"), kit::folder("setup-rows-two"));
    let gone = alpha.join("not").join("there");
    let (_guard, _handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let (one, two, none) = (lines_of(cx, &view, &alpha), lines_of(cx, &view, &beta), lines_of(cx, &view, &gone));
    assert_eq!(one[1], two[1], "the table of every project is in the same file");
    assert_eq!(one[1], none[1], "also for a folder that is not on the disk any more");
    let said = crate::projects::shown(&gone, crate::settings_ui::roots::home().as_deref());
    assert!(none[0].contains(&said), "a folder that is gone is named all the same: {none:?}");
    assert_ne!(one[0], two[0], "and each project names its own folder");
}
