//! The list of folders of the chip of the start folder, where a folder was made for one assistant alone: the line is called by the name that assistant has now (`folder_lines_named`) and not by the last part of the
//! folder, which is the name it had when the folder was made, and a pick goes on in the folder, as it did.

use super::*;

fn home(id: char, leaf: &str) -> PathBuf {
    PathBuf::from("/data/assistant-homes").join(format!("asst-{}", id.to_string().repeat(32))).join(leaf)
}

/// `(name, ticked)` of each folder of the list.
fn said(lines: &[FolderLine]) -> Vec<(String, bool)> {
    lines.iter().filter_map(|line| if let FolderLine::Folder { name, ticked, .. } = line { Some((name.clone(), *ticked)) } else { None }).collect()
}

#[test]
fn the_folder_of_an_assistant_is_listed_by_the_name_it_has_now_and_a_pick_goes_on_in_the_folder() {
    let mira = home('a', "Mira");
    let robin = |dir: &Path| (dir == mira.as_path()).then(|| "Robin".to_string());
    let lines = folder_lines_named(&[PathBuf::from("/w/api")], Some(&mira), None, false, robin);
    assert_eq!(said(&lines), [("Robin".to_string(), true), ("api".to_string(), false)], "the chip's own folder first and ticked, by the name of the assistant, then the others by theirs");
    match &lines[0] {
        FolderLine::Folder { dir, .. } => assert_eq!(dir, &mira, "the folder that a pick goes on in is the folder, not its name"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn two_folders_that_end_alike_are_listed_by_the_names_of_their_assistants() {
    let (first, second) = (home('a', "Mira"), home('b', "Mira"));
    let names = |dir: &Path| {
        if dir == first.as_path() {
            Some("Ada".to_string())
        } else if dir == second.as_path() {
            Some("Mira".to_string())
        } else {
            None
        }
    };
    let lines = folder_lines_named(&[first.clone(), second.clone()], None, None, false, names);
    assert_eq!(said(&lines), [("Ada".to_string(), false), ("Mira".to_string(), false)], "the first was called Mira when its folder was made and is called Ada now");
}

#[test]
fn a_folder_whose_assistant_is_gone_and_every_other_folder_are_listed_as_they_were() {
    let gone = home('a', "Mira");
    let lines = folder_lines(&[gone.clone(), PathBuf::from("/w/api")], None, None, false);
    assert_eq!(said(&lines), [("Mira".to_string(), false), ("api".to_string(), false)], "no assistant to say a name: the last part of the folder");
    let same = folder_lines_named(&[gone, PathBuf::from("/w/api")], None, None, false, |_| None);
    assert_eq!(same, lines, "the list that asks no one is the list that always was");
}
