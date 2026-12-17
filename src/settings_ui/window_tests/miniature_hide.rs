//! Settings, Appearance: the one miniature draws the tabs in the condition the row `Tab list` says: in the layout (`Always`), over the pane while the pointer is at their edge (`On hover`), or away, with the mark
//! of a tab that asks where the list hides (`Hidden`). It is read from the line that scripts read (`Scene::said`) and from the names of what the picture draws, so that no pixel is pinned.

use super::*;
use crate::config::{TabsHide, TabsLayout};

/// What the window's owner does with a pick (it writes it to the config and tells the window), done by hand: the pick is only heard here.
fn write(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, change: impl Fn(&mut Config)) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            change(&mut view.config);
            cx.notify();
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// The line that says what the miniature is, as a script reads it.
fn picture_is(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    said(cx, view).lines().find_map(|line| line.split_once("; miniature: ").map(|(_, rest)| rest.split("; note").next().unwrap_or(rest).to_string())).expect("the page says what the miniature is")
}

#[gpui_kit::test]
fn the_miniature_draws_the_tabs_where_the_row_puts_them_over_the_pane_or_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    drawn(cx, handle);
    // (a list or a strip, the condition) -> whether the picture has the tabs, the tabs over its pane, and the mark of a hidden list.
    for (layout, hide, tabs, over, mark) in [
        (TabsLayout::Vertical, TabsHide::Never, true, false, false),
        (TabsLayout::Vertical, TabsHide::Auto, true, true, false),
        (TabsLayout::Vertical, TabsHide::Hidden, false, false, true),
        (TabsLayout::Horizontal, TabsHide::Never, true, false, false),
        (TabsLayout::Horizontal, TabsHide::Auto, true, true, false),
        (TabsLayout::Horizontal, TabsHide::Hidden, false, false, false),
    ] {
        write(cx, handle, &view, |config| {
            config.tabs = layout;
            config.tabs_hide = hide;
        });
        let seen = drawn(cx, handle);
        assert!(seen.has("miniature-window"), "{layout:?} {hide:?}: the window is on the picture");
        assert_eq!(seen.has("miniature-tabs"), tabs, "{layout:?} {hide:?}: the tabs are on the picture only where they are not away");
        assert_eq!(seen.has("miniature-drawer"), over, "{layout:?} {hide:?}: the tabs come over the pane in `On hover` and nowhere else");
        assert_eq!(seen.has("miniature-mark"), mark, "{layout:?} {hide:?}: only a hidden list has the mark of a tab that asks");
    }
}

#[gpui_kit::test]
fn the_line_that_scripts_read_follows_the_row_and_says_nothing_where_the_tabs_stay(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    drawn(cx, handle);
    for (hide, word) in [(TabsHide::Never, None), (TabsHide::Auto, Some("on hover")), (TabsHide::Hidden, Some("hidden"))] {
        write(cx, handle, &view, |config| config.tabs_hide = hide);
        let now = picture_is(cx, &view);
        match word {
            Some(word) => assert!(now.contains(&format!(", {word}, interface ")), "{hide:?}: {now}"),
            None => assert!(now.contains(", tabs top, interface ") && !now.contains("hover") && !now.contains("hidden"), "{hide:?}: {now}"),
        }
    }
}
