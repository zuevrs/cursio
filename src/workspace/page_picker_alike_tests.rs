//! The list of folders of the chip of the start folder, where two folders are called alike (`cursio` in `~/Projects/cursio-dev` and `cursio` in `~/Projects`): the lines say what tells them apart and
//! the folders that are alone by their names say where they are, as they always did.

use super::*;

/// `(name, what is said beside it)` of each folder of the list.
fn said(lines: &[FolderLine]) -> Vec<(&str, &str)> {
    lines.iter().filter_map(|line| if let FolderLine::Folder { name, parent, .. } = line { Some((name.as_str(), parent.as_str())) } else { None }).collect()
}

fn dirs(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

#[test]
fn two_folders_of_one_name_say_the_folders_that_tell_them_apart_and_a_folder_alone_says_where_it_is() {
    let home = Path::new("/Users/me");
    let recent = dirs(&["/Users/me/Projects/cursio-dev/cursio", "/Users/me/Projects/cursio", "/Users/me/Projects/docs"]);
    let lines = folder_lines(&recent, None, Some(home), true);
    assert_eq!(said(&lines), [("cursio", "cursio-dev"), ("cursio", "Projects"), ("docs", "~/Projects")]);
}

#[test]
fn the_chips_own_folder_is_told_from_a_folder_of_its_name_in_the_list_too() {
    let home = Path::new("/Users/me");
    let current = Path::new("/Users/me/work/api");
    let lines = folder_lines(&dirs(&["/Users/me/api", "/srv/web"]), Some(current), Some(home), false);
    assert_eq!(said(&lines), [("api", "work"), ("api", "~"), ("web", "/srv")]);
}

#[test]
fn a_folder_that_is_listed_once_is_not_told_from_itself() {
    let home = Path::new("/Users/me");
    let recent = dirs(&["/Users/me/work/api", "/Users/me/work/api/", "/Users/me/work/web"]);
    let lines = folder_lines(&recent, Some(Path::new("/Users/me/work/api")), Some(home), false);
    assert_eq!(said(&lines), [("api", "~/work"), ("web", "~/work")]);
}

#[test]
fn a_computers_folders_that_are_called_alike_are_told_apart_by_the_folders_of_that_computer() {
    let home = Path::new("/home/dev");
    let recent = dirs(&["/home/dev/a/api", "/srv/api"]);
    let lines = folder_lines(&recent, None, Some(home), false);
    // What tells them apart is joined with the separator of the system (`projects::apart::said`): a slash on a Mac, and on a PC a backslash, where a folder that is rooted and has no drive reads `\srv`.
    let srv = format!("{}srv", std::path::MAIN_SEPARATOR_STR);
    assert_eq!(said(&lines), [("api", "a"), ("api", srv.as_str())]);
}
