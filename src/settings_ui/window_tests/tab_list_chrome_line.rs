//! The row `Tab list` says, under its sentence, where the top buttons are changed while the file keeps them drawn with the list away (`chrome_when_list_away = "always"`): the page has no row for that choice
//! since his A1163d, and a person who set it long ago is told where it changes now. A file that says nothing, or `hover`, or a window whose tabs are along the top, has no such line.

use super::*;

/// The sentence of the row `Tab list` of the Appearance page for this file, as the row has it.
fn sentence_of(cx: &mut TestAppContext, file: &str) -> String {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::parse(file).unwrap());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Appearance, window, cx);
            items
                .iter()
                .find_map(|item| match item {
                    Item::Row(row) if row.title == "Tab list" => row.detail.as_ref().map(|(words, _)| words.to_string()),
                    _ => None,
                })
                .expect("the page has the row `Tab list`")
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_row_says_where_the_top_buttons_change_while_the_file_keeps_them_drawn_and_not_otherwise(cx: &mut TestAppContext) {
    let kept = "Top buttons stay drawn; the palette can change it";
    assert!(sentence_of(cx, "tabs = \"vertical\"\nchrome_when_list_away = \"always\"\n").lines().any(|line| line == kept), "the file keeps the buttons drawn: the row says where it changes");
    for file in ["tabs = \"vertical\"\n", "tabs = \"vertical\"\nchrome_when_list_away = \"hover\"\n", "tabs = \"horizontal\"\nchrome_when_list_away = \"always\"\n"] {
        assert!(!sentence_of(cx, file).lines().any(|line| line == kept), "{file:?}: nothing is said");
    }
}
