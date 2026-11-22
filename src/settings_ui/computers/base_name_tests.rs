//! The file that is moved to or from another computer is shown by the last part of its path, however the path is written (b3028): a path of Windows has backslashes, and a name that was cut at
//! slashes only was the whole path on the card of the transfer. A path of a Unix has slashes, so there the first line was always right and the second never was; the test is the same on every system.

use super::*;

#[test]
fn the_last_part_of_a_path_is_its_name_with_a_slash_or_a_backslash_between_the_parts() {
    assert_eq!(base_name("/home/me/Archive.zip"), "Archive.zip");
    assert_eq!(base_name("C:\\Users\\me\\Archive.zip"), "Archive.zip");
    assert_eq!(base_name("C:\\Users\\me\\"), "me");
    assert_eq!(base_name("D:/mixed\\path/Archive.zip"), "Archive.zip");
    assert_eq!(base_name("/home/me/folder/"), "folder");
    assert_eq!(base_name("Archive.zip"), "Archive.zip");
}
