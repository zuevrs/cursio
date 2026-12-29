//! Windows reads `C:\Work\App`, `c:/work/app` and `C:\WORK\APP\` as one folder, and the folder of a project comes to these lists spelled as a shell typed it (`cd c:\work\app`),
//! as a line of the config wrote it (`~/projects`) and as the disk has it, as often as one way. A list that holds a folder once holds it once whichever way it was spelled
//! (`os_fs::same_place`). On a Unix two spellings are two names, and the lists are as they were.

use super::*;

/// One folder in two spellings, and another folder: the first two are one place on Windows and two names on a Unix.
fn places() -> (PathBuf, PathBuf, PathBuf) {
    if cfg!(windows) {
        (PathBuf::from(r"C:\Work\App"), PathBuf::from("c:/work/app"), PathBuf::from(r"D:\Notes"))
    } else {
        (PathBuf::from("/Work/App"), PathBuf::from("/work/app"), PathBuf::from("/Notes"))
    }
}

/// How many of `all` a list keeps when two of them are two spellings of one folder: one fewer where the system reads them as one.
fn kept(all: usize) -> usize {
    if cfg!(windows) { all - 1 } else { all }
}

#[test]
fn a_folder_that_was_kept_in_two_spellings_is_one_recent_project_where_the_system_reads_them_as_one() {
    let (app, again, notes) = places();
    let recents = Recents::new(&[app.clone(), notes.clone(), again]);
    assert_eq!(recents.list().len(), kept(3), "{:?}", recents.list());
    assert_eq!(recents.list()[..2], [app, notes], "the spelling that was kept first is the one that stays");
}

#[test]
fn touching_a_project_by_another_spelling_of_its_folder_makes_it_the_latest_and_never_makes_it_twice() {
    let (app, again, notes) = places();
    let mut recents = Recents::new(&[notes.clone(), app.clone()]);
    assert!(recents.touch(&again), "it was the second: the order changed");
    assert_eq!(recents.list().len(), kept(3), "{:?}", recents.list());
    assert_eq!(recents.list()[..2], [again.clone(), notes], "the latest is first, once");
    let mut only = Recents::new(std::slice::from_ref(&app));
    assert_eq!(only.touch(&again), !cfg!(windows), "where the two are one folder it was the latest already, and nothing changed");
    assert_eq!(only.list().len(), kept(2), "{:?}", only.list());
}

#[test]
fn a_project_is_known_and_let_go_of_by_any_spelling_of_its_folder() {
    let (app, again, notes) = places();
    let mut recents = Recents::new(std::slice::from_ref(&app));
    assert_eq!(recents.know(&again), !cfg!(windows), "a folder that is there under another spelling is not a new one");
    assert_eq!(recents.list().len(), kept(2), "{:?}", recents.list());
    let mut recents = Recents::new(&[app, notes.clone()]);
    assert_eq!(recents.forget(&again), cfg!(windows), "the folder goes by the spelling that was asked for");
    assert_eq!(recents.list().len(), if cfg!(windows) { 1 } else { 2 }, "{:?}", recents.list());
    assert!(recents.list().contains(&notes), "the other folder stays");
}

#[test]
#[cfg(windows)]
fn the_list_of_projects_has_a_folder_once_when_the_scan_spells_it_with_other_letters_than_the_recent_ones_do() {
    let scratch = std::env::temp_dir().join(format!("cursio-folding-projects-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    let app = scratch.join("App");
    std::fs::create_dir_all(&app).unwrap();
    // The recent one is as `canonical` says it (what a pane's project is); the scanned one is as a line of the config spelled the folder above it.
    let real = crate::os_fs::canonical(&app).unwrap();
    let spelled = PathBuf::from(real.to_string_lossy().to_uppercase().replace('\\', "/"));
    let found = listed(&crate::disk_seen::Notes::default(), std::slice::from_ref(&real), &[spelled]);
    let _ = std::fs::remove_dir_all(&scratch);
    assert_eq!(found, [real], "one folder, one row");
}
