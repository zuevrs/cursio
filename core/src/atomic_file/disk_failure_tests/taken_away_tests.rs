//! The folder of a test (`Place`) is taken away when the test is done with it, on every system. A Unix lifts what it put on the folder first (`let_go`: a mode, a flag) and a Windows has nothing to lift, but it is
//! the one that cannot be left to the next person: a name of 255 letters in a folder of the temporary folder is a path of more than 260 characters, which Explorer and PowerShell cannot take away.

use super::*;

#[test]
fn the_folder_of_a_test_is_taken_away_when_the_test_is_done_with_it_also_where_a_name_in_it_is_255_letters_long() {
    let path = {
        let place = Place::new("taken-away");
        std::fs::write(place.join("short"), b"x").unwrap();
        std::fs::write(place.join("n".repeat(255)), b"x").unwrap();
        place.to_path_buf()
    };
    assert!(!path.exists(), "the folder is left in the temporary folder: {path:?}");
}
