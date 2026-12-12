//! What the disk says of the paths of the lists of recent paths: asked together, never by the thread of the window alone, and never waited for beyond a blink.

use super::seen::{Notes, Seen};
use super::*;
use crate::testkit::stuck_disk::{hold_out, until_back};
use std::cell::RefCell;
use std::time::{Duration, Instant};

fn run(at: u64, folder: &str, line: &str) -> Run {
    Run { at, folder: crate::testkit::whole(folder), line: line.to_string(), exit: Some(0) }
}

#[test]
fn the_paths_that_the_disk_is_asked_about_are_every_one_that_the_list_could_ask_each_once_and_in_its_order() {
    let runs = [run(1, "/Users/me/old", "ls /Users/me/gone"), run(2, "/Users/me/work", "vim src/a.rs /Users/me/old"), run(3, "/Users/me/work", "ls")];
    let panes = vec![PathBuf::from(crate::testkit::whole("/Users/me/tmp")), PathBuf::from(crate::testkit::whole("/Users/me/work"))];
    let home = PathBuf::from(crate::testkit::whole("/Users/me"));
    let sources = Sources { panes: &panes, runs: &runs, home: Some(&home) };
    let all = candidates(&sources);
    assert!(all.len() >= 5, "the folders of the panes, of the runs and what their lines name: {all:?}");
    assert_eq!(all.iter().collect::<HashSet<_>>().len(), all.len(), "each is asked once");
    // A list that is made where some of them are there asks about none that is not among them, and in the same order: it is made from what the disk said of these.
    let asked = RefCell::new(Vec::new());
    let some_there = |path: &Path| {
        asked.borrow_mut().push(path.to_path_buf());
        path.ends_with("work") || path.ends_with("old")
    };
    assert!(!recent(&sources, &some_there).is_empty());
    let mut rest = all.iter();
    for path in asked.borrow().iter() {
        assert!(rest.any(|one| one == path), "{path:?} is asked about by the list and is not among the candidates, or is out of their order");
    }
}

#[test]
fn the_paths_of_a_list_are_one_question_to_the_disk_and_what_it_says_is_what_the_list_knows() {
    let folder = crate::testkit::scratch::fresh("seen-together");
    std::fs::write(folder.join("a.txt"), "a").unwrap();
    std::fs::create_dir_all(folder.join("b")).unwrap();
    let (file, dir, gone) = (folder.join("a.txt"), folder.join("b"), folder.join("c"));
    let before = crate::stuck_disk::ASKED_HERE.with(|asked| asked.get());
    let seen = Seen::of(&Notes::default(), vec![file.clone(), dir.clone(), gone.clone(), file.clone()]);
    assert_eq!(crate::stuck_disk::ASKED_HERE.with(|asked| asked.get()) - before, 1, "four paths are one question, and not one each");
    assert!(seen.exists(&file) && !seen.is_dir(&file), "a file is there and is no folder");
    assert!(seen.exists(&dir) && seen.is_dir(&dir), "a folder is there and is one");
    assert!(!seen.exists(&gone) && !seen.is_dir(&gone), "and a path that is gone is neither");
}

#[test]
fn a_disk_that_does_not_answer_holds_no_list_and_the_list_has_what_the_disk_said_before() {
    let folder = crate::testkit::scratch::fresh("seen-stuck");
    let (told, new, gone_later) = (folder.join("told"), folder.join("new"), folder.join("gone-later"));
    std::fs::write(&told, "x").unwrap();
    std::fs::write(&gone_later, "x").unwrap();
    let all = vec![told.clone(), new.clone(), gone_later.clone()];
    let notes = Notes::default();
    let before = Seen::of(&notes, all.clone());
    assert!(before.exists(&told) && before.exists(&gone_later) && !before.exists(&new), "the disk answers: what is there is there");
    // The disk stops answering: a file is made and another is gone since, which the list cannot be told.
    std::fs::write(&new, "x").unwrap();
    std::fs::remove_file(&gone_later).unwrap();
    let place = crate::stuck_disk::place_of("recent", &folder);
    let release = hold_out(&place);
    let began = Instant::now();
    let held = Seen::of(&notes, all.clone());
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the list was held by a disk that does not answer");
    assert!(held.exists(&told) && held.exists(&gone_later), "the list has what the disk said before");
    assert!(!held.exists(&new), "and a path that the disk never answered for is not known to be there");
    release.send(()).unwrap();
    until_back(&place);
    let later = Seen::of(&notes, all);
    assert!(later.exists(&told) && later.exists(&new) && !later.exists(&gone_later), "the next look has what the disk says now");
}
