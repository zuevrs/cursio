//! The list of the paths that were put into a pane through `Insert recent path...`: newest first, once each, at most `MOST`, the same in a second reader of its file, whole paths only, and a
//! file that is not what is expected read as nothing.
use super::chosen::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static FOLDERS: AtomicU32 = AtomicU32::new(0);

/// A folder of its own for one test, and the list's file in it.
fn scratch() -> (PathBuf, PathBuf) {
    let folder = std::env::temp_dir().join(format!("cursio-chosen-paths-{}-{}", std::process::id(), FOLDERS.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join(FILE);
    (folder, file)
}

fn whole(name: &str) -> PathBuf {
    std::env::temp_dir().join("cursio-chosen-whole").join(name)
}

fn listed(list: &Chosen) -> Vec<PathBuf> {
    list.listed()
}

#[test]
fn a_chosen_path_is_the_newest_once_whether_it_was_in_the_list_or_not_and_the_oldest_go_first() {
    let list = Chosen::in_memory();
    for name in ["a", "b", "c"] {
        list.choose(&whole(name));
    }
    assert_eq!(listed(&list), [whole("c"), whole("b"), whole("a")]);
    list.choose(&whole("a"));
    assert_eq!(listed(&list), [whole("a"), whole("c"), whole("b")], "a path chosen again is the newest and is in the list once");
    for number in 0..MOST + 10 {
        list.choose(&whole(&format!("p{number}")));
    }
    let all = listed(&list);
    assert_eq!(all.len(), MOST);
    assert_eq!(all[0], whole(&format!("p{}", MOST + 9)));
    assert!(!all.contains(&whole("a")), "the oldest went first");
}

#[test]
fn a_path_that_is_not_whole_or_has_a_control_character_is_not_kept() {
    let list = Chosen::in_memory();
    list.choose(Path::new("relative/path"));
    list.choose(Path::new(""));
    list.choose(&whole("one\ntwo"));
    assert!(listed(&list).is_empty());
}

#[test]
fn a_forgotten_path_is_gone_and_the_others_stay() {
    let list = Chosen::in_memory();
    list.choose(&whole("a"));
    list.choose(&whole("b"));
    assert!(list.forget(&whole("a")));
    assert!(!list.forget(&whole("a")), "it is not there twice");
    assert!(!list.forget(&whole("never")));
    assert_eq!(listed(&list), [whole("b")]);
}

#[test]
fn the_list_is_kept_in_a_file_that_a_second_reader_sees_at_once_and_is_private() {
    let (folder, file) = scratch();
    let first = Chosen::in_file(file.clone());
    let second = Chosen::in_file(file.clone());
    assert!(first.listed().is_empty(), "no file is no list");
    first.choose(&whole("a"));
    second.choose(&whole("b"));
    assert_eq!(first.listed(), [whole("b"), whole("a")], "the first reader sees what the second chose, with nothing between to tell it");
    assert!(first.forget(&whole("b")));
    assert_eq!(second.listed(), [whole("a")]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600, "paths are the person's alone");
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_file_that_is_not_what_is_expected_is_read_as_nothing_and_mended_by_the_next_choice() {
    let (folder, file) = scratch();
    for text in ["", "not json", "[1,2]", "{\"paths\": 5}", "{\"paths\": [1, 2]}", "{}"] {
        std::fs::write(&file, text).unwrap();
        assert!(Chosen::in_file(file.clone()).listed().is_empty(), "{text:?} is read as an empty list");
    }
    let abs = whole("kept");
    let twice = serde_json::json!({ "paths": [abs, "relative", abs, whole("x\ny")] });
    std::fs::write(&file, twice.to_string()).unwrap();
    let list = Chosen::in_file(file.clone());
    assert_eq!(list.listed(), std::slice::from_ref(&abs), "a path that is not whole, has a control character or is twice in the file is left out");
    list.choose(&whole("new"));
    assert_eq!(list.listed(), [whole("new"), abs], "what is chosen after is written whole, over the fault");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_persons_own_list_is_in_memory_under_test_so_that_a_test_never_writes_a_file_of_theirs() {
    let own = Chosen::own();
    own.choose(&whole("only-in-memory"));
    assert_eq!(own.listed(), [whole("only-in-memory")]);
    assert!(Chosen::own().listed().is_empty(), "a second own list is another memory, not a shared file");
}
