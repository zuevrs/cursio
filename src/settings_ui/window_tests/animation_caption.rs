//! Settings, Appearance: the caption under the row `Animation style` (b3447, the way Rex Beta says it): while the style is Off, or the window moves less (Reduce motion On, or Automatic
//! while the system asks for less), the row says that animation is disabled, in the line under its name and in the place of what the words do (the caption is drawn there, not tipped), so that
//! a person who picks Natural and sees nothing move is told why. With the style on and the window free to move there is no caption. The truth table of the two is
//! `tests/animation_caption.rs`; the search's copy of the row says the same words as the row.

use super::*;

/// The words under the title of the row `Animation style` when the file says `text`: as the page draws them, and as the search's table has them.
fn words_under(cx: &mut TestAppContext, text: &str) -> (String, String) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::parse(text).unwrap());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Appearance, window, cx)))).expect("the window is open");
    let page = items
        .iter()
        .find_map(|item| match item {
            Item::Row(row) if row.title == "Animation style" => row.detail.as_ref().map(|(words, _)| words.to_string()),
            _ => None,
        })
        .expect("the row Animation style is on the page");
    let table = cx.update(|cx| view.read(cx).searchable_of(Page::Appearance)).into_iter().find(|row| row.0 == "Animation style").expect("the search lists the row").1;
    (page, table)
}

#[gpui_kit::test]
fn the_row_says_that_animation_is_disabled_while_the_style_is_off_or_the_window_moves_less(cx: &mut TestAppContext) {
    let caption = terminal_page::ANIMATION_DISABLED;
    let (plain, plain_table) = words_under(cx, "");
    assert!(!plain.contains(caption), "the file says nothing, so the panes move: {plain:?}");
    assert!(plain.contains(terminal_page::ANIMATION_STYLE_ABOUT), "what the row always said is there: {plain:?}");
    assert_eq!(plain, plain_table, "the search's copy says what the row says");
    for (text, why) in [
        ("animation_style = \"off\"\n", "the style is Off"),
        ("reduce_motion = \"on\"\n", "Reduce motion is On"),
        ("animation_style = \"off\"\nreduce_motion = \"on\"\n", "both say it"),
    ] {
        let (said, table) = words_under(cx, text);
        // Mended to the NEW fact: the caption is the whole line now (two sentences did not stand in the row's one line, and a caption that is only a tip is not read), so it stands where what the words do stood.
        assert_eq!(said, caption, "{why}: the caption is the line of the row: {said:?}");
        assert_eq!(said, table, "{why}: the search's copy says what the row says");
    }
    for (text, why) in [
        ("animation_style = \"natural\"\n", "Natural moves"),
        ("animation_style = \"snappy\"\nreduce_motion = \"off\"\n", "Reduce motion is Off, whatever the system says"),
        ("reduce_motion = \"auto\"\n", "Automatic, and the system does not ask for less"),
    ] {
        let (said, table) = words_under(cx, text);
        assert!(!said.contains(caption), "{why}: no caption: {said:?}");
        assert_eq!(said, table, "{why}: the search's copy says what the row says");
    }
}
