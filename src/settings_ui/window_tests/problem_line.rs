//! The red line that says a change could not be made (`SettingsView::fail`): it stands under the head of the page and above the rows, in a room of its own, so that it covers no
//! row of the page (at the foot it stood over the last row of a long one).

use super::*;

#[gpui_kit::test]
fn the_line_that_says_what_went_wrong_stands_above_the_rows_and_covers_none_of_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    assert!(!drawn(cx, handle).has("settings-problem"), "a page that has gone well says nothing");
    cx.update(|cx| view.update(cx, |view, cx| view.fail("The settings could not be written: the file is read-only".to_string(), cx)));
    let boxes = drawn(cx, handle);
    let (line, body) = (boxes.at("settings-problem"), boxes.at("settings-body"));
    assert!(line.bottom() <= body.y + 1.0, "the line is above the body of the page and not over its rows: {line:?} {body:?}");
    // The page's own first rows are still under it, whole: the body begins where the line ends.
    assert!(body.h > 0.0 && body.bottom() > line.bottom(), "{line:?} {body:?}");
}
