//! What a Thread asks of a person's folder to draw itself and to make its `@` list: which of the files that its calls named are there. They are asked at every update of the Thread and at every key, on the thread that draws the
//! window, so the disk is asked together for all of them, on a thread of its own, and waited for only a blink (`stuck_disk`): a folder on a mount that does not answer offers no file for now, and the look is turned away
//! at once while an earlier one has not come back. The stand-in for such a folder is a question that is out for the place that the look asks under and does not come back; the folder is a real one that could be read
//! at once, so a look that read it all the same (as it did) is the one that fails.

use super::super::recent_files::those_there_soon;
use super::*;
use crate::chat::Detail;
use crate::stuck_disk::place_of;
use crate::testkit::stuck_disk::{hold_out, until_back};

/// A folder of this test's own with a project in it, so that the look at the project is asked under a place that no other test asks under.
fn a_project(name: &str) -> PathBuf {
    let project = crate::testkit::scratch::fresh(name).join("proj");
    std::fs::create_dir_all(&project).unwrap();
    project
}

/// A log of the folder with one read for each of the paths, which are what its calls name in their details.
fn log_naming(folder: &Path, paths: &[&str]) -> chat::ChatLog {
    let mut log = chat::ChatLog { cwd: folder.to_string_lossy().into_owned(), ..Default::default() };
    for (ix, path) in paths.iter().enumerate() {
        let id = format!("t{ix}");
        log.apply(chat::Event::ToolBegan { id: id.clone(), title: "Read".into(), kind: "read".into(), parent: None, agent: None, args: None });
        log.apply(chat::Event::ToolEnded { id, title: "Read".into(), ok: true, details: vec![Detail::File((*path).to_string())], stopped: false });
    }
    log
}

#[test]
fn the_files_that_the_calls_named_are_not_asked_of_a_folder_that_does_not_answer() {
    let project = a_project("look-derive");
    std::fs::write(project.join("a.rs"), "x").unwrap();
    let log = log_naming(&project, &["a.rs"]);
    assert_eq!(derive_suggestions(&log).0, ["a.rs"], "the file is there, and it is offered");
    let place = place_of("suggest", &project);
    let release = hold_out(&place);
    assert!(derive_suggestions(&log).0.is_empty(), "a folder that does not answer is not known to have the file: it is not offered, and nothing waits for it");
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(derive_suggestions(&log).0, ["a.rs"], "it is offered again once the folder has answered");
}

#[test]
fn the_files_that_the_thread_worked_on_are_not_asked_of_a_folder_that_does_not_answer() {
    let project = a_project("look-recent");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(project.join("src/a.rs"), "x").unwrap();
    let named = vec!["src/a.rs".to_string(), "src/gone.rs".to_string()];
    assert_eq!(those_there_soon(named.clone(), &project), ["src/a.rs"], "the file that is there is named, and the one that is not is left out");
    let place = place_of("recent", &project);
    let release = hold_out(&place);
    assert!(those_there_soon(named.clone(), &project).is_empty(), "a folder that does not answer names no file for now, and nothing waits for it");
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(those_there_soon(named, &project), ["src/a.rs"], "its files are named again once it has answered");
}

#[test]
fn the_files_that_a_message_names_in_code_are_asked_of_a_folder_that_does_not_answer_without_waiting_for_it() {
    let project = a_project("look-chips-parse");
    std::fs::write(project.join("a.rs"), "x").unwrap();
    std::fs::write(project.join("b.rs"), "x").unwrap();
    let chip = |code: &str| super::super::file_chip::chip_of(&project, code).is_some();
    assert!(chip("a.rs") && chip("b.rs"), "the files are there, so each is a chip");
    assert!(!chip("gone.rs"), "a file that is not there is code");
    let place = place_of("chip", &project);
    let release = hold_out(&place);
    let asked = crate::stuck_disk::ASKED_HERE.with(|asked| asked.get());
    let began = std::time::Instant::now();
    assert!(!chip("a.rs") && !chip("b.rs"), "a folder that does not answer is not known to hold the files: they stay code, and nothing waits for it");
    assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_millis(500)), "the parse was held by the folder");
    assert_eq!(crate::stuck_disk::ASKED_HERE.with(|asked| asked.get()) - asked, 2, "one question for each chip, and the folder that is out is asked none of them");
    release.send(()).unwrap();
    until_back(&place);
    assert!(chip("a.rs") && chip("b.rs"), "they are chips again once the folder has answered");
}
