//! A checkpoint in a project that a PC has: a folder with a space and Cyrillic letters in its name, files whose names have the marks of a shell in them, a file that is read-only when an
//! Undo comes to it, and a junction in the project that leads outside it or back to its own parent. What is asked: the snapshot of a turn and Undo All put back what the agent
//! changed and take away what it made, by the names that git printed (UTF-8, unquoted), in a folder that is a repository and in one that is not (the shadow store); an Undo that cannot
//! write a file says so in words and puts the others back, with no piece of its own left in the folder; and a snapshot holds the files of the project and no file that is outside it.

use super::*;
use crate::testkit::odd::{self, AWKWARD, Odd};

/// The folder of the project, made, and a repository where `repository` says; none where there is no git. The path is the one that checkpoints name it by (`canonical`).
pub(super) fn project(odd: &Odd, repository: bool) -> Option<PathBuf> {
    let dir = odd.project();
    let said = odd::git(&dir, &["init", "-q"])?;
    assert!(said.status.success(), "{}", String::from_utf8_lossy(&said.stderr));
    if !repository {
        // A folder that is no repository: the checkpoints are kept in a store of Cursio's own.
        std::fs::remove_dir_all(dir.join(".git")).unwrap();
    }
    crate::os_fs::canonical(&dir).ok()
}

fn commit_all(dir: &Path) {
    let steps: [&[&str]; 2] = [&["add", "-A"], &["commit", "-q", "-m", "base"]];
    for args in steps {
        let said = odd::git(dir, args).expect("git");
        assert!(said.status.success(), "{args:?}: {}", String::from_utf8_lossy(&said.stderr));
    }
}

/// The paths of the tree of a commit, as git prints them with `-z`: asked of the store that holds the commit, which is the folder's own repository or the store of Cursio's that a folder with none is kept in.
#[cfg(windows)]
pub(super) fn tree_of(dir: &Path, commit: &str) -> Vec<String> {
    let repo = Repo::open_or_shadow(dir, &Limits::default()).expect("the store of the folder");
    let said = repo.git().ask(&["ls-tree", "-r", "--name-only", "-z", commit]).expect("git ls-tree");
    said.split(|byte| *byte == 0).filter(|path| !path.is_empty()).map(|path| String::from_utf8_lossy(path).into_owned()).collect()
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names
}

/// What a turn of an agent does in a project of odd names: it changes two files, takes one away and makes a new one in folders that are new.
fn a_turn(odd: &Odd, dir: &Path, repository: bool) -> (Checkpoint, Checkpoint) {
    odd.file(dir, "файл.rs", "fn main() {}\n");
    odd.awkward(dir, "awkward, before\n");
    odd.file(dir, "README.md", "readme, before\n");
    let folder = dir.join("папка с пробелом");
    std::fs::create_dir_all(&folder).unwrap();
    odd.file(&folder, "вложенный [1].txt", "nested, before\n");
    if repository {
        commit_all(dir);
    }
    let start = snapshot(dir, "s", "1-start").unwrap();
    odd.file(dir, "файл.rs", "fn main() { println!(\"привет\"); }\n");
    odd.awkward(dir, "awkward, after\n");
    std::fs::remove_file(folder.join("вложенный [1].txt")).unwrap();
    std::fs::remove_file(dir.join("README.md")).unwrap();
    let made = dir.join("новая папка").join("глубже");
    std::fs::create_dir_all(&made).unwrap();
    odd.file(&made, "новый #3 & 4.txt", "made\n");
    let end = snapshot(dir, "s", "1-end").unwrap();
    (start, end)
}

fn the_turn_is_taken_back_by_name(repository: bool, name: &str) {
    let odd = Odd::new(name);
    let Some(dir) = project(&odd, repository) else { return };
    let (start, end) = a_turn(&odd, &dir, repository);
    let changes: Vec<String> = turn_diff(&dir, &start.commit, &end.commit).unwrap().iter().map(|change| format!("{} {}", change.kind.letter(), change.path)).collect();
    let expected: Vec<String> = [
        format!("M {AWKWARD}"),
        "D README.md".to_string(),
        "D папка с пробелом/вложенный [1].txt".to_string(),
        "M файл.rs".to_string(),
        "A новая папка/глубже/новый #3 & 4.txt".to_string(),
    ]
    .into();
    assert_eq!(sorted(changes), sorted(expected), "what the turn did, by the names git printed");
    // Undo All: the files are as they were, the new one and the folders that only it was in are gone.
    let report = undo(&dir, &start, &end, &[]).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    assert_eq!(sorted(report.restored.clone()), sorted(vec![AWKWARD.to_string(), "README.md".to_string(), "папка с пробелом/вложенный [1].txt".to_string(), "файл.rs".to_string()]));
    assert_eq!(report.deleted, ["новая папка/глубже/новый #3 & 4.txt"]);
    assert_eq!(std::fs::read_to_string(dir.join(AWKWARD)).unwrap(), "awkward, before\n");
    assert_eq!(std::fs::read_to_string(dir.join("README.md")).unwrap(), "readme, before\n");
    assert_eq!(std::fs::read_to_string(dir.join("папка с пробелом").join("вложенный [1].txt")).unwrap(), "nested, before\n");
    assert_eq!(std::fs::read_to_string(dir.join("файл.rs")).unwrap(), "fn main() {}\n");
    assert!(!dir.join("новая папка").exists(), "the folders that the agent made are gone with its file");
    assert_eq!(tree_now(&dir).unwrap(), start.tree, "the folder is, file for file, what it was at the start");
    // Nothing of the undo is left in the folder.
    let left: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.starts_with(".cursio-undo")).collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn a_turn_in_a_repository_with_cyrillic_letters_a_space_and_the_marks_of_a_shell_in_the_names_is_kept_and_taken_back_by_name() {
    the_turn_is_taken_back_by_name(true, "checkpoint-names-repository");
}

#[test]
fn a_turn_in_a_folder_that_is_no_repository_with_such_names_is_kept_in_the_store_and_taken_back_by_name() {
    the_turn_is_taken_back_by_name(false, "checkpoint-names-store");
}

#[test]
fn an_undo_that_comes_to_a_file_that_is_read_only_says_so_in_words_and_puts_the_others_back() {
    let odd = Odd::new("checkpoint-read-only");
    let Some(dir) = project(&odd, true) else { return };
    odd.file(&dir, "a.txt", "a, before\n");
    odd.file(&dir, "b.txt", "b, before\n");
    commit_all(&dir);
    let start = snapshot(&dir, "s", "1-start").unwrap();
    odd.file(&dir, "a.txt", "a, agent\n");
    odd.file(&dir, "b.txt", "b, agent\n");
    let end = snapshot(&dir, "s", "1-end").unwrap();
    // A tool of the person's marks the file read-only after the turn.
    odd.mark(&dir.join("a.txt"));
    let report = undo(&dir, &start, &end, &[]).unwrap();
    if cfg!(windows) {
        // A Windows will not put a file over one that is read-only; a Unix asks the folder and not the file.
        assert_eq!(report.restored, ["b.txt"]);
        assert_eq!(report.skipped, [Skipped { path: "a.txt".into(), why: Why::Failed("it is marked read-only".into()) }]);
        assert_eq!(report.skipped[0].why.words(), "could not be written: it is marked read-only");
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "a, agent\n", "a file that was not put back is as it was");
    } else {
        assert_eq!(sorted(report.restored.clone()), ["a.txt", "b.txt"]);
        assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    }
    assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), "b, before\n");
    let left: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.starts_with(".cursio-undo")).collect();
    assert!(left.is_empty(), "no piece of the undo is left beside the file: {left:?}");
}

#[cfg(windows)]
#[test]
fn an_undo_that_comes_to_a_file_that_another_program_holds_says_so_in_words_and_puts_the_others_back() {
    let odd = Odd::new("checkpoint-held");
    let Some(dir) = project(&odd, true) else { return };
    odd.file(&dir, "a.txt", "a, before\n");
    odd.file(&dir, "b.txt", "b, before\n");
    commit_all(&dir);
    let start = snapshot(&dir, "s", "1-start").unwrap();
    odd.file(&dir, "a.txt", "a, agent\n");
    odd.file(&dir, "b.txt", "b, agent\n");
    let end = snapshot(&dir, "s", "1-end").unwrap();
    // A program of the person's holds the file open, as an editor that locks its file does: it may be read and written, and not renamed or taken away.
    let held = odd::hold(&dir.join("a.txt"));
    let report = undo(&dir, &start, &end, &[]).unwrap();
    println!("restored {:?}, skipped {:?}", report.restored, report.skipped.iter().map(|skipped| (skipped.path.clone(), skipped.why.words())).collect::<Vec<_>>());
    assert_eq!(report.restored, ["b.txt"]);
    assert_eq!(report.skipped.len(), 1, "{:?}", report.skipped);
    assert_eq!(report.skipped[0].path, "a.txt");
    let words = report.skipped[0].why.words();
    assert!(words.contains("could not be written") && !words.contains("os error"), "{words}");
    drop(held);
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "a, agent\n", "a file that was not put back is as it was");
    assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), "b, before\n");
    let left: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.starts_with(".cursio-undo")).collect();
    assert!(left.is_empty(), "no piece of the undo is left beside the file: {left:?}");
}