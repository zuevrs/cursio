//! What an `@` offers at a root that is too wide to be walked (`disk::too_wide_to_index`, the home and the folders that hold it): the entries of one folder (`disk::entries_one_level`), and one
//! folder deeper for each name and `/` that is typed, and nothing of what lies below that. The window reads the folder that the typed words have reached (`folder_reached`) and offers what is in it.

use super::*;

/// A root with a file, and folders with files and folders in them, three levels deep.
fn root_of_three_levels(name: &str) -> std::path::PathBuf {
    let root = crate::testkit::scratch::fresh(name);
    for path in ["notes.txt", "Documents/report.txt", "Documents/Reports/q1.txt", "Documents/Reports/old/q0.txt", "Desktop/shot.png"] {
        let at = root.join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, "x\n").unwrap();
    }
    root
}

/// What the window offers for the words typed after the `@` at `root`: the entries of the folder that the words have reached, and what `mentions` makes of them.
fn offered(root: &std::path::Path, typed: &str) -> Vec<String> {
    let (files, folders) = crate::disk::entries_one_level(root, folder_reached(typed)).expect("the folder that the words reached is read");
    let sources = Sources { files: &files, folders: &folders, ..Sources::default() };
    let mut rows = mentions(&sources, typed, 40);
    if typed.trim().is_empty() {
        rows.extend(wide_root_folders(&folders, 40));
    }
    rows.into_iter()
        .filter_map(|row| match row {
            Offer::File(path) | Offer::Folder(path) => Some(path),
            _ => None,
        })
        .collect()
}

#[test]
fn the_folder_that_the_typed_words_have_reached_is_all_of_them_up_to_the_last_slash() {
    for (typed, reached) in [
        ("", ""),
        ("Doc", ""),
        ("Documents/", "Documents/"),
        ("Documents/Rep", "Documents/"),
        ("Documents/Reports/q", "Documents/Reports/"),
        ("folder:", ""),
        ("folder:Documents/", "Documents/"),
        ("FOLDER:a/b", "a/"),
    ] {
        assert_eq!(folder_reached(typed), reached, "after {typed:?}");
    }
}

#[test]
fn an_empty_at_names_the_files_of_the_root_and_then_its_folders_and_nothing_below_them() {
    let root = root_of_three_levels("wide-at-bare");
    assert_eq!(offered(&root, ""), ["notes.txt", "Desktop", "Documents"], "the entries of the root: its file, then its folders, the nearest first");
}

#[test]
fn what_is_typed_finds_the_entries_of_the_root_and_a_path_goes_one_folder_deeper_each_time() {
    let root = root_of_three_levels("wide-at-deeper");
    assert!(offered(&root, "Doc").contains(&"Documents".to_string()), "a name typed finds the folder of the root: {:?}", offered(&root, "Doc"));
    let in_documents = offered(&root, "Documents/");
    assert!(in_documents.contains(&"Documents/report.txt".to_string()) && in_documents.contains(&"Documents/Reports".to_string()), "{in_documents:?}");
    assert!(!in_documents.iter().any(|path| path.contains("q1.txt")), "what is two folders down is not offered until the path is typed that far: {in_documents:?}");
    let in_reports = offered(&root, "Documents/Reports/");
    assert!(in_reports.contains(&"Documents/Reports/q1.txt".to_string()) && in_reports.contains(&"Documents/Reports/old".to_string()), "{in_reports:?}");
    assert!(!in_reports.iter().any(|path| path.contains("q0.txt")), "{in_reports:?}");
    // The word that waits for a folder reads the same folder.
    assert!(offered(&root, "folder:Documents/").contains(&"Documents/Reports".to_string()));
}
