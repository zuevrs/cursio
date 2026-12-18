//! The folder that the system's dialog gives and the folder that an agent's history has are one row when the disk takes them for one folder, however each was spelled. A Mac's disk does not tell a
//! letter written whole from the same letter written as a letter and a mark over it, nor, as it is made by default, a capital from a small letter. Two places that are not both there stay two.
use super::*;
use crate::testkit::scratch::fresh;

/// A row of the history: the agent that worked in the folder is its mark.
fn from_history(path: &Path) -> Folder {
    Folder { shown: path.to_string_lossy().into_owned(), name: crate::projects::name_of(path), path: path.to_path_buf(), agent: Some(Product::Claude), ago: "1h ago".to_string(), editor: None }
}

/// The page after the dialog gave `chosen`, over a history that has `history`: the paths of its rows, and the place of the ticked one.
fn after_the_dialog(history: &Path, chosen: &Path) -> (Vec<PathBuf>, usize) {
    let page = Pick::with_chosen(Pick::new(vec![from_history(history)]), Folder::by_hand(chosen, None));
    (page.rows().iter().map(|row| row.path.clone()).collect(), page.ticked())
}

#[cfg(target_os = "macos")]
#[test]
fn a_folder_that_a_shell_spelled_with_marks_apart_is_the_row_of_the_history_when_the_dialog_gives_it_whole_and_the_other_way_round() {
    let dir = fresh("folders-marks");
    let whole_letters = dir.join("Тёмный й проект");
    std::fs::create_dir_all(&whole_letters).unwrap();
    let apart = dir.join("Те\u{308}мный и\u{306} проект");
    if !apart.is_dir() {
        // A disk that tells the two apart has two folders, and there is nothing to say of it here.
        return;
    }
    assert_ne!(apart, whole_letters, "the two spellings are two paths");
    let (rows, ticked) = after_the_dialog(&apart, &whole_letters);
    assert_eq!((rows, ticked), (vec![apart.clone()], 0), "one folder is one row, spelled as the history has it");
    let (rows, ticked) = after_the_dialog(&whole_letters, &apart);
    assert_eq!((rows, ticked), (vec![whole_letters], 0));
}

#[cfg(target_os = "macos")]
#[test]
fn a_folder_that_the_dialog_gives_in_other_capitals_is_the_row_of_the_history_on_a_disk_that_does_not_tell_them_apart() {
    let dir = fresh("folders-capitals");
    let capital = dir.join("Work");
    std::fs::create_dir_all(&capital).unwrap();
    let small = dir.join("work");
    if !small.is_dir() {
        // A disk that tells the case apart (made so on purpose) has two folders, which is the next test's.
        return;
    }
    let (rows, ticked) = after_the_dialog(&capital, &small);
    assert_eq!((rows, ticked), (vec![capital], 0), "one folder is one row");
}

#[test]
fn two_places_that_spell_alike_and_are_not_the_one_folder_on_the_disk_stay_two_rows() {
    let dir = fresh("folders-two");
    // Neither is there: nothing says that they are one.
    let (history, chosen) = (dir.join("Work"), dir.join("work"));
    let (rows, ticked) = after_the_dialog(&history, &chosen);
    assert_eq!((rows, ticked), (vec![chosen.clone(), history.clone()], 0), "the dialog's folder is on top and the history stays");
    // Both are there, and a disk that tells them apart has two folders (on a disk that does not, the second `create_dir` finds the first).
    std::fs::create_dir_all(&history).unwrap();
    if std::fs::create_dir(&chosen).is_ok() {
        let (rows, ticked) = after_the_dialog(&history, &chosen);
        assert_eq!((rows, ticked), (vec![chosen, history], 0), "two folders are two rows");
    }
}
