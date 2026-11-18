//! The drop-down of a button in the frame of every other menu (`controls::dropdown`; his A994 on b1696): no button of the window asks the library for its own drop-down any more, and the one that
//! does the asking stands the menu in the wrapper and has it mount.

use std::path::{Path, PathBuf};

/// Every source file under `dir`, the tests' and the rest.
fn sources(dir: &Path, into: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, into);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            into.push(path);
        }
    }
}

#[test]
fn no_drop_down_of_a_button_is_the_librarys_own_frame_any_more() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    assert!(files.len() > 500, "the sources were found: {}", files.len());
    let mut library = Vec::new();
    for file in files {
        let name = file.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        // The tests say the old words to pin them, and the one file that makes the framed drop-down names the library's in its own account of itself.
        if name.contains("tests") || name == "controls/dropdown.rs" {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        for (at, line) in text.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            if line.contains(".dropdown_menu_with_anchor(") || line.contains(".dropdown_menu(") || line.contains("DropdownMenu as _") {
                library.push(format!("{name}:{}", at + 1));
            }
        }
    }
    assert!(
        library.is_empty(),
        "a drop-down of a button is made with `DropdownFramed::dropdown_framed` (the frame and the arrival of every menu), not with the library's `dropdown_menu_with_anchor`: {library:?}"
    );
}

#[test]
fn the_framed_drop_down_stands_the_menu_in_the_wrapper_and_has_it_mount() {
    let source = include_str!("dropdown.rs");
    assert!(source.contains("pop_wrapper(dark, edge)"), "the menu has the corner and the layers of step 1, as `popup_layer`'s has");
    assert_eq!(source.matches("mount(").count(), 1, "and comes in as a menu does, once");
    assert!(source.contains("\"dropdown-mount\""), "under a name of its own, so that two menus never share the state of an arrival");
}
