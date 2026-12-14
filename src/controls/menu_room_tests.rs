//! The one rule for how tall a menu of the library may be (`controls::build_menu`): every menu is built where that rule is, and a long list scrolls instead of leaving its window.

use crate::testkit::sources::rust_files;

/// The sources that may name the library's own builder: the one place that holds a menu to its window, and the tests that read the sources for this very word.
fn may_build(path: &str) -> bool {
    path == "src/controls/menu_room.rs" || path.contains("tests")
}

#[test]
fn no_menu_of_the_library_is_built_but_by_the_one_builder_that_holds_it_to_its_window() {
    let mut loose = Vec::new();
    for (path, text) in rust_files() {
        if may_build(path) {
            continue;
        }
        for (at, line) in text.lines().enumerate() {
            if !line.trim_start().starts_with("//") && line.contains("PopupMenu::build(") {
                loose.push(format!("{path}:{}", at + 1));
            }
        }
    }
    assert!(
        loose.is_empty(),
        "a menu of the library is made by `controls::build_menu`, which holds it to the room of its window and has what does not fit scroll; these are not: {loose:?}"
    );
}

#[test]
fn the_one_builder_gives_every_menu_a_height_and_a_scroll() {
    let source = include_str!("menu_room.rs");
    assert!(source.contains(".max_h(px("), "the builder gives the menu the height that the window has room for");
    assert!(source.contains(".scrollable(true)"), "and has the lines that do not fit scroll");
    assert_eq!(source.matches("PopupMenu::build(").count(), 1, "and it is the one place that asks the library for a menu");
}

#[test]
fn the_room_of_a_menu_is_what_the_window_leaves_and_never_less_than_a_few_lines() {
    for window in [200.0_f32, 360.0, 420.0, 900.0, 2_000.0] {
        let room = super::menu_room::room_in(window);
        assert!(room <= window, "a menu is no taller than a window of {window}: it was given {room}");
        assert!(room >= super::menu_room::LEAST.min(window), "and it keeps room for a few lines where the window is small: {room} in {window}");
    }
    let (small, big) = (super::menu_room::room_in(420.0), super::menu_room::room_in(900.0));
    assert!(small < big, "a taller window gives a taller menu: {small} and {big}");
    assert_eq!(super::menu_room::cap_of(340.0, 900.0), 340.0_f32.min(super::menu_room::room_in(900.0)), "a menu with a height of its own keeps it where the window has room");
    assert!(super::menu_room::cap_of(340.0, 300.0) <= super::menu_room::room_in(300.0), "and gives it up where the window has none");
}
