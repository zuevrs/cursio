//! Where an assistant may be used, on the folders of a Windows disk: the tests of `boundary_tests` that only a Unix runs (a folder that was taken away and made again, a link that leads out
//! of a Project, a parent that was moved and put back in its place by a link), made with what an account of Windows can make without a right (a junction), and the spelling of one folder
//! that Windows does not tell apart, and a Project whose path is longer than old programs of Windows can hold. Real folders in a scratch place; no share and no other computer is looked at.

use super::boundary::{self, Denied, RootState};
use super::fixtures::{empty, personal};
use super::id::AssistantId;
use super::record::Allowed;
use super::snapshot::Snapshot;
use std::path::{Path, PathBuf};

/// A Project folder, `src` in it, inside a scratch folder of the test's own: `work/app` beside which other folders may be made.
fn project_folder(tag: &str) -> PathBuf {
    let top = crate::testkit::scratch::fresh(&format!("assistants-win-{tag}"));
    let root = top.join("work").join("app");
    std::fs::create_dir_all(root.join("src")).unwrap();
    root
}

/// The real place of a folder, links followed, as the system says it.
fn real(path: &Path) -> PathBuf {
    crate::os_fs::canonical(path).unwrap()
}

/// A personal assistant that was allowed in the Project at `root`.
fn allowed_in(root: &Path) -> (Snapshot, AssistantId, Allowed) {
    let mut all = empty();
    let id = all.create(personal("Reviewer"), 1).unwrap();
    let one = boundary::grant("", root, 2).unwrap();
    all.grant(&id, 1, one.clone(), 2).unwrap();
    (all, id, one)
}

/// A junction at `link` to the folder `to`: the link that an account makes with no right of its own.
fn junction(to: &Path, link: &Path) {
    crate::os_fs::link_folder(to, link).expect("a link to a folder needs no right: a junction where a symbolic link is refused");
}

#[test]
fn a_folder_that_was_taken_away_and_made_again_is_not_the_one_that_was_allowed() {
    let root = project_folder("again");
    let (mut all, id, one) = allowed_in(&root);
    assert!(one.folder.is_some(), "the volume says which folder it is: the number that Windows gives it");
    // The old folder is kept beside, so that the new one cannot be given the number that the old one had.
    std::fs::rename(&root, root.with_file_name("app.old")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    let changed = Err(Denied::ProjectChanged { root: one.root.clone() });
    assert_eq!(all.clear(&id, "", &root), changed);
    assert_eq!(all.clear(&id, "", &root.join("src")), changed);
    assert_eq!(all.get(&id).unwrap().allowed_state()[0].1, RootState::Changed);
    // Naming the folder again is allowing it again: the same place is the same Project, with what the system calls it now.
    let again = boundary::grant("", &root, 5).unwrap();
    assert_eq!(again.project, one.project);
    assert_ne!(again.folder, one.folder, "and it is another folder to the volume");
    all.grant(&id, 2, again, 5).unwrap();
    assert!(all.clear(&id, "", &root).is_ok());
    assert_eq!(all.get(&id).unwrap().allowed.len(), 1);
}

#[test]
fn a_junction_inside_a_project_that_leads_out_of_it_does_not_carry_the_assistant_out() {
    let root = project_folder("links");
    let work = root.parent().unwrap().to_path_buf();
    std::fs::create_dir_all(work.join("outside").join("deep")).unwrap();
    std::fs::create_dir_all(root.join("src").join("inner")).unwrap();
    junction(&work.join("outside"), &root.join("way-out"));
    junction(&root.join("src"), &root.join("way-in"));
    let (all, id, _) = allowed_in(&root);
    assert_eq!(all.clear(&id, "", &root.join("way-out")), Err(Denied::NotAllowed));
    assert_eq!(all.clear(&id, "", &root.join("way-out").join("deep")), Err(Denied::NotAllowed));
    // A way up out of the Project is a way out of it too.
    assert_eq!(all.clear(&id, "", &root.join("src").join("..").join("..").join("outside")), Err(Denied::NotAllowed));
    // A link that stays inside is the folder that it leads to.
    assert_eq!(all.clear(&id, "", &root.join("way-in").join("inner")).unwrap().folder, real(&root.join("src").join("inner")));
    // The Project itself, named by a link to it, is the same Project.
    let door = work.join("door");
    junction(&root, &door);
    assert_eq!(boundary::grant("", &door, 9).unwrap().root, real(&root).to_string_lossy().into_owned());
    assert!(all.clear(&id, "", &door).is_ok());
}

#[test]
fn a_project_that_is_reached_through_a_parent_that_was_moved_and_put_back_by_a_junction_is_still_the_same_folder() {
    let root = project_folder("parent");
    let (all, id, one) = allowed_in(&root);
    let work = root.parent().unwrap().to_path_buf();
    let moved = work.with_file_name("work-moved");
    std::fs::rename(&work, &moved).unwrap();
    junction(&moved, &work);
    let cleared = all.clear(&id, "", &root.join("src")).unwrap();
    assert_eq!(cleared.project, one.project, "the same Project");
    assert_eq!(cleared.root, real(&moved.join("app")), "found where it lies now");
    assert!(matches!(all.get(&id).unwrap().allowed_state()[0].1, RootState::Here(_)));
}

#[test]
fn one_folder_written_in_another_case_or_with_the_other_slash_is_one_project_and_is_cleared_as_one() {
    let root = project_folder("spelling");
    let (all, id, one) = allowed_in(&root);
    let text = root.to_string_lossy().into_owned();
    let spellings = [PathBuf::from(text.to_uppercase()), PathBuf::from(text.to_lowercase()), PathBuf::from(text.replace('\\', "/")), root.join("src").join("..")];
    for spelling in &spellings {
        let named = boundary::grant("", spelling, 3).unwrap_or_else(|why| panic!("{spelling:?}: {why}"));
        assert_eq!((named.project.clone(), named.root.clone(), named.folder), (one.project.clone(), one.root.clone(), one.folder), "{spelling:?}: the same Project, made from the real place");
        assert!(all.clear(&id, "", spelling).is_ok(), "{spelling:?}: the assistant may be used in it");
    }
    // A folder of the same name beside it is another folder, whatever its case.
    let beside = root.with_file_name("app-two");
    std::fs::create_dir_all(&beside).unwrap();
    assert_eq!(all.clear(&id, "", &PathBuf::from(beside.to_string_lossy().to_uppercase())), Err(Denied::NotAllowed));
}

#[test]
fn a_project_whose_own_path_is_past_the_old_limit_is_allowed_found_again_and_known_when_it_was_made_again() {
    let top = crate::testkit::scratch::fresh("assistants-win-deep");
    let mut root = top.join("work");
    // Six folders of forty letters: the path is far past the 260 characters that old programs of Windows can hold.
    for n in 1..=6 {
        root = root.join(format!("{}{n}", "d".repeat(40)));
    }
    let root = root.join("app");
    std::fs::create_dir_all(root.join("src")).unwrap();
    assert!(root.to_string_lossy().chars().count() > 300, "the way to the Project is long: {root:?}");
    let (all, id, one) = allowed_in(&root);
    assert!(one.folder.is_some(), "the volume says which folder it is, however long the way to it is");
    assert!(all.clear(&id, "", &root).is_ok(), "the assistant may be used in the Project");
    assert!(all.clear(&id, "", &root.join("src")).is_ok(), "and in a folder of it");
    assert!(matches!(all.get(&id).unwrap().allowed_state()[0].1, RootState::Here(_)), "the Project is found where it lies");
    // Taken away and made again, it is not the folder that was allowed: the old one is kept beside, so the new one has another number.
    std::fs::rename(&root, root.with_file_name("app.old")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    assert_eq!(all.clear(&id, "", &root), Err(Denied::ProjectChanged { root: one.root.clone() }));
    assert_eq!(all.get(&id).unwrap().allowed_state()[0].1, RootState::Changed);
}
