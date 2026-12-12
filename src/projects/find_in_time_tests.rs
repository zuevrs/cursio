//! The project of a folder, for a look that the thread of the window makes (a new tab, the agent that a new Thread takes): asked on a thread of the disk's own and waited for a blink, with the
//! remembered folders compared as the last pass that asked the disk left them, so that no folder that does not answer holds a press.

use super::*;
use crate::testkit::stuck_disk::{hold_out, until_back};
use std::time::{Duration, Instant};

#[test]
fn a_folder_that_does_not_answer_is_in_no_project_for_the_look_and_holds_no_press() {
    let base = crate::testkit::scratch::fresh("find-in-time");
    let repo = base.join("app");
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    std::fs::write(repo.join(".git").join("HEAD"), "ref: refs/heads/main\n").unwrap();
    let src = repo.join("src");
    std::fs::create_dir_all(&src).unwrap();
    let found = find_among_in_time(&src, &[], None).expect("the disk answers: the folder is in the repository");
    assert!(same_folder(&found.root, &repo), "{:?}", found.root);
    assert!(find_in_time(&src, Some(&src), None).is_some_and(|found| same_folder(&found.root, &repo)));
    // The folder that holds the folder stops answering.
    let place = crate::stuck_disk::place_of("project_of", &repo);
    let release = hold_out(&place);
    let began = Instant::now();
    assert_eq!(find_among_in_time(&src, &[], None), None, "a folder that does not answer is in no project, for this look");
    assert_eq!(find_in_time(&src, Some(&src), None), None);
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the press was held by a disk that does not answer");
    release.send(()).unwrap();
    until_back(&place);
    assert!(find_among_in_time(&src, &[], None).is_some(), "and the project is found again once the folder answers");
}

#[cfg(unix)]
#[test]
fn a_remembered_folder_is_compared_by_what_the_disk_said_of_it_before_and_is_not_asked_again() {
    let base = crate::testkit::scratch::fresh("known-notes");
    let (real, elsewhere, link) = (base.join("real"), base.join("elsewhere"), base.join("link"));
    std::fs::create_dir_all(real.join("sub")).unwrap();
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let (roots, dir) = (vec![link.clone()], real.join("sub"));
    assert_eq!(Known::from_notes(&roots).nearest(&dir), Some(link.as_path()), "nothing was told of the link yet: the disk is asked, as a pass asks it");
    // The link is made to lead elsewhere: what the disk says now is not what it said.
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &link).unwrap();
    assert_eq!(Known::from_notes(&roots).nearest(&dir), Some(link.as_path()), "a look that asks the disk nothing goes by what it said before");
    assert_eq!(Known::new(&roots).nearest(&dir), None, "a pass asks the disk again, and the folder is not the link's now");
    assert_eq!(Known::from_notes(&roots).nearest(&dir), None, "and what it said then is what is kept");
}

#[test]
fn the_main_project_of_a_folder_is_kept_and_a_folder_that_does_not_answer_is_itself_for_the_look() {
    let base = crate::os_fs::canonical(&crate::testkit::scratch::fresh("main-kept")).unwrap();
    let app = base.join("app");
    std::fs::create_dir_all(app.join(".git")).unwrap();
    std::fs::write(app.join(".git").join("HEAD"), "ref: refs/heads/main\n").unwrap();
    // Two archived copies of the project: the folder that holds them is the one that stops answering.
    let (seen, unseen) = (base.join("app-worktrees").join("fix"), base.join("app-worktrees").join("other"));
    assert_eq!(main_project_kept(&seen, None), app, "the disk answers: an archived copy is the project it was made of");
    let place = crate::stuck_disk::place_of("main_project", &base.join("app-worktrees"));
    let release = hold_out(&place);
    let began = Instant::now();
    assert_eq!(main_project_kept(&seen, None), app, "what the disk said is kept, and no frame asks it again");
    assert_eq!(main_project_kept(&unseen, None), unseen, "a folder that was never answered is itself for the look, and holds no frame");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "a frame was held by a disk that does not answer");
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(main_project_kept(&unseen, None), app, "and it is the project once the folder answers");
}
