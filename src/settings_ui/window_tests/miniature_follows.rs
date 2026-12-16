//! Settings, Appearance: the one miniature of the window over the first card says what the config says, in the same frame as the config changes (`miniature.rs`): where the tabs stand, how big the
//! interface is, how tight, which material, and the theme that the window wears. It is read from the line that scripts read (`Scene::said`), so that no pixel is pinned; what it draws is
//! the page's own business. Only the Appearance page has it: the pages that have nothing to show do not make it.

use super::*;
use crate::config::{StripAt, TabsLayout, TabsSide, UiScale};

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
fn the_miniature_follows_the_place_of_the_tabs_the_size_the_tightness_and_the_material_in_the_same_frame(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    drawn(cx, handle);
    let start = picture_is(cx, &view);
    assert!(start.contains(", classic, tabs top, interface 100%, comfortable"), "a window that says nothing: {start}");
    // The place of the tabs: each of the four, as the file says it.
    for (place, change) in [
        ("left", Box::new(|config: &mut Config| config.tabs = TabsLayout::Vertical) as Box<dyn Fn(&mut Config)>),
        ("right", Box::new(|config: &mut Config| {
            config.tabs = TabsLayout::Vertical;
            config.tabs_side = TabsSide::Right;
        })),
        ("bottom", Box::new(|config: &mut Config| {
            config.tabs = TabsLayout::Horizontal;
            config.strip_at = StripAt::Bottom;
        })),
        ("top", Box::new(|config: &mut Config| {
            config.tabs = TabsLayout::Horizontal;
            config.strip_at = StripAt::Top;
        })),
    ] {
        write(cx, handle, &view, change);
        let now = picture_is(cx, &view);
        assert!(now.contains(&format!(", tabs {place}, ")), "{place}: {now}");
        assert!(drawn(cx, handle).has("miniature-window"), "{place}: the window is on the picture");
    }
    // How big and how tight.
    write(cx, handle, &view, |config| config.ui_scale = UiScale(UiScale::MOST));
    assert!(picture_is(cx, &view).contains(&format!("interface {}%", UiScale::MOST)), "{}", picture_is(cx, &view));
    write(cx, handle, &view, |config| config.ui_scale = UiScale(UiScale::LEAST));
    assert!(picture_is(cx, &view).contains(&format!("interface {}%", UiScale::LEAST)), "{}", picture_is(cx, &view));
    write(cx, handle, &view, |config| {
        config.ui_scale = UiScale(UiScale::WHOLE);
        config.density = crate::config::Density::Compact;
    });
    assert!(picture_is(cx, &view).ends_with("compact"), "{}", picture_is(cx, &view));
    // The material, where this computer has the glass to ask for.
    #[cfg(unix)]
    {
        write(cx, handle, &view, |config| config.interface_style = crate::config::InterfaceStyle::Glass);
        assert!(picture_is(cx, &view).contains(", glass, "), "{}", picture_is(cx, &view));
        write(cx, handle, &view, |config| config.interface_style = crate::config::InterfaceStyle::Classic);
        assert!(picture_is(cx, &view).contains(", classic, "), "{}", picture_is(cx, &view));
    }
}

#[gpui_kit::test]
fn a_flip_of_the_system_theme_while_the_page_is_open_is_the_look_of_the_miniature_from_the_next_frame(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for (id, family) in [("light", "light"), ("dark", "dark"), ("solarized-light", "light"), ("nord", "dark")] {
        let scheme = crate::theme::schemes::find(id).expect("a scheme of the catalogue");
        cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_theme(Theme::from_scheme(scheme), cx))).expect("the window is open");
        // No frame is drawn between the change and the question: the look of the picture is the one the window wears.
        let now = picture_is(cx, &view);
        assert!(now.starts_with(&format!("{id} ({family}), ")), "{id}: {now}");
        assert!(drawn(cx, handle).has("miniature"), "{id}: the picture is drawn in it");
    }
}

#[gpui_kit::test]
fn only_the_appearance_page_makes_the_miniature(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let made = |cx: &mut TestAppContext, page: Page| -> usize {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.items(page, window, cx).iter().filter(|item| matches!(item, Item::Card { label, .. } if label.is_empty())).count())
        })
        .expect("the window is open")
    };
    assert_eq!(made(cx, Page::Appearance), 1, "one picture, over the first card");
    for page in [Page::General, Page::Terminal, Page::Notifications, Page::Shortcuts, Page::Agents] {
        assert_eq!(made(cx, page), 0, "{page:?} has no picture to make");
    }
    // It is the first thing of the page, so that what the rows under it choose is seen without looking down.
    let first = cx
        .update_window(handle, |_, window, cx| view.update(cx, |view, cx| matches!(view.items(Page::Appearance, window, cx).first(), Some(Item::Card { label, .. }) if label.is_empty())))
        .expect("the window is open");
    assert!(first, "the picture stands first");
}
