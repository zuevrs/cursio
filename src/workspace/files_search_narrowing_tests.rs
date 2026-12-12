//! A key of the Files panel's search looks at the paths that went with the words of the key before, and not at the whole list again: the search is asked at every key, over a list that may hold hundreds of
//! thousands of paths.

use super::*;

#[test]
fn a_key_that_adds_a_letter_looks_only_at_the_paths_that_went_with_the_letters_before_it() {
    let mut list: Vec<String> = (0..2000).map(|at| format!("src/area{}/part{at}.rs", at % 7)).collect();
    list.extend(["docs/guide.md".to_string(), "docs/readme.md".to_string(), "Cargo.toml".to_string()]);
    let mut panel = FilesPanel {
        index: Some(FilesIndex { root: PathBuf::from("/p"), files: Arc::new(list.clone()), at: Instant::now(), partial: false }),
        ..FilesPanel::default()
    };
    panel.find_in_index("d");
    assert_eq!(panel.found_all, 2, "the two paths with a d in them");
    panel.find_in_index("do");
    assert_eq!(panel.narrowing.scans(), [list.len(), 2], "the first key looks at the whole list, and the second at the two paths that went with the first");
    assert_eq!((panel.found.clone(), panel.found_all), files::find_counted(&list, "do", FOUND_MOST), "and it finds what a look at the whole list finds");
    // The files were read again (another list): what was kept of the old one is let go of.
    panel.index = Some(FilesIndex { root: PathBuf::from("/p"), files: Arc::new(list.clone()), at: Instant::now(), partial: false });
    panel.find_in_index("doc");
    assert_eq!(panel.narrowing.scans().last().copied(), Some(list.len()), "a list that was read again is looked at whole");
}
