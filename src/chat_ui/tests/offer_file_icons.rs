//! The rows that the `@` of a Thread's field offers wear the small picture of the file's type that the Files tree gives the same name
//! (`build100_g3`, t4). One function says it (`files_list::icon_small_of`, the small size of `icon_of`), a folder has the folder's, and a type
//! that is not known has the plain page and nothing drawn for it alone.

use super::*;
use crate::files_list;

fn file(name: &str) -> &'static str {
    offer_icon(&Offer::File(name.to_string()))
}

#[test]
fn a_file_row_wears_the_picture_that_the_files_tree_gives_its_name() {
    for name in ["main.rs", "src/deep/view.tsx", "README.md", "logo.PNG", "Cargo.toml", "Cargo.lock", "data.csv", "paper.pdf", "a.unknown"] {
        assert_eq!(file(name), files_list::icon_small_of(name, false), "{name}: the one function of the places that draw at 12 points, and this one");
    }
    assert_ne!(file("main.rs"), file("main.py"), "two languages are two pictures");
    assert_eq!(file("src/deep/main.rs"), file("main.rs"), "a path is told by its last part");
}

#[test]
fn a_type_that_is_not_known_has_the_plain_page_and_nothing_new_is_drawn() {
    for name in ["archive.zzz", "noextension", "weird.", "a.b.unknown", ""] {
        assert_eq!(file(name), assets::FILE, "{name:?}");
    }
}

#[test]
fn a_folder_row_has_the_folder_and_the_tree_can_open_it() {
    assert_eq!(offer_icon(&Offer::Folder("src".into())), assets::FOLDER);
    assert_eq!(offer_icon(&Offer::Folder("src/main.rs".into())), assets::FOLDER, "a folder is told by being one, not by what it is called");
    assert_eq!(files_list::icon_of("src", true, true), assets::FOLDER_OPEN);
    assert_eq!(files_list::icon_of("src", true, false), assets::FOLDER);
    assert_eq!(files_list::icon_of("main.rs", false, true), files_list::icon_of("main.rs", false, false), "a file is never open");
}

#[test]
fn names_with_emoji_accents_a_flag_right_to_left_or_a_great_length_have_a_picture_and_nothing_panics() {
    let (rust, markdown, json, toml) = (file("main.rs"), file("a.md"), file("a.json"), file("a.toml"));
    assert_eq!(file("отчёт 📊.rs"), rust);
    assert_eq!(file("🇷🇺 flags.md"), markdown);
    assert_eq!(file("café déjà vu.json"), json);
    assert_eq!(file("דוח שנתי.md"), markdown);
    assert_eq!(file("a b c.toml"), toml);
    assert_eq!(file("e\u{301}.rs"), rust, "a letter with its accent in a separate mark");
    assert_eq!(file(&format!("{}.rs", "й".repeat(50_000))), rust);
    assert_eq!(file(&"x".repeat(100_000)), assets::FILE);
}
