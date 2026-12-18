//! The row `Import theme` of the Appearance page (b3521, Rex Beta's `Import Theme`): a button, in the card `Import` beside the import of a whole terminal, that opens the file panel for any
//! file. What the panel answers is `theme_file_chosen`, so these tests give it the file: a theme file is kept as a look in the folder of looks and picked, a file that is no theme says why on
//! the page and writes and picks nothing, and a search for what a person has in hand finds the row.

use super::cursor_rows::into_view;
use super::*;
use crate::theme::custom::OwnList;

/// A Ghostty theme with the sixteen colours of the palette and the three of the text.
fn nord() -> String {
    let mut text = String::new();
    for (at, shade) in ["3b4252", "bf616a", "a3be8c", "ebcb8b", "81a1c1", "b48ead", "88c0d0", "e5e9f0", "4c566a", "bf616a", "a3be8c", "ebcb8b", "81a1c1", "b48ead", "8fbcbb", "eceff4"]
        .into_iter()
        .enumerate()
    {
        text.push_str(&format!("palette = {at}=#{shade}\n"));
    }
    text.push_str("background = #2e3440\nforeground = #d8dee9\ncursor-color = #d8dee9\n");
    text
}

/// A folder of looks of this test's own, empty, that the window reads and writes in place of the Mac's, and a folder beside it for the files that a person has.
fn folders(name: &str) -> (std::path::PathBuf, std::path::PathBuf, OwnList) {
    let files = crate::testkit::import::tests_folder(name);
    let looks = files.join("looks");
    std::fs::create_dir_all(&looks).unwrap();
    let own = OwnList::begin();
    assert!(own.reload(&looks).is_empty(), "an empty folder has no mistake");
    (files, looks, own)
}

fn choose(cx: &mut TestAppContext, view: &Entity<SettingsView>, path: &std::path::Path) {
    cx.update(|cx| view.update(cx, |view, cx| view.theme_file_chosen(path, cx)));
}

#[gpui_kit::test]
fn the_row_has_a_button_that_a_script_can_press_and_the_import_of_a_terminal_is_still_there(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = into_view(cx, handle, &view, "import-theme");
    let named = || boxes.0.keys().filter(|name| name.contains("import")).cloned().collect::<Vec<_>>();
    assert!(boxes.has("import-theme"), "the button is named for a script: {:?}", named());
    assert!(boxes.has("import-terminal"), "the import of a whole terminal is still in the card: {:?}", named());
}

#[gpui_kit::test]
fn a_theme_file_that_is_chosen_is_kept_as_a_look_and_picked(cx: &mut TestAppContext) {
    let (files, looks, _own) = folders("theme-import-chosen");
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let path = files.join("Nord");
    std::fs::write(&path, nord()).unwrap();
    choose(cx, &view, &path);
    assert_eq!(*picked.borrow(), [Pick::Theme(ThemeChoice::Scheme("imported-ghostty-nord"))], "the look is picked as one from the list of looks is");
    assert!(looks.join("imported-ghostty-nord.toml").is_file(), "and it is a file of the folder of looks");
    assert_eq!(schemes::find("imported-ghostty-nord").map(|look| look.name), Some("Nord"), "the list of looks has it already, not when the folder is heard");
    assert!(!said(cx, &view).contains("problem:"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_file_that_is_no_theme_says_why_on_the_page_and_a_good_one_after_it_takes_the_line_away(cx: &mut TestAppContext) {
    let (files, looks, _own) = folders("theme-import-refused");
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let notes = files.join("notes.txt");
    std::fs::write(&notes, "nothing to do with colours\n").unwrap();
    choose(cx, &view, &notes);
    let line = said(cx, &view);
    assert!(line.contains("problem: ") && line.contains("notes.txt"), "the page says there is a problem and names the file: {line}");
    assert!(picked.borrow().is_empty(), "nothing is picked");
    assert_eq!(std::fs::read_dir(&looks).unwrap().count(), 0, "and nothing is written");
    let good = files.join("Nord");
    std::fs::write(&good, nord()).unwrap();
    choose(cx, &view, &good);
    assert!(!said(cx, &view).contains("problem:"), "a pick takes the line away: {}", said(cx, &view));
    assert_eq!(picked.borrow().len(), 1);
}

#[gpui_kit::test]
fn a_search_for_what_a_person_has_in_hand_finds_the_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["import theme", "ghostty", "itermcolors", "theme file", "vscode", "jsonc"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(
            hits.iter().any(|(page, found, _)| *page == Page::Appearance && *found == "Import theme"),
            "searching for {query:?} finds the row on Appearance: {hits:?}"
        );
    }
}
