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
    std::fs::write(project.join("c.rs"), "x").unwrap();
    let chip = |code: &str| super::super::file_chip::chip_of(&project, code).is_some();
    assert!(chip("a.rs") && chip("b.rs"), "the files are there, so each is a chip");
    assert!(!chip("gone.rs"), "a file that is not there is code");
    let place = place_of("chip", &project);
    let release = hold_out(&place);
    let asked = crate::stuck_disk::ASKED_HERE.with(|asked| asked.get());
    let began = std::time::Instant::now();
    // MENDED to the NEW fact: a folder that does not answer is told as it said last (`files_among_as_last_said`), so the words that were chips are chips again when they are read again while it is
    // out, and not code for the time that a share takes to answer; a file that it never said anything of is not known to be there, and stays code.
    assert!(chip("a.rs") && chip("b.rs"), "a folder that does not answer is told as it said: the files that were chips are chips, and nothing waits for it");
    assert!(!chip("c.rs"), "a file that the folder never said anything of is not known to be there: it stays code");
    assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_millis(500)), "the parse was held by the folder");
    assert_eq!(crate::stuck_disk::ASKED_HERE.with(|asked| asked.get()) - asked, 3, "one question for each chip, and the folder that is out is asked none of them");
    release.send(()).unwrap();
    until_back(&place);
    assert!(chip("a.rs") && chip("b.rs") && chip("c.rs"), "they are chips again once the folder has answered");
}

#[test]
fn the_files_of_a_saved_draft_are_asked_together_and_a_folder_that_does_not_answer_puts_none_back() {
    let project = a_project("look-draft");
    std::fs::write(project.join("a.txt"), "one\ntwo\n").unwrap();
    std::fs::write(project.join("b.txt"), "three\n").unwrap();
    std::fs::create_dir_all(project.join("folder")).unwrap();
    let named: Vec<String> = ["a.txt", "b.txt", "gone.txt", "folder"].iter().map(|name| project.join(name).display().to_string()).collect();
    let asked = crate::stuck_disk::ASKED_HERE.with(|asked| asked.get());
    let weights = super::super::view_draft::draft_weights(&named);
    assert_eq!(crate::stuck_disk::ASKED_HERE.with(|asked| asked.get()) - asked, 1, "all the files are one question to the disk, and not one each");
    assert_eq!(weights.get(&named[0]).map(|(size, _)| *size), Some(8), "a file that is there has its size");
    assert!(weights.get(&named[0]).is_some_and(|(_, lines)| lines.is_some()), "and its lines, for a text that is not long");
    assert_eq!(weights.get(&named[1]).map(|(size, _)| *size), Some(6));
    // MENDED to the NEW words, not the facts: what weighs nothing is still left out of `weights`, and the draft keeps it as the card of a file that is not there (`draft_missing`), where it was put back as no chip.
    assert!(!weights.contains_key(&named[2]) && !weights.contains_key(&named[3]), "a file that is gone and a folder have no weight: they come back as cards that say they are not there");
    let place = place_of("draft", &project);
    let release = hold_out(&place);
    let began = std::time::Instant::now();
    assert!(super::super::view_draft::draft_weights(&named).is_empty(), "a folder that does not answer is not known to hold the files: none has a weight (the cards that say they are not there are asked again when a message goes), and nothing waits for it");
    assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_millis(500)), "the Thread was held by the folder");
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(super::super::view_draft::draft_weights(&named).len(), 2, "the files have their weights once it has answered");
}
