//! The Projects page of the settings: what a project is in one line, and a button that opens a folder as one (the owner's point 7:
//! a folder with no git is a project too). One test for each promise, named for it.

use super::*;

/// Every `OpenFolder` the settings said to the window.
fn listen_for_open_folder(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Rc<RefCell<u32>>, gpui_kit::Subscription) {
    let asked = Rc::new(RefCell::new(0u32));
    let heard = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::OpenFolder) {
                *heard.borrow_mut() += 1;
            }
        })
    });
    (asked, listening)
}

#[gpui_kit::test]
fn the_projects_page_says_what_a_project_is_in_one_line_and_has_a_button_that_asks_for_a_folder(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let (asked, _listening) = listen_for_open_folder(cx, &view);

    // The one line is the project's own sentence (the palette's empty list says the same words), and it does not ask for git alone.
    let text = said(cx, &view);
    let line = format!("  projects: {} [button: {}]\n", projects::WHAT_A_PROJECT_IS, projects::OPEN_FOLDER);
    assert!(text.contains(&line), "{text}");
    assert_eq!(projects::WHAT_A_PROJECT_IS, "A folder you opened, or a folder with a git repository.");
    assert_eq!(projects::OPEN_FOLDER, "Open folder\u{2026}");

    // The button is drawn, big enough for a press to be aimed at, and a press on it asks the window for the dialog, once.
    let boxes = drawn(cx, handle);
    let button = boxes.at("open-folder");
    assert!(button.h >= 24.0 && button.w > 40.0, "{button:?}");
    click(cx, handle, "open-folder");
    assert_eq!(*asked.borrow(), 1, "a press on the button did not ask for a folder");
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
    let (_guard, handle, view) = settings_window(cx, Page::Library, &Config::default());
    assert!(!said(cx, &view).contains("  projects: "), "the line of the Projects page is on another page");
    assert!(!drawn(cx, handle).has("open-folder"));
}
