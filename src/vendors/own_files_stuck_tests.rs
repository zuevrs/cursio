//! `is_agents_own` is asked at every frame that a card is drawn, on the thread that draws the window, and its disk step (where a link on the way leads) must not hold that thread when a folder does not
//! answer. The stand-in for such a folder is a question that is out for it and never comes back (`stuck_disk::hold_out`); a real folder, read at once, would pass any test that waited for it.

use super::own_files::Memo;
#[cfg(unix)]
use super::own_files::{Disk, Places, owns_in, places_under};
use crate::stuck_disk::{hold_out, place_of, until_back};
use std::path::PathBuf;

fn text(path: PathBuf) -> String {
    path.to_string_lossy().into_owned()
}

/// A home with a plan of Claude Code's in it, and a project of the person's whose `PLAN.md` is a link to that plan.
#[cfg(unix)]
fn a_project_with_a_link_to_a_plan(name: &str) -> (PathBuf, PathBuf) {
    let home = crate::testkit::scratch::fresh(name);
    let plans = home.join(".claude/plans");
    std::fs::create_dir_all(&plans).unwrap();
    std::fs::write(plans.join("old.md"), "# plan\n").unwrap();
    let project = crate::testkit::scratch::fresh(&format!("{name}-project"));
    std::os::unix::fs::symlink(plans.join("old.md"), project.join("PLAN.md")).unwrap();
    (home, project)
}

#[cfg(unix)]
#[test]
fn a_folder_that_does_not_answer_is_the_persons_for_now_and_is_not_waited_for() {
    let (home, project) = a_project_with_a_link_to_a_plan("own-stuck-link");
    let places = Places::new(places_under(&home), &home);
    let cwd = text(project.clone());
    let place = place_of("own", &project);
    let release = hold_out(&place);
    let mut disk = Disk::default();
    let began = std::time::Instant::now();
    assert!(!owns_in("PLAN.md", &cwd, &home, &places, &mut disk), "no answer: the file is the person's for now");
    assert!(disk.asked_in_vain(), "and the Disk says that it asked in vain, so that what it guessed is not kept");
    assert!(!disk.asked_in_vain(), "the flag is read once");
    assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(2)), "the folder that is out is turned away at once: nothing waited for it");
    release.send(()).unwrap();
    until_back(&place);
    assert!(owns_in("PLAN.md", &cwd, &home, &places, &mut disk), "the folder answers again: the link leads into the home of the agent");
    assert!(!disk.asked_in_vain());
}

#[cfg(unix)]
#[test]
fn what_a_folder_that_did_not_answer_guessed_is_not_kept_by_the_memo_of_the_window() {
    let (home, project) = a_project_with_a_link_to_a_plan("own-stuck-memo");
    let cwd = text(project.clone());
    let place = place_of("own", &project);
    let release = hold_out(&place);
    let mut memo = Memo::default();
    assert!(!memo.verdict(&home, "PLAN.md", &cwd), "no answer in time: not the agent's for now");
    assert!(!memo.verdict(&home, "PLAN.md", &cwd), "and asked again at the next look, which is turned away at once as long as the first has not come back");
    release.send(()).unwrap();
    until_back(&place);
    assert!(memo.verdict(&home, "PLAN.md", &cwd), "it came back: the next look finds the file the agent's, and the guess did not stand in its way");
}

#[test]
fn a_home_that_does_not_answer_leaves_the_memo_with_no_places_and_asks_again() {
    let home = crate::testkit::scratch::fresh("own-stuck-home");
    let mut memo = Memo::default();
    let place = place_of("own-places", &home);
    let release = hold_out(&place);
    let plan = text(home.join(".claude/plans/x.md"));
    assert!(!memo.verdict(&home, &plan, ""), "the places of the agents are not known yet: nothing is called the agent's");
    release.send(()).unwrap();
    until_back(&place);
    assert!(memo.verdict(&home, &plan, ""), "the places are read when the home answers, and the plan is the agent's");
}
