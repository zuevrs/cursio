//! The name of the folder that a Thread works in, as the quiet row says it, when the path ends in a separator or is the root of a drive: the last word of the path, never nothing.
//! `C:\Users\me\work\` ends in a `\`, which was cut only where it is a `/`, so the name was the empty word after it and the row said no folder.

use super::*;

#[cfg(windows)]
#[test]
fn the_name_of_a_folder_is_its_last_word_whichever_separator_ends_the_path_and_a_drive_root_is_said_whole() {
    assert_eq!(folder_of(r"C:\Users\me\work"), "work");
    assert_eq!(folder_of(r"C:\Users\me\work\"), "work");
    assert_eq!(folder_of("C:/Users/me/work/"), "work");
    assert_eq!(folder_of("~"), "~");
    assert_eq!(folder_of(r"C:\"), r"C:\", "a drive has no name above it: its root is said as it is");
    assert_eq!(folder_of("/"), "/");
}
