//! The heads of the files that a list read are kept between lists (`head_index`): a file that is as it was is not opened again, and one that changed is.

use super::project_bound_tests::{claude_file, folder, homes_in, omp_file};
use super::*;
use std::sync::Arc;

fn titles(rows: &[Past]) -> Vec<String> {
    rows.iter().map(|past| past.title.clone()).collect()
}

/// The file called `name` in a folder of `home`.
fn the_file(home: &Path, name: &str) -> PathBuf {
    std::fs::read_dir(home)
        .unwrap()
        .flatten()
        .flat_map(|folder| std::fs::read_dir(folder.path()).unwrap().flatten())
        .map(|entry| entry.path())
        .find(|path| path.file_name().is_some_and(|file| file == name))
        .expect("the file is there")
}

/// `path` with `from` said as `to` and its time of last write as it was.
fn said_otherwise(path: &Path, from: &str, to: &str) {
    let before = std::fs::metadata(path).unwrap().modified().unwrap();
    let text = std::fs::read_to_string(path).unwrap().replace(from, to);
    std::fs::write(path, text).unwrap();
    std::fs::OpenOptions::new().write(true).open(path).unwrap().set_modified(before).unwrap();
}

#[test]
fn a_second_list_is_given_what_the_first_read_of_files_that_did_not_change_and_a_changed_file_is_read_again() {
    let dir = folder("heads-kept");
    let (now, root) = (SystemTime::now(), dir.join("app"));
    let homes = homes_in(&dir);
    // Written a day ago: what a file says is kept only once it has been still (a file that was just written to may be written to again with no change that a size or a time shows).
    claude_file(&homes.claude, &root, "c1", "first question", 86_400, now);
    omp_file(&homes.omp, &root, "o1", "omp question", 86_400, now);
    let claude = the_file(&homes.claude.join("projects"), "c1.jsonl");
    let omp = the_file(&homes.omp.join("sessions"), "2026-10-12T10-00-00-000Z_o1.jsonl");
    let index = Arc::new(head_index::Index::new(dir.join("heads.json")));
    head_index::with_index(&index, || {
        assert_eq!(titles(&earlier_listed(&root, &homes, 10, now)), ["first question", "omp question"]);
        // The same number of bytes and the same time of last write, and another thing said: nothing shows that the file changed, so what was kept is what the list says.
        said_otherwise(&claude, "first question", "FIRST QUESTION");
        said_otherwise(&omp, "omp question", "OMP QUESTION");
        assert_eq!(titles(&earlier_listed(&root, &homes, 10, now)), ["first question", "omp question"], "the files were not opened again");
        // A file that is longer is another file.
        said_otherwise(&claude, "FIRST QUESTION", "FIRST QUESTION, and more");
        assert_eq!(titles(&earlier_listed(&root, &homes, 10, now)), ["FIRST QUESTION, and more", "omp question"], "the one that changed is read again, the other is not");
    });
    // Without the index of a window, as in every other test, a list reads the files each time.
    assert_eq!(titles(&earlier_listed(&root, &homes, 10, now)), ["FIRST QUESTION, and more", "OMP QUESTION"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_the_heads_said_comes_back_from_the_file_of_a_window_that_was_closed() {
    let dir = folder("heads-file");
    let (now, root) = (SystemTime::now(), dir.join("app"));
    let homes = homes_in(&dir);
    claude_file(&homes.claude, &root, "c1", "first question", 86_400, now);
    let claude = the_file(&homes.claude.join("projects"), "c1.jsonl");
    let file = dir.join("heads.json");
    let first = Arc::new(head_index::Index::new(file.clone()).spaced_by(Duration::ZERO));
    head_index::with_index(&first, || {
        assert_eq!(titles(&earlier_listed(&root, &homes, 10, now)), ["first question"]);
    });
    assert!(file.is_file(), "the list wrote what it read when it was done");
    said_otherwise(&claude, "first question", "FIRST QUESTION");
    let second = Arc::new(head_index::Index::new(file));
    head_index::with_index(&second, || {
        assert_eq!(titles(&earlier_listed(&root, &homes, 10, now)), ["first question"], "a later window is given it without opening the file");
    });
    let _ = std::fs::remove_dir_all(&dir);
}
