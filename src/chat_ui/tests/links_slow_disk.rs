//! What the Thread asks of a folder that is slow and not silent, to know which of the files that its words name are there: the files that its calls named (the chips over the field) and the files that its
//! answers name in code (the chips in the words). A share that answers in a fraction of a second was waited for a blink at each folder of it, at every frame and every parse, and never heard: what it said
//! after the blink was thrown away. The stand-in for it is `slow_disk`: every question under a folder takes its time to come back, and the folder is a real one that could be read at once. What a look waited
//! for the disk is read from `WAITED_HERE`; the look that was made before is made again by hand (`within` at a blink, for the folder of each file) beside the one that is made now, for the number to be read against.

use super::super::file_chip::chip_of;
use super::*;
use crate::chat::Detail;
use crate::stuck_disk::{ASKED_HERE, PATIENCE, place_of, within};
use crate::testkit::stuck_disk::{ASKED_LATE_HERE, PATIENCE_QUICK, QUICK_HERE, WAITED_HERE, WAITED_LATE_HERE, slow_disk, until_said};
use std::time::{Duration, Instant};

/// How long the thread that runs this test has waited for folders so far, whoever asked them.
fn waited() -> Duration {
    WAITED_HERE.with(std::cell::Cell::get)
}

/// How many questions the thread that runs this test has asked of folders so far, whoever asked them (`within` counts a question that was turned away too).
fn asked() -> usize {
    ASKED_HERE.with(std::cell::Cell::get)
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

/// A project of this test's own with `folders` folders under it that hold `per` files each, named `d0/f0.rs`, and the names of the files.
fn a_project_of(name: &str, folders: usize, per: usize) -> (PathBuf, Vec<String>) {
    let project = crate::testkit::scratch::fresh_project(name);
    let mut named = Vec::new();
    for folder in 0..folders {
        std::fs::create_dir_all(project.join(format!("d{folder}"))).unwrap();
        for file in 0..per {
            let path = format!("d{folder}/f{file}.rs");
            std::fs::write(project.join(&path), "x").unwrap();
            named.push(path);
        }
    }
    (project, named)
}

#[test]
fn the_files_that_the_calls_named_on_a_slow_share_cost_one_moment_and_not_a_blink_for_each_folder_and_are_offered_once_it_has_said() {
    let (project, named) = a_project_of("links-slow-derive", 6, 1);
    let refs: Vec<&str> = named.iter().map(String::as_str).collect();
    let log = log_naming(&project, &refs);
    QUICK_HERE.with(|quick| quick.set(PATIENCE_QUICK));
    let slow = slow_disk(&project, Duration::from_millis(500));
    // How it was: each file asked of the folder that holds it, a blink for each of the folders, and the answer of a share that takes longer was not heard.
    let (began, wall) = (waited(), Instant::now());
    for name in &named {
        let whole = project.join(name);
        let place = place_of("links-slow-before", whole.parent().unwrap());
        let _ = within(&place, PATIENCE, move || whole.is_file());
    }
    let (before, before_wall) = (waited() - began, wall.elapsed());
    // The places of the agents are read once on a thread (`own_files`), and not by the look that is measured.
    let _ = crate::vendors::own_files::is_agents_own_by_words("warm.rs", "");
    let (began, wall, (all_asked, late_asked)) = (waited(), Instant::now(), (asked(), ASKED_LATE_HERE.with(std::cell::Cell::get)));
    let (files, _) = derive_suggestions(&log);
    let (now, now_wall) = (waited() - began, wall.elapsed());
    let (all_asked, late_asked) = (asked() - all_asked, ASKED_LATE_HERE.with(std::cell::Cell::get) - late_asked);
    eprintln!(
        "slow share, {} folders: the look as it was waited {before:?} ({before_wall:?} on the clock), the look now waited {now:?} ({now_wall:?}) and asked {late_asked} question of {all_asked} that it made",
        named.len()
    );
    assert!(before >= PATIENCE * 5, "the look as it was waits a blink for each of the folders that does not answer: {before:?}");
    assert!(files.is_empty(), "no folder had answered in the moment: none is known to hold a file");
    assert!(
        now < crate::testkit::slack_below(PATIENCE, before),
        "the look waited {now:?} for six folders of a share that answers in half a second: it waits one moment for all of them ({PATIENCE_QUICK:?}), and a blink is more than that"
    );
    assert_eq!((late_asked, all_asked), (1, 1), "one question for the folder of the Thread, and no other look at the disk: the agent's own files are told by their words");
    until_said("suggest", &project, 1);
    let (late_asked, waited_late) = (ASKED_LATE_HERE.with(std::cell::Cell::get), WAITED_LATE_HERE.with(std::cell::Cell::get));
    let (files, _) = derive_suggestions(&log);
    assert_eq!(files, ["d5/f0.rs", "d4/f0.rs", "d3/f0.rs"], "what the share said after the moment is offered by the next look, newest call first");
    assert_eq!(ASKED_LATE_HERE.with(std::cell::Cell::get), late_asked, "and while it is fresh the share is not asked again");
    assert_eq!(WAITED_LATE_HERE.with(std::cell::Cell::get), waited_late, "and nothing is waited for");
    drop(slow);
}

#[test]
fn the_chips_of_a_message_that_names_many_files_on_a_slow_share_are_code_for_one_moment_and_all_of_them_chips_after_two_round_trips() {
    let (project, named) = a_project_of("links-slow-chips", 6, 2);
    QUICK_HERE.with(|quick| quick.set(PATIENCE_QUICK));
    let slow = slow_disk(&project, Duration::from_millis(300));
    let chips = |project: &Path| named.iter().filter(|name| chip_of(project, name).is_some()).count();
    let began = waited();
    let first = chips(&project);
    let took = waited() - began;
    eprintln!("slow share, {} files in six folders: the words were read in {took:?} of waiting, with {first} chips", named.len());
    assert_eq!(first, 0, "no folder had answered in the moment: the words stay code");
    assert!(took < crate::testkit::slack_below(PATIENCE, Duration::from_millis(300)), "the folder that is out holds the first look one moment, and the others are turned away at once: {took:?}");
    until_said("chip", &project, 1);
    let second = chips(&project);
    assert!(second >= 1, "what the share said after the moment is told to the words that are read again");
    until_said("chip", &project, 2);
    assert_eq!(chips(&project), named.len(), "what was turned away went in the second question, and all of the chips are there after it: two round trips, and not one for each file");
    drop(slow);
}

#[test]
fn a_share_that_answers_each_look_a_little_late_holds_the_reading_of_many_chips_one_moment_in_all_and_not_a_moment_for_each() {
    let (project, named) = a_project_of("links-slow-burst", 1, 40);
    QUICK_HERE.with(|quick| quick.set(PATIENCE_QUICK));
    let slow = slow_disk(&project, Duration::from_millis(8));
    // How it was: each chip asked by itself and waited for, and every answer in time: the blinks are not spent, and forty of them are forty times 8 ms.
    let began = waited();
    for name in &named {
        let asked = project.join(name);
        let place = place_of("links-burst-before", asked.parent().unwrap());
        let _ = within(&place, PATIENCE, move || asked.is_file());
    }
    let before = waited() - began;
    let chips = |project: &Path| named.iter().filter(|name| chip_of(project, name).is_some()).count();
    let began = waited();
    let first = chips(&project);
    let now = waited() - began;
    eprintln!("share that answers each look in 8 ms, {} chips: as it was {before:?} of waiting, now {now:?}, {first} of them chips at once", named.len());
    assert!(before >= PATIENCE * 2, "the look as it was waits for each of the forty looks, which are each in time: {before:?}");
    assert!(
        now < crate::testkit::slack_below(PATIENCE, before),
        "the looks at one folder are waited for one moment between them ({PATIENCE_QUICK:?}), and not for each of them: {now:?}"
    );
    until_said("chip", &project, 1);
    assert!(chips(&project) >= first, "what was said after the moment is told to the words that are read again: nothing that was a chip is code");
    until_said("chip", &project, 2);
    assert_eq!(chips(&project), named.len(), "and all of them are chips after what was turned away has been asked in one question");
    drop(slow);
}

#[test]
fn a_path_that_no_folder_of_the_thread_holds_is_not_asked_of_the_disk() {
    let (project, _) = a_project_of("links-slow-none", 1, 1);
    let asked = ASKED_HERE.with(|asked| asked.get());
    assert!(chip_of(&project, "/etc/hosts.txt").is_none(), "a file that is not below the folder is no chip");
    assert!(chip_of(&project, "../outside.rs").is_none(), "nor is one that leaves it");
    assert_eq!(super::super::cards::files_there(&["d0/f0.rs", " "], None), [false, false], "with no folder that is whole there is no file that a name stands for");
    assert_eq!(ASKED_HERE.with(|asked| asked.get()), asked, "and none of them was asked of the disk");
}
