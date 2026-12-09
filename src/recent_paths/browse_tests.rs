//! What a path typed in the list's field looks at: when it is a path, which folder it names, which names of it are listed and in what order, and the three ways that a look finds nothing.
use super::browse::*;
use std::io;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::sync::atomic::{AtomicU32, Ordering};

fn child(name: &str, is_dir: bool) -> Child {
    Child { name: name.to_string(), is_dir }
}

/// What the folder `/home/me/work` holds, as a disk would give it: no order, a hidden folder, a name with a line break in it.
fn work() -> Vec<Child> {
    vec![
        child("README.md", false),
        child("target", true),
        child(".git", true),
        child("Cargo.toml", false),
        child("src", true),
        child("bad\nname", false),
    ]
}

fn names(look: &Look) -> Vec<String> {
    look.rows.as_ref().expect("rows").iter().map(|each| each.name.clone()).collect()
}

fn looked(typed: &str) -> Option<Look> {
    look_with(false, typed, Some(Path::new("/home/me")), &|folder| {
        if folder == Path::new("/home/me/work/") { Ok(work()) } else { Err(io::ErrorKind::NotFound.into()) }
    })
}

#[test]
fn only_text_that_begins_as_a_path_is_looked_at() {
    // `look_with` is told which system's way to read, so that the test says the same on either.
    let reads_as_path = |windows: bool, typed: &str| look_with(windows, typed, Some(Path::new("/h")), &|_| Ok(Vec::new())).is_some();
    for typed in ["", "work", "src/main.rs", "~name", "~name/x", "./x", "../x", "C:", "C:x", "C:\\"] {
        assert!(!reads_as_path(false, typed), "{typed:?} is no path on a Mac");
    }
    for typed in ["/", "/usr", "/usr/lo", "~", "~/", "~/work"] {
        assert!(reads_as_path(false, typed), "{typed:?} is a path on a Mac");
    }
    for typed in ["C:\\", "c:/work", "C:\\Users\\me", "~\\work", "~", "/"] {
        assert!(reads_as_path(true, typed), "{typed:?} is a path on a PC");
    }
    for typed in ["C:", "C", "C:work", "work\\x", "\\\\server\\share"] {
        assert!(!reads_as_path(true, typed), "{typed:?} is no path on a PC");
    }
}

#[test]
fn a_folder_is_looked_at_with_its_folders_first_each_kind_by_name_and_no_hidden_name_or_one_with_a_line_break() {
    let look = looked("~/work/").expect("a look");
    assert_eq!((look.keep.as_str(), look.leaf.as_str()), ("~/work/", ""));
    assert_eq!(look.folder, PathBuf::from("/home/me/work/"), "~ is the home folder");
    assert!(look.names_the_folder(), "text that ends with a separator names the folder itself");
    assert_eq!(names(&look), ["src", "target", "Cargo.toml", "README.md"]);
}

#[test]
fn a_name_typed_after_the_last_separator_narrows_what_is_listed_without_regard_to_case() {
    assert_eq!(names(&looked("~/work/s").expect("a look")), ["src"]);
    assert_eq!(names(&looked("~/work/READ").expect("a look")), ["README.md"]);
    assert_eq!(names(&looked("~/work/car").expect("a look")), ["Cargo.toml"]);
    let hidden = looked("~/work/.").expect("a look");
    assert_eq!(names(&hidden), [".git"], "a hidden name is listed only when the name typed begins with a dot too");
    assert!(!hidden.names_the_folder());
}

#[test]
fn a_list_of_places_to_go_to_looks_at_the_folders_alone_and_a_name_that_only_a_file_has_names_nothing() {
    let read = |folder: &Path| -> io::Result<Vec<Child>> {
        if folder == Path::new("/home/me/work/") { Ok(work()) } else { Err(io::ErrorKind::NotFound.into()) }
    };
    let folders = |typed: &str| plan_with(false, typed, Some(Path::new("/home/me"))).expect("a path").folders_only().look_with(&read);
    let all = folders("~/work/");
    assert_eq!(names(&all), ["src", "target"], "no file is a row, and the hidden folder still is not");
    assert!(all.names_the_folder(), "the folder itself is what Return opens when nothing is picked out of it");
    assert_eq!(names(&folders("~/work/s")), ["src"]);
    assert_eq!(names(&folders("~/work/.")), [".git"], "a hidden folder is listed when its name is begun with a dot");
    assert_eq!(folders("~/work/READ").rows, Err(Trouble::Nothing { named: "READ".into() }), "README.md is a file: nothing is called that, as a folder");
    let with_files = plan_with(false, "~/work/", Some(Path::new("/home/me"))).expect("a path").look_with(&read);
    assert_eq!(names(&with_files), ["src", "target", "Cargo.toml", "README.md"], "the plan of the list of recent paths has the files too");
}

#[test]
fn the_home_folder_alone_is_looked_at_as_its_folder_and_where_it_is_not_known_nothing_is() {
    let at_home = look_with(false, "~", Some(Path::new("/home/me")), &|folder| {
        assert_eq!(folder, Path::new("/home/me"));
        Ok(vec![child("work", true)])
    })
    .expect("a look");
    assert_eq!((at_home.keep.as_str(), names(&at_home)), ("~/", vec!["work".to_string()]));
    assert_eq!(at_home.spelled(&child("work", true)), "~/work/", "what is typed to go on from `~`");
    assert!(look_with(false, "~/work", None, &|_| Ok(Vec::new())).is_none(), "no home folder, no way to look");
}

#[test]
fn a_look_that_finds_nothing_says_which_of_the_three_ways_it_was() {
    let rows = |look: Option<Look>| look.expect("a look").rows;
    assert_eq!(rows(looked("~/work/zzz")), Err(Trouble::Nothing { named: "zzz".into() }), "the folder is there and no name in it begins so");
    assert_eq!(rows(looked("~/wrk/")), Err(Trouble::Nothing { named: "wrk".into() }), "the folder is not there: the last folder of the way is what is not found");
    assert_eq!(rows(looked("/a/wrk/b/")), Err(Trouble::Nothing { named: "b".into() }));
    let by = |kind: io::ErrorKind| look_with(false, "/locked/", None, &move |_| Err(kind.into())).expect("a look").rows;
    assert_eq!(by(io::ErrorKind::PermissionDenied), Err(Trouble::Denied));
    assert_eq!(by(io::ErrorKind::NotADirectory), Err(Trouble::Nothing { named: "locked".into() }), "a file is in the way: nothing is called that, as a folder");
    assert_eq!(by(io::ErrorKind::TimedOut), Err(Trouble::Failed));
    assert_eq!(by(io::ErrorKind::Other), Err(Trouble::Failed));
    let empty = look_with(false, "/empty/", None, &|_| Ok(Vec::new())).expect("a look");
    assert_eq!(empty.rows, Ok(Vec::new()), "an empty folder is no trouble: its own row is what is listed");
}

#[test]
fn a_row_is_spelled_as_the_person_spelled_the_way_with_a_separator_after_a_folder() {
    let look = looked("~/work/s").expect("a look");
    assert_eq!(look.spelled(&child("src", true)), "~/work/src/");
    assert_eq!(look.spelled(&child("Cargo.toml", false)), "~/work/Cargo.toml");
    let pc = look_with(true, "C:\\work\\a", None, &|_| Ok(vec![child("app", true)])).expect("a look");
    assert_eq!(pc.spelled(&child("app", true)), "C:\\work\\app\\", "a way spelled with backslashes goes on with one");
    assert_eq!(pc.folder, PathBuf::from("C:\\work\\"));
}

#[test]
fn one_look_lists_at_most_the_rows_it_may() {
    let many: Vec<Child> = (0..MOST_ROWS * 3).map(|number| child(&format!("name{number:04}"), number % 2 == 0)).collect();
    let look = look_with(false, "/big/", None, &|_| Ok(many.clone())).expect("a look");
    let listed = look.rows.expect("rows");
    assert_eq!(listed.len(), MOST_ROWS);
    assert!(listed.iter().take_while(|each| each.is_dir).count() == MOST_ROWS, "the folders come first, and they fill it here");
}

#[cfg(unix)]
static FOLDERS: AtomicU32 = AtomicU32::new(0);

#[cfg(unix)]
#[test]
fn the_disk_is_read_for_the_names_of_a_folder_a_link_to_a_folder_is_a_folder_and_a_missing_folder_is_not_found() {
    let folder = std::env::temp_dir().join(format!("cursio-browse-{}-{}", std::process::id(), FOLDERS.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("inner")).unwrap();
    std::fs::write(folder.join("note.txt"), "x").unwrap();
    std::os::unix::fs::symlink(folder.join("inner"), folder.join("link")).unwrap();
    let typed = format!("{}/", folder.display());
    let seen = plan(&typed, None).expect("a path").look();
    assert_eq!(names(&seen), ["inner", "link", "note.txt"], "both folders first, the link among them");
    let missing = plan(&format!("{typed}nowhere/"), None).expect("a path").look();
    assert_eq!(missing.rows, Err(Trouble::Nothing { named: "nowhere".into() }));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn what_is_typed_is_planned_before_the_disk_is_asked_and_the_look_is_the_plans_own() {
    let plan = plan_with(false, "~/work/ab", Some(Path::new("/home/me"))).expect("a path");
    // The plan owns what the read needs, so it can be made on another thread; the look it comes to is the one that `look_with` gives for the same text, from the very folder that was typed.
    let read = |folder: &Path| {
        assert_eq!(folder, Path::new("/home/me/work"), "the folder of the way, with `~` taken for the home folder");
        Ok(vec![child("abc", false), child("zed", true)])
    };
    let planned = plan.look_with(&read);
    assert_eq!(planned, look_with(false, "~/work/ab", Some(Path::new("/home/me")), &read).expect("a look"));
    assert_eq!(names(&planned), ["abc"]);
    assert!(plan_with(false, "work", None).is_none(), "words that are no path are not planned");
    assert!(plan_with(false, "~/work", None).is_none(), "no home folder, no plan");
}
