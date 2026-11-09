//! The Projects page of the settings: what a project is in one line (the owner's point 7: a folder with no git is a project too), and
//! no button of its own that opens a folder: the way to one is the palette's `Open folder...` and the first row of the list of ⌘O, which
//! `workspace/open_folder_tests.rs` holds. One test for each promise, named for it.

use super::*;

#[gpui_kit::test]
fn the_projects_page_says_what_a_project_is_in_one_line_and_has_no_button_that_asks_for_a_folder(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());

    // the calm Projects page (build6_settings_pages2): the one line is the page's own sentence, which says what the folders under it
    // are for and names ⌘O, and the dump no longer says `[button: Open folder…]`: the button left the page.
    let text = said(cx, &view);
    assert!(text.contains(&format!("  projects: {} [field: behind Type a path]", super::roots::what_it_is())), "{text}");
    assert!(!text.contains("[button: "), "the page has no button of its own that opens a folder: {text}");
    assert_eq!(
        super::roots::what_it_is(),
        "A project is a folder with your code. Cursio finds yours in the folders below, so \u{2318}O opens any of them."
    );
    // The two doors that stay are the palette's row and the first row of the list of ⌘O: they keep the words of the project's own line.
    assert_eq!(projects::WHAT_A_PROJECT_IS, "A folder you opened, or a folder with a git repository.");
    assert_eq!(projects::OPEN_FOLDER, "Open folder\u{2026}");

    // The button is not drawn, and the one that is the page's quiet way to name a folder is, big enough for a press to be aimed at.
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("open-folder"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let button = boxes.at("root-type");
    assert!(button.h >= 24.0 && button.w > 40.0, "{button:?}");
}

#[gpui_kit::test]
fn the_projects_page_is_found_by_the_words_a_person_types_to_open_a_folder(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    // The search reads a table of the words of every page, kept equal to the pages by a lock-step test: the new words are in both.
    let table = cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.searchable_of(Page::Projects))).expect("the window is open");
    assert!(
        table.iter().any(|(_, _, words, ..)| words.contains("open folder")),
        "the Projects page is not found by `open folder`: {table:?}"
    );
}

#[gpui_kit::test]
fn the_page_of_another_name_does_not_have_the_line_or_the_button(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    assert!(!said(cx, &view).contains("  projects: "), "the line of the Projects page is on another page");
    assert!(!drawn(cx, handle).has("open-folder"));
}
