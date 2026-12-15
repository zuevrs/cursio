//! The paths that a call of git is given, in the groups that a command line of the system can hold (`specs`): Windows starts a program with 32,767 letters of command
//! line at the most, and a group made for the hundred thousand bytes that a Unix takes cannot be started there, so that a change of some hundreds of files could
//! not be staged, unstaged or thrown away from the window. A throwaway repository, as the tests of `gitops` use; nothing here reaches a network.

use super::tests::Place;
use super::{STANDING, discard, specs, stage, unstage};

/// What the system takes as the command line of a program, in letters: Windows has 32,767 with the end of the line among them, and a Unix about a megabyte.
const TAKES: usize = if cfg!(windows) { 32_766 } else { 1_000_000 };

/// How many files a change has, when its paths come to more than a Windows command line holds (the paths below are 62 letters each) and to less than one group of a Unix.
const FILES: usize = 800;

/// The folder that the long names are in.
const FOLDER: &str = "some/deep/folder/with/a/long/path/";

/// Names of the sizes that a project has: deep folders and short ones, and names with a space in them, which a command line puts in quotes.
fn mixed_names(count: usize) -> Vec<String> {
    (0..count)
        .map(|number| match number % 3 {
            0 => format!("{FOLDER}file-{number:05}.txt"),
            1 => format!("src/a b/c {number}.rs"),
            _ => format!("f{number}"),
        })
        .collect()
}

fn long_names(count: usize) -> Vec<String> {
    (0..count).map(|number| format!("{FOLDER}file-{number:05}.txt")).collect()
}

#[test]
fn every_group_of_paths_makes_a_command_line_that_the_system_can_start_with_the_longest_call_that_takes_one() {
    // The longest of the calls that take a group: the commit of chosen paths, with what stands before them (what every call of git has stands there too, and is taken from where it is
    // made, so that a setting that is added to it is counted here at once).
    let before: Vec<&str> =
        STANDING.iter().copied().chain(["-c", "user.useConfigOnly=true", "commit", "--cleanup=whitespace", "-F", "-", "--only", "--"]).collect();
    for count in [1, 200, 4_000, 20_000] {
        let paths = mixed_names(count);
        let groups = specs(&paths).unwrap();
        assert_eq!(groups.concat().len(), count, "every path of {count} is in a group");
        for group in &groups {
            let words: Vec<String> = before.iter().map(|word| word.to_string()).chain(group.iter().cloned()).collect();
            let line = crate::os_conpty::command_line(r"C:\Program Files\Git\cmd\git.exe", &words);
            let letters = line.encode_utf16().count();
            assert!(letters <= TAKES, "a group of {} paths makes a line of {letters} letters, and the system takes {TAKES}", group.len());
        }
    }
}

#[test]
fn hundreds_of_files_are_staged_and_unstaged_in_calls_that_git_can_be_started_with() {
    let Some(place) = Place::new("long_lists_stage") else { return };
    let repo = place.repo("r");
    place.write(&repo, "first.txt", "one\n");
    place.save(&repo, "Start");
    let paths = long_names(FILES);
    for path in &paths {
        place.write(&repo, path, "one\n");
    }
    stage(&repo, &paths).expect("the paths of the files are staged");
    assert_eq!(place.git(&repo, &["diff", "--cached", "--name-only"]).lines().count(), FILES, "every file is staged");
    unstage(&repo, &paths).expect("the paths of the files are unstaged");
    assert_eq!(place.git(&repo, &["diff", "--cached", "--name-only"]).lines().count(), 0, "none of them is staged any more");
}

#[test]
fn a_folder_of_hundreds_of_files_that_changed_or_are_new_is_thrown_away_in_calls_that_git_can_be_started_with() {
    let Some(place) = Place::new("long_lists_discard") else { return };
    let repo = place.repo("r");
    let paths = long_names(FILES);
    for path in &paths {
        place.write(&repo, path, "one\n");
    }
    place.save(&repo, "Start");
    for path in &paths {
        place.write(&repo, path, "two\n");
    }
    discard(&repo, &[FOLDER.to_string()], true).expect("the changes of the folder are thrown away");
    assert_eq!(place.git(&repo, &["status", "--porcelain"]), "", "no file is changed any more");
    // The new files of a folder that holds files of the project too are listed one by one, and are thrown away the same way.
    for number in 0..FILES {
        place.write(&repo, &format!("{FOLDER}new-{number:05}.txt"), "new\n");
    }
    discard(&repo, &[FOLDER.to_string()], true).expect("the new files of the folder are thrown away");
    assert_eq!(place.git(&repo, &["status", "--porcelain"]), "", "none of the new files is left");
}
