//! `Changes`: git on a Mac says a name with its letters whole (`й` is one character), and the tree of files has the name as its disk gave it, which for a file that came out of a zip or off an older
//! disk is the letter and its mark apart (`и` and U+0306). A file is marked, and a folder counts its changes, whichever way either side writes the name.

use super::{Change, Changes, Mark};

fn change(path: &str, mark: Mark) -> Change {
    Change { path: path.to_string(), mark, from: None }
}

/// Pairs of one name written whole and written in parts: a Russian letter with a breve and one with a diaeresis, an accent, a Hangul syllable, and a name that has both kinds in it.
const PAIRS: [(&str, &str); 5] = [
    ("\u{439}.txt", "\u{438}\u{306}.txt"),
    ("\u{451}\u{43b}\u{43a}\u{430}/\u{43e}\u{439}.md", "\u{435}\u{308}\u{43b}\u{43a}\u{430}/\u{43e}\u{438}\u{306}.md"),
    ("caf\u{e9}/menu.txt", "cafe\u{301}/menu.txt"),
    ("\u{d55c}\u{ae00}.txt", "\u{1112}\u{1161}\u{11ab}\u{1100}\u{1173}\u{11af}.txt"),
    ("a/\u{439}/\u{451}.rs", "a/\u{438}\u{306}/\u{435}\u{308}.rs"),
];

#[test]
fn a_file_is_marked_whichever_way_git_and_the_tree_write_its_name() {
    for (whole, parts) in PAIRS {
        assert_ne!(whole, parts, "the pair is two spellings");
        for (said, asked) in [(whole, parts), (parts, whole), (whole, whole), (parts, parts)] {
            let changes = Changes::new(vec![change(said, Mark::Modified)]);
            assert_eq!(changes.mark_of(asked), Some(Mark::Modified), "git said {said:?}, the tree asks {asked:?}");
        }
    }
}

#[test]
fn a_folder_counts_its_changes_whichever_way_the_name_is_written() {
    for (whole, parts) in PAIRS {
        let Some((folder_whole, _)) = whole.rsplit_once('/') else { continue };
        let Some((folder_parts, _)) = parts.rsplit_once('/') else { continue };
        let changes = Changes::new(vec![change(whole, Mark::Modified), change(&format!("{folder_whole}/other.txt"), Mark::Added)]);
        assert_eq!(changes.under(folder_parts), 2, "{folder_parts:?} asked of {folder_whole:?}");
        assert_eq!(changes.under(folder_whole), 2);
    }
}

#[test]
fn a_folder_that_is_all_new_marks_what_is_in_it_whichever_way_the_name_is_written() {
    let changes = Changes::new(vec![change("\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}\u{44b}\u{439}/", Mark::Untracked)]);
    let parts = "\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}\u{44b}\u{438}\u{306}";
    assert_eq!(changes.mark_of(parts), Some(Mark::Untracked), "the folder itself");
    assert_eq!(changes.mark_of(&format!("{parts}/\u{43e}\u{439}.txt")), Some(Mark::Untracked), "a file in it");
    assert_eq!(changes.mark_of("\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}\u{44b}"), None, "another name is not marked");
}

#[test]
fn a_name_that_is_not_changed_is_not_marked_and_the_list_keeps_the_names_as_git_said_them() {
    let changes = Changes::new(vec![change("\u{438}\u{306}.txt", Mark::Deleted)]);
    assert_eq!(changes.mark_of("\u{438}.txt"), None, "a letter without its mark is another letter");
    assert_eq!(changes.mark_of("\u{439}x.txt"), None);
    assert_eq!(changes.list()[0].path, "\u{438}\u{306}.txt", "what is listed and staged is the name as git said it");
}

/// The letters of the table that every place that matches text is held against (`fold::SPELLINGS`), each as a folder and a file in it: git says one spelling, the tree asks in either.
#[test]
fn every_letter_of_the_shared_table_is_marked_and_counted_in_either_of_its_spellings() {
    for (what, whole, parts) in crate::fold::SPELLINGS {
        for (said, asked) in [(*whole, *parts), (*parts, *whole), (*whole, *whole), (*parts, *parts)] {
            let changes = Changes::new(vec![change(&format!("{said}/x.rs"), Mark::Modified)]);
            assert_eq!(changes.mark_of(&format!("{asked}/x.rs")), Some(Mark::Modified), "{what}: git said {said:?}, the tree asks {asked:?}");
            assert_eq!(changes.under(asked), 1, "{what}: the folder {asked:?} counts the file that git put in {said:?}");
        }
    }
}
