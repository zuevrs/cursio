//! What tells a project from another that is called alike in the first line of a banner (`address::place_of`): the computer and the folder above the project, and what is kept of
//! each where the line has no room for both. These read identity and order, never how a word looks: two projects of one name are told apart whatever their folders and the
//! computer are called, and a cut never tears a letter.

use super::address::*;
use unicode_segmentation::UnicodeSegmentation;

fn before(line: &str, first: &str, second: &str) -> bool {
    matches!((line.find(first), line.find(second)), (Some(at), Some(later)) if at < later)
}

/// The place that each of the projects of one name says, in the order of `folders`: the window asks for each with its own folder first and then the folders of the others
/// (`Workspace::banner_lead_among`).
fn places(computer: Option<&str>, folders: &[&str]) -> Vec<String> {
    (0..folders.len())
        .map(|own| {
            let mut told: Vec<String> = vec![folders[own].to_string()];
            told.extend(folders.iter().enumerate().filter(|(at, _)| *at != own).map(|(_, folder)| folder.to_string()));
            place_of(computer, &told).expect("a place is said")
        })
        .collect()
}

fn all_differ(said: &[String]) -> bool {
    (0..said.len()).all(|at| (at + 1..said.len()).all(|other| said[at] != said[other]))
}

fn within_the_place(said: &[String]) -> bool {
    said.iter().all(|place| place.chars().count() <= PLACE_LETTERS)
}

const COMPUTERS: [Option<&str>; 3] = [None, Some("devbox"), Some("agent-window-test")];

#[test]
fn a_computer_and_a_folder_that_fit_together_are_both_said_whole_and_a_project_with_no_folder_says_the_computer_alone() {
    let said = places(Some("devbox"), &["work", "oss"]);
    assert!(before(&said[0], "devbox", "work") && before(&said[1], "devbox", "oss"), "{said:?}");
    assert!(all_differ(&said) && within_the_place(&said), "{said:?}");
    let own_name = place_of(Some("devbox"), &[String::new(), "work".to_string()]);
    assert_eq!(own_name.as_deref(), Some("devbox"), "the first of the folders is the project's own: where it has none, it has no twin to be told from");
}

#[test]
fn a_computer_that_is_too_long_gives_way_to_the_folder_that_tells_the_twins_apart() {
    // The computer of the window tests of a banner: its name alone is as long as the whole place.
    let said = places(Some("agent-window-test"), &["work", "oss"]);
    assert!(said[0].contains("work") && said[1].contains("oss"), "{said:?}");
    assert!(all_differ(&said) && within_the_place(&said), "{said:?}");
    for place in &said {
        assert!(place.starts_with("ag"), "the computer is still named by its start: {place}");
    }
}

#[test]
fn folders_that_begin_with_the_same_long_run_are_told_apart_by_what_ends_them() {
    for computer in COMPUTERS {
        let said = places(computer, &["acme-corporation-eu", "acme-corporation-us"]);
        assert!(said[0].ends_with("-eu") && said[1].ends_with("-us"), "{computer:?}: {said:?}");
        assert!(all_differ(&said) && within_the_place(&said), "{computer:?}: {said:?}");
    }
}

#[test]
fn a_start_that_already_tells_the_twins_apart_is_cut_as_it_always_was() {
    let folders = ["alpha-long-folder-name", "beta-long-folder-name"];
    let said = places(None, &folders);
    for (place, folder) in said.iter().zip(folders) {
        assert_eq!(*place, crate::notify_verb::plain(folder, PLACE_LETTERS), "the start and an ellipsis, as the whole place was cut before");
    }
}

#[test]
fn where_no_cut_can_tell_the_twins_apart_the_start_is_what_is_said_as_it_always_was() {
    // Alike at both ends and for as long as the room goes: only the middle differs.
    let (one, other) = (format!("{}-x-{}", "a".repeat(20), "b".repeat(20)), format!("{}-y-{}", "a".repeat(20), "b".repeat(20)));
    let said = places(None, &[one.as_str(), other.as_str()]);
    assert_eq!(said[0], crate::notify_verb::plain(&one, PLACE_LETTERS));
    assert_eq!(said[1], crate::notify_verb::plain(&other, PLACE_LETTERS));
}

#[test]
fn three_twins_are_told_apart_whichever_of_them_the_line_is_for() {
    let said = places(Some("devbox-eu-west-1"), &["acme-corporation-eu", "acme-corporation-us", "beta-corporation-eu"]);
    assert!(all_differ(&said) && within_the_place(&said), "{said:?}");
}

#[test]
fn a_cut_tears_no_letter_and_is_never_over_the_room() {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    for run in ["\u{436}".repeat(30), "e\u{301}".repeat(30), family.repeat(5)] {
        let (one, other) = (format!("{run}a"), format!("{run}b"));
        for computer in COMPUTERS {
            let said = places(computer, &[one.as_str(), other.as_str()]);
            assert!(all_differ(&said) && within_the_place(&said), "{computer:?}: {said:?}");
        }
        // With nothing before it the place is the folder, and each of its clusters is one that the folder has: a family, a flag or a letter with its accent is whole or not there.
        let whole: Vec<&str> = run.graphemes(true).collect();
        for place in places(None, &[one.as_str(), other.as_str()]) {
            for cluster in place.graphemes(true) {
                assert!(matches!(cluster, "\u{2026}" | "a" | "b") || whole.contains(&cluster), "a cluster that the folder has not: {cluster:?} in {place:?}");
            }
        }
    }
}
