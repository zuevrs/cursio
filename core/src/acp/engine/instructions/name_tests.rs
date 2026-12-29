//! How a file is named in the note that says what changed: by its path from the Thread's folder, with `../` for each folder above it, and a slash between the
//! folders on every system. On Windows a path is written with backslashes, and a name of `../docs\rules.md` mixes the two (b3028); Unix writes the slash, so there
//! the name was right and the test passes before and after.

use super::*;

#[test]
fn a_file_is_named_from_the_folder_with_a_slash_between_the_folders_and_never_a_backslash() {
    let folder = std::env::temp_dir().join("cursio-name-of").join("work");
    let above = folder.parent().expect("a folder above").to_path_buf();

    assert_eq!(name_of(&folder, &folder.join("rules.md")), "rules.md");
    assert_eq!(name_of(&folder, &folder.join("docs").join("deeper").join("rules.md")), "docs/deeper/rules.md");
    assert_eq!(name_of(&folder, &above.join("rules.md")), "../rules.md");
    assert_eq!(name_of(&folder, &above.join("other").join("rules.md")), "../other/rules.md");
}
