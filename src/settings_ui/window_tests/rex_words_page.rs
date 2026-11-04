//! The two lines of Rex's small words that a page lays out as a line of its own (`build134_rex_small_words`): the sentence under the Notifications
//! grid that says which switch brings a faded column back, and the one under the Computers page that says where the list is kept and when Cursio
//! connects. Each is an `Item::About` of the page, so what is asked here is whether the page has it, in the place it belongs, and only when it is
//! true of the page.

use super::*;

#[gpui_kit::test]
fn the_notifications_page_says_which_switch_brings_a_faded_column_back_only_while_a_column_is_faded(cx: &mut TestAppContext) {
    let cases = [
        ("", None),
        ("dock_badge = false\n", Some("Turn on Dock badge above to use the Badge column")),
        ("[notifications]\nenabled = false\n", Some("Turn on Banners above to use the Banner column")),
        (
            "dock_badge = false\n[notifications]\nenabled = false\n",
            Some("Turn on Banners and Dock badge above to use the Banner and Badge columns"),
        ),
    ];
    for (file, want) in cases {
        let config = Config::parse(file).unwrap();
        let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config);
        let told: Vec<&'static str> = cx
            .update_window(handle, |_, _, cx| {
                view.update(cx, |view, cx| {
                    view.notification_items(cx)
                        .into_iter()
                        .filter_map(|item| match item {
                            Item::About(words) if words.starts_with("Turn on") => Some(words),
                            _ => None,
                        })
                        .collect()
                })
            })
            .expect("the window is open");
        assert_eq!(told, want.into_iter().collect::<Vec<_>>(), "the page of {file:?}");
    }
}
