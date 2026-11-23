//! The family of the words of the window at `ui_font`: a workspace takes it when the setting moves (`apply_config` names it for the library's theme, which every window of the app is drawn from), keeps it over a change of look,
//! and the system's own is back when the setting is empty again. A window of GPUI's test platform.

use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use gpui_kit::TestAppContext;

fn follow(cx: &mut TestAppContext, workspace: &Entity<Workspace>, ui_font: &str) {
    let config = Config { ui_font: ui_font.to_string(), ..Config::default() };
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&config, cx)));
}

fn family(cx: &mut TestAppContext) -> String {
    cx.update(|cx| crate::theme::window_family_now(cx))
}

#[gpui_kit::test]
fn the_window_is_drawn_in_the_family_the_setting_names_when_it_moves_and_in_the_systems_own_when_it_goes_back(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    // The library's theme is the one that every window is drawn from: loaded as the app loads it at its start.
    cx.update(|cx| {
        let scheme = crate::theme::schemes::default_for(crate::theme::Appearance::Dark);
        crate::theme::apply_component_theme(&crate::theme::Theme::from_scheme(scheme), cx);
    });
    let usual = family(cx);
    follow(cx, &workspace, "Window Stand-in Sans");
    assert_eq!(family(cx), "Window Stand-in Sans", "the words of the window are drawn in the family that is named, with no restart");
    // A change of look loads the library's theme again, and the family stays the one that was named.
    cx.update(|cx| {
        let scheme = crate::theme::schemes::default_for(crate::theme::Appearance::Light);
        crate::theme::apply_component_theme(&crate::theme::Theme::from_scheme(scheme), cx);
    });
    assert_eq!(family(cx), "Window Stand-in Sans", "and it is kept over a change of look");
    follow(cx, &workspace, "");
    assert_eq!(family(cx), usual, "the system's own again");
}

#[gpui_kit::test]
fn a_setting_that_did_not_move_the_family_does_not_touch_the_window(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    cx.update(|cx| {
        let scheme = crate::theme::schemes::default_for(crate::theme::Appearance::Dark);
        crate::theme::apply_component_theme(&crate::theme::Theme::from_scheme(scheme), cx);
    });
    let usual = family(cx);
    follow(cx, &workspace, "");
    assert_eq!(family(cx), usual, "a file that does not name a family leaves the window as the library draws it");
    follow(cx, &workspace, "Window Stand-in Sans");
    follow(cx, &workspace, "  Window Stand-in Sans  ");
    assert_eq!(family(cx), "Window Stand-in Sans", "spaces round the name are no part of it");
}
