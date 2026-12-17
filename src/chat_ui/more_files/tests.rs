//! The files of a Thread's other folders as an `@` names them: told from the folder the agent works in, one row for each folder that has a file of that name, behind the Thread's own files, and read from the folders
//! that the agent has and from no other.

use super::*;
use crate::testkit::scratch;

fn folder(place: &str, from: &str, files: &[&str]) -> Folder {
    Folder { place: PathBuf::from(place), from: PathBuf::from(from), files: Arc::new(files.iter().map(|file| file.to_string()).collect()), found: Default::default(), read_at: Instant::now() }
}

fn file(path: &str) -> Offer {
    Offer::File(path.to_string())
}

fn paths(rows: &[Offer]) -> Vec<String> {
    rows.iter()
        .map(|row| match row {
            Offer::File(path) => path.clone(),
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn a_folder_beside_the_agents_own_is_told_by_the_way_up_to_it_and_one_far_away_by_its_place() {
    assert_eq!(told_from(Path::new("/w/web"), Path::new("/w/app")), "../web");
    assert_eq!(told_from(Path::new("/w/app/vendor/web"), Path::new("/w/app")), "vendor/web");
    assert_eq!(told_from(Path::new("/srv/web"), Path::new("/home/me/work/app")), "/srv/web", "a folder that shares only the root of the disk is told by its whole place");
}

#[test]
fn a_word_that_waits_for_its_end_and_the_subagents_word_name_no_file() {
    for typed in ["", "README", "../web/src", "src/main"] {
        assert!(names_a_file(typed), "{typed:?} can be a file");
    }
    for typed in ["symbol:offer", "folder:src", "url:https://example.com", "git:abc", "thread:earlier", "agent-reviewer", "Agent-"] {
        assert!(!names_a_file(typed), "{typed:?} is not a file");
    }
}

#[test]
fn the_same_file_name_in_two_folders_is_two_rows_each_told_by_its_own_place() {
    let read = [folder("/w/web", "/w/app", &["../web/README.md", "../web/src/main.rs"]), folder("/w/api", "/w/app", &["../api/README.md", "../api/docs/guide.md"])];
    let rows = rows(&read, "readme");
    let found = paths(&rows);
    assert_eq!(found.len(), 2, "one row for each folder that has the file: {found:?}");
    assert!(found.contains(&"../web/README.md".to_string()) && found.contains(&"../api/README.md".to_string()), "{found:?}");
    assert!(rows.iter().all(|row| matches!(row, Offer::File(_))));
    assert!(super::rows(&read, "zzzz").is_empty(), "nothing that goes with the words is no row");
}

#[test]
fn the_best_of_each_folder_comes_before_the_second_best_of_any_and_no_more_than_the_most_are_taken() {
    let many = ["../a/x1.rs", "../a/x2.rs", "../a/x3.rs", "../a/x4.rs"];
    let read = [folder("/w/a", "/w/app", &many), folder("/w/b", "/w/app", &["../b/x1.rs"])];
    let found = paths(&rows(&read, "x"));
    assert_eq!(found.len(), MOST);
    assert!(found.contains(&"../b/x1.rs".to_string()), "the other folder's best is among them though the first folder has more: {found:?}");
}

#[test]
fn the_other_folders_rows_stand_after_the_first_own_files_so_that_they_are_in_sight_in_a_long_list() {
    let own: Vec<Offer> = ["f1", "f2", "f3", "f4", "f5", "f6"].iter().map(|name| file(name)).chain([Offer::Folder("src/".to_string())]).collect();
    assert_eq!(paths(&merged(own, vec![file("../web/x")], 40)), ["f1", "f2", "f3", "../web/x", "f4", "f5", "f6", "Folder(\"src/\")"]);
}

#[test]
fn the_rows_that_stood_last_give_way_first_and_then_the_last_own_files_and_never_the_first() {
    let own = vec![file("a.md"), file("b.md"), file("c.md"), Offer::Folder("src/".to_string())];
    let more = vec![file("../web/a.md")];
    assert_eq!(paths(&merged(own.clone(), more.clone(), 8)), ["a.md", "b.md", "c.md", "../web/a.md", "Folder(\"src/\")"], "room for all: after the own files, before the folders");
    assert_eq!(paths(&merged(own.clone(), more.clone(), 4)), ["a.md", "b.md", "c.md", "../web/a.md"], "the folder row gives way first");
    assert_eq!(paths(&merged(own.clone(), more.clone(), 3)), ["a.md", "b.md", "../web/a.md"], "then the last of the own files");
    assert_eq!(paths(&merged(own.clone(), Vec::new(), 2)), paths(&own), "nothing from the other folders: the rows are as they were");
    assert_eq!(paths(&merged(vec![Offer::Folder("src/".to_string())], more, 8)), ["Folder(\"src/\")", "../web/a.md"], "where the own folder gave no file the others come after what there is");
}

#[test]
fn a_file_that_the_own_rows_name_already_is_not_named_twice() {
    let own = vec![file("a.md"), file("vendor/web/x.rs")];
    let more = vec![file("vendor/web/x.rs"), file("../api/x.rs")];
    assert_eq!(paths(&merged(own.clone(), more, 8)), ["a.md", "vendor/web/x.rs", "../api/x.rs"]);
    assert_eq!(paths(&merged(own.clone(), vec![file("a.md")], 8)), paths(&own), "all of them named already: the rows are as they were");
}

#[test]
fn the_chip_of_a_file_of_another_folder_names_the_folder_and_the_chip_of_the_own_does_not() {
    let label = |path: &str| super::super::prompt_chips::chip_of(&file(path)).expect("a chip").label;
    assert_eq!(label("README.md"), "README.md");
    assert_eq!(label("src/main.rs"), "main.rs");
    assert_eq!(label("../web/README.md"), "web/README.md");
    assert_eq!(label("../web/src/main.rs"), "web/main.rs");
    assert_eq!(label("../../x/web/main.rs"), "main.rs", "a way that goes up more than one level names no folder that the path tells");
}

#[test]
fn what_a_folder_walk_reads_is_told_from_the_agents_folder_and_leaves_the_package_folders_out() {
    let place = scratch::fresh("more-files-read");
    for path in ["README.md", "src/main.rs", "node_modules/p/index.js"] {
        let at = place.join(path);
        std::fs::create_dir_all(at.parent().expect("a parent")).expect("make a folder");
        std::fs::write(at, "x").expect("write a file");
    }
    let mut found = read(&place, "../web");
    found.sort();
    assert_eq!(found, ["../web/README.md", "../web/src/main.rs"]);
    let mut whole = read(&place, "/srv/web/");
    whole.sort();
    assert_eq!(whole, ["/srv/web/README.md", "/srv/web/src/main.rs"], "a place with a slash at its end is not told with two");
}
