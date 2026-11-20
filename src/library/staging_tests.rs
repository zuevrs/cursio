//! A skill that is put in the library, or taken into it from a folder: when it cannot be put in, nothing of it stays among the others (the copy that is made first,
//! under a name of its own, is taken away again).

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
