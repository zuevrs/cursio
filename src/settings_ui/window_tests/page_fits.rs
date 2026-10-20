//! A page whose rows all fit in the window does not scroll: its first row stays under the head and the wheel has nothing to move
//! (P3-5 of the third audit: Rail, Computers, Automations, Notifications, Dictation, Projects and Plugins went 36 points down).

use super::welcome_settings::narrow;
use super::*;

/// How far the page can go down, in points, as the body that scrolls says.
fn can_go(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> f32 {
    cx.update(|cx| f32::from(view.read(cx).scroll.max_offset().y))
}

#[gpui_kit::test]
fn a_page_whose_rows_all_fit_has_nothing_to_scroll_at_640_900_and_1000_points(cx: &mut TestAppContext) {
    for page in [Page::Computers, Page::Schedules, Page::Rail, Page::Notifications, Page::Dictation, Page::Projects, Page::Plugins] {
        for width in [640.0, 900.0, 1000.0] {
            let (_guard, handle, view) = settings_window(cx, page, &Config::default());
            let boxes = narrow(cx, handle, width, 900.0);
            let body = boxes.at("settings-body");
            // The last thing a page lays out is in the body, so the page is shorter than the body when it fits.
            let over = can_go(cx, &view);
            assert!(over < 0.5, "the {page:?} page fits a body of {body:?} at {width}, and yet it goes {over} points down");
        }
    }
}

#[gpui_kit::test]
fn a_page_that_is_longer_than_the_window_still_scrolls_by_what_does_not_fit(cx: &mut TestAppContext) {
    // The measure is not blind: where the rows are more than the room, the page goes down by them, in a short window and in a tall one.
    for (page, width, height) in [(Page::Appearance, 900.0, 600.0), (Page::Terminal, 900.0, 600.0), (Page::Shortcuts, 640.0, 600.0)] {
        let (_guard, handle, view) = settings_window(cx, page, &Config::default());
        let boxes = narrow(cx, handle, width, height);
        let body = boxes.at("settings-body");
        let over = can_go(cx, &view);
        assert!(over > 20.0, "the {page:?} page is longer than a body of {body:?}, and yet it goes only {over} points down");
        // And what is below the body is reached by the wheel: the page is as long as the body and the way down say.
        assert!(page_length(cx, &view, body) > body.h + 20.0);
    }
}
