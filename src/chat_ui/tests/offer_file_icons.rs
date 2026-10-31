//! The rows that the `@` of a Thread's field offers wear the small picture of the file's type that the Files tree gives the same name
//! (`build100_g3`, t4). One function says it (`files_list::icon_of`), a folder has the folder's, and a type that is not known has the plain
//! page and nothing drawn for it alone.

use super::*;
use crate::files_list::{self, Kind};

fn file(name: &str) -> &'static str {
    offer_icon(&Offer::File(name.to_string()))
}

#[test]
fn a_file_row_wears_the_picture_that_the_files_tree_gives_its_name() {
    for (name, icon) in [
        ("main.rs", assets::FILE_CODE),
        ("src/deep/view.tsx", assets::FILE_CODE),
        ("README.md", assets::FILE_TEXT),
        ("logo.PNG", assets::FILE_IMAGE),
        ("Cargo.toml", assets::FILE_CONFIG),
        ("Cargo.lock", assets::FILE_LOCK),
        ("data.csv", assets::FILE_TABLE),
        ("paper.pdf", assets::FILE_PDF),
    ] {
        assert_eq!(file(name), icon, "{name}");
        assert_eq!(file(name), files_list::icon_of(name, false, false), "{name}: the one function, the tree's row and this one");
        assert_eq!(file(name), Kind::of(name).icon(), "{name}");
    }
}

#[test]
fn a_type_that_is_not_known_has_the_plain_page_and_nothing_new_is_drawn() {
    for name in ["archive.zip", "noextension", "weird.", "a.b.unknown", ""] {
        assert_eq!(file(name), assets::FILE, "{name:?}");
    }
}

#[test]
fn a_folder_row_has_the_folder_and_the_tree_can_open_it() {
    assert_eq!(offer_icon(&Offer::Folder("src".into())), assets::FOLDER);
    assert_eq!(offer_icon(&Offer::Folder("src/main.rs".into())), assets::FOLDER, "a folder is told by being one, not by what it is called");
    assert_eq!(files_list::icon_of("src", true, true), assets::FOLDER_OPEN);
    assert_eq!(files_list::icon_of("src", true, false), assets::FOLDER);
    assert_eq!(files_list::icon_of("main.rs", false, true), assets::FILE_CODE, "a file is never open");
}

#[test]
fn names_with_emoji_accents_a_flag_right_to_left_or_a_great_length_have_a_picture_and_nothing_panics() {
    assert_eq!(file("отчёт 📊.rs"), assets::FILE_CODE);
    assert_eq!(file("🇷🇺 flags.md"), assets::FILE_TEXT);
    assert_eq!(file("café déjà vu.json"), assets::FILE_CONFIG);
    assert_eq!(file("דוח שנתי.md"), assets::FILE_TEXT);
    assert_eq!(file("a b c.toml"), assets::FILE_CONFIG);
    assert_eq!(file("e\u{301}.rs"), assets::FILE_CODE, "a letter with its accent in a separate mark");
    assert_eq!(file(&format!("{}.rs", "й".repeat(50_000))), assets::FILE_CODE);
    assert_eq!(file(&"x".repeat(100_000)), assets::FILE);
}
