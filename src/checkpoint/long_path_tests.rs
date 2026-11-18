//! A checkpoint in a project that holds a path of more than 259 letters, as a `node_modules` that is not left out of the project holds: on a computer that has not turned
//! `LongPathsEnabled` on, and whose git has not been told `core.longpaths`. What is asked: where git takes the path, the turn is kept whole and Undo All puts the file back and takes
//! the one that the agent made away; where it does not, the file is as the agent left it (never lost, never half written) and the files that git can name are put back all the same.

use super::odd_names_tests::{project, tree_of};
use super::*;
use crate::testkit::odd::{self, Odd};

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names
}

#[test]
fn a_turn_in_a_project_with_a_path_of_more_than_259_letters_is_kept_and_taken_back_or_the_file_is_left_as_the_agent_made_it() {
    for repository in [true, false] {
        let odd = Odd::new("checkpoint-long");
        let Some(dir) = project(&odd, repository) else { return };
        // Git as it is on a computer whose owner never turned `core.longpaths` on: a test reads no setting of its person's, and a repository or a store says so itself.
        let store = Repo::open_or_shadow(&dir, &Limits::default()).expect("the store of the folder");
        store.git().ask(&["config", "core.longpaths", "false"]).expect("git config");
        odd.file(&dir, "short.txt", "short, before\n");
        if repository {
            for args in [&["add", "short.txt"][..], &["commit", "-q", "-m", "base"]] {
                let said = odd::git(&dir, args).expect("git");
                assert!(said.status.success(), "{args:?}: {}", String::from_utf8_lossy(&said.stderr));
            }
        }
        let deep = odd.deep_in(&dir, 290);
        let deep_file = odd.file(&deep, "deep.txt", "deep, before\n");
        assert!(deep_file.to_string_lossy().chars().count() > 259, "{deep_file:?}");
        let relative = |name: &str| deep.join(name).strip_prefix(&dir).unwrap().to_string_lossy().replace('\\', "/");
        let (deep_name, new_name) = (relative("deep.txt"), relative("new.txt"));

        let start = snapshot(&dir, "s", "1-start").unwrap();
        let kept = tree_of(&dir, &start.commit).contains(&deep_name);
        println!("repository {repository}: git takes the path of {} letters: {kept}; the start says {:?}", deep_file.to_string_lossy().chars().count(), start.notes);
        odd.file(&dir, "short.txt", "short, agent\n");
        odd.file(&deep, "deep.txt", "deep, agent\n");
        odd.file(&deep, "new.txt", "new, agent\n");
        let end = snapshot(&dir, "s", "1-end").unwrap();
        let changes: Vec<String> = turn_diff(&dir, &start.commit, &end.commit).unwrap().iter().map(|change| format!("{} {}", change.kind.letter(), change.path)).collect();
        let report = undo(&dir, &start, &end, &[]).unwrap();

        assert_eq!(std::fs::read_to_string(dir.join("short.txt")).unwrap(), "short, before\n", "the file that git names plainly is put back (repository: {repository})");
        if kept {
            let expected = vec![format!("M {deep_name}"), format!("A {new_name}"), "M short.txt".to_string()];
            assert_eq!(sorted(changes), sorted(expected), "what the turn did (repository: {repository})");
            assert_eq!(sorted(report.restored.clone()), sorted(vec![deep_name.clone(), "short.txt".to_string()]), "repository: {repository}");
            assert_eq!(report.deleted, std::slice::from_ref(&new_name), "repository: {repository}");
            assert!(report.skipped.is_empty(), "{:?}", report.skipped);
            assert_eq!(std::fs::read_to_string(&deep_file).unwrap(), "deep, before\n");
            assert!(!deep.join("new.txt").exists(), "the file that the agent made at the long path is taken away");
        } else {
            let now = std::fs::read_to_string(&deep_file).unwrap();
            assert!(now == "deep, agent\n" || now == "deep, before\n", "a file that was not kept is as the agent left it and is never half written: {now:?}");
        }
        let left: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.starts_with(".cursio-undo")).collect();
        assert!(left.is_empty(), "no piece of the undo is left beside the file: {left:?}");
    }
}
