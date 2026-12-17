//! The files that an answer names in code are chips for the folders that the Thread's agent works in: the Thread's own first and then the ones its agent has besides, each told by the folder it is in; no folder that the
//! agent was not given is ever asked about, and a folder that does not answer holds up the chips of no other (`stuck_disk`).

use super::*;
use crate::stuck_disk::place_of;
use crate::testkit::scratch;
use crate::testkit::stuck_disk::{hold_out, until_back};

/// Two repositories of a Thread, with a file of the same name in each and one that only the second has, and a folder that the agent was never given with that name too.
struct Repos {
    own: PathBuf,
    web: PathBuf,
    other: PathBuf,
}

fn repos(tag: &str) -> Repos {
    let top = scratch::fresh(tag);
    let (own, web, other) = (top.join("api"), top.join("web"), top.join("notes"));
    for dir in [&own, &web, &other] {
        std::fs::create_dir_all(dir.join("src")).expect("make a folder");
        std::fs::write(dir.join("src/index.ts"), "x").expect("write a file");
    }
    std::fs::write(web.join("src/only_web.ts"), "x").expect("write a file");
    Repos { own, web, other }
}

fn said_in(of: &Path) -> String {
    of.display().to_string()
}

#[test]
fn a_file_in_another_repository_of_the_thread_is_a_chip_that_says_which_repository() {
    let repos = repos("repo-chips-named");
    let named = said_in(&repos.web.join("src/only_web.ts"));
    let chip = chip_of_in(&repos.own, std::slice::from_ref(&repos.web), &named).expect("a chip for a file of a folder the agent has");
    assert_eq!(chip.path, repos.web.join("src/only_web.ts"));
    assert_eq!(chip.name, "only_web.ts");
    assert_eq!(chip.repo.as_deref(), Some("web"), "the chip names the repository, as the name alone could be any");
    assert!(chip_of(&repos.own, &named).is_none(), "a Thread that has no other folder is as it was: the file is code");
    assert!(chip_of_in(&repos.own, &[], &named).is_none());
}

#[test]
fn the_same_name_in_two_repositories_is_the_one_that_was_written() {
    let repos = repos("repo-chips-same-name");
    let also = std::slice::from_ref(&repos.web);
    let relative = chip_of_in(&repos.own, also, "src/index.ts").expect("a chip");
    assert_eq!((relative.path.clone(), relative.repo.clone()), (repos.own.join("src/index.ts"), None), "a path from the agent's own folder is read from it, as the agent reads it");
    let written = chip_of_in(&repos.own, also, &said_in(&repos.web.join("src/index.ts"))).expect("a chip");
    assert_eq!((written.path.clone(), written.repo.clone()), (repos.web.join("src/index.ts"), Some("web".to_string())));
    let first = chip_of_in(&repos.own, also, &said_in(&repos.own.join("src/index.ts"))).expect("a chip");
    assert_eq!((first.path, first.repo), (repos.own.join("src/index.ts"), None), "the Thread's own folder names no repository: it is the one the Thread is in");
}

#[test]
fn a_folder_that_the_agent_was_not_given_is_not_asked_about() {
    let repos = repos("repo-chips-not-given");
    let asked = crate::stuck_disk::ASKED_HERE.with(|asked| asked.get());
    let named = said_in(&repos.other.join("src/index.ts"));
    assert!(chip_of_in(&repos.own, std::slice::from_ref(&repos.web), &named).is_none(), "a file of a folder beside the Thread's own is no chip: it is not where the agent works");
    assert_eq!(crate::stuck_disk::ASKED_HERE.with(|asked| asked.get()), asked, "and the disk is not asked about it");
    let sibling = said_in(&repos.web.parent().expect("a parent").join("web-old/src/index.ts"));
    assert!(chip_of_in(&repos.own, std::slice::from_ref(&repos.web), &sibling).is_none(), "a folder whose name begins with the name of one that was given is another folder");
}

#[test]
fn a_repository_that_does_not_answer_holds_up_the_chips_of_no_other() {
    let repos = repos("repo-chips-slow");
    let also = std::slice::from_ref(&repos.web);
    let (mine, theirs) = (said_in(&repos.own.join("src/index.ts")), said_in(&repos.web.join("src/index.ts")));
    assert!(chip_of_in(&repos.own, also, &mine).is_some() && chip_of_in(&repos.own, also, &theirs).is_some(), "both are there");
    let place = place_of("chip", &repos.web);
    let release = hold_out(&place);
    let began = std::time::Instant::now();
    assert!(chip_of_in(&repos.own, also, &mine).is_some(), "the Thread's own folder answers, whatever the other does");
    assert!(chip_of_in(&repos.own, also, &theirs).is_none(), "a folder that does not answer is not known to hold the file: it stays code, and nothing waits for it");
    assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_millis(500)), "the parse was held by the folder that is out");
    release.send(()).expect("let the folder answer");
    until_back(&place);
    assert!(chip_of_in(&repos.own, also, &theirs).is_some(), "the chip is there once the folder has answered");
}
