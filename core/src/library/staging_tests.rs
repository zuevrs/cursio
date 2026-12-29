//! A skill that is put in the library, or taken into it from a folder: when it cannot be put in, nothing of it stays among the others (the copy that is made first,
//! under a name of its own, is taken away again), and a folder whose files are marked read-only (as a checkout of some tools leaves them) is taken in all the same.

use super::*;
use crate::atomic_file::kit;

/// What stands in the folder of the skills under the name that a copy has while it is put in: no skill, and nothing that takes it away when the putting in does not end.
fn made_for_putting_in(library: &Library) -> Vec<String> {
    let names = std::fs::read_dir(library.skills_dir()).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned());
    names.filter(|name| name.starts_with(".new-")).collect()
}

#[test]
fn a_skill_that_a_full_library_refuses_leaves_no_copy_of_itself_among_the_others() {
    let dir = kit::folder("library-staging-full");
    let library = Library::at(dir.join("lib"));
    for ix in 0..MAX_ITEMS {
        let folder = library.skill_dir(&format!("skill-{ix}"));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("SKILL.md"), "---\nname: s\ndescription: d\n---\nb\n").unwrap();
    }
    let why = library.add_skill("one-more", "Does a thing", "Do it.", false).unwrap_err();
    let left = made_for_putting_in(&library);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(why.contains("take some away first"), "{why}");
    assert_eq!(left, Vec::<String>::new(), "the copy that was made for it is not left, a refusal or not");
}

#[cfg(windows)]
#[test]
fn a_skill_folder_with_files_marked_read_only_is_taken_in_and_its_copy_may_be_written() {
    let dir = kit::folder("library-read-only");
    let library = Library::at(dir.join("lib"));
    let source = dir.join("from-a-checkout");
    std::fs::create_dir_all(&source).unwrap();
    let skill_md = source.join("SKILL.md");
    std::fs::write(&skill_md, "---\nname: kept\ndescription: Does things\n---\nBody\n").unwrap();
    crate::os_fs::set_mode(&skill_md, 0o444).unwrap();
    let taken = library.adopt_skill(&source, Some("kept"), false);
    let left = made_for_putting_in(&library);
    crate::os_fs::set_mode(&skill_md, 0o644).unwrap();
    let copy = library.skill_dir("kept").join("SKILL.md");
    let said = std::fs::read_to_string(&copy).unwrap_or_default();
    let marked = std::fs::metadata(&copy).map(|meta| meta.permissions().readonly()).unwrap_or(true);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(taken.map(|(name, _)| name), Ok("kept".to_string()), "a file that is read-only is no reason to keep the skill out");
    assert!(said.contains("name: kept") && !marked, "{said:?}, read-only: {marked}");
    assert_eq!(left, Vec::<String>::new());
}
