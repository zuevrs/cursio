//! The pass of the window that learns the project of each pane's folder is one pass for all the panes, so a folder that does not answer must hold nothing of the others: its pane is left as it was and the rest
//! are found. The stand-in for a folder on a mount that never answers is a question that is out for it (`stuck_disk::hold_out`).

use super::*;
use crate::stuck_disk::{hold_out, place_of, until_back};
use std::time::{Duration, Instant};

fn a_repository(base: &Path, name: &str) -> PathBuf {
    let repo = base.join(name);
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    std::fs::write(repo.join(".git").join("HEAD"), "ref: refs/heads/main\n").unwrap();
    repo
}

fn patience() -> Duration {
    crate::testkit::slack_for(Duration::from_secs(5))
}

#[test]
fn a_folder_that_does_not_answer_leaves_its_pane_as_it_was_and_the_other_panes_are_found() {
    let base = crate::testkit::scratch::fresh("find-each-folder");
    let (app, tool) = (a_repository(&base, "app"), a_repository(&base, "tool"));
    let asked = vec![(1, app.clone()), (2, tool.clone()), (3, app.clone())];
    let all = find_each(asked.clone(), &[], None, patience());
    assert_eq!(all.iter().map(|(pane, _)| *pane).collect::<Vec<_>>(), [1, 2, 3], "the disk answers: every pane is found, in its order");
    assert!(all.iter().all(|(_, found)| found.is_some()), "{all:?}");
    let place = place_of("followed", &tool);
    let release = hold_out(&place);
    let began = Instant::now();
    let some = find_each(asked.clone(), &[], None, patience());
    assert_eq!(some.iter().map(|(pane, _)| *pane).collect::<Vec<_>>(), [1, 3], "the pane in the folder that does not answer has no entry: it stays as it was");
    assert!(some.iter().all(|(_, found)| found.as_ref().is_some_and(|found| same_folder(&found.root, &app))), "{some:?}");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the pass was held by a folder that does not answer");
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(find_each(asked, &[], None, patience()).len(), 3, "and the pane is found again once the folder answers");
}

#[test]
fn a_remembered_folder_that_does_not_answer_holds_no_pass_and_still_holds_what_is_plainly_below_it() {
    let base = crate::testkit::scratch::fresh("find-each-root");
    let (kept, elsewhere) = (base.join("kept"), base.join("elsewhere"));
    std::fs::create_dir_all(kept.join("sub")).unwrap();
    std::fs::create_dir_all(&elsewhere).unwrap();
    let roots = vec![kept.clone()];
    let asked = vec![(1, kept.join("sub")), (2, elsewhere.clone())];
    let place = place_of("remembered", &kept);
    let release = hold_out(&place);
    let began = Instant::now();
    let found = find_each(asked, &roots, None, patience());
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the pass was held by a remembered folder that does not answer");
    assert_eq!(found.iter().map(|(pane, _)| *pane).collect::<Vec<_>>(), [1, 2], "both folders answered, and one that is in no project says so");
    assert!(found[0].1.as_ref().is_some_and(|found| same_folder(&found.root, &kept)), "a folder that is plainly below the remembered one is in it, by its path: {found:?}");
    assert_eq!(found[1].1, None, "a folder that is below nothing remembered and holds no repository is in no project");
    release.send(()).unwrap();
    until_back(&place);
}
