//! Settings, Notifications, calmed (`build170_settings_pages_calm` item p3): the sentence under `How each state is told` is ONE line in the page of the
//! widest card (624 points, the window the app opens), as the head of every other card is; nothing else of the page moved. The line's own box is
//! `settings-about-NAME` (`controls::settings_section_header`).

use super::welcome_settings::narrow;
use super::*;

#[gpui_kit::test]
fn the_line_under_how_each_state_is_told_is_one_line_where_the_page_is_624_wide(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Notifications, &Config::default());
    let boxes = narrow(cx, handle, 1000.0, 800.0);
    let body = boxes.at("settings-body");
    assert!((body.w - 624.0).abs() <= 1.0, "this is the page of the widest card: 624 wide, and it is {body:?}");
    let about = boxes.at("settings-about-how-each-state-is-told");
    assert!(about.h <= 18.0, "the line is one line of 17 points, and it is {about:?}");
}
