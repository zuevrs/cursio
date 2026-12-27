//! Where an assistant may be used: Projects, folders and Computers, on real folders in a scratch place.

use super::boundary::{self, Cleared, Denied, Held, RootState};
use super::fixtures::{allowed, empty, personal, place, store_at};
use super::id::{AssistantId, ProjectId};
use super::record::{Allowed, Draft, Scope};
use super::snapshot::Snapshot;
use super::{Fault, MOST_ALLOWED};
use std::path::{Path, PathBuf};

/// A Project folder, `src` in it, inside a scratch folder of the test's own: `work/app` beside which other folders may be made.
fn project_folder(tag: &str) -> PathBuf {
    let top = crate::testkit::scratch::fresh(&format!("assistants-{tag}"));
    let root = top.join("work").join("app");
    std::fs::create_dir_all(root.join("src")).unwrap();
    root
}

/// The real place of a folder, links followed, as the system says it.
fn real(path: &Path) -> PathBuf {
    crate::os_fs::canonical(path).unwrap()
}

/// A personal assistant that was allowed in the Project at `root`, as the person would have named it.
fn allowed_in(root: &Path) -> (Snapshot, AssistantId, Allowed) {
    let mut all = empty();
    let id = all.create(personal("Reviewer"), 1).unwrap();
    let one = boundary::grant("", root, 2).unwrap();
    all.grant(&id, 1, one.clone(), 2).unwrap();
    (all, id, one)
}

#[test]
fn a_personal_assistant_is_allowed_in_no_folder_until_a_folder_is_named() {
    let root = project_folder("none");
    let mut all = empty();
    let id = all.create(personal("Reviewer"), 1).unwrap();
    assert_eq!(all.clear(&id, "", &root), Err(Denied::NotAllowed), "being the person's own is no leave to enter their folders");
    let one = boundary::grant("", &root, 2).unwrap();
    all.grant(&id, 1, one.clone(), 2).unwrap();
    assert_eq!(all.clear(&id, "", &root), Ok(Cleared { project: one.project.clone(), root: real(&root), folder: real(&root) }));
    // A folder inside the Project is in it. The folder above it, and the ones beside it (one whose name only begins like it too), are not.
    assert_eq!(all.clear(&id, "", &root.join("src")).unwrap().folder, real(&root.join("src")));
    let work = root.parent().unwrap();
    for beside in ["other", "app-two"] {
        std::fs::create_dir_all(work.join(beside)).unwrap();
        assert_eq!(all.clear(&id, "", &work.join(beside)), Err(Denied::NotAllowed), "{beside}");
    }
    assert_eq!(all.clear(&id, "", work), Err(Denied::NotAllowed));
}

#[test]
fn an_assistant_of_a_project_is_allowed_in_that_project_and_in_no_other() {
    let (mine, other) = (project_folder("own-a"), project_folder("own-b"));
    let one = boundary::grant("", &mine, 1).unwrap();
    let mut all = empty();
    let id = all.create(Draft { scope: Scope::Project { project: one.project.clone() }, allowed: vec![one.clone()], ..personal("Reviewer") }, 1).unwrap();
    assert!(all.clear(&id, "", &mine.join("src")).is_ok());
    assert_eq!(all.clear(&id, "", &other), Err(Denied::NotAllowed));
    // It cannot be given another Project, and cannot be made to give up its own.
    let second = boundary::grant("", &other, 2).unwrap();
    assert!(matches!(all.grant(&id, 1, second, 2), Err(Fault::Scope(_))));
    assert!(matches!(all.revoke(&id, 1, &one.project, 2), Err(Fault::Scope(_))));
    assert_eq!(all.clear(&id, "", &other), Err(Denied::NotAllowed));
    assert!(all.clear(&id, "", &mine).is_ok());
}

#[test]
fn a_grant_that_is_taken_back_is_gone_at_the_next_use() {
    let root = project_folder("revoked");
    let (mut all, id, one) = allowed_in(&root);
    assert!(all.clear(&id, "", &root).is_ok());
    all.revoke(&id, 2, &one.project, 3).unwrap();
    assert_eq!(all.clear(&id, "", &root), Err(Denied::NotAllowed));
    assert_eq!(all.clear(&id, "", &root.join("src")), Err(Denied::NotAllowed));
    assert!(all.get(&id).unwrap().allowed.is_empty());
    // Taking back what was not given changes nothing.
    all.revoke(&id, 3, &one.project, 4).unwrap();
    assert_eq!(all.get(&id).unwrap().revision, 3);
}

#[test]
fn a_folder_that_is_gone_is_denied_as_missing_and_its_project_says_so() {
    let root = project_folder("gone");
    let (all, id, _) = allowed_in(&root);
    assert!(matches!(all.get(&id).unwrap().allowed_state()[0].1, RootState::Here(_)));
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(all.clear(&id, "", &root), Err(Denied::FolderMissing));
    assert_eq!(all.clear(&id, "", &root.join("src")), Err(Denied::FolderMissing));
    assert_eq!(all.get(&id).unwrap().allowed_state()[0].1, RootState::Missing);
}

#[test]
fn a_folder_that_was_moved_is_not_the_project_that_was_allowed_and_its_new_place_was_never_named() {
    let root = project_folder("moved");
    let (all, id, _) = allowed_in(&root);
    let moved = root.parent().unwrap().join("renamed");
    std::fs::rename(&root, &moved).unwrap();
    assert_eq!(all.clear(&id, "", &root), Err(Denied::FolderMissing));
    assert_eq!(all.clear(&id, "", &moved), Err(Denied::NotAllowed));
    assert_eq!(all.get(&id).unwrap().allowed_state()[0].1, RootState::Missing);
}

#[cfg(unix)]
#[test]
fn a_folder_that_was_taken_away_and_made_again_is_not_the_one_that_was_allowed() {
    let root = project_folder("again");
    let (mut all, id, one) = allowed_in(&root);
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
    all.grant(&id, 2, again, 5).unwrap();
    assert!(all.clear(&id, "", &root).is_ok());
    assert_eq!(all.get(&id).unwrap().allowed.len(), 1);
}

#[cfg(unix)]
#[test]
fn a_link_inside_a_project_that_leads_out_of_it_does_not_carry_the_assistant_out() {
    use std::os::unix::fs::symlink;
    let root = project_folder("links");
    let work = root.parent().unwrap().to_path_buf();
    std::fs::create_dir_all(work.join("outside").join("deep")).unwrap();
    std::fs::create_dir_all(root.join("src").join("inner")).unwrap();
    symlink(work.join("outside"), root.join("way-out")).unwrap();
    symlink(root.join("src"), root.join("way-in")).unwrap();
    let (all, id, _) = allowed_in(&root);
    assert_eq!(all.clear(&id, "", &root.join("way-out")), Err(Denied::NotAllowed));
    assert_eq!(all.clear(&id, "", &root.join("way-out").join("deep")), Err(Denied::NotAllowed));
    // A way up out of the Project is a way out of it too.
    assert_eq!(all.clear(&id, "", &root.join("src").join("..").join("..").join("outside")), Err(Denied::NotAllowed));
    // A link that stays inside is the folder that it leads to.
    assert_eq!(all.clear(&id, "", &root.join("way-in").join("inner")).unwrap().folder, real(&root.join("src").join("inner")));
    // The Project itself, named by a link to it, is the same Project.
    let door = work.join("door");
    symlink(&root, &door).unwrap();
    assert_eq!(boundary::grant("", &door, 9).unwrap().root, real(&root).to_string_lossy().into_owned());
    assert!(all.clear(&id, "", &door).is_ok());
}

#[cfg(unix)]
#[test]
fn a_project_that_is_reached_through_a_parent_that_was_moved_is_still_the_same_folder() {
    let root = project_folder("parent");
    let (all, id, one) = allowed_in(&root);
    let work = root.parent().unwrap().to_path_buf();
    let moved = work.with_file_name("work-moved");
    std::fs::rename(&work, &moved).unwrap();
    std::os::unix::fs::symlink(&moved, &work).unwrap();
    let cleared = all.clear(&id, "", &root.join("src")).unwrap();
    assert_eq!(cleared.project, one.project, "the same Project");
    assert_eq!(cleared.root, real(&moved.join("app")), "found where it lies now");
    assert!(matches!(all.get(&id).unwrap().allowed_state()[0].1, RootState::Here(_)));
}

#[test]
fn another_computer_an_archived_assistant_and_an_unknown_one_are_denied_before_the_disk_is_asked() {
    let root = project_folder("hosts");
    let (mut all, id, _) = allowed_in(&root);
    assert_eq!(all.clear(&id, "build-box", &root), Err(Denied::OtherComputer));
    // An assistant of another Computer: its folders are judged there, and never allowed on the word of this one.
    let there = Allowed { project: ProjectId::of("build-box", Path::new("/srv/app")), root: "/srv/app".into(), folder: None, since: 0 };
    let remote = all.create(Draft { host: "build-box".into(), allowed: vec![there], ..personal("Builder") }, 3).unwrap();
    assert_eq!(all.clear(&remote, "build-box", Path::new("/srv/app")), Err(Denied::Unchecked));
    assert_eq!(all.clear(&remote, "", &root), Err(Denied::OtherComputer));
    assert_eq!(all.get(&remote).unwrap().allowed_state()[0].1, RootState::Elsewhere);
    all.assistants[0].archived = Some(9);
    assert_eq!(all.clear(&id, "", &root), Err(Denied::Archived));
    let ghost = AssistantId::fresh(|_| false).unwrap();
    assert_eq!(all.clear(&ghost, "", &root), Err(Denied::NoSuchAssistant));
}

#[test]
fn a_folder_that_is_no_project_cannot_be_named_for_an_assistant() {
    let top = crate::testkit::scratch::fresh("assistants-wide");
    let home = top.join("home");
    let work = home.join("work").join("app");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(home.join("file.txt"), "text").unwrap();
    let _home = crate::procinfo::pin_home_in_test(home.clone());
    for (folder, why) in [(home.clone(), "the home folder"), (top.clone(), "what holds it"), (PathBuf::from("/"), "the root of a disk")] {
        assert_eq!(boundary::grant("", &folder, 1), Err(Denied::TooWide), "{why}");
    }
    assert_eq!(boundary::grant("", &home.join("file.txt"), 1), Err(Denied::FolderMissing), "a file is no Project");
    assert_eq!(boundary::grant("", &home.join("nothing"), 1), Err(Denied::FolderMissing));
    assert_eq!(boundary::grant("build-box", &work, 1), Err(Denied::Unchecked));
    let one = boundary::grant("", &work, 7).unwrap();
    assert_eq!((one.since, one.root.as_str()), (7, real(&work).to_str().unwrap()));
    assert_eq!(one.project, ProjectId::of("", &real(&work)));
}

#[test]
fn the_assistants_that_may_work_in_a_folder_are_listed_with_what_cleared_them() {
    let (a, b) = (project_folder("list-a"), project_folder("list-b"));
    let mut all = empty();
    let in_a = all.create(personal("In A"), 1).unwrap();
    let in_both = all.create(personal("In both"), 1).unwrap();
    let nowhere = all.create(personal("Nowhere"), 1).unwrap();
    let archived = all.create(personal("Archived"), 1).unwrap();
    for (id, root) in [(&in_a, &a), (&in_both, &a), (&in_both, &b), (&archived, &a)] {
        let seen = all.get(id).unwrap().revision;
        all.grant(id, seen, boundary::grant("", root, 2).unwrap(), 2).unwrap();
    }
    all.assistants[3].archived = Some(3);
    let usable = |folder: &PathBuf| all.usable_in("", folder).into_iter().map(|(one, _)| one.id.clone()).collect::<Vec<_>>();
    assert_eq!(usable(&a), vec![in_a.clone(), in_both.clone()]);
    assert_eq!(usable(&b), vec![in_both.clone()]);
    assert_eq!(usable(&a.join("src")), vec![in_a, in_both]);
    assert!(!usable(&b).contains(&nowhere));
}

#[test]
fn an_allowed_project_that_does_not_say_where_it_is_is_refused() {
    let mut all = empty();
    let wrong = Allowed { project: ProjectId::of("", Path::new("/work/x")), root: "/work/y".into(), folder: None, since: 0 };
    assert!(matches!(all.create(Draft { allowed: vec![wrong.clone()], ..personal("A") }, 1), Err(Fault::Scope(_))));
    let id = all.create(personal("B"), 1).unwrap();
    assert!(matches!(all.grant(&id, 1, wrong, 2), Err(Fault::Scope(_))));
    assert!(all.get(&id).unwrap().allowed.is_empty());
}

#[test]
fn a_grant_from_an_old_view_is_refused_and_no_more_projects_are_allowed_than_are_kept() {
    let mut all = empty();
    let id = all.create(personal("Reviewer"), 1).unwrap();
    assert_eq!(all.grant(&id, 0, allowed("/work/0"), 2), Err(Fault::Stale { revision: 1 }));
    for n in 0..MOST_ALLOWED {
        let seen = all.get(&id).unwrap().revision;
        all.grant(&id, seen, allowed(&format!("/work/{n}")), 2).unwrap();
    }
    let seen = all.get(&id).unwrap().revision;
    assert_eq!(all.grant(&id, seen, allowed("/work/more"), 3), Err(Fault::Full { what: "Projects for one assistant", most: MOST_ALLOWED }));
    // A Project that is allowed again is no second Project.
    all.grant(&id, seen, allowed("/work/3"), 3).unwrap();
    assert_eq!(all.get(&id).unwrap().allowed.len(), MOST_ALLOWED);
}

#[test]
fn a_folder_that_was_named_stays_allowed_through_a_restart_and_is_looked_at_again_at_every_use() {
    let root = project_folder("store");
    let path = place("store-boundary");
    let first = store_at(&path);
    let id = first.create(personal("Reviewer")).unwrap();
    let one = first.allow_folder(&id, 1, &root).unwrap();
    assert_eq!(one.project, ProjectId::of("", &real(&root)));
    // A new handle on the same file, as after a restart.
    let second = store_at(&path);
    assert!(second.clear(&id, "", &root.join("src")).is_ok());
    second.revoke_project(&id, 2, &one.project).unwrap();
    assert_eq!(first.clear(&id, "", &root), Err(Denied::NotAllowed), "a window that read the file before sees the grant taken back at its next use");
    assert_eq!(first.allow_folder(&id, 2, &root), Err(Fault::Stale { revision: 3 }));
    assert_eq!(first.allow_folder(&id, 3, &root.join("nothing")), Err(Fault::Place(Denied::FolderMissing)));
}

#[test]
fn the_words_of_a_denial_say_what_is_the_matter_and_leave_out_the_workshop() {
    let all = [
        Denied::NoSuchAssistant,
        Denied::Archived,
        Denied::OtherComputer,
        Denied::Unchecked,
        Denied::FolderMissing,
        Denied::NotAllowed,
        Denied::ProjectChanged { root: "/work/app".into() },
        Denied::TooWide,
        Denied::Unreadable("permission was denied".into()),
    ];
    for denied in all {
        let words = denied.to_string();
        assert!(words.len() > 10 && !words.contains('{') && !words.contains("Denied"), "{words}");
        assert_eq!(Fault::Place(denied.clone()).to_string(), words);
    }
}

#[test]
fn an_assistant_answers_for_a_task_only_by_the_allowance_that_stood_when_it_was_made() {
    let root = project_folder("held");
    // Allowed at 2: a task made then or later is covered by it, one made before the allowance began is not.
    let (mut all, id, one) = allowed_in(&root);
    let project = one.project.clone();
    assert_eq!(all.held_for(&id, &project, "", 2), Ok(()));
    assert_eq!(all.held_for(&id, &project, "", 1), Err(Held::Superseded));

    // Taken back, the Project is none that it is allowed in; allowed again at 4, what the first allowance covered is not given back and a task of the new one is covered.
    all.revoke(&id, 2, &project, 3).unwrap();
    assert_eq!(all.held_for(&id, &project, "", 2), Err(Held::Project));
    all.grant(&id, 3, boundary::grant("", &root, 4).unwrap(), 4).unwrap();
    assert_eq!(all.held_for(&id, &project, "", 3), Err(Held::Superseded), "a task of the allowance that was taken back");
    assert_eq!(all.held_for(&id, &project, "", 4), Ok(()), "a task of the allowance that stands");

    // Another assistant that was never allowed there, one that is not there at all, and a Computer that is not the assistant's own.
    let planner = all.create(personal("Planner"), 5).unwrap();
    assert_eq!(all.held_for(&planner, &project, "", 4), Err(Held::Project));
    let nobody = AssistantId::parse(&format!("asst-{:032x}", 9)).unwrap();
    assert_eq!(all.held_for(&nobody, &project, "", 4), Err(Held::NoAssistant));
    assert_eq!(all.held_for(&id, &project, "box", 4), Err(Held::Computer));

    // Put away it answers for nothing, and brought back it answers for what its allowance covers.
    let seen = all.get(&id).unwrap().revision;
    all.archive(&id, seen, 6).unwrap();
    assert_eq!(all.held_for(&id, &project, "", 4), Err(Held::Archived));
    let seen = all.get(&id).unwrap().revision;
    all.restore(&id, seen, None, 7).unwrap();
    assert_eq!(all.held_for(&id, &project, "", 4), Ok(()));
}

#[test]
fn the_words_of_a_held_back_task_are_those_of_a_denial_and_one_line_for_an_allowance_that_was_made_again() {
    assert_eq!(Held::Archived.to_string(), Denied::Archived.to_string());
    assert_eq!(Held::NoAssistant.to_string(), Denied::NoSuchAssistant.to_string());
    assert_eq!(Held::Project.to_string(), Denied::NotAllowed.to_string());
    assert_eq!(Held::Computer.to_string(), Denied::OtherComputer.to_string());
    assert!(Held::Superseded.to_string().contains("again"), "{}", Held::Superseded);
}

#[test]
fn nested_projects_do_not_borrow_a_parent_when_the_inner_folder_is_replaced() {
    let root = project_folder("nested-grants");
    let child = root.join("src");
    let (mut all, id, parent) = allowed_in(&root);
    let nested = boundary::grant("", &child, 3).unwrap();
    all.grant(&id, 2, nested.clone(), 3).unwrap();
    assert_eq!(all.clear(&id, "", &child).unwrap().project, nested.project);
    assert_eq!(all.clear(&id, "", &root).unwrap().project, parent.project);
    std::fs::rename(&child, root.join("saved")).unwrap();
    std::fs::create_dir(&child).unwrap();
    assert_eq!(all.clear(&id, "", &child), Err(Denied::ProjectChanged { root: nested.root }));
    all.grant(&id, 3, boundary::grant("", &child, 5).unwrap(), 5).unwrap();
    assert_eq!(all.clear(&id, "", &child).unwrap().project, nested.project);
    assert_eq!(all.held_for(&id, &nested.project, "", 3), Err(Held::Superseded));
}

#[test]
fn a_parent_grant_cannot_expose_another_assistants_private_folder() {
    let root = project_folder("private-ownership");
    let (mut all, id, _) = allowed_in(&root);
    let other = all.create(personal("Editor"), 3).unwrap();
    let store = store_at(&root.join("people"));
    let home = store.home_of(&other, "Editor");
    std::fs::create_dir_all(home.join("drafts")).unwrap();
    assert_eq!(all.clear(&id, "", &home.join("drafts")), Err(Denied::NotAllowed));
    assert_eq!(all.clear(&other, "", &home), Err(Denied::NotAllowed));
    all.grant(&other, 1, boundary::grant("", &home, 4).unwrap(), 4).unwrap();
    assert!(all.clear(&other, "", &home.join("drafts")).is_ok());
    assert_eq!(all.clear(&id, "", &home), Err(Denied::NotAllowed));
}
