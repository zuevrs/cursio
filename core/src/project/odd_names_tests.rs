//! A project whose folder and files have the names of a person's PC (a space and Cyrillic letters in the folder, the marks of a shell in a file's name) and, on Windows, a junction in it
//! that leads out of the project or back to a folder above it. What an agent is told of the project (`files_of`, which `cursio project files` lists and a search finds in) must hold the
//! files of the project by their own names, each of them a file that `read` takes, and no file of another folder; and the folder that the Files panel lists (`disk::list`) holds a junction
//! as a row that is not a folder to open, so that the tree is never walked round a link.

use super::*;
use crate::testkit::odd::{self, AWKWARD, Odd};
#[cfg(windows)]
use std::time::{Duration, Instant};

/// The files that are made in a project, by their paths from its root.
const NAMES: [&str; 6] = ["a.txt", "src/lib.rs", AWKWARD, "Файл с пробелом.txt", "папка с пробелом/вложенный файл.md", "q'uote & amp.txt"];

/// The project folder of `odd`, made a repository with `names` in it (committed where `commit`), by the path that a project is named by; none where there is no git.
fn repository(odd: &Odd, names: &[&str], commit: bool) -> Option<PathBuf> {
    let project = odd.project();
    let said = odd::git(&project, &["init", "-q"])?;
    assert!(said.status.success(), "{}", String::from_utf8_lossy(&said.stderr));
    for name in names {
        let file = project.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, format!("{name}\n")).unwrap();
    }
    if commit {
        let steps: [&[&str]; 2] = [&["add", "-A"], &["commit", "-q", "-m", "first"]];
        for args in steps {
            let said = odd::git(&project, args)?;
            assert!(said.status.success(), "{args:?}: {}", String::from_utf8_lossy(&said.stderr));
        }
    }
    crate::os_fs::canonical(&project).ok()
}

fn sorted(names: &[&str]) -> Vec<String> {
    let mut names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
    names.sort_unstable();
    names
}

/// What `read` says of each file that was listed: the words of a refusal, or nothing where it is read.
pub(super) fn unreadable(project: &Path, files: &[String]) -> Vec<String> {
    files.iter().filter_map(|name| inside(project, name).and_then(|real| page(&real, None, None, READ_MOST)).err().map(|why| format!("{name}: {why}"))).collect()
}

#[test]
fn the_files_of_a_repository_with_odd_names_are_listed_by_those_names_new_or_committed_and_each_is_read() {
    for commit in [false, true] {
        let odd = Odd::new("project-names");
        let Some(project) = repository(&odd, &NAMES, commit) else { return };
        let files = files_of(&project);
        assert_eq!(files, sorted(&NAMES), "committed: {commit}");
        assert!(unreadable(&project, &files).is_empty(), "{:?}", unreadable(&project, &files));
        for name in &files {
            let read = page(&inside(&project, name).unwrap(), None, None, READ_MOST).unwrap();
            assert_eq!(read.text, format!("{name}\n"), "{name} is read as it was written");
        }
        // A search by a part of a name finds the file by it, in either case of the letters.
        let found: Vec<&str> = search(&files, "ПРОБЕЛОМ").into_iter().map(String::as_str).collect();
        assert_eq!(found, ["Файл с пробелом.txt", "папка с пробелом/вложенный файл.md"], "committed: {commit}");
    }
}

#[test]
fn a_folder_that_is_no_repository_is_walked_by_the_same_names() {
    let odd = Odd::new("project-walk");
    let project = odd.project();
    for name in NAMES {
        let file = project.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "x\n").unwrap();
    }
    let project = crate::os_fs::canonical(&project).unwrap();
    assert!(!project.join(".git").exists());
    assert_eq!(files_of(&project), sorted(&NAMES));
}

/// Where a link can be made: the files that a project has, and a link that leads out of it and one that leads back to its own parent, both in the project, made after the commit.
/// None where no link can be made (a test says so).
#[cfg(windows)]
pub(super) fn with_links(odd: &Odd, committed: bool) -> Option<(PathBuf, PathBuf)> {
    let project = if committed {
        repository(odd, &["a.txt", "src/lib.rs"], true)?
    } else {
        let project = odd.project();
        odd.file(&project, "a.txt", "a.txt\n");
        std::fs::create_dir_all(project.join("src")).unwrap();
        odd.file(&project.join("src"), "lib.rs", "src/lib.rs\n");
        crate::os_fs::canonical(&project).unwrap()
    };
    let (_, outside) = odd.link_to_outside(&project)?;
    odd.link_to_parent(&project)?;
    Some((project, outside))
}

#[cfg(windows)]
#[test]
fn a_junction_in_a_folder_that_is_no_repository_is_not_walked_either() {
    let odd = Odd::new("project-walk-junctions");
    let Some((project, outside)) = with_links(&odd, false) else { return };
    let began = Instant::now();
    let files = files_of(&project);
    assert_eq!(files, ["a.txt", "src/lib.rs"], "the walk does not go into a link");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(30)));
    assert!(outside.join("outside.txt").is_file());
}

#[cfg(windows)]
#[test]
fn a_junction_to_a_folder_of_the_project_is_no_file_of_it_and_is_read_as_the_folder_it_is() {
    for committed in [false, true] {
        let odd = Odd::new("project-inner-link");
        let Some(project) = repository(&odd, &["папка с пробелом/a.md"], committed) else { return };
        if !odd.link(&project.join("папка с пробелом"), &project.join("docs-link")) {
            return;
        }
        assert_eq!(files_of(&project), ["папка с пробелом/a.md"], "the files of a folder are listed under the folder, and not again under a link to it (committed: {committed})");
        // The agent that asks to read the link is told what it is, and is not given the folder's files as the link's.
        let real = inside(&project, "docs-link").expect("a link to a folder of the project is inside it");
        let words = page(&real, None, None, READ_MOST).expect_err("a folder is not read as a file");
        assert_eq!(words, "it is a folder, not a file: list it instead");
    }
}

#[test]
fn a_file_at_a_path_of_more_than_259_letters_is_listed_found_and_read_as_any_other_new_or_committed_and_in_a_folder_that_is_no_repository() {
    for kind in ["no repository", "new", "committed"] {
        let odd = Odd::new("project-long");
        let project = odd.project();
        let deep = odd.deep_in(&project, 290);
        odd.file(&project, "short.txt", "short\n");
        let deep_file = odd.file(&deep, "deep.txt", "deep\n");
        assert!(deep_file.to_string_lossy().chars().count() > 259, "{deep_file:?}");
        let name = deep_file.strip_prefix(&project).unwrap().to_string_lossy().replace('\\', "/");
        if kind != "no repository" {
            let steps: Vec<&[&str]> = if kind == "new" { vec![&["init", "-q"]] } else { vec![&["init", "-q"], &["add", "-A"], &["commit", "-q", "-m", "first"]] };
            for args in steps {
                let Some(said) = odd::git(&project, args) else { return };
                if !said.status.success() {
                    println!("SKIPPED: this git does not take a path of 290 letters: {}", String::from_utf8_lossy(&said.stderr));
                    return;
                }
            }
        }
        let project = crate::os_fs::canonical(&project).unwrap();
        let files = files_of(&project);
        assert_eq!(files, sorted(&[name.as_str(), "short.txt"]), "{kind}: the file at the long path is a file of the project by its path from the root");
        let real = inside(&project, &name).unwrap_or_else(|why| panic!("{kind}: a file of the project at a long path is read: {why}"));
        assert_eq!(listed_path(&project, &real), name, "{kind}: the path as the listing writes it is from the root, with `/`");
        let read = page(&real, None, None, READ_MOST).unwrap();
        assert_eq!(read.text, "deep\n", "{kind}");
        assert_eq!(search(&files, "DEEP.txt").into_iter().map(String::as_str).collect::<Vec<_>>(), [name.as_str()], "{kind}");
        let listed: Vec<String> = crate::disk::list(&deep).entries.iter().map(|entry| entry.name.clone()).collect();
        assert_eq!(listed, ["deep.txt"], "{kind}: the Files panel lists the folder at the long path");
    }
}

#[test]
fn the_files_panel_lists_a_folder_by_the_names_in_it_and_a_link_in_it_is_a_row_that_is_not_a_folder() {
    let odd = Odd::new("project-list");
    let project = odd.project();
    odd.awkward(&project, "x\n");
    odd.file(&project, "Файл.txt", "x\n");
    std::fs::create_dir_all(project.join("папка с пробелом").join("вложенная")).unwrap();
    odd.file(&project.join("папка с пробелом"), "внутри.txt", "x\n");
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut links: Vec<String> = Vec::new();
    #[cfg(windows)]
    {
        links.extend(odd.link_to_outside(&project).map(|_| "to-outside".to_string()));
        links.extend(odd.link_to_parent(&project).map(|_| "to-parent".to_string()));
    }
    let listing = crate::disk::list(&project);
    let rows: Vec<(String, bool)> = listing.entries.iter().map(|entry| (entry.name.clone(), entry.dir)).collect();
    assert_eq!(listing.more, 0);
    assert_eq!(rows.len(), 3 + links.len(), "only what is in the folder is listed, and nothing of what a link leads to: {rows:?}");
    // MENDED to the new fact (`disk::link_in`): a link that leads to a folder that is none of those above this one is a row of a folder that opens, and one that leads to a folder above
    // (which would go round for ever) is a row that is no folder. A Unix makes no link here, so there the folder with the space is the one folder; on a PC the link that leads out comes with it.
    let opens = |name: &str| name == "to-outside";
    let folders = 1 + links.iter().filter(|name| opens(name.as_str())).count();
    assert!(rows[..folders].iter().all(|row| row.1) && rows[folders..].iter().all(|row| !row.1), "the folders come first: {rows:?}");
    assert!(rows.contains(&("папка с пробелом".to_string(), true)), "the folder with a space is a folder: {rows:?}");
    for name in [AWKWARD, "Файл.txt"] {
        assert!(rows.contains(&(name.to_string(), false)), "{name} is a row of its own name: {rows:?}");
    }
    for name in &links {
        assert!(rows.contains(&(name.clone(), opens(name.as_str()))), "{name} is a row of a folder only where it leads to one that is none of those above, and no row that walks round for ever: {rows:?}");
    }
    // What is inside the folder with a space is listed when that folder is, by its own names.
    let inner: Vec<String> = crate::disk::list(&project.join("папка с пробелом")).entries.iter().map(|entry| entry.name.clone()).collect();
    assert_eq!(inner, ["вложенная", "внутри.txt"]);
}
