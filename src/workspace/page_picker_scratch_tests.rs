//! The list of folders of the chip of the start folder says the folder of a Thread that has no project by its two words (`thread_scratch::display_name`), with the folder that holds it beside, and every other folder
//! by its own name.

use super::*;

fn first_two(lines: &[FolderLine]) -> Vec<(String, bool)> {
    lines.iter().filter_map(|line| if let FolderLine::Folder { name, ticked, .. } = line { Some((name.clone(), *ticked)) } else { None }).take(2).collect()
}

#[test]
fn the_chips_own_folder_is_listed_by_its_two_words_when_it_is_the_folder_of_a_thread() {
    let dir = crate::thread_scratch::root().join("2026-11-26-1922-38f27d");
    let words = crate::thread_scratch::display_name(&dir).expect("a folder of a Thread has two words");
    let lines = folder_lines(&[PathBuf::from("/w/api")], Some(&dir), None, false);
    assert_eq!(first_two(&lines), [(words, true), ("api".to_string(), false)], "the chip's own folder first and ticked, then the others by their names");
    match &lines[0] {
        FolderLine::Folder { dir: listed, .. } => assert_eq!(listed, &dir, "the folder that a pick goes on in is the folder, not its words"),
        other => panic!("{other:?}"),
    }
}
