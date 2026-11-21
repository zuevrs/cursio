//! The whole path of a changed file as the tip of its row in the Changes list (`path_tip`): only where the row shows less of it, as the Files tree gives the
//! whole name only of a name it cut (b322). A row that shows all of its folders, and a file at the root of the project, have nothing to add.

use super::*;

#[test]
fn the_whole_path_is_a_tip_only_where_the_row_shows_less_of_it() {
    // The folders were cut from their middle: the tip has them all.
    assert_eq!(path_tip("src/workspace/card/ship_view.rs", "src/workspace/card/", "src/wo\u{2026}rd/").as_deref(), Some("src/workspace/card/ship_view.rs"));
    // The folders are shown whole, and nothing is above a file at the root.
    assert_eq!(path_tip("src/a.rs", "src/", "src/"), None);
    assert_eq!(path_tip("Cargo.toml", "", ""), None);
    // A word stands where the folders would be (a rename, a conflict, a file that changed since it was viewed), or the row has no room even for it.
    assert_eq!(path_tip("src/a.rs", "src/", "Renamed").as_deref(), Some("src/a.rs"));
    assert_eq!(path_tip("src/a.rs", "src/", "").as_deref(), Some("src/a.rs"));
    // A folder that is a row of its own is told without its slash.
    assert_eq!(path_tip("target/debug/", "target/", "").as_deref(), Some("target/debug"));
}
